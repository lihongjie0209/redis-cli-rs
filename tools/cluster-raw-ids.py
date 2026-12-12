#!/usr/bin/env python3
"""Defined raw 40-byte cluster node ID in backup display/JSON/filename.

Pinned 666220065 redis-cli.c:5986 name snapshot, 4801 GetJSON, 4905
NodeInfo, 4350 RDB filename, 8693 CommandBackup. Imports an unchanged hashed
input-owned Fixture/file_state snapshot. Fixed synthetic SYNC payload is a file
transfer fixture only, with no server-engine/RDB validity claim. No raw host,
flags, replica, lookup or additional byte-field cases.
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
RAW_ID = b'a'*39+b'\xff'
FLAGS = b'myself,master'
EXPECTED_COMMANDS = [[b'INFO'], [b'CLUSTER', b'NODES'], [b'SYNC']]


def snapshot(source, target, executable=False):
    shutil.copyfile(source, target)
    target.chmod(0o555 if executable else 0o444)
    return dict(source=str(source.resolve()), snapshot=str(target),
                sha256=hashlib.sha256(target.read_bytes()).hexdigest())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path, required=True)
    parser.add_argument('--candidate-default', type=Path)
    parser.add_argument('--candidate-tls', type=Path)
    parser.add_argument('--dependency', type=Path, default=Path(__file__).resolve().parents[1]/'tests'/'cluster_backup_paths.py')
    parser.add_argument('--artifacts', type=Path, required=True)
    parser.add_argument('--source-only', action='store_true')
    parser.add_argument('--id-kind', choices=('ff', 'nbsp'), default='ff',
                        help='ff preserves the original default; nbsp is 38 ASCII a plus C2 A0')
    parser.add_argument('--timeout', type=float, default=4)
    args = parser.parse_args()
    raw_id = RAW_ID if args.id_kind == 'ff' else b'a'*38+b'\xc2\xa0'
    if not args.source_only and (not args.candidate_default or not args.candidate_tls):
        parser.error('both frozen candidate profiles required unless --source-only')
    args.artifacts.mkdir(parents=True, exist_ok=False)
    root = args.artifacts.resolve()
    manifest = dict(source_commit=PIN, id_kind=args.id_kind, raw_id_hex=raw_id.hex(), raw_flags_hex=FLAGS.hex(),
                    transport='plain TCP; TLS-feature binary is a separate build profile',
                    synthetic_payload_policy='fixed bytes; no engine/RDB validity claim')
    manifest['dependency'] = snapshot(args.dependency, root/'dependency.snapshot.py')
    manifest['tool'] = snapshot(Path(__file__), root/'tool.snapshot.py')
    roles = ['reference', 'reference-self']
    binaries = {'reference': snapshot(args.reference, root/'reference.binary', True)}
    binaries['reference-self'] = binaries['reference']
    if not args.source_only:
        for role, source in [('candidate-default', args.candidate_default), ('candidate-tls', args.candidate_tls)]:
            binaries[role] = snapshot(source, root/(role+'.binary'), True)
            roles.append(role)
    manifest['binaries'] = binaries
    (root/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    spec = importlib.util.spec_from_file_location('raw_ids_dependency', root/'dependency.snapshot.py')
    support = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(support)
    manifest['synthetic_sync_payload_hex'] = support.PAYLOAD.hex()
    fixture = support.Fixture()
    parts = fixture.nodes.split(b' ')
    assert len(parts) == 9 and parts[2] == b'myself,master'
    assert len(raw_id) == 40 and not any(byte in raw_id for byte in (b'\0', b'/', b' '))
    parts[0] = raw_id
    parts[2] = FLAGS
    fixture.nodes = b' '.join(parts)
    assert b'\0' not in fixture.nodes and b'  ' not in fixture.nodes
    manifest['topology_hex'] = fixture.nodes.hex()
    (root/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    rows = []
    try:
        for term in ('dumb', 'xterm'):
            folder = root/term
            folder.mkdir()
            (folder/'backup').mkdir()
        # All source/refself observations are completed before candidates run.
        for role in roles:
            for term in ('dumb', 'xterm'):
                folder = root/term
                directory = folder/'backup'
                for entry in directory.iterdir():
                    assert entry.is_file() and not entry.is_symlink()
                    entry.unlink()
                fixture.start()
                env = {k: v for k, v in os.environb.items() if not k.startswith(b'REDISCLI_')
                       and k not in (b'FAKETTY', b'FAKETTY_WITH_PROMPT', b'LD_PRELOAD')}
                env.update({b'LC_ALL': b'C', b'LANG': b'C', b'TERM': term.encode()})
                argv = [b'redis-cli', b'--cluster', b'backup',
                        b'127.0.0.1:'+str(fixture.port).encode(), os.fsencode(directory)]
                proc = subprocess.Popen(argv, executable=os.fsencode(binaries[role]['snapshot']),
                                        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                        stderr=subprocess.PIPE, env=env)
                expired = False
                try:
                    out, err = proc.communicate(timeout=args.timeout)
                except subprocess.TimeoutExpired:
                    expired = True
                    proc.kill()
                    out, err = proc.communicate(timeout=2)
                wire = fixture.finish()
                state = support.file_state(directory)
                nodes = bytes.fromhex(state.get(b'nodes.json'.hex(), {}).get('hex', ''))
                row = dict(role=role, term=term, status=proc.returncode, timeout=expired,
                           stdout_hex=out.hex(), stderr_hex=err.hex(), wire=wire, files=state)
                row['healthy'] = (not expired and proc.returncode == 0 and not wire['errors'] and
                    wire['commands_hex'] == [[v.hex() for v in cmd] for cmd in EXPECTED_COMMANDS] and
                    len(state) == 2 and b'nodes.json'.hex() in state and
                    sum(bytes.fromhex(k).endswith(b'.rdb') and v.get('hex') == support.PAYLOAD.hex()
                        for k, v in state.items()) == 1)
                row['raw_id_display_valid'] = b'M: '+raw_id+b' 127.0.0.1:' in out
                row['raw_id_json_valid'] = b'"name": "'+raw_id+b'"' in nodes
                expected_filename = b'redis-node-127.0.0.1-'+str(fixture.port).encode()+b'-'+raw_id+b'.rdb'
                row['expected_rdb_filename_hex'] = expected_filename.hex()
                row['raw_id_filename_valid'] = state.get(expected_filename.hex(), {}).get('hex') == support.PAYLOAD.hex()
                for channel, value in [('stdout', out), ('stderr', err), ('nodes.json', nodes)]:
                    (folder/(role+'.'+channel)).write_bytes(value)
                (folder/(role+'.json')).write_text(json.dumps(row, indent=2)+'\n')
                rows.append(row)
                print(role, term, 'healthy', row['healthy'], 'raw-display', row['raw_id_display_valid'],
                      'raw-json', row['raw_id_json_valid'], 'raw-filename', row['raw_id_filename_valid'], flush=True)
                if role.startswith('reference'):
                    assert row['healthy'] and row['raw_id_display_valid'] and row['raw_id_json_valid'] and row['raw_id_filename_valid'], 'invalid source expectation'
        comparisons = []
        for term in ('dumb', 'xterm'):
            source = next(r for r in rows if r['role'] == 'reference' and r['term'] == term)
            for other in (r for r in rows if r['role'] != 'reference' and r['term'] == term):
                fields = ['status', 'timeout', 'stdout_hex', 'stderr_hex', 'wire', 'files']
                differences = [key for key in fields if source[key] != other[key]]
                comparisons.append(dict(role=other['role'], term=term, differences=differences,
                    passed=not differences and other['healthy'] and
                    other['raw_id_display_valid'] and other['raw_id_json_valid'] and other['raw_id_filename_valid']))
        summary = dict(manifest=manifest, observations=rows, comparisons=comparisons,
                       policy='Exact bytes/status/full command+raw wire/file state; no sorting, normalization or UTF8 parsing of nodes.json')
        (root/'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
        print('ARTIFACTS', root, flush=True)
        return int(not comparisons or any(not r['passed'] for r in comparisons))
    finally:
        fixture.close()


if __name__ == '__main__':
    raise SystemExit(main())
