#!/usr/bin/env python3
"""Native stdlib executable smoke; plaintext loopback, no TLS transport claim.

API: --candidate PATH [--tls-feature] [--reference-self] [--artifacts NEW_DIR].
Help/version oracles derive from retained pinned Linux reference receipts.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import threading
import time

PIN='666220065b7cd5073fde6d176dbd278b510c263c'
VERSION=b'redis-cli 255.255.255 (git:66622006)\n'
HELP={False:(9038,'56e588ced662c780242bf9c3dc1ca736c02f5c4adbe8a8f1053ac1579ca093ab'),True:(11161,'ce397024da93b78a3618fc8726b1244b0ea575dbe61fdc052a03b7a32c95b217')}
BINARY=b'smoke\x00\xff\r\n'
STDIN_BINARY=b'\x00\xffstdin\r\nlast'
CASES=('version','help','ping','binary-echo','stdin-echo')


def digest(data):return hashlib.sha256(data).hexdigest()


def native_status(code,os_name=None):
    system=os.name if os_name is None else os_name
    return dict(raw_returncode=code,unix_signal=(-code if system=='posix' and code is not None and code<0 else None),windows_dword=(code & 0xffffffff if system=='nt' and code is not None else None))


def passed_status(code,timed_out):return code==0 and not timed_out


def read_exact(stream,count):
    data=bytearray()
    while len(data)<count:
        part=stream.read(count-len(data))
        if not part:raise ValueError('incomplete RESP body')
        data.extend(part)
    return bytes(data)


def request(stream):
    line=stream.readline(128)
    if not line:return None
    if not line.startswith(b'*') or not line.endswith(b'\r\n'):raise ValueError('invalid RESP array header')
    count=int(line[1:-2])
    if not 1<=count<=2:raise ValueError('unexpected command arity')
    args=[]
    for _ in range(count):
        line=stream.readline(128)
        if not line.startswith(b'$') or not line.endswith(b'\r\n'):raise ValueError('invalid RESP bulk header')
        size=int(line[1:-2])
        if not 0<=size<=16384:raise ValueError('unexpected bulk length')
        value=read_exact(stream,size)
        if read_exact(stream,2)!=b'\r\n':raise ValueError('invalid RESP trailer')
        args.append(value)
    return args


def encode(args):return b'*'+str(len(args)).encode()+b'\r\n'+b''.join(b'$'+str(len(v)).encode()+b'\r\n'+v+b'\r\n' for v in args)


class Recorder:
    def __init__(self,stream):self.stream=stream;self.raw=bytearray()
    def readline(self,n):
        value=self.stream.readline(n);self.raw.extend(value);return value
    def read(self,n):
        value=self.stream.read(n);self.raw.extend(value);return value


class Peer:
    def __init__(self,expected,timeout):
        self.expected=expected;self.timeout=timeout;self.listener=socket.socket(socket.AF_INET,socket.SOCK_STREAM);self.listener.bind(('127.0.0.1',0));self.listener.listen(1);self.listener.settimeout(timeout);self.port=self.listener.getsockname()[1];self.connection=None;self.commands=[];self.raw=[];self.errors=[];self.accepted=0;self.stopping=False;self.thread=threading.Thread(target=self.serve,daemon=True)
    def start(self):self.thread.start()
    def serve(self):
        try:
            conn,_=self.listener.accept();self.connection=conn;self.accepted+=1
            with conn,conn.makefile('rb') as stream:
                conn.settimeout(self.timeout);reader=Recorder(stream)
                while True:
                    reader.raw.clear();args=request(reader)
                    if args is None:break
                    self.commands.append([v.hex() for v in args]);self.raw.append(bytes(reader.raw).hex())
                    if len(self.commands)!=1 or args!=self.expected:raise ValueError('unexpected peer command '+repr(args))
                    if args==[b'PING']:reply=b'+PONG\r\n'
                    else:reply=b'$'+str(len(args[1])).encode()+b'\r\n'+args[1]+b'\r\n'
                    conn.sendall(reply)
        except (OSError,ValueError) as exc:
            if not self.stopping:self.errors.append(type(exc).__name__+': '+str(exc))
    def finish(self):
        self.thread.join(.2)
        if self.thread.is_alive():
            self.stopping=True
            if self.connection is not None:
                try:self.connection.shutdown(socket.SHUT_RDWR)
                except OSError:pass
                self.connection.close()
            self.listener.close();self.thread.join(self.timeout+.2)
            self.errors.append('peer needed forced cleanup')
        self.listener.close()
        return dict(commands_hex=self.commands,raw_commands_hex=self.raw,errors=self.errors,accepted_connections=self.accepted,thread_stopped=not self.thread.is_alive())


def case_spec(name):
    if name=='version':return ['--version'],b'',None,VERSION
    if name=='help':return ['--help'],b'',None,None
    if name=='ping':return ['--raw','PING'],b'',[b'PING'],b'PONG\n'
    if name=='binary-echo':return ['--quoted-input','--raw','ECHO','"smoke\\x00\\xff\\r\\n"'],b'',[b'ECHO',BINARY],BINARY+b'\n'
    if name=='stdin-echo':return ['-x','--raw','ECHO'],STDIN_BINARY,[b'ECHO',STDIN_BINARY],STDIN_BINARY+b'\n'
    raise ValueError('unknown case '+name)


def output_valid(name,data,expected,tls_feature):
    if name=='help':return (len(data),digest(data))==HELP[tls_feature]
    return data==expected


def run_case(binary,name,folder,role,tls_feature,timeout,binary_hash):
    args,input_data,expected,expected_out=case_spec(name);peer=Peer(expected,timeout) if expected is not None else None
    if peer:
        peer.start();args=['-h','127.0.0.1','-p',str(peer.port),*args]
    env={k:v for k,v in os.environ.items() if not k.startswith('REDISCLI_') and k not in ('FAKETTY','FAKETTY_WITH_PROMPT','LD_PRELOAD','LD_AUDIT')};env.update(LC_ALL='C',LANG='C',TERM='dumb',REDISCLI_HISTFILE=os.devnull,REDISCLI_RCFILE=os.devnull)
    before=digest(binary.read_bytes());started=time.monotonic();expired=False;failure=None;out=b'';err=b'';code=None;proc=None
    try:
        proc=subprocess.Popen([str(binary),*args],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,shell=False)
        try:out,err=proc.communicate(input_data,timeout=timeout)
        except subprocess.TimeoutExpired:expired=True;proc.kill();out,err=proc.communicate(timeout=2)
        code=proc.returncode
    except (OSError,subprocess.SubprocessError) as exc:
        failure=type(exc).__name__+': '+str(exc)
    finally:
        if proc is not None and proc.poll() is None:proc.kill();proc.wait(timeout=2)
        wire=peer.finish() if peer else None
    after=digest(binary.read_bytes());assertions=dict(native_status_zero=passed_status(code,expired),no_spawn_failure=failure is None,empty_stderr=err==b'',exact_output=output_valid(name,out,expected_out,tls_feature),snapshot_unchanged=before==after==binary_hash)
    if peer:assertions.update(exact_command=wire['commands_hex']==[[v.hex() for v in expected]],exact_raw_resp=wire['raw_commands_hex']==[encode(expected).hex()],peer_healthy=wire['accepted_connections']==1 and not wire['errors'] and wire['thread_stopped'])
    record=dict(case=name,role=role,status=native_status(code),timeout=expired,failure=failure,elapsed_seconds=time.monotonic()-started,stdout_hex=out.hex(),stderr_hex=err.hex(),stdout_sha256=digest(out),stdin_hex=input_data.hex(),wire=wire,assertions=assertions,passed=all(assertions.values()))
    (folder/(role+'.stdout')).write_bytes(out);(folder/(role+'.stderr')).write_bytes(err);(folder/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n');return record


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--candidate',type=Path,required=True);parser.add_argument('--tls-feature',action='store_true',help='select TLS-feature help digest; all network cases still plaintext');parser.add_argument('--reference-self',action='store_true',help='repeat each pinned reference case and require exact raw tuple equality');parser.add_argument('--artifacts',type=Path);parser.add_argument('--timeout',type=float,default=5);opts=parser.parse_args()
    if opts.timeout<=0:parser.error('positive timeout required')
    root=opts.artifacts.resolve() if opts.artifacts else Path(tempfile.mkdtemp(prefix='rcli-platform-smoke-'))
    if opts.artifacts:root.mkdir(parents=True,exist_ok=False)
    binary=root/('candidate.exe' if os.name=='nt' else 'candidate.binary');shutil.copyfile(opts.candidate,binary);binary.chmod(stat.S_IREAD|stat.S_IEXEC);sha=digest(binary.read_bytes())
    manifest=dict(source_pin=PIN,candidate=dict(source=str(opts.candidate.resolve()),snapshot=str(binary),sha256=sha),runtime=dict(os_name=os.name,system=platform.system(),python=sys.version.split()[0],machine=platform.machine()),tls_feature=opts.tls_feature,reference_self=opts.reference_self,transport='owned IPv4 plaintext loopback only; no TLS encryption',help_oracle=dict(length=HELP[opts.tls_feature][0],sha256=HELP[opts.tls_feature][1],provenance='retained argument-candidate/help/reference.stdout or argument-tls-candidate/help/reference.stdout'),version_hex=VERSION.hex(),timeout_seconds=opts.timeout,returncode_policy='native raw returncode; POSIX negatives mean signals; Windows DWORD retained, never signal-classified',tool_sha256=digest(Path(__file__).read_bytes()))
    (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n');rows=[]
    for name in CASES:
        folder=root/name;folder.mkdir();one=run_case(binary,name,folder,'first',opts.tls_feature,opts.timeout,sha);row=dict(case=name,passed=one['passed'],assertions=one['assertions'])
        if opts.reference_self:
            two=run_case(binary,name,folder,'repeat',opts.tls_feature,opts.timeout,sha);keys=('stdout_hex','stderr_hex','status','wire','timeout','failure');differences=[k for k in keys if one[k]!=two[k]];row.update(repeat_passed=two['passed'],reference_self_equal=not differences,differences=differences);row['passed']=row['passed'] and two['passed'] and not differences
        rows.append(row);print(name,'PASS' if row['passed'] else 'FAIL',flush=True)
    summary=dict(all_passed=all(v['passed'] for v in rows),passed=sum(v['passed'] for v in rows),total=len(rows),results=rows,manifest=str(root/'manifest.json'))
    (root/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(str(root/'summary.json'),flush=True);return int(not summary['all_passed'])


if __name__=='__main__':raise SystemExit(main())
