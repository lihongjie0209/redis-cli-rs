#!/usr/bin/env python3
"""Bounded tests-only TLS close-notify ordering audit.

Ordinary blocking repeat cases establish source expectations before an opt-in
held-stdin nonblocking pipe observation. All TLS shutdown bytes are emitted by
public SSLObject.unwrap/MemoryBIO APIs, never plaintext alert injection. Invalid
notify-before-second-request sequencing is held outside healthy evidence.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import resource
import shutil
import socket
import ssl
import subprocess
import tempfile
import threading
import time

spec = importlib.util.spec_from_file_location('owned_tls_stream', pathlib.Path(__file__).with_name('tls-stream-regressions.py'))
stream = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stream)
PING = b'*1\r\n$4\r\nPING\r\n'


def decode(data):
    leading = 0
    while data[leading:leading + 2] == b'\r\n':
        leading += 2
    index = data.find(b'\r\n', leading)
    if index < 0:
        return None
    if data[leading:leading + 1] != b'*':
        raise ValueError('not RESP array: ' + repr(data[:32]))
    count = int(data[leading + 1:index])
    pos, values = index + 2, []
    for _ in range(count):
        end = data.find(b'\r\n', pos)
        if end < 0:
            return None
        if data[pos:pos + 1] != b'$':
            raise ValueError('not bulk argument')
        length = int(data[pos + 1:end])
        pos = end + 2
        if len(data) < pos + length + 2:
            return None
        values.append(bytes(data[pos:pos + length]))
        pos += length
        if data[pos:pos + 2] != b'\r\n':
            raise ValueError('bad owned-fixture command trailer')
        pos += 2
    return values, pos


class Peer:
    def __init__(self, assets, timeout):
        self.timeout = timeout
        self.events, self.wire, self.errors = [], [], []
        self.decrypted = bytearray()
        self.notify_sent = threading.Event()
        self.notify_ns = self.second_start_ns = self.second_full_ns = None
        self.peer_close = None
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.port = self.listener.getsockname()[1]
        self.listener.listen()
        self.listener.settimeout(0.1)
        self.stop = threading.Event()
        self.connection = None
        self.context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.context.load_cert_chain(assets / 'server.crt', assets / 'server.key')
        self.thread = threading.Thread(target=self.serve)
        self.thread.start()

    def event(self, name, **values):
        self.events.append(dict(event=name, time_ns=time.monotonic_ns(), **values))

    def serve(self):
        try:
            while not self.stop.is_set():
                try:
                    connection, _ = self.listener.accept()
                    break
                except socket.timeout:
                    continue
            else:
                return
            self.connection = connection
            connection.settimeout(self.timeout)
            incoming, outgoing = ssl.MemoryBIO(), ssl.MemoryBIO()
            tls = self.context.wrap_bio(incoming, outgoing, server_side=True)

            def drain(label):
                encrypted = outgoing.read()
                if encrypted:
                    connection.sendall(encrypted)
                    self.event(label, encrypted_record_bytes=len(encrypted))
                return len(encrypted)

            def receive():
                encrypted = connection.recv(65536)
                self.event('transport-recv', encrypted_record_bytes=len(encrypted))
                if not encrypted:
                    incoming.write_eof()
                    self.peer_close = 'transport-eof-without-close-notify'
                    return False
                incoming.write(encrypted)
                return True

            while True:
                try:
                    tls.do_handshake()
                    drain('handshake-output')
                    break
                except ssl.SSLWantReadError:
                    drain('handshake-output')
                    if not receive():
                        raise ValueError('EOF in owned handshake')
            self.event('TLS-handshake-complete', protocol=tls.version(), cipher=tls.cipher())
            pending = bytearray()
            while True:
                try:
                    data = tls.read(65536)
                    if not data:
                        self.peer_close = 'close-notify'
                        self.event('peer-close-notify')
                        return
                    now = time.monotonic_ns()
                    if len(self.wire) == 1 and self.second_start_ns is None:
                        self.second_start_ns = now
                    self.decrypted.extend(data)
                    pending.extend(data)
                    self.event('decrypted-data', bytes_hex=data.hex())
                    while True:
                        result = decode(pending)
                        if result is None:
                            break
                        command, size = result
                        del pending[:size]
                        self.wire.append(stream.record(command))
                        self.event('complete-command', index=len(self.wire), args_hex=[v.hex() for v in command])
                        if len(self.wire) == 1:
                            if command != [b'PING']:
                                raise ValueError('first command was not PING')
                            tls.write(b'+PONG\r\n')
                            drain('first-PONG-sent')
                            try:
                                tls.unwrap()
                            except ssl.SSLWantReadError:
                                self.event('unwrap-waits-for-peer')
                            count = drain('close-notify-transmitted')
                            if not count:
                                raise ValueError('unwrap emitted no close-notify record')
                            self.notify_ns = time.monotonic_ns()
                            self.event('notify-sent-gate')
                            self.notify_sent.set()
                        elif len(self.wire) == 2:
                            self.second_full_ns = time.monotonic_ns()
                            if self.second_start_ns is None:
                                self.second_start_ns = self.second_full_ns
                            self.event('second-full-request')
                except ssl.SSLWantReadError:
                    drain('TLS-output-after-notify')
                    if not receive():
                        return
                except ssl.SSLEOFError as error:
                    self.peer_close = 'transport-eof-without-close-notify'
                    self.event('TLS-peer-eof', reason=error.reason, message=str(error))
                    return
                except ssl.SSLError as error:
                    self.peer_close = 'TLS-alert:' + str(error.reason)
                    self.event('TLS-peer-error', reason=error.reason, message=str(error))
                    return
        except (OSError, ValueError) as error:
            if not self.stop.is_set():
                self.errors.append(repr(error))
        finally:
            if self.connection:
                self.connection.close()
            self.listener.close()

    def close(self):
        self.thread.join(self.timeout + 1)
        if self.thread.is_alive():
            self.stop.set()
            self.listener.close()
            if self.connection:
                self.connection.close()
            self.thread.join(1)
            if self.thread.is_alive():
                raise RuntimeError('owned MemoryBIO peer failed to stop')


def run(binary, case, assets, timeout):
    peer = Peer(assets, timeout)
    argv = ['redis-cli', '--tls', '--cacert', str(assets / 'ca.crt'), '-h', '127.0.0.1', '-p', str(peer.port)]
    pipe = case == 'pipe-held-input'
    if pipe:
        argv += ['--pipe', '--pipe-timeout', '1']
    else:
        argv += ['-r', '2', '-i', '0.25']
        if case == 'ordinary-with-e':
            argv += ['-e']
        argv += ['PING']
    env = {key: value for key, value in os.environ.items()
           if not key.startswith('REDISCLI_') and key not in ('FAKETTY', 'FAKETTY_WITH_PROMPT', 'RUST_BACKTRACE')}
    env.update(LC_ALL='C', TERM='dumb', RUST_BACKTRACE='0')
    process = None
    expired = False
    input_events = []
    try:
        process = subprocess.Popen(argv, executable=str(binary), stdin=subprocess.PIPE if pipe else subprocess.DEVNULL,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, restore_signals=True)
        if pipe:
            process.stdin.write(PING)
            process.stdin.flush()
            input_events.append(dict(event='first-input-sent', time_ns=time.monotonic_ns()))
            if not peer.notify_sent.wait(timeout):
                raise RuntimeError('peer did not reach notify-sent gate')
            try:
                process.stdin.write(PING)
                process.stdin.flush()
                input_events.append(dict(event='second-input-released-after-notify', time_ns=time.monotonic_ns()))
            except BrokenPipeError:
                input_events.append(dict(event='child-closed-stdin-before-second-input', time_ns=time.monotonic_ns()))
            try:
                process.stdin.close()
            except BrokenPipeError:
                pass
            process.stdin = None
        try:
            out, err = process.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            expired = True
            process.kill()
            out, err = process.communicate(timeout=2)
    finally:
        if process and process.poll() is None:
            process.kill()
            process.communicate(timeout=2)
        peer.close()
    sequencing_valid = (peer.notify_ns is not None and peer.second_start_ns is not None and
                        peer.second_full_ns is not None and peer.notify_ns < peer.second_start_ns <= peer.second_full_ns)
    pipe_wire_valid = False
    echo_marker = None
    if pipe and len(peer.wire) == 3:
        values = [bytes.fromhex(value) for value in peer.wire[-1]['args_hex']]
        if len(values) == 2 and values[0] == b'ECHO' and len(values[1]) == 20:
            echo_marker = values[1]
            pipe_wire_valid = (peer.wire[:2] == [stream.record([b'PING'])] * 2 and
                               bytes(peer.decrypted) == PING * 2 + b'\r\n' + stream.resp_command(values))
    if pipe:
        expected_application = ((out, err, process.returncode) ==
                                (b'All data transferred. Waiting for the last reply...\n', b'', 1)
                                and pipe_wire_valid and not expired)
    else:
        expected_application = ((out, err, process.returncode, peer.wire) ==
                                (b'PONG\n', b'Error: Server closed the connection\n', 1,
                                 [stream.record([b'PING']), stream.record([b'PING'])]))
    outcome = ('second-full-request-received-then-read-EOF' if len(peer.wire) >= 2
               else 'read-EOF-before-second-request-observed')
    return dict(stdout=out, stderr=err, status=process.returncode, timeout=expired, wire=peer.wire,
                decrypted_bytes_hex=bytes(peer.decrypted).hex(), peer_close=peer.peer_close,
                notify_sent_ns=peer.notify_ns, second_request_first_byte_ns=peer.second_start_ns,
                second_request_complete_ns=peer.second_full_ns,
                notify_sent_before_second_request=sequencing_valid, application_expectation_valid=expected_application,
                pipe_known_wire_valid=pipe_wire_valid, random_echo_marker_hex=echo_marker.hex() if echo_marker is not None else None,
                actual_observed_outcome=outcome, input_events=input_events, events=peer.events, fixture_errors=peer.errors,
                random_sentinel_policy='Any pipe ECHO marker is retained raw; no random byte-equality claim')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('reference', 'candidate', 'artifacts'):
        parser.add_argument('--' + name, type=pathlib.Path, required=True)
    parser.add_argument('--cert-assets', type=pathlib.Path, default=stream.DEFAULT_ASSETS)
    parser.add_argument('--timeout', type=float, default=5)
    parser.add_argument('--with-pipe', action='store_true')
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error('timeout must be positive')
    args.artifacts.mkdir(parents=True, exist_ok=True)
    root = pathlib.Path(tempfile.mkdtemp(prefix='run-', dir=args.artifacts.resolve()))
    assets = root / 'certs'
    assets.mkdir()
    for name in ('ca.crt', 'server.crt', 'server.key'):
        shutil.copyfile(args.cert_assets / name, assets / name)
    binaries = {}
    for role in ('reference', 'candidate'):
        path = getattr(args, role).resolve()
        snapshot = root / (role + '.binary')
        shutil.copyfile(path, snapshot)
        snapshot.chmod(0o755)
        binaries[role] = dict(original=str(path), snapshot=str(snapshot), sha256=hashlib.sha256(snapshot.read_bytes()).hexdigest())
    resource.setrlimit(resource.RLIMIT_CORE, (0, resource.getrlimit(resource.RLIMIT_CORE)[1]))
    rows = []
    ordinary_source_valid = True
    names = ['ordinary-without-e', 'ordinary-with-e'] + (['pipe-held-input'] if args.with_pipe else [])
    for case in names:
        if case == 'pipe-held-input' and not ordinary_source_valid:
            raise RuntimeError('pipe blocked: ordinary source sequencing/expectations not established')
        directory = root / case
        directory.mkdir()
        captures = {}
        for role in ('reference', 'candidate'):
            capture = run(binaries[role]['snapshot'], case, assets, args.timeout)
            captures[role] = capture
            for channel in ('stdout', 'stderr'):
                (directory / (role + '.' + channel)).write_bytes(capture[channel])
            (directory / (role + '.json')).write_text(json.dumps({k: v for k, v in capture.items() if k not in ('stdout', 'stderr')}, indent=2) + '\n')
        source_valid = (captures['reference']['application_expectation_valid'] and
                        captures['reference']['notify_sent_before_second_request'] and not captures['reference']['fixture_errors'] and
                        captures['reference']['peer_close'] == 'transport-eof-without-close-notify')
        if case != 'pipe-held-input':
            ordinary_source_valid = ordinary_source_valid and source_valid
        sequencing_valid = all(c['notify_sent_before_second_request'] for c in captures.values())
        exact_fields = ('stdout', 'stderr', 'status', 'timeout', 'peer_close')
        if case != 'pipe-held-input':
            exact_fields += ('wire', 'decrypted_bytes_hex')
        pipe_wire_equal = (case != 'pipe-held-input' or all(c['pipe_known_wire_valid'] for c in captures.values()))
        differences = [key for key in exact_fields if captures['reference'][key] != captures['candidate'][key]]
        passed = source_valid and sequencing_valid and pipe_wire_equal and not differences and all(not c['fixture_errors'] for c in captures.values())
        row = dict(case=case, source_expectations_valid=source_valid, sequencing_valid=sequencing_valid,
                   classification=('held-invalid-sequencing-outside-healthy-evidence' if not sequencing_valid else
                                   'held-invalid-fixture-or-source-expectation' if not source_valid else 'valid-source-sequenced-comparison'),
                   known_wire_semantics_equal=pipe_wire_equal,
                   exact_difference_fields=differences, passed=passed,
                   observed_outcomes={role: capture['actual_observed_outcome'] for role, capture in captures.items()})
        rows.append(row)
        print(('PASS ' if passed else 'HELD ' if not sequencing_valid else 'FAIL ') + case + ' ' + ','.join(differences) + ('' if pipe_wire_equal else ' pipe-known-wire-shape'), flush=True)
    (root / 'summary.json').write_text(json.dumps(dict(source=stream.PIN + ':hiredis redisSSLWrite/cliReadReply/pipeMode',
                                                     binaries=binaries, cases=rows,
                                                     scope='MemoryBIO public close_notify only; no fatal alert emitter or production changes',
                                                     timing_policy='Ordering predicates retained; no timing byte-equality claim; held sequencing never counted healthy'), indent=2) + '\n')
    print('ARTIFACTS ' + str(root), flush=True)
    return int(not rows or any(not row['passed'] for row in rows))


if __name__ == '__main__':
    raise SystemExit(main())
