#!/usr/bin/env python3
"""Argument-only exact diagnostics and early help/version effects.

Appending --help avoids network/timing behavior while exercising original option
parse order. Cases are partial parser coverage, not acceptance of runtime modes.
"""
import argparse
import hashlib
import importlib.util
import json
import pathlib

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)


def cases():
    result = [('help', ['--help']), ('version', ['--version'])]
    for index, value in enumerate(['', ' ', '+', '-0', '0', '0x1.8p+1', '1e-3', '1.0junk', 'inf', '+inf', 'nan', '-1', '\v2']):
        result.append((f'timeout-{index:02}', ['-t', value, '--help']))
    for index, value in enumerate(['yes', 'no', 'YES', 'No', '', 'other']):
        result.append((f'push-value-{index:02}', ['--show-pushes', value, '--help']))
    for index, value in enumerate(['', '50,,99', ',50', '50,', 'nan', 'inf', '-1', '101', '0,100', '0x1p+5', ' 50', '50 ', '50,50', '50,99.9']):
        result.append((f'percentiles-{index:02}', ['--latency-percentiles', value, '--help']))
    for index, value in enumerate(['0', '-1', '65535', '65536', '2147483648', '4294967296', 'junk']):
        result.append((f'port-{index:02}', ['-p', value, '--help']))
    for index, value in enumerate(['"a"', '"unterminated', '"a" "b"', '"\\x00"']):
        result.append((f'quoted-pattern-{index:02}', ['--quoted-pattern', value, '--help']))
    for flag, value in [('--tls', None), ('--insecure', None), ('--no-verify-hostname', None), ('--sni', 'localhost'), ('--cacert', 'missing'), ('--cacertdir', 'missing'), ('--cert', 'missing'), ('--key', 'missing'), ('--tls-ciphers', 'DEFAULT'), ('--tls-ciphersuites', 'TLS_AES_128_GCM_SHA256'), ('--tls-expected-peer-name', 'localhost')]:
        result.append(('tls-switch-' + flag[2:], [flag, *([] if value is None else [value]), '--help']))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=pathlib.Path, required=True)
    parser.add_argument('--candidate', type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('artifacts/argument-regressions'))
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
    for name, argv in cases():
        directory = root / name
        directory.mkdir(exist_ok=True)
        (directory / 'argv.json').write_text(json.dumps(argv))
        outputs = []
        for role in ('reference', 'candidate'):
            result = diff.run(binaries[role]['snapshot'], argv, b'', args.timeout)
            outputs.append(result)
            (directory / (role + '.stdout')).write_bytes(result[0])
            (directory / (role + '.stderr')).write_bytes(result[1])
            (directory / (role + '.json')).write_text(json.dumps({'status': result[2], 'timeout': result[3]}))
        passed = outputs[0] == outputs[1] and all(out[2] in (0, 1) and not out[3] for out in outputs)
        results.append({'case': name, 'passed': passed})
        print(('PASS ' if passed else 'FAIL ') + name, flush=True)
    (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results}, indent=2) + '\n')
    return int(any(not item['passed'] for item in results))


if __name__ == '__main__':
    raise SystemExit(main())
