#!/usr/bin/env python3
"""Pinned Linux actual-PTY terminal input oracle, not Windows rendering parity.

Three fixed ASCII edit scripts, source/self only, no candidate execution. The
strict owned RESP peer allows COMMAND DOCS then PING. PONG visibility gates local
exit. Raw PTY/stderr/status/wire and termios restoration are retained unchanged.
"""
import argparse
import errno
import fcntl
import hashlib
import json
import os
from pathlib import Path
import pty
import select
import socket
import struct
import subprocess
import termios
import threading
import time

PIN='666220065b7cd5073fde6d176dbd278b510c263c'
CASES={'delete':b'PINX\x7fG\r','home-end':b'ING\x01P\x05\r','kill-line':b'JUNK\x15PING\r'}
EXPECTED_COMMANDS=[[b'COMMAND',b'DOCS'],[b'PING']]


def response_for(args,index):
    if index>=len(EXPECTED_COMMANDS) or args!=EXPECTED_COMMANDS[index]:raise ValueError('undeclared or out-of-order peer command '+repr(args))
    return b'%0\r\n' if index==0 else b'+PONG\r\n'


def request(stream):
    line=stream.readline()
    if not line:return None
    if line[:1]!=b'*' or not line.endswith(b'\r\n'):raise ValueError('not complete RESP array')
    count=int(line[1:-2]);args=[]
    if not 0<count<=4:raise ValueError('fixture command length')
    for _ in range(count):
        line=stream.readline()
        if line[:1]!=b'$' or not line.endswith(b'\r\n'):raise ValueError('not complete bulk header')
        length=int(line[1:-2])
        if not 0<=length<=1024:raise ValueError('fixture bulk length')
        value=stream.read(length)
        if len(value)!=length or stream.read(2)!=b'\r\n':raise ValueError('incomplete bulk body')
        args.append(value)
    return args


class WireReader:
    def __init__(self,stream):self.stream=stream;self.raw=bytearray()
    def readline(self):
        value=self.stream.readline();self.raw.extend(value);return value
    def read(self,n):
        value=self.stream.read(n);self.raw.extend(value);return value


class Peer:
    def __init__(self):
        self.listener=socket.socket();self.listener.bind(('127.0.0.1',0));self.listener.listen(2);self.listener.settimeout(.1);self.port=self.listener.getsockname()[1]
    def start(self):
        self.stop=threading.Event();self.commands=[];self.raw=[];self.errors=[];self.accepted=0;self.thread=threading.Thread(target=self.serve,daemon=True);self.thread.start()
    def serve(self):
        try:
            while not self.stop.is_set():
                try:conn,_=self.listener.accept()
                except socket.timeout:continue
                self.accepted+=1
                with conn,conn.makefile('rb') as stream:
                    conn.settimeout(2);reader=WireReader(stream)
                    while not self.stop.is_set():
                        reader.raw.clear();args=request(reader)
                        if args is None:break
                        self.commands.append([v.hex() for v in args]);self.raw.append(bytes(reader.raw).hex());reply=response_for(args,len(self.commands)-1);conn.sendall(reply)
        except (OSError,ValueError) as exc:
            if not self.stop.is_set():self.errors.append(str(exc))
    def finish(self):
        self.stop.set();self.thread.join(3)
        if self.thread.is_alive():self.errors.append('owned peer deadline')
        return dict(commands_hex=self.commands,raw_commands_hex=self.raw,errors=self.errors,accepted_connections=self.accepted)
    def close(self):self.listener.close()


def termios_record(value):
    return [v.hex() if isinstance(v,bytes) else [x.hex() if isinstance(x,bytes) else x for x in v] if isinstance(v,list) else v for v in value]


def pong_visible(output):return b'PONG\r\n' in output


def ready_for_exit(output,prompt):
    end=output.rfind(b'PONG\r\n')
    return end>=0 and prompt in output[end+len(b'PONG\r\n'):]


def capture(binary,peer,script,folder,role,timeout):
    history=folder/'history';rc=folder/'rc';history.write_bytes(b'');rc.write_bytes(b'')
    master,slave=pty.openpty();fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack('HHHH',24,80,0,0));before=termios.tcgetattr(slave)
    env={k:v for k,v in os.environb.items() if not k.startswith(b'REDISCLI_') and k not in (b'FAKETTY',b'FAKETTY_WITH_PROMPT',b'LD_PRELOAD',b'LD_AUDIT')};env.update({b'LC_ALL':b'C',b'LANG':b'C',b'TERM':b'xterm',b'REDISCLI_HISTFILE':os.fsencode(history),b'REDISCLI_RCFILE':os.fsencode(rc)})
    def session():
        os.setsid();fcntl.ioctl(0,termios.TIOCSCTTY,0)
    peer.start();proc=None;out=bytearray();err=bytearray();events=[];expired=False;failure=None;prompt=b'127.0.0.1:'+str(peer.port).encode()+b'> ';deadline=time.monotonic()+timeout
    def pump(wait):
        ready=select.select([master,proc.stderr.fileno()],[],[],wait)[0]
        for fd in ready:
            try:chunk=os.read(fd,65536)
            except OSError as exc:
                if exc.errno==errno.EIO:continue
                raise
            (out if fd==master else err).extend(chunk)
    def gate(predicate,label):
        while not predicate(bytes(out)):
            if proc.poll() is not None:raise RuntimeError('process exited before '+label)
            remaining=deadline-time.monotonic()
            if remaining<=0:raise TimeoutError(label+' deadline')
            pump(min(.05,remaining))
        events.append(dict(event=label,time_ns=time.monotonic_ns(),visible_hex=bytes(out).hex()))
    try:
        proc=subprocess.Popen([b'redis-cli',b'-h',b'127.0.0.1',b'-p',str(peer.port).encode()],executable=os.fsencode(binary),stdin=slave,stdout=slave,stderr=subprocess.PIPE,env=env,preexec_fn=session)
        gate(lambda data:prompt in data,'initial-prompt-visible');os.write(master,script);events.append(dict(event='edit-script-sent',time_ns=time.monotonic_ns(),bytes_hex=script.hex()))
        gate(pong_visible,'PONG-visible-before-exit');gate(lambda data:ready_for_exit(data,prompt),'next-prompt-visible-before-exit');os.write(master,b'exit\r');events.append(dict(event='local-exit-sent',time_ns=time.monotonic_ns(),bytes_hex=b'exit\r'.hex()))
        while proc.poll() is None:
            if time.monotonic()>=deadline:raise TimeoutError('process exit deadline')
            pump(.05)
        for _ in range(2):pump(.05)
    except (OSError,RuntimeError,TimeoutError) as exc:
        failure=str(exc);expired=isinstance(exc,TimeoutError)
        if proc is not None and proc.poll() is None:proc.kill();proc.wait(timeout=2)
    finally:
        if proc is not None and proc.poll() is None:proc.kill();proc.wait(timeout=2)
        after=termios.tcgetattr(slave);wire=peer.finish();os.close(master);os.close(slave)
        if proc is not None:proc.stderr.close()
    gates=[v['event'] for v in events];status=proc.returncode if proc else None
    assertions=dict(healthy=status==0 and not expired and failure is None,empty_stderr=not err,initial_prompt_gated='initial-prompt-visible' in gates,pong_before_exit='PONG-visible-before-exit' in gates and 'local-exit-sent' in gates and gates.index('PONG-visible-before-exit')<gates.index('local-exit-sent'),exact_commands=wire['commands_hex']==[[v.hex() for v in row] for row in EXPECTED_COMMANDS],peer_healthy=not wire['errors'] and wire['accepted_connections']==1,termios_restored=before==after)
    record=dict(status=status,timeout=expired,failure=failure,pty_hex=out.hex(),stderr_hex=err.hex(),wire=wire,termios_before=termios_record(before),termios_after=termios_record(after),history_hex=history.read_bytes().hex(),events=events,assertions=assertions,source_expectations_valid=all(assertions.values()))
    (folder/(role+'.pty')).write_bytes(out);(folder/(role+'.stderr')).write_bytes(err);(folder/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n');return record


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--reference',type=Path,required=True);parser.add_argument('--artifacts',type=Path,required=True);parser.add_argument('--timeout',type=float,default=5);opts=parser.parse_args()
    if opts.timeout<=0:parser.error('positive timeout required')
    root=opts.artifacts.resolve();root.mkdir(parents=True,exist_ok=False);data=opts.reference.read_bytes();binary=root/'reference.binary';binary.write_bytes(data);binary.chmod(0o555);peer=Peer()
    manifest=dict(source_commit=PIN,provenance='deps/linenoise/linenoise.c linenoiseEdit: CTRL_A,CTRL_E,BACKSPACE,CTRL_U; src/redis-cli.c repl',reference=dict(source=str(opts.reference.resolve()),snapshot=str(binary),sha256=hashlib.sha256(data).hexdigest()),tool_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),cases_hex={k:v.hex() for k,v in CASES.items()},expected_commands_hex=[[v.hex() for v in row] for row in EXPECTED_COMMANDS],terminal=dict(stdin='actual PTY',stdout='same actual PTY',stderr='separate pipe',columns=80,rows=24,TERM='xterm',locale='C'),port=peer.port,scope='Linux source terminal oracle only; no Windows rendering parity or candidate execution')
    (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n');(root/'tool.snapshot.py').write_bytes(Path(__file__).read_bytes());rows=[]
    try:
        for name,script in CASES.items():
            folder=root/name;folder.mkdir();one=capture(binary,peer,script,folder,'reference',opts.timeout);two=capture(binary,peer,script,folder,'reference-repeat',opts.timeout)
            fields=('status','pty_hex','stderr_hex','wire','termios_before','termios_after','history_hex');differences=[key for key in fields if one[key]!=two[key]];valid=one['source_expectations_valid'] and two['source_expectations_valid'];rows.append(dict(case=name,source_expectations_valid=valid,reference_self_equal=not differences,differences=differences,passed=valid and not differences));print(name,'PASS' if rows[-1]['passed'] else 'FAIL',flush=True)
    finally:peer.close()
    (root/'summary.json').write_text(json.dumps(dict(source_expectations_valid=all(v['source_expectations_valid'] for v in rows),results=rows,candidate_cases_executed=0),indent=2)+'\n');return int(any(not v['passed'] for v in rows))


if __name__=='__main__':raise SystemExit(main())
