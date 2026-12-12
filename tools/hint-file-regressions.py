#!/usr/bin/env python3
"""Pinned testHintSuite fopen-before-help and fgets EOF behavior.

Four defined cases only; original69 vectors, oversized lines and NULL-hint UB
are unchanged and outside this fixture. GET vector provenance: asset line5.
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

spec=importlib.util.spec_from_file_location('redirect',pathlib.Path(__file__).with_name('redirect-regressions.py'))
redirect=importlib.util.module_from_spec(spec)
spec.loader.exec_module(redirect)


class Fixture:
    def __init__(self):
        self.wire,self.errors=[],[]
        self.stop=threading.Event()
        self.sock=socket.socket()
        self.sock.bind(('127.0.0.1',0))
        self.port=self.sock.getsockname()[1]
        self.sock.listen()
        self.sock.settimeout(.1)
        self.thread=threading.Thread(target=self.serve,daemon=True)
        self.thread.start()

    def serve(self):
        try:
            while not self.stop.is_set():
                try:
                    conn,_=self.sock.accept()
                except socket.timeout:
                    continue
                with conn,conn.makefile('rb') as stream:
                    conn.settimeout(2)
                    while not self.stop.is_set():
                        args=redirect.request(stream)
                        if args is None:
                            return
                        self.wire.append(args)
                        if args==[b'COMMAND',b'DOCS']:
                            reply=b'-ERR unknown\r\n'
                        elif args==[b'INFO',b'SERVER']:
                            data=b'# Server\r\nredis_version:255.255.255\r\n'
                            reply=b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n'
                        elif args==[b'COMMAND']:
                            reply=b'*0\r\n'
                        else:
                            raise ValueError(repr(args))
                        conn.sendall(reply)
        except (OSError,ValueError) as exc:
            if not self.stop.is_set():
                self.errors.append(str(exc))
        finally:
            self.sock.close()

    def close(self):
        self.stop.set()
        self.thread.join(3)
        if self.thread.is_alive():
            self.sock.close()
            raise RuntimeError('owned hint metadata fixture failed to stop')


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
    cases=[]
    for name in ('directory','empty-file','missing-rawff','one-valid-vector'):
        directory=root/name
        directory.mkdir(exist_ok=True)
        filename=os.fsencode(directory)+(b'/missing-\xff.txt' if name=='missing-rawff' else b'/suite.txt')
        if name=='directory':
            pathlib.Path(os.fsdecode(filename)).mkdir(exist_ok=True)
        elif name!='missing-rawff':
            with open(filename,'wb') as stream:
                stream.write(b'"GET " "key"\n' if name=='one-valid-vector' else b'')
        observations,valid=[],[]
        for role in ('reference','candidate'):
            fixture=Fixture()
            proc=subprocess.Popen([os.fsencode(binaries[role]['snapshot']),b'-p',str(fixture.port).encode(),b'--test_hint_file',filename],stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
            expired=False
            try:
                out,err=proc.communicate(timeout=3)
            except subprocess.TimeoutExpired:
                expired=True
                proc.kill()
                out,err=proc.communicate()
            finally:
                fixture.close()
            missing=name=='missing-rawff'
            expected_wire=[] if missing else [[b'COMMAND',b'DOCS'],[b'INFO',b'SERVER'],[b'COMMAND']]
            expected_out=b'' if missing else b'SUCCESS: 1/1 passed\n' if name=='one-valid-vector' else b'SUCCESS: 0/0 passed\n'
            expected_err=b"Can't open file '"+filename+b"': No such file or directory\n" if missing else b''
            okay=not expired and not fixture.errors and proc.returncode==(255 if missing else 0) and out==expected_out and err==expected_err and fixture.wire==expected_wire
            wire=[[arg.hex() for arg in args] for args in fixture.wire]
            (directory/(role+'.stdout')).write_bytes(out)
            (directory/(role+'.stderr')).write_bytes(err)
            (directory/(role+'.json')).write_text(json.dumps(dict(status=proc.returncode,timeout=expired,requests=wire,fixture_errors=fixture.errors,expected_valid=okay,filename_hex=filename.hex()),indent=2)+'\n')
            observations.append((out,err,proc.returncode,wire))
            valid.append(okay)
        passed=all(valid) and observations[0]==observations[1]
        cases.append(dict(case=name,passed=passed))
        print(('PASS ' if passed else 'FAIL ')+name,flush=True)
    (root/'summary.json').write_text(json.dumps(dict(source='666220065b7cd5073fde6d176dbd278b510c263c:src/redis-cli.c testHintSuite10801/readHintSuiteLine + tests/assets/test_cli_hint_suite.txt:5',binaries=binaries,cases=cases),indent=2)+'\n')
    return int(any(not row['passed'] for row in cases))


if __name__=='__main__':
    raise SystemExit(main())
