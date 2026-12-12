#!/usr/bin/env python3
"""Controlled ordinary --latency reconnect, separate exact and timed cases.

First full PING is read before the owned server closes. Reconnect must target
TCP even after an initial Unix socket, print C's UI, and skip AUTH/SELECT/HELLO.
A bad reply after reconnect gives an exact finite tuple; successful CSV cases
validate timing fields semantically and retain raw equality independently.
"""
import argparse
import hashlib
import importlib.util
import json
import pathlib
import re
import select
import socket
import tempfile
import threading
import time

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)
NOTICE = b'\r\x1b[0KReconnecting... 1\r'
CLEAR = b'\r\x1b[0K'
ERROR = b'Error: Protocol error, got "?" as reply type byte\n'


class PingDrop:
    def __init__(self, result):
        self.result = result
        self.directory = tempfile.TemporaryDirectory(prefix='rcli-lat-')
        self.path = str(pathlib.Path(self.directory.name) / 'socket')
        self.tcp = socket.socket()
        self.tcp.bind(('127.0.0.1', 0))
        self.port = self.tcp.getsockname()[1]
        self.unix = socket.socket(socket.AF_UNIX)
        self.unix.bind(self.path)
        for sock in (self.tcp, self.unix):
            sock.listen()
        self.stop = threading.Event()
        self.connections = []
        self.events = []
        self.errors = []
        self.dropped = False
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        while not self.stop.is_set():
            try:
                ready, _, _ = select.select([self.tcp, self.unix], [], [], 0.1)
                if not ready:
                    continue
                listener = ready[0]
                conn, _ = listener.accept()
            except OSError:
                return
            transport = 'tcp' if listener is self.tcp else 'unix'
            record = {'transport': transport, 'commands': []}
            self.connections.append(record)
            index = len(self.connections) - 1
            self.events.append({'event': 'accept', 'connection': index, 'transport': transport, 'time_ns': time.monotonic_ns()})
            authenticated = False
            try:
                with conn:
                    conn.settimeout(3)
                    with conn.makefile('rb') as stream:
                        while not self.stop.is_set():
                            args = diff.request(stream)
                            if args is None:
                                break
                            record['commands'].append([arg.hex() for arg in args])
                            verb = args[0].upper()
                            if verb == b'AUTH':
                                authenticated = True
                                conn.sendall(b'+OK\r\n')
                            elif verb == b'SELECT':
                                conn.sendall(b'+OK\r\n')
                            elif verb == b'HELLO':
                                conn.sendall(b'%1\r\n$5\r\nproto\r\n:3\r\n')
                            elif verb == b'PING':
                                self.events.append({'event': 'PING', 'connection': index, 'time_ns': time.monotonic_ns()})
                                if not self.dropped:
                                    self.dropped = True
                                    self.events.append({'event': 'close-after-full-PING', 'connection': index, 'time_ns': time.monotonic_ns()})
                                    break
                                if self.result == 'exact-error':
                                    conn.sendall(b'?bad\r\n')
                                elif self.result == 'auth-required' and not authenticated:
                                    conn.sendall(b'-NOAUTH Authentication required.\r\n')
                                else:
                                    conn.sendall(b'+PONG\r\n')
                            else:
                                raise ValueError(repr(args))
            except (OSError, ValueError) as exc:
                if not self.stop.is_set():
                    self.errors.append(str(exc))

    def close(self):
        self.stop.set()
        self.tcp.close()
        self.unix.close()
        self.thread.join(4)
        self.directory.cleanup()
        if self.thread.is_alive():
            raise RuntimeError('owned reconnect fixture did not stop')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=pathlib.Path, required=True)
    parser.add_argument('--candidate', type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, required=True)
    parser.add_argument('--timeout', type=float, default=5)
    args = parser.parse_args()
    root = args.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    binaries = {}
    for role in ('reference', 'candidate'):
        source = getattr(args, role)
        data = source.read_bytes()
        snapshot = root / (role + '.binary')
        snapshot.write_bytes(data)
        snapshot.chmod(0o755)
        binaries[role] = {'path': str(source.resolve()), 'snapshot': str(snapshot), 'sha256': hashlib.sha256(data).hexdigest()}
    variants = {'plain': [], 'auth-db': ['--no-auth-warning', '-a', 'pw', '-n', '2'], 'resp3': ['-3'], 'unix-to-global-tcp': []}
    results = []
    for kind in ('exact-error', 'semantic-csv'):
        for name, flags in variants.items():
            directory = root / (kind + '-' + name)
            directory.mkdir(exist_ok=True)
            outputs, wires, checks = [], [], []
            for role in ('reference', 'candidate'):
                server = PingDrop('auth-required' if kind == 'semantic-csv' and name == 'auth-db' else kind)
                options = ['-p', str(server.port), '--latency', '--csv', '-i', '0.01', *flags]
                if name == 'unix-to-global-tcp':
                    options += ['-s', server.path]
                try:
                    output = diff.run(binaries[role]['snapshot'], options, b'', args.timeout)
                finally:
                    server.close()
                initial = [[b'AUTH', b'pw'], [b'SELECT', b'2']] if name == 'auth-db' else [[b'HELLO', b'3']] if name == 'resp3' else []
                expected_wire = [{'transport': 'unix' if name == 'unix-to-global-tcp' else 'tcp', 'commands': [[arg.hex() for arg in command] for command in initial + [[b'PING']]]}, {'transport': 'tcp', 'commands': [[b'PING'.hex()]]}]
                wire_valid = server.connections == expected_wire
                metric = None
                if kind == 'exact-error':
                    valid = output == (NOTICE, ERROR, 1, False)
                else:
                    suffix = output[0][len(NOTICE + CLEAR):] if output[0].startswith(NOTICE + CLEAR) else b''
                    match = re.fullmatch(rb'([0-9]+\.[0-9]{3}),([0-9]+\.[0-9]{3}),([0-9]+\.[0-9]{3}),1\n', suffix)
                    valid = output[2:] == (0, False) and output[1] == b'' and bool(match)
                    if match:
                        metric = [float(match[index]) for index in (1, 2, 3)]
                        valid = valid and metric[0] == metric[1] == metric[2] and metric[0] >= 900
                valid = valid and wire_valid and not server.errors
                checks.append(bool(valid))
                outputs.append(output)
                wires.append(server.connections)
                (directory / (role + '.stdout')).write_bytes(output[0])
                (directory / (role + '.stderr')).write_bytes(output[1])
                (directory / (role + '.json')).write_text(json.dumps({'status': output[2], 'timeout': output[3], 'connections': server.connections, 'events': server.events, 'fixture_errors': server.errors, 'wire_valid': wire_valid, 'semantic_metrics_ms': metric}, indent=2))
            passed = all(checks) and wires[0] == wires[1] and (kind != 'exact-error' or outputs[0] == outputs[1])
            results.append({'case': kind + '-' + name, 'passed': passed, 'comparison_kind': 'exact-bytes-wire-status' if kind == 'exact-error' else 'timing-semantic-wire-status', 'raw_tuple_equal': outputs[0] == outputs[1]})
            print(('PASS ' if passed else 'FAIL ') + kind + '-' + name, flush=True)
    (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results}, indent=2) + '\n')
    return int(any(not case['passed'] for case in results))


if __name__ == '__main__':
    raise SystemExit(main())
