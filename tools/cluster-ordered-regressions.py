#!/usr/bin/env python3
"""Source-first cluster backup ordered-union byte integration.

Independent explicit ASCII scenario inputs; expected union order is frozen from
pinned CLI stdout before candidate execution, never from Rust ordered_keys.
Imports only a snapshotted input-owned peer/file-state fixture. No FIX/repair.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import re
import subprocess

B=b'B'*40
C=b'C'*40


def scenarios():
    return [
        ('mixed-raw-duplicates', [(b'0002',B),(b'2',C),(b'10',B),(b'01',C),(b'0002',C),(b'2',B)], [(b'2',B),(b'01',B),(b'10',C),(b'01',C)]),
        ('growth40', [(str(i).encode(),B if i%2 else C) for i in range(100,120)], [(str(i).encode(),B if i%2 else C) for i in range(120,140)]),
        ('seven-unique-duplicate-attempts', [(b'200',B),(b'201',C),(b'200',C),(b'202',B),(b'203',C),(b'201',B)], [(b'204',B),(b'205',C),(b'204',C),(b'206',B),(b'200',B)]),
        ('safe-numeric-prefix-tail', [(b'2tail',B)], []),
    ]


def source_error_count(migrating,importing):
    return int(bool(migrating))+int(bool(importing))


def metadata_fragment(direction,entries):
    return b'"'+direction+b'": {'+b','.join(b'"'+key+b'": "'+peer+b'"' for key,peer in entries)+b'}'


def observe(dep,fixture,binary,folder,role,term,timeout):
    path=folder/'backup'
    path.mkdir(exist_ok=True)
    for entry in path.iterdir():
        if not entry.is_file() or entry.is_symlink():raise ValueError('unexpected owned output entry')
        entry.unlink()
    fixture.start()
    env={k:v for k,v in os.environb.items() if not k.startswith(b'REDISCLI_') and k not in (b'FAKETTY',b'FAKETTY_WITH_PROMPT',b'LD_PRELOAD')}
    env.update({b'LC_ALL':b'C',b'LANG':b'C',b'TERM':term.encode()})
    argv=[b'redis-cli',b'--cluster',b'backup',b'127.0.0.1:'+str(fixture.port).encode(),os.fsencode(path)]
    proc=subprocess.Popen(argv,executable=os.fsencode(binary),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
    expired=False
    try:out,err=proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        expired=True;proc.kill();out,err=proc.communicate(timeout=2)
    finally:wire=fixture.finish()
    files=dep.file_state(os.fsencode(path))
    record=dict(status=proc.returncode,timeout=expired,stdout_hex=out.hex(),stderr_hex=err.hex(),wire=wire,files=files)
    (folder/(role+'.stdout')).write_bytes(out)
    (folder/(role+'.stderr')).write_bytes(err)
    (folder/(role+'.json')).write_text(json.dumps(record,indent=2)+'\n')
    return record


def source_oracle(dep,fixture,record,migrating,importing):
    out=bytes.fromhex(record['stdout_hex'])
    files=record['files']
    data=bytes.fromhex(files.get(b'nodes.json'.hex(),{}).get('hex',''))
    prefix=b'[WARNING] The following slots are open: '
    line=next((line[line.index(prefix):]+b'\n' for line in out.splitlines() if prefix in line),b'')
    raw=line[len(prefix):].rstrip(b'\n').removesuffix(b'.')
    union=raw.split(b',') if raw else []
    raw_keys=[key for key,_ in migrating+importing]
    # Set membership validates source coverage only; never sorts/reorders output.
    complete=set(union)==set(raw_keys) and len(union)==len(set(raw_keys))
    fragments=[metadata_fragment(direction,entries) for direction,entries in ((b'migrating',migrating),(b'importing',importing)) if entries]
    warnings=[b'[WARNING] Node 127.0.0.1:'+str(fixture.port).encode()+b' has slots in '+direction+b' state '+b','.join(key for key,_ in entries)+b'.\n' for direction,entries in ((b'migrating',migrating),(b'importing',importing)) if entries]
    wire=[[v.hex() for v in args] for args in ([b'INFO'],[b'CLUSTER',b'NODES'],[b'SYNC'])]
    payload_files=[v for key,v in files.items() if bytes.fromhex(key).endswith(b'.rdb')]
    valid=(record['status']==0 and not record['timeout'] and not record['wire']['errors'] and record['wire']['commands_hex']==wire and all(f in data for f in fragments) and all(w in out for w in warnings) and b'"cluster_errors": '+str(source_error_count(migrating,importing)).encode() in data and complete and len(payload_files)==1 and payload_files[0].get('hex')==dep.PAYLOAD.hex())
    return dict(valid=valid,union_warning_hex=line.hex(),union_keys_hex=[v.hex() for v in union],input_raw_keys_hex=[v.hex() for v in raw_keys],expected_json_fragments_hex=[v.hex() for v in fragments],expected_per_node_warnings_hex=[v.hex() for v in warnings],source_stdout_sha256=hashlib.sha256(out).hexdigest(),source_json_sha256=hashlib.sha256(data).hexdigest())


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference',type=pathlib.Path,required=True)
    parser.add_argument('--candidate',type=pathlib.Path)
    parser.add_argument('--fixture',type=pathlib.Path,default=pathlib.Path(__file__).resolve().parents[1]/'tests'/'cluster_backup_paths.py')
    parser.add_argument('--artifacts',type=pathlib.Path,required=True)
    parser.add_argument('--timeout',type=float,default=3)
    opts=parser.parse_args()
    if opts.timeout<=0:parser.error('positive timeout required')
    root=opts.artifacts.resolve();root.mkdir(parents=True,exist_ok=False)
    dependency=opts.fixture.read_bytes();frozen=root/'fixture.snapshot.py';frozen.write_bytes(dependency)
    spec=importlib.util.spec_from_file_location('backup_dependency',frozen);dep=importlib.util.module_from_spec(spec);spec.loader.exec_module(dep)
    manifest=dict(source_commit='666220065b7cd5073fde6d176dbd278b510c263c',fixture_source=str(opts.fixture.resolve()),fixture_sha256=hashlib.sha256(dependency).hexdigest(),binaries={})
    for role in ('reference','candidate'):
        source=getattr(opts,role)
        if source is None:continue
        with source.open('rb') as stream:data=stream.read()
        target=root/(role+'.binary');target.write_bytes(data);target.chmod(0o755)
        manifest['binaries'][role]=dict(source=str(source.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
    (root/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    cases=[];fixtures=[]
    try:
        for name,migrating,importing in scenarios():
            for key,_ in migrating+importing:
                match=re.match(rb'[0-9]+',key)
                if match is None or not 0<=int(match[0])<16384:raise ValueError('unsafe slot prefix')
            for term in ('dumb','xterm'):
                folder=root/(name+'-'+term);folder.mkdir()
                fixture=dep.Fixture();fixtures.append(fixture)
                suffix=b''.join(b' ['+key+marker+peer+b']' for entries,marker in ((migrating,b'->-'),(importing,b'-<-')) for key,peer in entries)
                fixture.nodes=fixture.nodes.rstrip(b'\n')+suffix+b'\n'
                (folder/'topology').write_bytes(fixture.nodes)
                record=observe(dep,fixture,manifest['binaries']['reference']['snapshot'],folder,'reference',term,opts.timeout)
                golden=source_oracle(dep,fixture,record,migrating,importing)
                (folder/'source-golden.json').write_text(json.dumps(dict(provenance=manifest,golden=golden),indent=2)+'\n')
                cases.append(dict(case=folder.name,source_valid=golden['valid'],fixture=fixture,folder=folder,term=term,reference=record,golden=golden))
                print(('SOURCE PASS ' if golden['valid'] else 'SOURCE FAIL ')+folder.name,flush=True)
        source_valid=all(row['source_valid'] for row in cases)
        (root/'source-summary.json').write_text(json.dumps(dict(manifest=manifest,source_expectations_valid=source_valid,cases=[dict(case=r['case'],source_valid=r['source_valid'],golden=r['golden']) for r in cases]),indent=2)+'\n')
        results=[]
        if opts.candidate is not None and source_valid:
            # All source golden files exist BEFORE any candidate process runs.
            for row in cases:
                observed=observe(dep,row['fixture'],manifest['binaries']['candidate']['snapshot'],row['folder'],'candidate',row['term'],opts.timeout)
                ref=row['reference']
                checks={key:ref[key]==observed[key] for key in ('status','stdout_hex','stderr_hex','wire','files')}
                healthy=not observed['timeout'] and observed['status']==0 and not observed['wire']['errors']
                passed=healthy and all(checks.values())
                result=dict(case=row['case'],source_valid=True,candidate_healthy=healthy,raw_comparisons=checks,passed=passed)
                results.append(result)
                (row['folder']/'result.json').write_text(json.dumps(result,indent=2)+'\n')
                print(('PASS ' if passed else 'FAIL ')+row['case'],flush=True)
        summary=dict(manifest=manifest,source_expectations_valid=source_valid,candidate_executed=opts.candidate is not None and source_valid,results=results)
        (root/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
        return int(not source_valid or any(not r['passed'] for r in results))
    finally:
        for fixture in fixtures:fixture.close()


if __name__=='__main__':
    raise SystemExit(main())
