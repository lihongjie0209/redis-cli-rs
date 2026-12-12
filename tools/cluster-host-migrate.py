#!/usr/bin/env python3
"""Source-first Case3 raw advertised host MIGRATE request/effect model.

Private NEW mount/net namespaces, read-only files-only NSS and owned hosts mapping.
One synthetic key transfer acknowledges MIGRATE; no real migration-engine claim.
"""
import argparse
import binascii
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import signal
import subprocess
import sys

RAW_HOST=b'h-\xff'
PIN='666220065b7cd5073fde6d176dbd278b510c263c'


def load(path,name):
    spec=importlib.util.spec_from_file_location(name,path);module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);return module


def owned_key():
    for number in range(100000):
        key=b'owned-migrate-'+str(number).encode()
        if binascii.crc_hqx(key,0)%16384==2:return key
    raise RuntimeError('no deterministic slot2 key')


def make_peers(support):
    class Peers(support.Peers):
        def __init__(self):
            super().__init__('first-peer');self.key=owned_key()
        def start(self):
            super().start();self.keys={'A':[self.key],'B':[],'C':[]};self.accepted={name:0 for name in self.names};self.transfers=[]
        def topology(self,myself):
            data=super().topology(myself)
            return data.replace(support.IDS['B']+b' 127.0.0.1:',support.IDS['B']+b' '+RAW_HOST+b':')
        def serve(self,name,conn):
            try:
                with conn,conn.makefile('rb') as stream:
                    conn.settimeout(2)
                    with self.lock:self.accepted[name]+=1
                    reader=support.WireReader(stream)
                    while not self.stop.is_set():
                        reader.raw.clear();args=support.redirect.request(reader)
                        if args is None:return
                        with self.lock:
                            self.wire[name].append(args);self.raw_wire[name].append(bytes(reader.raw).hex());self.events.append(dict(endpoint=name,args_hex=[v.hex() for v in args]));upper=[v.upper() for v in args]
                            if upper==[b'INFO']:
                                data=b'# Server\r\nredis_version:8.0.0\r\ncluster_enabled:1\r\n';response=b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n'
                            elif upper==[b'CLUSTER',b'NODES']:
                                data=self.topology(name);response=b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n'
                            elif upper==[b'DBSIZE']:
                                response=b':'+str(len(self.keys[name])).encode()+b'\r\n'
                            elif upper==[b'CLUSTER',b'COUNTKEYSINSLOT',b'2']:
                                response=b':'+str(len(self.keys[name])).encode()+b'\r\n'
                            elif upper==[b'CLUSTER',b'GETKEYSINSLOT',b'2',b'10'] and name=='A':
                                response=b'*'+str(len(self.keys['A'])).encode()+b'\r\n'+b''.join(b'$'+str(len(key)).encode()+b'\r\n'+key+b'\r\n' for key in self.keys['A'])
                            elif args==[b'MIGRATE',RAW_HOST,str(self.ports['B']).encode(),b'',b'0',b'60000',b'KEYS',self.key] and name=='A':
                                if self.keys['A']!=[self.key] or self.keys['B']:raise ValueError('inconsistent transfer model')
                                if self.accepted['B']<1:raise ValueError('B was not actually connected')
                                self.keys['A']=[];self.keys['B']=[self.key];self.transfers.append(dict(source='A',target='B',key_hex=self.key.hex(),host_hex=args[1].hex(),port_hex=args[2].hex(),synthetic_ack=True));response=b'+OK\r\n'
                            elif len(args) in (4,5) and upper[:3]==[b'CLUSTER',b'SETSLOT',b'2']:
                                action=upper[3]
                                if action not in (b'IMPORTING',b'MIGRATING',b'NODE',b'STABLE') or (len(args)==5 and args[4] not in support.IDS.values()):raise ValueError('unexpected SETSLOT '+repr(args))
                                self.effects.append(dict(endpoint=name,slot=2,effect=action.decode(),peer_hex=args[4].hex() if len(args)==5 else None))
                                if action==b'MIGRATING':self.raw_slots=[b'2'];self.raw_targets=[next(n for n,v in support.IDS.items() if v==args[4])]
                                elif action==b'IMPORTING':self.imports.add(name)
                                elif action==b'NODE':
                                    self.owners[name]=next(n for n,v in support.IDS.items() if v==args[4]);self.imports.discard(name)
                                    if name=='A':self.raw_slots=[];self.raw_targets=[];self.open_slots=[]
                                elif action==b'STABLE':self.imports.discard(name)
                                response=b'+OK\r\n'
                            else:raise ValueError('undeclared fixture command '+repr(args))
                        conn.sendall(response)
            except (OSError,ValueError) as exc:
                if not self.stop.is_set():self.errors.append(name+': '+str(exc))
        def finish(self):
            record=super().finish();record.update(accepted_connections=self.accepted,modeled_keys={name:[v.hex() for v in keys] for name,keys in self.keys.items()},modeled_transfers=self.transfers);return record
    return Peers()


def expected_movement(support,peers):
    before=support.expected_first_peer_sequence();migrate=('A',[b'MIGRATE',RAW_HOST,str(peers.ports['B']).encode(),b'',b'0',b'60000',b'KEYS',peers.key])
    return before[:3]+[migrate,before[2]]+before[3:]


def capture(binary,role,term,folder,peers,support,guard,root,timeout):
    guard.check_nscd(root,role+'-'+term+'-before-cli');peers.start();initial={name:peers.topology(name).hex() for name in peers.names}
    env={k:v for k,v in os.environb.items() if not k.startswith(b'REDISCLI_') and k not in (b'FAKETTY',b'FAKETTY_WITH_PROMPT',b'LD_PRELOAD',b'LD_AUDIT')};env.update({b'LC_ALL':b'C',b'LANG':b'C',b'TERM':term.encode()})
    argv=[b'redis-cli',b'--cluster',b'fix',b'127.0.0.1:'+str(peers.ports['A']).encode(),b'--cluster-yes']
    proc=subprocess.Popen(argv,executable=os.fsencode(binary),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env);expired=False
    try:out,err=proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:expired=True;proc.kill();out,err=proc.communicate(timeout=2)
    finally:wire=peers.finish()
    movement=[(e['endpoint'],[bytes.fromhex(a) for a in e['args_hex']]) for e in wire['events'] if bytes.fromhex(e['args_hex'][0]).upper()==b'MIGRATE' or (len(e['args_hex'])>1 and bytes.fromhex(e['args_hex'][1]).upper() in (b'SETSLOT',b'GETKEYSINSLOT'))]
    assertions=dict(healthy=not expired and proc.returncode==0 and not wire['errors'],empty_stderr=err==b'',key_slot2=binascii.crc_hqx(peers.key,0)%16384==2,actual_B_connection=wire['accepted_connections']['B']>=1,exact_movement=movement==expected_movement(support,peers),one_modeled_transfer=len(wire['modeled_transfers'])==1,final_modeled_keys=wire['modeled_keys']=={'A':[],'B':[peers.key.hex()],'C':[]},closed_slot=not wire['remaining_open'] and not wire['remaining_importing_nodes'],raw_host_visible=RAW_HOST in out)
    record=dict(status=proc.returncode,timeout=expired,stdout_hex=out.hex(),stderr_hex=err.hex(),wire=wire,initial_topology=initial,key_hex=peers.key.hex(),assertions=assertions,strict_expectations_valid=all(assertions.values()))
    (folder/(role+'.stdout')).write_bytes(out);(folder/(role+'.stderr')).write_bytes(err);(folder/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n');guard.check_nscd(root,role+'-'+term+'-after-cli');return record


def inside(opts,root):
    deps=root/'dependencies';guard=load(deps/'cluster-host-bytes.py','migrate_guard');backup=load(deps/'cluster-host-backup.py','migrate_hosts');support=load(deps/'cluster-repair-order.py','migrate_repair')
    net=os.readlink('/proc/self/ns/net');mnt=os.readlink('/proc/self/ns/mnt')
    if net==opts.origin_netns or mnt==opts.origin_mntns:raise RuntimeError('NEW mount AND net namespaces required')
    nss=guard.prepare_private_nss(opts,root);hosts=backup.bind_hosts(root,guard);subprocess.run(['ip','link','set','lo','up'],check=True,timeout=2)
    links=json.loads(subprocess.check_output(['ip','-j','link','show'],timeout=2));routes={f:json.loads(subprocess.check_output(['ip',*(['-6'] if f=='ipv6' else []),'-j','route','show','table','all'],timeout=2)) for f in ('ipv4','ipv6')}
    if [v['ifname'] for v in links]!=['lo'] or any(v.get('dev') not in (None,'lo') for rows in routes.values() for v in rows):raise RuntimeError('ONLY loopback required')
    guard.check_nscd(root,'migrate-isolation-setup');manifest=json.loads((root/'manifest.json').read_text());manifest.update(namespace=net,mount_namespace=mnt,origin_namespace=opts.origin_netns,origin_mount_namespace=opts.origin_mntns,private_nss=nss,private_hosts=hosts,links=links,routes=routes,scope='plaintext, private files-only NSS+owned hosts mapping, synthetic MIGRATE ACK/key state; NOT real migration engine',binaries={})
    roles={'reference-default':opts.reference_default,'reference-tls':opts.reference_tls}
    if not opts.source_only:
        for role in ('current-default','current-tls'):
            if getattr(opts,role.replace('-','_')) is not None:roles[role]=getattr(opts,role.replace('-','_'))
    for role,path in roles.items():
        data=path.read_bytes();target=root/(role+'.binary');target.write_bytes(data);target.chmod(0o555);manifest['binaries'][role]=dict(source=str(path.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
    peers=make_peers(support);manifest.update(endpoint_ports=peers.ports,key_hex=peers.key.hex(),key_crc16_slot=binascii.crc_hqx(peers.key,0)%16384)
    (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n');sources={};source_rows=[];comparisons=[]
    try:
        for feature in ('default','tls'):
            for term in ('dumb','xterm'):
                folder=root/term;folder.mkdir(exist_ok=True);role='reference-'+feature
                one=capture(manifest['binaries'][role]['snapshot'],role,term,folder,peers,support,guard,root,opts.timeout);two=capture(manifest['binaries'][role]['snapshot'],role+'-repeat',term,folder,peers,support,guard,root,opts.timeout)
                equal=all(one[k]==two[k] for k in ('status','stdout_hex','stderr_hex','wire','initial_topology','key_hex'));valid=one['strict_expectations_valid'] and two['strict_expectations_valid'];source_rows.append(dict(feature=feature,term=term,valid=valid,reference_self_equal=equal));sources[(feature,term)]=one;print('SOURCE',feature,term,'PASS' if valid and equal else 'HELD',flush=True)
        valid=all(v['valid'] and v['reference_self_equal'] for v in source_rows);(root/'source-summary.json').write_text(json.dumps(dict(source_expectations_valid=valid,results=source_rows),indent=2)+'\n')
        if valid and not opts.source_only:
            for role in roles:
                if role.startswith('reference'):continue
                feature='tls' if role.endswith('-tls') else 'default'
                for term in ('dumb','xterm'):
                    row=capture(manifest['binaries'][role]['snapshot'],role,term,root/term,peers,support,guard,root,opts.timeout);ref=sources[(feature,term)];diff=[key for key in ('status','stdout_hex','stderr_hex','wire','initial_topology','key_hex') if row[key]!=ref[key]];passed=row['strict_expectations_valid'] and not diff;comparisons.append(dict(role=role,term=term,differences=diff,strict_expectations_valid=row['strict_expectations_valid'],passed=passed));print(role,term,'PASS' if passed else 'FAIL',flush=True)
        (root/'summary.json').write_text(json.dumps(dict(source_expectations_valid=valid,source_results=source_rows,candidate_comparisons=comparisons,status='complete' if valid else 'HELD_SOURCE_SHAPE'),indent=2)+'\n');return int(not valid or any(not v['passed'] for v in comparisons))
    finally:peers.close()


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--private-hosts',required=True,action='store_true');parser.add_argument('--reference-default',type=Path,required=True);parser.add_argument('--reference-tls',type=Path,required=True)
    for role in ('current-default','current-tls'):parser.add_argument('--'+role,type=Path)
    parser.add_argument('--dependency-dir',type=Path,default=Path(__file__).resolve().parent);parser.add_argument('--source-only',action='store_true');parser.add_argument('--timeout',type=float,default=5);parser.add_argument('--artifacts',type=Path,required=True);parser.add_argument('--isolated',action='store_true',help=argparse.SUPPRESS);parser.add_argument('--origin-netns',help=argparse.SUPPRESS);parser.add_argument('--origin-mntns',help=argparse.SUPPRESS)
    opts=parser.parse_args();root=opts.artifacts.resolve()
    if opts.timeout<=0:parser.error('positive timeout required')
    if not opts.isolated:
        root.mkdir(parents=True,exist_ok=False);deps=root/'dependencies';deps.mkdir();hashes={}
        for name in ('cluster-host-bytes.py','cluster-host-backup.py','cluster-repair-order.py','redirect-regressions.py'):
            path=opts.dependency_dir/name;data=path.read_bytes();target=deps/name;target.write_bytes(data);target.chmod(0o444);hashes[name]=dict(source=str(path.resolve()),sha256=hashlib.sha256(data).hexdigest())
        (root/'tool.snapshot.py').write_bytes(Path(__file__).read_bytes());(root/'manifest.json').write_text(json.dumps(dict(source_commit=PIN,dependencies=hashes,provenance='redis-cli.c5280-5360,5364-5599,6930-6985'),indent=2)+'\n');nss=Path('/etc/nsswitch.conf').read_bytes();hosts=Path('/etc/hosts').read_bytes()
        command=['unshare','-m','-n',sys.executable,str(Path(__file__).resolve()),*sys.argv[1:],'--isolated','--origin-netns',os.readlink('/proc/self/ns/net'),'--origin-mntns',os.readlink('/proc/self/ns/mnt')]
        try:
            proc=subprocess.Popen(command,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
            try:out,err=proc.communicate(timeout=90)
            except subprocess.TimeoutExpired:os.killpg(proc.pid,signal.SIGKILL);out,err=proc.communicate(timeout=2);raise RuntimeError('owned namespace deadline')
            (root/'namespace.stdout').write_bytes(out);(root/'namespace.stderr').write_bytes(err);sys.stdout.buffer.write(out);sys.stderr.buffer.write(err);unchanged=nss==Path('/etc/nsswitch.conf').read_bytes() and hosts==Path('/etc/hosts').read_bytes();(root/'parent-file-check.json').write_text(json.dumps(dict(parent_files_unchanged=unchanged),indent=2)+'\n')
            if not unchanged or not (root/'summary.json').exists():raise RuntimeError('isolation failed or parent files changed')
            return proc.returncode
        except (OSError,RuntimeError) as exc:
            (root/'summary.json').write_text(json.dumps(dict(status='BLOCKED_NO_COVERAGE',error=str(exc)),indent=2)+'\n');print('BLOCKED',exc);return 2
    try:return inside(opts,root)
    except (OSError,ValueError,RuntimeError,subprocess.SubprocessError) as exc:
        (root/'summary.json').write_text(json.dumps(dict(status='BLOCKED_NO_COVERAGE',error=str(exc)),indent=2)+'\n');print('BLOCKED',exc);return 2


if __name__=='__main__':raise SystemExit(main())
