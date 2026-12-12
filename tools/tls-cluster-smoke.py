#!/usr/bin/env python3
"""Owned three-master TLS-only cluster semantic smoke, source before candidate.

Not original cluster20 and not byte parity: node IDs, ports, ordering and timing
vary. Raw CLI tuples/state transcripts remain unnormalized; raw_tuple_equal is
reported independently. Only create/check/call PING stages are authorized.
"""
import argparse
import hashlib
import json
import os
import pathlib
import signal
import socket
import ssl
import subprocess
import time

PIN='666220065b7cd5073fde6d176dbd278b510c263c'


def encode(args):
    return b'*%d\r\n'%len(args)+b''.join(b'$%d\r\n'%len(a)+a+b'\r\n' for a in args)


class Reader:
    def __init__(self, stream):
        self.stream,self.raw=stream,bytearray()
    def read(self,n):
        data=self.stream.read(n);self.raw.extend(data);return data
    def readline(self):
        data=self.stream.readline();self.raw.extend(data);return data


def reply(stream):
    line=stream.readline()
    if not line.endswith(b'\r\n'):
        raise ValueError('incomplete RESP line')
    kind,value=line[:1],line[1:-2]
    if kind in (b'+',b'-'):
        return value if kind==b'+' else {'error_hex':value.hex()}
    if kind==b':':
        return int(value)
    if kind==b'$':
        n=int(value)
        if n==-1:return None
        data=stream.read(n)
        if len(data)!=n or stream.read(2)!=b'\r\n':raise ValueError('partial bulk')
        return data
    if kind==b'*':
        return [reply(stream) for _ in range(int(value))]
    raise ValueError('unsupported query response '+repr(line))


def json_value(value):
    if isinstance(value,bytes):return {'bytes_hex':value.hex()}
    if isinstance(value,list):return [json_value(v) for v in value]
    return value


def query(context,port,args,records):
    wire=encode(args)
    with socket.create_connection(('127.0.0.1',port),timeout=2) as raw:
        with context.wrap_socket(raw,server_hostname='localhost') as conn:
            conn.settimeout(2)
            with conn.makefile('rb') as stream:
                reader=Reader(stream);value=reply_after_send(conn,reader,wire)
            records.append(dict(port=port,request_hex=wire.hex(),reply_hex=bytes(reader.raw).hex(),parsed=json_value(value),tls_version=conn.version()))
            return value


def reply_after_send(conn,reader,wire):
    conn.sendall(wire)
    return reply(reader)


def stop(proc):
    if proc.poll() is None:
        try:os.killpg(proc.pid,signal.SIGTERM)
        except ProcessLookupError:return
        try:proc.wait(timeout=2)
        except subprocess.TimeoutExpired:
            try:os.killpg(proc.pid,signal.SIGKILL)
            except ProcessLookupError:pass
            proc.wait(timeout=2)


def run_cli(binary,args,directory,name,timeout,env):
    proc=subprocess.Popen([binary]+args,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,start_new_session=True)
    expired=False;started=time.monotonic()
    try:out,err=proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        expired=True;stop(proc);out,err=proc.communicate()
    (directory/(name+'.stdout')).write_bytes(out)
    (directory/(name+'.stderr')).write_bytes(err)
    record=dict(argv=[binary]+args,status=proc.returncode,timeout=expired,elapsed_seconds=time.monotonic()-started,stdout_hex=out.hex(),stderr_hex=err.hex())
    (directory/(name+'.json')).write_text(json.dumps(record,indent=2)+'\n')
    return record


def network_config(port,bus):
    return ['port 0',f'tls-port {port}',f'cluster-port {bus}',f'cluster-announce-tls-port {port}',f'cluster-announce-bus-port {bus}']


def run_role(role,manifest,root):
    directory=root/role
    directory.mkdir(exist_ok=False)
    certs=root/'certs'
    context=ssl.create_default_context(cafile=str(certs/'ca.crt'))
    context.load_cert_chain(str(certs/'client.crt'),str(certs/'client.key'))
    env={k:v for k,v in os.environ.items() if not k.startswith('REDISCLI_') and k not in ('FAKETTY','FAKETTY_WITH_PROMPT')}
    env.update(LC_ALL='C',TERM='dumb')
    reservations=[];procs=[];logs=[];records=[];stages={};state=[];errors=[]
    began=time.monotonic()
    try:
        # Reserve all six independently free loopback TLS/bus ports first.
        for _ in range(6):
            sock=socket.socket();sock.bind(('127.0.0.1',0));reservations.append(sock)
        ports=[reservations[i].getsockname()[1] for i in range(0,6,2)]
        buses=[reservations[i].getsockname()[1] for i in range(1,6,2)]
        for i,(port,bus) in enumerate(zip(ports,buses)):
            node=directory/('node'+str(i));node.mkdir()
            config=node/'redis.conf'
            lines=network_config(port,bus)+['bind 127.0.0.1','protected-mode no','tls-auth-clients yes',f'tls-cert-file {certs}/server.crt',f'tls-key-file {certs}/server.key',f'tls-ca-cert-file {certs}/ca.crt',f'tls-client-cert-file {certs}/client.crt',f'tls-client-key-file {certs}/client.key','cluster-enabled yes','tls-cluster yes','tls-replication yes','cluster-node-timeout 1000','cluster-config-file nodes.conf',f'cluster-announce-ip 127.0.0.1','appendonly no','save ""',f'dir {node}']
            config.write_text('\n'.join(lines)+'\n')
            reservations[i*2].close();reservations[i*2+1].close()
            log=(node/'server.log').open('wb');logs.append(log)
            proc=subprocess.Popen([manifest['binaries']['server']['snapshot'],str(config)],stdout=log,stderr=subprocess.STDOUT,start_new_session=True);procs.append(proc)
            deadline=time.monotonic()+5
            while True:
                try:
                    if query(context,port,[b'PING'],records)==b'PONG':break
                except (OSError,ValueError):pass
                if proc.poll() is not None or time.monotonic()>deadline:raise RuntimeError('owned TLS server startup failed node'+str(i))
                time.sleep(.05)
        tls=['--tls','--cacert',str(certs/'ca.crt'),'--cert',str(certs/'client.crt'),'--key',str(certs/'client.key')]
        addresses=['127.0.0.1:'+str(p) for p in ports]
        binary=manifest['binaries'][role]['snapshot']
        stages['create']=run_cli(binary,tls+['--cluster','create']+addresses+['--cluster-replicas','0','--cluster-yes'],directory,'create',25,env)
        if stages['create']['status']!=0 or stages['create']['timeout']:raise RuntimeError('create stage failed')
        deadline=time.monotonic()+12
        while True:
            infos=[query(context,p,[b'CLUSTER',b'INFO'],records) for p in ports]
            if all(isinstance(v,bytes) and b'cluster_state:ok\r\n' in v for v in infos):break
            if time.monotonic()>deadline:raise RuntimeError('cluster state did not converge')
            time.sleep(.1)
        stages['check']=run_cli(binary,tls+['--cluster','check',addresses[0]],directory,'check',10,env)
        stages['call']=run_cli(binary,tls+['--cluster','call',addresses[0],'PING'],directory,'call',10,env)
        for port,bus in zip(ports,buses):
            info=query(context,port,[b'CLUSTER',b'INFO'],records)
            nodes=query(context,port,[b'CLUSTER',b'NODES'],records)
            slots=query(context,port,[b'CLUSTER',b'SLOTS'],records)
            config=query(context,port,[b'CONFIG',b'GET',b'port'],records)
            pong=query(context,port,[b'PING'],records)
            masters=sum(b'master' in line.split()[2].split(b',') for line in nodes.splitlines())
            ranges=[(slot[0],slot[1]) for slot in slots]
            owned=set()
            for start,end in ranges:owned.update(range(start,end+1))
            plain=b'';plain_error=None
            try:
                with socket.create_connection(('127.0.0.1',port),timeout=1) as raw:
                    raw.settimeout(1);raw.sendall(encode([b'PING']));plain=raw.recv(128)
            except OSError as exc:plain_error=str(exc)
            valid=(b'cluster_state:ok\r\n' in info and b'cluster_slots_assigned:16384\r\n' in info and b'cluster_known_nodes:3\r\n' in info and masters==3 and len(nodes.splitlines())==3 and owned==set(range(16384)) and sum(end-start+1 for start,end in ranges)==16384 and config==[b'port',b'0'] and pong==b'PONG' and b'PONG' not in plain)
            state.append(dict(tls_port=port,bus_port=bus,info_hex=info.hex(),nodes_hex=nodes.hex(),slots=json_value(slots),masters=masters,slot_count=len(owned),plain_port_config=json_value(config),plaintext_probe_hex=plain.hex(),plaintext_probe_error=plain_error,pong=pong.hex(),semantic_valid=valid))
        call_out=bytes.fromhex(stages['call']['stdout_hex'])
        semantic_valid=(all(v['semantic_valid'] for v in state) and len(state)==3 and all(v['status']==0 and not v['timeout'] for v in stages.values()) and call_out.count(b'PONG')==3)
    except (OSError,ValueError,RuntimeError,ssl.SSLError) as exc:
        errors.append(str(exc));semantic_valid=False
    finally:
        for proc in procs:stop(proc)
        for sock in reservations:sock.close()
        for stream in logs:stream.close()
        (directory/'queries.json').write_text(json.dumps(records,indent=2)+'\n')
        (directory/'states.json').write_text(json.dumps(state,indent=2)+'\n')
    result=dict(role=role,category='actual-encryption-semantic-not-byte-parity',semantic_valid=semantic_valid,errors=errors,stages=stages,node_states=state,elapsed_seconds=time.monotonic()-began)
    (directory/'result.json').write_text(json.dumps(result,indent=2)+'\n')
    return result


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--phase',choices=['reference','candidate'],required=True)
    for flag in ('reference','candidate','server','tls-assets','artifacts'):
        parser.add_argument('--'+flag,type=pathlib.Path,required=flag=='artifacts')
    opts=parser.parse_args();root=opts.artifacts.resolve()
    if opts.phase=='reference':
        for flag in ('reference','candidate','server','tls_assets'):
            if getattr(opts,flag) is None:parser.error('reference phase requires --'+flag.replace('_','-'))
        root.mkdir(parents=True,exist_ok=False);(root/'certs').mkdir()
        manifest=dict(source_commit=PIN,binaries={},assets={})
        for role in ('reference','candidate','server'):
            source=getattr(opts,role)
            with source.open('rb') as stream:data=stream.read()
            target=root/(role+'.binary');target.write_bytes(data);target.chmod(0o755)
            manifest['binaries'][role]=dict(source=str(source.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
        for name in ('ca.crt','server.crt','server.key','client.crt','client.key'):
            source=opts.tls_assets/name;data=source.read_bytes();target=root/'certs'/name;target.write_bytes(data);target.chmod(0o600)
            manifest['assets'][name]=dict(source=str(source.resolve()),sha256=hashlib.sha256(data).hexdigest())
        (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    else:
        manifest=json.loads((root/'manifest.json').read_text())
        reference=json.loads((root/'reference'/'result.json').read_text())
        if not reference['semantic_valid']:parser.error('source-first semantic expectations invalid; candidate not authorized by fixture')
    result=run_role(opts.phase,manifest,root)
    if opts.phase=='candidate':
        reference=json.loads((root/'reference'/'result.json').read_text())
        def tuples(row):return {k:(v['stdout_hex'],v['stderr_hex'],v['status']) for k,v in row['stages'].items()}
        summary=dict(category='semantic-actual-encryption-not-original20',source_expectations_valid=reference['semantic_valid'],candidate_semantic_valid=result['semantic_valid'],raw_tuple_equal=tuples(reference)==tuples(result),binaries=manifest['binaries'])
        (root/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(json.dumps(summary),flush=True)
    else:print(json.dumps(dict(source_expectations_valid=result['semantic_valid'],errors=result['errors'],stages={k:v['status'] for k,v in result['stages'].items()})),flush=True)
    return int(not result['semantic_valid'])


if __name__=='__main__':
    raise SystemExit(main())
