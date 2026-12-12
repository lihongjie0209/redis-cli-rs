#!/usr/bin/env python3
"""Exact local redis-cli connection audit; requires Linux network namespaces.

Reexecutes inside a new network namespace with only loopback enabled. DNS fixtures
cannot contact external resolvers, including unexpectedly resolving .invalid names.
No timeout/crash/fixture exception is counted healthy. Pinned source 666220065.
"""
import argparse
import contextlib
import hashlib
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import tempfile
import threading
import time


def classify(reference, candidate, expected):
    if reference['timeout'] or reference['status'] < 0 or reference.get('fixture_error'):
        return 'held-reference-exception'
    if reference['status'] != expected:
        return 'held-unexpected-reference-status'
    if candidate['timeout'] or candidate['status'] != expected:
        return 'mismatch'
    if candidate.get('fixture_error'):
        return 'held-fixture-exception'
    keys = ('stdout_hex', 'stderr_hex', 'wire_hex', 'commands_hex')
    return 'healthy-equal' if all(reference[k] == candidate[k] for k in keys) else 'mismatch'


def execute(binary, argv, timeout):
    env = {k: v for k, v in os.environb.items()
           if not k.startswith(b'REDISCLI_') and k not in (b'FAKETTY', b'LD_PRELOAD')}
    env.update({b'LC_ALL': b'C', b'LANG': b'C', b'TERM': b'dumb'})
    start = time.monotonic()
    p = subprocess.Popen([b'redis-cli', *argv], executable=os.fsencode(binary),
                         stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE, env=env, start_new_session=True)
    expired = False
    try:
        out, err = p.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        expired = True
        p.kill()
        out, err = p.communicate(timeout=2)
    return dict(status=p.returncode, timeout=expired, seconds=time.monotonic()-start,
                stdout_hex=out.hex(), stderr_hex=err.hex(), wire_hex='', commands_hex=[])


class Peer:
    def __init__(self, listener):
        self.listener = listener
        self.wire = bytearray()
        self.commands = []
        self.error = None
        self.thread = threading.Thread(target=self.serve, daemon=True)

    def serve(self):
        try:
            conn, _ = self.listener.accept()
            with conn:
                conn.settimeout(2)
                stream = conn.makefile('rb')
                def line():
                    b = stream.readline(65536)
                    self.wire.extend(b)
                    return b
                while True:
                    first = line()
                    if not first:
                        break
                    if not first.startswith(b'*'):
                        raise ValueError('expected array')
                    command = []
                    for _ in range(int(first[1:])):
                        size = int(line()[1:])
                        if not 0 <= size <= 65536:
                            raise ValueError('fixture bulk bound')
                        data = stream.read(size + 2)
                        self.wire.extend(data)
                        if len(data) != size+2 or not data.endswith(b'\r\n'):
                            raise ValueError('incomplete bulk')
                        command.append(data[:-2])
                    self.commands.append(command)
                    conn.sendall(b'+PONG\r\n' if command[0].upper() == b'PING' else b'+OK\r\n')
        except Exception as error:
            self.error = repr(error)


@contextlib.contextmanager
def fixture(kind, root):
    sockets = []
    def own(family=socket.AF_INET):
        s = socket.socket(family, socket.SOCK_STREAM)
        sockets.append(s)
        s.settimeout(2)
        return s
    try:
        peer = None
        if kind == 'backlog':
            listener = own()
            listener.bind(('127.0.0.1', 0))
            listener.listen(1)
            address = listener.getsockname()
            for _ in range(2):
                client = own()
                client.connect(address)
            # Verify the intended saturation before executing either program.
            probe = own()
            probe.settimeout(.03)
            try:
                probe.connect(address)
            except TimeoutError:
                pass
            else:
                raise RuntimeError('backlog not saturated by two owned clients')
            state = {'port': str(address[1]).encode()}
        elif kind in ('refused', 'tcp'):
            listener = own()
            listener.bind(('127.0.0.1', 0))
            state = {'port': str(listener.getsockname()[1]).encode()}
            if kind == 'tcp':
                listener.listen(4)
                peer = Peer(listener)
        elif kind in ('unix', 'unix-long', 'unix-backlog'):
            listener = own(socket.AF_UNIX)
            path = os.fsencode(root / 'peer.sock')
            if kind == 'unix-long':
                path = os.fsencode(root) + b'/' + b'x' * (106 - len(os.fsencode(root)))
            listener.bind(path)
            listener.listen(1 if kind == 'unix-backlog' else 4)
            state = {'path': path}
            if kind == 'unix-backlog':
                for _ in range(2):
                    client = own(socket.AF_UNIX)
                    client.connect(path)
                probe = own(socket.AF_UNIX)
                probe.setblocking(False)
                try:
                    probe.connect(path)
                except BlockingIOError:
                    pass
                else:
                    raise RuntimeError('Unix backlog not saturated')
            else:
                peer = Peer(listener)
        else:
            state = {}
        state['root'] = os.fsencode(root)
        yield state, peer
    finally:
        for s in reversed(sockets):
            s.close()
        if kind in ('unix', 'unix-long', 'unix-backlog'):
            if 'path' in locals():
                Path(os.fsdecode(path)).unlink(missing_ok=True)


def cases(include_undefined_timeouts=False):
    rows = []
    def add(name, kind, make, status=1):
        rows.append((name, kind, make, status))
    for name, host in [('space', b'bad host'), ('raw-ff', b'\xff'),
                       ('empty', b''), ('bad-ipv6', b'::noip')]:
        add('dns/'+name, 'none', lambda s, h=host: [b'-h', h, b'-p', b'1', b'PING'])
    add('tcp/refused', 'refused', lambda s: [b'-h', b'127.0.0.1', b'-p', s['port'], b'PING'])
    add('tcp/backlog-timeout', 'backlog', lambda s: [b'-h', b'127.0.0.1', b'-p', s['port'], b'-t', b'.02', b'PING'])
    add('unix/empty', 'none', lambda s: [b'-s', b'', b'PING'])
    add('unix/backlog-full', 'unix-backlog', lambda s: [b'-s', s['path'], b'-t', b'.02', b'PING'])
    for name, suffix in [('missing', b'/missing'), ('raw-ff', b'/raw-\xff')]:
        add('unix/'+name, 'none', lambda s, p=suffix: [b'-s', s['root']+p, b'PING'])
    for length in (107, 108, 200):
        add('unix/length'+str(length), 'none', lambda s, n=length: [b'-s', s['root']+b'/' + b'x'*(n-len(s['root'])-1), b'PING'])
    add('state/uri-auth-db', 'tcp', lambda s: [b'-u', b'redis://u:p%FF@127.0.0.1:'+s['port']+b'/2', b'--no-auth-warning', b'PING'], 0)
    add('state/uri-then-flags', 'tcp', lambda s: [b'-u', b'redis://u:old@127.0.0.1:1/2', b'-p', s['port'], b'-a', b'new', b'-n', b'3', b'--no-auth-warning', b'PING'], 0)
    add('state/flags-then-uri', 'tcp', lambda s: [b'-p', b'1', b'-n', b'3', b'-u', b'redis://127.0.0.1:'+s['port']+b'/2', b'PING'], 0)
    add('state/unix-over-host', 'unix', lambda s: [b'-h', b'bad host', b'-s', s['path'], b'PING'], 0)
    add('state/unix-truncated-suffix', 'unix-long', lambda s: [b'-s', s['path']+b'ignored', b'PING'], 0)
    if include_undefined_timeouts:
        for value in (b'inf', b'1e100'):
            add('undefined-timeout/unix-live-'+value.decode(), 'unix',
                lambda s, v=value: [b'-s', s['path'], b'-t', v, b'PING'], 0)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path, required=True)
    parser.add_argument('--candidate', type=Path, required=True)
    parser.add_argument('--artifacts', type=Path, required=True)
    parser.add_argument('--timeout', type=float, default=2)
    parser.add_argument('--only')
    parser.add_argument('--include-undefined-timeouts', action='store_true',
                        help='retain inf/1e100 Unix live probes as held cast-UB records')
    parser.add_argument('--isolated', action='store_true', help=argparse.SUPPRESS)
    args = parser.parse_args()
    if not args.isolated:
        os.execvp('unshare', ['unshare', '-n', sys.executable, str(Path(__file__).resolve()), *sys.argv[1:], '--isolated'])
    subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True, timeout=2)
    interfaces = [row['ifname'] for row in json.loads(subprocess.check_output(['ip', '-j', 'link', 'show'], timeout=2))]
    if interfaces != ['lo']:
        raise RuntimeError('expected isolated namespace with loopback only')
    args.artifacts.mkdir(parents=True, exist_ok=False)
    binaries = {}
    manifest = {'source_commit': '666220065b7cd5073fde6d176dbd278b510c263c',
                'namespace_interfaces': interfaces, 'namespace': os.readlink('/proc/self/ns/net'),
                'environment': {k: os.environ.get(k) for k in ('MALLOC_PERTURB_', 'MALLOC_CHECK_')},
                'binaries': {}}
    for role in ('reference', 'candidate'):
        data = getattr(args, role).resolve().read_bytes()
        binary = args.artifacts.resolve() / role
        binary.write_bytes(data)
        binary.chmod(0o755)
        binaries[role] = binary
        manifest['binaries'][role] = {'source': str(getattr(args, role).resolve()), 'sha256': hashlib.sha256(data).hexdigest()}
    data = Path(__file__).read_bytes()
    (args.artifacts/'tool.snapshot.py').write_bytes(data)
    manifest['tool_sha256'] = hashlib.sha256(data).hexdigest()
    (args.artifacts/'manifest.json').write_text(json.dumps(manifest, indent=2))
    results = []
    for name, kind, make, expected in cases(args.include_undefined_timeouts):
        if args.only and not re.search(args.only, name):
            continue
        folder = args.artifacts/name.replace('/', '--')
        folder.mkdir()
        row = dict(name=name, expected_status=expected)
        if name.startswith('unix/length') or name in ('unix/empty', 'state/unix-truncated-suffix'):
            row['source_caveat'] = ('hiredis net.c strncpy107 leaves sun_path[107] uninitialized; '
                                    'live107-byte-prefix success changes under MALLOC_PERTURB_=165')
        try:
            # Reuse same endpoint for both clients, preserving exact port/path diagnostics.
            with tempfile.TemporaryDirectory(prefix='rcli-ca-', dir='/tmp') as temp:
                with fixture(kind, Path(temp)) as (state, unused):
                    argv = make(state)
                    row['argv_hex'] = [b.hex() for b in argv]
                    for role in ('reference', 'candidate'):
                        peer = Peer(unused.listener) if unused else None
                        if peer:
                            peer.thread.start()
                        result = execute(binaries[role], argv, args.timeout)
                        if peer:
                            peer.thread.join(timeout=3)
                            if peer.thread.is_alive():
                                peer.error = 'peer thread deadline'
                            result.update(wire_hex=peer.wire.hex(), commands_hex=[[b.hex() for b in c] for c in peer.commands])
                            if peer.error:
                                result['fixture_error'] = peer.error
                        for stream in ('stdout', 'stderr'):
                            (folder/(role+'.'+stream)).write_bytes(bytes.fromhex(result[stream+'_hex']))
                        row[role] = result
                    row['classification'] = classify(row['reference'], row['candidate'], expected)
        except Exception as error:
            row.update(classification='held-fixture-exception', error=repr(error))
        if name.startswith('undefined-timeout/'):
            row['raw_classification'] = row['classification']
            if 'reference' in row and 'candidate' in row:
                row['raw_tuple_equal'] = all(row['reference'][key] == row['candidate'][key]
                                             for key in ('status', 'stdout_hex', 'stderr_hex', 'wire_hex', 'commands_hex'))
            row['classification'] = 'held-undefined-float-cast'
            row['source_caveat'] = ('parseOptions casts out-of-range double seconds and microseconds '
                                    'to signed long long: C UB, pinned x86 observed separately; '
                                    'raw tuple is retained without normalization or healthy promotion')
        (folder/'result.json').write_text(json.dumps(row, indent=2))
        results.append(row)
        print(name, row['classification'], flush=True)
    summary = {'process_timeouts': {role: sum(r.get(role, {}).get('timeout', False) for r in results) for role in ('reference', 'candidate')},
               'process_signals': {role: sum(r.get(role, {}).get('status', 0) < 0 for r in results) for role in ('reference', 'candidate')},
               'counts': {label: sum(r['classification'] == label for r in results)
                          for label in sorted(set(r['classification'] for r in results))}, 'results': results}
    (args.artifacts/'summary.json').write_text(json.dumps(summary, indent=2))
    print(json.dumps(summary['counts']))
    return int(any(r['classification'] != 'healthy-equal' for r in results))


if __name__ == '__main__':
    raise SystemExit(main())
