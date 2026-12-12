#!/usr/bin/env python3
"""Session integration regressions, preferences and nonTTY password behavior.

Provenance: pinned redis-cli.c AUTH/cliSelect and initialization ordering;
readArgFromStdin perror and linenoiseNoTTY EOF handling. Report tuples are exact.
"""
import argparse
import importlib.util
import json
import os
import pathlib
import subprocess
import tempfile

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)


def directory_stdin(binary, args, timeout):
    with tempfile.TemporaryDirectory(prefix='rcli-stdin-') as directory:
        fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY)
        try:
            proc = subprocess.Popen([binary, *args], stdin=fd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=diff.ENV)
        finally:
            os.close(fd)
        try:
            out, err = proc.communicate(timeout=timeout)
            return out, err, proc.returncode, False
        except subprocess.TimeoutExpired:
            proc.kill()
            out, err = proc.communicate()
            return out, err, proc.returncode, True


def setup_database(path):
    import socket
    with socket.socket(socket.AF_UNIX) as conn:
        conn.settimeout(3)
        conn.connect(path)
        stream = conn.makefile('rb')
        for args in ([b'SELECT', b'1'], [b'SET', b'marker', b'db-one'], [b'CONFIG', b'SET', b'requirepass', b'pw']):
            diff.command(conn, args)
            if stream.readline() != b'+OK\r\n':
                raise RuntimeError('database setup failed')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('reference', 'candidate', 'server'):
        parser.add_argument('--' + name, required=True)
    parser.add_argument('--timeout', type=float, default=3)
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('artifacts/session-regressions'))
    args = parser.parse_args()
    cases = {
        'manual-auth-db-restoration': (b'OK\ndb-one\n', b'SELECT 1 failed: NOAUTH Authentication required.\n', 0, False),
        'auth-eof-before-invalid-quoted': (b'Invalid quoted string\n', b'\nI/O error\n', 1, False),
        'directory-stdin-x': (b'', b'Reading from standard input: Is a directory\n', 1, False),
        'directory-stdin-repl': (b'', b'', 0, False),
        'askpass-nontty-line': (b'PONG\n', b'', 0, False),
        'askpass-nontty-eof': (b'PONG\n', b'', 0, False),
        'askpass-overrides-auth': (b'PONG\n', b'', 0, False),
        'preferences': (b"unknown redis-cli preference 'bogus'\nunknown redis-cli internal command ':other'\nPONG\n", b'', 0, False),
        'client-name': (b'cli-name\n', b'', 0, False),
    }
    results = []
    for name, expected in cases.items():
        directory = args.artifacts / name
        directory.mkdir(parents=True, exist_ok=True)
        outputs = []
        for label, binary in [('reference', args.reference), ('candidate', args.candidate)]:
            if name == 'auth-eof-before-invalid-quoted':
                fixture = diff.Fixture(b'', auth_eof=True)
                try:
                    result = diff.run(binary, ['-p', str(fixture.port), '--no-auth-warning', '-a', 'pw', '--quoted-input', '"unterminated'], b'', args.timeout)
                finally:
                    fixture.close()
                if fixture.errors:
                    raise RuntimeError(fixture.errors)
                (directory / (label + '.commands.json')).write_text(json.dumps(fixture.commands))
            else:
                with diff.redis_server(args.server) as path:
                    if name == 'manual-auth-db-restoration':
                        setup_database(path)
                        result = diff.run(binary, ['-s', path, '-n', '1'], b'AUTH pw\nGET marker\n', args.timeout)
                    elif name.startswith('askpass-'):
                        setup_database(path)
                        argv = ['-s', path, '--askpass']
                        if name == 'askpass-overrides-auth':
                            argv.extend(['--no-auth-warning', '-a', 'wrong'])
                        result = diff.run(binary, [*argv, 'PING'], b'pw' if name.endswith('-eof') else b'pw\n', args.timeout)
                    elif name == 'preferences':
                        result = diff.run(binary, ['-s', path], b':set nohints\n:set hints\n:set bogus\n:other\nPING\nquit\n', args.timeout)
                    elif name == 'client-name':
                        result = diff.run(binary, ['-s', path, '--name', 'cli-name', 'CLIENT', 'GETNAME'], b'', args.timeout)
                    else:
                        result = directory_stdin(binary, ['-s', path, *(['-x', 'ECHO'] if name.endswith('-x') else [])], args.timeout)
            outputs.append(result)
            (directory / (label + '.stdout')).write_bytes(result[0])
            (directory / (label + '.stderr')).write_bytes(result[1])
            (directory / (label + '.json')).write_text(json.dumps({'status': result[2], 'timeout': result[3]}))
        passed = all(result == expected for result in outputs)
        results.append({'case': name, 'passed': passed})
        print(('PASS ' if passed else 'FAIL ') + name, flush=True)
    (args.artifacts / 'summary.json').write_text(json.dumps(results, indent=2) + '\n')
    return int(any(not item['passed'] for item in results))


if __name__ == '__main__':
    raise SystemExit(main())
