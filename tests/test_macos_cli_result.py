"""Offline Mac original-suite guard regressions, no CLI/native probe execution."""
import importlib.util
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location('macos_cli_checker', ROOT/'tools/check-macos-cli-result.py')
checker = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(checker)
FACTS = json.loads((ROOT/'data/oracles/macos-cli-case-names.json').read_text())
PIN = FACTS['upstream_pin']
PROJECT = 'a'*40
CLI = 'b'*64
SERVER = 'c'*64


def recorded_shape():
    names = FACTS['core_test_names']
    positions = {r['after_core_occurrence'] for r in FACTS['darwin_cleanup']['occurrences']}
    lines = [b'[ready]: owned synthetic unit fixture\n']
    for index, name in enumerate(names, 1):
        lines.append(b'[ok]: '+name.encode()+b' (0 ms)\n')
        if index in positions:
            lines.append(f'[ok]: Check for memory leaks (pid {1000+index}) (0 ms)\n'.encode())
    metadata = dict(source_commit=PROJECT, upstream_pin=PIN,
                    production_base_commit='3b7072cdf0ea68c8cb734e228b767e3008daed78',
                    target='aarch64-apple-darwin', native_machine='arm64', features=[], tracked_clean=True,
                    runtime=dict(system='Darwin', machine='arm64'), tcl='/usr/bin/tclsh8.5', tcl_version='8.5.9',
                    source_changed_paths=['.github/workflows/ci.yml', 'tasks/protocol-report.md'],
                    tool_sha256=checker.ORIGINAL_TOOLS.copy())
    result = dict(source_commit=PIN, suite='integration/redis-cli',
                  command=[metadata['tcl'], 'tests/test_helper.tcl', '--single', 'integration/redis-cli',
                           '--clients', '1', '--dont-clean', '--timeout', '300', '--baseport', '22111'],
                  binaries={'redis-cli': {'sha256': CLI}, 'redis-server': {'sha256': SERVER}},
                  timeout_seconds=300.0, status=0, timed_out=False, assertions_modified=False,
                  partial_selection=False, only=[], tls=False, tcl_tls_version=None, tls_assets_source=None,
                  harness_blockers=[], original_ok_count=101, original_error_count=0,
                  original_exception_count=0, original_skip_count=0)
    return result, b''.join(lines), b'', metadata


class MacOriginalResultTests(unittest.TestCase):
    def check(self, value=None, **overrides):
        result, out, err, metadata = value or recorded_shape()
        args = dict(cli_sha256=CLI, server_sha256=SERVER, project_commit=PROJECT,
                    target='aarch64-apple-darwin')
        args.update(overrides)
        return checker.validate_result(result, out, err, metadata, **args)

    def reject(self, value, **overrides):
        with self.assertRaises(checker.InvalidResult):
            self.check(value, **overrides)

    def test_source_derived_101_split_replaces_the_old_91_rejection(self):
        value = recorded_shape()
        self.assertNotEqual(value[0]['original_ok_count'], 91)  # Original gate RED.
        report = self.check(value)
        self.assertEqual(report['raw_marker_counts']['ok'], 101)
        self.assertEqual(report['core_count'], 91)
        self.assertEqual(report['darwin_cleanup_count'], 10)
        self.assertEqual(report['classification'], 'macos-complete')

    def test_missing_duplicate_or_wrong_core_still_rejected_at_101_total(self):
        result, out, err, metadata = recorded_shape()
        first = b'[ok]: '+FACTS['core_test_names'][0].encode()+b' (0 ms)\n'
        second = b'[ok]: '+FACTS['core_test_names'][1].encode()+b' (0 ms)\n'
        for replacement in [second, b'[ok]: wrong CLI name (0 ms)\n',
                            b'[ok]: Check for memory leaks (pid 9999) (0 ms)\n']:
            changed = out.replace(first, replacement, 1)
            self.assertEqual(changed.count(b'[ok]:'), 101)
            self.reject((result, changed, err, metadata))

    def test_helper_count_format_and_positions_are_independent_guards(self):
        result, out, err, metadata = recorded_shape()
        helper = b'[ok]: Check for memory leaks (pid 1062) (0 ms)\n'
        self.assertIn(helper, out)
        for changed in [out+helper, out.replace(helper, b'', 1),
                        out.replace(helper, b'[ok]: Check for memory leaks (pid 0) (0 ms)\n', 1),
                        helper+out.replace(helper, b'', 1)]:
            self.reject((result, changed, err, metadata))
        # PID values are opaque run data, not cross-run or uniqueness constants.
        changed = out.replace(b'(pid 1062)', b'(pid 9999)')
        self.assertEqual(self.check((result, changed, err, metadata))['darwin_cleanup_count'], 10)

    def test_false_and_mistyped_result_flags_are_not_truthy_acceptance(self):
        for field, bad in [('assertions_modified', True), ('partial_selection', True),
                           ('timed_out', True), ('tls', True), ('status', False),
                           ('status', 1), ('original_ok_count', True), ('only', ['selector']),
                           ('harness_blockers', ['blocker']), ('original_skip_count', 1),
                           ('original_error_count', 1), ('original_exception_count', 1)]:
            value = list(recorded_shape());value[0][field] = bad
            self.reject(tuple(value))

    def test_no_ignore_filter_or_raw_log_count_rewrite(self):
        result, out, err, metadata = recorded_shape()
        for extra in [b'[ignore]: leaks tag denied\n', b'[skip]: skipped\n',
                      b'[err]: failed\n', b'[exception]: error\n']:
            self.reject((result, out+extra, err, metadata))
        value = list(recorded_shape());value[0]['original_ok_count'] = 100
        self.reject(tuple(value))
        self.reject((result, out.replace(b' (0 ms)\n', b' (0 ms)\r\n', 1), err, metadata))

    def test_wrong_native_metadata_source_tools_and_binary_bindings_fail(self):
        for field, bad in [('source_commit', 'd'*40), ('upstream_pin', 'd'*40),
                           ('tracked_clean', False), ('tracked_clean', 1),
                           ('features', ['tls']), ('native_machine', 'x86_64'),
                           ('target', 'x86_64-apple-darwin'), ('source_changed_paths', ['src/main.rs']),
                           ('tcl_version', '8.6.14')]:
            value = list(recorded_shape());value[3][field] = bad
            self.reject(tuple(value))
        value = list(recorded_shape());value[3]['tool_sha256']['tools/run-upstream-tests.py'] = 'd'*64
        self.reject(tuple(value))
        self.reject(recorded_shape(), cli_sha256='d'*64)
        self.reject(recorded_shape(), server_sha256='d'*64)
        for edit in ['pin', 'suite', 'command']:
            value = list(recorded_shape())
            if edit == 'pin':value[0]['source_commit'] = 'd'*40
            if edit == 'suite':value[0]['suite'] = 'unit/cluster/cli'
            if edit == 'command':value[0]['command'] += ['--only', 'selector']
            self.reject(tuple(value))

    def test_linux_91_is_core_only_and_not_macos_acceptance(self):
        result, out, err, metadata = recorded_shape()
        core_only = b'\n'.join(line for line in out.split(b'\n') if b'Check for memory leaks' not in line)
        inventory = checker.analyze_log(core_only)
        self.assertEqual(inventory['classification'], 'core-only-no-darwin-cleanups')
        self.assertEqual(inventory['raw_marker_counts']['ok'], 91)
        result['original_ok_count'] = 91
        self.reject((result, core_only, err, metadata))

    def test_current_checker_bindings_required_for_new_workflow_only(self):
        value = list(recorded_shape())
        self.reject(tuple(value), require_checker_bindings=True)
        value[3]['tool_sha256'].update({
            'tools/check-macos-cli-result.py': checker.digest((ROOT/'tools/check-macos-cli-result.py').read_bytes()),
            'data/oracles/macos-cli-case-names.json': checker.FACTS_SHA,
        })
        self.assertEqual(self.check(tuple(value), require_checker_bindings=True)['classification'], 'macos-complete')
        value[3]['tool_sha256']['data/oracles/macos-cli-case-names.json'] = 'd'*64
        self.reject(tuple(value), require_checker_bindings=True)

    def test_nonempty_stderr_and_wrong_runtime_rejected(self):
        result, out, _, metadata = recorded_shape()
        self.reject((result, out, b'unexpected diagnostic\n', metadata))
        metadata['runtime']['system'] = 'Linux'
        self.reject((result, out, b'', metadata))

    def test_facts_are_pinned_public_static_names(self):
        facts = checker.load_facts()
        self.assertEqual(len(facts['core_test_names']), 91)
        self.assertEqual(facts['provenance']['run_id'], 48991478456)
        self.assertEqual(facts['provenance']['reference_cli_sha256'],
                         '3dad1830e7ba210e3578784fd0a0354d611e83b3497ce5e32fc8f0c9178683ad')
        self.assertTrue(all('(pid ' not in name and '\x00' not in name for name in facts['core_test_names']))


if __name__ == '__main__':
    unittest.main()
