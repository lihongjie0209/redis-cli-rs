#!/usr/bin/env python3
"""Pinned cliConnect setup failure policy by ordinary/tool/EVAL caller.

All peer requests are complete RESP, all diagnostics/status/requests compared
without normalization. Explicit HELLO differs from automatic --json fallback.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import resource
import socket
import subprocess
import threading

spec = importlib.util.spec_from_file_location('redirect', pathlib.Path(__file__).with_name('redirect-regressions.py'))
redirect = importlib.util.module_from_spec(spec)
spec.loader.exec_module(redirect)
FAILURE = b'-ERR setup-denied \xff\r\n'


class Fixture:
    def __init__(self, setup, caller):
        self.setup, self.caller = setup, caller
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
            conn, _ = self.listener.accept()
            with conn, conn.makefile('rb') as stream:
                conn.settimeout(2)
                while True:
                    args = redirect.request(stream)
                    if args is None:
                        return
                    self.wire.append(args)
                    if len(self.wire) == 1:
                        conn.sendall(FAILURE)
                    elif args[0] == b'PING':
                        conn.sendall(b'+PONG\r\n')
                    elif args[0] == b'SCAN':
                        conn.sendall(b'*2\r\n$1\r\n0\r\n*0\r\n')
                    elif args == [b'CONFIG', b'GET', b'databases']:
                        conn.sendall(b'%1\r\n$9\r\ndatabases\r\n$2\r\n16\r\n')
                    elif args[0] == b'INFO':
                        conn.sendall(b'-ERR stopped-stat\r\n')
                    elif args[0] == b'EVAL':
                        conn.sendall(b'+OK\r\n')
                    else:
                        raise ValueError(repr(args))
        except (OSError, ValueError) as exc:
            self.errors.append(str(exc))
        finally:
            self.listener.close()

    def close(self):
        self.thread.join(4)
        if self.thread.is_alive():
            self.listener.close()
            raise RuntimeError('owned handshake fixture failed to stop')


def setup_case(kind):
    return {
        'auth': (['--no-auth-warning', '-a', 'secret'], [b'AUTH', b'secret'], b'AUTH failed: ERR setup-denied \xff\n'),
        'select': (['-n', '2'], [b'SELECT', b'2'], b'SELECT 2 failed: ERR setup-denied \xff\n'),
        'hello-explicit': (['-3'], [b'HELLO', b'3'], b'HELLO 3 failed: ERR setup-denied \xff\n'),
        'client-name': (['--name', 'fixture'], [b'CLIENT', b'SETNAME', b'fixture'], b'CLIENT SETNAME failed: ERR setup-denied \xff\n'),
        'hello-auto': (['--json'], [b'HELLO', b'3'], b'HELLO 3 failed: ERR setup-denied \xff\n'),
    }[kind]


def tool_requests(caller, script):
    return {'ordinary': [[b'PING']], 'scan': [[b'SCAN', b'0', b'COUNT', b'10']], 'stat': [[b'CONFIG', b'GET', b'databases'], [b'INFO']], 'eval': [[b'EVAL', script, b'0']]}[caller]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ('reference', 'candidate', 'artifacts'):
        parser.add_argument('--'+flag, type=pathlib.Path, required=True)
    opts = parser.parse_args()
    root = opts.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    script = root / 'script.lua'
    script.write_bytes(b'return "OK"\n')
    binaries = {}
    for role in ('reference', 'candidate'):
        source = getattr(opts, role)
        with source.open('rb') as stream:
            data = stream.read()
        snapshot = root / (role+'.binary')
        snapshot.write_bytes(data)
        snapshot.chmod(0o755)
        binaries[role] = dict(source=str(source.resolve()), snapshot=str(snapshot), sha256=hashlib.sha256(data).hexdigest())
    env = {k:v for k,v in os.environ.items() if not k.startswith('REDISCLI_') and k not in ('FAKETTY','FAKETTY_WITH_PROMPT')}
    env.update(LC_ALL='C', TERM='dumb')
    results = []
    for setup in ('hello-explicit', 'auth', 'client-name', 'select', 'hello-auto'):
        flags, setup_request, diagnostic = setup_case(setup)
        for caller in ('ordinary', 'scan', 'stat', 'eval'):
            name = setup+'-'+caller
            directory = root / name
            directory.mkdir(exist_ok=True)
            observations, validations = [], []
            for role in ('reference', 'candidate'):
                fixture = Fixture(setup, caller)
                mode_flags = {'ordinary':['PING'], 'scan':['--scan'], 'stat':['--stat'], 'eval':['--eval',str(script)]}[caller]
                proc = subprocess.Popen([binaries[role]['snapshot'],'-p',str(fixture.port)]+flags+mode_flags, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_CORE, (0, 0)))
                expired = False
                try:
                    out, err = proc.communicate(timeout=4)
                except subprocess.TimeoutExpired:
                    expired = True
                    proc.kill()
                    out, err = proc.communicate()
                finally:
                    fixture.close()
                wire = [[arg.hex() for arg in args] for args in fixture.wire]
                continues = caller == 'ordinary' or setup == 'hello-auto'
                expected = [setup_request]
                if continues:
                    expected.extend(tool_requests(caller, script.read_bytes()))
                expected_wire = [[arg.hex() for arg in args] for args in expected]
                valid = not expired and not fixture.errors and proc.returncode in (0,1) and wire == expected_wire and err.startswith(diagnostic)
                if not continues:
                    valid = valid and proc.returncode == 1 and out == b'' and err == diagnostic
                elif caller == 'ordinary':
                    valid = valid and proc.returncode == 0 and err == diagnostic and out == (b'"PONG"\n' if setup=='hello-auto' else b'PONG\n')
                record = dict(status=proc.returncode, timeout=expired, requests=wire, fixture_errors=fixture.errors, expected_valid=valid)
                (directory/(role+'.stdout')).write_bytes(out)
                (directory/(role+'.stderr')).write_bytes(err)
                (directory/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n')
                observations.append((out,err,proc.returncode,wire))
                validations.append(valid)
            passed = all(validations) and observations[0] == observations[1]
            results.append(dict(case=name,passed=passed))
            print(('PASS ' if passed else 'FAIL ')+name,flush=True)
    (root/'summary.json').write_text(json.dumps(dict(source='666220065b7cd5073fde6d176dbd278b510c263c:src/redis-cli.c cliConnect/cliAuth/cliSelect/cliSwitchProto/cliSetName',binaries=binaries,cases=results),indent=2)+'\n')
    return int(any(not row['passed'] for row in results))


if __name__ == '__main__':
    raise SystemExit(main())
