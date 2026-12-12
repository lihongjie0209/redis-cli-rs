#!/usr/bin/env python3
"""Tests-only Linux stdio audit; raw mismatches remain failures.

Source pin: redis-cli.c cliPushHandler fwrite without fflush (2326), intentional
cliFormatInvalidateTTY key assertion (1878), and ordinary reply/scan/help writes.
Named SIGABRT cases are separate from valid-frame and closed-output probes.
No production functionality, signal emulation, or output normalization.
"""
import argparse
import errno
import hashlib
import json
import os
import pathlib
import pty
import resource
import select
import shutil
import signal
import socket
import subprocess
import tempfile
import threading
import time


def bulk(value):
    return b'$%d\r\n' % len(value) + value + b'\r\n'


def array(values, tag=b'*', count=None):
    return tag + str(len(values) if count is None else count).encode() + b'\r\n' + b''.join(values)


def mapping(pairs):
    return array([item for key, value in pairs for item in (bulk(key), value)], b'%', len(pairs))


VALID_PUSH = array([bulk(b'invalidate'), array([bulk(b'good')])], b'>')
INVALID_PUSH = array([bulk(b'invalidate'), array([b':1\r\n'])], b'>')
ASSERTION = b"redis-cli: redis-cli.c:1878: cliFormatInvalidateTTY: Assertion `key->type == REDIS_REPLY_STRING' failed.\n"
DOCS = mapping([(b'example', mapping([
    (b'summary', bulk(b'mock summary')), (b'since', bulk(b'1.0')),
    (b'group', bulk(b'string')), (b'arguments', array([mapping([
        (b'name', bulk(b'value')), (b'type', bulk(b'string')),
    ])])),
]))])


def request(stream):
    line = stream.readline()
    if not line:
        return None
    if not line.startswith(b'*'):
        raise ValueError(repr(line))
    result = []
    for _ in range(int(line[1:])):
        length = stream.readline()
        if not length.startswith(b'$'):
            raise ValueError(repr(length))
        size = int(length[1:])
        value = stream.read(size)
        if len(value) != size or stream.read(2) != b'\r\n':
            raise ValueError('truncated owned-fixture command')
        result.append(value)
    return result


class Fixture:
    def __init__(self, response, timeout, gate=False):
        self.response = response
        self.gate = gate
        self.push_sent = threading.Event()
        self.release = threading.Event()
        self.timeout = timeout
        self.commands = []
        self.events = []
        self.errors = []
        self.stop = threading.Event()
        self.socket = socket.socket()
        self.socket.bind(('127.0.0.1', 0))
        self.socket.listen()
        self.socket.settimeout(0.1)
        self.port = self.socket.getsockname()[1]
        self.thread = threading.Thread(target=self.serve)
        self.thread.start()

    def serve(self):
        while not self.stop.is_set():
            try:
                conn, _ = self.socket.accept()
            except socket.timeout:
                continue
            except OSError:
                return
            try:
                with conn:
                    conn.settimeout(self.timeout)
                    with conn.makefile('rb') as stream:
                        while not self.stop.is_set():
                            command = request(stream)
                            if command is None:
                                break
                            self.commands.append([value.hex() for value in command])
                            self.events.append({'event': 'full-command', 'time_ns': time.monotonic_ns(), 'command': self.commands[-1]})
                            verb = command[0].upper()
                            if verb == b'HELLO':
                                reply = mapping([(b'proto', b':3\r\n')])
                            elif command[:2] == [b'COMMAND', b'DOCS']:
                                reply = DOCS
                            elif verb == b'SCAN':
                                reply = array([bulk(b'0'), array([bulk(b'one'), bulk(b'two')])])
                            elif verb == b'PING':
                                if self.gate:
                                    conn.sendall(VALID_PUSH)
                                    self.events.append({'event': 'push-before-held-inband', 'time_ns': time.monotonic_ns()})
                                    self.push_sent.set()
                                    if not self.release.wait(self.timeout):
                                        raise ValueError('owned pre-inband gate not released')
                                    self.events.append({'event': 'inband-gate-released', 'time_ns': time.monotonic_ns()})
                                reply = self.response
                            else:
                                raise ValueError(repr(command))
                            conn.sendall(reply)
                            self.events.append({'event': 'reply-sent', 'time_ns': time.monotonic_ns(), 'bytes_hex': reply.hex()})
            except (OSError, ValueError) as error:
                # A terminal client may close immediately after complete response.
                if not self.stop.is_set() and not isinstance(error, ConnectionResetError):
                    self.errors.append(str(error))

    def close(self):
        self.stop.set()
        self.release.set()
        self.socket.close()
        self.thread.join(self.timeout + 1)
        if self.thread.is_alive():
            raise RuntimeError('owned stdio server thread did not stop')


def environment(faketty):
    env = {key: value for key, value in os.environ.items()
           if not key.startswith('REDISCLI_') and key not in ('FAKETTY', 'FAKETTY_WITH_PROMPT', 'RUST_BACKTRACE')}
    env.update(LC_ALL='C', TERM='dumb', REDISCLI_HISTFILE='/dev/null', REDISCLI_RCFILE='/dev/null', RUST_BACKTRACE='0')
    if faketty:
        env[faketty] = '1'
    return env


def run(binary, case, timeout):
    fixture = None if case['mode'] == 'option-help' else Fixture(case.get('response', b'+PONG\r\n'), timeout, case.get('gate', False))
    command = ['redis-cli']
    if fixture:
        command += ['-p', str(fixture.port)]
    command += case['args']
    master = slave = write_fd = None
    stdout_chunks = []
    read_errors = []
    reader = None
    if case['stdout'] == 'closed-pipe':
        read_fd, write_fd = os.pipe()
        os.close(read_fd)  # No child can win a race by writing before closure.
        stdout = write_fd
    elif case['stdout'] == 'pty':
        master, slave = pty.openpty()
        stdout = slave
    else:
        stdout = subprocess.PIPE
    process = None
    expired = False
    before_gate = None
    gate_observation = None
    try:
        process = subprocess.Popen(command, executable=str(binary), stdin=subprocess.DEVNULL,
                                   stdout=stdout, stderr=subprocess.PIPE,
                                   env=environment(case.get('faketty')),
                                   restore_signals=case['sigpipe'] == 'default')
        if write_fd is not None:
            os.close(write_fd)
            write_fd = None
        if slave is not None:
            os.close(slave)
            slave = None

            def read_pty():
                while True:
                    try:
                        data = os.read(master, 65536)
                    except OSError as error:
                        if error.errno != errno.EIO:
                            read_errors.append(str(error))
                        return
                    if not data:
                        return
                    stdout_chunks.append(data)

            reader = threading.Thread(target=read_pty)
            reader.start()
        if case.get('gate'):
            if not fixture.push_sent.wait(timeout):
                raise RuntimeError('owned valid-PUSH gate was not reached')
            started = time.monotonic_ns()
            window = min(0.2, timeout / 4)
            if reader:
                time.sleep(window)
                before_gate = b''.join(stdout_chunks)
            else:
                ready, _, _ = select.select([process.stdout], [], [], window)
                before_gate = os.read(process.stdout.fileno(), 65536) if ready else b''
            gate_observation = {'window_seconds': window, 'started_ns': started,
                                'completed_ns': time.monotonic_ns(),
                                'inband_reply_was_held': True,
                                'visible_bytes_hex': before_gate.hex()}
            fixture.release.set()
        try:
            output, errors = process.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            expired = True
            process.kill()
            output, errors = process.communicate(timeout=2)
        if reader:
            reader.join(2)
            if reader.is_alive():
                raise RuntimeError('owned PTY drain thread did not stop')
        result = {'status': process.returncode, 'timeout': expired,
                  'stdout': b''.join(stdout_chunks) if reader else (before_gate or b'') + (output or b''), 'stderr': errors,
                  'pre_inband_visibility_semantic': gate_observation,
                  'stdout_capture': 'unobservable-closed-pipe' if case['stdout'] == 'closed-pipe' else 'exact-bytes',
                  'wire': fixture.commands if fixture else [],
                  'events': fixture.events if fixture else [],
                  'fixture_errors': (fixture.errors if fixture else []) + read_errors}
        return result
    finally:
        if process and process.poll() is None:
            process.kill()
            process.communicate(timeout=2)
        for fd in (master, slave, write_fd):
            if fd is not None:
                os.close(fd)
        if fixture:
            fixture.close()


def cases():
    values = []
    modes = [
        ('ping', ['PING'], b'+PONG\r\n'),
        ('option-help', ['--help'], b''),
        ('command-help', ['help', 'EXAMPLE'], b''),
        ('scan', ['--scan'], b''),
        ('push', ['-3', '--show-pushes', 'yes', '--no-raw', 'PING'], VALID_PUSH + b'+PONG\r\n'),
    ]
    for name, args, response in modes:
        for policy in ('default', 'ignored'):
            values.append({'name': 'closed-' + name + '-' + policy,
                           'category': 'closed-stdout-defined-signal-and-write-policy',
                           'mode': name, 'args': args, 'response': response,
                           'stdout': 'closed-pipe', 'sigpipe': policy})
    for transport, fake in [('pipe', None), ('pipe', 'FAKETTY'), ('pipe', 'FAKETTY_WITH_PROMPT'), ('pty', None)]:
        suffix = fake or transport
        for policy in ('default', 'ignored'):
            values.append({'name': 'push-assert-' + suffix.lower() + '-' + policy,
                           'category': 'named-expected-source-intentional-SIGABRT',
                           'mode': 'push', 'args': ['-3', '--show-pushes', 'yes', '--no-raw', 'PING'],
                           'response': VALID_PUSH + INVALID_PUSH,
                           'stdout': transport, 'faketty': fake, 'sigpipe': policy})
            values.append({'name': 'push-valid-' + suffix.lower() + '-' + policy,
                           'category': 'defined-valid-push-and-inband-reply',
                           'mode': 'push', 'args': ['-3', '--show-pushes', 'yes', '--no-raw', 'PING'],
                           'response': VALID_PUSH + b'+PONG\r\n',
                           'stdout': transport, 'faketty': fake, 'sigpipe': policy})
        values.append({'name': 'push-gate-' + suffix.lower(),
                       'category': 'gated-pre-inband-visibility-semantic',
                       'mode': 'push', 'args': ['-3', '--show-pushes', 'yes', '--no-raw', 'PING'],
                       'response': b'+PONG\r\n', 'stdout': transport,
                       'faketty': fake, 'sigpipe': 'default', 'gate': True})
    return values


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=pathlib.Path, required=True)
    parser.add_argument('--candidate', type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, required=True)
    parser.add_argument('--timeout', type=float, default=5)
    parser.add_argument('--only', default='', help='Case-name prefix; no assertion is weakened')
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error('timeout must be positive')
    args.artifacts.mkdir(parents=True, exist_ok=True)
    root = pathlib.Path(tempfile.mkdtemp(prefix='run-', dir=args.artifacts.resolve()))
    # Python inherits SIG_IGN. restore_signals=True gives the other child policy.
    signal.signal(signal.SIGPIPE, signal.SIG_IGN)
    _soft, hard = resource.getrlimit(resource.RLIMIT_CORE)
    resource.setrlimit(resource.RLIMIT_CORE, (0, hard))
    binaries = {}
    for role in ('reference', 'candidate'):
        original = getattr(args, role).resolve()
        snapshot = root / (role + '.binary')
        shutil.copyfile(original, snapshot)
        snapshot.chmod(0o755)
        binaries[role] = {'original': str(original), 'snapshot': str(snapshot), 'sha256': hashlib.sha256(snapshot.read_bytes()).hexdigest()}
    results = []
    for case in cases():
        if not case['name'].startswith(args.only):
            continue
        directory = root / case['name']
        directory.mkdir()
        captures = {}
        for role in ('reference', 'candidate'):
            capture = run(binaries[role]['snapshot'], case, args.timeout)
            captures[role] = capture
            (directory / (role + '.stdout')).write_bytes(capture['stdout'])
            (directory / (role + '.stderr')).write_bytes(capture['stderr'])
            (directory / (role + '.json')).write_text(json.dumps({key: value for key, value in capture.items() if key not in ('stdout', 'stderr')}, indent=2) + '\n')
        expected_reference_status = -signal.SIGABRT if case['category'] == 'named-expected-source-intentional-SIGABRT' else (-signal.SIGPIPE if case['stdout'] == 'closed-pipe' and case['sigpipe'] == 'default' else 0)
        reference = captures['reference']
        expected_wire = {
            'option-help': [],
            'command-help': [[b'COMMAND', b'DOCS']],
            'scan': [[b'SCAN', b'0', b'COUNT', b'10']],
            'ping': [[b'PING']],
            'push': [[b'HELLO', b'3'], [b'PING']],
        }[case['mode']]
        expected_wire = [[value.hex() for value in command] for command in expected_wire]
        source_valid = not reference['timeout'] and not reference['fixture_errors'] and reference['status'] == expected_reference_status and reference['wire'] == expected_wire
        if case['category'] == 'named-expected-source-intentional-SIGABRT':
            expected_output = b"-> invalidate: 'good'\r\n" if case['stdout'] == 'pty' else b''
            source_valid = source_valid and (reference['stdout'], reference['stderr']) == (expected_output, ASSERTION)
        else:
            source_valid = source_valid and reference['stderr'] == b''
        if case['category'] in ('defined-valid-push-and-inband-reply', 'gated-pre-inband-visibility-semantic'):
            expected_output = b"-> invalidate: 'good'\r\nPONG\r\n" if case['stdout'] == 'pty' else b"-> invalidate: 'good'\nPONG\n"
            source_valid = source_valid and reference['stdout'] == expected_output
        visibility_match = True
        if case.get('gate'):
            expected_visible = b"-> invalidate: 'good'\r\n" if case['stdout'] == 'pty' else b''
            source_valid = source_valid and reference['pre_inband_visibility_semantic']['visible_bytes_hex'] == expected_visible.hex()
            visibility_match = (captures['reference']['pre_inband_visibility_semantic']['visible_bytes_hex'] ==
                                captures['candidate']['pre_inband_visibility_semantic']['visible_bytes_hex'])
        exact_fields = ('stdout', 'stderr', 'status', 'timeout', 'wire')
        equal = all(captures['reference'][key] == captures['candidate'][key] for key in exact_fields)
        result = {'case': case['name'], 'category': case['category'], 'source_expectation_valid': source_valid,
                  'exact_streams_status_wire_equal': equal,
                  'visibility_semantics_match': visibility_match,
                  'passed': source_valid and equal and visibility_match and not captures['candidate']['fixture_errors'],
                  'difference_fields': [key for key in exact_fields if captures['reference'][key] != captures['candidate'][key]] + ([] if visibility_match else ['pre_inband_visibility_semantic'])}
        results.append(result)
        print(('PASS ' if result['passed'] else 'FAIL ') + case['name'] + ' ' + ','.join(result['difference_fields']), flush=True)
    summary = {'binaries': binaries, 'cases': results,
               'timing_note': 'Monotonic event timestamps are retained separately and not normalized or compared for byte equality.',
               'scope': 'Tests-only audit; named intentional assertions are separate from valid-frame counts.'}
    (root / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
    print('ARTIFACTS ' + str(root), flush=True)
    return int(not results or any(not value['passed'] for value in results))


if __name__ == '__main__':
    raise SystemExit(main())
