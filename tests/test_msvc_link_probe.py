"""Offline contract tests for the diagnostic branch's final-link smoke binding."""
import ast
import copy
from pathlib import Path
import unittest


WORKFLOW = Path(__file__).resolve().parents[1] / ".github/workflows/ci.yml"
PIN = "7" * 64
CASES = ("version", "help", "ping", "binary-echo", "stdin-echo")


def load_validator():
    text = WORKFLOW.read_text()
    for block in text.split("          @'\n")[1:]:
        body = block.split("\n          '@ | python -", 1)[0]
        source = "\n".join(line[10:] if line.startswith("          ") else line for line in body.splitlines())
        tree = ast.parse(source)
        for node in tree.body:
            if isinstance(node, ast.FunctionDef) and node.name == "verify_smoke_binding":
                scope = {}
                exec(compile(ast.Module(body=[node], type_ignores=[]), str(WORKFLOW), "exec"), scope)
                return scope[node.name]
    raise AssertionError("diagnostic workflow is missing its smoke binding validator")


class LinkProbeSmokeContract(unittest.TestCase):
    def setUp(self):
        self.verify = load_validator()
        self.manifest = {"candidate": {"sha256": PIN}}
        self.summary = {
            "all_passed": True, "passed": 5, "total": 5,
            "results": [{"case": name, "passed": True, "assertions": {"exact_output": True}}
                        for name in CASES],
        }

    def test_actual_nested_candidate_manifest_shape_is_accepted(self):
        self.verify(PIN, PIN, self.manifest, self.summary)

    def test_either_changed_binary_or_wrong_manifest_pin_is_rejected(self):
        changed = "8" * 64
        with self.assertRaises(ValueError):
            self.verify(PIN, changed, self.manifest, self.summary)
        manifest = copy.deepcopy(self.manifest)
        manifest["candidate"]["sha256"] = changed
        with self.assertRaises(ValueError):
            self.verify(PIN, PIN, manifest, self.summary)

    def test_positive_summary_cannot_hide_a_failed_assertion(self):
        self.summary["results"][2]["assertions"]["exact_output"] = False
        with self.assertRaises(ValueError):
            self.verify(PIN, PIN, self.manifest, self.summary)

    def test_five_rows_cannot_hide_a_missing_or_duplicate_case(self):
        self.summary["results"][-1]["case"] = "version"
        with self.assertRaises(ValueError):
            self.verify(PIN, PIN, self.manifest, self.summary)
