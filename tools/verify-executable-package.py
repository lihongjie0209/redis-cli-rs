#!/usr/bin/env python3
"""Verify ONE pinned schema1 executable package, then write validated files.

No execution, fetching, archive discovery or external cleanup. Internal producer
claims are checked for consistency, not independently attested or promoted.
Only canonical embedded build-record/linkage pins are accepted. Extraction uses
exclusive regular-file writes after ALL validation, never extractall.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import tarfile
from urllib.parse import urlsplit
import zipfile
import zlib

TARGETS={
    'x86_64-unknown-linux-gnu':('Linux',('x86_64','amd64')),
    'aarch64-unknown-linux-gnu':('Linux',('aarch64','arm64')),
    'x86_64-apple-darwin':('Darwin',('x86_64','amd64')),
    'aarch64-apple-darwin':('Darwin',('aarch64','arm64')),
    'x86_64-pc-windows-msvc':('Windows',('amd64','x86_64')),
    'aarch64-pc-windows-msvc':('Windows',('arm64','aarch64')),
    'x86_64-pc-windows-gnu':('Windows',('amd64','x86_64')),
}
UPSTREAM_FILES=('CRC16-NOTICE.txt','HDR-CC0.txt','HDR-LICENSE.txt','Redis-CONTRIBUTIONS.txt','Redis-LICENSE.txt','SipHash-NOTICE.txt','dictionary-NOTICE.txt','hiredis-COPYING.txt','linenoise-NOTICE.txt','PROVENANCE.json')
BASE_CASES=('version','help','ping','binary-echo','stdin-echo')
BASE_ASSERTIONS={'native_status_zero','no_spawn_failure','empty_stderr','exact_output','snapshot_unchanged'}
WIRE_ASSERTIONS={'exact_command','exact_raw_resp','peer_healthy'}
PROVENANCE_POLICY='Producer-supplied immutable build record; consistency verified, not independent historical build attestation. Selected native smoke is not full compatibility acceptance.'
NATIVE_POLICY='Bundled native components have explicit supplied full-text notices. OS-provided libraries are named, not physically redistributed or granted a fabricated license. No unrelated runtime/system files collected.'


def sha(data):return hashlib.sha256(data).hexdigest()


def encode(value):return (json.dumps(value,indent=2,sort_keys=True,ensure_ascii=True)+'\n').encode()


def fields(value,expected,context):
    if not isinstance(value,dict) or set(value)!=set(expected):raise ValueError(context+': missing or unknown fields')


def digest(value,length=64):
    if not isinstance(value,str) or not re.fullmatch('[0-9a-f]{'+str(length)+'}',value):raise ValueError('invalid full lowercase digest')
    return value


def identifier(value):
    if not isinstance(value,str) or not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_.+-]*',value):raise ValueError('unsafe identifier')
    return value


def safe_name(name):
    if not isinstance(name,str) or not name or name.startswith('/') or '\\' in name or ':' in name or any(ord(c)<32 for c in name) or any(p in ('','.','..') for p in name.split('/')):raise ValueError('unsafe logical archive path')
    for part in name.split('/'):
        if part.endswith(('.', ' ')) or re.fullmatch(r'(?i)(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\..*)?',part):raise ValueError('unsafe portable archive path')
    return name


def public_metadata(value):
    if isinstance(value,dict):
        for key,item in value.items():public_metadata(key);public_metadata(item)
    elif isinstance(value,list):
        for item in value:public_metadata(item)
    elif isinstance(value,str) and re.search(r'(?:^|[\s"=])(?:/(?:root|home|Users|tmp|private|mnt|temp|var/(?:tmp|folders)|run/user|dev/shm)/|[A-Za-z]:[\\/])',value):raise ValueError('private machine path in metadata')


def public_url(value):
    if not isinstance(value,str):raise ValueError('public URL required')
    parsed=urlsplit(value)
    if parsed.scheme not in ('http','https') or not parsed.hostname or parsed.username or parsed.password or parsed.query or parsed.fragment or '\\' in value or any(ord(c)<33 for c in value):raise ValueError('unsafe public source URL')


def json_data(data):
    def pairs(items):
        result={}
        for key,value in items:
            if key in result:raise ValueError('duplicate JSON key')
            result[key]=value
        return result
    def constant(value):raise ValueError('invalid JSON constant '+value)
    return json.loads(data,object_pairs_hook=pairs,parse_constant=constant)


def linklike(path):
    metadata=path.lstat()
    return stat.S_ISLNK(metadata.st_mode) or bool(getattr(metadata,'st_file_attributes',0)&getattr(stat,'FILE_ATTRIBUTE_REPARSE_POINT',0x400))


def regular_bytes(path):
    path=Path(path).absolute()
    for part in (*reversed(path.parents),path):
        mode=part.lstat().st_mode
        if linklike(part):raise ValueError('symlink/reparse input rejected')
        if part==path and not stat.S_ISREG(mode):raise ValueError('archive must be regular file')
    return path.read_bytes()


def read_tar(raw):
    if raw[:10]!=b'\x1f\x8b\x08\x00\x00\x00\x00\x00\x02\xff':raise ValueError('noncanonical gzip header')
    decoder=zlib.decompressobj(31);data=decoder.decompress(raw)+decoder.flush()
    if not decoder.eof or decoder.unused_data or decoder.unconsumed_tail:raise ValueError('truncated/concatenated/trailing gzip data')
    entries=[];offset=0
    while offset+512<=len(data):
        header=data[offset:offset+512]
        if header==bytes(512):
            expected=((offset+1024+10239)//10240)*10240-offset
            if len(data)-offset!=expected or any(data[offset:]):raise ValueError('noncanonical tar end padding')
            return entries
        item=tarfile.TarInfo.frombuf(header,'utf-8','strict')
        if item.type!=tarfile.REGTYPE or not item.isfile():raise ValueError('only regular tar members allowed')
        if item.uid!=0 or item.gid!=0 or item.mtime!=0 or item.uname or item.gname or item.linkname or item.devmajor!=0 or item.devminor!=0 or item.mode not in (0o644,0o755):raise ValueError('noncanonical tar metadata')
        canonical=tarfile.TarInfo(item.name);canonical.size=item.size;canonical.mode=item.mode;canonical.uid=canonical.gid=canonical.mtime=0;canonical.uname=canonical.gname=''
        if header!=canonical.tobuf(format=tarfile.USTAR_FORMAT,encoding='utf-8',errors='strict'):raise ValueError('noncanonical USTAR header')
        start=offset+512;end=start+item.size;padded=(end+511)//512*512
        if item.size<0 or padded>len(data) or any(data[end:padded]):raise ValueError('truncated/nonzero tar member padding')
        entries.append((item.name,data[start:end],item.mode));offset=padded
    raise ValueError('missing tar end markers')


def read_zip(raw):
    entries=[]
    with zipfile.ZipFile(io.BytesIO(raw),'r') as archive:
        if archive.comment:raise ValueError('ZIP comment not produced by packager')
        for item in archive.infolist():
            mode=item.external_attr>>16
            if item.is_dir() or not stat.S_ISREG(mode) or mode&0o7777 not in (0o644,0o755) or item.create_system!=3 or item.date_time!=(1980,1,1,0,0,0) or item.compress_type!=zipfile.ZIP_STORED or item.comment or item.flag_bits&1:raise ValueError('noncanonical/nonregular ZIP metadata')
            value=archive.read(item)
            if len(value)!=item.file_size:raise ValueError('ZIP size mismatch')
            entries.append((item.filename,value,mode&0o7777))
    # This checks local/central names and headers, hidden/unreferenced entries,
    # flags, ZIP64 when needed, prefixes/trailers and metadata, not just the
    # permissive central-directory view exposed by ZipFile.
    canonical=io.BytesIO()
    with zipfile.ZipFile(canonical,'w',compression=zipfile.ZIP_STORED) as archive:
        for name,value,mode in entries:
            item=zipfile.ZipInfo(name,date_time=(1980,1,1,0,0,0));item.create_system=3;item.external_attr=(stat.S_IFREG|mode)<<16;item.compress_type=zipfile.ZIP_STORED;archive.writestr(item,value)
    if canonical.getvalue()!=raw:raise ValueError('noncanonical ZIP container or local/central metadata')
    return entries


def namespace(entries):
    if not entries:raise ValueError('empty archive')
    names=[safe_name(name) for name,value,mode in entries]
    if names!=sorted(names):raise ValueError('packager member ordering differs')
    folded=set();roots=set()
    for name in names:
        if name.casefold() in folded:raise ValueError('duplicate/casefold member')
        folded.add(name.casefold());parts=name.split('/')
        if len(parts)<2:raise ValueError('every payload must be below a single root')
        roots.add(parts[0])
    if len(roots)!=1:raise ValueError('multiple archive roots')
    for name in folded:
        if any('/'.join(name.split('/')[:i]) in folded for i in range(1,len(name.split('/')))):raise ValueError('file/parent collision')
    root=roots.pop();return root,{name[len(root)+1:]:value for name,value,mode in entries},{name[len(root)+1:]:mode for name,value,mode in entries}


def checksums(payloads,filename):
    expected=''.join(sha(data)+'  '+name+'\n' for name,data in sorted(payloads.items()) if name!=filename).encode()
    if payloads.get(filename)!=expected:raise ValueError('checksum set differs: '+filename)


def rows_match(rows,payloads,modes=None):
    if not isinstance(rows,list):raise ValueError('manifest files list required')
    selected={};seen=set()
    for row in rows:
        fields(row,('path','size','sha256','mode') if modes is not None else ('path','size','sha256'),'manifest file')
        name=safe_name(row['path'])
        if name.casefold() in seen:raise ValueError('duplicate manifest file')
        seen.add(name.casefold());digest(row['sha256'])
        if name not in payloads or type(row['size']) is not int or row['size']<0 or row['size']!=len(payloads[name]) or row['sha256']!=sha(payloads[name]):raise ValueError('manifest file size/digest mismatch')
        if modes is not None and (row['mode'] not in ('0644','0755') or int(row['mode'],8)!=modes[name]):raise ValueError('manifest file mode mismatch')
        selected[name]=payloads[name]
    if set(selected)!=set(payloads):raise ValueError('manifest file set mismatch')


def build_record(data):
    record=json_data(data);fields(record,('schema_version','compatibility_status','artifact','source','toolchain','license_manifest_sha256','smoke','linkage_report_sha256','native_components'),'build record')
    if type(record['schema_version']) is not int or record['schema_version']!=1 or record['compatibility_status'] not in ('not-accepted','accepted'):raise ValueError('build schema/status unsupported')
    artifact=record['artifact'];fields(artifact,('name','version','target','features','binary_sha256','binary_size','cli_version_hex'),'artifact')
    if artifact['name']!='redis-cli-rs' or artifact['target'] not in TARGETS or artifact['features'] not in ([],['tls']):raise ValueError('artifact name/target/features unsupported')
    identifier(artifact['version']);digest(artifact['binary_sha256'])
    if type(artifact['binary_size']) is not int or artifact['binary_size']<=0 or not isinstance(artifact['cli_version_hex'],str) or not re.fullmatch(r'(?:[0-9a-f]{2})+',artifact['cli_version_hex']):raise ValueError('artifact size/version invalid')
    fields(record['source'],('repository_url','commit','lock_sha256'),'source');public_url(record['source']['repository_url']);digest(record['source']['commit'],40);digest(record['source']['lock_sha256'])
    fields(record['toolchain'],('rustc_vv','commit'),'toolchain');digest(record['toolchain']['commit'],40);text=record['toolchain']['rustc_vv']
    if not isinstance(text,str) or not text.endswith('\n') or len(text.splitlines())!=7:raise ValueError('compiler provenance malformed')
    lines=text.splitlines();prefixes=('binary: ','commit-hash: ','commit-date: ','host: ','release: ','LLVM version: ')
    if not re.fullmatch(r'rustc [A-Za-z0-9 .()+_-]+',lines[0]):raise ValueError('compiler provenance malformed')
    for line,prefix in zip(lines[1:],prefixes):
        if not line.startswith(prefix) or not re.fullmatch(r'[A-Za-z0-9 .()+_-]+',line[len(prefix):]):raise ValueError('compiler provenance malformed')
    if lines[1]!='binary: rustc' or lines[2]!='commit-hash: '+record['toolchain']['commit']:raise ValueError('compiler commit mismatch')
    digest(record['license_manifest_sha256']);digest(record['linkage_report_sha256']);fields(record['smoke'],('manifest_sha256','summary_sha256'),'smoke bindings')
    for value in record['smoke'].values():digest(value)
    if not isinstance(record['native_components'],list):raise ValueError('native component list required')
    seen=set()
    for component in record['native_components']:
        fields(component,('id','name','version','distribution','linkage','source_url','notice_kind','notice_sha256'),'native component')
        for key in ('id','name','version'):identifier(component[key])
        if component['id'].casefold() in seen:raise ValueError('duplicate native component')
        seen.add(component['id'].casefold());public_url(component['source_url'])
        if (component['distribution'],component['linkage']) not in (('bundled','static'),('os-provided','dynamic')):raise ValueError('unsupported native distribution/linkage')
        if component['notice_sha256'] is None:
            if component['distribution']=='bundled' or component['notice_kind'] is not None:raise ValueError('missing native notice')
        else:
            digest(component['notice_sha256'])
            if component['notice_kind']!='full-text':raise ValueError('full-text native notice required')
    openssl=[c for c in record['native_components'] if c['name'].casefold()=='openssl']
    if artifact['features']==['tls'] and (len(openssl)!=1 or openssl[0]['notice_sha256'] is None or not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+[A-Za-z0-9.+_-]*',openssl[0]['version'])):raise ValueError('TLS OpenSSL version/notice missing')
    public_metadata(record)
    if data!=encode(record):raise ValueError('noncanonical embedded build record')
    return record


def license_bundle(payloads,record):
    prefix='licenses/dependencies/';selected={name[len(prefix):]:data for name,data in payloads.items() if name.startswith(prefix)}
    if 'MANIFEST.json' not in selected or sha(selected['MANIFEST.json'])!=record['license_manifest_sha256']:raise ValueError('license manifest pin mismatch')
    manifest=json_data(selected['MANIFEST.json']);fields(manifest,('schema_version','cargo_lock_sha256','scope','license_policy','excluded_scope','source_policy','packages','rust','files'),'license manifest');public_metadata(manifest)
    if type(manifest['schema_version']) is not int or manifest['schema_version']!=1 or manifest['cargo_lock_sha256']!=record['source']['lock_sha256']:raise ValueError('license schema/lock binding mismatch')
    fields(manifest['rust'],('scope','rustc_vv','notices'),'license compiler')
    if manifest['rust']['rustc_vv']!=record['toolchain']['rustc_vv']:raise ValueError('license compiler binding mismatch')
    rows_match(manifest['files'],{name:data for name,data in selected.items() if name not in ('MANIFEST.json','SHA256SUMS')});checksums(selected,'SHA256SUMS')
    for name in ('rust/COPYRIGHT.html','rust/licenses/MIT.txt','rust/licenses/Apache-2.0.txt','rust/rustc-Vv.txt'):
        if name not in selected:raise ValueError('required Rust notice missing')
    if selected['rust/rustc-Vv.txt']!=record['toolchain']['rustc_vv'].encode():raise ValueError('Rust compiler text differs')
    if not isinstance(manifest['packages'],list):raise ValueError('license packages required')
    seen=set()
    for package in manifest['packages']:
        fields(package,('name','version','source','archive_sha256','declared_license','declared_license_file','repository','cargo_toml_sha256','vcs_info','notices'),'license package');identifier(package['name']);identifier(package['version']);digest(package['archive_sha256']);digest(package['cargo_toml_sha256'])
        key=(package['name'],package['version'],package['source'],package['archive_sha256'])
        if key in seen or not isinstance(package['source'],str) or not package['source'].startswith('registry+'):raise ValueError('duplicate/unsupported license package source')
        seen.add(key)
        if package['repository'] is not None:public_url(package['repository'])
        if package['declared_license_file'] is not None:safe_name(package['declared_license_file'])
        if not isinstance(package['notices'],list):raise ValueError('crate notices required')
        for notice in package['notices']:
            fields(notice,('path','size','sha256'),'crate notice');name='crates/'+package['name']+'-'+package['version']+'/'+safe_name(notice['path']);digest(notice['sha256'])
            if name not in selected or type(notice['size']) is not int or len(selected[name])!=notice['size'] or sha(selected[name])!=notice['sha256']:raise ValueError('crate notice metadata differs')
    return set(prefix+name for name in selected)


def linkage(payloads,record):
    data=payloads['provenance/linkage.json']
    if sha(data)!=record['linkage_report_sha256']:raise ValueError('embedded linkage pin mismatch')
    report=json_data(data);fields(report,('schema_version','binary_sha256','target','inspection','components','evidence'),'linkage')
    if data!=encode(report) or type(report['schema_version']) is not int or report['schema_version']!=1 or report['binary_sha256']!=record['artifact']['binary_sha256'] or report['target']!=record['artifact']['target'] or report['components']!=record['native_components'] or report['inspection'] not in ('readelf','otool','dumpbin','objdump','llvm-readobj','manual-reviewed'):raise ValueError('linkage record mismatch')
    evidence=report['evidence'];fields(evidence,('dynamic_libraries','openssl'),'native evidence');imports=evidence['dynamic_libraries']
    if not isinstance(imports,list):raise ValueError('dynamic import list required')
    seen=set()
    for name in imports:
        if not isinstance(name,str) or not name or '\\' in name or ':' in name or name.startswith('//') or any(ord(c)<33 for c in name) or any(part in ('','.','..') for part in name.lstrip('/').split('/')) or name.casefold() in seen:raise ValueError('unsafe/duplicate native import')
        seen.add(name.casefold())
    public_metadata(report)
    static=any(c['name'].casefold()=='openssl' and c['linkage']=='static' for c in record['native_components'])
    if static and any(re.match(r'(?:libssl|libcrypto|ssleay|libeay)',PurePosixPath(n).name,re.I) for n in imports):raise ValueError('static OpenSSL/dynamic import contradiction')
    openssl=evidence['openssl']
    if record['artifact']['features']!=['tls']:
        if openssl is not None:raise ValueError('default OpenSSL evidence must be null')
    else:
        fields(openssl,('version_text','header_sha256','libraries'),'OpenSSL evidence');digest(openssl['header_sha256']);component=next(c for c in record['native_components'] if c['name'].casefold()=='openssl');text=openssl['version_text'];match=re.fullmatch(r'OpenSSL ([A-Za-z0-9.+_-]+)(?: [A-Za-z0-9 .()+_-]+)?',text) if isinstance(text,str) else None
        if match is None or match.group(1)!=component['version'] or not isinstance(openssl['libraries'],list):raise ValueError('OpenSSL version/archive evidence mismatch')
        if component['linkage']=='static':
            if len(openssl['libraries'])!=2:raise ValueError('exact ssl/crypto evidence required')
            roles=set()
            for item in openssl['libraries']:
                fields(item,('name','sha256','size'),'static archive');match=re.fullmatch(r'(?:lib)?(ssl|crypto)\.(?:a|lib)',item['name'],re.I) if isinstance(item['name'],str) else None
                if match is None or match.group(1).casefold() in roles or type(item['size']) is not int or item['size']<=0:raise ValueError('invalid static archive role/size')
                roles.add(match.group(1).casefold());digest(item['sha256'])
        elif openssl['libraries']:raise ValueError('dynamic OpenSSL cannot claim static archives')
    names=set()
    for component in record['native_components']:
        if component['notice_sha256'] is None:continue
        name='licenses/native/'+component['id']+'.txt'
        if name not in payloads or sha(payloads[name])!=component['notice_sha256'] or not payloads[name] or payloads[name].startswith((b'MZ',b'\x7fELF')) or re.search(br'-----BEGIN [^-]*(?:PRIVATE KEY|CERTIFICATE)-----',payloads[name]):raise ValueError('native notice missing/corrupt/nonnotice')
        names.add(name)
    return names


def smoke_projection(payloads,record):
    smoke=json_data(payloads['provenance/smoke.json']);fields(smoke,('scope','binary_sha256','upstream_source_pin','native_system','native_machine','tls_feature','version_hex','original_manifest_sha256','original_summary_sha256','tool_sha256','results'),'smoke projection');public_metadata(smoke)
    artifact=record['artifact'];system,machines=TARGETS[artifact['target']];tls=artifact['features']==['tls'];upstream=json_data(payloads['licenses/upstream/PROVENANCE.json'])['source_commit'];digest(upstream,40)
    if smoke['scope']!='Native selected smoke cases only; not full compatibility acceptance.' or smoke['binary_sha256']!=artifact['binary_sha256'] or smoke['upstream_source_pin']!=upstream or smoke['native_system']!=system or smoke['native_machine'] not in machines or smoke['tls_feature'] is not tls or smoke['version_hex']!=artifact['cli_version_hex'] or smoke['original_manifest_sha256']!=record['smoke']['manifest_sha256'] or smoke['original_summary_sha256']!=record['smoke']['summary_sha256']:raise ValueError('smoke projection binding mismatch')
    digest(smoke['tool_sha256']);names=BASE_CASES+(('tls-ping','tls-binary-echo') if tls else ())
    if not isinstance(smoke['results'],list) or len(smoke['results'])!=len(names):raise ValueError('smoke case count mismatch')
    seen=set()
    for row in smoke['results']:
        fields(row,('case','passed','assertions'),'smoke result');name=row['case']
        if name not in names or name in seen or row['passed'] is not True:raise ValueError('smoke case missing/failed/duplicate')
        seen.add(name);required=BASE_ASSERTIONS|(WIRE_ASSERTIONS if name not in ('version','help') else set())|({'actual_tls_and_sni','assets_unchanged'} if name.startswith('tls-') else set());fields(row['assertions'],required,'smoke assertions')
        if any(value is not True for value in row['assertions'].values()):raise ValueError('smoke assertion failure')


def validate(entries):
    root,payloads,modes=namespace(entries)
    for name in ('MANIFEST.json','SHA256SUMS','provenance/build-record.json','provenance/linkage.json','provenance/smoke.json','licenses/upstream/PROVENANCE.json'):
        if name not in payloads:raise ValueError('required package payload missing')
    manifest=json_data(payloads['MANIFEST.json']);fields(manifest,('schema_version','archive_root','compatibility_status','provenance_policy','native_policy','build_record_sha256','build','files'),'root manifest')
    if type(manifest['schema_version']) is not int or manifest['schema_version']!=1 or manifest['archive_root']!=root or manifest['provenance_policy']!=PROVENANCE_POLICY or manifest['native_policy']!=NATIVE_POLICY:raise ValueError('root manifest/schema/policy mismatch')
    digest(manifest['build_record_sha256'])
    if sha(payloads['provenance/build-record.json'])!=manifest['build_record_sha256']:raise ValueError('embedded build record pin mismatch')
    record=build_record(payloads['provenance/build-record.json']);artifact=record['artifact'];expected_root='redis-cli-rs-'+artifact['version']+'-'+artifact['target']+('-tls' if artifact['features'] else '-default')
    if root!=expected_root or manifest['build']!=record or manifest['compatibility_status']!=record['compatibility_status']:raise ValueError('root/build/status internal mismatch')
    public_metadata(manifest);selected={name:data for name,data in payloads.items() if name not in ('MANIFEST.json','SHA256SUMS')};rows_match(manifest['files'],selected,modes);checksums(payloads,'SHA256SUMS')
    executable='bin/redis-cli'+('.exe' if TARGETS[artifact['target']][0]=='Windows' else '')
    if executable not in payloads or sha(payloads[executable])!=artifact['binary_sha256'] or len(payloads[executable])!=artifact['binary_size']:raise ValueError('executable binding mismatch')
    if any(mode!=(0o755 if name==executable else 0o644) for name,mode in modes.items()):raise ValueError('executable/payload archive modes mismatch')
    license_names=license_bundle(payloads,record);native_names=linkage(payloads,record);smoke_projection(payloads,record)
    required={'MANIFEST.json','SHA256SUMS','LICENSE','NOTICE',executable,'provenance/build-record.json','provenance/linkage.json','provenance/smoke.json',*('licenses/upstream/'+name for name in UPSTREAM_FILES)}|license_names|native_names
    if set(payloads)!=required:raise ValueError('unknown or missing package namespace payload')
    return root,payloads,modes,record,executable


def output_guard(path):
    if path.exists() or path.is_symlink():raise FileExistsError('refusing existing output')
    for parent in path.parents:
        if parent.exists() and linklike(parent):raise ValueError('symlink/reparse output ancestor')


def extract_posix(output,root,payloads,modes):
    """Walk/open directories by anchored descriptors, never follow links."""
    flags=os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW
    descriptor=os.open(output.anchor,flags)
    try:
        for part in output.parts[1:-1]:
            child=os.open(part,flags,dir_fd=descriptor);os.close(descriptor);descriptor=child
        os.mkdir(output.name,mode=0o700,dir_fd=descriptor)
        child=os.open(output.name,flags,dir_fd=descriptor);os.close(descriptor);descriptor=child
        for name,data in sorted(payloads.items()):
            current=os.dup(descriptor)
            try:
                parts=safe_name(root+'/'+name).split('/')
                for part in parts[:-1]:
                    try:os.mkdir(part,mode=0o700,dir_fd=current)
                    except FileExistsError:pass
                    child=os.open(part,flags,dir_fd=current);os.close(current);current=child
                file=os.open(parts[-1],os.O_RDWR|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600,dir_fd=current)
                with os.fdopen(file,'w+b') as stream:
                    stream.write(data);stream.flush();os.fchmod(stream.fileno(),modes[name]);stream.seek(0)
                    if stream.read()!=data or stat.S_IMODE(os.fstat(stream.fileno()).st_mode)!=modes[name]:raise ValueError('extracted bytes/mode verification failed')
            finally:os.close(current)
    finally:os.close(descriptor)


def extract_portable(output,root,payloads,modes):
    """Windows chmod semantics; reject reparse parents and use exclusive files.

    Caller must own output parents. This is not an ACL/concurrent-host-attacker
    sandbox; no Windows POSIX-execute-bit claim is made.
    """
    output.mkdir(mode=0o700,exist_ok=False)
    for name,data in sorted(payloads.items()):
        relative=safe_name(root+'/'+name);path=output/relative;current=output
        for part in Path(relative).parts[:-1]:
            current=current/part
            try:current.mkdir(mode=0o700)
            except FileExistsError:
                if linklike(current) or not stat.S_ISDIR(current.lstat().st_mode):raise ValueError('non-directory/reparse extraction parent')
        with path.open('xb') as stream:stream.write(data)
        path.chmod(modes[name])
        if path.read_bytes()!=data:raise ValueError('extracted bytes verification failed')


def verify(archive,archive_sha256,archive_format,output):
    digest(archive_sha256);raw=regular_bytes(archive)
    if sha(raw)!=archive_sha256:raise ValueError('archive SHA256 mismatch')
    if archive_format=='tar.gz':entries=read_tar(raw)
    elif archive_format=='zip':entries=read_zip(raw)
    else:raise ValueError('explicit format must be tar.gz or zip')
    root,payloads,modes,record,executable=validate(entries)
    output=Path(output).absolute();output_guard(output)
    if os.name=='posix':extract_posix(output,root,payloads,modes)
    else:extract_portable(output,root,payloads,modes)
    return dict(archive_root=root,binary_relpath=root+'/'+executable,archive_sha256=archive_sha256,manifest_sha256=sha(payloads['MANIFEST.json']),build_record_sha256=sha(payloads['provenance/build-record.json']),binary_sha256=record['artifact']['binary_sha256'],members=len(payloads),compatibility_status=record['compatibility_status'],verification_kind='integrity-and-consistency-not-attestation',scope='Archive integrity/internal consistency only; producer compatibility status preserved, not attested or promoted.',filesystem_modes='POSIX exact' if os.name=='posix' else 'Archive modes exact; native Windows chmod semantics')


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--archive',type=Path,required=True);parser.add_argument('--archive-sha256',required=True);parser.add_argument('--format',choices=('tar.gz','zip'),required=True);parser.add_argument('--output',type=Path,required=True);args=parser.parse_args()
    try:result=verify(args.archive,args.archive_sha256,args.format,args.output)
    except (OSError,ValueError,KeyError,TypeError,tarfile.TarError,zipfile.BadZipFile,zlib.error,NotImplementedError,RecursionError) as error:parser.exit(1,'verify executable package: '+str(error)+'\n')
    print(json.dumps(result,sort_keys=True))


if __name__=='__main__':raise SystemExit(main())
