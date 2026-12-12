"""Independent readback mutations; reuse producer setup, not its test suite."""
import copy
import gzip
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import stat
import tarfile
import unittest
import zipfile

ROOT=Path(__file__).resolve().parents[1]


def load(name,path):
    spec=importlib.util.spec_from_file_location(name,path);module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);return module


def digest(value):return hashlib.sha256(value).hexdigest()


def encoded(value):return (json.dumps(value,sort_keys=True,indent=2,ensure_ascii=True)+'\n').encode()


class VerifyExecutablePackage(unittest.TestCase):
    def setUp(self):
        self.verifier=load('archive_verifier',ROOT/'tools/verify-executable-package.py')
        fixture_path=Path(os.environ.get('RCLI_PACKAGER_FIXTURE',Path(__file__).with_name('test_package_executable.py')))
        fixture_module=load('packager_fixture',fixture_path)
        self.fixture=fixture_module.ExecutablePackageTests();self.fixture.setUp();self.addCleanup(self.fixture.doCleanups)
        self.root=self.fixture.root;self.sequence=0

    def source(self,fmt='tar.gz',tls=False,accepted=False):
        if tls:self.fixture.add_openssl()
        if accepted:self.fixture.record['compatibility_status']='accepted'
        self.fixture.save();self.sequence+=1;name='source'+str(self.sequence)+'.'+fmt;result=self.fixture.package(name,fmt);archive=self.root/name
        if fmt=='zip':
            with zipfile.ZipFile(archive) as z:entries=[(i.filename,z.read(i),i.external_attr>>16 & 0o777,'file') for i in z.infolist()]
        else:
            with tarfile.open(archive) as t:entries=[(i.name,t.extractfile(i).read(),i.mode,'file') for i in t.getmembers()]
        return archive,result['archive_root'],entries

    def write(self,entries,fmt='tar.gz',comment=b'',metadata=None):
        self.sequence+=1;archive=self.root/('mutated'+str(self.sequence)+'.'+fmt)
        if fmt=='tar.gz':
            with archive.open('wb') as raw,gzip.GzipFile(filename='',fileobj=raw,mode='wb',mtime=0,compresslevel=9) as gz,tarfile.open(fileobj=gz,mode='w',format=tarfile.USTAR_FORMAT) as t:
                for name,data,mode,kind in sorted(entries,key=lambda x:x[0]):
                    i=tarfile.TarInfo(name);i.mode=mode;i.uid=i.gid=i.mtime=0;i.size=len(data)
                    if kind=='symlink':i.type=tarfile.SYMTYPE;i.linkname='NOTICE';i.size=0
                    if kind=='hardlink':i.type=tarfile.LNKTYPE;i.linkname='NOTICE';i.size=0
                    if kind=='directory':i.type=tarfile.DIRTYPE;i.size=0
                    if metadata:metadata(i)
                    t.addfile(i,io.BytesIO(data) if i.isfile() else None)
        else:
            with zipfile.ZipFile(archive,'w',compression=zipfile.ZIP_STORED) as z:
                z.comment=comment
                for name,data,mode,kind in sorted(entries,key=lambda x:x[0]):
                    i=zipfile.ZipInfo(name,date_time=(1980,1,1,0,0,0));i.create_system=3;i.external_attr=((stat.S_IFLNK if kind=='symlink' else stat.S_IFDIR if kind=='directory' else stat.S_IFREG)|mode)<<16;i.compress_type=zipfile.ZIP_STORED
                    if metadata:metadata(i)
                    z.writestr(i,data)
        return archive

    def rebuilt(self,root,entries,changes=None,mutate_manifest=None):
        values={name:(data,mode,kind) for name,data,mode,kind in entries}
        for name,value in (changes or {}).items():values[root+'/'+name]=(value,values[root+'/'+name][1],'file')
        manifest=json.loads(values[root+'/MANIFEST.json'][0]);manifest['files']=[dict(path=name[len(root)+1:],size=len(data),sha256=digest(data),mode='0755' if mode==0o755 else '0644') for name,(data,mode,kind) in sorted(values.items()) if name not in (root+'/MANIFEST.json',root+'/SHA256SUMS')]
        if mutate_manifest:mutate_manifest(manifest)
        values[root+'/MANIFEST.json']=(encoded(manifest),0o644,'file')
        sums=''.join(digest(data)+'  '+name[len(root)+1:]+'\n' for name,(data,mode,kind) in sorted(values.items()) if name!=root+'/SHA256SUMS').encode();values[root+'/SHA256SUMS']=(sums,0o644,'file')
        return [(name,*value) for name,value in values.items()]

    def verify(self,archive,fmt='tar.gz',output=None,checksum=None):
        self.sequence+=1;output=output or self.root/('extract'+str(self.sequence));return self.verifier.verify(archive,checksum or digest(archive.read_bytes()),fmt,output),output

    def reject(self,archive,fmt='tar.gz'):
        output=self.root/('must-not-exist'+str(self.sequence))
        with self.assertRaises((ValueError,OSError,tarfile.TarError,zipfile.BadZipFile)):self.verify(archive,fmt,output)
        self.assertFalse(output.exists())

    def test_success_both_formats_exact_bytes_and_modes(self):
        for fmt in ('tar.gz','zip'):
            archive,root,entries=self.source(fmt);result,out=self.verify(archive,fmt)
            self.assertEqual(result['archive_root'],root);self.assertEqual(result['binary_relpath'],root+'/bin/redis-cli');self.assertEqual(result['compatibility_status'],'not-accepted');self.assertEqual(result['members'],len(entries));self.assertEqual(result['archive_sha256'],digest(archive.read_bytes()))
            for name,data,mode,kind in entries:
                path=out/name;self.assertEqual(path.read_bytes(),data)
                if os.name=='posix':self.assertEqual(path.stat().st_mode&0o777,mode)
            self.assertEqual({p.relative_to(out).as_posix() for p in out.rglob('*') if p.is_file()},{x[0] for x in entries})

    def test_tls_native_evidence_and_notice_success(self):
        archive,root,entries=self.source(tls=True);result,out=self.verify(archive);self.assertTrue((out/root/'licenses/native/openssl.txt').is_file());self.assertEqual(result['compatibility_status'],'not-accepted')

    def test_accepted_status_is_preserved_not_inferred(self):
        archive,root,entries=self.source(accepted=True);result,out=self.verify(archive);self.assertEqual(result['compatibility_status'],'accepted')

    def test_hash_checked_before_parsing_or_output(self):
        from unittest.mock import patch
        archive,root,entries=self.source()
        with patch.object(self.verifier,'read_tar',side_effect=AssertionError('parser must not run')):
            with self.assertRaises(ValueError):self.verify(archive,checksum='0'*64)

    def test_paths_absolute_drive_parent_empty_and_device_rejected(self):
        archive,root,entries=self.source()
        for name in ('/absolute','C:/drive',root+'/../outside',root+'//empty',root+'/./dot',root+'/CON.txt',root+'/trailing.'):
            with self.subTest(name=name):self.reject(self.write(entries+[(name,b'x',0o644,'file')]))

    def test_duplicate_casefold_and_file_parent_collisions(self):
        archive,root,entries=self.source()
        for additions in ([entries[0]],[(root+'/license',b'x',0o644,'file')],[(root+'/LICENSE/child',b'x',0o644,'file')]):self.reject(self.write(entries+additions))

    def test_multiple_roots_rejected(self):
        archive,root,entries=self.source();self.reject(self.write(entries+[('other/NOTICE',b'x',0o644,'file')]))

    def test_tar_links_and_directories_are_rejected(self):
        archive,root,entries=self.source()
        for kind in ('symlink','hardlink','directory'):self.reject(self.write(entries+[(root+'/unsafe',b'',0o644,kind)]))

    def test_zip_symlink_and_directory_rejected(self):
        archive,root,entries=self.source('zip')
        for kind in ('symlink','directory'):self.reject(self.write(entries+[(root+'/unsafe',b'NOTICE',0o644,kind)],'zip'),'zip')

    def test_tar_metadata_and_wrong_executable_mode_rejected(self):
        archive,root,entries=self.source()
        self.reject(self.write(entries,metadata=lambda i:setattr(i,'mtime',1)))
        self.reject(self.write(entries,metadata=lambda i:setattr(i,'uid',1000)))
        self.reject(self.write([(n,d,0o644 if n.endswith('/bin/redis-cli') else m,k) for n,d,m,k in entries]))

    def test_zip_timestamps_comments_and_noncanonical_container_rejected(self):
        archive,root,entries=self.source('zip')
        self.reject(self.write(entries,'zip',comment=b'comment'),'zip')
        self.reject(self.write(entries,'zip',metadata=lambda i:setattr(i,'date_time',(2020,1,1,0,0,0))),'zip')
        prefixed=self.root/'prefixed.zip';prefixed.write_bytes(b'prefix'+archive.read_bytes());self.reject(prefixed,'zip')

    def test_tar_trailing_data_and_gzip_metadata_rejected(self):
        archive,root,entries=self.source();raw=bytearray(archive.read_bytes());raw[4]=1;bad=self.root/'mtime.tar.gz';bad.write_bytes(raw);self.reject(bad)
        bad=self.root/'trailing.tar.gz';bad.write_bytes(archive.read_bytes()+b'junk');self.reject(bad)

    def test_payload_corruption_with_updated_archive_pin_rejected(self):
        archive,root,entries=self.source();changed=[(n,b'tampered' if n==root+'/LICENSE' else d,m,k) for n,d,m,k in entries];self.reject(self.write(changed))

    def test_main_checksum_extra_or_missing_entries_rejected(self):
        archive,root,entries=self.source()
        for data in (b'',b'0'*64+b'  extra\n'):
            changed=[(n,data if n==root+'/SHA256SUMS' else d,m,k) for n,d,m,k in entries];self.reject(self.write(changed))

    def test_manifest_file_set_size_digest_mode_and_duplicate_rejected(self):
        archive,root,entries=self.source()
        mutations=(lambda m:m['files'].pop(),lambda m:m['files'][0].update(size=True),lambda m:m['files'][0].update(sha256='0'*64),lambda m:m['files'][0].update(mode='0777'),lambda m:m['files'].append(copy.deepcopy(m['files'][0])))
        for mutate in mutations:self.reject(self.write(self.rebuilt(root,entries,mutate_manifest=mutate)))

    def test_build_record_pin_and_manifest_build_mismatch_rejected(self):
        archive,root,entries=self.source()
        self.reject(self.write(self.rebuilt(root,entries,mutate_manifest=lambda m:m.update(build_record_sha256='0'*64))))
        self.reject(self.write(self.rebuilt(root,entries,mutate_manifest=lambda m:m['build']['artifact'].update(version='9.9.9'))))

    def test_declared_root_and_status_mismatch_rejected(self):
        archive,root,entries=self.source()
        for key,value in (('archive_root','other-root'),('compatibility_status','accepted')):self.reject(self.write(self.rebuilt(root,entries,mutate_manifest=lambda m,k=key,v=value:m.update({k:v}))))

    def test_executable_hash_binding_even_after_outer_rehash(self):
        archive,root,entries=self.source();self.reject(self.write(self.rebuilt(root,entries,{'bin/redis-cli':b'wrong executable'})))

    def test_nested_license_checksum_set_and_payload_rejected(self):
        archive,root,entries=self.source()
        for path,value in (('licenses/dependencies/SHA256SUMS',b'0'*64+b'  unexpected\n'),('licenses/dependencies/rust/licenses/MIT.txt',b'changed')):self.reject(self.write(self.rebuilt(root,entries,{path:value})))

    def test_linkage_pin_and_smoke_binary_binding_rejected(self):
        archive,root,entries=self.source();values={n:d for n,d,m,k in entries};linkage=json.loads(values[root+'/provenance/linkage.json']);linkage['binary_sha256']='0'*64
        self.reject(self.write(self.rebuilt(root,entries,{'provenance/linkage.json':encoded(linkage)})))
        smoke=json.loads(values[root+'/provenance/smoke.json']);smoke['binary_sha256']='0'*64
        self.reject(self.write(self.rebuilt(root,entries,{'provenance/smoke.json':encoded(smoke)})))

    def test_duplicate_json_and_unknown_schema_rejected(self):
        archive,root,entries=self.source();values={n:d for n,d,m,k in entries};raw=values[root+'/MANIFEST.json'];duplicate=raw.replace(b'"schema_version": 1',b'"schema_version": 1, "schema_version": 1')
        self.reject(self.write([(n,duplicate if n==root+'/MANIFEST.json' else d,m,k) for n,d,m,k in entries]))
        self.reject(self.write(self.rebuilt(root,entries,mutate_manifest=lambda m:m.update(schema_version=99))))

    def test_existing_output_and_symlink_ancestor_unchanged(self):
        archive,root,entries=self.source();out=self.root/'existing';out.mkdir();(out/'keep').write_bytes(b'keep')
        with self.assertRaises(FileExistsError):self.verify(archive,output=out)
        self.assertEqual((out/'keep').read_bytes(),b'keep');real=self.root/'real';real.mkdir()
        try:(self.root/'link').symlink_to(real,target_is_directory=True)
        except OSError:self.skipTest('symlink permission unavailable')
        with self.assertRaises(ValueError):self.verify(archive,output=self.root/'link/new')
        self.assertEqual(list(real.iterdir()),[])


if __name__=='__main__':unittest.main()
