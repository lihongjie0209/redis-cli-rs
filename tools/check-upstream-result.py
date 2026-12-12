#!/usr/bin/env python3
"""Require a complete, successful unchanged upstream run with an explicit count."""
import argparse
import json
from pathlib import Path


def validate(result, expected):
    failures = []
    if type(expected) is not int or expected <= 0:
        raise ValueError('expected count must be positive')
    for field, value in (('status', 0), ('timed_out', False),
                         ('assertions_modified', False), ('partial_selection', False),
                         ('original_ok_count', expected), ('original_error_count', 0),
                         ('original_exception_count', 0), ('original_skip_count', 0)):
        actual = result.get(field)
        if type(actual) is not type(value) or actual != value:
            failures.append(f'{field}: expected {value!r}, got {actual!r}')
    if result.get('only') != []:
        failures.append('selected upstream subsets are not complete runs')
    if result.get('harness_blockers') != []:
        failures.append('missing or nonempty harness blocker list')
    if result.get('tls') and result.get('suite') == 'unit/cluster/cli':
        failures.append('the pinned cluster suite ignores TLS and proves no assertions')
    return failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, help='fresh artifact root containing exactly one run/result.json')
    parser.add_argument('--expected', required=True, type=int)
    args = parser.parse_args()
    reports = list(args.directory.glob('run-*/result.json'))
    if len(reports) != 1:
        parser.exit(1, f'expected exactly one result, found {len(reports)}\n')
    try:
        result = json.loads(reports[0].read_bytes())
        failures = validate(result, args.expected)
    except (OSError, ValueError, TypeError, AttributeError) as error:
        parser.exit(1, f'invalid upstream result: {error}\n')
    if failures:
        parser.exit(1, '\n'.join(failures) + '\n')
    print(f'{reports[0]}: {args.expected} complete unchanged assertions passed')


if __name__ == '__main__':
    main()
