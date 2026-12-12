#!/usr/bin/env python3
"""Controlled finite diagnostic modes, pinned redis-cli.c tool-mode behavior.

INFO values and server errors are scripted, not wallclock measurements. The
fixtures end infinite tool modes through a deterministic server error. Exact
stdout/stderr/status and request sequences are compared; no output normalization.
"""
import argparse
import hashlib
import importlib.util
import json
import pathlib

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)


def bulk(value):
    return b'$%d\r\n' % len(value) + value + b'\r\n'


INFO = b'used_memory:2048\r\nconnected_clients:3\r\nblocked_clients:1\r\ntotal_commands_processed:25\r\ntotal_connections_received:4\r\nbgsave_in_progress:1\r\naof_rewrite_in_progress:0\r\nloading:0\r\ndb0:keys=3,expires=0\r\ndb1:keys=4,expires=0\r\n'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=pathlib.Path, required=True)
    parser.add_argument('--candidate', type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('artifacts/diagnostic-fixtures'))
    parser.add_argument('--timeout', type=float, default=3)
    args = parser.parse_args()
    root = args.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    binaries = {}
    for role in ('reference', 'candidate'):
        source = getattr(args, role)
        with source.open('rb') as stream:
            data = stream.read()
        target = root / (role + '.binary')
        target.write_bytes(data)
        target.chmod(0o755)
        binaries[role] = {'path': str(source.resolve()), 'snapshot': str(target), 'sha256': hashlib.sha256(data).hexdigest()}
    results = []
    cases = [
        ('stat-row', ['--stat', '-i', '0']),
        ('stat-row-csv', ['--stat', '--csv', '-i', '0']),
        ('stat-config-denied', ['--stat', '-i', '0']),
        ('stat-info-denied', ['--stat', '-i', '0']),
        ('vset-missing', ['--vset-recall', 'vectors']),
        ('vset-empty', ['--vset-recall', 'vectors']),
        ('latency-dist-protocol-error', ['--latency-dist']),
    ]
    for name, flags in cases:
        directory = root / name
        directory.mkdir(exist_ok=True)
        outputs = []
        transcripts = []
        fixture_errors = []
        for role in ('reference', 'candidate'):
            calls = {'INFO': 0}
            def respond(command):
                if command[0].upper() == b'CONFIG':
                    if name == 'stat-config-denied':
                        return b'-NOPERM deliberate\r\n'
                    return b'*2\r\n' + bulk(b'databases') + bulk(b'2')
                if command[0].upper() == b'INFO':
                    calls['INFO'] += 1
                    if name == 'stat-info-denied' or calls['INFO'] > 1:
                        return b'-ERR stop\r\n'
                    return bulk(INFO)
                if command[0].upper() == b'VDIM':
                    return b'-ERR no vector\r\n' if name == 'vset-missing' else b':4\r\n'
                if command[0].upper() == b'VRANDMEMBER':
                    return b'*0\r\n'
                return b'?bad\r\n'
            fixture = diff.Fixture(respond, idle_timeout=2)
            try:
                result = diff.run(binaries[role]['snapshot'], ['-p', str(fixture.port), *flags], b'', args.timeout)
            finally:
                fixture.close()
            fixture_errors.append(fixture.errors)
            outputs.append(result)
            transcripts.append(fixture.commands)
            (directory / (role + '.stdout')).write_bytes(result[0])
            (directory / (role + '.stderr')).write_bytes(result[1])
            (directory / (role + '.json')).write_text(json.dumps({'status': result[2], 'timeout': result[3], 'requests': fixture.commands, 'fixture_errors': fixture.errors}, indent=2))
        passed = not any(fixture_errors) and outputs[0] == outputs[1] and transcripts[0] == transcripts[1] and all(result[2] == 1 and not result[3] for result in outputs)
        results.append({'case': name, 'passed': passed, 'fixture_errors': fixture_errors})
        print(('PASS ' if passed else 'FAIL ') + name, flush=True)
    (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results}, indent=2) + '\n')
    return int(any(not item['passed'] for item in results))


if __name__ == '__main__':
    raise SystemExit(main())
