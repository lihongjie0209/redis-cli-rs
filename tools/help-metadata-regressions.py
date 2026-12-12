#!/usr/bin/env python3
"""Pinned cliInitHelp nil COMMAND DOCS means empty help, not fallback.

These healthy metadata edge cases preserve exact one-command wire and CRLF.
Intentional malformed metadata assertions are validated separately by parent.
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


class Fixture:
    def __init__(self, reply):
        self.reply = reply
        self.wire, self.errors = [], []
        self.sock = socket.socket()
        self.sock.bind(('127.0.0.1',0))
        self.port = self.sock.getsockname()[1]
        self.sock.listen()
        self.sock.settimeout(3)
        self.thread = threading.Thread(target=self.serve,daemon=True)
        self.thread.start()

    def serve(self):
        try:
            conn,_ = self.sock.accept()
            with conn,conn.makefile('rb') as stream:
                conn.settimeout(2)
                while True:
                    args = redirect.request(stream)
                    if args is None:
                        return
                    self.wire.append(args)
                    if args == [b'COMMAND',b'DOCS']:
                        conn.sendall(self.reply)
                    elif args == [b'INFO',b'SERVER']:
                        data = b'# Server\r\nredis_version:255.255.255\r\n'
                        conn.sendall(b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n')
                    else:
                        conn.sendall(b'*0\r\n')
        except (OSError,ValueError) as exc:
            self.errors.append(str(exc))
        finally:
            self.sock.close()

    def close(self):
        self.thread.join(4)
        if self.thread.is_alive():
            self.sock.close()
            raise RuntimeError('owned metadata fixture failed to stop')


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for flag in ('reference','candidate','artifacts'):
        parser.add_argument('--'+flag,type=pathlib.Path,required=True)
    opts=parser.parse_args()
    root=opts.artifacts.resolve()
    root.mkdir(parents=True,exist_ok=True)
    binaries={}
    for role in ('reference','candidate'):
        source=getattr(opts,role)
        with source.open('rb') as stream:
            data=stream.read()
        target=root/(role+'.binary')
        target.write_bytes(data)
        target.chmod(0o755)
        binaries[role]=dict(source=str(source.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
    env={k:v for k,v in os.environ.items() if not k.startswith('REDISCLI_') and k not in ('FAKETTY','FAKETTY_WITH_PROMPT')}
    env.update(LC_ALL='C',TERM='dumb')
    results=[]
    for name,reply in [('nil-resp3',b'_\r\n'),('nil-bulk',b'$-1\r\n'),('nil-array',b'*-1\r\n'),('push-before-nil',b'>2\r\n$3\r\nfoo\r\n:1\r\n_\r\n')]:
        directory=root/name
        directory.mkdir(exist_ok=True)
        observations,valid=[],[]
        for role in ('reference','candidate'):
            fixture=Fixture(reply)
            proc=subprocess.Popen([binaries[role]['snapshot'],'-p',str(fixture.port),'--show-pushes','no','HELP','GET'],stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
            expired=False
            try:
                out,err=proc.communicate(timeout=4)
            except subprocess.TimeoutExpired:
                expired=True
                proc.kill()
                out,err=proc.communicate()
            finally:
                fixture.close()
            wire=[[arg.hex() for arg in args] for args in fixture.wire]
            okay=not expired and not fixture.errors and proc.returncode==0 and out==b'\r\n' and err==b'' and fixture.wire==[[b'COMMAND',b'DOCS']]
            (directory/(role+'.stdout')).write_bytes(out)
            (directory/(role+'.stderr')).write_bytes(err)
            (directory/(role+'.json')).write_text(json.dumps(dict(status=proc.returncode,timeout=expired,requests=wire,fixture_errors=fixture.errors,expected_valid=okay),indent=2)+'\n')
            observations.append((out,err,proc.returncode,wire))
            valid.append(okay)
        passed=all(valid) and observations[0]==observations[1]
        results.append(dict(case=name,passed=passed))
        print(('PASS ' if passed else 'FAIL ')+name,flush=True)
    (root/'summary.json').write_text(json.dumps(dict(source='666220065b7cd5073fde6d176dbd278b510c263c:src/redis-cli.c cliInitHelp',binaries=binaries,cases=results),indent=2)+'\n')
    return int(any(not row['passed'] for row in results))


if __name__=='__main__':
    raise SystemExit(main())
