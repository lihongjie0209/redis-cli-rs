#!/usr/bin/env python3
"""Manager-host byte diagnostics inside a loopback-only Linux net namespace.

No resolver or CLI executes before isolation. Requires NSS files/dns only;
no private hosts/mount/preload/DNS-server changes. Source timeout/fault/setup
failure is BLOCKED/held, never healthy equality. Only h-FF:1 and127.0.0.1:1.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import socket
import subprocess
import sys
import time

PIN='666220065b7cd5073fde6d176dbd278b510c263c'
CASES={'raw-manager-host':b'h-\xff:1','ascii-closed-control':b'127.0.0.1:1'}


def namespace_contained_nss(sources):
    return bool(sources) and all(v in (b'files',b'dns') for v in sources)


def execute(binary,address,timeout,folder,role):
    env={k:v for k,v in os.environb.items() if not k.startswith(b'REDISCLI_') and k not in (b'FAKETTY',b'FAKETTY_WITH_PROMPT',b'LD_PRELOAD',b'LD_AUDIT')}
    env.update({b'LC_ALL':b'C',b'LANG':b'C',b'TERM':b'dumb'})
    argv=[b'redis-cli',b'--cluster',b'check',address]
    started=time.monotonic();proc=subprocess.Popen(argv,executable=os.fsencode(binary),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
    expired=False
    try:out,err=proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        expired=True;proc.kill();out,err=proc.communicate(timeout=2)
    record=dict(status=proc.returncode,timeout=expired,stdout_hex=out.hex(),stderr_hex=err.hex(),argv_hex=[v.hex() for v in argv],seconds=time.monotonic()-started)
    (folder/(role+'.stdout')).write_bytes(out);(folder/(role+'.stderr')).write_bytes(err);(folder/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n')
    return record


def source_valid(record,address):
    output=bytes.fromhex(record['stdout_hex'])+bytes.fromhex(record['stderr_hex'])
    return not record['timeout'] and record['status']==1 and address in output and (address!=b'127.0.0.1:1' or b'Connection refused' in output)


def inside(opts,root):
    namespace=os.readlink('/proc/self/ns/net')
    if not opts.origin_netns or namespace==opts.origin_netns:raise RuntimeError('network namespace did not change')
    subprocess.run(['ip','link','set','lo','up'],check=True,timeout=2)
    interfaces=json.loads(subprocess.check_output(['ip','-j','link','show'],timeout=2))
    if [r['ifname'] for r in interfaces]!=['lo']:raise RuntimeError('namespace must contain ONLY loopback')
    routes={family:json.loads(subprocess.check_output(['ip',*(['-6'] if family=='ipv6' else []),'-j','route','show','table','all'],timeout=2)) for family in ('ipv4','ipv6')}
    if any(row.get('dev') not in (None,'lo') for rows in routes.values() for row in rows):raise RuntimeError('non-loopback route detected')
    nss=Path('/etc/nsswitch.conf').read_bytes();hosts=next((line.split(b':',1)[1].split(b'#',1)[0] for line in nss.splitlines() if line.startswith(b'hosts:')),None)
    if hosts is None:raise RuntimeError('NSS host sources missing')
    sources=re.sub(rb'\[[^]]*\]',b'',hosts).split()
    partial=dict(source_commit=PIN,namespace=namespace,origin_namespace=opts.origin_netns,interfaces=interfaces,routes=routes,nss_host_sources=[v.decode('ascii',errors='backslashreplace') for v in sources],nss_sha256=hashlib.sha256(nss).hexdigest(),resolver_provider_guard_valid=namespace_contained_nss(sources),source_cases_executed=0,candidate_cases_executed=0,resolver_or_cli_started=False)
    (root/'manifest.json').write_text(json.dumps(partial,indent=2)+'\n')
    if not namespace_contained_nss(sources):raise RuntimeError('NSS may use out-of-namespace resolver service: '+repr(sources))
    if opts.guard_only:
        (root/'summary.json').write_text(json.dumps(dict(status='ISOLATION_GUARD_ONLY_NO_BEHAVIOR_COVERAGE',manifest=partial),indent=2)+'\n')
        return 0
    # This newly created namespace has no external interfaces or resolver daemon.
    with socket.socket() as probe:
        probe.settimeout(.2)
        if probe.connect_ex(('127.0.0.1',1))!=111:raise RuntimeError('closed-port1 control not available')
    manifest=dict(source_commit=PIN,namespace=namespace,origin_namespace=opts.origin_netns,interfaces=interfaces,routes=routes,nss_host_sources=[v.decode('ascii') for v in sources],nss_sha256=hashlib.sha256(nss).hexdigest(),resolver_policy='all resolver/CLI subprocesses inherit isolated namespace; only loopback; no mounts/preload/privatehosts/DNSserver',binaries={})
    roles={'reference-default':opts.reference_default,'reference-tls':opts.reference_tls}
    for name in ('old-default','old-tls','current-default','current-tls'):
        source=getattr(opts,name.replace('-','_'))
        if source is not None:roles[name]=source
    for role,source in roles.items():
        with source.open('rb') as stream:data=stream.read()
        target=root/(role+'.binary');target.write_bytes(data);target.chmod(0o555);manifest['binaries'][role]=dict(source=str(source.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
    (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    records={};source_rows=[]
    for feature in ('default','tls'):
        role='reference-'+feature
        for name,address in CASES.items():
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
            for name,address in CASES.items():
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
    parser.add_argument('--guard-only',action='store_true',help='check isolation only; never launch resolver or CLI cases')
    parser.add_argument('--isolated',action='store_true',help=argparse.SUPPRESS);parser.add_argument('--origin-netns',help=argparse.SUPPRESS)
    opts=parser.parse_args();root=opts.artifacts.resolve()
    if opts.timeout<=0:parser.error('positive timeout required')
    if not opts.isolated:
        root.mkdir(parents=True,exist_ok=False)
        data=Path(__file__).read_bytes();(root/'tool.snapshot.py').write_bytes(data)
        command=['unshare','-n',sys.executable,str(Path(__file__).resolve()),*sys.argv[1:],'--isolated','--origin-netns',os.readlink('/proc/self/ns/net')]
        try:
            proc=subprocess.Popen(command,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
            try:out,err=proc.communicate(timeout=90)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid,signal.SIGKILL);out,err=proc.communicate(timeout=2);raise RuntimeError('owned namespace supervisor deadline')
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
