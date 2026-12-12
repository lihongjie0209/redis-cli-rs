"""Harness classification regressions; no candidate production implementation tests."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location('connection_audit', Path(__file__).resolve().parents[1] / 'tools/connection-audit.py')
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class ClassificationTests(unittest.TestCase):
    def record(self, **changes):
        result = dict(status=1, timeout=False, stdout_hex='', stderr_hex='ff', wire_hex='', commands_hex=[])
        result.update(changes)
        return result

    def test_undefined_cases_are_opt_in_and_use_owned_unix_peer(self):
        self.assertEqual(len(audit.cases()), 18)
        cases = [row for row in audit.cases(True) if row[0].startswith('undefined-timeout/')]
        self.assertEqual(len(cases), 2)
        for _, kind, make, expected in cases:
            self.assertEqual(kind, 'unix')
            self.assertEqual(expected, 0)
            argv = make({'path': b'/owned/socket'})
            self.assertEqual(argv[:3], [b'-s', b'/owned/socket', b'-t'])
            self.assertIn(argv[3], (b'inf', b'1e100'))
            self.assertEqual(argv[4:], [b'PING'])

    def test_equal_timeout_is_held(self):
        row = self.record(timeout=True)
        self.assertEqual(audit.classify(row, row, 1), 'held-reference-exception')

    def test_equal_signal_is_held(self):
        row = self.record(status=-11)
        self.assertEqual(audit.classify(row, row, 1), 'held-reference-exception')

    def test_candidate_hang_is_mismatch(self):
        self.assertEqual(audit.classify(self.record(), self.record(timeout=True), 1), 'mismatch')

    def test_raw_bytes_and_wire_are_not_normalized(self):
        for field, value in [('stderr_hex', 'fe'), ('wire_hex', '00'), ('commands_hex', [['50494e47']])]:
            self.assertEqual(audit.classify(self.record(), self.record(**{field: value}), 1), 'mismatch')

    def test_fixture_failure_not_healthy(self):
        row = self.record(fixture_error='accept deadline')
        self.assertEqual(audit.classify(row, row, 1), 'held-reference-exception')

    def test_no_connection_wrong_exit_is_mismatch(self):
        self.assertEqual(audit.classify(self.record(status=0), self.record(fixture_error='accept deadline'), 0), 'mismatch')

    def test_unexpected_matching_status_is_held(self):
        row = self.record(status=0)
        self.assertEqual(audit.classify(row, row, 1), 'held-unexpected-reference-status')

    def test_exact_match_is_healthy(self):
        row = self.record()
        self.assertEqual(audit.classify(row, row, 1), 'healthy-equal')


if __name__ == '__main__':
    unittest.main()
