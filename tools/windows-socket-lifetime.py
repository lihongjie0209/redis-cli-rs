#!/usr/bin/env python3
"""Native OS/C API oracle, NOT a redis-cli parity result.
Read-only reuses the unchanged two-flow Peer; records all six lifetime outcomes.
Run using native Windows Python, a separately compiled MinGW helper, and an
isolated output directory. Outer caller must supervise this bounded harness.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--helper', type=Path, required=True)
    parser.add_argument('--peer-tool', type=Path, required=True)
    parser.add_argument('--artifacts', type=Path, required=True)
    args = parser.parse_args()
    if os.name != 'nt':
        parser.error('native Windows required for both peer and helper')
    spec = importlib.util.spec_from_file_location('pipe_peer', args.peer_tool)
    peer_module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(peer_module)
    args.artifacts.mkdir(parents=True, exist_ok=False)
    rows = []
    for case in peer_module.CASES:
        for mode in ('exit', 'close', 'shutdown-close'):
            peer = peer_module.Peer(case)
            peer.start()
            expired = False
            try:
                proc = subprocess.Popen([str(args.helper), str(peer.port), case, mode],
                                        stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                try:
                    out, err = proc.communicate(timeout=8)
                except subprocess.TimeoutExpired:
                    expired = True
                    proc.kill()
                    out, err = proc.communicate(timeout=2)
                record = peer.finish()
            finally:
                peer.close()
            stem = args.artifacts / (case+'-'+mode)
            stem.with_suffix('.stdout.raw').write_bytes(out)
            stem.with_suffix('.stderr.raw').write_bytes(err)
            events = [json.loads(line) for line in out.splitlines()]
            valid = (proc.returncode == 0 and not expired and not err
                     and any(e.get('complete_expected_response') for e in events)
                     and record['known_wire_valid'] and record['response_sent']
                     and not record['errors'] and record['worker_stopped']
                     and not record['forced_socket_cleanup'])
            rows.append(dict(case=case, mode=mode, status=proc.returncode,
                             timeout=expired, events=events, peer=record, valid=valid))
    summary = dict(kind='standard-Winsock-lifetime-oracle-not-cli-parity',
                   python=sys.version, executable=sys.executable,
                   helper_sha256=hashlib.sha256(args.helper.read_bytes()).hexdigest(),
                   peer_tool_sha256=hashlib.sha256(args.peer_tool.read_bytes()).hexdigest(),
                   results=rows, all_valid=all(row['valid'] for row in rows))
    (args.artifacts/'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
    print(json.dumps(summary))
    return 0 if summary['all_valid'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
