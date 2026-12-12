#!/usr/bin/env python3
"""Pinned hiredis initial PUSH discard and post-connect callback byte cases.

COMMAND DOCS and CONFIG GET here are direct commands, not full HELP cache tests.
Plain TCP controlled responses; stdout/stderr/status and complete wire are exact.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import socket
import subprocess
import threading

spec = importlib.util.spec_from_file_location('redirect', pathlib.Path(__file__).with_name('redirect-regressions.py'))
redirect = importlib.util.module_from_spec(spec)
spec.loader.exec_module(redirect)
PUSH = b'>2\r\n$3\r\nfoo\r\n*1\r\n$3\r\nk\x00\xff\r\n'
HELLO = b'%1\r\n$5\r\nproto\r\n:3\r\n'


class Fixture:
    def __init__(self, setup_push):
        self.setup_push = setup_push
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
                conn.settimeout(2)
                while True:
                    args = redirect.request(stream)
                    if args is None:
                        return
                    self.wire.append(args)
                    verb = args[0]
                    if verb in (b'AUTH', b'SELECT', b'HELLO'):
                        conn.sendall((PUSH if self.setup_push == verb else b'') + (HELLO if verb == b'HELLO' else b'+OK\r\n'))
                    elif verb == b'PING':
                        conn.sendall(b'+PONG\r\n')
                    elif verb == b'SCAN':
                        conn.sendall(PUSH + b'*2\r\n$1\r\n0\r\n*1\r\n$3\r\nk\x00\xff\r\n')
                    elif args == [b'COMMAND', b'DOCS']:
                        conn.sendall(PUSH + b'%1\r\n$3\r\nget\r\n$3\r\ndoc\r\n')
                    elif args == [b'CONFIG', b'GET', b'databases']:
                        conn.sendall(PUSH + b'%1\r\n$9\r\ndatabases\r\n$2\r\n16\r\n')
                    else:
                        raise ValueError(repr(args))
        except (OSError, ValueError) as exc:
            self.errors.append(str(exc))
        finally:
            self.sock.close()

    def close(self):
        self.thread.join(4)
        if self.thread.is_alive():
            self.sock.close()
            raise RuntimeError('owned push fixture failed to stop')


def cases():
    for mode, flags in [('standard', []), ('raw', ['--raw']), ('csv', ['--csv']), ('json', ['--json']), ('quoted-json', ['--quoted-json']), ('custom', ['--raw', '-d', '|', '-D', '!'])]:
        for command_name, command in [('metadata', ['COMMAND','DOCS']), ('scan', ['--scan']), ('config', ['CONFIG','GET','databases'])]:
            for show in ('yes','no'):
                yield f'{command_name}-{mode}-push-{show}', ['-3', '--show-pushes', show]+flags+command, [arg.encode() for arg in (['SCAN','0','COUNT','10'] if command_name=='scan' else command)], None
    for verb, flags in [(b'HELLO', []), (b'AUTH', ['--no-auth-warning','-a','secret']), (b'SELECT', ['-n','2'])]:
        yield 'initial-'+verb.decode().lower()+'-discard', flags+['-3','--show-pushes','yes','PING'], [b'PING'], verb


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ('reference','candidate','artifacts'):
        parser.add_argument('--'+flag, required=True, type=pathlib.Path)
    opts = parser.parse_args()
    root = opts.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    binaries = {}
    for role in ('reference','candidate'):
        source = getattr(opts, role)
        with source.open('rb') as stream:
            data = stream.read()
        target = root/(role+'.binary')
        target.write_bytes(data)
        target.chmod(0o755)
        binaries[role] = dict(source=str(source.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
    env = {k:v for k,v in os.environ.items() if not k.startswith('REDISCLI_') and k not in ('FAKETTY','FAKETTY_WITH_PROMPT')}
    env.update(LC_ALL='C', TERM='dumb', FAKETTY='1')
    results=[]
    for name, flags, user_command, setup_push in cases():
        directory=root/name
        directory.mkdir(exist_ok=True)
        observations, valid=[],[]
        for role in ('reference','candidate'):
            fixture=Fixture(setup_push)
            proc=subprocess.Popen([binaries[role]['snapshot'],'-p',str(fixture.port)]+flags,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
            expired=False
            try:
                out,err=proc.communicate(timeout=4)
            except subprocess.TimeoutExpired:
                expired=True
                proc.kill()
                out,err=proc.communicate()
            finally:
                fixture.close()
            expected=[]
            if setup_push==b'AUTH':
                expected.append([b'AUTH',b'secret'])
            if setup_push==b'SELECT':
                expected.append([b'SELECT',b'2'])
            expected.extend([[b'HELLO',b'3'],user_command])
            wire=[[arg.hex() for arg in args] for args in fixture.wire]
            okay=not expired and not fixture.errors and proc.returncode==0 and err==b'' and fixture.wire==expected
            if setup_push:
                okay=okay and out==b'PONG\n'
            record=dict(status=proc.returncode,timeout=expired,requests=wire,fixture_errors=fixture.errors,expected_valid=okay)
            (directory/(role+'.stdout')).write_bytes(out)
            (directory/(role+'.stderr')).write_bytes(err)
            (directory/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n')
            observations.append((out,err,proc.returncode,wire))
            valid.append(okay)
        passed=all(valid) and observations[0]==observations[1]
        results.append(dict(case=name,passed=passed))
        print(('PASS ' if passed else 'FAIL ')+name,flush=True)
    (root/'summary.json').write_text(json.dumps(dict(source='666220065b7cd5073fde6d176dbd278b510c263c:src/redis-cli.c cliConnect/cliPushHandler + deps/hiredis redisGetReply',binaries=binaries,cases=results),indent=2)+'\n')
    return int(any(not row['passed'] for row in results))


if __name__=='__main__':
    raise SystemExit(main())
