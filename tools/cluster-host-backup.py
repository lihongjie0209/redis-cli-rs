#!/usr/bin/env python3
"""Private files-only NSS + owned hosts mapping, raw-host backup byte fixture.

No global hosts/NSS edits or DNS. Explicit --private-hosts opts into NEW mount/net
namespaces and two verified read-only binds. Source/refself precede candidates;
use --source-only for the required source baseline before candidate acceptance.
One owned all-slots peer sends synthetic31-byte SYNC, not real RDB validity.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import sys

RAW_HOST=b'h-\xff'
PIN='666220065b7cd5073fde6d176dbd278b510c263c'


def load(path,name):
    spec=importlib.util.spec_from_file_location(name,path);module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);return module


def private_hosts(original,label=RAW_HOST):
    if not label or any(byte in label for byte in (0,ord('/'),ord(' '),ord('\t'),ord('\r'),ord('\n'))):raise RuntimeError('unsafe fixed host label')
    if label in original:raise RuntimeError('owned raw hostname already exists in original hosts')
    return original+(b'' if not original or original.endswith(b'\n') else b'\n')+b'127.0.0.1 '+label+b'\n'


def bind_hosts(root,guard):
    before=Path('/proc/self/mountinfo').read_bytes()
    if not guard.private_mounts(before):raise RuntimeError('private propagation missing before SECOND bind')
    original=Path('/etc/hosts').read_bytes();mapped=private_hosts(original)
    (root/'hosts.original').write_bytes(original);config=root/'hosts.mapped';config.write_bytes(mapped)
    for path in (root/'hosts.original',config):path.chmod(0o444)
    subprocess.run(['mount','--bind',str(config),'/etc/hosts'],check=True,timeout=2)
    subprocess.run(['mount','-o','remount,bind,ro','/etc/hosts'],check=True,timeout=2)
    actual=Path('/etc/hosts').read_bytes();after=Path('/proc/self/mountinfo').read_bytes();readonly=bool(os.statvfs('/etc/hosts').f_flag & os.ST_RDONLY)
    if actual!=mapped or not readonly or not guard.private_mounts(after):raise RuntimeError('SECOND hosts bind bytes/read-only/propagation guard failed')
    (root/'mountinfo.hosts-bound').write_bytes(after)
    return dict(original_hosts_sha256=hashlib.sha256(original).hexdigest(),mapped_hosts_sha256=hashlib.sha256(mapped).hexdigest(),actual_hosts_sha256=hashlib.sha256(actual).hexdigest(),bind_readonly=readonly,original_rawhost_absent=True,mapping_hex=(b'127.0.0.1 '+RAW_HOST+b'\n').hex())


def capture(binary,host,term,folder,role,fixture,support,guard,root,timeout):
    directory=folder/'backup';directory.mkdir(exist_ok=True)
    for entry in directory.iterdir():
        if not entry.is_file() or entry.is_symlink():raise RuntimeError('unexpected owned backup entry')
        entry.unlink()
    guard.check_nscd(root,role+'-'+folder.name+'-before-cli')
    fixture.start();env={k:v for k,v in os.environb.items() if not k.startswith(b'REDISCLI_') and k not in (b'FAKETTY',b'FAKETTY_WITH_PROMPT',b'LD_PRELOAD',b'LD_AUDIT')};env.update({b'LC_ALL':b'C',b'LANG':b'C',b'TERM':term.encode()})
    address=host+b':'+str(fixture.port).encode();argv=[b'redis-cli',b'--cluster',b'backup',address,os.fsencode(directory)]
    proc=subprocess.Popen(argv,executable=os.fsencode(binary),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env);expired=False
    try:out,err=proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        expired=True;proc.kill();out,err=proc.communicate(timeout=2)
    finally:wire=fixture.finish()
    files=support.file_state(os.fsencode(directory));expected_name=b'redis-node-'+host+b'-'+str(fixture.port).encode()+b'-'+support.NODE+b'.rdb';node_json=bytes.fromhex(files.get(b'nodes.json'.hex(),{}).get('hex',''))
    expected_wire=[[v.hex() for v in command] for command in ([b'INFO'],[b'CLUSTER',b'NODES'],[b'SYNC'])]
    valid=(not expired and proc.returncode==0 and not wire['errors'] and wire['commands_hex']==expected_wire and len(files)==2 and b'"host": "'+host+b'"' in node_json and host in out and expected_name.hex() in files and files[expected_name.hex()].get('hex')==support.PAYLOAD.hex())
    record=dict(status=proc.returncode,timeout=expired,stdout_hex=out.hex(),stderr_hex=err.hex(),wire=wire,files=files,expected_rdb_filename_hex=expected_name.hex(),expected_rawhost_hex=host.hex(),strict_expectations_valid=valid)
    (folder/(role+'.stdout')).write_bytes(out);(folder/(role+'.stderr')).write_bytes(err);(folder/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n')
    guard.check_nscd(root,role+'-'+folder.name+'-after-cli')
    return record


def inside(opts,root):
    guard=load(root/'dependencies'/'isolation.snapshot.py','backup_isolation')
    support=load(root/'dependencies'/'backup.snapshot.py','backup_support')
    net=os.readlink('/proc/self/ns/net');mnt=os.readlink('/proc/self/ns/mnt')
    if not opts.origin_netns or not opts.origin_mntns or net==opts.origin_netns or mnt==opts.origin_mntns:raise RuntimeError('NEW mount AND net namespaces required')
    nss=guard.prepare_private_nss(opts,root) # recursively private FIRST, before any bind
    nss['hosts_snapshot_scope']='original-before-authorized-private-hosts-mapping'
    hosts=bind_hosts(root,guard)
    subprocess.run(['ip','link','set','lo','up'],check=True,timeout=2)
    links=json.loads(subprocess.check_output(['ip','-j','link','show'],timeout=2))
    if [row['ifname'] for row in links]!=['lo']:raise RuntimeError('ONLYloopback namespace required')
    routes={family:json.loads(subprocess.check_output(['ip',*(['-6'] if family=='ipv6' else []),'-j','route','show','table','all'],timeout=2)) for family in ('ipv4','ipv6')}
    if any(row.get('dev') not in (None,'lo') for rows in routes.values() for row in rows):raise RuntimeError('non-loopback route')
    if Path('/etc/nsswitch.conf').read_bytes()!=(root/'nsswitch.files-only').read_bytes():raise RuntimeError('actualNSS changed')
    nscd=guard.check_nscd(root,'backup-isolation-setup')
    manifest=json.loads((root/'manifest.json').read_text());manifest.update(namespace=net,origin_namespace=opts.origin_netns,mount_namespace=mnt,origin_mount_namespace=opts.origin_mntns,links=links,routes=routes,private_nss=nss,private_hosts=hosts,nscd_setup=nscd,resolver_policy='NEW recursive-private mount+net namespaces; ONLYlo; read-only private NSS hosts:files and SECOND read-only originalhosts+owned127mapping; no DNS/preload/globalfilemutation; NOT ordinary DNS coverage',source_cases_executed=0,candidate_cases_executed=0,binaries={})
    (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    if opts.guard_only:
        (root/'summary.json').write_text(json.dumps(dict(status='GUARD_ONLY_NO_BEHAVIOR_COVERAGE',manifest=manifest),indent=2)+'\n');return 0
    roles={'reference-default':opts.reference_default,'reference-tls':opts.reference_tls}
    if not opts.source_only:
        for role in ('old-default','old-tls','current-default','current-tls'):
            value=getattr(opts,role.replace('-','_'))
            if value is not None:roles[role]=value
    for role,source in roles.items():
        with source.open('rb') as stream:data=stream.read()
        path=root/(role+'.binary');path.write_bytes(data);path.chmod(0o555);manifest['binaries'][role]=dict(source=str(source.resolve()),snapshot=str(path),sha256=hashlib.sha256(data).hexdigest())
    fixture=support.Fixture();manifest['topology_hex']=fixture.nodes.hex();manifest['synthetic_payload_hex']=support.PAYLOAD.hex();(root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    sources={};source_rows=[];comparisons=[]
    try:
        for feature in ('default','tls'):
            for hostkind,host in (('raw',RAW_HOST),('ascii',b'127.0.0.1')):
                for term in ('dumb','xterm'):
                    folder=root/(hostkind+'-'+term);folder.mkdir(exist_ok=True);role='reference-'+feature
                    one=capture(manifest['binaries'][role]['snapshot'],host,term,folder,role,fixture,support,guard,root,opts.timeout)
                    repeat=capture(manifest['binaries'][role]['snapshot'],host,term,folder,role+'-repeat',fixture,support,guard,root,opts.timeout)
                    equal=all(one[k]==repeat[k] for k in ('status','stdout_hex','stderr_hex','wire','files'));valid=one['strict_expectations_valid'] and repeat['strict_expectations_valid'];source_rows.append(dict(feature=feature,hostkind=hostkind,term=term,valid=valid,reference_self_equal=equal));sources[(feature,hostkind,term)]=one
                    print('SOURCE',feature,hostkind,term,'PASS' if valid and equal else 'HELD',flush=True)
        source_valid=all(row['valid'] and row['reference_self_equal'] for row in source_rows)
        (root/'source-summary.json').write_text(json.dumps(dict(source_expectations_valid=source_valid,results=source_rows),indent=2)+'\n')
        if source_valid and not opts.source_only:
            for role in roles:
                if role.startswith('reference-'):continue
                feature='tls' if role.endswith('-tls') else 'default'
                for hostkind,host in (('raw',RAW_HOST),('ascii',b'127.0.0.1')):
                    for term in ('dumb','xterm'):
                        one=capture(manifest['binaries'][role]['snapshot'],host,term,root/(hostkind+'-'+term),role,fixture,support,guard,root,opts.timeout);ref=sources[(feature,hostkind,term)];differences=[key for key in ('status','stdout_hex','stderr_hex','wire','files') if ref[key]!=one[key]];passed=one['strict_expectations_valid'] and not differences;comparisons.append(dict(role=role,hostkind=hostkind,term=term,strict_expectations_valid=one['strict_expectations_valid'],differences=differences,passed=passed));print(role,hostkind,term,'PASS' if passed else 'FAIL',flush=True)
        manifest.update(source_cases_executed=len(source_rows),candidate_cases_executed=len(comparisons));(root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
        (root/'summary.json').write_text(json.dumps(dict(status='complete' if source_valid else 'held-unknown-source-shape-or-resolution',source_expectations_valid=source_valid,source_results=source_rows,candidate_comparisons=comparisons),indent=2)+'\n');return int(not source_valid or any(not r['passed'] for r in comparisons))
    finally:fixture.close()


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--private-hosts',action='store_true',required=True,help='explicit opt-in two private read-only NSS/hosts binds')
    parser.add_argument('--reference-default',type=Path,required=True);parser.add_argument('--reference-tls',type=Path,required=True)
    for role in ('old-default','old-tls','current-default','current-tls'):parser.add_argument('--'+role,type=Path)
    parser.add_argument('--dependency',type=Path,default=Path(__file__).resolve().parents[1]/'tests'/'cluster_backup_paths.py');parser.add_argument('--isolation-tool',type=Path,default=Path(__file__).resolve().with_name('cluster-host-bytes.py'))
    parser.add_argument('--source-only',action='store_true');parser.add_argument('--guard-only',action='store_true');parser.add_argument('--timeout',type=float,default=4);parser.add_argument('--artifacts',type=Path,required=True)
    parser.add_argument('--isolated',action='store_true',help=argparse.SUPPRESS);parser.add_argument('--origin-netns',help=argparse.SUPPRESS);parser.add_argument('--origin-mntns',help=argparse.SUPPRESS)
    opts=parser.parse_args();root=opts.artifacts.resolve()
    if opts.timeout<=0:parser.error('positive timeout required')
    if not opts.isolated:
        root.mkdir(parents=True,exist_ok=False);(root/'dependencies').mkdir();dependencies={}
        for name,path in (('backup.snapshot.py',opts.dependency),('isolation.snapshot.py',opts.isolation_tool)):
            data=path.read_bytes();(root/'dependencies'/name).write_bytes(data);dependencies[name]=dict(source=str(path.resolve()),sha256=hashlib.sha256(data).hexdigest())
        (root/'tool.snapshot.py').write_bytes(Path(__file__).read_bytes());(root/'manifest.json').write_text(json.dumps(dict(source_commit=PIN,dependencies=dependencies),indent=2)+'\n')
        original_nss=Path('/etc/nsswitch.conf').read_bytes();original_hosts=Path('/etc/hosts').read_bytes();command=['unshare','-m','-n',sys.executable,str(Path(__file__).resolve()),*sys.argv[1:],'--isolated','--origin-netns',os.readlink('/proc/self/ns/net'),'--origin-mntns',os.readlink('/proc/self/ns/mnt')]
        try:
            proc=subprocess.Popen(command,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
            try:out,err=proc.communicate(timeout=90)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid,signal.SIGKILL);out,err=proc.communicate(timeout=2);raise RuntimeError('owned namespace deadline')
            (root/'namespace.stdout').write_bytes(out);(root/'namespace.stderr').write_bytes(err);sys.stdout.buffer.write(out);sys.stderr.buffer.write(err)
            unchanged=original_nss==Path('/etc/nsswitch.conf').read_bytes() and original_hosts==Path('/etc/hosts').read_bytes();(root/'parent-file-check.json').write_text(json.dumps(dict(parent_files_unchanged=unchanged,original_nss_sha256=hashlib.sha256(original_nss).hexdigest(),original_hosts_sha256=hashlib.sha256(original_hosts).hexdigest()),indent=2)+'\n')
            if not unchanged or not (root/'summary.json').exists():raise RuntimeError('isolation/setup failed or parentfiles changed')
            return proc.returncode
        except (OSError,RuntimeError) as exc:
            (root/'summary.json').write_text(json.dumps(dict(status='BLOCKED_NO_COVERAGE',error=str(exc)),indent=2)+'\n');print('BLOCKED',exc);return 2
    try:return inside(opts,root)
    except (OSError,ValueError,RuntimeError,subprocess.SubprocessError) as exc:
        (root/'summary.json').write_text(json.dumps(dict(status='BLOCKED_NO_COVERAGE',error=str(exc)),indent=2)+'\n');print('BLOCKED',exc,flush=True);return 2


if __name__=='__main__':raise SystemExit(main())
