#!/usr/bin/env python3
"""Pinned redis-cli.c sendReplconf/sendSync full-process byte/wire checks.

Malformed headers are sent only after complete prelude commands. Intentional
EOF/protocol errors must exit1 without timeout; numeric zero enters marker mode.
This is CLI replication coverage, not migration of server-engine replication tests.
"""
import argparse
import hashlib
import json
import pathlib
import socket
import subprocess
import threading

MARKER = b'x' * 40


def command(stream):
    line = stream.readline()
    if not line:
        return None
    if line == b'SYNC\r\n':
        return [b'SYNC']
    if not line.startswith(b'*'):
        raise ValueError(repr(line))
    args = []
    for _ in range(int(line[1:])):
        size = stream.readline()
        if not size.startswith(b'$'):
            raise ValueError(repr(size))
        n = int(size[1:])
        arg = stream.read(n)
        if len(arg) != n or stream.read(2) != b'\r\n':
            raise ValueError('partial RESP command')
        args.append(arg)
    return args


class Fixture:
    def __init__(self, case):
        self.case = case
        self.wire, self.errors = [], []
        self.sock = socket.socket()
        self.sock.bind(('127.0.0.1', 0))
        self.port = self.sock.getsockname()[1]
        self.sock.listen()
        self.sock.settimeout(3)
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        try:
            conn, _ = self.sock.accept()
            with conn, conn.makefile('rb') as stream:
                conn.settimeout(3)
                count = 0
                while True:
                    args = command(stream)
                    if args is None:
                        return
                    self.wire.append(args)
                    if args == [b'SYNC']:
                        conn.sendall(self.case['header'])
                        if self.case.get('ack'):
                            args = command(stream)
                            if args is not None:
                                self.wire.append(args)
                                if self.case.get('malformed'):
                                    conn.sendall(b'?bad\r\n')
                        return
                    count += 1
                    if count == self.case.get('fail_at'):
                        if self.case.get('malformed'):
                            conn.sendall(b'?bad\r\n')
                        return
                    conn.sendall(b'+OK\r\n')
        except (OSError, ValueError) as exc:
            self.errors.append(str(exc))
        finally:
            self.sock.close()

    def close(self):
        self.thread.join(4)
        if self.thread.is_alive():
            self.sock.close()
            raise RuntimeError('owned fixture failed to stop')


def cases():
    result = []
    for mode, stages in [('rdb', 2), ('functions', 3), ('replica', 2)]:
        for at in range(1, stages + 1):
            for malformed in (False, True):
                result.append(dict(name=f'{mode}-prelude-{at}-'+('malformed' if malformed else 'eof'), mode=mode, fail_at=at, malformed=malformed))
    for malformed in (False, True):
        result.append(dict(name='replica-ack-'+('malformed' if malformed else 'eof'), mode='replica', ack=True, malformed=malformed, header=b'$EOF:'+MARKER+b'\r\nabc'+MARKER))
    headers = {
        'empty-eof': b'', 'unterminated': b'$123', 'lf-only': b'\n',
        'error': b'-ERR \xff\r\n', 'error-nul': b'-ERR\0hidden\r\n',
        'zero': b'$0\r\n', 'empty-numeric': b'$\r\n',
        'non-dollar': b'x0\r\n', 'numeric-prefix': b'$ \t+0tail\r\n',
        'numeric-nul': b'$0\0tail\r\n', 'negative': b'$-1\r\n',
        'overflow': b'$18446744073709551616\r\n',
        'negative-overflow': b'$-18446744073709551616\r\n',
        'eof-short': b'$EOF:short\r\n', 'eof-nul': b'$EOF:'+b'x'*20+b'\0'+b'x'*40+b'\r\n',
        'full-missing-second': b'+FULLRESYNC id 0\r\n',
        'continue-missing-second': b'+CONTINUE\r\n',
        'full-error-second': b'+FULLRESYNCxxx\r\n-ERR\r\n',
        'full-zero': b'+FULLRESYNC id 0\r\n$0\r\n',
        'limit': b'$0'+b'x'*4093+b'\nrest',
        'limit-before-lf': b'$0'+b'x'*4092+b'\nrest',
    }
    for name, header in headers.items():
        result.append(dict(name='header-'+name, mode='rdb', header=header))
    return result


def expected_stdout(case):
    return {'header-limit': b'\nrest', 'header-limit-before-lf': b'rest'}.get(case['name'], b'')


def expected_status(case):
    # getRDB treats numeric zero as unknown-length EOF-marker mode. With no
    # payload/marker supplied, even a syntactically valid zero header is EOF.
    return 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ('reference','candidate','artifacts'):
        parser.add_argument('--'+flag, type=pathlib.Path, required=True)
    opts = parser.parse_args()
    root = opts.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    binaries = {}
    for role in ('reference','candidate'):
        source = getattr(opts, role)
        with source.open('rb') as stream:
            data = stream.read()
        target = root / (role+'.binary')
        target.write_bytes(data)
        target.chmod(0o755)
        binaries[role] = dict(source=str(source.resolve()), snapshot=str(target), sha256=hashlib.sha256(data).hexdigest())
    results = []
    for case in cases():
        directory = root / case['name']
        directory.mkdir(exist_ok=True)
        observations, checks = [], []
        for role in ('reference','candidate'):
            fixture = Fixture(case)
            flags = ['--replica'] if case['mode']=='replica' else ['--functions-rdb' if case['mode']=='functions' else '--rdb', '-']
            proc = subprocess.Popen([binaries[role]['snapshot'],'-p',str(fixture.port)]+flags, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            timeout = False
            try:
                out, err = proc.communicate(timeout=4)
            except subprocess.TimeoutExpired:
                timeout = True
                proc.kill()
                out, err = proc.communicate()
            finally:
                fixture.close()
            wire = [[arg.hex() for arg in args] for args in fixture.wire]
            expected = [[b'REPLCONF',b'capa',b'eof'],[b'REPLCONF',b'rdb-filter-only',b'']] if case['mode']=='replica' else [[b'REPLCONF',b'capa',b'eof'],[b'REPLCONF',b'rdb-only',b'1']]
            if case['mode']=='functions':
                expected.append([b'REPLCONF',b'rdb-filter-only',b'functions'])
            if 'fail_at' in case:
                expected = expected[:case['fail_at']]
            else:
                expected.append([b'SYNC'])
                if case.get('ack'):
                    expected.append([b'REPLCONF',b'ACK',b'0'])
            expected_wire = [[arg.hex() for arg in args] for args in expected]
            valid = not timeout and not fixture.errors and proc.returncode == expected_status(case) and wire == expected_wire and out == expected_stdout(case)
            if 'fail_at' in case or case.get('ack'):
                valid = valid and err.endswith(b'\nI/O error\n')
            record = dict(status=proc.returncode, timeout=timeout, wire=wire, fixture_errors=fixture.errors, expected_valid=valid)
            (directory/(role+'.stdout')).write_bytes(out)
            (directory/(role+'.stderr')).write_bytes(err)
            (directory/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n')
            observations.append((out,err,proc.returncode,wire))
            checks.append(valid)
        passed = all(checks) and observations[0] == observations[1]
        results.append(dict(case=case['name'], passed=passed))
        print(('PASS ' if passed else 'FAIL ')+case['name'],flush=True)
    (root/'summary.json').write_text(json.dumps(dict(binaries=binaries,cases=results,source='666220065b7cd5073fde6d176dbd278b510c263c:src/redis-cli.c sendReplconf/sendSync/slaveMode/getRDB'),indent=2)+'\n')
    return int(any(not row['passed'] for row in results))


if __name__ == '__main__':
    raise SystemExit(main())
