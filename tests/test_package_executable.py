"""Synthetic-only release packager tests; no production artifact acceptance."""
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile
import unittest
import zipfile

SPEC = importlib.util.spec_from_file_location('executable_package', Path(__file__).resolve().parents[1] / 'tools/package-executable.py')
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encoded(value):
    return (json.dumps(value, sort_keys=True, indent=2) + '\n').encode()


class ExecutablePackageTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='executable fixture with spaces ')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root / 'source'
        self.source.mkdir()
        self.binary = self.root / 'synthetic executable'
        self.binary.write_bytes(b'SYNTHETIC\x00\xff\r\n')
        self.vv = ('rustc 1.96.0 (ac68faa20 2026-05-25)\nbinary: rustc\n'
                   'commit-hash: ' + 'c' * 40 + '\ncommit-date: 2026-05-25\n'
                   'host: x86_64-unknown-linux-gnu\nrelease: 1.96.0\nLLVM version: 22.1.2\n')
        self.lock = b'version=4\n[[package]]\nname="sample"\nversion="1.0.0"\nsource="registry+https://github.com/rust-lang/crates.io-index"\nchecksum="' + b'a' * 64 + b'"\n'
        (self.source / 'Cargo.lock').write_bytes(self.lock)
        (self.source / 'Cargo.toml').write_text('[package]\nname="redis-cli-rs"\nversion="0.1.0"\n[features]\ndefault=[]\ntls=[]\n')
        for name in ['LICENSE', 'NOTICE', *['licenses/upstream/' + p for p in MODULE.UPSTREAM_FILES]]:
            path = self.source / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(('source notice ' + name).encode() + b'\xff\x00\n')
        self.provenance = {'source_commit': 'd' * 40}
        (self.source / 'licenses/upstream/PROVENANCE.json').write_bytes(encoded(self.provenance))
        self.git('init', '-q')
        self.git('add', '.')
        self.git('-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid', 'commit', '-qm', 'synthetic source')
        self.commit = self.git('rev-parse', 'HEAD').strip()
        self.licenses = self.root / 'licenses'
        self.licenses.mkdir()
        payloads = {'crates/sample-1.0.0/LICENSE': b'license\xff\x00\r\n', 'rust/rustc-Vv.txt': self.vv.encode(),
                    'rust/COPYRIGHT.html': b'full synthetic report', 'rust/licenses/MIT.txt': b'MIT common',
                    'rust/licenses/Apache-2.0.txt': b'Apache common'}
        lm = {'schema_version': 1, 'cargo_lock_sha256': digest(self.lock),
              'scope': 'All potentially locked packages, not all linked', 'license_policy': 'Verbatim notices',
              'excluded_scope': 'Native libraries separately packaged', 'source_policy': 'Verified offline archives',
              'rust': {'scope': 'Full installed toolchain report', 'rustc_vv': self.vv, 'notices': []},
              'packages': [{'name': 'sample', 'version': '1.0.0', 'source': 'registry+https://github.com/rust-lang/crates.io-index', 'archive_sha256': 'a' * 64, 'declared_license': '(MIT OR Apache-2.0) AND Unicode-3.0',
                            'declared_license_file': None, 'repository': 'https://example.invalid/sample',
                            'cargo_toml_sha256': 'f' * 64, 'vcs_info': None,
                            'notices': [{'path': 'LICENSE', 'size': len(payloads['crates/sample-1.0.0/LICENSE']),
                                         'sha256': digest(payloads['crates/sample-1.0.0/LICENSE'])}]}],
              'files': [{'path': p, 'size': len(b), 'sha256': digest(b)} for p, b in sorted(payloads.items())]}
        payloads['MANIFEST.json'] = encoded(lm)
        payloads['SHA256SUMS'] = ''.join(f'{digest(b)}  {p}\n' for p, b in sorted(payloads.items())).encode()
        for p, b in payloads.items():
            path = self.licenses / p
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b)
        self.smoke_manifest = {'candidate': {'sha256': digest(self.binary.read_bytes()), 'source': '/private/path/binary', 'snapshot': '/private/path/snapshot'},
                               'source_pin': 'd' * 40, 'runtime': {'system': 'Linux', 'machine': 'x86_64', 'os_name': 'posix', 'python': '3.12'},
                               'tls_feature': False, 'reference_self': False, 'version_hex': b'redis-cli 255.255.255 (git:66622006)\n'.hex(),
                               'tool_sha256': 'b' * 64}
        self.smoke_summary = {'all_passed': True, 'passed': 5, 'total': 5, 'manifest': '/private/path/manifest.json',
                              'results': [self.row(name) for name in MODULE.DEFAULT_CASES]}
        self.linkage = {'schema_version': 1, 'binary_sha256': digest(self.binary.read_bytes()),
                        'target': 'x86_64-unknown-linux-gnu', 'inspection': 'readelf', 'components': [],
                        'evidence': {'dynamic_libraries': [], 'openssl': None}}
        self.record = {'schema_version': 1, 'compatibility_status': 'not-accepted',
                       'artifact': {'name': 'redis-cli-rs', 'version': '0.1.0', 'target': self.linkage['target'], 'features': [],
                                    'binary_sha256': self.linkage['binary_sha256'], 'binary_size': self.binary.stat().st_size,
                                    'cli_version_hex': self.smoke_manifest['version_hex']},
                       'source': {'repository_url': 'https://example.invalid/redis-cli-rs', 'commit': self.commit, 'lock_sha256': digest(self.lock)},
                       'toolchain': {'rustc_vv': self.vv, 'commit': 'c' * 40},
                       'license_manifest_sha256': digest(payloads['MANIFEST.json']),
                       'smoke': {}, 'linkage_report_sha256': '', 'native_components': []}
        self.native = {}
        self.save()

    def git(self, *args):
        return subprocess.run(['git', '-C', str(self.source), *args], check=True, capture_output=True, text=True, timeout=10).stdout

    def row(self, name):
        assertions = {key: True for key in MODULE.BASE_ASSERTIONS}
        if name not in ('version', 'help'):
            assertions.update({key: True for key in MODULE.WIRE_ASSERTIONS})
        if name.startswith('tls-'):
            assertions.update(actual_tls_and_sni=True, assets_unchanged=True)
        return {'case': name, 'passed': True, 'assertions': assertions}

    def save(self):
        for name, obj in [('smoke-manifest.json', self.smoke_manifest), ('smoke-summary.json', self.smoke_summary), ('linkage.json', self.linkage)]:
            (self.root / name).write_bytes(encoded(obj))
        self.record['smoke'] = {'manifest_sha256': digest(encoded(self.smoke_manifest)), 'summary_sha256': digest(encoded(self.smoke_summary))}
        self.record['linkage_report_sha256'] = digest(encoded(self.linkage))
        (self.root / 'build.json').write_bytes(encoded(self.record))
        self.record_sha = digest(encoded(self.record))

    def package(self, name='result.tar.gz', fmt='tar.gz', release=False):
        return MODULE.package(self.binary, self.root / 'build.json', self.record_sha, self.source, self.licenses,
                              self.root / 'smoke-manifest.json', self.root / 'smoke-summary.json', self.root / 'linkage.json',
                              self.native, self.root / name, fmt, release)

    def test_formats_exact_bytes_deterministic_checksums_no_paths(self):
        for fmt in ('tar.gz', 'zip'):
            first = self.package('first.' + fmt, fmt)
            self.package('second.' + fmt, fmt)
            data = (self.root / ('first.' + fmt)).read_bytes()
            self.assertEqual(data, (self.root / ('second.' + fmt)).read_bytes())
            if fmt == 'zip':
                with zipfile.ZipFile(self.root / ('first.' + fmt)) as archive:
                    files = {n: archive.read(n) for n in archive.namelist()}
            else:
                with tarfile.open(self.root / ('first.' + fmt)) as archive:
                    files = {m.name: archive.extractfile(m).read() for m in archive}
                    self.assertTrue(all(m.mtime == 0 and m.uid == 0 and m.gid == 0 for m in archive))
            root = first['archive_root'] + '/'
            self.assertEqual(files[root + 'bin/redis-cli'], self.binary.read_bytes())
            self.assertEqual(files[root + 'LICENSE'], (self.source / 'LICENSE').read_bytes())
            self.assertEqual(digest(files[root + 'provenance/build-record.json']), self.record_sha)
            self.assertEqual(digest(files[root + 'provenance/linkage.json']), self.record['linkage_report_sha256'])
            self.assertNotIn(b'/private/path', files[root + 'MANIFEST.json'])
            for path, content in files.items():
                if path.endswith('.json'):
                    self.assertNotIn(str(self.root).encode(), content)
                    self.assertNotIn(b'/private/path', content)
            for line in files[root + 'SHA256SUMS'].decode().splitlines():
                checksum, path = line.split('  ', 1)
                self.assertEqual(checksum, digest(files[root + path]))
            self.assertEqual(first['compatibility_status'], 'not-accepted')

    def test_no_overwrite_and_not_release_accepted(self):
        self.package()
        original = (self.root / 'result.tar.gz').read_bytes()
        with self.assertRaises(FileExistsError):
            self.package()
        self.assertEqual(original, (self.root / 'result.tar.gz').read_bytes())
        with self.assertRaisesRegex(ValueError, 'release'):
            self.package('release.tar.gz', release=True)

    def test_noncanonical_build_record_cannot_embed_bytes_with_a_different_pin(self):
        # Whitespace changes preserve parsed values but change the producer pin.
        # Previously package() embedded encode(record), not these pinned bytes.
        raw = json.dumps(self.record, separators=(',', ':')).encode()
        (self.root / 'build.json').write_bytes(raw)
        self.record_sha = digest(raw)
        with self.assertRaisesRegex(ValueError, 'canonical producer input.*build record'):
            self.package()
        self.assertFalse((self.root / 'result.tar.gz').exists())

    def test_noncanonical_linkage_cannot_embed_bytes_with_a_different_pin(self):
        raw = json.dumps(self.linkage, separators=(',', ':')).encode()
        (self.root / 'linkage.json').write_bytes(raw)
        self.record['linkage_report_sha256'] = digest(raw)
        # Keep the build record canonical while pinning the noncanonical linkage.
        (self.root / 'build.json').write_bytes(encoded(self.record))
        self.record_sha = digest(encoded(self.record))
        with self.assertRaisesRegex(ValueError, 'canonical producer input.*linkage report'):
            self.package()
        self.assertFalse((self.root / 'result.tar.gz').exists())

    def test_duplicate_key_linkage_is_rejected_without_hidden_raw_bytes(self):
        raw = encoded(self.linkage).replace(b'"schema_version": 1,', b'"schema_version": 1, "schema_version": 1,')
        (self.root / 'linkage.json').write_bytes(raw)
        self.record['linkage_report_sha256'] = digest(raw)
        (self.root / 'build.json').write_bytes(encoded(self.record))
        self.record_sha = digest(encoded(self.record))
        with self.assertRaisesRegex(ValueError, 'duplicate JSON key'):
            self.package()
        self.assertFalse((self.root / 'result.tar.gz').exists())

    def test_binary_record_and_evidence_digest_tampering(self):
        for file in (self.binary, self.root / 'build.json', self.root / 'smoke-summary.json', self.root / 'linkage.json'):
            original = file.read_bytes()
            file.write_bytes(original + b'!')
            with self.assertRaisesRegex(ValueError, 'hash|digest|checksum|binary'):
                self.package()
            self.assertFalse((self.root / 'result.tar.gz').exists())
            file.write_bytes(original)

    def test_smoke_false_foreign_duplicate_missing_and_surrogate(self):
        original = copy.deepcopy(self.smoke_summary)
        mutations = [lambda: self.smoke_summary.update(all_passed=False),
                     lambda: self.smoke_summary['results'][0].update(passed=False),
                     lambda: self.smoke_summary['results'][0]['assertions'].update(snapshot_unchanged=False),
                     lambda: self.smoke_summary['results'].append(self.smoke_summary['results'][0]),
                     lambda: self.smoke_summary['results'].pop()]
        for mutate in mutations:
            self.smoke_summary = copy.deepcopy(original)
            mutate()
            self.save()
            with self.assertRaisesRegex(ValueError, 'smoke'):
                self.package()
        self.smoke_summary = original
        self.smoke_manifest['runtime']['system'] = 'Darwin'
        self.save()
        with self.assertRaisesRegex(ValueError, 'native'):
            self.package()
        self.smoke_manifest['runtime']['system'] = 'Linux'
        self.smoke_manifest['reference_self'] = True
        self.save()
        with self.assertRaisesRegex(ValueError, 'candidate'):
            self.package()

    def test_source_version_lock_compiler_and_features(self):
        original = copy.deepcopy(self.record)
        for section, key, value in [('artifact', 'version', '9.0.0'), ('source', 'lock_sha256', 'e' * 64),
                                    ('toolchain', 'commit', 'e' * 40), ('artifact', 'features', ['unknown']),
                                    ('artifact', 'target', 'unknown-target')]:
            self.record = copy.deepcopy(original)
            self.record[section][key] = value
            self.save()
            with self.assertRaises(ValueError):
                self.package()
        self.record = original
        self.record['source']['commit'] = '0' * 40
        self.save()
        with self.assertRaisesRegex(ValueError, 'source'):
            self.package()

    def test_source_notices_come_from_immutable_commit(self):
        (self.source / 'LICENSE').write_bytes(b'dirty checkout')
        self.package()
        with tarfile.open(self.root / 'result.tar.gz') as archive:
            name = next(n for n in archive.getnames() if n.endswith('/LICENSE') and '/crates/' not in n)
            self.assertNotEqual(archive.extractfile(name).read(), b'dirty checkout')

    def test_bundle_extra_missing_symlink_tampering_and_unknown_record(self):
        extra = self.licenses / 'unexpected.env'
        extra.write_bytes(b'not selected')
        with self.assertRaisesRegex(ValueError, 'license'):
            self.package()
        extra.unlink()
        path = self.licenses / 'rust/COPYRIGHT.html'
        original = path.read_bytes()
        path.write_bytes(b'tamper')
        with self.assertRaisesRegex(ValueError, 'license'):
            self.package()
        path.unlink()
        path.symlink_to(self.binary)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            self.package()
        path.unlink()
        path.write_bytes(original)
        self.record['unreviewed'] = '/private/path'
        self.save()
        with self.assertRaisesRegex(ValueError, 'fields'):
            self.package()

    def rewrite_license_manifest(self, mutate):
        path = self.licenses / 'MANIFEST.json'
        manifest = json.loads(path.read_bytes())
        mutate(manifest)
        path.write_bytes(encoded(manifest))
        self.record['license_manifest_sha256'] = digest(path.read_bytes())
        self.save()

    def test_license_traversal_unknown_metadata_and_checksum_entries(self):
        original = (self.licenses / 'MANIFEST.json').read_bytes()
        for mutate in (lambda m: m['files'][0].update(path='../outside'),
                       lambda m: m.update(machine_root='/private/source'),
                       lambda m: m['packages'][0].update(repository='file:///private/cache')):
            (self.licenses / 'MANIFEST.json').write_bytes(original)
            self.rewrite_license_manifest(mutate)
            with self.assertRaises(ValueError):
                self.package()
        (self.licenses / 'MANIFEST.json').write_bytes(original)
        self.record['license_manifest_sha256'] = digest(original)
        self.save()
        path = self.licenses / 'SHA256SUMS'
        path.write_bytes(path.read_bytes() + b'0' * 64 + b'  unexpected\n')
        with self.assertRaisesRegex(ValueError, 'checksum'):
            self.package()

    def test_source_git_symlink_rejected(self):
        path = self.source / 'LICENSE'
        path.unlink()
        path.symlink_to('NOTICE')
        self.git('add', 'LICENSE')
        self.git('-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid', 'commit', '-qm', 'symlink source')
        self.record['source']['commit'] = self.git('rev-parse', 'HEAD').strip()
        self.save()
        with self.assertRaisesRegex(ValueError, 'nonregular'):
            self.package()

    def test_msvc_package_temporarily_requires_reviewed_crt_provenance(self):
        for target in ('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc'):
            system, os_name, machines = MODULE.TARGETS[target]
            self.record['artifact']['target'] = target
            self.linkage['target'] = target
            self.smoke_manifest['runtime'].update(system=system, os_name=os_name, machine=machines[0])
            self.save()
            # A hand-written record with valid hashes/native smoke lacks actual
            # selected CRT input and reviewed notice evidence, even if accepted.
            for accepted in (False, True):
                self.record['compatibility_status'] = 'accepted' if accepted else 'not-accepted'
                self.save()
                output = target + ('-release.zip' if accepted else '.zip')
                with self.subTest(target=target, accepted=accepted), self.assertRaisesRegex(ValueError, 'temporarily blocked.*static CRT.*provenance'):
                    self.package(output, 'zip', release=accepted)
                self.assertFalse((self.root / output).exists())

    def test_msvc_package_rejects_fabricated_generic_crt_notice_component(self):
        self.record['artifact']['target'] = 'x86_64-pc-windows-msvc'
        self.linkage['target'] = self.record['artifact']['target']
        self.smoke_manifest['runtime'].update(system='Windows', os_name='nt', machine='AMD64')
        notice = self.root / 'fabricated-crt-notice.txt'
        notice.write_bytes(b'Synthetic generic text is not reviewed CRT provenance')
        component = {'id': 'msvc-crt', 'name': 'MSVC-CRT', 'version': '14.44.0', 'distribution': 'bundled',
                     'linkage': 'static', 'source_url': 'https://example.invalid/terms',
                     'notice_kind': 'full-text', 'notice_sha256': digest(notice.read_bytes())}
        self.record['native_components'] = [component]
        self.linkage['components'] = [component]
        self.native = {'msvc-crt': notice}
        self.save()
        with self.assertRaisesRegex(ValueError, 'temporarily blocked.*static CRT.*provenance'):
            self.package()
        self.assertFalse((self.root / 'result.tar.gz').exists())

    def test_msvc_tls_package_requires_crt_even_with_complete_openssl(self):
        self.add_openssl()
        self.record['artifact']['target'] = 'x86_64-pc-windows-msvc'
        self.linkage['target'] = self.record['artifact']['target']
        self.smoke_manifest['runtime'].update(system='Windows', os_name='nt', machine='AMD64')
        self.save()
        with self.assertRaisesRegex(ValueError, 'temporarily blocked.*static CRT.*provenance'):
            self.package()
        self.assertFalse((self.root / 'result.tar.gz').exists())

    def test_native_target_policy_synthetic_only(self):
        for target, (system, os_name, machines) in MODULE.TARGETS.items():
            self.record['artifact']['target'] = target
            self.linkage['target'] = target
            self.smoke_manifest['runtime'].update(system=system, os_name=os_name, machine=machines[0])
            self.save()
            MODULE.smoke_projection(self.smoke_manifest, self.smoke_summary, self.record, 'd' * 40)
            if target.endswith('-msvc'):
                with self.assertRaisesRegex(ValueError, 'temporarily blocked.*static CRT.*provenance'):
                    self.package(target + '.zip', 'zip')
                self.assertFalse((self.root / (target + '.zip')).exists())
            else:
                self.package(target + '.zip', 'zip')
        # Synthetic validation of mappings is NOT real platform acceptance.
        self.smoke_manifest['runtime']['machine'] = 'other-architecture'
        self.save()
        with self.assertRaisesRegex(ValueError, 'native'):
            self.package()

    def test_accepted_release_is_producer_assertion_not_smoke_inference(self):
        self.record['compatibility_status'] = 'accepted'
        self.save()
        result = self.package(release=True)
        self.assertEqual(result['compatibility_status'], 'accepted')

    def test_duplicate_json_keys_and_linkage_unknown_fields(self):
        raw = encoded(self.record).replace(b'"schema_version": 1,', b'"schema_version": 1, "schema_version": 1,')
        (self.root / 'build.json').write_bytes(raw)
        self.record_sha = digest(raw)
        with self.assertRaisesRegex(ValueError, 'duplicate JSON'):
            self.package()
        self.linkage['raw_environment'] = '/private/env'
        self.save()
        with self.assertRaisesRegex(ValueError, 'fields'):
            self.package()

    def add_openssl(self):
        if not self.record['artifact']['features']:
            self.record['artifact']['features'] = ['tls']
            self.smoke_manifest['tls_feature'] = True
            self.smoke_summary.update(total=7, passed=7)
            self.smoke_summary['results'] += [self.row('tls-ping'), self.row('tls-binary-echo')]
        notice = self.root / 'openssl-notice.txt'
        notice.write_bytes(b'Full synthetic OpenSSL text\xff\x00\n')
        component = {'id': 'openssl', 'name': 'OpenSSL', 'version': '3.0.0', 'distribution': 'bundled',
                     'linkage': 'static', 'source_url': 'https://example.invalid/openssl',
                     'notice_kind': 'full-text', 'notice_sha256': digest(notice.read_bytes())}
        self.record['native_components'] = [component]
        self.linkage['components'] = [component]
        self.linkage['evidence']['openssl'] = {'version_text': 'OpenSSL 3.0.0 7 Sep 2021',
                                                'header_sha256': '1' * 64,
                                                'libraries': [{'name': 'libssl.a', 'sha256': '2' * 64, 'size': 12},
                                                              {'name': 'libcrypto.a', 'sha256': '3' * 64, 'size': 24}]}
        self.native = {'openssl': notice}

    def test_tls_requires_seven_cases_openssl_and_exact_notices(self):
        self.record['artifact']['features'] = ['tls']
        self.smoke_manifest['tls_feature'] = True
        self.add_openssl()
        self.save()
        with self.assertRaisesRegex(ValueError, 'smoke'):
            self.package()
        self.smoke_summary.update(total=7, passed=7)
        self.smoke_summary['results'] += [self.row('tls-ping'), self.row('tls-binary-echo')]
        self.save()
        self.package('tls.tar.gz')
        self.native = {}
        with self.assertRaisesRegex(ValueError, 'notice'):
            self.package()
        self.native = {'extra': self.root / 'openssl-notice.txt'}
        with self.assertRaisesRegex(ValueError, 'notice'):
            self.package()
        self.native = {'openssl': self.root / 'openssl-notice.txt'}
        self.record['native_components'] = []
        self.linkage['components'] = []
        self.save()
        with self.assertRaisesRegex(ValueError, 'OpenSSL'):
            self.package()

    def test_native_pointer_secret_and_unshipped_shared_library_rejected(self):
        self.add_openssl()
        self.record['native_components'][0]['notice_kind'] = 'pointer'
        self.linkage['components'] = copy.deepcopy(self.record['native_components'])
        self.save()
        with self.assertRaisesRegex(ValueError, 'full-text'):
            self.package()
        self.record['native_components'][0]['notice_kind'] = 'full-text'
        self.record['native_components'][0]['linkage'] = 'dynamic'
        self.linkage['components'] = copy.deepcopy(self.record['native_components'])
        self.save()
        with self.assertRaisesRegex(ValueError, 'shared librar'):
            self.package()
        self.record['native_components'][0]['linkage'] = 'static'
        path = self.native['openssl']
        path.write_bytes(b'-----BEGIN PRIVATE KEY-----\nnot a license\n')
        self.record['native_components'][0]['notice_sha256'] = digest(path.read_bytes())
        self.linkage['components'] = copy.deepcopy(self.record['native_components'])
        self.save()
        with self.assertRaisesRegex(ValueError, 'key/cert'):
            self.package()

    def test_linkage_requires_closed_evidence(self):
        del self.linkage['evidence']
        self.save()
        with self.assertRaisesRegex(ValueError, 'fields'):
            self.package()

    def test_static_openssl_evidence_integrity_and_dynamic_contradictions(self):
        self.record['artifact']['features'] = ['tls']
        self.smoke_manifest['tls_feature'] = True
        self.smoke_summary.update(total=7, passed=7)
        self.smoke_summary['results'] += [self.row('tls-ping'), self.row('tls-binary-echo')]
        self.add_openssl()
        original = copy.deepcopy(self.linkage['evidence'])
        mutations = [lambda e: e.update(openssl=None),
                     lambda e: e['openssl'].update(header_sha256='bad'),
                     lambda e: e['openssl'].update(version_text='OpenSSL 9.0.0'),
                     lambda e: e['openssl'].update(version_text='Python ssl OpenSSL 3.0.0'),
                     lambda e: e['openssl']['libraries'].pop(),
                     lambda e: e['openssl']['libraries'][0].update(size=0),
                     lambda e: e['openssl']['libraries'][0].update(size=True),
                     lambda e: e['openssl']['libraries'][0].update(sha256='bad'),
                     lambda e: e['openssl']['libraries'][0].update(name='../libssl.a'),
                     lambda e: e['openssl']['libraries'][0].update(name='libssl.so'),
                     lambda e: e['openssl']['libraries'][1].update(name='libssl.a'),
                     lambda e: e['openssl'].update(unreviewed='extra')]
        for mutate in mutations:
            self.linkage['evidence'] = copy.deepcopy(original)
            mutate(self.linkage['evidence'])
            self.save()
            with self.assertRaisesRegex(ValueError, 'evidence|OpenSSL|archive|hash|digest|fields|library'):
                self.package()
        for imported in ('libssl.so.3', '/usr/lib/libcrypto.3.dylib', 'SSLEAY32.dll', 'libeay32.dll'):
            self.linkage['evidence'] = copy.deepcopy(original)
            self.linkage['evidence']['dynamic_libraries'] = [imported]
            self.save()
            with self.assertRaisesRegex(ValueError, 'static.*dynamic|dynamic.*static'):
                self.package()
        self.linkage['evidence'] = original
        self.linkage['evidence']['dynamic_libraries'] = ['/usr/lib/libSystem.B.dylib', 'libc.so.6']
        self.save()
        self.package('valid-evidence.tar.gz')
        self.linkage['evidence']['openssl']['libraries'][0]['name'] = 'ssl.lib'
        self.linkage['evidence']['openssl']['libraries'][1]['name'] = 'crypto.lib'
        self.save()
        self.package('valid-lib-evidence.zip', 'zip')
        self.record['artifact']['features'] = []
        with self.assertRaisesRegex(ValueError, 'static.*dynamic'):
            MODULE.linkage_evidence({'dynamic_libraries': ['libssl.so.3'], 'openssl': None}, self.record)

    def test_os_provided_dynamic_openssl_control(self):
        self.add_openssl()
        self.record['native_components'][0].update(distribution='os-provided', linkage='dynamic')
        self.linkage['components'] = copy.deepcopy(self.record['native_components'])
        self.linkage['evidence']['openssl']['libraries'] = []
        self.linkage['evidence']['dynamic_libraries'] = ['libssl.so.3', 'libcrypto.so.3']
        self.save()
        self.package('dynamic-os-openssl.zip', 'zip')
        self.linkage['evidence']['openssl']['libraries'] = [{'name': 'libssl.a', 'sha256': 'a' * 64, 'size': 12}]
        self.save()
        with self.assertRaisesRegex(ValueError, 'dynamic.*static archives'):
            self.package()

    def test_default_and_loader_evidence_guards(self):
        original = copy.deepcopy(self.linkage['evidence'])
        mutations = [lambda e: e.update(dynamic_libraries='libc.so'),
                     lambda e: e.update(dynamic_libraries=['libc.so', 'LIBC.SO']),
                     lambda e: e.update(dynamic_libraries=['/home/builder/private.so']),
                     lambda e: e.update(dynamic_libraries=['/tmp/library.so']),
                     lambda e: e.update(dynamic_libraries=['/var/tmp/library.so']),
                     lambda e: e.update(dynamic_libraries=['/']),
                     lambda e: e.update(dynamic_libraries=['C:/Users/builder/library.dll']),
                     lambda e: e.update(dynamic_libraries=['../libc.so']),
                     lambda e: e.update(dynamic_libraries=[12]),
                     lambda e: e.update(extra='unknown'),
                     lambda e: e.update(openssl={'version_text': 'unexpected'})]
        for mutate in mutations:
            self.linkage['evidence'] = copy.deepcopy(original)
            mutate(self.linkage['evidence'])
            self.save()
            with self.assertRaises(ValueError):
                self.package()
        self.linkage['evidence'] = {'dynamic_libraries': ['/usr/lib/libSystem.B.dylib'], 'openssl': None}
        self.save()
        self.package('public-loader.tar.gz')

    def test_os_provided_not_redistributed_and_linkage_mismatch(self):
        component = {'id': 'libc', 'name': 'libc', 'version': 'system', 'distribution': 'os-provided',
                     'linkage': 'dynamic', 'source_url': 'https://example.invalid/libc',
                     'notice_kind': None, 'notice_sha256': None}
        self.record['native_components'] = [component]
        self.linkage['components'] = [component]
        self.save()
        self.package('os.tar.gz')
        self.linkage['components'] = []
        self.save()
        with self.assertRaisesRegex(ValueError, 'linkage'):
            self.package()

    def test_traversal_notice_symlink_and_public_path_fields(self):
        self.add_openssl()
        self.save()
        path = self.native['openssl']
        data = path.read_bytes()
        path.unlink()
        path.symlink_to(self.binary)
        with self.assertRaisesRegex(ValueError, 'symlink'):
            self.package()
        path.unlink()
        path.write_bytes(data)
        self.record['native_components'][0]['id'] = '../openssl'
        self.linkage['components'] = copy.deepcopy(self.record['native_components'])
        self.save()
        with self.assertRaises(ValueError):
            self.package()
        self.record['native_components'] = []
        self.linkage['components'] = []
        self.native = {}
        self.record['source']['repository_url'] = 'file:///private/path/repo'
        self.save()
        with self.assertRaisesRegex(ValueError, 'URL'):
            self.package()


if __name__ == '__main__':
    unittest.main()
