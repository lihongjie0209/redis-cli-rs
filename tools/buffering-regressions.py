#!/usr/bin/env python3
"""Exact redirected/merged diagnostic buffering and signal regression matrix.

Pinned Linux libc stat stdout flushes4096-byte blocks; FAKETTY does not make its
stdio line buffered. SIGINT occurs only after the next INFO command proves the
previous row was printed. Merged stderr ordering is compared as one raw stream.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import signal
import subprocess
import threading


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, pathlib.Path(__file__).with_name(file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


diff = load('differential', 'differential.py')
diag = load('diagnostic', 'diagnostic-fixtures.py')


def run_stat(binary, rows, faketty=False, merged=False, denied=False):
    gate = threading.Event()
    holder = []
    count = 0
    def respond(command):
        nonlocal count
        if command[0] == b'CONFIG':
            return b'-NOPERM deliberate\r\n' if denied else b'*2\r\n' + diag.bulk(b'databases') + diag.bulk(b'2')
        if command[0] == b'INFO':
            count += 1
            if count > rows:
                if merged:
                    return b'-ERR stop\r\n'
                if not gate.wait(1):
                    raise RuntimeError('owned child PID not published')
                os.kill(holder[0], signal.SIGINT)
                return b''
            return diag.bulk(diag.INFO)
        raise ValueError(repr(command))
    fixture = diff.Fixture(respond, idle_timeout=2)
    env = dict(diff.ENV)
    if faketty:
        env['FAKETTY'] = '1'
    proc = subprocess.Popen([binary, '-p', str(fixture.port), '--stat', '-i', '0.000001'], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT if merged else subprocess.PIPE, env=env)
    holder.append(proc.pid)
    gate.set()
    expired = False
    try:
        try:
            out, err = proc.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            expired = True
            proc.kill()
            out, err = proc.communicate()
    finally:
        fixture.close()
    return (out, b'' if merged else err, proc.returncode, expired), fixture.commands, fixture.errors


def run_closed_stdout(binary):
    proc = subprocess.Popen([binary, '--intrinsic-latency', '1'], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=diff.ENV)
    proc.stdout.close()
    expired = False
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        expired = True
        proc.kill()
        proc.wait(timeout=2)
    err = proc.stderr.read()
    proc.stderr.close()
    return (b'', err, proc.returncode, expired), [], []


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=pathlib.Path, required=True)
    parser.add_argument('--candidate', type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, required=True)
    args = parser.parse_args()
    root = args.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    binaries = {}
    for role in ('reference', 'candidate'):
        source = getattr(args, role)
        data = source.read_bytes()
        snapshot = root / (role + '.binary')
        snapshot.write_bytes(data)
        snapshot.chmod(0o755)
        binaries[role] = {'source': str(source.resolve()), 'snapshot': str(snapshot), 'sha256': hashlib.sha256(data).hexdigest()}
    cases = []
    for fake in (False, True):
        cases += [(f'stat-short-faketty-{int(fake)}', 1, fake, False, False), (f'stat-long-faketty-{int(fake)}', 70, fake, False, False), (f'stat-merged-faketty-{int(fake)}', 1, fake, True, False), (f'stat-merged-denied-faketty-{int(fake)}', 1, fake, True, True)]
    cases.append(('intrinsic-closed-stdout', 0, False, False, False))
    results = []
    for name, rows, fake, merged, denied in cases:
        directory = root / name
        directory.mkdir(exist_ok=True)
        outputs, requests, errors = [], [], []
        for role in ('reference', 'candidate'):
            if name == 'intrinsic-closed-stdout':
                result, wire, fixture_errors = run_closed_stdout(binaries[role]['snapshot'])
            else:
                result, wire, fixture_errors = run_stat(binaries[role]['snapshot'], rows, fake, merged, denied)
            outputs.append(result)
            requests.append(wire)
            errors.append(fixture_errors)
            (directory / (role + '.stdout')).write_bytes(result[0])
            (directory / (role + '.stderr')).write_bytes(result[1])
            (directory / (role + '.json')).write_text(json.dumps({'status': result[2], 'timeout': result[3], 'requests': wire, 'fixture_errors': fixture_errors, 'merged_stream': merged, 'stdout_closed': name == 'intrinsic-closed-stdout'}, indent=2))
        expected_status = -signal.SIGPIPE if name == 'intrinsic-closed-stdout' else 1 if merged else -signal.SIGINT
        valid = outputs[0] == outputs[1] and requests[0] == requests[1] and not any(errors) and all(out[2] == expected_status and not out[3] for out in outputs)
        if name != 'intrinsic-closed-stdout' and not merged:
            valid = valid and all(len(out[0]) == (0 if rows == 1 else 4096) and out[1] == b'' for out in outputs)
        if merged:
            prefix = (b'CONFIG GET databases fails: NOPERM deliberate, use default value 16 instead\n' if denied else b'') + b'ERROR: ERR stop\n'
            valid = valid and all(out[0].startswith(prefix) and out[1] == b'' for out in outputs)
        if name == 'intrinsic-closed-stdout':
            valid = valid and all(out[1] == b'' for out in outputs)
        results.append({'case': name, 'passed': valid})
        print(('PASS ' if valid else 'FAIL ') + name, flush=True)
    (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results}, indent=2) + '\n')
    return int(any(not case['passed'] for case in results))


if __name__ == '__main__':
    raise SystemExit(main())
