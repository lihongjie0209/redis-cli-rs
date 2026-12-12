#!/usr/bin/env python3
"""Pinned explicit process failure, separate from healthy protocol fixtures.

Provenance redis-cli.c:testHint uses printf("%s", NULL) when getHintForInput
returns NULL; this pinned Linux build terminates SIGSEGV. This test observes
process behavior and does not require the candidate to contain undefined code.
"""
import argparse
import hashlib
import importlib.util
import json
import pathlib
import resource
import signal
import subprocess

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)


def exact_known_failure(result):
    return result == (b'', b'', -signal.SIGSEGV, False)


def disable_core_dumps():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', required=True)
    parser.add_argument('--candidate', required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('artifacts/process-failures'))
    parser.add_argument('--timeout', type=float, default=3)
    args = parser.parse_args()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    results = []
    for role, binary in [('reference', args.reference), ('candidate', args.candidate)]:
        data = pathlib.Path(binary).read_bytes()
        snapshot = args.artifacts / (role + '.binary')
        snapshot.write_bytes(data)
        snapshot.chmod(0o755)
        proc = subprocess.Popen([str(snapshot.resolve()), '-p', '0', '--test_hint', 'UNKNOWN '], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=diff.ENV, preexec_fn=disable_core_dumps)
        expired = False
        try:
            out, err = proc.communicate(timeout=args.timeout)
        except subprocess.TimeoutExpired:
            expired = True
            proc.kill()
            out, err = proc.communicate()
        result = (out, err, proc.returncode, expired)
        passed = exact_known_failure(result)
        results.append({'role': role, 'case': 'unknown-test-hint-null', 'passed': passed, 'status': proc.returncode, 'timeout': expired, 'binary_sha256': hashlib.sha256(data).hexdigest()})
        (args.artifacts / (role + '.stdout')).write_bytes(out)
        (args.artifacts / (role + '.stderr')).write_bytes(err)
        print(('PASS ' if passed else 'FAIL ') + role + ' unknown-test-hint-null', flush=True)
    (args.artifacts / 'summary.json').write_text(json.dumps(results, indent=2) + '\n')
    return int(any(not item['passed'] for item in results))


if __name__ == '__main__':
    raise SystemExit(main())
