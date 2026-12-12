"""Synthetic producer-record tests; no real executable packaging or attestation."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

PATH=Path(__file__).resolve().parents[1]/'tools/collect-build-record.py'


def module():
    spec=importlib.util.spec_from_file_location('collect_record',PATH);value=importlib.util.module_from_spec(spec);spec.loader.exec_module(value);return value


ELF=b'''File: /tmp/build with spaces/redis-cli
Format: elf64-x86-64
Arch: x86_64
AddressSize: 64bit
ElfHeader {
  Type: SharedObject (0x3)
  Machine: EM_X86_64 (0x3E)
}
NeededLibraries [
  libc.so.6
  libgcc_s.so.1
]
'''
PE=b'''File: C:\\build with spaces\\redis-cli.exe
Format: COFF-x86-64
Arch: x86_64
AddressSize: 64bit
ImageFileHeader {
  Machine: IMAGE_FILE_MACHINE_AMD64 (0x8664)
  Characteristics [ (0x22)
    IMAGE_FILE_EXECUTABLE_IMAGE (0x2)
  ]
}
ImageOptionalHeader {
  Magic: 0x20B
}
DOSHeader {
  Magic: MZ
}
Import {
  Name: KERNEL32.dll
  ImportLookupTableRVA: 0x100
  Symbol: ExitProcess (1)
}
DelayImport {
  Name: WS2_32.dll
  Attributes: 0x1
  ModuleHandle: 0x100
  ImportAddressTable: 0x200
  ImportNameTable: 0x300
  BoundDelayImportTable: 0x0
  UnloadDelayImportTable: 0x0
  TimeStamp: 0
}
'''
MACH=b'''File: /tmp/build with spaces/redis-cli
Format: Mach-O arm64
Arch: aarch64
AddressSize: 64bit
MachHeader {
  Magic: Magic64 (0xFEEDFACF)
  CpuType: Arm64 (0x100000C)
  FileType: Executable (0x2)
}
/tmp/build with spaces/redis-cli:
\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1351.0.0)
'''


class CollectorParsers(unittest.TestCase):
    def test_three_typed_formats_and_order(self):
        m=module()
        for raw,target,kind,names in ((ELF,'x86_64-unknown-linux-gnu','llvm-readobj',['libc.so.6','libgcc_s.so.1']),(PE,'x86_64-pc-windows-msvc','llvm-readobj',['KERNEL32.dll','WS2_32.dll']),(MACH,'aarch64-apple-darwin','llvm-objdump',['/usr/lib/libSystem.B.dylib'])):
            with self.subTest(target=target):
                parsed=m.parse_inspection(raw,target,kind);self.assertEqual(parsed['dynamic_libraries'],names)
                self.assertNotIn('/tmp/',json.dumps(parsed));self.assertNotIn('C:\\',json.dumps(parsed))

    def test_malformed_multiple_foreign_and_missing_sections_fail(self):
        m=module()
        for raw,target,kind in ((ELF+ELF,'x86_64-unknown-linux-gnu','llvm-readobj'),(ELF,'aarch64-unknown-linux-gnu','llvm-readobj'),(ELF.split(b'NeededLibraries')[0],'x86_64-unknown-linux-gnu','llvm-readobj'),(MACH.split(b'MachHeader')[0],'aarch64-apple-darwin','llvm-objdump'),(ELF+b'UnknownSection {\n}\n','x86_64-unknown-linux-gnu','llvm-readobj'),(PE.replace(b'  Name: KERNEL32.dll',b'  Name: KERNEL32.dll\n  Name: OTHER.dll'),'x86_64-pc-windows-msvc','llvm-readobj')):
            with self.subTest(raw=raw):
                with self.assertRaises(ValueError):m.parse_inspection(raw,target,kind)

    def test_forbidden_unknown_private_and_duplicate_imports_fail(self):
        m=module()
        for name in ('libssl.so.3','libcrypto.so.3','/tmp/libc.so.6','../libc.so.6','libmystery.so.1'):
            with self.subTest(name=name),self.assertRaises(ValueError):m.parse_inspection(ELF.replace(b'libc.so.6',name.encode()),'x86_64-unknown-linux-gnu','llvm-readobj')
        for name in ('api-ms-win-crt-runtime-l1-1-0.dll','VCRUNTIME140.dll','MSVCP140.dll','ucrtbase.dll','unreviewed.dll'):
            with self.subTest(name=name),self.assertRaises(ValueError):m.parse_inspection(PE.replace(b'KERNEL32.dll',name.encode()),'x86_64-pc-windows-msvc','llvm-readobj')
        with self.assertRaises(ValueError):m.parse_inspection(ELF.replace(b'libgcc_s.so.1',b'LIBC.SO.6'),'x86_64-unknown-linux-gnu','llvm-readobj')

    def test_coff_needed_summary_is_cross_checked_not_duplicated(self):
        m=module();raw=PE.replace(b'Import {\n',b'NeededLibraries [\n  KERNEL32.dll\n]\nImport {\n',1)
        self.assertEqual(m.parse_inspection(raw,'x86_64-pc-windows-msvc','llvm-readobj')['dynamic_libraries'],['KERNEL32.dll','WS2_32.dll'])
        with self.assertRaises(ValueError):m.parse_inspection(raw.replace(b'  KERNEL32.dll\n]',b'  USER32.dll\n]'),'x86_64-pc-windows-msvc','llvm-readobj')

    def test_os_components_are_explicitly_unversioned_unbundled(self):
        m=module();rows=m.os_components(['/usr/lib/libSystem.B.dylib'],'aarch64-apple-darwin')
        self.assertEqual(rows[0]['name'],'libSystem.B.dylib');self.assertEqual(rows[0]['version'],'os-provided');self.assertEqual(rows[0]['distribution'],'os-provided');self.assertEqual(rows[0]['linkage'],'dynamic');self.assertIsNone(rows[0]['notice_sha256'])

    def test_openssl_literal_version_and_static_archive_roles(self):
        m=module();self.assertEqual(m.openssl_version(b'# define OPENSSL_VERSION_TEXT "OpenSSL 3.0.13 30 Jan 2024"\n'),('OpenSSL 3.0.13 30 Jan 2024','3.0.13'))
        for value in (b'#define OPENSSL_VERSION_TEXT OTHER\n',b'#define OPENSSL_VERSION_TEXT "LibreSSL 3.0.0"\n',b'#define OPENSSL_VERSION_TEXT "OpenSSL 3.0.13"\n#define OPENSSL_VERSION_TEXT "OpenSSL 3.0.13"\n'):
            with self.assertRaises(ValueError):m.openssl_version(value)
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);thin=root/'libssl.a';thin.write_bytes(b'!<thin>\n')
            with self.assertRaises(ValueError):m.archive_evidence(thin,'ssl')
            thin.write_bytes(b'!<arch>\nfixture');self.assertEqual(m.archive_evidence(thin,'ssl')['size'],15)
            with self.assertRaises(ValueError):m.archive_evidence(thin,'crypto')

    def test_compiler_capture_is_bounded_and_strict(self):
        from unittest.mock import patch
        m=module();valid=b'rustc 1.96.0 (ac68faa20 2026-05-25)\nbinary: rustc\ncommit-hash: '+b'b'*40+b'\ncommit-date: 2026-05-25\nhost: x86_64-unknown-linux-gnu\nrelease: 1.96.0\nLLVM version: 22.1.2\n'
        with patch.object(m,'command',return_value=valid) as command:
            self.assertEqual(m.toolchain()['commit'],'b'*40);command.assert_called_once_with(['rustc','-vV'])
        for bad in (valid.replace(b'binary: rustc',b'binary: /tmp/rustc'),valid+b'extra\n',valid.replace(b'commit-hash: '+b'b'*40,b'commit-hash: unknown')):
            with patch.object(m,'command',return_value=bad),self.assertRaises(ValueError):m.toolchain()
        with patch.object(m.subprocess,'run') as run:
            m.command(['git','--version']);self.assertEqual(run.call_args.kwargs,{'check':True,'capture_output':True,'timeout':30})

    def test_os_family_allowlist_does_not_label_arbitrary_dlls_as_system(self):
        m=module()
        for target,name in (('x86_64-unknown-linux-gnu','libcustom.so.1'),('aarch64-apple-darwin','/usr/local/lib/custom.dylib'),('x86_64-pc-windows-msvc','PLUGIN.dll')):
            with self.subTest(target=target),self.assertRaises(ValueError):m.os_components([name],target)
        self.assertTrue(m.allowed_library('msvcrt.dll','x86_64-pc-windows-gnu'))
        with self.assertRaises(ValueError):m.allowed_library('msvcrt.dll','x86_64-pc-windows-msvc')

    def test_url_symlink_and_duplicate_json_guards(self):
        m=module()
        for value in ('https://user:secret@example.org/a','file:///tmp/source','https://example.org/a?token=secret'):
            with self.assertRaises(ValueError):m.public_url(value)
        with self.assertRaises(ValueError):m.json_data(b'{"x":1,"x":2}')
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);(root/'real').write_bytes(b'value')
            try:(root/'link').symlink_to(root/'real')
            except OSError:self.skipTest('symlink permission unavailable')
            with self.assertRaises(ValueError):m.regular_bytes(root/'link')


class CollectorBindings(unittest.TestCase):
    def setUp(self):
        import subprocess
        from types import SimpleNamespace
        self.temp=tempfile.TemporaryDirectory(prefix='producer fixture with spaces ')
        self.addCleanup(self.temp.cleanup);self.root=Path(self.temp.name).resolve();self.m=module();self.source=self.root/'source';self.source.mkdir()
        self.lock=b'version=4\n[[package]]\nname="sample"\nversion="1.0.0"\nsource="registry+https://github.com/rust-lang/crates.io-index"\nchecksum="'+b'a'*64+b'"\n'
        (self.source/'Cargo.toml').write_text('[package]\nname="redis-cli-rs"\nversion="0.1.0"\n[features]\ndefault=[]\ntls=[]\n')
        (self.source/'Cargo.lock').write_bytes(self.lock);(self.source/'licenses/upstream').mkdir(parents=True);(self.source/'licenses/upstream/PROVENANCE.json').write_text(json.dumps({'source_commit':'6'*40}))
        for name in ('LICENSE','NOTICE',*('licenses/upstream/'+name for name in self.m.UPSTREAM_FILES if name!='PROVENANCE.json')):
            (self.source/name).write_bytes(b'synthetic source full text notice')
        def git(*args):return subprocess.run(['git','-C',str(self.source),*args],check=True,capture_output=True,timeout=5).stdout
        git('init','-q');git('add','.');git('-c','user.name=Fixture','-c','user.email=fixture@example.invalid','commit','-qm','producer source')
        self.git=git
        self.commit=git('rev-parse','HEAD').decode().strip()
        self.compiler={'rustc_vv':'rustc 1.96.0 (ac68faa20 2026-05-25)\nbinary: rustc\ncommit-hash: '+('b'*40)+'\ncommit-date: 2026-05-25\nhost: x86_64-unknown-linux-gnu\nrelease: 1.96.0\nLLVM version: 22.1.2\n','commit':'b'*40}
        self.binary=self.root/'redis-cli';self.binary.write_bytes(b'nonexecuted synthetic fixture')
        self.report=self.root/'inspection.txt';self.report.write_bytes(ELF)
        self.licenses=self.root/'licenses';self.licenses.mkdir();self.smoke=self.root/'smoke';self.smoke.mkdir()
        self.args=SimpleNamespace(binary=self.binary,source=self.source,commit=self.commit,repository_url='https://example.org/redis-cli-rs',target='x86_64-unknown-linux-gnu',features='default',license_bundle=self.licenses,smoke_dir=self.smoke,dependency_report=self.report,inspection='llvm-readobj',output=self.root/'output',openssl_header=None,libssl=None,libcrypto=None,openssl_notice=None,openssl_source_url=None)
        self.write_license();self.write_smoke()

    def write_license(self):
        m=self.m;payloads={'crates/sample-1.0.0/LICENSE':b'synthetic full text notice','rust/COPYRIGHT.html':b'synthetic Rust report','rust/licenses/MIT.txt':b'synthetic MIT text','rust/licenses/Apache-2.0.txt':b'synthetic Apache text','rust/rustc-Vv.txt':self.compiler['rustc_vv'].encode()}
        files=[]
        for name,data in payloads.items():
            path=self.licenses/name;path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(data);files.append({'path':name,'size':len(data),'sha256':m.sha(data)})
        manifest=dict(schema_version=1,cargo_lock_sha256=m.sha(self.lock),scope='synthetic',license_policy='full text',excluded_scope='native separate',source_policy='synthetic',rust=dict(scope='synthetic',rustc_vv=self.compiler['rustc_vv'],notices=[]),packages=[dict(name='sample',version='1.0.0',source='registry+https://github.com/rust-lang/crates.io-index',archive_sha256='a'*64,declared_license='MIT',declared_license_file='LICENSE',repository='https://example.org/sample',cargo_toml_sha256='c'*64,vcs_info=None,notices=[dict(path='LICENSE',size=len(payloads['crates/sample-1.0.0/LICENSE']),sha256=m.sha(payloads['crates/sample-1.0.0/LICENSE']))])],files=files)
        payloads['MANIFEST.json']=m.encode(manifest);(self.licenses/'MANIFEST.json').write_bytes(payloads['MANIFEST.json']);(self.licenses/'SHA256SUMS').write_bytes(''.join(m.sha(data)+'  '+name+'\n' for name,data in sorted(payloads.items())).encode())

    def write_smoke(self,tls=False):
        m=self.m;manifest=dict(candidate={'sha256':m.sha(self.binary.read_bytes())},reference_self=False,tls_feature=tls,source_pin='6'*40,runtime={'system':'Linux','os_name':'posix','machine':'x86_64'},version_hex=b'redis-cli fixture\n'.hex(),tool_sha256='d'*64)
        names=m.BASE_CASES+(('tls-ping','tls-binary-echo') if tls else ());rows=[]
        for name in names:
            required=m.BASE_ASSERTIONS|(m.WIRE_ASSERTIONS if name not in ('version','help') else set())|({'actual_tls_and_sni','assets_unchanged'} if name.startswith('tls-') else set())
            rows.append(dict(case=name,passed=True,assertions={key:True for key in required}))
        summary=dict(all_passed=True,passed=len(rows),total=len(rows),results=rows,manifest='manifest.json');(self.smoke/'manifest.json').write_bytes(m.encode(manifest));(self.smoke/'summary.json').write_bytes(m.encode(summary))

    def collect(self):
        from unittest.mock import patch
        with patch.object(self.m,'toolchain',return_value=self.compiler):return self.m.collect(self.args)

    def test_msvc_collection_temporarily_requires_reviewed_crt_provenance(self):
        for target, machine, raw in (
                ('x86_64-pc-windows-msvc', 'AMD64', PE),
                ('aarch64-pc-windows-msvc', 'ARM64', PE.replace(b'COFF-x86-64', b'COFF-ARM64').replace(b'Arch: x86_64', b'Arch: aarch64').replace(b'IMAGE_FILE_MACHINE_AMD64', b'IMAGE_FILE_MACHINE_ARM64'))):
            self.args.target=target;self.args.output=self.root/target;self.report.write_bytes(raw)
            self.write_smoke()
            path=self.smoke/'manifest.json';manifest=json.loads(path.read_bytes())
            manifest['runtime']=dict(system='Windows',os_name='nt',machine=machine)
            path.write_bytes(self.m.encode(manifest))
            # Format and native smoke are otherwise valid; neither establishes
            # selected CRT inputs or notice coverage for an executable package.
            self.m.parse_inspection(raw,target,'llvm-readobj')
            with self.subTest(target=target),self.assertRaisesRegex(ValueError,'temporarily blocked.*static CRT.*provenance'):
                self.collect()
            self.assertFalse(self.args.output.exists())

    def test_msvc_collection_cannot_bypass_gate_with_fabricated_components(self):
        from unittest.mock import patch
        self.args.target='x86_64-pc-windows-msvc';self.report.write_bytes(PE)
        self.write_smoke()
        path=self.smoke/'manifest.json';manifest=json.loads(path.read_bytes())
        manifest['runtime']=dict(system='Windows',os_name='nt',machine='AMD64')
        path.write_bytes(self.m.encode(manifest))
        fake=dict(id='msvc-crt',name='MSVC-CRT',version='14.44.0',distribution='bundled',linkage='static',source_url='https://example.org/terms',notice_kind='full-text',notice_sha256='e'*64)
        with patch.object(self.m,'os_components',return_value=[fake]):
            with self.assertRaisesRegex(ValueError,'temporarily blocked.*static CRT.*provenance'):
                self.collect()
        self.assertFalse(self.args.output.exists())

    def test_msvc_tls_collection_requires_reviewed_crt_provenance(self):
        self.args.target='x86_64-pc-windows-msvc';self.args.features='tls';self.report.write_bytes(PE)
        self.write_smoke(True)
        path=self.smoke/'manifest.json';manifest=json.loads(path.read_bytes())
        manifest['runtime']=dict(system='Windows',os_name='nt',machine='AMD64')
        path.write_bytes(self.m.encode(manifest))
        self.args.openssl_header=self.root/'opensslv.h';self.args.openssl_header.write_bytes(b'# define OPENSSL_VERSION_TEXT "OpenSSL 3.0.13 30 Jan 2024"\n')
        self.args.libssl=self.root/'libssl.lib';self.args.libssl.write_bytes(b'!<arch>\nssl fixture')
        self.args.libcrypto=self.root/'libcrypto.lib';self.args.libcrypto.write_bytes(b'!<arch>\ncrypto fixture')
        self.args.openssl_notice=self.root/'openssl-notice.txt';self.args.openssl_notice.write_bytes(b'synthetic full OpenSSL notice')
        self.args.openssl_source_url='https://example.org/openssl'
        with self.assertRaisesRegex(ValueError,'temporarily blocked.*static CRT.*provenance'):
            self.collect()
        self.assertFalse(self.args.output.exists())

    def test_non_msvc_collection_controls_keep_existing_scope(self):
        for target, system, os_name, machine, raw, inspection in (
                ('x86_64-unknown-linux-gnu','Linux','posix','x86_64',ELF,'llvm-readobj'),
                ('aarch64-apple-darwin','Darwin','posix','arm64',MACH,'llvm-objdump'),
                ('x86_64-pc-windows-gnu','Windows','nt','AMD64',PE,'llvm-readobj')):
            self.args.target=target;self.args.output=self.root/target;self.args.inspection=inspection;self.report.write_bytes(raw)
            self.write_smoke()
            path=self.smoke/'manifest.json';manifest=json.loads(path.read_bytes())
            manifest['runtime']=dict(system=system,os_name=os_name,machine=machine)
            path.write_bytes(self.m.encode(manifest))
            with self.subTest(target=target):
                result=self.collect()
                self.assertEqual(result['compatibility_status'],'not-accepted')
                self.assertEqual(json.loads((self.args.output/'build-record.json').read_bytes())['artifact']['target'],target)
        # These are synthetic branch controls, not native-platform acceptance.

    def test_valid_default_records_bind_all_inputs_and_refuse_overwrite(self):
        result=self.collect();record=json.loads((self.args.output/'build-record.json').read_bytes());linkage=json.loads((self.args.output/'linkage.json').read_bytes());evidence=json.loads((self.args.output/'producer-evidence.json').read_bytes())
        self.assertEqual(result['compatibility_status'],'not-accepted');self.assertEqual(record['source']['commit'],self.commit);self.assertEqual(record['source']['lock_sha256'],self.m.sha(self.lock));self.assertEqual(record['linkage_report_sha256'],self.m.sha((self.args.output/'linkage.json').read_bytes()));self.assertIsNone(linkage['evidence']['openssl']);self.assertEqual(evidence['raw_inspection_sha256'],self.m.sha(ELF))
        public=(self.args.output/'build-record.json').read_text()+(self.args.output/'producer-evidence.json').read_text();self.assertNotIn(str(self.root),public);self.assertEqual({p.name for p in self.args.output.iterdir()},{'build-record.json','linkage.json','producer-evidence.json','SHA256SUMS'})
        before={p.name:p.read_bytes() for p in self.args.output.iterdir()}
        with self.assertRaises(FileExistsError):self.collect()
        self.assertEqual(before,{p.name:p.read_bytes() for p in self.args.output.iterdir()})

    def test_immutable_objects_ignore_modified_checkout_and_reject_head_alias(self):
        (self.source/'Cargo.lock').write_bytes(b'dirty checkout lock')
        self.collect();self.assertEqual(json.loads((self.args.output/'build-record.json').read_bytes())['source']['lock_sha256'],self.m.sha(self.lock))
        self.args.output=self.root/'other';self.args.commit='HEAD'
        with self.assertRaises(ValueError):self.collect()
        self.assertFalse(self.args.output.exists())

    def test_missing_immutable_source_notice_cannot_get_a_build_record(self):
        self.git('rm','-q','NOTICE');self.git('-c','user.name=Fixture','-c','user.email=fixture@example.invalid','commit','-qm','missing notice')
        self.args.commit=self.git('rev-parse','HEAD').decode().strip()
        with self.assertRaises(ValueError):self.collect()
        self.assertFalse(self.args.output.exists())

    def test_source_package_and_license_binding_rejections(self):
        self.args.commit='f'*40
        import subprocess
        with self.assertRaises((ValueError,subprocess.SubprocessError)):self.collect()
        self.args.commit=self.commit
        path=self.licenses/'MANIFEST.json';data=json.loads(path.read_bytes());data['cargo_lock_sha256']='f'*64;path.write_bytes(self.m.encode(data))
        with self.assertRaises(ValueError):self.collect()
        self.assertFalse(self.args.output.exists())

    def test_license_payload_compiler_and_extra_file_rejections(self):
        (self.licenses/'rust/licenses/MIT.txt').write_bytes(b'tampered')
        with self.assertRaises(ValueError):self.collect()
        self.write_license();(self.licenses/'extra').write_bytes(b'extra')
        with self.assertRaises(ValueError):self.collect()
        (self.licenses/'extra').unlink();self.compiler['rustc_vv']=self.compiler['rustc_vv'].replace('1.96.0','1.95.0')
        with self.assertRaises(ValueError):self.collect()
        self.assertFalse(self.args.output.exists())

    def test_smoke_missing_false_wrong_binary_foreign_or_surrogate_rejected(self):
        for mutate in ('binary','foreign','self','incomplete','false','boolean-count'):
            self.write_smoke();path=self.smoke/'manifest.json';manifest=json.loads(path.read_bytes());summary=json.loads((self.smoke/'summary.json').read_bytes())
            if mutate=='binary':manifest['candidate']['sha256']='f'*64
            elif mutate=='foreign':manifest['runtime']['system']='Windows'
            elif mutate=='self':manifest['reference_self']=True
            elif mutate=='incomplete':summary['results'].pop()
            elif mutate=='false':summary['results'][0]['assertions']['empty_stderr']=False
            else:summary['passed']=True
            path.write_bytes(self.m.encode(manifest));(self.smoke/'summary.json').write_bytes(self.m.encode(summary))
            with self.subTest(mutate=mutate),self.assertRaises(ValueError):self.collect()
        self.assertFalse(self.args.output.exists())

    def test_tls_full_evidence_and_no_native_file_copy(self):
        self.args.features='tls';self.write_smoke(True)
        self.args.openssl_header=self.root/'opensslv.h';self.args.openssl_header.write_bytes(b'# define OPENSSL_VERSION_TEXT "OpenSSL 3.0.13 30 Jan 2024"\n')
        self.args.libssl=self.root/'libssl.a';self.args.libssl.write_bytes(b'!<arch>\nssl fixture')
        self.args.libcrypto=self.root/'libcrypto.a';self.args.libcrypto.write_bytes(b'!<arch>\ncrypto fixture')
        self.args.openssl_notice=self.root/'openssl-notice.txt';self.args.openssl_notice.write_bytes(b'synthetic full OpenSSL notice');self.args.openssl_source_url='https://www.openssl.org/source/'
        self.collect();report=json.loads((self.args.output/'linkage.json').read_bytes());record=json.loads((self.args.output/'build-record.json').read_bytes());proof=report['evidence']['openssl'];self.assertEqual(proof['version_text'],'OpenSSL 3.0.13 30 Jan 2024');self.assertEqual({v['name'] for v in proof['libraries']},{'libssl.a','libcrypto.a'});self.assertEqual(record['native_components'][-1]['version'],'3.0.13');self.assertEqual(proof['header_sha256'],self.m.sha(self.args.openssl_header.read_bytes()));self.assertFalse(list(self.args.output.glob('*.a')))

    def test_symlink_git_notice_cannot_select_a_checkout_target(self):
        path=self.source/'NOTICE';path.unlink()
        try:path.symlink_to('Cargo.lock')
        except OSError:self.skipTest('symlink permission unavailable')
        self.git('add','NOTICE');self.git('-c','user.name=Fixture','-c','user.email=fixture@example.invalid','commit','-qm','symlink notice')
        self.args.commit=self.git('rev-parse','HEAD').decode().strip()
        with self.assertRaises(ValueError):self.collect()
        self.assertFalse(self.args.output.exists())

    def test_symlink_output_ancestor_never_gets_created_payloads(self):
        real=self.root/'real';real.mkdir()
        try:(self.root/'alias').symlink_to(real,target_is_directory=True)
        except OSError:self.skipTest('symlink permission unavailable')
        self.args.output=self.root/'alias/output'
        with self.assertRaises(ValueError):self.collect()
        self.assertEqual(list(real.iterdir()),[])

    def test_default_cannot_collect_supplied_openssl_inputs(self):
        self.args.openssl_header=self.root/'unreadable-header'
        with self.assertRaises(ValueError):self.collect()
        self.assertFalse(self.args.output.exists())

    def test_partial_tls_flags_and_credential_url_fail_before_output(self):
        self.args.features='tls'
        with self.assertRaises(ValueError):self.collect()
        self.args.features='default';self.args.repository_url='https://secret@example.org/source'
        with self.assertRaises(ValueError):self.collect()
        self.assertFalse(self.args.output.exists())


if __name__=='__main__':unittest.main()
