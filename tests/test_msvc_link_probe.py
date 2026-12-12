"""Offline contract tests for the diagnostic branch's final-link smoke binding."""
import ast
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import time
from types import SimpleNamespace
import unittest


WORKFLOW = Path(__file__).resolve().parents[1] / ".github/workflows/ci.yml"
PIN = "7" * 64
CASES = ("version", "help", "ping", "binary-echo", "stdin-echo")


def load_function(name, scope=None):
    text = WORKFLOW.read_text()
    for block in text.split("          @'\n")[1:]:
        body = block.split("\n          '@ | python -", 1)[0]
        source = "\n".join(line[10:] if line.startswith("          ") else line for line in body.splitlines())
        tree = ast.parse(source)
        for node in tree.body:
            if isinstance(node, ast.FunctionDef) and node.name == name:
                scope = {} if scope is None else scope
                exec(compile(ast.Module(body=[node], type_ignores=[]), str(WORKFLOW), "exec"), scope)
                return scope[node.name]
    raise AssertionError("diagnostic workflow is missing its smoke binding validator")


class LinkProbeSmokeContract(unittest.TestCase):
    def setUp(self):
        self.verify = load_function("verify_smoke_binding")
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


class LinkProbeDriverCleanup(unittest.TestCase):
    def test_timeout_fallback_kills_owned_parent_and_retains_cleanup_result(self):
        killed = []
        class Process:
            pid = 424242
            waits = 0
            def wait(self, timeout):
                self.waits += 1
                if self.waits < 3:
                    raise subprocess.TimeoutExpired("owned-fake-driver", timeout)
                return 1
            def kill(self):
                killed.append(self.pid)
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            api = SimpleNamespace(Popen=lambda *a, **k: Process(),
                                  run=lambda *a, **k: SimpleNamespace(returncode=0),
                                  TimeoutExpired=subprocess.TimeoutExpired,
                                  SubprocessError=subprocess.SubprocessError, DEVNULL=subprocess.DEVNULL)
            invoke = load_function("invoke", {"out": root, "os": __import__("os"),
                                             "time": time, "subprocess": api, "json": json})
            with self.assertRaises(SystemExit):
                invoke("timeout", ["owned-fake-driver"])
            result = json.loads((root / "timeout.json").read_text())
            self.assertEqual(killed, [424242])
            self.assertTrue(result["cleanup"]["parent_kill_fallback"])
            self.assertEqual(result["cleanup"]["tree_kill_status"], 0)

    def test_timeout_retains_result_even_when_taskkill_cannot_start(self):
        class Process:
            pid = 424242
            waits = 0
            def wait(self, timeout):
                self.waits += 1
                if self.waits == 1:
                    raise subprocess.TimeoutExpired("owned-fake-driver", timeout)
                return 1
        def cannot_start(*args, **kwargs):
            raise OSError("owned synthetic taskkill failure")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            api = SimpleNamespace(Popen=lambda *a, **k: Process(), run=cannot_start,
                                  TimeoutExpired=subprocess.TimeoutExpired,
                                  SubprocessError=subprocess.SubprocessError, DEVNULL=subprocess.DEVNULL)
            invoke = load_function("invoke", {"out": root, "os": __import__("os"),
                                             "time": time, "subprocess": api, "json": json})
            with self.assertRaises(SystemExit):
                invoke("timeout", ["owned-fake-driver"])
            result = json.loads((root / "timeout.json").read_text())
            self.assertTrue(result["timeout"])
            self.assertEqual(result["status"], 1)
            self.assertEqual(result["cleanup"]["tree_kill_error"], "OSError")

    def test_spawn_failure_is_recorded_without_claiming_success(self):
        def missing(*args, **kwargs):
            raise FileNotFoundError("owned synthetic missing executable")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            api = SimpleNamespace(Popen=missing, TimeoutExpired=subprocess.TimeoutExpired,
                                  SubprocessError=subprocess.SubprocessError)
            invoke = load_function("invoke", {"out": root, "os": __import__("os"),
                                             "time": time, "subprocess": api, "json": json})
            with self.assertRaises(SystemExit):
                invoke("missing", ["owned-fake-driver"])
            result = json.loads((root / "missing.json").read_text())
            self.assertEqual(result["failure"], "FileNotFoundError")
            self.assertIsNone(result["status"])


class LinkProbeMapEvidence(unittest.TestCase):
    def test_map_pin_preserves_exact_crlf_bytes_without_classification(self):
        collect = load_function("map_record", {"hashlib": hashlib})
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "native-final-link.map"
            raw = b"owned map\r\n  Address Publics by Value\r\n"
            path.write_bytes(raw)
            result = collect(path)
            self.assertEqual(result["sha256"], hashlib.sha256(raw).hexdigest())
            self.assertEqual(result["size"], len(raw))
            self.assertEqual(result["status"], "unparsed")
            self.assertEqual(path.read_bytes(), raw)

    def test_missing_empty_or_nontext_map_cannot_be_accepted(self):
        collect = load_function("map_record", {"hashlib": hashlib})
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "native-final-link.map"
            with self.assertRaises(ValueError):
                collect(path)
            for raw in (b"", b" \r\n", b"map\0object", b"map\xff"):
                path.write_bytes(raw)
                with self.assertRaises(ValueError):
                    collect(path)

    def test_existing_map_is_rejected_before_link_even_when_empty(self):
        require_fresh = load_function("require_fresh_map")
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "native-final-link.map"
            require_fresh(path)
            path.write_bytes(b"")
            with self.assertRaises(ValueError):
                require_fresh(path)

    def test_directory_is_not_regular_map_text(self):
        collect = load_function("map_record", {"hashlib": hashlib})
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(ValueError):
                collect(Path(directory))
