#!/usr/bin/env python3
"""Validate a recorded original Mac CLI suite, without executing native code.

Keeps all 101 raw OK records: 91 frozen C-derived CLI names and 10 guarded
Darwin server-cleanup records. This checks supplied workflow metadata; actual
native OS/compiler identity is established by the workflow, never this host.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
FACTS_PATH = ROOT/'data/oracles/macos-cli-case-names.json'
FACTS_SHA = '4f093fece84577b2d88ac55efc48907190615f50da7d6de49293aee1bb56f058'
PIN = '666220065b7cd5073fde6d176dbd278b510c263c'
BASE = '3b7072cdf0ea68c8cb734e228b767e3008daed78'
ORIGINAL_TOOLS = {
    'tools/build-reference.py': 'a329d3bf96bb68a7245cf7e0d71a093980f4246d492b3f60fd78ce43d207ffa0',
    'tools/run-upstream-tests.py': 'aa874ebd923d60ee97317cd2e9bb40c88429967252a2ebc15c325c6fe5fc14fe',
    'tools/platform-smoke.py': '6afb1e132b4e63c683b40e8316d5329b593ed42fa7833c8a3ef44b5140e83f60',
}
TARGETS = {'aarch64-apple-darwin': 'arm64', 'x86_64-apple-darwin': 'x86_64'}
ALLOWED_CHANGES = {'.github/workflows/ci.yml', 'tasks/protocol-report.md',
                   'tools/check-macos-cli-result.py', 'tests/test_macos_cli_result.py',
                   'data/oracles/macos-cli-case-names.json', 'data/oracles/macos-cli-case-names.README.md'}
MARKERS = {'ok': b'[ok]:', 'error': b'[err]:', 'exception': b'[exception]:',
           'skip': b'[skip]:', 'ignore': b'[ignore]:'}
OK_LINE = re.compile(rb'\[ok\]: (.+) \(([0-9]+) ms\)')
LEAK_NAME = re.compile(r'Check for memory leaks \(pid ([1-9][0-9]*)\)')


class InvalidResult(ValueError):
    pass


def require(condition, reason):
    if not condition:
        raise InvalidResult(reason)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def load_facts(path=FACTS_PATH):
    raw = Path(path).read_bytes()
    require(digest(raw) == FACTS_SHA, 'frozen public name facts SHA mismatch')
    facts = json.loads(raw)
    require(type(facts.get('schema_version')) is int and facts['schema_version'] == 1,
            'wrong facts schema')
    require(facts['upstream_pin'] == PIN and facts['suite'] == 'integration/redis-cli',
            'wrong facts source')
    require(len(facts['core_test_names']) == 91 and all(type(name) is str for name in facts['core_test_names']),
            'wrong frozen core facts')
    require(len(facts['darwin_cleanup']['occurrences']) == 10, 'wrong cleanup facts')
    return facts


def analyze_log(raw, facts=None):
    facts = load_facts() if facts is None else facts
    require(type(raw) is bytes, 'stdout must be raw bytes')
    counts = dict.fromkeys(MARKERS, 0)
    records, cores, cleanups = [], [], []
    # Parse the pinned test_helper.tcl:507-509 record grammar. Do not strip ANSI,
    # CR, names, duplicates, PIDs, or rewrite any raw stream or record count.
    for line_number, line in enumerate(raw.split(b'\n'), 1):
        for name, prefix in MARKERS.items():
            if line.startswith(prefix):
                counts[name] += 1
        if line.startswith(b'[ok]'):
            match = OK_LINE.fullmatch(line)
            require(match is not None, 'malformed raw OK record')
            try:
                name = match[1].decode('utf-8', errors='strict')
            except UnicodeDecodeError as error:
                raise InvalidResult('invalid OK name encoding') from error
            record = dict(line=line_number, name=name, elapsed_ms=int(match[2]), raw_line_hex=line.hex())
            leak = LEAK_NAME.fullmatch(name)
            if leak is None:
                cores.append(name)
                record['kind'] = 'core'
            else:
                record.update(kind='darwin-cleanup', pid_text=leak[1], after_core_occurrence=len(cores))
                cleanups.append(record)
            records.append(record)
    expected_positions = [row['after_core_occurrence'] for row in facts['darwin_cleanup']['occurrences']]
    core_equal = cores == facts['core_test_names']
    positions_equal = [row['after_core_occurrence'] for row in cleanups] == expected_positions
    quiet_markers = all(counts[name] == 0 for name in ['error', 'exception', 'skip', 'ignore'])
    complete = counts['ok'] == 101 and core_equal and len(cleanups) == 10 and positions_equal and quiet_markers
    core_only = counts['ok'] == 91 and core_equal and not cleanups and quiet_markers
    return dict(classification='macos-complete' if complete else
                'core-only-no-darwin-cleanups' if core_only else 'incomplete-or-unexpected',
                raw_marker_counts=counts, core_count=len(cores), darwin_cleanup_count=len(cleanups),
                core_sequence_exact=core_equal, cleanup_positions_exact=positions_equal, records=records)


def validate_result(result, stdout, stderr, metadata, *, cli_sha256, server_sha256,
                    project_commit, target, require_checker_bindings=False, facts=None):
    facts = load_facts() if facts is None else facts
    inventory = analyze_log(stdout, facts)
    require(type(result) is dict and type(metadata) is dict, 'result/metadata must be objects')
    for value, size, label in [(cli_sha256, 64, 'CLI'), (server_sha256, 64, 'server'),
                               (project_commit, 40, 'project')]:
        require(type(value) is str and re.fullmatch('[0-9a-f]{'+str(size)+'}', value) is not None,
                label+' expected pin malformed')
    require(target in TARGETS, 'not a supported Mac target')
    machine = TARGETS[target]
    require(metadata.get('source_commit') == project_commit, 'workflow project source mismatch')
    require(metadata.get('upstream_pin') == PIN and metadata.get('production_base_commit') == BASE,
            'workflow upstream/base mismatch')
    require(metadata.get('target') == target and metadata.get('native_machine') == machine,
            'workflow native target/machine mismatch')
    changed = metadata.get('source_changed_paths')
    require(type(changed) is list and all(type(name) is str for name in changed) and
            set(changed) <= ALLOWED_CHANGES, 'workflow changed unapproved paths')
    require(metadata.get('features') == [] and metadata.get('tracked_clean') is True,
            'workflow profile or clean-checkout assertion invalid')
    runtime = metadata.get('runtime')
    require(type(runtime) is dict and runtime.get('system') == 'Darwin' and runtime.get('machine') == machine,
            'workflow declared native runtime mismatch')
    tools = metadata.get('tool_sha256')
    require(type(tools) is dict and all(tools.get(name) == value for name, value in ORIGINAL_TOOLS.items()),
            'original diagnostic tool pins mismatch')
    bindings = {'tools/check-macos-cli-result.py': digest(Path(__file__).read_bytes()),
                'data/oracles/macos-cli-case-names.json': FACTS_SHA}
    if require_checker_bindings or any(name in tools for name in bindings):
        require(all(tools.get(name) == value for name, value in bindings.items()), 'current checker/facts bindings missing or wrong')
    tcl = metadata.get('tcl')
    require(type(tcl) is str and tcl.startswith('/') and Path(tcl).name in
            ['tclsh9.0', 'tclsh8.7', 'tclsh8.6', 'tclsh8.5'], 'workflow Tcl selection invalid')
    version = metadata.get('tcl_version')
    require(type(version) is str and re.fullmatch(r'[0-9]+(?:\.[0-9]+)+', version) is not None and
            version.startswith(Path(tcl).name.removeprefix('tclsh')+'.'), 'workflow Tcl capability/version mismatch')
    expected_command = [tcl, 'tests/test_helper.tcl', '--single', 'integration/redis-cli',
                        '--clients', '1', '--dont-clean', '--timeout', '300', '--baseport', '22111']
    require(result.get('source_commit') == PIN and result.get('suite') == 'integration/redis-cli',
            'original Tcl source/suite mismatch')
    require(result.get('command') == expected_command, 'original Tcl command/selector changed')
    require(type(result.get('timeout_seconds')) in (int, float) and result['timeout_seconds'] == 300,
            'original deadline changed')
    require(type(result.get('status')) is int and result['status'] == 0, 'original process status unhealthy')
    for field in ['timed_out', 'assertions_modified', 'partial_selection', 'tls']:
        require(result.get(field) is False, field+' must be typed false')
    require(result.get('only') == [] and result.get('harness_blockers') == [], 'selectors or harness blocker present')
    require(result.get('tcl_tls_version') is None and result.get('tls_assets_source') is None, 'unexpected TLS metadata')
    require(type(stderr) is bytes and stderr == b'', 'original Tcl stderr differs from healthy source')
    binaries = result.get('binaries')
    require(type(binaries) is dict and set(binaries) == {'redis-cli', 'redis-server'}, 'binary identities missing/extra')
    for name, expected in [('redis-cli', cli_sha256), ('redis-server', server_sha256)]:
        value = binaries.get(name)
        require(type(value) is dict and value.get('sha256') == expected, 'original '+name+' binary pin mismatch')
    mapping = {'original_ok_count': 'ok', 'original_error_count': 'error',
               'original_exception_count': 'exception', 'original_skip_count': 'skip'}
    for field, marker in mapping.items():
        require(type(result.get(field)) is int and result[field] == inventory['raw_marker_counts'][marker],
                field+' differs from raw marker count')
    require(inventory['classification'] == 'macos-complete',
            'need exact ordered91 core plus ten source-guarded cleanup records, no ignored/skipped/errors')
    return inventory


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ['result', 'stdout', 'stderr', 'metadata', 'output']:
        p.add_argument('--'+name, type=Path, required=True)
    for name in ['cli-sha256', 'server-sha256', 'project-commit']:
        p.add_argument('--'+name, required=True)
    p.add_argument('--target', choices=list(TARGETS), required=True)
    p.add_argument('--facts', type=Path, default=FACTS_PATH)
    p.add_argument('--require-checker-bindings', action='store_true')
    a = p.parse_args()
    report = dict(accepted=False, classification='invalid-macos-original',
                  scope='Offline original-result validation; runtime Mac identity remains the native workflow guard')
    try:
        facts = load_facts(a.facts)
        raw, err = a.stdout.read_bytes(), a.stderr.read_bytes()
        report['inventory'] = analyze_log(raw, facts)
        result, metadata = json.loads(a.result.read_bytes()), json.loads(a.metadata.read_bytes())
        checked = validate_result(result, raw, err, metadata, cli_sha256=a.cli_sha256,
                                  server_sha256=a.server_sha256, project_commit=a.project_commit,
                                  target=a.target, require_checker_bindings=a.require_checker_bindings, facts=facts)
        report.update(accepted=True, classification=checked['classification'])
    except (InvalidResult, OSError, ValueError, TypeError, KeyError) as error:
        report['reason'] = type(error).__name__+': '+str(error)
    report.update(facts_sha256=FACTS_SHA, checker_sha256=digest(Path(__file__).read_bytes()))
    for name in ['result', 'stdout', 'stderr', 'metadata']:
        path = getattr(a, name)
        if path.is_file():
            report[name+'_sha256'] = digest(path.read_bytes())
    a.output.parent.mkdir(parents=True, exist_ok=True)
    with a.output.open('x') as stream:
        stream.write(json.dumps(report, indent=2)+'\n')
    print(json.dumps({key: report[key] for key in ['accepted', 'classification']}))
    return int(not report['accepted'])


if __name__ == '__main__':
    raise SystemExit(main())
