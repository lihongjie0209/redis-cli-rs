#!/usr/bin/env python3
"""Read-only shared-prefix weight query baseline: no-move two-master cluster.

Only rebalance --cluster-weight a=1 --cluster-simulate, no empty masters. Source
code first-match provenance is distinct from runtime non-ambiguity acceptance:
weight1/default1 on the balanced path cannot distinguish first versus last.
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

PIN='666220065b7cd5073fde6d176dbd278b510c263c'
IDS={'A':b'a'*40,'B':b'a'*39+b'b'}


class Reader:
    def __init__(self,stream):self.stream=stream;self.raw=bytearray()
    def read(self,n):
        value=self.stream.read(n);self.raw.extend(value);return value
    def readline(self):
        value=self.stream.readline();self.raw.extend(value);return value


class Peers:
    def __init__(self,request):
        self.request=request;self.sockets={}
        for name in IDS:
            sock=socket.socket();sock.bind(('127.0.0.1',0));sock.listen(4);sock.settimeout(.1);self.sockets[name]=sock
        self.ports={name:sock.getsockname()[1] for name,sock in self.sockets.items()}
    def topology(self,myself):
        lines=[]
        for name in IDS:
            port=self.ports[name];bus=port+10000 if port<=55535 else port-10000
            line=IDS[name]+b' 127.0.0.1:'+str(port).encode()+b'@'+str(bus).encode()+b' '+(b'myself,master' if name==myself else b'master')+b' - 0 0 1 connected'+(b' 0-16383' if name=='A' else b'')+b'\n';lines.append(line)
        return b''.join(lines)
    def start(self):
        self.stop=threading.Event();self.lock=threading.Lock();self.threads=[];self.errors=[];self.wire={name:[] for name in IDS};self.raw={name:[] for name in IDS};self.events=[]
        for name in IDS:
            thread=threading.Thread(target=self.accept,args=(name,),daemon=True);self.threads.append(thread);thread.start()
    def accept(self,name):
        while not self.stop.is_set():
            try:conn,_=self.sockets[name].accept()
            except socket.timeout:continue
            except OSError:return
            thread=threading.Thread(target=self.serve,args=(name,conn),daemon=True);self.threads.append(thread);thread.start()
    def serve(self,name,conn):
        try:
            with conn,conn.makefile('rb') as stream:
                conn.settimeout(2);reader=Reader(stream)
                while not self.stop.is_set():
                    reader.raw.clear();args=self.request(reader)
                    if args is None:return
                    with self.lock:
                        self.wire[name].append([v.hex() for v in args]);self.raw[name].append(bytes(reader.raw).hex());self.events.append(dict(endpoint=name,args_hex=[v.hex() for v in args]))
                    upper=[v.upper() for v in args]
                    if upper==[b'INFO']:
                        data=b'# Server\r\nredis_version:8.0.0\r\ncluster_enabled:1\r\n'
                    elif upper==[b'CLUSTER',b'NODES']:data=self.topology(name)
                    elif upper==[b'CLUSTER',b'INFO']:data=b'cluster_state:ok\r\ncluster_slots_assigned:16384\r\ncluster_known_nodes:2\r\n'
                    elif upper==[b'DBSIZE']:
                        conn.sendall(b':0\r\n');continue
                    elif len(upper)==3 and upper[:2]==[b'CLUSTER',b'COUNTKEYSINSLOT'] and args[2].isdigit() and 0<=int(args[2])<16384:
                        conn.sendall(b':0\r\n');continue
                    else:
                        self.errors.append('undeclared/ASM/mutation '+name+' '+repr(args));conn.sendall(b'-ERR forbidden fixture command\r\n');return
                    conn.sendall(b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n')
        except (OSError,ValueError) as exc:
            if not self.stop.is_set():self.errors.append(str(exc))
    def finish(self):
        self.stop.set()
        for thread in list(self.threads):thread.join(3)
        if any(t.is_alive() for t in self.threads):self.errors.append('owned peer deadline')
        return dict(endpoints=self.wire,raw_endpoints=self.raw,events=self.events,errors=self.errors)
    def close(self):
        for sock in self.sockets.values():sock.close()


def capture(peers,binary,root,role,timeout):
    peers.start();env={k:v for k,v in os.environb.items() if not k.startswith(b'REDISCLI_') and k not in (b'FAKETTY',b'FAKETTY_WITH_PROMPT',b'LD_PRELOAD')};env.update({b'LC_ALL':b'C',b'LANG':b'C',b'TERM':b'dumb'})
    argv=[b'redis-cli',b'--cluster',b'rebalance',b'127.0.0.1:'+str(peers.ports['A']).encode(),b'--cluster-weight',b'a=1',b'--cluster-simulate']
    proc=subprocess.Popen(argv,executable=os.fsencode(binary),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env);expired=False
    try:out,err=proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        expired=True;proc.kill();out,err=proc.communicate(timeout=2)
    finally:wire=peers.finish()
    record=dict(status=proc.returncode,timeout=expired,stdout_hex=out.hex(),stderr_hex=err.hex(),wire=wire)
    (root/(role+'.stdout')).write_bytes(out);(root/(role+'.stderr')).write_bytes(err);(root/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n')
    return record


def valid_source(record):
    out=bytes.fromhex(record['stdout_hex'])
    return record['status']==0 and not record['timeout'] and record['stderr_hex']=='' and not record['wire']['errors'] and b'No rebalancing needed!' in out and b'All 16384 slots covered.' in out and b'No such master node' not in out and not any(b'MIGRATE' in bytes.fromhex(arg).upper() or b'SETSLOT' in bytes.fromhex(arg).upper() for event in record['wire']['events'] for arg in event['args_hex'])


def main():
    pin=json.loads((pathlib.Path(__file__).resolve().parents[1]/'docs/reference.json').read_text())
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source',type=pathlib.Path,default=pathlib.Path(pin['source']),help='upstream checkout (default: historical source path in docs/reference.json)')
    parser.add_argument('--reference',type=pathlib.Path,required=True);parser.add_argument('--candidate',type=pathlib.Path);parser.add_argument('--artifacts',type=pathlib.Path,required=True);parser.add_argument('--timeout',type=float,default=5)
    opts=parser.parse_args()
    source_checkout=opts.source.resolve()
    source_commit=subprocess.check_output(['git','-C',str(source_checkout),'rev-parse',PIN]).decode().strip()
    if opts.timeout<=0:parser.error('positive timeout required')
    root=opts.artifacts.resolve();root.mkdir(parents=True,exist_ok=False)
    dependency=pathlib.Path(__file__).with_name('redirect-regressions.py');data=dependency.read_bytes();frozen=root/'request.snapshot.py';frozen.write_bytes(data);spec=importlib.util.spec_from_file_location('query_request',frozen);module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    source=subprocess.check_output(['git','-C',str(source_checkout),'show',source_commit+':src/redis-cli.c']);start=source.index(b'static clusterManagerNode *clusterManagerNodeByAbbreviatedName(const char*name)');end=source.index(b'\n}',start)+2;body=source[start:end];(root/'source-prefix-lookup.c.txt').write_bytes(body)
    manifest=dict(source_checkout=str(source_checkout),source_commit=source_commit,source_function_sha256=hashlib.sha256(body).hexdigest(),request_dependency_sha256=hashlib.sha256(data).hexdigest(),input_query_hex=b'a'.hex(),source_contract_first_match_id_hex=IDS['A'].hex(),runtime_selection_limit='weight1 on balanced path proves non-ambiguity acceptance; first-vs-last node is not independently observable here',binaries={})
    for role in ('reference','candidate'):
        path=getattr(opts,role)
        if path is None:continue
        with path.open('rb') as stream:data=stream.read()
        target=root/(role+'.binary');target.write_bytes(data);target.chmod(0o555);manifest['binaries'][role]=dict(source=str(path.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
    peers=Peers(module.request);manifest['topology_hex']={name:peers.topology(name).hex() for name in IDS};manifest['ports']=peers.ports;(root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    try:
        reference=capture(peers,manifest['binaries']['reference']['snapshot'],root,'reference',opts.timeout);repeat=capture(peers,manifest['binaries']['reference']['snapshot'],root,'reference-repeat',opts.timeout);keys=('status','stdout_hex','stderr_hex','wire');valid=valid_source(reference) and valid_source(repeat);equal=all(reference[k]==repeat[k] for k in keys)
        summary=dict(manifest=manifest,source_expectations_valid=valid,reference_self_equal=equal,candidate_executed=False)
        (root/'source-summary.json').write_text(json.dumps(summary,indent=2)+'\n');print('SOURCE '+('PASS' if valid and equal else 'BLOCKED'),flush=True)
        if opts.candidate is not None and valid and equal:
            candidate=capture(peers,manifest['binaries']['candidate']['snapshot'],root,'candidate',opts.timeout);comparisons={key:reference[key]==candidate[key] for key in keys};summary.update(candidate_executed=True,raw_comparisons=comparisons,passed=all(comparisons.values()) and not candidate['timeout'] and not candidate['wire']['errors']);print('PASS' if summary['passed'] else 'FAIL',flush=True)
        (root/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');return int(not valid or not equal or (opts.candidate is not None and not summary.get('passed',False)))
    finally:peers.close()


if __name__=='__main__':raise SystemExit(main())
