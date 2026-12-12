#!/usr/bin/env python3
"""Native POSIX C-stdio oracle, then ONE valid PUSH/held-PONG observation.

Source+repeat must be healthy before candidate execution. The 300ms held-output
observation is semantic, not byte-timing parity. No official macOS redis-cli
reference, adapter, malformed reply, signal/fault case or production forwarding.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import socket
import stat
import subprocess
import threading
import time

PIN='666220065b7cd5073fde6d176dbd278b510c263c'
NOTICE=b'notice\npayload\n'
READY=b'READY\n'
PING=b'*1\r\n$4\r\nPING\r\n'
PUSH=b'>2\r\n$6\r\nnotice\r\n$7\r\npayload\r\n'
PONG=b'+PONG\r\n'
FINAL=NOTICE+b'PONG\n'
HOLD_NS=300_000_000
DEADLINE=5


def sha(data):return hashlib.sha256(data).hexdigest()


def status_record(status):return dict(status=status,posix_signal=-status if status is not None and status<0 else None)


def freeze(source,pin,destination):
    if not isinstance(pin,str) or len(pin)!=64 or any(c not in '0123456789abcdef' for c in pin):raise ValueError('explicit lowercase SHA256 required')
    if not stat.S_ISREG(source.stat().st_mode):raise ValueError('executable input must be regular')
    data=source.read_bytes()
    if sha(data)!=pin:raise ValueError('executable input SHA mismatch')
    with destination.open('xb') as stream:stream.write(data)
    destination.chmod(0o500)
    if sha(destination.read_bytes())!=pin:raise ValueError('snapshot SHA mismatch')
    return dict(source=str(source.resolve()),snapshot=str(destination),sha256=pin)


def environment():
    env={k:v for k,v in os.environ.items() if not k.startswith('REDISCLI_') and k not in ('FAKETTY','FAKETTY_WITH_PROMPT','LD_PRELOAD','LD_AUDIT','DYLD_INSERT_LIBRARIES','DYLD_FORCE_FLAT_NAMESPACE')};env.update(LC_ALL='C',LANG='C',TERM='dumb');return env


class Capture:
    def __init__(self,stream):
        self.stream=stream;self.data=bytearray();self.lock=threading.Lock();self.errors=[]
        def drain():
            try:
                while True:
                    chunk=stream.read(1)
                    if not chunk:break
                    with self.lock:self.data.extend(chunk)
            except (OSError,ValueError) as error:self.errors.append(type(error).__name__+': '+str(error))
        self.thread=threading.Thread(target=drain,daemon=True);self.thread.start()
    def snapshot(self):
        with self.lock:return bytes(self.data)


def wait_for(proc,capture,token):
    end=time.monotonic()+DEADLINE
    while time.monotonic()<end:
        if token in capture.snapshot():return True
        if proc.poll() is not None:return False
        time.sleep(.005)
    return False


def held_observation(proc,capture):
    start=time.monotonic_ns();end=start+HOLD_NS;alive=True
    while time.monotonic_ns()<end:
        alive=alive and proc.poll() is None
        time.sleep(.005)
    return dict(held_stdout_hex=capture.snapshot().hex(),hold_elapsed_ns=time.monotonic_ns()-start,hold_while_alive=alive and proc.poll() is None,alive_before_release=proc.poll() is None)


def finish(proc,out,err):
    expired=False
    try:proc.wait(timeout=DEADLINE)
    except subprocess.TimeoutExpired:expired=True;proc.kill();proc.wait(timeout=2)
    out.thread.join(2);err.thread.join(2);stopped=not out.thread.is_alive() and not err.thread.is_alive()
    row=dict(**status_record(proc.returncode),timeout=expired,stdout_hex=out.snapshot().hex(),stderr_hex=err.snapshot().hex(),readers_stopped=stopped,reader_errors=out.errors+err.errors)
    if stopped:proc.stdout.close();proc.stderr.close()
    return row


def save(row,folder):
    folder.mkdir(exist_ok=False)
    (folder/'stdout.raw').write_bytes(bytes.fromhex(row.get('stdout_hex','')));(folder/'stderr.raw').write_bytes(bytes.fromhex(row.get('stderr_hex','')));(folder/'result.json').write_text(json.dumps(row,indent=2)+'\n')


def observe_oracle(binary,folder):
    proc=None;row=dict(**status_record(None),timeout=False,stdout_hex='',stderr_hex='',readers_stopped=True,reader_errors=[],failure=None,gate_ready=False,alive_before_release=False,held_stdout_hex='',hold_elapsed_ns=0,hold_while_alive=False,events=[])
    try:
        proc=subprocess.Popen([str(binary)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=environment(),shell=False);out,err=Capture(proc.stdout),Capture(proc.stderr);ready=wait_for(proc,err,READY);row.update(gate_ready=ready);row['events'].append(dict(event='READY-observed' if ready else 'READY-not-observed',ns=time.monotonic_ns()));row.update(held_observation(proc,out));row['events'].append(dict(event='held-window-finished',ns=time.monotonic_ns(),stdout_hex=row['held_stdout_hex']))
        if proc.poll() is None:proc.stdin.write(b'G');proc.stdin.flush();row['events'].append(dict(event='raw-input-release',ns=time.monotonic_ns(),bytes_hex='47'))
        proc.stdin.close();row.update(finish(proc,out,err))
    except (OSError,ValueError,subprocess.SubprocessError) as error:
        row['failure']=type(error).__name__+': '+str(error)
        if proc is not None:
            if proc.poll() is None:proc.kill();proc.wait(timeout=2)
            if 'out' in locals():row.update(finish(proc,out,err))
    row['assertions']=source_assertions(row);row['passed']=all(row['assertions'].values());save(row,folder);return row


def read_ping(conn):
    raw=bytearray()
    while len(raw)<len(PING):
        part=conn.recv(len(PING)-len(raw))
        if not part:raise ValueError('incomplete PING')
        raw.extend(part)
    if bytes(raw)!=PING:raise ValueError('unexpected complete command')
    return bytes(raw)


class Peer:
    def __init__(self):
        self.listener=socket.socket(socket.AF_INET,socket.SOCK_STREAM);self.listener.bind(('127.0.0.1',0));self.listener.listen(1);self.listener.settimeout(DEADLINE);self.port=self.listener.getsockname()[1];self.sent=threading.Event();self.release=threading.Event();self.active=None;self.record=dict(raw_hex='',trailing_client_hex='',errors=[],push_sent=False,inband_held_during_observation=False,released=False,response_sent=False,worker_stopped=False,forced_cleanup=False,events=[]);self.worker=threading.Thread(target=self.serve,daemon=True)
    def serve(self):
        try:
            with self.listener.accept()[0] as conn:
                self.active=conn;conn.settimeout(DEADLINE);self.record['raw_hex']=read_ping(conn).hex();conn.sendall(PUSH);self.record['push_sent']=True;self.record['events'].append(dict(event='valid-PUSH-sent',ns=time.monotonic_ns(),bytes_hex=PUSH.hex()));self.sent.set()
                if not self.release.wait(DEADLINE):raise TimeoutError('owned inband release deadline')
                self.record['released']=True;conn.sendall(PONG);self.record['response_sent']=True;self.record['events'].append(dict(event='inband-PONG-sent',ns=time.monotonic_ns(),bytes_hex=PONG.hex()));self.record['trailing_client_hex']=conn.recv(4096).hex()
        except (OSError,ValueError,TimeoutError) as error:self.record['errors'].append(type(error).__name__+': '+str(error));self.sent.set()
        finally:self.active=None
    def finish(self):
        self.release.set();self.worker.join(DEADLINE+1)
        if self.worker.is_alive():
            self.record['forced_cleanup']=True
            if self.active is not None:
                try:self.active.shutdown(socket.SHUT_RDWR)
                except OSError:pass
                self.active.close()
            self.listener.close();self.worker.join(1)
        self.listener.close();self.record['worker_stopped']=not self.worker.is_alive();return self.record


def observe_candidate(binary,folder):
    peer=Peer();proc=None;row=dict(**status_record(None),timeout=False,stdout_hex='',stderr_hex='',readers_stopped=True,reader_errors=[],failure=None,gate_ready=False,alive_before_release=False,held_stdout_hex='',hold_elapsed_ns=0,hold_while_alive=False)
    peer.worker.start()
    try:
        proc=subprocess.Popen([str(binary),'-h','127.0.0.1','-p',str(peer.port),'--raw','--show-pushes','yes','PING'],stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=environment(),shell=False);out,err=Capture(proc.stdout),Capture(proc.stderr);row['gate_ready']=peer.sent.wait(DEADLINE);row.update(held_observation(proc,out));peer.record['inband_held_during_observation']=peer.record['push_sent'] and not peer.release.is_set() and not peer.record['released'];peer.release.set();row.update(finish(proc,out,err))
    except (OSError,ValueError,subprocess.SubprocessError) as error:
        row['failure']=type(error).__name__+': '+str(error);peer.release.set()
        if proc is not None:
            if proc.poll() is None:proc.kill();proc.wait(timeout=2)
            if 'out' in locals():row.update(finish(proc,out,err))
    finally:row['peer']=peer.finish()
    row['assertions']=candidate_assertions(row);row['passed']=all(row['assertions'].values());save(row,folder);return row


def common_assertions(row):
    return dict(status_zero=row.get('status')==0 and row.get('posix_signal') is None,no_timeout=row.get('timeout') is False,no_failure=row.get('failure') is None,readers_stopped=row.get('readers_stopped') is True,no_reader_errors=row.get('reader_errors')==[],gate_ready=row.get('gate_ready') is True,alive_before_release=row.get('alive_before_release') is True,held_while_alive=row.get('hold_while_alive') is True,held_stdout_empty=row.get('held_stdout_hex')=='',held_window_semantic=row.get('hold_elapsed_ns',0)>=HOLD_NS)


def source_assertions(row):
    checks=common_assertions(row);checks.update(exact_final15=row.get('stdout_hex')==NOTICE.hex(),exact_READY_marker=row.get('stderr_hex')==READY.hex());return checks


def candidate_assertions(row):
    checks=common_assertions(row);peer=row.get('peer',{});checks.update(exact_final=row.get('stdout_hex')==FINAL.hex(),empty_stderr=row.get('stderr_hex')=='',complete_wire=peer.get('raw_hex')==PING.hex() and peer.get('trailing_client_hex')=='',no_peer_errors=peer.get('errors')==[],valid_push_sent=peer.get('push_sent') is True,inband_held=peer.get('inband_held_during_observation') is True,released=peer.get('released') is True,response_sent=peer.get('response_sent') is True,worker_stopped=peer.get('worker_stopped') is True,no_forced_cleanup=peer.get('forced_cleanup') is False);return checks


def run_suite(oracle,candidate,root):
    first=observe_oracle(oracle,root/'source');repeat=observe_oracle(oracle,root/'source-repeat');source_valid=all(source_assertions(first).values()) and all(source_assertions(repeat).values());equal=all(first.get(k)==repeat.get(k) for k in ('status','posix_signal','timeout','stdout_hex','stderr_hex','readers_stopped','reader_errors','failure'));summary=dict(source_valid=source_valid,reference_self_equal=equal,source_results=[first,repeat],candidate_executed=False,candidate=None,all_passed=False,scope='Native C stdio layer + one valid CLI PUSH callback; not an official macOS CLI reference or byte-timing parity')
    (root/'source-validation.json').write_text(json.dumps(summary,indent=2)+'\n')
    if source_valid and equal:
        result=observe_candidate(candidate,root/'candidate');summary.update(candidate_executed=True,candidate=result,all_passed=all(candidate_assertions(result).values()))
    (root/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');return summary


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ('oracle','candidate','artifacts'):p.add_argument('--'+key,type=Path,required=True)
    for key in ('oracle-sha256','candidate-sha256'):p.add_argument('--'+key,required=True)
    args=p.parse_args()
    if os.name!='posix' or platform.system() not in ('Linux','Darwin'):p.error('native POSIX Linux/Darwin only; no Windows status reinterpretation')
    root=args.artifacts.resolve();root.mkdir(parents=True,exist_ok=False)
    try:
        oracle=freeze(args.oracle,args.oracle_sha256,root/'oracle.binary');candidate=freeze(args.candidate,args.candidate_sha256,root/'candidate.binary');c_source=Path(__file__).with_name('posix-stdio-oracle.c')
        manifest=dict(kind='native-POSIX-stdio-layer-then-valid-PUSH',oracle=oracle,candidate=candidate,tool_sha256=sha(Path(__file__).read_bytes()),oracle_source_sha256=sha(c_source.read_bytes()),runtime=dict(os_name=os.name,system=platform.system(),machine=platform.machine(),python=platform.python_version()),locale='C',hold_window_ns=HOLD_NS,hold_policy='Semantic held-empty observation while process alive, not exact timing equality',callback_source=PIN+':src/redis-cli.c cliPushHandler fwrite/no fflush; cliReadReply flush',oracle_policy='Standalone standard C fwrite/stderrREADY/rawread/normalreturn; not official macOS redis-cli or historical compiler attestation')
        (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n');summary=run_suite(Path(oracle['snapshot']),Path(candidate['snapshot']),root)
        if sha((root/'oracle.binary').read_bytes())!=args.oracle_sha256 or sha((root/'candidate.binary').read_bytes())!=args.candidate_sha256:raise ValueError('snapshot changed during run')
        print(json.dumps(dict(source_valid=summary['source_valid'],reference_self_equal=summary['reference_self_equal'],candidate_executed=summary['candidate_executed'],all_passed=summary['all_passed'])));return int(not summary['all_passed'])
    except (OSError,ValueError,subprocess.SubprocessError) as error:
        (root/'harness-failure.json').write_text(json.dumps(dict(error_type=type(error).__name__,error=str(error),healthy_acceptance=False),indent=2)+'\n');p.exit(1,'POSIX stdio gate: '+str(error)+'\n')


if __name__=='__main__':raise SystemExit(main())
