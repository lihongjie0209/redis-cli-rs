import hashlib
import importlib.util
import json
from pathlib import Path
import tarfile
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location('evidence_package', Path(__file__).resolve().parents[1]/'tools/package-acceptance-evidence.py')
PACKAGE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PACKAGE)


class EvidencePackageTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='evidence package tests ')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root/'source'
        self.source.mkdir()
        self.data = b'raw\xff\0\r\nRESP\0bytes\n'
        (self.source/'record.stdout').write_bytes(self.data)
        self.selection = {'version': 1, 'roots': [{'id': 'fixture', 'path': str(self.source)}], 'files': [self.entry()]}

    def entry(self, path='record.stdout', archive='records/record.stdout'):
        data = (self.source/path).read_bytes()
        return dict(root='fixture', path=path, archive_path=archive, size=len(data), sha256=hashlib.sha256(data).hexdigest(), classification='RED', kind='stdout')

    def test_binary_bytes_manifest_and_deterministic_archive(self):
        one, two = self.root/'one.tar.gz', self.root/'two.tar.gz'
        result = PACKAGE.package(self.selection, one)
        repeat = PACKAGE.package(self.selection, two)
        self.assertEqual(one.read_bytes(), two.read_bytes())
        self.assertEqual(result, repeat)
        self.assertEqual(result['archive_sha256'], hashlib.sha256(one.read_bytes()).hexdigest())
        with tarfile.open(one) as archive:
            self.assertEqual(archive.extractfile('records/record.stdout').read(), self.data)
            manifest = archive.extractfile('MANIFEST.json').read()
            self.assertNotIn(str(self.source).encode(), manifest)
            self.assertEqual(json.loads(manifest)['files'][0]['sha256'], hashlib.sha256(self.data).hexdigest())
            for member in archive:
                self.assertTrue(member.isfile())
                self.assertEqual((member.mtime, member.uid, member.gid, member.mode), (0, 0, 0, 0o644))

    def test_digest_and_size_tampering_leave_no_output_or_temporary(self):
        for data in (b'x'*len(self.data), self.data+b'x'):
            with self.subTest(data=data):
                (self.source/'record.stdout').write_bytes(data)
                output = self.root/'failed.tar.gz'
                with self.assertRaises(ValueError):
                    PACKAGE.package(self.selection, output)
                self.assertFalse(output.exists())
                self.assertEqual(list(self.root.glob('.acceptance-evidence-*')), [])

    def test_traversal_and_duplicate_archive_paths_are_rejected(self):
        for name in ('../escape', '/absolute', 'a/../escape', 'a//b', 'C:\\escape', 'MANIFEST.json/child'):
            with self.subTest(name=name):
                selection = json.loads(json.dumps(self.selection))
                selection['files'][0]['archive_path'] = name
                with self.assertRaises(ValueError): PACKAGE.package(selection, self.root/'bad.tar.gz')
        undeclared = json.loads(json.dumps(self.selection))
        undeclared['files'][0]['root'] = 'not-declared'
        with self.assertRaises(ValueError): PACKAGE.package(undeclared, self.root/'bad.tar.gz')
        for field in ('path', 'archive_path'):
            selection = json.loads(json.dumps(self.selection))
            if field == 'path': selection['files'][0][field] = '../record.stdout'
            else: selection['files'].append(dict(selection['files'][0]))
            with self.assertRaises(ValueError): PACKAGE.package(selection, self.root/'bad.tar.gz')

    def test_casefold_and_file_parent_archive_collisions_are_rejected(self):
        for first, second in [('records/value', 'RECORDS/VALUE'), ('records/value', 'records/value/child')]:
            selection = json.loads(json.dumps(self.selection))
            selection['files'][0]['archive_path'] = first
            selection['files'].append(dict(selection['files'][0], archive_path=second))
            with self.assertRaises(ValueError):
                PACKAGE.package(selection, self.root/'bad.tar.gz')

    def test_symlink_root_file_and_directory_are_rejected(self):
        outside = self.root/'outside'
        outside.mkdir()
        (outside/'record.stdout').write_bytes(self.data)
        for target in ('file', 'directory', 'root'):
            with self.subTest(target=target):
                selection = json.loads(json.dumps(self.selection))
                if target == 'file':
                    (self.source/'link.stdout').symlink_to(outside/'record.stdout')
                    selection['files'][0]['path'] = 'link.stdout'
                elif target == 'directory':
                    (self.source/'linked').symlink_to(outside, target_is_directory=True)
                    selection['files'][0]['path'] = 'linked/record.stdout'
                else:
                    (self.root/'linked-root').symlink_to(self.source, target_is_directory=True)
                    selection['roots'][0]['path'] = str(self.root/'linked-root')
                with self.assertRaises(OSError): PACKAGE.package(selection, self.root/'bad.tar.gz')

    def test_excluded_classes_and_renamed_sensitive_content_are_rejected(self):
        for name in ('server.key', 'certificate.pem', 'owned.history', 'environment.json', 'hosts.snapshot', 'nsswitch.original', 'client.exe'):
            with self.subTest(name=name):
                selection = json.loads(json.dumps(self.selection))
                selection['files'][0]['path'] = name
                with self.assertRaises(ValueError): PACKAGE.package(selection, self.root/'bad.tar.gz')
        for data in (b'-----BEGIN PRIVATE KEY-----\nnot-a-key', b'{"environment":{"VALUE":"synthetic"}}'):
            (self.source/'record.json').write_bytes(data)
            self.selection['files'] = [self.entry('record.json', 'records/record.json')]
            with self.assertRaises(ValueError): PACKAGE.package(self.selection, self.root/'bad.tar.gz')

    def test_output_parent_symlink_and_renamed_executables_are_rejected(self):
        (self.root/'output-link').symlink_to(self.source, target_is_directory=True)
        with self.assertRaises(OSError):
            PACKAGE.package(self.selection, self.root/'output-link'/'bad.tar.gz')
        elf = b'\x7fELF\x02\x01' + b'\0'*46
        pe = bytearray(72)
        pe[:2] = b'MZ'; pe[60:64] = (64).to_bytes(4, 'little'); pe[64:68] = b'PE\0\0'
        for data in (elf, bytes(pe)):
            (self.source/'record.stdout').write_bytes(data)
            self.selection['files'] = [self.entry()]
            with self.assertRaises(ValueError):
                PACKAGE.package(self.selection, self.root/'bad.tar.gz')

    def test_existing_output_is_never_overwritten(self):
        output = self.root/'existing.tar.gz'
        output.write_bytes(b'keep this')
        with self.assertRaises(FileExistsError): PACKAGE.package(self.selection, output)
        self.assertEqual(output.read_bytes(), b'keep this')
        self.assertEqual(list(self.root.glob('.acceptance-evidence-*')), [])


if __name__ == '__main__':
    unittest.main()
