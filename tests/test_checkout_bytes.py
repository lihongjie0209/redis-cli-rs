"""Byte-critical tracked files must survive a Windows-style Git checkout."""
from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]


class CheckoutBytes(unittest.TestCase):
    def checkout(self, autocrlf):
        with tempfile.TemporaryDirectory(prefix='rcli checkout bytes ') as directory:
            root = Path(directory)
            names = ('data/help.txt', 'data/help-tls.txt', 'Cargo.lock', 'LICENSE',
                     'licenses/upstream/linenoise-NOTICE.txt')
            original = {name: subprocess.check_output(['git', '-C', str(ROOT), 'show', 'HEAD:' + name]) for name in names}
            original['data/opaque-test.bin'] = b'\xff\x00\r\nraw\n'
            for name, data in original.items():
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            attributes = ROOT / '.gitattributes'
            if attributes.exists():
                (root / '.gitattributes').write_bytes(attributes.read_bytes())

            def git(*args):
                return subprocess.run(['git', '-C', str(root), '-c', 'core.autocrlf=' + autocrlf,
                                       '-c', 'user.name=checkout-test', '-c', 'user.email=checkout@example.invalid',
                                       *args], check=True, capture_output=True)

            git('init', '-q', '-b', 'main')
            git('add', '.')
            git('commit', '-q', '-m', 'owned checkout fixture')
            for name in original:
                (root / name).unlink()
            git('checkout', '--', '.')
            for name, data in original.items():
                with self.subTest(name=name, autocrlf=autocrlf):
                    self.assertEqual((root / name).read_bytes(), data)

    def test_windows_autocrlf_preserves_help_lock_and_notice_bytes(self):
        self.checkout('true')

    def test_input_autocrlf_and_binary_payload_control(self):
        self.checkout('input')


if __name__ == '__main__':
    unittest.main()
