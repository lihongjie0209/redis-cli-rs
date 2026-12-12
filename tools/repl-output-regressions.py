#!/usr/bin/env python3
"""Original Parsing quotes local diagnostic visibility, held-input gate.

Final streams are byte-compared. While-input-open visibility is a separately
classified semantic observation, not a claim of exact timing equivalence.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import select
import subprocess
import time

spec=importlib.util.spec_from_file_location('differential',pathlib.Path(__file__).with_name('differential.py'))
diff=importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for flag in ('reference','candidate','server','artifacts'):
        parser.add_argument('--'+flag,type=pathlib.Path,required=True)
    opts=parser.parse_args()
    root=opts.artifacts.resolve()
    root.mkdir(parents=True,exist_ok=True)
    binaries={}
    for role in ('reference','candidate','server'):
        source=getattr(opts,role)
        with source.open('rb') as stream:
            data=stream.read()
        target=root/(role+'.binary')
        target.write_bytes(data)
        target.chmod(0o755)
        binaries[role]=dict(source=str(source.resolve()),snapshot=str(target),sha256=hashlib.sha256(data).hexdigest())
    cases=[]
    for name,line in [('empty-quote-adjacent',b'get ""key\n'),('trailing-quote-adjacent',b'get "key"x\n')]:
        directory=root/name
        directory.mkdir(exist_ok=True)
        observations,valid=[],[]
        for role in ('reference','candidate'):
            with diff.redis_server(binaries['server']['snapshot']) as path:
                proc=subprocess.Popen([binaries[role]['snapshot'],'-s',path],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=dict(diff.ENV,FAKETTY='1'))
                events=[dict(event='input-sent',time_ns=time.monotonic_ns(),bytes_hex=line.hex())]
                proc.stdin.write(line)
                proc.stdin.flush()
                visible=b''
                deadline=time.monotonic()+0.5
                while time.monotonic()<deadline and b'\n' not in visible:
                    if select.select([proc.stdout],[],[],max(0,deadline-time.monotonic()))[0]:
                        chunk=os.read(proc.stdout.fileno(),4096)
                        if not chunk:
                            break
                        visible+=chunk
                events.append(dict(event='gate-before-quit',time_ns=time.monotonic_ns(),visible_hex=visible.hex()))
                proc.stdin.write(b'quit\n')
                proc.stdin.flush()
                expired=False
                try:
                    tail,err=proc.communicate(timeout=3)
                except subprocess.TimeoutExpired:
                    expired=True
                    proc.kill()
                    tail,err=proc.communicate()
                out=visible+tail
            okay=not expired and proc.returncode==0 and err==b'' and out==b'Invalid argument(s)\n' and visible==b'Invalid argument(s)\n'
            observations.append((out,err,proc.returncode,expired))
            valid.append(okay)
            (directory/(role+'.stdout')).write_bytes(out)
            (directory/(role+'.stderr')).write_bytes(err)
            (directory/(role+'.json')).write_text(json.dumps(dict(status=proc.returncode,timeout=expired,events=events,visible_hex=visible.hex(),source_expectation_valid=okay),indent=2)+'\n')
        exact=observations[0]==observations[1]
        passed=all(valid) and exact
        cases.append(dict(case=name,category='held-input-visibility-semantic',source_expectation_valid=valid[0],candidate_expectation_valid=valid[1],final_streams_status_equal=exact,passed=passed))
        print(('PASS ' if passed else 'FAIL ')+name,flush=True)
    (root/'summary.json').write_text(json.dumps(dict(source='666220065b7cd5073fde6d176dbd278b510c263c:tests/integration/redis-cli.tcl Interactive CLI: Parsing quotes',binaries=binaries,cases=cases),indent=2)+'\n')
    return int(any(not case['passed'] for case in cases))


if __name__=='__main__':
    raise SystemExit(main())
