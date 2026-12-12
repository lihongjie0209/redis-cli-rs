#!/usr/bin/env python3
"""Two defined backup byte-identity scenarios, test only.

Pinned 666220065 redis-cli.c:5986 raw name, 6014 replica snapshot, 6101
replica lookup/count, 4905 node display, 4801 JSON, 4350 RDB filename,
8693 backup. Passive FE ID never enters a replica/query lookup path.
Uses unchanged hashed cluster_backup_paths.py Fixture/file_state snapshots.
Synthetic fixed SYNC bytes validate transport/files, not server/RDB engine.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess

PIN = '666220065b7cd5073fde6d176dbd278b510c263c'
A = b'a'*39+b'\xff'
SCENARIOS = ('replica', 'passive-distinct')


def snapshot(source, dest, executable=False):
    shutil.copyfile(source, dest)
    dest.chmod(0o555 if executable else 0o444)
    return dict(source=str(source.resolve()), snapshot=str(dest),
                sha256=hashlib.sha256(dest.read_bytes()).hexdigest())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path, required=True)
    parser.add_argument('--candidate-default', type=Path)
    parser.add_argument('--candidate-tls', type=Path)
    parser.add_argument('--dependency', type=Path, default=Path(__file__).resolve().parents[1]/'tests'/'cluster_backup_paths.py')
    parser.add_argument('--artifacts', type=Path, required=True)
    parser.add_argument('--source-only', action='store_true')
    parser.add_argument('--scenario', choices=SCENARIOS+('both',), default='both')
    parser.add_argument('--timeout', type=float, default=5)
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error('positive timeout required')
    if not args.source_only and (not args.candidate_default or not args.candidate_tls):
        parser.error('both candidate profiles required unless --source-only')
    root = args.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=False)
    manifest = dict(source_commit=PIN, transport='plain TCP; default/TLS-feature build profiles',
                    mutation='owned fake peers only; no real server or query/repair commands')
    manifest['tool'] = snapshot(Path(__file__), root/'tool.snapshot.py')
    manifest['dependency'] = snapshot(args.dependency, root/'dependency.snapshot.py')
    binaries = {'reference': snapshot(args.reference, root/'reference.binary', True)}
    if not args.source_only:
        for role, path in [('candidate-default', args.candidate_default), ('candidate-tls', args.candidate_tls)]:
            binaries[role] = snapshot(path, root/(role+'.binary'), True)
    manifest['binaries'] = binaries
    spec = importlib.util.spec_from_file_location('identity_backup_dependency', root/'dependency.snapshot.py')
    support = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(support)
    manifest['synthetic_sync_payload_hex'] = support.PAYLOAD.hex()
    (root/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    results = []
    failed = False
    scenarios = SCENARIOS if args.scenario == 'both' else (args.scenario,)
    for scenario in scenarios:
        peers = {name: support.Fixture() for name in ('A', 'B')}
        ids = {'A': A, 'B': b'b'*40 if scenario == 'replica' else b'a'*39+b'\xfe'}
        assert all(len(v) == 40 and not any(c in v for c in (b'\0', b'/', b' ')) for v in ids.values())
        def topology(myself):
            lines = []
            for name in peers:
                port = peers[name].port
                bus = port+10000 if port <= 55535 else port-10000
                role = b'slave' if scenario == 'replica' and name == 'B' else b'master'
                flags = (b'myself,' if name == myself else b'')+role
                replica = A if role == b'slave' else b'-'
                line = (ids[name]+b' 127.0.0.1:'+str(port).encode()+b'@'+str(bus).encode()+
                        b' '+flags+b' '+replica+b' 0 0 1 connected')
                if name == 'A':
                    line += b' 0-16383'
                lines.append(line+b'\n')
            return b''.join(lines)
        for name, peer in peers.items():
            peer.nodes = topology(name)
            assert b'\0' not in peer.nodes and b'  ' not in peer.nodes
        folder = root/scenario
        folder.mkdir()
        for term in ('dumb', 'xterm'):
            (folder/term).mkdir()
            (folder/term/'backup').mkdir()
        records = []
        expected_wire = {
            'A': [[b'INFO'], [b'CLUSTER', b'NODES'], [b'CLUSTER', b'NODES'], [b'SYNC']],
            'B': [[b'CLUSTER', b'NODES'], [b'CLUSTER', b'NODES']]+([] if scenario == 'replica' else [[b'SYNC']]),
        }
        expected_wire = {name: [[v.hex() for v in cmd] for cmd in commands] for name, commands in expected_wire.items()}
        result = dict(scenario=scenario, ids_hex={n: v.hex() for n, v in ids.items()},
                      topology_hex={n: p.nodes.hex() for n, p in peers.items()},
                      expected_commands_hex=expected_wire, comparisons=[], held=False)
        try:
            roles = ['reference', 'reference-self']+([n for n in binaries if n != 'reference'] if not args.source_only else [])
            for role in roles:
                if role.startswith('candidate') and any(not r['source_shape_valid'] for r in records if r['role'].startswith('reference')):
                    result.update(held=True, hold_reason='unknown source shape/fault/rejection; no candidates')
                    failed = True
                    break
                if role.startswith('candidate') and any(not r['passed'] for r in result['comparisons'] if r['role'] == 'reference-self'):
                    result.update(held=True, hold_reason='source self mismatch; no candidates')
                    failed = True
                    break
                for term in ('dumb', 'xterm'):
                    directory = folder/term/'backup'
                    for entry in directory.iterdir():
                        assert entry.is_file() and not entry.is_symlink()
                        entry.unlink()
                    for peer in peers.values():
                        peer.start()
                    env = {k: v for k, v in os.environb.items() if not k.startswith(b'REDISCLI_')
                           and k not in (b'FAKETTY', b'FAKETTY_WITH_PROMPT', b'LD_PRELOAD')}
                    env.update({b'LC_ALL': b'C', b'LANG': b'C', b'TERM': term.encode()})
                    binary = binaries['reference' if role == 'reference-self' else role]['snapshot']
                    argv = [b'redis-cli', b'--cluster', b'backup', b'127.0.0.1:'+str(peers['A'].port).encode(), os.fsencode(directory)]
                    proc = subprocess.Popen(argv, executable=os.fsencode(binary), stdin=subprocess.DEVNULL,
                                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
                    expired = False
                    try:
                        out, err = proc.communicate(timeout=args.timeout)
                    except subprocess.TimeoutExpired:
                        expired = True
                        proc.kill()
                        out, err = proc.communicate(timeout=2)
                    wire = {n: p.finish() for n, p in peers.items()}
                    files = support.file_state(directory)
                    nodes = bytes.fromhex(files.get(b'nodes.json'.hex(), {}).get('hex', ''))
                    entries = nodes.split(b'  {\n')[1:]
                    master_names = ('A',) if scenario == 'replica' else ('A', 'B')
                    expected_files = {b'nodes.json'.hex()}
                    for name in master_names:
                        filename = b'redis-node-127.0.0.1-'+str(peers[name].port).encode()+b'-'+ids[name]+b'.rdb'
                        expected_files.add(filename.hex())
                    payloads_valid = (set(files) == expected_files and
                        all(v.get('hex') == support.PAYLOAD.hex() for k, v in files.items() if bytes.fromhex(k).endswith(b'.rdb')))
                    ids_valid = (len(entries) == 2 and
                        all(b'"name": "'+ids[n]+b'"' in entry for n, entry in zip(peers, entries)) and
                        all((b'M: ' if n in master_names else b'S: ')+ids[n]+b' 127.0.0.1:' in out for n in peers))
                    if scenario == 'replica':
                        links_valid = (b'"replicate": null' in entries[0] if entries else False)
                        links_valid = (links_valid and len(entries) == 2 and b'"replicate": "'+A+b'"' in entries[1] and
                                       b'   1 additional replica(s)' in out and b'   replicates '+A in out)
                    else:
                        links_valid = (len(entries) == 2 and all(b'"replicate": null' in e for e in entries) and
                                       nodes.count(b'"name": "'+ids['A']+b'"') == 1 and
                                       nodes.count(b'"name": "'+ids['B']+b'"') == 1)
                    healthy = (proc.returncode == 0 and not expired and all(not w['errors'] for w in wire.values()))
                    commands_valid = {n: w['commands_hex'] for n, w in wire.items()} == expected_wire
                    shape = healthy and ids_valid and links_valid and payloads_valid and commands_valid
                    record = dict(role=role, term=term, status=proc.returncode, timeout=expired,
                                  stdout_hex=out.hex(), stderr_hex=err.hex(), wire=wire, files=files,
                                  healthy=healthy, ids_valid=ids_valid, links_valid=links_valid,
                                  filenames_payloads_valid=payloads_valid, commands_valid=commands_valid,
                                  source_shape_valid=shape)
                    for channel, data in [('stdout', out), ('stderr', err), ('nodes.json', nodes)]:
                        (folder/term/(role+'.'+channel)).write_bytes(data)
                    (folder/term/(role+'.json')).write_text(json.dumps(record, indent=2)+'\n')
                    records.append(record)
                    print(scenario, role, term, 'healthy', healthy, 'ids', ids_valid,
                          'links', links_valid, 'files', payloads_valid, 'commands', commands_valid, flush=True)
                    if role != 'reference':
                        ref = next(r for r in records if r['role'] == 'reference' and r['term'] == term)
                        differences = [key for key in ('status', 'timeout', 'stdout_hex', 'stderr_hex', 'wire', 'files') if ref[key] != record[key]]
                        comparison = dict(role=role, term=term, differences=differences, passed=not differences and shape)
                        result['comparisons'].append(comparison)
                        failed |= not comparison['passed']
            result['observations'] = records
            result['source_expectations_valid'] = all(r['source_shape_valid'] for r in records if r['role'].startswith('reference'))
            failed |= not result['source_expectations_valid']
            (folder/'result.json').write_text(json.dumps(result, indent=2)+'\n')
            results.append(result)
        finally:
            for peer in peers.values():
                peer.close()
    (root/'summary.json').write_text(json.dumps(dict(manifest=manifest, scenarios=results), indent=2)+'\n')
    print('ARTIFACTS', root, flush=True)
    return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
