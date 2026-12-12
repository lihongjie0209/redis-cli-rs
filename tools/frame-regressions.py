#!/usr/bin/env python3
"""Finite raw RESP frame differential with graceful half-close and deadlines.

Pinned hiredis/redis-cli behavior is the oracle. Malformed frames must terminate
normally (0 or1), never crash or time out. Large length declarations carry no
large payload allocation in the fixture. Outputs are never normalized.
"""
import argparse
import hashlib
import importlib.util
import json
import pathlib

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)

FRAMES = {
    'unknown-type': b'?bad\r\n', 'integer-text': b':hello\r\n',
    'integer-overflow': b':9223372036854775808\r\n',
    'integer-underflow': b':-9223372036854775809\r\n',
    'integer-leading-zero': b':01\r\n', 'integer-plus': b':+1\r\n',
    'integer-min': b':-9223372036854775808\r\n', 'integer-max': b':9223372036854775807\r\n',
    'bulk-negative': b'$-2\r\n', 'bulk-text': b'$abc\r\n',
    'bulk-over-private-cap-eof': b'$536870913\r\n',
    'bulk-trailer': b'$3\r\nabcXX', 'bulk-partial-eof': b'$5\r\nab',
    'bulk-leading-zero': b'$03\r\nabc\r\n',
    'array-negative': b'*-2\r\n', 'array-text': b'*bad\r\n',
    'array-max-plus-one': b'*4294967296\r\n', 'array-partial-eof': b'*2\r\n:1\r\n',
    'boolean-invalid': b'#x\r\n', 'boolean-long': b'#true\r\n',
    'nil-long': b'_x\r\n', 'double-text': b',abc\r\n',
    'double-hex': b',0x1.8p+1\r\n', 'double-overflow': b',1e9999\r\n',
    'double-nan': b',nan\r\n', 'double-infinity': b',inf\r\n',
    'double-long': b',' + b'1' * 400 + b'\r\n',
    'verbatim-short': b'=3\r\nabc\r\n', 'verbatim-format': b'=9\r\nxxx:hello\r\n',
    'map-partial-eof': b'%1\r\n+k\r\n',
    'simple-embedded-lf': b'+a\nb\r\n', 'error-embedded-lf': b'-ERR a\nb\r\n',
    'simple-embedded-cr': b'+a\rb\r\n', 'error-embedded-cr': b'-ERR a\rb\r\n',
    'simple-nul': b'+a\x00b\r\n', 'error-nul': b'-ERR a\x00b\r\n',
    'bignum-empty': b'(\r\n', 'bignum-minus': b'(-\r\n', 'bignum-invalid': b'(+123\r\n',
    'map-null': b'%-1\r\n', 'set-null': b'~-1\r\n', 'push-empty-eof': b'>0\r\n',
    'double-mixed-inf': b',INF\r\n', 'double-negative-nan': b',-NaN\r\n',
    'bloberror-unsupported': b'!5\r\nERR x\r\n',
    'simple-lf-only-eof': b'+OK\n',
    'nested-129': b'*1\r\n' * 129 + b':1\r\n',
    'nested-512': b'*1\r\n' * 512 + b':1\r\n',
}

for byte in (0, 7, 8, 9, 10, 13, 31, 34, 39, 92, 127, 255):
    FRAMES[f'unknown-byte-{byte:02x}'] = bytes([byte]) + b'bad\r\n'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=pathlib.Path, required=True)
    parser.add_argument('--candidate', type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('artifacts/frame-regressions'))
    parser.add_argument('--timeout', type=float, default=3)
    parser.add_argument('--filter', default='')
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
    for name, frame in FRAMES.items():
        if args.filter not in name:
            continue
        directory = root / name
        directory.mkdir(exist_ok=True)
        (directory / 'reply.resp').write_bytes(frame)
        outputs = []
        for role in ('reference', 'candidate'):
            fixture = diff.Fixture(frame, close_after_reply=True)
            try:
                result = diff.run(binaries[role]['snapshot'], ['-p', str(fixture.port), 'TEST'], b'', args.timeout)
            finally:
                fixture.close()
            if fixture.errors:
                raise RuntimeError(fixture.errors)
            outputs.append(result)
            (directory / (role + '.stdout')).write_bytes(result[0])
            (directory / (role + '.stderr')).write_bytes(result[1])
            (directory / (role + '.json')).write_text(json.dumps({'status': result[2], 'timeout': result[3], 'requests': fixture.commands}, indent=2))
        passed = outputs[0] == outputs[1] and all(result[2] in (0, 1) and not result[3] for result in outputs)
        results.append({'case': name, 'passed': passed, 'reference_status': outputs[0][2], 'candidate_status': outputs[1][2]})
        print(('PASS ' if passed else 'FAIL ') + name, flush=True)
    (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results}, indent=2) + '\n')
    return int(any(not case['passed'] for case in results))


if __name__ == '__main__':
    raise SystemExit(main())
