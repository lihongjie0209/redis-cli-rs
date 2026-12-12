#!/usr/bin/env python3
"""Snapshot pinned Redis command documentation data for offline CLI help.

Upstream data retains its licensing provenance; this is not a new license grant.
Uses git objects, not generated C docs or a redis-cli process. Runtime needs no
Redis checkout. Regeneration: python3 tools/generate-command-metadata.py.
"""
import argparse
import hashlib
import io
import json
from pathlib import Path
import subprocess
import tarfile

PIN = '666220065b7cd5073fde6d176dbd278b510c263c'

def argument(raw):
    out = {'name': raw['name'].lower(), 'type': raw['type']}
    for key in ('since',):
        if key in raw:
            out[key] = raw[key]
    if 'token' in raw:
        out['token'] = raw['token'].upper()
    if 'display' in raw:
        out['display_text'] = raw['display'].lower()
    flags = [k for k in ('optional', 'multiple', 'multiple_token') if raw.get(k)]
    if flags:
        out['flags'] = flags
    if 'arguments' in raw:
        out['arguments'] = [argument(a) for a in raw['arguments']]
    return out

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, default=Path('/root/code/redis'))
    parser.add_argument('--output', type=Path, default=Path(__file__).resolve().parents[1] / 'data/commands.json')
    args = parser.parse_args()
    archive = subprocess.run(['git', '-C', str(args.source), 'archive', PIN,
                              'src/commands', 'tests/assets/test_cli_hint_suite.txt', 'LICENSE.txt'],
                             check=True, capture_output=True, timeout=30).stdout
    commands, subs, hashes = {}, [], {}
    excluded = []
    suite = ''
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        for member in sorted(tar.getmembers(), key=lambda m: m.name):
            if not member.isfile():
                continue
            data = tar.extractfile(member).read()
            if member.name.endswith('.json'):
                hashes[member.name] = hashlib.sha256(data).hexdigest()
                for name, raw in json.loads(data).items():
                    if "EXPERIMENTAL" in raw.get("command_flags", []):
                        excluded.append(name)
                        continue
                    doc = {k: raw[k] for k in ('summary', 'since', 'group') if k in raw}
                    if 'arguments' in raw:
                        doc['arguments'] = [argument(a) for a in raw['arguments']]
                    if raw.get('container'):
                        subs.append((raw['container'].lower(), name.lower(), doc))
                    else:
                        commands[name.lower()] = doc
            elif member.name.endswith('test_cli_hint_suite.txt'):
                suite = data.decode()
                hashes[member.name] = hashlib.sha256(data).hexdigest()
            elif member.name == 'LICENSE.txt':
                hashes[member.name] = hashlib.sha256(data).hexdigest()
    for parent, name, doc in subs:
        commands[parent].setdefault('subcommands', {})[parent + '|' + name] = doc
    result = {
        'provenance': {
            'repository': 'https://github.com/redis/redis', 'commit': PIN,
            'source_paths': 'src/commands/*.json; tests/assets/test_cli_hint_suite.txt',
            'license': 'Upstream Redis data: RSALv2 OR SSPLv1 OR AGPLv3; see pinned LICENSE.txt. No permissive relicensing. Local package publish=false; release policy undecided.',
            'transform': 'Redis generate-command-code.py normalization: lowercase argument name/display, uppercase token; CLI fields only.',
            'excluded_experimental_commands': excluded,
            'sha256': hashes,
        },
        'commands': commands,
        'hint_suite': suite,
    }
    args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    print(f'{len(commands)} commands, {len(subs)} subcommands; wrote {args.output}')

if __name__ == '__main__':
    main()
