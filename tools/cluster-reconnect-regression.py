#!/usr/bin/env python3
"""Persist the cluster agent's source-reconnect status regression.

Provenance /tmp/rcli-cluster-source-reconnect.py and repeated evidence from the
cluster owner; pinned redis-cli.c clusterManagerCommandImport reconnects the
wrong/global context then uses stale src_ctx. This is an explicitly named known
reference SIGSEGV fixture, never part of healthy-command crash acceptance.
Cluster IDs, endpoints and all bytes remain identical across compared clients
because they share the same owned, empty topology. No output normalization.
"""
import argparse
import contextlib
import hashlib
import importlib.util
import json
import os
import pathlib
import resource
import signal
import socket
import subprocess
import threading
import time

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)


class ClosingSource:
    def __init__(self):
        self.sock = socket.socket()
        self.sock.bind(('127.0.0.1', 0))
        self.port = self.sock.getsockname()[1]
        self.sock.listen()
        self.sock.settimeout(0.1)
        self.stop = threading.Event()
        self.commands = []
        self.errors = []
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        while not self.stop.is_set():
            try:
                conn, _ = self.sock.accept()
            except socket.timeout:
                continue
            except OSError:
                return
            try:
                with conn:
                    conn.settimeout(1)
                    with conn.makefile('rb') as stream:
                        while not self.stop.is_set():
                            args = diff.request(stream)
                            if args is None:
                                break
                            self.commands.append([arg.hex() for arg in args])
                            if args[0] == b'INFO':
                                data = b'# Cluster\r\ncluster_enabled:0\r\n'
                                conn.sendall(b'$%d\r\n' % len(data) + data + b'\r\n')
                            elif args[0] == b'DBSIZE':
                                conn.sendall(b':0\r\n')
                            elif args[0] == b'SCAN':
                                # Complete command consumed before closing, avoiding RST.
                                break
                            else:
                                raise ValueError(repr(args))
            except (OSError, ValueError) as exc:
                if not self.stop.is_set():
                    self.errors.append(str(exc))

    def close(self):
        self.stop.set()
        self.sock.close()
        self.thread.join(2)
        if self.thread.is_alive():
            raise RuntimeError('owned fake source did not stop')


@contextlib.contextmanager
def topology(server, reference, root, baseport, timeout):
    ports = [baseport + offset for offset in (0, 1, 2, 10)]
    procs = []
    logs = []
    try:
        for index, port in enumerate(ports):
            directory = root / ('node-' + str(index))
            directory.mkdir()
            log = (directory / 'server.log').open('wb')
            logs.append(log)
            args = [server, '--bind', '127.0.0.1', '--port', str(port), '--dir', str(directory), '--save', '', '--appendonly', 'no']
            if index < 3:
                args += ['--cluster-enabled', 'yes', '--cluster-bus-port-protected-mode', 'no', '--cluster-config-file', 'nodes.conf']
            proc = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            procs.append(proc)
            deadline = time.monotonic() + 5
            while True:
                try:
                    with socket.create_connection(('127.0.0.1', port), timeout=0.2) as conn:
                        diff.command(conn, [b'PING'])
                        if conn.recv(1024) == b'+PONG\r\n':
                            break
                except OSError:
                    pass
                if proc.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError('owned cluster server failed readiness: ' + str(directory))
                time.sleep(0.02)
        endpoints = ['127.0.0.1:' + str(port) for port in ports[:3]]
        setup = diff.run(reference, ['--cluster-yes', '--cluster', 'create', *endpoints], b'', timeout)
        (root / 'setup.stdout').write_bytes(setup[0])
        (root / 'setup.stderr').write_bytes(setup[1])
        if setup[2] != 0 or setup[3]:
            raise RuntimeError('reference fixture cluster creation failed')
        yield endpoints[0], ports[3]
    finally:
        for proc in procs:
            if proc.poll() is None:
                proc.terminate()
        for proc in procs:
            try:
                proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                pass
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            proc.wait(timeout=3)
        for log in logs:
            log.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('reference', 'candidate', 'server'):
        parser.add_argument('--' + name, type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, required=True)
    parser.add_argument('--baseport', type=int, default=54111)
    parser.add_argument('--reference-repeats', type=int, default=5)
    parser.add_argument('--timeout', type=float, default=20)
    args = parser.parse_args()
    if args.artifacts.exists() or args.reference_repeats < 1 or not 1024 <= args.baseport <= 55533:
        parser.error('use a new artifact directory, repeats>=1 and baseport1024..55533')
    root = args.artifacts.resolve()
    root.mkdir(parents=True)
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    binaries = {}
    for role in ('reference', 'candidate', 'server'):
        source = getattr(args, role)
        data = source.read_bytes()
        target = root / (role + '.binary')
        target.write_bytes(data)
        target.chmod(0o755)
        binaries[role] = {'path': str(source.resolve()), 'snapshot': str(target), 'sha256': hashlib.sha256(data).hexdigest()}
    records = []
    source = ClosingSource()
    try:
        with topology(binaries['server']['snapshot'], binaries['reference']['snapshot'], root, args.baseport, args.timeout) as (endpoint, global_port):
            argv = ['-p', str(global_port), '--cluster', 'import', endpoint, '--cluster-from', '127.0.0.1:' + str(source.port)]
            (root / 'argv.json').write_text(json.dumps(argv))
            for index, role in enumerate(['reference'] * args.reference_repeats + ['candidate']):
                result = diff.run(binaries[role]['snapshot'], argv, b'', args.timeout)
                label = f'{index:02}-{role}'
                (root / (label + '.stdout')).write_bytes(result[0])
                (root / (label + '.stderr')).write_bytes(result[1])
                dbsizes = []
                for port in [args.baseport + offset for offset in (0, 1, 2, 10)]:
                    with socket.create_connection(('127.0.0.1', port), timeout=1) as conn:
                        diff.command(conn, [b'DBSIZE'])
                        dbsizes.append(conn.makefile('rb').readline().hex())
                record = {'dbsize_reply_hex': dbsizes, 'role': role, 'status': result[2], 'timeout': result[3], 'stdout_hex': result[0].hex(), 'stderr_hex': result[1].hex()}
                records.append(record)
                print(role, result[2], 'stdout_bytes', len(result[0]), flush=True)
    finally:
        source.close()
        reference_stable = bool(records) and all(item == records[0] for item in records[:args.reference_repeats])
        # Role fields differ by design; compare observable tuple fields explicitly.
        exact_equal = len(records) == args.reference_repeats + 1 and all(tuple(item[key] for key in ('status', 'timeout', 'stdout_hex', 'stderr_hex')) == tuple(records[0][key] for key in ('status', 'timeout', 'stdout_hex', 'stderr_hex')) for item in records)
        expected_fault = len(records) == args.reference_repeats + 1 and all(item['status'] == -signal.SIGSEGV and not item['timeout'] and item['stderr_hex'] == '' for item in records)
        empty_state = all(item.get('dbsize_reply_hex') == [b':0\r\n'.hex()] * 4 for item in records)
        passed = reference_stable and exact_equal and expected_fault and empty_state and not source.errors
        (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'known_reference_failure': 'cluster import source closes after SCAN; stale context SIGSEGV', 'records': records, 'reference_stable': reference_stable, 'exact_tuple_equal': exact_equal, 'passed': passed, 'fake_source_requests': source.commands, 'fixture_errors': source.errors}, indent=2) + '\n')
    return int(not passed)


if __name__ == '__main__':
    raise SystemExit(main())
