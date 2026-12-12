import contextlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location("provider", Path(__file__).resolve().parents[1] / "tools/macos-openssl-provider.py")
P = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(P)


class ProviderTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="provider fixture ")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "keg"
        for name, data in {"include/openssl/opensslv.h": b'#define OPENSSL_VERSION_TEXT "OpenSSL 3.5.10 1 Dec 2026"\n',
                           "lib/libssl.a": b"!<arch>\nssl", "lib/libcrypto.a": b"!<arch>\ncrypto",
                           "INSTALL_RECEIPT.json": json.dumps({"poured_from_bottle": True, "source": {"tap": "homebrew/core", "path": "/private/user/secret"}}).encode(),
                           ".brew/openssl@3.rb": b'url "https://example.invalid/source"\nsha256 "ambiguous"\n',
                           "share/doc/NOTICE": b"literal notice\xff\x00"}.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)

    def inspect(self):
        return P.inventory(self.root, "aarch64-apple-darwin", "a" * 40)

    def test_exact_hash_deterministic_no_payload_or_paths(self):
        value = self.inspect()
        self.assertEqual(P.encode(value), P.encode(self.inspect()))
        self.assertEqual(value["notice_candidates"][0]["sha256"], P.hashlib.sha256(b"literal notice\xff\x00").hexdigest())
        encoded = P.encode(value)
        self.assertNotIn(str(self.root).encode(), encoded)
        self.assertNotIn(b"secret", encoded)
        self.assertNotIn(b"literal notice", encoded)
        self.assertEqual(value["header_version_text"], "OpenSSL 3.5.10 1 Dec 2026")
        self.assertEqual(value["source_declaration"]["status"], "unparsed")
        self.assertEqual(value["architecture"]["status"], "not-inspected")

    def test_content_change_and_empty_header(self):
        first = self.inspect()["files"][1]["sha256"]
        (self.root / "lib/libssl.a").write_bytes(b"!<arch>\nchanged")
        self.assertNotEqual(first, self.inspect()["files"][1]["sha256"])
        (self.root / "include/openssl/opensslv.h").write_bytes(b"")
        value = self.inspect()
        self.assertIsNone(value["header_version_text"])
        self.assertIn("include/openssl/opensslv.h:empty", value["issues"])

    def test_missing_and_invalid_inputs_honest(self):
        (self.root / "lib/libssl.a").unlink()
        (self.root / "lib/libcrypto.a").write_bytes(b"!<thin>\n")
        (self.root / "INSTALL_RECEIPT.json").write_bytes(b"invalid")
        value = self.inspect()
        self.assertIn("lib/libssl.a:missing", value["issues"])
        self.assertIn("lib/libcrypto.a:unsupported-archive-format", value["issues"])
        self.assertIn("receipt:invalid-json", value["issues"])
        self.assertEqual(value["status"], "incomplete-not-packaging-accepted")

    def test_selected_prefix_link_allowed_child_link_not_followed(self):
        selected = self.root.parent / "selected"
        selected.symlink_to(self.root, target_is_directory=True)
        outside = self.root.parent / "outside"
        outside.write_bytes(b"secret")
        (self.root / "LICENSE").symlink_to(outside)
        (self.root / "lib/libssl.a").unlink()
        (self.root / "lib/libssl.a").symlink_to(outside)
        value = P.inventory(selected, "aarch64-apple-darwin", "a" * 40)
        self.assertIn("lib/libssl.a:unsupported-symlink", value["issues"])
        self.assertFalse(any(x["path"] == "LICENSE" for x in value["notice_candidates"]))
        self.assertNotIn(P.hashlib.sha256(b"secret").hexdigest().encode(), P.encode(value))

    def test_depth_unknown_files_and_no_global_scan(self):
        deep = self.root / "one/two/three/four/LICENSE"
        deep.parent.mkdir(parents=True)
        deep.write_bytes(b"too deep")
        (self.root / "random").write_bytes(b"unknown")
        value = self.inspect()
        self.assertEqual(len(value["notice_candidates"]), 1)
        self.assertIn({"path": "one/two/three/four", "status": "depth-limit"}, value["skips"])

    def test_reject_target_commit_and_traversal(self):
        for target, commit in (("linux", "a" * 40), ("aarch64-apple-darwin", "HEAD")):
            with self.assertRaises(ValueError):
                P.inventory(self.root, target, commit)
        with self.assertRaises(ValueError):
            P.metadata(self.root, "../outside")

    def test_native_gate_and_no_overwrite(self):
        output = self.root.parent / "result.json"
        args = ["--prefix", str(self.root), "--target", "aarch64-apple-darwin", "--source-commit", "a" * 40, "--output", str(output)]
        with contextlib.redirect_stderr(io.StringIO()), patch.object(P.platform, "system", return_value="Linux"):
            self.assertEqual(P.main(args), 1)
        self.assertFalse(output.exists())
        with patch.object(P.platform, "system", return_value="Darwin"), patch.object(P.platform, "machine", return_value="x86_64"), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(P.main(args), 1)
        with patch.object(P.platform, "system", return_value="Darwin"), patch.object(P.platform, "machine", return_value="arm64"), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(P.main(args), 0)
            original = output.read_bytes()
            self.assertEqual(P.main(args), 1)
            self.assertEqual(output.read_bytes(), original)


if __name__ == "__main__":
    unittest.main()
