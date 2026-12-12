#!/usr/bin/env python3
"""Pinned plain --pipe EOF drain and delayed-marker fixtures; test only.

Source: Redis 666220065 src/redis-cli.c:9632-9783 and hiredis.c:1066.
Run Linux --source-only first; native Windows Python 3.13 --candidate requires
that accepted source summary and its exact SHA. No normalization: retain full
random ECHO bytes but compare their declared 20-byte semantics separately from
exact deterministic request framing, stdout, stderr and native status.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import shutil
import socket
import subprocess
import sys
import threading
import time
import unittest

PIN = '666220065b7cd5073fde6d176dbd278b510c263c'
REFERENCE_SHA = '295ffaf0bcb64dccdd61023f8b9bf7ccbc1efea269e1db61bb12c5d5f62336cb'
PING = b'*1\r\n$4\r\nPING\r\n'
ECHO_PREFIX = b'\r\n*2\r\n$4\r\nECHO\r\n$20\r\n'
TRANSFER = b'All data transferred. Waiting for the last reply...\n'
CASES = ('buffered-eof', 'delayed-marker')
EXPECTED = {
    'buffered-eof': (1, TRANSFER, b'ERR owned\n'),
    'delayed-marker': (0, TRANSFER+b'Last reply received from server.\nerrors: 0, replies: 1\n', b''),
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def exact(stream, count):
    data = bytearray()
    while len(data) < count:
        chunk = stream.read(count-len(data))
        if not chunk:
            raise ValueError('incomplete fixture RESP body')
        data.extend(chunk)
    return bytes(data)


class Recorder:
    def __init__(self, stream):
        self.stream, self.raw = stream, bytearray()

    def read(self, count):
        value = self.stream.read(count)
        self.raw.extend(value)
        return value

    def readline(self, bound):
        value = self.stream.readline(bound)
        self.raw.extend(value)
        return value


def request(stream):
    line = stream.readline(128)
    if not line:
        return None, b''
    prefix = b''
    if line == b'\r\n':
        prefix, line = line, stream.readline(128)
    if not line.startswith(b'*') or not line.endswith(b'\r\n'):
        raise ValueError('invalid fixture RESP array')
    count = int(line[1:-2])
    if not 1 <= count <= 2:
        raise ValueError('unexpected fixture arity')
    values = []
    for _ in range(count):
        line = stream.readline(128)
        if not line.startswith(b'$') or not line.endswith(b'\r\n'):
            raise ValueError('invalid fixture RESP bulk length')
        length = int(line[1:-2])
        if not 0 <= length <= 65536:
            raise ValueError('fixture bulk bound')
        value = exact(stream, length)
        if exact(stream, 2) != b'\r\n':
            raise ValueError('invalid fixture RESP trailer')
        values.append(value)
    return values, prefix


class Peer:
    def __init__(self, case):
        self.case = case
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen(1)
        self.listener.settimeout(.05)
        self.port = self.listener.getsockname()[1]

    def start(self):
        self.stop = threading.Event()
        self.active = None
        self.record = dict(commands_hex=[], raw_hex='', marker_hex=None, known_wire_valid=False,
                           response_hex='', response_sent=False, halfclose_write=False,
                           server_reset_injected=False, close_kind=None, trailing_client_hex='',
                           events=[], errors=[])
        self.worker = threading.Thread(target=self.serve, daemon=True)
        self.worker.start()

    def event(self, event):
        self.record['events'].append(dict(event=event, monotonic_ns=time.monotonic_ns()))

    def serve(self):
        reader = None
        try:
            deadline = time.monotonic()+5
            while not self.stop.is_set():
                try:
                    conn, _ = self.listener.accept()
                    break
                except TimeoutError:
                    if time.monotonic() >= deadline:
                        raise TimeoutError('owned accept deadline')
            else:
                return
            self.active = conn
            with conn, conn.makefile('rb') as stream:
                conn.settimeout(5)
                reader = Recorder(stream)
                ping, preface = request(reader)
                self.record['commands_hex'].append([v.hex() for v in ping or []])
                if ping != [b'PING'] or preface:
                    raise ValueError('expected complete PING first')
                self.event('ping-complete')
                echo, preface = request(reader)
                self.record['commands_hex'].append([v.hex() for v in echo or []])
                if echo is None or len(echo) != 2 or echo[0] != b'ECHO' or len(echo[1]) != 20 or preface != b'\r\n':
                    raise ValueError('expected EOF ECHO with exact 20-byte opaque marker')
                marker = echo[1]
                self.record['marker_hex'] = marker.hex()
                self.record['known_wire_valid'] = bytes(reader.raw) == PING+ECHO_PREFIX+marker+b'\r\n'
                if not self.record['known_wire_valid']:
                    raise ValueError('deterministic raw wire framing mismatch')
                self.event('eof-echo-complete')
                if self.case == 'buffered-eof':
                    response = b'-ERR owned\r\n+OK\r\n'
                else:
                    self.event('delay-start')
                    if self.stop.wait(1.4):
                        return
                    self.event('delay-finished')
                    response = b'+PONG\r\n$20\r\n'+marker+b'\r\n'
                self.record['response_hex'] = response.hex()
                conn.sendall(response)
                self.record['response_sent'] = True
                self.event('response-sent')
                if self.case == 'buffered-eof':
                    conn.shutdown(socket.SHUT_WR)
                    self.record['halfclose_write'] = True
                    self.event('orderly-write-halfclose')
                # Keep the read half open; no SO_LINGER/RST/signal injection.
                try:
                    while True:
                        tail = reader.read(4096)
                        if not tail:
                            self.record['close_kind'] = 'client-eof'
                            break
                        self.record['trailing_client_hex'] += tail.hex()
                except ConnectionResetError as error:
                    self.record['close_kind'] = 'observed-client-reset'
                    self.record['client_reset_errno'] = error.errno
        except Exception as error:
            if not self.stop.is_set():
                self.record['errors'].append(repr(error))
        finally:
            if reader is not None:
                self.record['raw_hex'] = bytes(reader.raw).hex()
            self.active = None

    def finish(self):
        self.stop.set()
        self.worker.join(2)
        forced = self.worker.is_alive()
        if forced and self.active is not None:
            try:
                self.active.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            self.active.close()
            self.worker.join(1)
        self.record['worker_stopped'] = not self.worker.is_alive()
        self.record['forced_socket_cleanup'] = forced
        if not self.record['worker_stopped']:
            self.record['errors'].append('owned worker deadline')
        return self.record

    def close(self):
        self.listener.close()


def status_record(code):
    return dict(raw_returncode=code,
                windows_dword=(code & 0xffffffff) if os.name == 'nt' else None,
                posix_signal=-code if os.name == 'posix' and code < 0 else None)


def assertions(case, record):
    status, stdout, stderr = EXPECTED[case]
    peer = record['peer']
    checks = dict(status=record['status']['raw_returncode'] == status,
                  stdout=record['stdout_hex'] == stdout.hex(), stderr=record['stderr_hex'] == stderr.hex(),
                  no_timeout=not record['timeout'], wire_shape=peer['known_wire_valid'],
                  marker20=peer['marker_hex'] is not None and len(bytes.fromhex(peer['marker_hex'])) == 20,
                  response_sent=peer['response_sent'], no_trailing_client=peer['trailing_client_hex'] == '',
                  no_fixture_error=peer['errors'] == [], worker_stopped=peer['worker_stopped'],
                  no_forced_cleanup=not peer['forced_socket_cleanup'], orderly_client_close=peer['close_kind'] == 'client-eof')
    if case == 'buffered-eof':
        checks['orderly_peer_halfclose'] = peer['halfclose_write'] and not peer['server_reset_injected']
    else:
        times = {e['event']: e['monotonic_ns'] for e in peer['events']}
        checks['delay_semantic'] = ('delay-start' in times and 'delay-finished' in times and
                                    times['delay-finished']-times['delay-start'] >= 1_400_000_000)
    return checks


def capture(binary, peer, folder, role, timeout):
    peer.start()
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith('REDISCLI_')
           and k not in ('FAKETTY', 'FAKETTY_WITH_PROMPT', 'LD_PRELOAD')}
    env.update(LC_ALL='C', LANG='C', TERM='dumb')
    argv = ['redis-cli', '-h', '127.0.0.1', '-p', str(peer.port), '--pipe', '--pipe-timeout', '3']
    proc = subprocess.Popen(argv, executable=str(binary), stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    expired = False
    started = time.monotonic_ns()
    try:
        stdout, stderr = proc.communicate(PING, timeout=timeout)
    except subprocess.TimeoutExpired:
        expired = True
        proc.kill()  # Only the owned CLI PID/handle; this mode spawns threads, not child processes.
        stdout, stderr = proc.communicate(timeout=2)
    observed = peer.finish()
    record = dict(status=status_record(proc.returncode), timeout=expired, owned_pid=proc.pid,
                  stdout_hex=stdout.hex(), stderr_hex=stderr.hex(), peer=observed,
                  elapsed_ns=time.monotonic_ns()-started,
                  echo_randomness='Raw 20 bytes retained; not normalized or asserted equal across processes')
    record['assertions'] = assertions(peer.case, record)
    record['passed'] = all(record['assertions'].values())
    for channel, data in [('stdout', stdout), ('stderr', stderr)]:
        (folder/(role+'.'+channel)).write_bytes(data)
    (folder/(role+'.json')).write_text(json.dumps(record, indent=2)+'\n')
    return record


def deterministic_equal(a, b):
    return (a['status']['raw_returncode'] == b['status']['raw_returncode'] and
            all(a[k] == b[k] for k in ('stdout_hex', 'stderr_hex', 'timeout')) and
            a['peer']['known_wire_valid'] and b['peer']['known_wire_valid'])


class GuardTests(unittest.TestCase):
    def test_binary_marker_framing_keeps_crlf_nul_ff(self):
        marker = b'\x00\xff\r\n'+bytes(range(16))
        reader = Recorder(io.BytesIO(PING+ECHO_PREFIX+marker+b'\r\n'))
        self.assertEqual(request(reader), ([b'PING'], b''))
        self.assertEqual(request(reader), ([b'ECHO', marker], b'\r\n'))
        self.assertEqual(bytes(reader.raw), PING+ECHO_PREFIX+marker+b'\r\n')

    def test_truncation_is_fixture_failure(self):
        with self.assertRaises(ValueError):
            request(Recorder(io.BytesIO(b'*1\r\n$4\r\nPIN')))

    def test_timeout_or_extra_eof_diagnostic_never_source_pass(self):
        a = dict(status={'raw_returncode': 1}, stdout_hex=TRANSFER.hex(), stderr_hex=b'ERR owned\n'.hex(), timeout=False,
                 peer=dict(known_wire_valid=True))
        b = dict(a, stderr_hex=b'ERR owned\nError reading replies from server\n'.hex())
        self.assertFalse(deterministic_equal(a, b))
        self.assertFalse(deterministic_equal(a, dict(a, timeout=True)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path)
    parser.add_argument('--source-only', action='store_true')
    parser.add_argument('--candidate', type=Path)
    parser.add_argument('--candidate-sha256')
    parser.add_argument('--source-baseline', type=Path)
    parser.add_argument('--source-baseline-sha256')
    parser.add_argument('--artifacts', type=Path)
    parser.add_argument('--timeout', type=float, default=8)
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    if args.self_test:
        result = unittest.TextTestRunner().run(unittest.defaultTestLoader.loadTestsFromTestCase(GuardTests))
        return int(not result.wasSuccessful())
    if args.artifacts is None or not 5 <= args.timeout <= 8:
        parser.error('fresh --artifacts and timeout5..8 required')
    if args.source_only:
        if args.reference is None or os.name != 'posix' or sha(args.reference.read_bytes()) != REFERENCE_SHA:
            parser.error('source-only requires pinned Linux reference binary')
        binary_source, expected_sha, baseline = args.reference, REFERENCE_SHA, None
    else:
        if os.name != 'nt' or sys.version_info[:2] != (3, 13):
            parser.error('candidate harness AND listener must run in native Windows Python3.13')
        if any(v is None for v in (args.candidate, args.candidate_sha256, args.source_baseline, args.source_baseline_sha256)):
            parser.error('candidate hash and accepted source summary/hash required')
        data = args.source_baseline.read_bytes()
        if sha(data) != args.source_baseline_sha256:
            parser.error('source summary SHA mismatch')
        baseline = json.loads(data)
        if baseline['manifest']['source_pin'] != PIN or not baseline['source_expectations_valid']:
            parser.error('invalid source baseline')
        if any(not r['reference_self_deterministic_equal'] for r in baseline['results']):
            parser.error('invalid source self baseline')
        binary_source, expected_sha = args.candidate, args.candidate_sha256
    args.artifacts.mkdir(parents=True, exist_ok=False)
    root = args.artifacts.resolve()
    binary = root/('reference.binary' if args.source_only else 'candidate.exe')
    shutil.copyfile(binary_source, binary)
    binary.chmod(0o555)
    if sha(binary.read_bytes()) != expected_sha:
        raise ValueError('immutable executable snapshot SHA mismatch')
    tool = Path(__file__).read_bytes()
    (root/'tool.snapshot.py').write_bytes(tool)
    manifest = dict(source_pin=PIN, binary_sha256=expected_sha, tool_sha256=sha(tool),
                    runtime=dict(os_name=os.name, system=platform.system(), python=sys.version,
                                 executable=sys.executable), timeout_seconds=args.timeout,
                    source_baseline_sha256=args.source_baseline_sha256,
                    policies='Exact deterministic bytes/status; raw random ECHO and timing separately retained; no transport/TLS/signal injection')
    (root/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    rows = []
    for case in CASES:
        folder = root/case
        folder.mkdir()
        peer = Peer(case)
        try:
            if args.source_only:
                reference = capture(binary, peer, folder, 'reference', args.timeout)
                repeat = capture(binary, peer, folder, 'reference-self', args.timeout)
                row = dict(case=case, reference=reference, reference_self=repeat,
                           source_expectations_valid=reference['passed'] and repeat['passed'],
                           reference_self_deterministic_equal=deterministic_equal(reference, repeat))
                row['passed'] = row['source_expectations_valid'] and row['reference_self_deterministic_equal']
            else:
                candidate = capture(binary, peer, folder, 'candidate', args.timeout)
                reference = next(r['reference'] for r in baseline['results'] if r['case'] == case)
                row = dict(case=case, candidate=candidate,
                           deterministic_source_equal=deterministic_equal(reference, candidate))
                row['passed'] = candidate['passed'] and row['deterministic_source_equal']
            rows.append(row)
            print(('PASS ' if row['passed'] else 'FAIL ')+case, flush=True)
        finally:
            peer.close()
    summary = dict(manifest=manifest, results=rows, passed=all(r['passed'] for r in rows))
    if args.source_only:
        summary['source_expectations_valid'] = summary['passed']
    (root/'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
    print('ARTIFACTS '+str(root), flush=True)
    return int(not summary['passed'])


if __name__ == '__main__':
    raise SystemExit(main())
