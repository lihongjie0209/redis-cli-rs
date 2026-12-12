"""Offline license bundle integrity tests using synthetic crates, not fetched text."""
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest

TOOL = Path(__file__).resolve().parents[1] / 'tools/package-licenses.py'
spec = importlib.util.spec_from_file_location('package_licenses', TOOL)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class LicenseBundleTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.cargo = self.root / 'cargo home'
        self.sources = self.root / 'source root'
        self.package = self.sources / 'sample-1.0.0'
        self.package.mkdir(parents=True)
        self.files = {'Cargo.toml': b'[package]\nname="sample"\nversion="1.0.0"\nlicense="(MIT OR Apache-2.0) AND Unicode-3.0"\n',
                      'LICENSE-MIT': b'Verbatim\xff\x00\r\n', 'nested/NOTICE': b'Nested notice\n'}
        self.archive = self.cargo / 'registry/cache/local/sample-1.0.0.crate'
        self.archive.parent.mkdir(parents=True)
        self.make_archive()
        for name, data in self.files.items():
            path = self.package / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        self.lock = self.root / 'Cargo.lock'
        self.write_lock()
        self.sysroot = self.root / 'toolchain'
        for name in ['COPYRIGHT.html', 'licenses/MIT.txt', 'licenses/Apache-2.0.txt']:
            path = self.sysroot / 'share/doc/rust' / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(('installed ' + name).encode())

    def make_archive(self, extra=None):
        with tarfile.open(self.archive, 'w:gz') as archive:
            for name, data in {**self.files, **(extra or {})}.items():
                entry = tarfile.TarInfo('sample-1.0.0/' + name)
                entry.size = len(data)
                archive.addfile(entry, io.BytesIO(data))

    def write_lock(self, checksum=None):
        checksum = checksum or hashlib.sha256(self.archive.read_bytes()).hexdigest()
        self.lock.write_text('version=4\n[[package]]\nname="sample"\nversion="1.0.0"\nsource="registry+https://github.com/rust-lang/crates.io-index"\nchecksum="' + checksum + '"\n')

    def build(self, name='bundle'):
        return module.build_bundle(self.lock, self.cargo, [self.sources], self.sysroot,
                                   'rustc synthetic\ncommit-hash: synthetic\n', self.root / name)

    def test_exact_payload_manifest_and_determinism(self):
        self.build('one')
        self.build('two')
        def snapshot(name):
            return {p.relative_to(self.root / name).as_posix(): p.read_bytes()
                    for p in (self.root / name).rglob('*') if p.is_file()}
        first = snapshot('one')
        self.assertEqual(first, snapshot('two'))
        self.assertEqual(first['crates/sample-1.0.0/LICENSE-MIT'], b'Verbatim\xff\x00\r\n')
        manifest = json.loads(first['MANIFEST.json'])
        self.assertEqual(manifest['packages'][0]['declared_license'], '(MIT OR Apache-2.0) AND Unicode-3.0')
        for line in first['SHA256SUMS'].decode().splitlines():
            digest, name = line.split('  ', 1)
            self.assertEqual(digest, hashlib.sha256(first[name]).hexdigest())
        with self.assertRaises(FileExistsError):
            self.build('one')
        self.assertEqual(first, snapshot('one'))

    def test_duplicate_cache_archives_are_all_verified(self):
        duplicate = self.cargo / 'registry/cache/mirror/sample-1.0.0.crate'
        duplicate.parent.mkdir(parents=True)
        duplicate.write_bytes(self.archive.read_bytes())
        self.build('identical')
        duplicate.write_bytes(duplicate.read_bytes() + b'tamper')
        with self.assertRaisesRegex(ValueError, 'checksum'):
            self.build('corrupt')
        self.assertFalse((self.root / 'corrupt').exists())

    def test_archive_link_and_unsafe_lock_identity(self):
        with tarfile.open(self.archive, 'w') as archive:
            link = tarfile.TarInfo('sample-1.0.0/LICENSE-MIT')
            link.type = tarfile.SYMTYPE
            link.linkname = '../../outside'
            archive.addfile(link)
        self.write_lock()
        with self.assertRaisesRegex(ValueError, 'nonregular'):
            self.build()
        self.lock.write_text(self.lock.read_text().replace('name="sample"', 'name="../sample"'))
        with self.assertRaisesRegex(ValueError, 'path|identity'):
            self.build()

    def test_archive_checksum_tampering(self):
        self.archive.write_bytes(self.archive.read_bytes() + b'tamper')
        with self.assertRaisesRegex(ValueError, 'checksum'):
            self.build()
        self.assertFalse((self.root / 'bundle').exists())

    def test_selected_source_tampering_and_unknown_notice(self):
        (self.package / 'LICENSE-MIT').write_bytes(b'wrong')
        with self.assertRaisesRegex(ValueError, 'archive'):
            self.build()
        (self.package / 'LICENSE-MIT').write_bytes(self.files['LICENSE-MIT'])
        (self.package / 'NOTICE-extra').write_bytes(b'unknown')
        with self.assertRaisesRegex(ValueError, 'notice'):
            self.build()

    def test_unknown_package_identity_and_source(self):
        self.files['Cargo.toml'] = b'[package]\nname="other"\nversion="1.0.0"\nlicense="MIT"\n'
        self.make_archive()
        self.write_lock()
        (self.package / 'Cargo.toml').write_bytes(self.files['Cargo.toml'])
        with self.assertRaisesRegex(ValueError, 'identity'):
            self.build()
        self.lock.write_text(self.lock.read_text().replace('registry+', 'git+'))
        with self.assertRaisesRegex(ValueError, 'source'):
            self.build()

    def test_archive_traversal_and_duplicate(self):
        self.make_archive({'../escape': b'unsafe'})
        self.write_lock()
        with self.assertRaisesRegex(ValueError, 'path'):
            self.build()
        self.make_archive()
        with tarfile.open(self.archive, 'w') as archive:
            for _ in range(2):
                info = tarfile.TarInfo('sample-1.0.0/LICENSE-MIT')
                info.size = 1
                archive.addfile(info, io.BytesIO(b'x'))
        self.write_lock()
        with self.assertRaisesRegex(ValueError, 'duplicate'):
            self.build()

    def test_symlink_and_missing_docs(self):
        notice = self.package / 'LICENSE-MIT'
        notice.unlink()
        target = self.root / 'outside'
        target.write_bytes(self.files['LICENSE-MIT'])
        notice.symlink_to(target)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            self.build()
        notice.unlink()
        notice.write_bytes(self.files['LICENSE-MIT'])
        (self.sysroot / 'share/doc/rust/COPYRIGHT.html').unlink()
        with self.assertRaisesRegex(ValueError, 'rust-docs'):
            self.build()

    def test_missing_or_ambiguous_registry_source(self):
        with self.assertRaisesRegex(ValueError, 'exactly one'):
            module.build_bundle(self.lock, self.cargo, [], self.sysroot, 'rustc', self.root / 'missing')
        with self.assertRaisesRegex(ValueError, 'exactly one'):
            module.build_bundle(self.lock, self.cargo, [self.sources, self.sources], self.sysroot, 'rustc', self.root / 'duplicate')


if __name__ == '__main__':
    unittest.main()
