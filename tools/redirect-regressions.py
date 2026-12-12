#!/usr/bin/env python3
"""Pinned cliSendCommand cluster ASK failures and finite MOVED chain.

Complete RESP requests, immutable binaries, exact raw outputs/status/wire.
Reference-self health requires explicit expected tuples, never equal crashes.
"""
import argparse
import hashlib
import json
import pathlib
import socket
import subprocess
import threading


def request(stream):
    line = stream.readline()
    if not line:
        return None
    if not line.startswith(b'*'):
        raise ValueError('expected RESP array')
    args = []
    for _ in range(int(line[1:])):
        length = stream.readline()
        if not length.startswith(b'$'):
            raise ValueError('expected RESP bulk')
        n = int(length[1:])
        data = stream.read(n)
        if len(data) != n or stream.read(2) != b'\r\n':
            raise ValueError('incomplete bulk request')
        args.append(data)
    return args


class Fixture:
    def __init__(self, kind):
        self.kind = kind
        self.wire, self.errors = [], []
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.port = self.listener.getsockname()[1]
        self.listener.listen()
        self.listener.settimeout(3)
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        try:
            for i in range(102 if self.kind == 'chain101' else 2):
                conn, _ = self.listener.accept()
                with conn, conn.makefile('rb') as stream:
                    conn.settimeout(2)
                    self.wire.append(request(stream))
                    if self.kind == 'chain101':
                        conn.sendall(b'-MOVED 42 127.0.0.1:' + str(self.port).encode() + b'\r\n' if i < 101 else b'+PONG\r\n')
                    elif i == 0:
                        conn.sendall(b'-ASK 42 127.0.0.1:' + str(self.port).encode() + b'\r\n')
                    elif self.kind == 'ask-denied':
                        conn.sendall(b'-NOPERM \xff\r\n')
                        extra = request(stream)
                        if extra is not None:
                            self.wire.append(extra)
        except (OSError, ValueError) as exc:
            self.errors.append(str(exc))
        finally:
            self.listener.close()

    def close(self):
        self.thread.join(4)
        if self.thread.is_alive():
            self.listener.close()
            raise RuntimeError('owned redirect fixture failed to stop')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ('reference', 'candidate', 'artifacts'):
        parser.add_argument('--' + flag, required=True, type=pathlib.Path)
    opts = parser.parse_args()
    root = opts.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    binaries = {}
    for role in ('reference', 'candidate'):
        source = getattr(opts, role)
        with source.open('rb') as stream:
            data = stream.read()
        snapshot = root / (role + '.binary')
        snapshot.write_bytes(data)
        snapshot.chmod(0o755)
        binaries[role] = dict(source=str(source.resolve()), snapshot=str(snapshot), sha256=hashlib.sha256(data).hexdigest())
    results = []
    for kind in ('ask-denied', 'ask-eof', 'chain101'):
        directory = root / kind
        directory.mkdir(exist_ok=True)
        observations, valid = [], []
        for role in ('reference', 'candidate'):
            fixture = Fixture(kind)
            proc = subprocess.Popen([binaries[role]['snapshot'], '-p', str(fixture.port), '-c', 'PING'], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            expired = False
            try:
                out, err = proc.communicate(timeout=5)
            except subprocess.TimeoutExpired:
                expired = True
                proc.kill()
                out, err = proc.communicate()
            finally:
                fixture.close()
            wire = [[arg.hex() for arg in args] if args is not None else None for args in fixture.wire]
            expected = [[b'PING']] * 102 if kind == 'chain101' else [[b'PING'], [b'ASKING']]
            expected_wire = [[arg.hex() for arg in args] for args in expected]
            expected_status = 0 if kind == 'chain101' else 1
            okay = not expired and not fixture.errors and wire == expected_wire and proc.returncode == expected_status
            expected_out, expected_err = {
                'chain101': (b'PONG\n', b''),
                'ask-denied': (b'', b'ASKING failed: NOPERM \xff\nError: \n'),
                'ask-eof': (b'', b'\nI/O error\nError: Server closed the connection\n'),
            }[kind]
            okay = okay and out == expected_out and err == expected_err
            record = dict(status=proc.returncode, timeout=expired, requests=wire, fixture_errors=fixture.errors, expected_valid=okay)
            (directory / (role + '.stdout')).write_bytes(out)
            (directory / (role + '.stderr')).write_bytes(err)
            (directory / (role + '.json')).write_text(json.dumps(record, indent=2) + '\n')
            observations.append((out, err, proc.returncode, wire))
            valid.append(okay)
        passed = all(valid) and observations[0] == observations[1]
        results.append(dict(case=kind, passed=passed))
        print(('PASS ' if passed else 'FAIL ') + kind, flush=True)
    (root / 'summary.json').write_text(json.dumps(dict(source='666220065b7cd5073fde6d176dbd278b510c263c:src/redis-cli.c cliSendCommand', binaries=binaries, cases=results), indent=2) + '\n')
    return int(any(not case['passed'] for case in results))


if __name__ == '__main__':
    raise SystemExit(main())
