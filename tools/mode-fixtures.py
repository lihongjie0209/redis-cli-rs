#!/usr/bin/env python3
"""Controlled scan/pipe byte tests. Upstream redis-cli.c scanMode/pipeMode.

Pipe marker payload is intentionally random in upstream. We retain it exactly,
validate its length/echo semantics separately, and compare output bytes/status;
we do not claim marker request bytes are deterministic or equal between clients.
"""
import argparse
import importlib.util
import json
import pathlib

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)


def bulk(value):
    return b'$%d\r\n' % len(value) + value + b'\r\n'


def page(cursor, keys):
    return b'*2\r\n' + bulk(cursor) + b'*%d\r\n' % len(keys) + b''.join(bulk(key) for key in keys)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', required=True)
    parser.add_argument('--candidate', required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('artifacts/mode-fixtures'))
    parser.add_argument('--timeout', type=float, default=3)
    args = parser.parse_args()
    header = b'All data transferred. Waiting for the last reply...\nLast reply received from server.\n'
    cases = [
        ('scan-pages-binary', ['--scan', '--pattern', 'a*', '--count', '2'], b'', None, (b'a\nbin\n\xff\n', b'', 0, False)),
        ('scan-error', ['--scan'], b'', b'-ERR deliberate\r\n', (b'', b'SCAN error: ERR deliberate\n', 1, False)),
        ('scan-nonarray', ['--scan'], b'', b'+OK\r\n', (b'', b'Non ARRAY response from SCAN!\n', 1, False)),
        ('scan-short-array', ['--scan'], b'', b'*1\r\n$1\r\n0\r\n', (b'', b'Invalid element count from SCAN!\n', 1, False)),
        ('pipe-empty', ['--pipe'], b'', None, (header + b'errors: 0, replies: 0\n', b'', 0, False)),
        ('pipe-success', ['--pipe'], b'*1\r\n$4\r\nPING\r\n', None, (header + b'errors: 0, replies: 1\n', b'', 0, False)),
        ('pipe-error', ['--pipe'], b'*1\r\n$4\r\nTEST\r\n', None, (header + b'errors: 1, replies: 1\n', b'ERR deliberate\n', 1, False)),
    ]
    results = []
    for name, argv, data, reply, expected in cases:
        directory = args.artifacts / name
        directory.mkdir(parents=True, exist_ok=True)
        outputs = []
        invariants = []
        for label, binary in [('reference', args.reference), ('candidate', args.candidate)]:
            def respond(command):
                if command[0] == b'SCAN':
                    if reply is not None:
                        return reply
                    if command[1] == b'0':
                        return page(b'7', [b'a', b'bin\x00tail'])
                    return page(b'0', [b'\xff'])
                if command[0] == b'ECHO':
                    return bulk(command[1])
                return b'+PONG\r\n' if command[0] == b'PING' else b'-ERR deliberate\r\n'
            fixture = diff.Fixture(respond)
            try:
                result = diff.run(binary, ['-p', str(fixture.port), *argv], data, args.timeout)
            finally:
                fixture.close()
            commands = [[bytes.fromhex(a) for a in command] for command in fixture.commands]
            if name.startswith('pipe-'):
                invariant = bool(commands) and commands[-1][0] == b'ECHO' and len(commands[-1]) == 2 and len(commands[-1][1]) == 20
                invariant = invariant and len(commands) == (1 if name == 'pipe-empty' else 2)
            elif name == 'scan-pages-binary':
                invariant = commands == [[b'SCAN', cursor, b'MATCH', b'a*', b'COUNT', b'2'] for cursor in (b'0', b'7')]
            else:
                invariant = commands == [[b'SCAN', b'0', b'COUNT', b'10']]
            invariants.append(invariant and not fixture.errors)
            outputs.append(result)
            (directory / (label + '.stdout')).write_bytes(result[0])
            (directory / (label + '.stderr')).write_bytes(result[1])
            (directory / (label + '.json')).write_text(json.dumps({'status': result[2], 'timeout': result[3], 'requests': fixture.commands, 'semantic_request_check': invariant, 'fixture_errors': fixture.errors}, indent=2))
        passed = all(invariants) and all(result == expected for result in outputs)
        results.append({'case': name, 'passed': passed})
        print(('PASS ' if passed else 'FAIL ') + name, flush=True)
    (args.artifacts / 'summary.json').write_text(json.dumps(results, indent=2) + '\n')
    return int(any(not item['passed'] for item in results))


if __name__ == '__main__':
    raise SystemExit(main())
