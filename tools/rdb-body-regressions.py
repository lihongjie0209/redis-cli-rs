#!/usr/bin/env python3
"""Bounded RDB body/file/stdout regressions, pinned getRDB() semantics.

Complete RESP REPLCONF commands and inline SYNC are consumed before transfer.
Only valid length/40-byte EOF headers are used; malformed header tests are a
separate replication-helper stage. Files/permissions/partial writes are exact.
"""
import argparse
import hashlib
import json
import os
import pathlib
import resource
import signal
import socket
import stat
import subprocess
import threading

MARKER = b'x' * 40
PARTIAL = b'payload-1234567890'


class Transfer:
    def __init__(self, payload):
        self.payload = payload
        self.sock = socket.socket()
        self.sock.bind(('127.0.0.1', 0))
        self.port = self.sock.getsockname()[1]
        self.sock.listen()
        self.sock.settimeout(0.1)
        self.stop = threading.Event()
        self.wire = []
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
                    conn.settimeout(2)
                    with conn.makefile('rb') as stream:
                        while not self.stop.is_set():
                            line = stream.readline()
                            if not line:
                                break
                            if line.startswith(b'*'):
                                command = []
                                for _ in range(int(line[1:])):
                                    length = int(stream.readline()[1:])
                                    command.append(stream.read(length))
                                    if stream.read(2) != b'\r\n':
                                        raise ValueError('incomplete RESP command')
                                self.wire.append({'kind': 'RESP', 'args_hex': [arg.hex() for arg in command]})
                                if command[0] != b'REPLCONF':
                                    raise ValueError(repr(command))
                                conn.sendall(b'+OK\r\n')
                            elif line == b'SYNC\r\n':
                                self.wire.append({'kind': 'inline', 'bytes_hex': line.hex()})
                                conn.sendall(self.payload)
                                return
                            else:
                                raise ValueError(repr(line))
            except (OSError, ValueError) as exc:
                if not self.stop.is_set():
                    self.errors.append(str(exc))

    def close(self):
        self.stop.set()
        self.sock.close()
        self.thread.join(3)
        if self.thread.is_alive():
            raise RuntimeError('owned RDB fixture did not stop')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=pathlib.Path, required=True)
    parser.add_argument('--candidate', type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, required=True)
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
    names = ['fixed-ascii', 'fixed-nonutf8', 'missing-directory', 'fixed-stdout', 'fixed-partial-payload', 'eof-file', 'eof-stdout', 'eof-partial-payload', 'write-dev-full', 'fsync-dev-null', 'short-write-rlimit', 'existing-tail', 'umask-zero', 'functions-fixed']
    results = []
    for name in names:
        directory = root / name
        directory.mkdir(exist_ok=True)
        filename = os.fsencode(directory) + (b'/dump-\xff.rdb' if name == 'fixed-nonutf8' else b'/missing/dump.rdb' if name == 'missing-directory' else b'/dump.rdb')
        if name.endswith('stdout'):
            filename = b'-'
        elif name == 'write-dev-full':
            filename = b'/dev/full'
        elif name == 'fsync-dev-null':
            filename = b'/dev/null'
        regular = filename not in (b'-', b'/dev/full', b'/dev/null')
        payload = b'$EOF:' + MARKER + b'\r\n' + (PARTIAL if name == 'eof-partial-payload' else b'abc' + MARKER) if name.startswith('eof-') else b'$5\r\nabc' if name == 'fixed-partial-payload' else b'$3\r\nabc'
        observations = []
        valid = []
        for role in ('reference', 'candidate'):
            if regular:
                try:
                    os.unlink(filename)
                except FileNotFoundError:
                    pass
            if name == 'existing-tail':
                with open(filename, 'wb') as stream:
                    stream.write(b'OLD-TAIL')
            server = Transfer(payload)
            def controls():
                resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
                if name == 'short-write-rlimit':
                    resource.setrlimit(resource.RLIMIT_FSIZE, (2, 2))
                if name == 'umask-zero':
                    os.umask(0)
            flag = b'--functions-rdb' if name == 'functions-fixed' else b'--rdb'
            proc = subprocess.Popen([os.fsencode(binaries[role]['snapshot']), b'-p', str(server.port).encode(), flag, filename], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, preexec_fn=controls)
            expired = False
            try:
                out, err = proc.communicate(timeout=3)
            except subprocess.TimeoutExpired:
                expired = True
                proc.kill()
                out, err = proc.communicate()
            finally:
                server.close()
            file_bytes, file_mode = None, None
            if regular and os.path.exists(filename):
                with open(filename, 'rb') as stream:
                    file_bytes = stream.read()
                file_mode = stat.S_IMODE(os.stat(filename).st_mode)
            observation = (out, err, proc.returncode, expired, file_bytes, file_mode, server.wire)
            observations.append(observation)
            expected_status = 1 if name in ('missing-directory', 'fixed-partial-payload', 'eof-partial-payload', 'write-dev-full', 'fsync-dev-null', 'short-write-rlimit') else 0
            expected_file = b'ab' if name == 'short-write-rlimit' else PARTIAL if name == 'eof-partial-payload' else b'abc-TAIL' if name == 'existing-tail' else b'abc'
            commands = [[b'REPLCONF', b'capa', b'eof'], [b'REPLCONF', b'rdb-only', b'1']]
            if name == 'functions-fixed':
                commands.append([b'REPLCONF', b'rdb-filter-only', b'functions'])
            expected_wire = [{'kind': 'RESP', 'args_hex': [arg.hex() for arg in command]} for command in commands] + [{'kind': 'inline', 'bytes_hex': b'SYNC\r\n'.hex()}]
            case_valid = proc.returncode == expected_status and not expired and not server.errors and server.wire == expected_wire
            if regular and name != 'missing-directory':
                case_valid = case_valid and file_bytes == expected_file
            if name == 'umask-zero':
                case_valid = case_valid and file_mode == 0o644
            if filename == b'-':
                case_valid = case_valid and out == (b'abc' + MARKER if name == 'eof-stdout' else b'abc')
            else:
                case_valid = case_valid and out == b''
            valid.append(bool(case_valid))
            (directory / (role + '.stdout')).write_bytes(out)
            (directory / (role + '.stderr')).write_bytes(err)
            if file_bytes is not None:
                (directory / (role + '.file-bytes')).write_bytes(file_bytes)
            (directory / (role + '.json')).write_text(json.dumps({'status': proc.returncode, 'timeout': expired, 'filename_hex': filename.hex(), 'file_bytes_hex': file_bytes.hex() if file_bytes is not None else None, 'file_mode': file_mode, 'requests': server.wire, 'fixture_errors': server.errors, 'expected_state_valid': case_valid}, indent=2))
        passed = all(valid) and observations[0] == observations[1]
        results.append({'case': name, 'passed': passed})
        print(('PASS ' if passed else 'FAIL ') + name, flush=True)
    (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results, 'malformed_header_cases': 'separate stage, excluded from body acceptance'}, indent=2) + '\n')
    return int(any(not case['passed'] for case in results))


if __name__ == '__main__':
    raise SystemExit(main())
