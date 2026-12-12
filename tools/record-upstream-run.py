#!/usr/bin/env python3
"""Retain source/binary provenance and original scenario outcomes in the ledger.

This extracts metadata only; original logs and assertions remain unchanged.
"""
import argparse
import json
import pathlib
import re


def main():
    root = pathlib.Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--label', required=True)
    parser.add_argument('--role', required=True, choices=['reference', 'candidate'])
    parser.add_argument('--manifest', required=True, type=pathlib.Path)
    parser.add_argument('--evidence', type=pathlib.Path, default=root / 'tests/upstream-results.json')
    args = parser.parse_args()
    manifest = json.loads(args.manifest.read_text())
    text = args.manifest.with_name('stdout.log').read_text(errors='replace')
    scenarios = []
    for line in text.splitlines():
        match = re.match(r'^\[(ok|err)\]: (.*)', line)
        if match:
            name = re.sub(r' \([0-9]+ ms\)$', '', match[2])
            name = re.sub(r' in tests/.*\.tcl$', '', name)
            scenarios.append({'name': name, 'outcome': match[1]})
    entry = {'label': args.label, 'role': args.role, 'manifest': str(args.manifest.resolve()), 'source_commit': manifest['source_commit'], 'suite': manifest['suite'], 'binaries': manifest['binaries'], 'only': manifest.get('only', []), 'partial_selection': manifest.get('partial_selection', False), 'tls': manifest.get('tls', False), 'tcl_tls_version': manifest.get('tcl_tls_version'), 'status': manifest['status'], 'timed_out': manifest['timed_out'], 'elapsed_seconds': manifest['elapsed_seconds'], 'exceptions': [line for line in text.splitlines() if line.startswith('[exception]:')], 'scenarios': scenarios}
    evidence = json.loads(args.evidence.read_text()) if args.evidence.exists() else []
    evidence = [run for run in evidence if run['label'] != args.label]
    evidence.append(entry)
    args.evidence.write_text(json.dumps(evidence, indent=2) + '\n')
    print(f'{args.label}: {len(scenarios)} completed scenarios, status {entry["status"]}')


if __name__ == '__main__':
    main()
