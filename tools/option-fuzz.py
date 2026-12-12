#!/usr/bin/env python3
"""Pinned redis-cli argv/state audit. Exact bytes, controlled argv[0], no normalization.

All source parseOptions spellings are inventoried from pinned git objects. Parser
projections use trailing --help; selected cases observe a controlled RESP peer.
Crashes/timeouts are NEVER passes, even if both executables do the same thing.
Only this tool and the input report are owned by the input implementation agent.
"""
from __future__ import annotations
import argparse
import dataclasses
import hashlib
import json
import os
from pathlib import Path
import re
import select
import socket
import subprocess
import tempfile
import threading
import time

PIN = '666220065b7cd5073fde6d176dbd278b510c263c'
TLS_FLAGS = set('''--tls --sni --cacertdir --cacert --cert --key --tls-ciphers
--insecure --no-verify-hostname --tls-expected-peer-name --tls-ciphersuites --tls-groups'''.split())
VALUES = {
    '-h': b'127.0.0.1', '-p': b'6379', '-t': b'0.25', '-s': b'/tmp/not-used-help.sock',
    '-r': b'2', '-i': b'0.000001', '-n': b'2', '-a': b'pw', '--pass': b'pw',
    '--user': b'user', '-u': b'redis://user:pw@127.0.0.1:6379/2', '-X': b'tag',
    '--latency-percentiles': b'50,99.9', '--vset-recall': b'key',
    '--vset-recall-ele': b'1', '--vset-recall-count': b'1', '--vset-recall-ef': b'1',
    '--lru-test': b'1', '--pattern': b'*', '--count': b'10',
    '--quoted-pattern': b'"*:\\x32"', '--intrinsic-latency': b'0', '--rdb': b'file.rdb',
    '--functions-rdb': b'file.rdb', '--pipe-timeout': b'1', '--memkeys-samples': b'5',
    '--keystats-samples': b'5', '--cursor': b'0', '--top': b'10', '--eval': b'file.lua',
    '-d': b'|', '-D': b'END', '--cluster': b'help', '--cluster-replicas': b'1',
    '--cluster-master-id': b'id', '--cluster-from': b'from', '--cluster-to': b'to',
    '--cluster-from-user': b'user', '--cluster-from-pass': b'pw',
    '--cluster-weight': b'node=1', '--cluster-slots': b'1', '--cluster-timeout': b'1000',
    '--cluster-pipeline': b'10', '--cluster-threshold': b'2.0', '--test_hint': b'GET ',
    '--test_hint_file': b'file.txt', '--name': b'name', '--sni': b'localhost',
    '--cacertdir': b'/tmp', '--cacert': b'ca.crt', '--cert': b'client.crt',
    '--key': b'client.key', '--tls-ciphers': b'DEFAULT', '--tls-ciphersuites': b'TLS_AES_128_GCM_SHA256',
    '--tls-groups': b'X25519', '--tls-expected-peer-name': b'localhost', '--show-pushes': b'yes',
}
NUMERIC = set('''-p -t -r -i -n --count --pipe-timeout --memkeys-samples --keystats-samples
--cursor --top --cluster-replicas --cluster-slots --cluster-timeout --cluster-pipeline
--cluster-threshold --intrinsic-latency --lru-test --vset-recall-ele --vset-recall-count --vset-recall-ef'''.split())

@dataclasses.dataclass
class Case:
    name: str
    argv: list[bytes]
    expected: str = 'exit-0'
    options: list[str] = dataclasses.field(default_factory=list)
    peer: bool = False
    stdin_gate: bool = False
    delivery: str = 'communicate'
    deadline_seconds: float | None = None
    wire_expectation: str | None = None
    stdin: bytes = b''
    env: dict[str, bytes] = dataclasses.field(default_factory=dict)
    category: str = 'deterministic'

    def manifest(self):
        return {**dataclasses.asdict(self), 'argv': [v.hex() for v in self.argv],
                'stdin': self.stdin.hex(), 'env': {k: v.hex() for k, v in self.env.items()}}


def inventory(source: Path):
    text = subprocess.run(['git', '-C', str(source), 'show', PIN + ':src/redis-cli.c'],
                          check=True, capture_output=True, timeout=10).stdout.decode()
    start = text.index('static int parseOptions(int argc, char **argv) {')
    body = text[start:text.index('static void parseEnv(void) {', start)]
    flags = sorted(set(re.findall(r'!strcmp\(argv\[i\],\s*"([^"]+)"\)', body)))
    if len(flags) != 105:
        raise RuntimeError(f'expected pinned 105 option spellings, got {len(flags)}; inspect inventory')
    return flags, hashlib.sha256(body.encode()).hexdigest()


def build_cases(flags: list[str]):
    cases = []
    def add(name, argv, expected='exit-0', **kw):
        argv = [v.encode() if isinstance(v, str) else v for v in argv]
        used = [f for f in flags if f.encode() in argv]
        cases.append(Case(name, argv, expected, used, **kw))
    for flag in flags:
        value = [VALUES[flag]] if flag in VALUES else []
        add('consume-help/' + flag, [flag, *value, '--help'])
        add('help-first/' + flag, ['--help', flag, *value])
        add('version-first/' + flag, ['--version', flag, *value])
        if flag in VALUES:
            add('missing/' + flag, [flag], 'exit-0' if flag == '-h' else 'exit-1')
            add('consume-option-as-value/' + flag, [flag, '--version', '--help'], 'derive-parser')
    conflicts = [
        ['-2', '-3'], ['-c', '-s', '/tmp/unused.sock'], ['-x', '-X', 'tag'], ['-4', '-6'],
        ['--rdb', 'a', '--functions-rdb', 'b'], ['--ldb'], ['--ldb-sync-mode'],
        ['--cluster-weight', 'a=1', '--cluster-weight', 'b=2'], ['--cluster', 'help', '--cluster', 'help'],
        ['--tls-expected-peer-name', 'host', '--insecure'],
        ['--tls-expected-peer-name', 'host', '--no-verify-hostname'],
    ]
    for index, argv in enumerate(conflicts):
        add(f'conflict/{index}', argv, 'exit-1')
        add(f'conflict-bypassed-by-help/{index}', [*argv, '--help'], 'derive-parser')
        add(f'conflict-help-first/{index}', ['--help', *argv])
    numbers = [b'', b'0', b'-0', b'+1', b' 1', b'\x0b1', b'1tail', b'1e+', b'0x1p-2',
               b'-1', b'65536', b'4294967297', b'9223372036854775808', b'-9223372036854775809',
               b'18446744073709551616', b'1 ', b'\xff', b'--help']
    for flag in sorted(NUMERIC):
        for index, value in enumerate(numbers):
            add(f'numeric/{flag}/{index}', [flag, value, '--help'], 'derive-parser',
                category='c-float-to-integer-overflow' if flag in ('-i','-t') and index in (12,13,14) else 'deterministic')
    for flag in ['-t', '-i', '--cluster-threshold']:
        for value in [b'nan', b'nan(payload)', b'inf', b'-inf', b'1e9999', b'-1e9999']:
            add(f'exception-numeric/{flag}/{value.decode()}', [flag, value, '--help'],
                'observe-exception', category='numeric-exception-or-cast-ub')
    for index, value in enumerate([b'', b'0', b'100', b'50,99.9', b',', b'50,', b'NaN', b'inf',
                                   b'-1', b'101', b'0x1p2', b' 50', b'50 ', b'\xff']):
        add(f'percentile/{index}', ['--latency-percentiles', value, '--help'], 'derive-parser')
    for index, uri in enumerate([
        b'redis://', b'REDIS://', b'rediss://', b'http://x', b'redis://:pw@', b'redis://user:@',
        b'redis://@', b'redis://:p%00x@', b'redis://u%ff:p%80@', b'redis://u%@:pw@',
        b'redis://p%@', b'redis://p%a@', b'redis://p%zz@', b'redis://[::1]:0/2',
        b'redis://[::1]/-2', b'redis://:65536', b'redis://host:1tail/2tail',
        b'redis://host:4294967297', b'redis://host/path:123', b'redis://[bad',
    ]):
        add(f'uri-help/{index}', ['-u', uri, '--help'], 'derive-parser')
    fatal = [ ['--bad-option'], ['-p', '65536'], ['-t', 'nan'], ['-u', 'bad://'],
              ['--quoted-pattern', '"unterminated'], ['--cursor', '-1'],
              ['--latency-percentiles', '101'], ['--memkeys-samples', '-1'],
              ['-2', '-3'], ['-x', '-X', 'tag'], ['-4', '-6'], ['--ldb'],
              ['--rdb', 'a', '--functions-rdb', 'b'],
              ['--cluster-weight', 'a=1', '--cluster-weight', 'b=2'],
              ['--tls-expected-peer-name', 'host', '--insecure'] ]
    add('warning-fatal-minimal', ['--show-pushes', 'maybe', '--bad-option'], 'exit-1')
    add('warning-port-minimal', ['--show-pushes', 'maybe', '-p', '65536'], 'exit-1')
    add('warning-before-blocking-cluster-stdin', ['--show-pushes', 'maybe', '-x', '--cluster', 'help'], 'exit-1', stdin_gate=True)
    for index, tail in enumerate(fatal):
        add(f'push-warning-before-fatal/{index}', ['--show-pushes', b'\xffbad', *tail], 'exit-1')
        add(f'push-warning-before-help/{index}', ['--show-pushes', b'\xffbad', '--help', *tail])
    for value in [b'', b'yes', b'YESgarbage', b'no', b'Nope', b'maybe', b'\xff']:
        add('show-pushes-help/' + value.hex(), ['--show-pushes', value, '--help'])
        add('show-pushes-version/' + value.hex(), ['--show-pushes', value, '--version'])
    for index, value in enumerate([b'--', b'-p6379', b'-hhost', b'-xe', b'--raw=true']):
        add(f'unknown-syntax/{index}', [value], 'exit-1')
    for index, argv in enumerate([
        ['-a', 'pw', '--help'], ['-a', '', '--help'], ['-a', 'pw', '--version'],
        ['-a', 'pw', '-x', '-X', 'tag'], ['-a', 'pw', '--ldb'],
        ['-a', 'pw', '-2', '-3'], ['--show-pushes', 'maybe', '-a', 'pw', '-2', '-3'],
        ['--show-pushes', 'maybe', '--show-pushes', 'later', '--bad-option'],
        ['--ldb', '--eval', 'file.lua', '--help'], ['--eval', 'file.lua', '--ldb', '--help'],
        ['-a', b'\xffpw', '--no-auth-warning', '--help'], [b'--\xff'],
    ]): add(f'ordering/{index}', argv, 'derive-parser')
    # Wire placeholders are substituted using the SAME owned endpoint for both binaries.
    wire = [
        ('askpass', ['--askpass', 'PING']),
        ('askpass-stdin-last', ['--askpass', '-x', 'ECHO']),
        ('from-askpass-stdin-last', ['--cluster-from-askpass', '-x', 'ECHO']),
        ('ping', ['PING']), ('raw-bytes', ['ECHO', b'\xffa\x80']),
        ('quoted-binary', ['--quoted-input', 'ECHO', b'"a\\x00\\xffb"']),
        ('stdin-last', ['-x', 'ECHO']), ('stdin-tag-nul', ['--quoted-input', '-X', 'tag', 'ECHO', b'"tag\\x00tail"']),
        ('auth-bytes', ['--no-auth-warning', '--user', b'\xffu', '-a', b'\x80p', 'PING']),
        ('auth-empty', ['-a', '', 'PING']), ('database-prefix', ['-n', '2tail', 'PING']),
        ('name', ['--name', b'\xffname', 'PING']), ('resp3', ['-3', 'PING']),
        ('json-implied-resp3', ['--json', 'PING']), ('json-resp2', ['--json', '-2', 'PING']),
        ('repeat-2', ['-r', '2tail', 'PING']), ('repeat-0', ['-r', '0', 'PING']),
        ('raw-separators', ['--raw', '-d', b'\xff|', '-D', b'\x80END', 'ARRAY']),
        ('output-last', ['--csv', '--json', '--raw', 'ARRAY']),
        ('command-stops-options', ['ECHO', '--version']),
        ('warning-command', ['--show-pushes', 'maybe', 'PING']),
        ('uri-nul-auth', ['--no-auth-warning', '-u', b'redis://u%00x:p%00y@127.0.0.1:{PORT}/2', 'PING']),
        ('uri-empty-user-stale', ['--user', 'stale', '--no-auth-warning', '-u', b'redis://:pw@127.0.0.1:{PORT}', 'PING']),
        ('uri-clears-auth', ['-a', 'stale', '-u', b'redis://@127.0.0.1:{PORT}', 'PING']),
        ('uri-env-fallback', ['-u', b'redis://@127.0.0.1:{PORT}', 'PING']),
    ]
    for size in (4095, 4096, 8191, 8192, 16384):
        payload = bytes((i * 37 + 128) % 256 for i in range(size))
        for password_flag in ('--askpass', '--cluster-from-askpass'):
            for mode in ('x', 'X'):
                argv = [password_flag, '-x', 'ECHO'] if mode == 'x' else [password_flag, '-X', 'tag', 'ECHO', 'tag']
                for delivery in ('communicate', 'after-connect-password', 'after-connect-4k'):
                    add(f'boundary/{password_flag}/{mode}/{size}/{delivery}', argv,
                        peer=True, stdin=b'pw\n' + payload, delivery=delivery)
    add('interval/wrap32-zero', ['-i', '4294.967296', '-r', '2', 'PING'], peer=True, deadline_seconds=1.0)
    add('interval/submicrosecond', ['-i', '0.0000009', '-r', '2', 'PING'], peer=True, deadline_seconds=1.0)
    for password_flag in ('--askpass', '--cluster-from-askpass'):
        for delivery in ('communicate', 'after-connect-password'):
            add(f'pipe-prefetch/{password_flag}/{delivery}', [password_flag, '--pipe'],
                peer=True, stdin=b'pw\n*1\r\n$4\r\nPING\r\n', delivery=delivery,
                category='nondeterministic-pipe-sentinel',
                wire_expectation='pipe-empty' if delivery == 'communicate' else 'pipe-one-ping')
    for name, argv in wire:
        add('wire/' + name, argv, peer=True, stdin=b'pw\npayload' if 'askpass' in name else b'\xffstdin\x00tail',
            env={'REDISCLI_AUTH': b'\xffenv'} if name == 'uri-env-fallback' else {})
    return cases


class Peer:
    """One owned listener shared by reference/candidate; ordered RESP transcripts."""
    def __init__(self):
        self.listener = socket.socket()
        self.listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen()
        self.listener.settimeout(.05)
        self.port = self.listener.getsockname()[1]
        self.stop = threading.Event()
        self.connected = threading.Event()
        self.commands = []
        self.received = bytearray()
        self.errors = []
        self.worker = None

    def start(self):
        self.stop.clear()
        self.connected.clear()
        self.commands = []
        self.received = bytearray()
        self.errors = []
        self.worker = threading.Thread(target=self.serve, daemon=True)
        self.worker.start()

    def finish(self):
        self.stop.set()
        self.worker.join(timeout=2)
        if self.worker.is_alive():
            raise RuntimeError('owned peer failed to stop')
        return {'commands': [[v.hex() for v in row] for row in self.commands], 'received_hex': self.received.hex(), 'errors': self.errors}

    def serve(self):
        while not self.stop.is_set():
            try:
                conn, _ = self.listener.accept()
            except socket.timeout:
                continue
            except OSError as error:
                if not self.stop.is_set(): self.errors.append(repr(error))
                break
            try:
                self.connected.set()
                conn.settimeout(.1)
                data = b''
                while not self.stop.is_set():
                    try: block = conn.recv(65536)
                    except socket.timeout: continue
                    if not block: break
                    data += block
                    self.received.extend(block)
                    while data:
                        parsed = self.frame(data)
                        if parsed is None: break
                        argv, consumed = parsed
                        data = data[consumed:]
                        if not argv: continue  # Redis ignores a standalone CRLF. Raw bytes retained.
                        self.commands.append(argv)
                        name = argv[0].upper() if argv else b''
                        if name == b'ECHO' and len(argv) == 2:
                            value = argv[1]; reply = b'$' + str(len(value)).encode() + b'\r\n' + value + b'\r\n'
                        elif name == b'PING': reply = b'+PONG\r\n'
                        elif name == b'HELLO': reply = b'*4\r\n$6\r\nserver\r\n$5\r\nredis\r\n$7\r\nversion\r\n$11\r\n255.255.255\r\n'
                        elif name == b'ARRAY': reply = b'*2\r\n$1\r\na\r\n$1\r\nb\r\n'
                        else: reply = b'+OK\r\n'
                        conn.sendall(reply)
            except Exception as error:
                if not self.stop.is_set(): self.errors.append(repr(error))
            finally:
                conn.close()

    @staticmethod
    def frame(data):
        if data.startswith(b'\r\n'): return [], 2
        end = data.find(b'\r\n')
        if end < 0: return None
        if data[:1] != b'*': raise ValueError('client did not send RESP array')
        count = int(data[1:end]); pos = end + 2; argv = []
        for _ in range(count):
            end = data.find(b'\r\n', pos)
            if end < 0: return None
            if data[pos:pos+1] != b'$': raise ValueError('client argument not bulk')
            size = int(data[pos+1:end]); pos = end + 2
            if len(data) < pos + size + 2: return None
            argv.append(data[pos:pos+size]); pos += size
            if data[pos:pos+2] != b'\r\n': raise ValueError('invalid command terminator')
            pos += 2
        return argv, pos


def snapshot(path: Path, destination: Path):
    data = path.resolve().read_bytes()
    destination.write_bytes(data)
    destination.chmod(0o755)
    return {'original': str(path.resolve()), 'snapshot': str(destination), 'sha256': hashlib.sha256(data).hexdigest()}


def execute(binary: Path, argv, stdin, environment, timeout, outdir, role, stdin_gate=False, delivery="communicate", connected=None):
    started = time.monotonic()
    # Preload an atomic <=PIPE_BUF prefix before exec for delayed cases. Release
    # payload only AFTER the peer accepts a connection: password parsing MUST
    # have finished then. This avoids guessing whether libc has prefetched.
    producer = None
    producer_errors = []
    input_fd = None
    write_fd = None
    if delivery != 'communicate':
        if connected is None: raise ValueError('delayed delivery requires owned peer')
        split = 3 if delivery == 'after-connect-password' else min(4096, len(stdin))
        initial, remaining_input = stdin[:split], stdin[split:]
        input_fd, write_fd = os.pipe()
        if os.write(write_fd, initial) != len(initial): raise RuntimeError('short initial atomic pipe write')
    # Exact argv[0] for BOTH. executable chooses binary without exposing its path to CLI.
    process = subprocess.Popen([b'redis-cli', *argv], executable=os.fsencode(binary),
                               stdin=input_fd if input_fd is not None else subprocess.PIPE,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                               env=environment, start_new_session=True)
    if input_fd is not None:
        os.close(input_fd)
        def produce():
            try:
                if not connected.wait(timeout=max(.1, timeout / 2)):
                    raise TimeoutError('peer connection barrier before delayed stdin')
                time.sleep(.05)
                for position in range(0, len(remaining_input), 4096):
                    chunk = memoryview(remaining_input)[position:position+4096]
                    while chunk:
                        written = os.write(write_fd, chunk)
                        chunk = chunk[written:]
                    if position + 4096 < len(remaining_input): time.sleep(.02)
            except Exception as error: producer_errors.append(repr(error))
            finally: os.close(write_fd)
        producer = threading.Thread(target=produce, daemon=True)
        producer.start()
    expired = False
    early_stderr = b''
    if stdin_gate:
        ready, _, _ = select.select([process.stderr], [], [], min(.5, timeout / 3))
        if ready: early_stderr = os.read(process.stderr.fileno(), 65536)
    remaining = max(.001, timeout - (time.monotonic() - started))
    try: stdout, stderr = process.communicate(input=stdin if delivery == 'communicate' else None, timeout=remaining)
    except subprocess.TimeoutExpired:
        expired = True
        process.kill()  # Kill only this owned process; candidate is not a process wrapper.
        stdout, stderr = process.communicate(timeout=2)
    if producer is not None:
        producer.join(timeout=2)
        if producer.is_alive(): producer_errors.append('owned stdin producer did not finish')
    stderr = early_stderr + stderr
    (outdir / f'{role}.stdout').write_bytes(stdout)
    (outdir / f'{role}.stderr').write_bytes(stderr)
    return {'returncode': process.returncode, 'timeout': expired,
            'duration_seconds': time.monotonic() - started,
            'stdin_producer_errors': producer_errors, 'delivery': delivery,
            'early_stderr_hex': early_stderr.hex(),
            'warning_before_stdin_eof': b'Unknown --show-pushes' in early_stderr if stdin_gate else None,
            'stdout_sha256': hashlib.sha256(stdout).hexdigest(),
            'stderr_sha256': hashlib.sha256(stderr).hexdigest()}, stdout, stderr


def status_expected(label: str, returncode: int):
    if label == 'exit-0': return returncode == 0
    if label == 'exit-1': return returncode == 1
    # These are explicit observational cases, not an expected-success claim.
    return returncode in (0, 1, 255)


def semantic_wire_checks(case, transcripts):
    if not case.wire_expectation: return {}
    checks = {}
    for role, trace in transcripts.items():
        commands = [[bytes.fromhex(v) for v in row] for row in trace['commands']]
        auth = [[b'AUTH', b'pw']] if b'--askpass' in case.argv else []
        prefix = auth + ([[b'PING']] if case.wire_expectation == 'pipe-one-ping' else [])
        checks[role] = (len(commands) == len(prefix) + 1 and commands[:-1] == prefix
                        and len(commands[-1]) == 2 and commands[-1][0] == b'ECHO'
                        and len(commands[-1][1]) == 20)
    return checks


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', required=True, type=Path)
    parser.add_argument('--candidate', required=True, type=Path)
    parser.add_argument('--reference-tls', type=Path)
    parser.add_argument('--candidate-tls', type=Path)
    parser.add_argument('--source', type=Path, default=Path('/root/code/redis'))
    parser.add_argument('--artifacts', type=Path)
    parser.add_argument('--timeout', type=float, default=2)
    parser.add_argument('--only', help='Regex filter for named cases; inventory still enumerates105')
    args = parser.parse_args()
    if bool(args.reference_tls) != bool(args.candidate_tls): parser.error('supply BOTH TLS binaries')
    if args.timeout <= 0: parser.error('--timeout must be positive')
    destination = args.artifacts or Path(tempfile.mkdtemp(prefix='option-fuzz-'))
    destination = destination.resolve()
    destination.mkdir(parents=True, exist_ok=True)
    if (destination / 'summary.json').exists(): parser.error('artifact directory already contains a run; choose a new directory')
    tool_source = Path(__file__).read_bytes()
    (destination / 'tool.snapshot.py').write_bytes(tool_source)
    flags, source_hash = inventory(args.source)
    cases = build_cases(flags)
    if args.only: cases = [c for c in cases if re.search(args.only, c.name)]
    matrices = [('noTLS', args.reference, args.candidate)]
    if args.reference_tls: matrices.append(('TLS', args.reference_tls, args.candidate_tls))
    base_env = {os.fsencode(k): os.fsencode(v) for k, v in os.environ.items()
                if not k.startswith('REDISCLI_') and k not in ('FAKETTY', 'FAKETTY_WITH_PROMPT', 'TERM', 'LD_PRELOAD')}
    base_env.update({b'LC_ALL': b'C', b'LANG': b'C', b'TERM': b'dumb', b'REDISCLI_HISTFILE': b'/dev/null', b'REDISCLI_RCFILE': b'/dev/null'})
    report = {'tool_sha256': hashlib.sha256(tool_source).hexdigest(), 'timeout_seconds': args.timeout,
              'source_commit': PIN, 'parse_options_sha256': source_hash, 'argv0': 'redis-cli',
              'normalization': 'NONE', 'inventory': flags, 'case_count_per_matrix': len(cases),
              'matrices': {}, 'records': [], 'healthy_equal': 0, 'mismatches': 0, 'exceptions': 0}
    for matrix, reference, candidate in matrices:
        folder = destination / matrix; folder.mkdir()
        binaries = {role: snapshot(binary, folder / (role + '.binary'))
                    for role, binary in [('reference', reference), ('candidate', candidate)]}
        report['matrices'][matrix] = {'binaries': binaries, 'coverage': {flag: [] for flag in flags}}
        for index, case in enumerate(cases):
            directory = folder / f'{index:04d}'; directory.mkdir()
            (directory / 'case.json').write_text(json.dumps(case.manifest(), indent=2) + '\n')
            peer = Peer() if case.peer else None
            port = peer.port if peer else 0
            argv = [value.replace(b'{PORT}', str(port).encode()) for value in case.argv]
            if peer: argv = [b'-h', b'127.0.0.1', b'-p', str(port).encode(), *argv]
            environment = {**base_env, **{k.encode(): v for k, v in case.env.items()}}
            outputs = {}; transcripts = {}
            for role in ('reference', 'candidate'):
                if peer: peer.start()
                outputs[role] = execute(Path(binaries[role]['snapshot']), argv, case.stdin,
                                        environment, min(args.timeout, case.deadline_seconds or args.timeout), directory, role, case.stdin_gate, case.delivery, peer.connected if peer else None)
                if peer: transcripts[role] = peer.finish()
            if peer: peer.listener.close()
            ref, rout, rerr = outputs['reference']; cand, cout, cerr = outputs['candidate']
            exact = (ref['returncode'], rout, rerr) == (cand['returncode'], cout, cerr)
            traffic_exact = not peer or transcripts['reference']['commands'] == transcripts['candidate']['commands']
            unhealthy = ref['timeout'] or cand['timeout'] or ref['returncode'] < 0 or cand['returncode'] < 0
            gate_exact = not case.stdin_gate or (ref['warning_before_stdin_eof'] and cand['warning_before_stdin_eof'])
            fixture_error = bool((peer and (transcripts['reference']['errors'] or transcripts['candidate']['errors'])) or ref['stdin_producer_errors'] or cand['stdin_producer_errors'])
            reference_unhealthy = ref['timeout'] or ref['returncode'] < 0
            candidate_unhealthy = cand['timeout'] or cand['returncode'] < 0
            # A healthy reference versus a hung/crashing candidate is a concrete
            # mismatch. Reference UB/crashes remain retained, never healthy.
            checks = semantic_wire_checks(case, transcripts)
            if checks and not checks.get('reference'): fixture_error = True
            semantic_mismatch = bool(checks.get('reference') and not checks.get('candidate'))
            exception = reference_unhealthy or fixture_error or case.category != 'deterministic'
            expected = case.expected
            if matrix == 'noTLS' and any(v.decode(errors='ignore') in TLS_FLAGS for v in case.argv[:1]):
                if case.name.startswith('consume-help/') or case.name.startswith('missing/'): expected = 'exit-1'
            if semantic_mismatch and not reference_unhealthy:
                outcome = 'mismatch'; report['mismatches'] += 1
            elif exception: outcome = 'retained-exception'; report['exceptions'] += 1
            elif not candidate_unhealthy and exact and traffic_exact and gate_exact and status_expected(expected, ref['returncode']):
                outcome = 'healthy-equal'; report['healthy_equal'] += 1
            else: outcome = 'mismatch'; report['mismatches'] += 1
            record = {'matrix': matrix, 'index': index, 'name': case.name,
                      'expectation_kind': expected,
                      'expected_status': ('reference-observed-' + ('signal-' + str(-ref['returncode']) if ref['returncode'] < 0 else 'exit-' + str(ref['returncode']))) if expected in ('derive-parser','observe-exception') else expected,
                      'outcome': outcome, 'byte_tuple_equal': exact, 'wire_equal': traffic_exact, 'stdin_gate_equal': gate_exact,
                      'fixture_error': fixture_error, 'exception_category': case.category if case.category != 'deterministic' else ('unhealthy-process' if unhealthy else ('fixture-error' if fixture_error else None)),
                      'reference': ref, 'candidate': cand, 'artifacts': str(directory)}
            if peer:
                record['peer'] = transcripts
                if checks: record['semantic_wire_assertions'] = checks
                # Raw sentinel bytes remain intact; semantic checks never turn
                # random marker equality into a healthy deterministic pass.
            report['records'].append(record)
            for flag in case.options: report['matrices'][matrix]['coverage'][flag].append(index)
            (directory / 'result.json').write_text(json.dumps(record, indent=2) + '\n')
            if outcome != 'healthy-equal': print(f'{matrix} {outcome} {case.name}: ref={ref["returncode"]} candidate={cand["returncode"]}', flush=True)
        print(f'{matrix}: finished {len(cases)} cases', flush=True)
    (destination / 'summary.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps({k: report[k] for k in ('healthy_equal', 'mismatches', 'exceptions')}), str(destination), flush=True)
    return 1 if report['mismatches'] or report['exceptions'] else 0

if __name__ == '__main__': raise SystemExit(main())
