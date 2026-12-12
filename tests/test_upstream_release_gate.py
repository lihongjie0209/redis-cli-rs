import importlib.util
from pathlib import Path
import unittest


spec = importlib.util.spec_from_file_location('upstream_gate', Path(__file__).resolve().parents[1] / 'tools/check-upstream-result.py')
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class CompleteUpstreamGate(unittest.TestCase):
    def healthy(self):
        return dict(status=0, timed_out=False, assertions_modified=False,
                    partial_selection=False, original_ok_count=91, original_error_count=0,
                    original_exception_count=0, original_skip_count=0, only=[], harness_blockers=[],
                    tls=False, suite='integration/redis-cli')

    def test_complete_run(self):
        self.assertEqual(gate.validate(self.healthy(), 91), [])

    def test_successful_trailer_does_not_accept_no_assertions(self):
        result = self.healthy()
        result.update(original_ok_count=0, tls=True, suite='unit/cluster/cli')
        self.assertTrue(gate.validate(result, 20))

    def test_selector_skips_remain_partial(self):
        result = self.healthy()
        result.update(original_ok_count=1, original_skip_count=90, only=['Status reply'], partial_selection=True)
        self.assertTrue(gate.validate(result, 1))

    def test_timeout_even_after_all_ok_lines_fails(self):
        result = self.healthy()
        result.update(timed_out=True, status=-15)
        self.assertTrue(gate.validate(result, 91))

    def test_exceptions_and_blockers_fail_even_with_zero_exit(self):
        for changes in (dict(original_exception_count=1), dict(harness_blockers=['AF_UNIX path too long']), dict(assertions_modified=True)):
            with self.subTest(changes=changes):
                result = self.healthy()
                result.update(changes)
                self.assertTrue(gate.validate(result, 91))

    def test_missing_or_wrongly_typed_evidence_is_not_zero(self):
        for field, value in (('status', False), ('original_ok_count', '91'), ('original_skip_count', None), ('timed_out', 0)):
            with self.subTest(field=field):
                result = self.healthy()
                result[field] = value
                self.assertTrue(gate.validate(result, 91))


if __name__ == '__main__':
    unittest.main()
