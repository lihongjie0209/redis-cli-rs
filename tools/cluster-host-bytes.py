#!/usr/bin/env python3
"""Manager-host byte diagnostics inside a loopback-only Linux net namespace.

No resolver or CLI executes before isolation. Default guarded NSS files/dns;
opt-in files-only NSS uses a private read-only bind in NEW mount/net namespaces.
No /etc/hosts edits, global file mutations, preload or DNS-server changes. Source timeout/fault/setup
failure is BLOCKED/held, never healthy equality. Only h-FF:1 and127.0.0.1:1.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import stat
import socket
import subprocess
import sys
import time

PIN='666220065b7cd5073fde6d176dbd278b510c263c'
CASES={'raw-manager-host':b'h-\xff:1','ascii-closed-control':b'127.0.0.1:1'}

def cases_for_group(group):
    if group == 'default':
        return dict(CASES)
    if group == 'address-grammar':
        return {'comma-in-host': b'h,tail:1', 'comma-before-last-colon': b'h:1,tail:2', 'ascii-closed-control': b'127.0.0.1:1'}
    raise ValueError('unknown case group: ' + group)



def namespace_contained_nss(sources):
    return bool(sources) and all(v in (b'files',b'dns') for v in sources)


def files_only_nss(original):
    lines=original.splitlines(keepends=True)
    indices=[i for i,line in enumerate(lines) if re.match(rb'^[ \t]*hosts[ \t]*:',line)]
    if len(indices)!=1:raise RuntimeError('expected exactly one NSS hosts line')
    i=indices[0];ending=b'\r\n' if lines[i].endswith(b'\r\n') else b'\n' if lines[i].endswith(b'\n') else b''
    lines[i]=b'hosts: files'+ending
    return b''.join(lines)


def private_mounts(mountinfo):
    root_seen=False
    for line in mountinfo.splitlines():
        if b' - ' not in line:return False
        fields=line.split(b' - ',1)[0].split()
        if len(fields)<6:return False
        root_seen=root_seen or fields[4]==b'/'
        if any(v.startswith((b'shared:',b'master:',b'propagate_from:')) for v in fields[6:]):return False
    return root_seen


def path_status(path):
    path=Path(path)
    try:info=path.lstat()
    except FileNotFoundError:return dict(path=str(path),status='absent')
    except NotADirectoryError:return dict(path=str(path),status='absent-parent-not-directory')
    return dict(path=str(path),status='present',mode=info.st_mode,symlink_target=os.readlink(path) if stat.S_ISLNK(info.st_mode) else None)


def check_nscd(root,stage):
    sockets=[path_status(path) for path in ('/run/nscd/socket','/var/run/nscd/socket')]
    record=dict(stage=stage,socket_paths=sockets,directories=[path_status(path) for path in ('/run/nscd','/var/run/nscd')],all_socket_paths_absent=all(row['status'].startswith('absent') for row in sockets))
    path=root/'nscd-checks.json';rows=json.loads(path.read_text()) if path.exists() else [];rows.append(record);path.write_text(json.dumps(rows,indent=2)+'\n')
    if not record['all_socket_paths_absent']:raise RuntimeError('nscd socket path exists; resolver isolation blocked')
    return record


def prepare_private_nss(opts,root):
    mount_namespace=os.readlink('/proc/self/ns/mnt')
    if not opts.origin_mntns or mount_namespace==opts.origin_mntns:raise RuntimeError('mount namespace did not change')
    before=Path('/proc/self/mountinfo').read_bytes()
    # FIRST mount operation must recursively privatize propagation before bind.
    subprocess.run(['mount','--make-rprivate','/'],check=True,timeout=2)
    isolated=Path('/proc/self/mountinfo').read_bytes()
    if not private_mounts(isolated):raise RuntimeError('recursive private mount propagation not established; no bind allowed')
    (root/'mountinfo.original').write_bytes(before);(root/'mountinfo.private-before-bind').write_bytes(isolated)
    original=Path('/etc/nsswitch.conf').read_bytes();private=files_only_nss(original)
    for name,data in (('nsswitch.original',original),('nsswitch.files-only',private)):
        path=root/name;path.write_bytes(data);path.chmod(0o444)
    config=root/'nsswitch.files-only'
    subprocess.run(['mount','--bind',str(config),'/etc/nsswitch.conf'],check=True,timeout=2)
    subprocess.run(['mount','-o','remount,bind,ro','/etc/nsswitch.conf'],check=True,timeout=2)
    actual=Path('/etc/nsswitch.conf').read_bytes();mountinfo=Path('/proc/self/mountinfo').read_bytes()
    readonly=bool(os.statvfs('/etc/nsswitch.conf').f_flag & os.ST_RDONLY)
    if actual!=private or not readonly or not private_mounts(mountinfo):raise RuntimeError('private NSS bytes/read-only/propgation verification failed')
    hosts=Path('/etc/hosts').read_bytes()
    if b'h-\xff' in hosts:raise RuntimeError('raw probe hostname exists in hosts snapshot')
    path=root/'hosts.snapshot';path.write_bytes(hosts);path.chmod(0o444)
    (root/'mountinfo.files-only').write_bytes(mountinfo)
    return dict(mode='private-files-only-NSS',mount_namespace=mount_namespace,origin_mount_namespace=opts.origin_mntns,recursive_private_verified=True,bind_readonly=readonly,original_nss_sha256=hashlib.sha256(original).hexdigest(),private_nss_sha256=hashlib.sha256(private).hexdigest(),actual_nss_sha256=hashlib.sha256(actual).hexdigest(),hosts_sha256=hashlib.sha256(hosts).hexdigest(),raw_probe_host_absent=True)


def execute(binary,address,timeout,folder,role):
    env={k:v for k,v in os.environb.items() if not k.startswith(b'REDISCLI_') and k not in (b'FAKETTY',b'FAKETTY_WITH_PROMPT',b'LD_PRELOAD',b'LD_AUDIT')}
    env.update({b'LC_ALL':b'C',b'LANG':b'C',b'TERM':b'dumb'})
    check_nscd(folder.parent,role+'-'+folder.name+'-before-cli')
    argv=[b'redis-cli',b'--cluster',b'check',address]
    started=time.monotonic();proc=subprocess.Popen(argv,executable=os.fsencode(binary),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
    expired=False
    try:out,err=proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        expired=True;proc.kill();out,err=proc.communicate(timeout=2)
    record=dict(status=proc.returncode,timeout=expired,stdout_hex=out.hex(),stderr_hex=err.hex(),argv_hex=[v.hex() for v in argv],seconds=time.monotonic()-started)
    (folder/(role+'.stdout')).write_bytes(out);(folder/(role+'.stderr')).write_bytes(err);(folder/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n')
    check_nscd(folder.parent,role+'-'+folder.name+'-after-cli')
    return record


def source_valid(record,address):
    output=bytes.fromhex(record['stdout_hex'])+bytes.fromhex(record['stderr_hex'])
    return not record['timeout'] and record['status']==1 and address in output and (address!=b'127.0.0.1:1' or b'Connection refused' in output)


def inside(opts,root):
    namespace=os.readlink('/proc/self/ns/net')
    if not opts.origin_netns or namespace==opts.origin_netns:raise RuntimeError('network namespace did not change')
    private_nss=prepare_private_nss(opts,root) if opts.files_only_nss else None
    subprocess.run(['ip','link','set','lo','up'],check=True,timeout=2)
    interfaces=json.loads(subprocess.check_output(['ip','-j','link','show'],timeout=2))
    if [r['ifname'] for r in interfaces]!=['lo']:raise RuntimeError('namespace must contain ONLY loopback')
    routes={family:json.loads(subprocess.check_output(['ip',*(['-6'] if family=='ipv6' else []),'-j','route','show','table','all'],timeout=2)) for family in ('ipv4','ipv6')}
    if any(row.get('dev') not in (None,'lo') for rows in routes.values() for row in rows):raise RuntimeError('non-loopback route detected')
    nss=Path('/etc/nsswitch.conf').read_bytes();hosts=next((line.split(b':',1)[1].split(b'#',1)[0] for line in nss.splitlines() if line.startswith(b'hosts:')),None)
    if hosts is None:raise RuntimeError('NSS host sources missing')
    sources=re.sub(rb'\[[^]]*\]',b'',hosts).split()
    policy='private read-only NSS bind, hosts: files only; NEW recursive-private mount/net namespaces, ONLYloopback, nscd paths absent before/after each CLI; hosts unchanged; no DNS/preload/global mutations; NOT ordinary-environment DNS coverage' if opts.files_only_nss else 'guarded system NSS files/dns, isolated loopback-only net namespace, nscd paths absent before/after each CLI; no mounts/preload/hosts edits/DNSserver'
    partial=dict(resolver_policy=policy,private_nss=private_nss,nscd_setup=None,source_commit=PIN,namespace=namespace,origin_namespace=opts.origin_netns,interfaces=interfaces,routes=routes,nss_host_sources=[v.decode('ascii',errors='backslashreplace') for v in sources],nss_sha256=hashlib.sha256(nss).hexdigest(),resolver_provider_guard_valid=namespace_contained_nss(sources),source_cases_executed=0,candidate_cases_executed=0,resolver_or_cli_started=False)
    (root/'manifest.json').write_text(json.dumps(partial,indent=2)+'\n')
    nscd=check_nscd(root,'isolation-setup');partial['nscd_setup']=nscd
    (root/'manifest.json').write_text(json.dumps(partial,indent=2)+'\n')
    if opts.files_only_nss and sources!=[b'files']:raise RuntimeError('private NSS must be exactly hosts: files')
    if not namespace_contained_nss(sources):raise RuntimeError('NSS may use out-of-namespace resolver service: '+repr(sources))
    if opts.guard_only:
        (root/'summary.json').write_text(json.dumps(dict(status='ISOLATION_GUARD_ONLY_NO_BEHAVIOR_COVERAGE',manifest=partial),indent=2)+'\n')
        return 0
    # This newly created namespace has no external interfaces or resolver daemon.
    with socket.socket() as probe:
        probe.settimeout(.2)
        if probe.connect_ex(('127.0.0.1',1))!=111:raise RuntimeError('closed-port1 control not available')
    manifest=dict(private_nss=private_nss,nscd_setup=nscd,source_commit=PIN,namespace=namespace,origin_namespace=opts.origin_netns,interfaces=interfaces,routes=routes,nss_host_sources=[v.decode('ascii') for v in sources],nss_sha256=hashlib.sha256(nss).hexdigest(),resolver_policy=policy,binaries={})
    roles={'reference-default':opts.reference_default,'reference-tls':opts.reference_tls}
    for name in ('old-default','old-tls','current-default','current-tls'):
        source=getattr(opts,name.replace('-','_'))
        if source is not None:roles[name]=source
    for role,source in roles.items():
        with source.open('rb') as stream:data=stream.read()
        target=root/(role+'.binary');target.write_bytes(data);target.chmod(0o555);manifest['binaries'][role]=dict(source=str(source.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
    (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    cases=cases_for_group(getattr(opts,'case_group','default'))
    manifest['case_group']=getattr(opts,'case_group','default')
    manifest['case_addresses_hex']={name:value.hex() for name,value in cases.items()}
    (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    records={};source_rows=[]
    for feature in ('default','tls'):
        role='reference-'+feature
        for name,address in cases.items():
            folder=root/name;folder.mkdir(exist_ok=True)
            one=execute(manifest['binaries'][role]['snapshot'],address,opts.timeout,folder,role)
            two=execute(manifest['binaries'][role]['snapshot'],address,opts.timeout,folder,role+'-repeat')
            valid=source_valid(one,address) and source_valid(two,address);equal=all(one[k]==two[k] for k in ('status','stdout_hex','stderr_hex'))
            records[(feature,name)]=one;source_rows.append(dict(feature=feature,case=name,source_valid=valid,reference_self_equal=equal))
            print('SOURCE',feature,name,'PASS' if valid and equal else 'HELD',flush=True)
    source_ok=all(r['source_valid'] and r['reference_self_equal'] for r in source_rows)
    (root/'source-summary.json').write_text(json.dumps(dict(source_expectations_valid=source_ok,results=source_rows),indent=2)+'\n')
    comparisons=[]
    if source_ok:
        for role in roles:
            if role.startswith('reference-'):continue
            feature='tls' if role.endswith('-tls') else 'default'
            for name,address in cases.items():
                record=execute(manifest['binaries'][role]['snapshot'],address,opts.timeout,root/name,role);reference=records[(feature,name)];differences=[k for k in ('status','stdout_hex','stderr_hex') if reference[k]!=record[k]]
                healthy=not record['timeout'] and record['status']==1
                passed=healthy and not differences
                comparisons.append(dict(role=role,feature=feature,case=name,healthy=healthy,differences=differences,passed=passed))
                print(role,name,'PASS' if passed else 'FAIL',flush=True)
    summary=dict(status='complete' if source_ok else 'held-source-exception-or-shape',source_expectations_valid=source_ok,source_results=source_rows,candidate_comparisons=comparisons,namespace=namespace)
    (root/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');return int(not source_ok or any(not r['passed'] for r in comparisons))


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference-default',type=Path,required=True);parser.add_argument('--reference-tls',type=Path,required=True)
    for role in ('old-default','old-tls','current-default','current-tls'):parser.add_argument('--'+role,type=Path)
    parser.add_argument('--artifacts',type=Path,required=True);parser.add_argument('--timeout',type=float,default=3)
    parser.add_argument('--files-only-nss',action='store_true',help='opt-in NEW mount+net namespaces and private read-only hosts: files NSS bind; no DNS coverage')
    parser.add_argument('--case-group',choices=('default','address-grammar'),default='default',help='explicit opt-in grammar cases; default two cases unchanged')
    parser.add_argument('--guard-only',action='store_true',help='check isolation only; never launch resolver or CLI cases')
    parser.add_argument('--isolated',action='store_true',help=argparse.SUPPRESS);parser.add_argument('--origin-netns',help=argparse.SUPPRESS);parser.add_argument('--origin-mntns',help=argparse.SUPPRESS)
    opts=parser.parse_args();root=opts.artifacts.resolve()
    if opts.timeout<=0:parser.error('positive timeout required')
    if not opts.isolated:
        root.mkdir(parents=True,exist_ok=False)
        data=Path(__file__).read_bytes();(root/'tool.snapshot.py').write_bytes(data)
        parent_nss=Path('/etc/nsswitch.conf').read_bytes();parent_hosts=Path('/etc/hosts').read_bytes()
        command=['unshare',*(['-m','-n'] if opts.files_only_nss else ['-n']),sys.executable,str(Path(__file__).resolve()),*sys.argv[1:],'--isolated','--origin-netns',os.readlink('/proc/self/ns/net'),'--origin-mntns',os.readlink('/proc/self/ns/mnt')]
        try:
            proc=subprocess.Popen(command,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
            try:out,err=proc.communicate(timeout=90)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid,signal.SIGKILL);out,err=proc.communicate(timeout=2);raise RuntimeError('owned namespace supervisor deadline')
            global_unchanged=Path('/etc/nsswitch.conf').read_bytes()==parent_nss and Path('/etc/hosts').read_bytes()==parent_hosts
            (root/'parent-file-check.json').write_text(json.dumps(dict(nss_before_sha256=hashlib.sha256(parent_nss).hexdigest(),hosts_before_sha256=hashlib.sha256(parent_hosts).hexdigest(),parent_files_unchanged=global_unchanged),indent=2)+'\n')
            if not global_unchanged:raise RuntimeError('parent NSS/hosts changed during isolation; do not accept coverage')
            (root/'namespace.stdout').write_bytes(out);(root/'namespace.stderr').write_bytes(err)
            sys.stdout.buffer.write(out);sys.stderr.buffer.write(err)
            if not (root/'summary.json').exists():raise RuntimeError('namespace prerequisite/setup failed, exit'+str(proc.returncode))
            return proc.returncode
        except (OSError,RuntimeError) as exc:
            (root/'summary.json').write_text(json.dumps(dict(status='BLOCKED_ISOLATION_NO_COVERAGE',error=str(exc)),indent=2)+'\n');print('BLOCKED:',exc,flush=True);return 2
    try:return inside(opts,root)
    except (OSError,RuntimeError,ValueError,subprocess.SubprocessError) as exc:
        (root/'summary.json').write_text(json.dumps(dict(status='BLOCKED_ISOLATION_NO_COVERAGE',error=str(exc)),indent=2)+'\n');print('BLOCKED:',exc,flush=True);return 2


if __name__=='__main__':raise SystemExit(main())
