#!/usr/bin/env python3
"""Finite SCAN cursor/interval/SIGINT byte regressions from pinned scanMode.

The SIGINT fixture waits for the owned child to enter its interval sleep after
sending a complete first reply. Control events are retained with timestamps;
stdout, stderr, status and full RESP request sequence remain byte exact.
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
import time


def load(name, filename):
    spec = importlib.util.spec_from_file_location(name, pathlib.Path(__file__).with_name(filename))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


diff = load('differential', 'differential.py')
mode = load('modes_fixture', 'mode-fixtures.py')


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
    cases = [('cursor-prefix', b'12tail', b'12', None), ('cursor-space-sign', b'  +12tail', b'12', None), ('cursor-negative', b'-1tail', b'18446744073709551615', None), ('cursor-overflow', b'18446744073709551616', b'18446744073709551615', None), ('interval-wrap32', b'7', b'7', '4294.967296'), ('sigint-in-interval', b'7', b'7', '0.5')]
    results = []
    for name, cursor, expected_cursor, interval in cases:
        directory = root / name
        directory.mkdir(exist_ok=True)
        outputs, wires, valid_controls = [], [], []
        for role in ('reference', 'candidate'):
            replied = threading.Event()
            events = []
            def respond(command):
                if command[0] != b'SCAN':
                    raise ValueError(repr(command))
                if command[1] == b'0':
                    events.append({'event': 'first-page-ready', 'time_ns': time.monotonic_ns()})
                    replied.set()
                    return mode.page(cursor, [b'x'])
                return mode.page(b'0', [b'last'])
            fixture = diff.Fixture(respond, idle_timeout=2)
            argv = [binaries[role]['snapshot'], '-p', str(fixture.port), '--scan']
            if interval is not None:
                argv += ['-i', interval]
            proc = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=diff.ENV)
            control_valid = True
            if name == 'sigint-in-interval':
                control_valid = False
                end = time.monotonic() + 2
                while proc.poll() is None and time.monotonic() < end:
                    if replied.is_set():
                        try:
                            wait = pathlib.Path(f'/proc/{proc.pid}/wchan').read_text().strip()
                        except OSError:
                            wait = ''
                        if 'nanosleep' in wait:
                            events.append({'event': 'owned-child-in-interval-sleep', 'wchan': wait, 'time_ns': time.monotonic_ns()})
                            proc.send_signal(signal.SIGINT)
                            events.append({'event': 'SIGINT-sent', 'time_ns': time.monotonic_ns()})
                            control_valid = True
                            break
                    time.sleep(0.001)
            expired = False
            try:
                out, err = proc.communicate(timeout=3)
            except subprocess.TimeoutExpired:
                expired = True
                proc.kill()
                out, err = proc.communicate()
            finally:
                fixture.close()
            output = (out, err, proc.returncode, expired)
            expected_wire = [[b'SCAN', b'0', b'COUNT', b'10']]
            if name != 'sigint-in-interval':
                expected_wire.append([b'SCAN', expected_cursor, b'COUNT', b'10'])
            wire = [[bytes.fromhex(arg) for arg in command] for command in fixture.commands]
            valid_controls.append(control_valid and wire == expected_wire and not fixture.errors)
            outputs.append(output)
            wires.append(fixture.commands)
            (directory / (role + '.stdout')).write_bytes(out)
            (directory / (role + '.stderr')).write_bytes(err)
            (directory / (role + '.json')).write_text(json.dumps({'status': proc.returncode, 'timeout': expired, 'requests': fixture.commands, 'fixture_errors': fixture.errors, 'control_valid': control_valid, 'events': events}, indent=2))
        expected = (b'x\n' if name == 'sigint-in-interval' else b'x\nlast\n', b'', 0, False)
        passed = all(valid_controls) and all(output == expected for output in outputs) and wires[0] == wires[1]
        results.append({'case': name, 'passed': passed})
        print(('PASS ' if passed else 'FAIL ') + name, flush=True)
    (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results}, indent=2) + '\n')
    return int(any(not case['passed'] for case in results))


if __name__ == '__main__':
    raise SystemExit(main())
