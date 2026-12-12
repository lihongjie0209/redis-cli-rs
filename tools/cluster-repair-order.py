#!/usr/bin/env python3
"""Canonical7,2 Case4 repair byte/wire fixture; no real Redis or FIX mutation.

Default two owned fake masters model STABLE acknowledgements; opt-in first-peer
uses three masters for zero-key Case3 endpoint/ID proof. A owns all slots and is
sole migrator7 then2 to B; B has no slots/importers. COUNT replies integer0.
Source validation and a complete reference repeat precede candidate execution.
Owner COUNT extras remain a separate comparison, never stripped from wire.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import re
import socket
import subprocess
import threading

spec=importlib.util.spec_from_file_location('redirect',pathlib.Path(__file__).with_name('redirect-regressions.py'))
redirect=importlib.util.module_from_spec(spec)
spec.loader.exec_module(redirect)
IDS={'A':b'a'*40,'B':b'b'*40,'C':b'c'*40}
SCENARIOS={'canonical': ([b'7',b'2'],[7,2]), 'aliases': ([b'0002',b'2'],[2,2]), 'prefix': ([b'2tail'],[2]), 'first-peer': ([b'2',b'2'],[2]), 'first-peer-alias': ([b'0002',b'2'],[2,2])}
SLOT_NUMBERS={b'7':7,b'2':2,b'0002':2,b'2tail':2}


class WireReader:
    def __init__(self,stream):
        self.stream=stream;self.raw=bytearray()
    def readline(self):
        data=self.stream.readline();self.raw.extend(data);return data
    def read(self,n):
        data=self.stream.read(n);self.raw.extend(data);return data


class Peers:
    def __init__(self,scenario='canonical'):
        self.scenario=scenario
        self.names=('A','B','C') if scenario in ('first-peer','first-peer-alias') else ('A','B')
        self.listeners={}
        for name in self.names:
            listener=socket.socket();listener.bind(('127.0.0.1',0));listener.listen(4);listener.settimeout(.1)
            self.listeners[name]=listener
        self.ports={name:s.getsockname()[1] for name,s in self.listeners.items()}

    def start(self):
        self.stop=threading.Event();self.lock=threading.Lock();self.threads=[]
        self.raw_slots=list(SCENARIOS[self.scenario][0]);self.open_slots=[SLOT_NUMBERS[k] for k in self.raw_slots];self.raw_targets=['B','C'] if self.scenario in ('first-peer','first-peer-alias') else ['B']*len(self.raw_slots);self.imports={'B','C'} if self.scenario in ('first-peer','first-peer-alias') else set();self.owners={name:'A' for name in self.names};self.wire={name:[] for name in self.names};self.raw_wire={name:[] for name in self.names};self.events=[];self.errors=[];self.effects=[]
        for name in self.names:
            thread=threading.Thread(target=self.accept,args=(name,),daemon=True);self.threads.append(thread);thread.start()

    def topology(self,myself):
        lines=[]
        for name in self.names:
            port=self.ports[name];bus=port+10000 if port<=55535 else port-10000
            flags=b'myself,master' if name==myself else b'master'
            base=IDS[name]+b' 127.0.0.1:'+str(port).encode()+b'@'+str(bus).encode()+b' '+flags+b' - 0 0 1 connected'
            if name=='A':
                base+=b' 0-16383' if self.owners[myself]=='A' else b' 0-1 3-16383'
                base+=b''.join(b' ['+key+b'->-'+IDS[target]+b']' for key,target in zip(self.raw_slots,self.raw_targets))
            elif name==self.owners[myself]:
                base+=b' 2'
            if name in self.imports:
                base+=b' [2-<-'+IDS['A']+b']'
            lines.append(base+b'\n')
        return b''.join(lines)

    def accept(self,name):
        while not self.stop.is_set():
            try:conn,_=self.listeners[name].accept()
            except socket.timeout:continue
            except OSError:return
            thread=threading.Thread(target=self.serve,args=(name,conn),daemon=True)
            self.threads.append(thread);thread.start()

    def serve(self,name,conn):
        try:
            with conn,conn.makefile('rb') as stream:
                conn.settimeout(2)
                reader=WireReader(stream)
                while not self.stop.is_set():
                    reader.raw.clear()
                    args=redirect.request(reader)
                    if args is None:return
                    with self.lock:
                        self.wire[name].append(args)
                        self.raw_wire[name].append(bytes(reader.raw).hex())
                        self.events.append(dict(endpoint=name,args_hex=[a.hex() for a in args]))
                        upper=[arg.upper() for arg in args]
                        if upper==[b'INFO']:
                            data=b'# Server\r\nredis_version:8.0.0\r\ncluster_enabled:1\r\n'
                            response=b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n'
                        elif upper==[b'DBSIZE']:
                            response=b':0\r\n'
                        elif upper==[b'CLUSTER',b'NODES']:
                            data=self.topology(name);response=b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n'
                        elif upper==[b'CLUSTER',b'INFO']:
                            data=b'cluster_state:ok\r\ncluster_slots_assigned:16384\r\ncluster_known_nodes:'+str(len(self.names)).encode()+b'\r\n'
                            response=b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n'
                        elif len(upper)==3 and upper[:2]==[b'CLUSTER',b'COUNTKEYSINSLOT'] and args[2] in (b'7',b'2'):
                            response=b':0\r\n'
                        elif self.scenario in ('first-peer','first-peer-alias') and len(upper)==4 and upper[:2]==[b'CLUSTER',b'GETKEYSINSLOT'] and args[2]==b'2' and name=='A':
                            response=b'*0\r\n'
                        elif self.scenario in ('first-peer','first-peer-alias') and len(upper) in (4,5) and upper[:2]==[b'CLUSTER',b'SETSLOT'] and args[2]==b'2':
                            effect=upper[3].decode()
                            if effect not in ('IMPORTING','MIGRATING','NODE','STABLE') or (len(args)==5 and args[4] not in IDS.values()):
                                raise ValueError('unexpected Case3 effect '+repr(args))
                            self.effects.append(dict(endpoint=name,slot=2,effect=effect,peer_hex=args[4].hex() if len(args)==5 else None))
                            if effect=='MIGRATING':
                                target=next(n for n,value in IDS.items() if value==args[4]);self.raw_slots=[b'2'];self.raw_targets=[target]
                            elif effect=='IMPORTING':self.imports.add(name)
                            elif effect=='NODE':
                                self.owners[name]=next(n for n,value in IDS.items() if value==args[4]);self.imports.discard(name)
                                if name=='A':self.raw_slots=[];self.raw_targets=[];self.open_slots=[]
                            elif effect=='STABLE':self.imports.discard(name)
                            response=b'+OK\r\n'
                        elif len(upper)==4 and upper[:2]==[b'CLUSTER',b'SETSLOT'] and args[2] in (b'7',b'2') and upper[3]==b'STABLE' and name=='A':
                            slot=int(args[2]);self.effects.append(dict(endpoint=name,slot=slot,effect='STABLE'))
                            self.open_slots=[value for value in self.open_slots if value!=slot]
                            self.raw_slots=[key for key in self.raw_slots if SLOT_NUMBERS[key]!=slot]
                            response=b'+OK\r\n'
                        else:
                            self.errors.append('unexpected '+name+' '+repr(args));response=b'-ERR unexpected fixture command\r\n'
                    conn.sendall(response)
        except (OSError,ValueError) as exc:
            if not self.stop.is_set():self.errors.append(name+': '+str(exc))

    def finish(self):
        self.stop.set()
        for thread in list(self.threads):thread.join(3)
        if any(t.is_alive() for t in self.threads):self.errors.append('owned fixture deadline')
        return dict(endpoints={name:[[arg.hex() for arg in args] for args in wire] for name,wire in self.wire.items()},raw_endpoints=self.raw_wire,events=self.events,effects=self.effects,errors=self.errors,remaining_open=self.open_slots,remaining_raw_keys_hex=[key.hex() for key in self.raw_slots],remaining_importing_nodes=[name for name in self.names if name in self.imports],configured_node_views=self.owners)

    def close(self):
        for listener in self.listeners.values():listener.close()


def capture(peers,binary,root,role,timeout):
    peers.start()
    initial={name:peers.topology(name).hex() for name in peers.names}
    env={k:v for k,v in os.environb.items() if not k.startswith(b'REDISCLI_') and k not in (b'FAKETTY',b'FAKETTY_WITH_PROMPT',b'LD_PRELOAD')}
    env.update({b'LC_ALL':b'C',b'LANG':b'C',b'TERM':b'dumb'})
    argv=[b'redis-cli',b'--cluster',b'fix',b'127.0.0.1:'+str(peers.ports['A']).encode(),b'--cluster-yes']
    proc=subprocess.Popen(argv,executable=os.fsencode(binary),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
    expired=False
    try:out,err=proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        expired=True;proc.kill();out,err=proc.communicate(timeout=2)
    finally:wire=peers.finish()
    banners=[int(v) for v in re.findall(rb'>>> Fixing open slot ([0-9]+)',out)]
    case4=[int(v) for v in re.findall(rb'>>> Case 4: Closing slot ([0-9]+)',out)]
    counts={name:[int(bytes.fromhex(args[2])) for args in commands if len(args)==3 and [bytes.fromhex(a).upper() for a in args[:2]]==[b'CLUSTER',b'COUNTKEYSINSLOT']] for name,commands in wire['endpoints'].items()}
    stable=[effect['slot'] for effect in wire['effects'] if effect['effect']=='STABLE']
    movement=[event for event in wire['events'] if len(event['args_hex'])>1 and bytes.fromhex(event['args_hex'][1]).upper() in (b'SETSLOT',b'GETKEYSINSLOT')]
    case3=[int(v) for v in re.findall(rb'>>> Case 3: Moving slot ([0-9]+)',out)]
    union_line=next((line for line in out.splitlines() if b'[WARNING] The following slots are open:' in line),b'')
    record=dict(movement_sequence=movement,case3_slots=case3,all_count_slots=counts,endpoint_ports=peers.ports,raw_slot_keys_hex=[key.hex() for key in SCENARIOS[peers.scenario][0]],union_warning_hex=union_line.hex(),status=proc.returncode,timeout=expired,stdout_hex=out.hex(),stderr_hex=err.hex(),wire=wire,initial_topology=initial,banner_slots=banners,case4_slots=case4,stable_slots=stable,configured_owner_count_slots=counts['A'],nonowner_count_slots=counts['B'])
    (root/(role+'.stdout')).write_bytes(out);(root/(role+'.stderr')).write_bytes(err)
    (root/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n')
    return record


def expected_nonowner_counts():
    # Source6731 owners pass and6795 importer-detection pass both count B.
    return [7,7,2,2]


def expected_first_peer_sequence():
    return [('B',[b'CLUSTER',b'SETSLOT',b'2',b'importing',IDS['A']]),('A',[b'CLUSTER',b'SETSLOT',b'2',b'migrating',IDS['B']]),('A',[b'CLUSTER',b'GETKEYSINSLOT',b'2',b'10']),('B',[b'CLUSTER',b'SETSLOT',b'2',b'node',IDS['B']]),('A',[b'CLUSTER',b'SETSLOT',b'2',b'node',IDS['B']]),('C',[b'CLUSTER',b'SETSLOT',b'2',b'node',IDS['B']]),('C',[b'CLUSTER',b'SETSLOT',b'2',b'STABLE'])]


def source_valid(record,scenario='canonical'):
    if scenario in ('first-peer','first-peer-alias'):
        expected=expected_first_peer_sequence()
        attempts=2 if scenario=='first-peer-alias' else 1
        sequence=[dict(endpoint=name,args_hex=[arg.hex() for arg in args]) for name,args in expected]*attempts
        banner=b'>>> Case 3: Moving slot 2 from 127.0.0.1:'+str(record['endpoint_ports']['A']).encode()+b' to 127.0.0.1:'+str(record['endpoint_ports']['B']).encode()+b' and closing it on all the other importing nodes.'
        return record['status']==0 and not record['timeout'] and record['stderr_hex']=='' and not record['wire']['errors'] and not record['wire']['remaining_open'] and record['banner_slots']==[2]*attempts and record['case3_slots']==[2]*attempts and record['case4_slots']==[] and record['all_count_slots']=={'A':[],'B':[2,2]*attempts,'C':[2,2]*attempts} and record['movement_sequence']==sequence and banner in bytes.fromhex(record['stdout_hex'])
    if scenario!='canonical':
        expected=SCENARIOS[scenario][1]
        counts=[slot for slot in expected for _ in range(2)]
        expected_keys=SCENARIOS[scenario][0]
        warning=bytes.fromhex(record['union_warning_hex'])
        prefix=b'[WARNING] The following slots are open: '
        raw=warning[warning.index(prefix)+len(prefix):].removesuffix(b'.') if prefix in warning else b''
        source_union_valid=set(raw.split(b','))==set(expected_keys) and len(raw.split(b','))==len(set(expected_keys))
        return record['status']==0 and not record['timeout'] and record['stderr_hex']=='' and not record['wire']['errors'] and not record['wire']['remaining_open'] and not record['wire']['remaining_raw_keys_hex'] and record['banner_slots']==expected and record['case4_slots']==expected and record['stable_slots']==expected and record['configured_owner_count_slots']==[] and record['nonowner_count_slots']==counts and source_union_valid
    return record['status']==0 and not record['timeout'] and record['stderr_hex']=='' and not record['wire']['errors'] and not record['wire']['remaining_open'] and record['banner_slots']==[7,2] and record['case4_slots']==[7,2] and record['stable_slots']==[7,2] and record['configured_owner_count_slots']==[] and record['nonowner_count_slots']==expected_nonowner_counts()


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference',type=pathlib.Path,required=True)
    parser.add_argument('--candidate',type=pathlib.Path)
    parser.add_argument('--artifacts',type=pathlib.Path,required=True)
    parser.add_argument('--timeout',type=float,default=5)
    parser.add_argument('--scenario',choices=SCENARIOS,default='canonical',help='canonical is unchanged; aliases/prefix/first-peer/first-peer-alias are explicit opt-in cases')
    opts=parser.parse_args()
    if opts.timeout<=0:parser.error('positive timeout required')
    root=opts.artifacts.resolve();root.mkdir(parents=True,exist_ok=False)
    manifest=dict(source='666220065b7cd5073fde6d176dbd278b510c263c:src/redis-cli.c:6731-6758,6994-7024,7159-7168',binaries={})
    for role in ('reference','candidate'):
        source=getattr(opts,role)
        if source is None:continue
        with source.open('rb') as stream:data=stream.read()
        target=root/(role+'.binary');target.write_bytes(data);target.chmod(0o755)
        manifest['binaries'][role]=dict(source=str(source.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
    peers=Peers(opts.scenario);manifest['ports']=peers.ports;manifest['scenario']=opts.scenario;manifest['raw_keys_hex']=[key.hex() for key in SCENARIOS[opts.scenario][0]]
    (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    try:
        ref=capture(peers,manifest['binaries']['reference']['snapshot'],root,'reference',opts.timeout)
        repeat=capture(peers,manifest['binaries']['reference']['snapshot'],root,'reference-repeat',opts.timeout)
        keys=('status','stdout_hex','stderr_hex','wire','movement_sequence','case3_slots','all_count_slots','raw_slot_keys_hex','union_warning_hex','banner_slots','case4_slots','stable_slots','configured_owner_count_slots','nonowner_count_slots')
        valid=source_valid(ref,opts.scenario) and source_valid(repeat,opts.scenario)
        self_equal=all(ref[k]==repeat[k] for k in keys)
        summary=dict(manifest=manifest,source_expectations_valid=valid,reference_self_equal=self_equal,source_banner_slots=ref['banner_slots'],source_stable_slots=ref['stable_slots'],source_owner_count_slots=ref['configured_owner_count_slots'],source_nonowner_count_slots=ref['nonowner_count_slots'],candidate_executed=False)
        (root/'source-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
        print('SOURCE '+('PASS' if valid and self_equal else 'FAIL')+' '+json.dumps(summary),flush=True)
        if opts.candidate is not None and valid and self_equal:
            candidate=capture(peers,manifest['binaries']['candidate']['snapshot'],root,'candidate',opts.timeout)
            comparisons={key:ref[key]==candidate[key] for key in keys}
            summary.update(candidate_executed=True,candidate_banner_slots=candidate['banner_slots'],candidate_stable_slots=candidate['stable_slots'],candidate_owner_count_slots=candidate['configured_owner_count_slots'],candidate_nonowner_count_slots=candidate['nonowner_count_slots'],raw_comparisons=comparisons,passed=all(comparisons.values()) and not candidate['timeout'] and not candidate['wire']['errors'])
            print(('PASS' if summary['passed'] else 'FAIL')+' '+json.dumps(summary),flush=True)
        (root/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
        return int(not valid or not self_equal or (opts.candidate is not None and not summary.get('passed',False)))
    finally:peers.close()


if __name__=='__main__':
    raise SystemExit(main())
