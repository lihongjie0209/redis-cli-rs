#!/usr/bin/env python3
"""Collect explicit CI producer inputs; consistency checks, not build attestation.

No executable execution, compilation, archive packaging, fetching or environment
capture. LLVM inspection text is a producer assertion bound by its exact hash.
Only public records/checksums are emitted into a NEW directory.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
import tomllib
from urllib.parse import urlsplit

TARGETS={
    'x86_64-unknown-linux-gnu':('Linux','posix',('x86_64','amd64'),'elf64-x86-64','x86_64'),
    'aarch64-unknown-linux-gnu':('Linux','posix',('aarch64','arm64'),'elf64-littleaarch64','aarch64'),
    'x86_64-apple-darwin':('Darwin','posix',('x86_64','amd64'),'Mach-O 64-bit x86-64','x86_64'),
    'aarch64-apple-darwin':('Darwin','posix',('aarch64','arm64'),'Mach-O arm64','aarch64'),
    'x86_64-pc-windows-msvc':('Windows','nt',('amd64','x86_64'),'COFF-x86-64','x86_64'),
    'aarch64-pc-windows-msvc':('Windows','nt',('arm64','aarch64'),'COFF-ARM64','aarch64'),
    'x86_64-pc-windows-gnu':('Windows','nt',('amd64','x86_64'),'COFF-x86-64','x86_64'),
}
OS_URLS={'Linux':'https://man7.org/linux/man-pages/man8/ld.so.8.html','Darwin':'https://developer.apple.com/library/archive/documentation/DeveloperTools/Conceptual/DynamicLibraries/','Windows':'https://learn.microsoft.com/en-us/windows/win32/dlls/dynamic-link-libraries'}
UPSTREAM_FILES=('CRC16-NOTICE.txt','HDR-CC0.txt','HDR-LICENSE.txt','Redis-CONTRIBUTIONS.txt','Redis-LICENSE.txt','SipHash-NOTICE.txt','dictionary-NOTICE.txt','hiredis-COPYING.txt','linenoise-NOTICE.txt','PROVENANCE.json')
BASE_CASES=('version','help','ping','binary-echo','stdin-echo')
BASE_ASSERTIONS={'native_status_zero','no_spawn_failure','empty_stderr','exact_output','snapshot_unchanged'}
WIRE_ASSERTIONS={'exact_command','exact_raw_resp','peer_healthy'}
POLICY='Explicit producer assertion; consistency verified, not independent historical build attestation or compatibility acceptance.'


def sha(data):return hashlib.sha256(data).hexdigest()


def encode(value):return (json.dumps(value,indent=2,sort_keys=True,ensure_ascii=True)+'\n').encode()


def fields(value,keys,context):
    if not isinstance(value,dict) or set(value)!=set(keys):raise ValueError(context+': missing or unexpected fields')


def hex_hash(value,length=64):
    if not isinstance(value,str) or not re.fullmatch('[0-9a-f]{'+str(length)+'}',value):raise ValueError('full lowercase digest/commit required')
    return value


def identifier(value):
    if not isinstance(value,str) or not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_.+-]*',value):raise ValueError('unsafe component/version identifier')
    return value


def public_url(value):
    if not isinstance(value,str):raise ValueError('public URL required')
    parsed=urlsplit(value)
    if parsed.scheme not in ('https','http') or not parsed.hostname or parsed.username or parsed.password or parsed.query or parsed.fragment or '\\' in value or any(ord(c)<33 for c in value):raise ValueError('public credential-free URL required')
    return value


def public_metadata(value):
    if isinstance(value,dict):
        for key,item in value.items():public_metadata(key);public_metadata(item)
    elif isinstance(value,list):
        for item in value:public_metadata(item)
    elif isinstance(value,str) and re.search(r'(?:^|[\s"=])(?:/(?:root|home|Users|tmp|private|mnt|temp|var/(?:tmp|folders)|run/user|dev/shm)/|[A-Za-z]:[\\/])',value):raise ValueError('private machine path in public metadata')


def logical_path(value):
    if not isinstance(value,str) or not value or value.startswith('/') or '\\' in value or ':' in value or any(ord(c)<33 for c in value) or any(p in ('','.','..') for p in value.split('/')):raise ValueError('unsafe relative payload path')
    for part in value.split('/'):
        if part.endswith(('.', ' ')) or re.fullmatch(r'(?i)(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\..*)?',part):raise ValueError('unsafe portable payload path')
    return value


def regular_bytes(path):
    path=Path(path).absolute()
    for part in (*reversed(path.parents),path):
        mode=part.lstat().st_mode
        if stat.S_ISLNK(mode):raise ValueError('symlink input rejected')
        if part==path and not stat.S_ISREG(mode):raise ValueError('nonregular input rejected')
    return path.read_bytes()


def json_data(data):
    def pairs(items):
        result={}
        for key,value in items:
            if key in result:raise ValueError('duplicate JSON key')
            result[key]=value
        return result
    def constant(value):raise ValueError('nonfinite JSON value '+value)
    return json.loads(data,object_pairs_hook=pairs,parse_constant=constant)


def library_name(name):
    if not isinstance(name,str) or not name or '\\' in name or ':' in name or name.startswith('//') or any(ord(c)<33 for c in name) or any(v in ('','.','..') for v in name.lstrip('/').split('/')):raise ValueError('unsafe import name')
    public_metadata(name);return name


def allowed_library(name,target):
    library_name(name);base=PurePosixPath(name).name;low=base.casefold();system=TARGETS[target][0]
    if re.match(r'(?:libssl|libcrypto|ssleay|libeay)',low):raise ValueError('shared OpenSSL import contradicts static/default policy')
    if system=='Linux':
        return '/' not in name and bool(re.fullmatch(r'(?:lib(?:c|m|dl|pthread|rt|util|resolv)\.so\.[0-9]+|libgcc_s\.so\.1|libstdc\+\+\.so\.6|ld-linux-(?:x86-64|aarch64)\.so\.[0-9]+)',name))
    if system=='Darwin':
        if name in ('/usr/lib/libSystem.B.dylib','/usr/lib/libobjc.A.dylib','/usr/lib/libc++.1.dylib','/usr/lib/libresolv.9.dylib','/usr/lib/libiconv.2.dylib'):return True
        match=re.fullmatch(r'/System/Library/Frameworks/(CoreFoundation|Security|SystemConfiguration|CFNetwork)\.framework/Versions/[A-C]/([A-Za-z]+)',name)
        return bool(match and match.group(1)==match.group(2))
    if re.match(r'(?:api-ms-win-crt-|vcruntime|msvcp|ucrtbase)',low) or (target.endswith('msvc') and re.match(r'msvcr',low)):raise ValueError('dynamic CRT/C++ runtime contradicts static CRT policy')
    known={'advapi32.dll','bcrypt.dll','bcryptprimitives.dll','crypt32.dll','dbghelp.dll','gdi32.dll','iphlpapi.dll','kernel32.dll','kernelbase.dll','ntdll.dll','ole32.dll','oleaut32.dll','psapi.dll','rpcrt4.dll','secur32.dll','shell32.dll','shlwapi.dll','synchronization.dll','user32.dll','userenv.dll','version.dll','ws2_32.dll'}
    if target.endswith('gnu'):known.add('msvcrt.dll')
    return '/' not in name and (low in known or bool(re.fullmatch(r'api-ms-win-(?:core|security|service|eventing|shell|networking)-[a-z0-9-]+\.dll',low)))


def validate_imports(names,target):
    seen=set()
    for name in names:
        if name.casefold() in seen:raise ValueError('duplicate/casefold dynamic import')
        seen.add(name.casefold())
        if not allowed_library(name,target):raise ValueError('unreviewed non-OS import: '+name)
    return names


def block(lines,start,name):
    if lines[start]!=name+' {':raise ValueError('unexpected typed header')
    depth=0;squares=0;end=start
    while end<len(lines):
        line=lines[end];depth+=line.count('{')-line.count('}');squares+=line.count('[')-line.count(']')
        if depth<0 or squares<0:raise ValueError('unbalanced typed section')
        if depth==0:
            if squares!=0 or line!='}':raise ValueError('malformed typed section end')
            return lines[start+1:end],end+1
        if end>start and line and not (re.fullmatch(r'[A-Za-z0-9_/ .+-]+: .*',line) or re.fullmatch(r'[A-Za-z0-9_]+ \{',line) or re.fullmatch(r'[A-Za-z0-9_]+ \[.*',line) or re.fullmatch(r'[A-Za-z0-9_]+ \(0x[0-9A-Fa-f]+\)',line) or line in ('}',']')):raise ValueError('unknown typed header line')
        end+=1
    raise ValueError('unterminated typed section')


def parse_inspection(raw,target,inspection):
    if target not in TARGETS:raise ValueError('unsupported target')
    if inspection not in ('llvm-readobj','llvm-objdump'):raise ValueError('unsupported inspector')
    if len(raw)>16*1024*1024 or b'\0' in raw:raise ValueError('invalid/oversize inspection')
    lines=[line.strip() for line in raw.decode('utf-8').splitlines() if line.strip()]
    if sum(line.startswith('File: ') for line in lines)!=1 or not lines or not lines[0].startswith('File: '):raise ValueError('single readobj File header required')
    filename=lines[0][6:];description=TARGETS[target];expected_format,expected_arch=description[3:]
    if len(lines)<4 or lines[1:4]!=['Format: '+expected_format,'Arch: '+expected_arch,'AddressSize: 64bit']:raise ValueError('inspection format/architecture differs from target')
    kind=description[0]
    if (kind=='Darwin')!=(inspection=='llvm-objdump'):raise ValueError('inspector differs from target format')
    index=4;headers={};names=[];needed=False;needed_names=[];normal_imports=[];dylibs=False
    if kind=='Linux' and index<len(lines) and lines[index].startswith('LoadName: '):index+=1
    valid_headers={'Linux':{'ElfHeader'},'Darwin':{'MachHeader'},'Windows':{'ImageFileHeader','ImageOptionalHeader','DOSHeader'}}[kind]
    while index<len(lines):
        line=lines[index]
        if line.endswith(' {'):
            name=line[:-2]
            if name in valid_headers:
                if name in headers:raise ValueError('duplicate typed executable header')
                headers[name],index=block(lines,index,name);continue
            if kind=='Windows' and name in ('Import','DelayImport'):
                body,index=block(lines,index,name);values=[v[6:] for v in body if v.startswith('Name: ')]
                if len(values)!=1:raise ValueError('import needs one logical Name')
                allowed={'Name','ImportLookupTableRVA','ImportAddressTableRVA','Symbol','Attributes','ModuleHandle','ImportAddressTable','ImportNameTable','BoundDelayImportTable','UnloadDelayImportTable','TimeStamp'}
                if any(v.split(':',1)[0] not in allowed or ': ' not in v for v in body):raise ValueError('unknown import/delay-import field')
                names.append(values[0])
                if name=='Import':normal_imports.append(values[0])
                continue
            raise ValueError('unknown typed top-level section')
        if kind in ('Linux','Windows') and line=='NeededLibraries [':
            if needed:raise ValueError('duplicate NeededLibraries section')
            needed=True;index+=1
            while index<len(lines) and lines[index]!=']':needed_names.append(lines[index]);index+=1
            if index==len(lines):raise ValueError('unterminated NeededLibraries')
            index+=1;continue
        if kind=='Darwin' and line==filename+':':
            if dylibs:raise ValueError('duplicate objdump binary heading')
            dylibs=True;index+=1
            while index<len(lines):
                match=re.fullmatch(r'(\S+) \(compatibility version [0-9.]+, current version [0-9.]+\)',lines[index])
                if match is None:raise ValueError('unknown dylib listing format')
                names.append(match.group(1));index+=1
            continue
        raise ValueError('unknown inspection content')
    if set(headers)!=valid_headers or (kind=='Linux' and not needed) or (kind=='Darwin' and not dylibs):raise ValueError('missing executable/header/dependency section')
    if kind=='Linux':names=needed_names
    elif kind=='Windows' and needed:
        validate_imports(needed_names,target)
        if set(needed_names)!=set(normal_imports):raise ValueError('COFF NeededLibraries differs from normal imports')
    joined='\n'.join(v for body in headers.values() for v in body)
    if kind=='Linux':
        machine='EM_X86_64' if expected_arch=='x86_64' else 'EM_AARCH64'
        if not re.search(r'Type: (?:Executable|SharedObject) \(',joined) or 'Machine: '+machine+' (' not in joined:raise ValueError('ELF object is not matching executable/PIE')
    elif kind=='Darwin':
        cpu='X86-64' if expected_arch=='x86_64' else 'Arm64'
        if 'FileType: Executable (' not in joined or 'CpuType: '+cpu+' (' not in joined:raise ValueError('Mach-O is not matching executable')
    else:
        machine='IMAGE_FILE_MACHINE_AMD64' if expected_arch=='x86_64' else 'IMAGE_FILE_MACHINE_ARM64'
        if 'Machine: '+machine+' (' not in joined or 'IMAGE_FILE_EXECUTABLE_IMAGE (' not in joined or 'Magic: 0x20B' not in joined:raise ValueError('PE is not matching 64-bit executable')
    return dict(format=expected_format,arch=expected_arch,dynamic_libraries=validate_imports(names,target),raw_report_sha256=sha(raw))


def os_components(names,target):
    rows=[];seen=set()
    for library in validate_imports(names,target):
        name=identifier(PurePosixPath(library).name);ident='os-'+name
        if ident.casefold() in seen:raise ValueError('ambiguous OS library basename')
        seen.add(ident.casefold());rows.append(dict(id=ident,name=name,version='os-provided',distribution='os-provided',linkage='dynamic',source_url=OS_URLS[TARGETS[target][0]],notice_kind=None,notice_sha256=None))
    return rows


def openssl_version(header):
    text=header.decode('ascii');matches=re.findall(r'^\s*#\s*define\s+OPENSSL_VERSION_TEXT\s+"([^"\r\n]+)"\s*$',text,re.M)
    if len(matches)!=1:raise ValueError('one literal OPENSSL_VERSION_TEXT required')
    match=re.fullmatch(r'OpenSSL ([0-9]+\.[0-9]+\.[0-9]+[A-Za-z0-9.+_-]*)(?: [A-Za-z0-9 .()+_-]+)?',matches[0])
    if match is None:raise ValueError('unsupported OpenSSL version text')
    return matches[0],identifier(match.group(1))


def archive_evidence(path,role):
    match=re.fullmatch(r'(?:lib)?(ssl|crypto)\.(?:a|lib)',path.name,re.I)
    if not match or match.group(1).casefold()!=role:raise ValueError('archive basename does not match ssl/crypto role')
    data=regular_bytes(path)
    if not data.startswith(b'!<arch>\n') or len(data)<=8:raise ValueError('nonempty regular static archive required; thin archives rejected')
    return dict(name=path.name,sha256=sha(data),size=len(data))


def openssl_component(args):
    header=regular_bytes(args.openssl_header);text,version=openssl_version(header);libraries=[archive_evidence(args.libssl,'ssl'),archive_evidence(args.libcrypto,'crypto')]
    if libraries[0]['sha256']==libraries[1]['sha256']:raise ValueError('ssl/crypto inputs must be distinct archive contents')
    if args.openssl_notice.suffix.casefold() in ('.pem','.key','.crt','.cer','.p12','.pfx','.exe','.dll','.so','.env'):raise ValueError('native notice input is not a notice file')
    notice=regular_bytes(args.openssl_notice)
    if not notice.strip() or notice.startswith((b'MZ',b'\x7fELF',b'!<arch>')) or re.search(br'-----BEGIN [^-]*(?:PRIVATE KEY|CERTIFICATE)-----',notice):raise ValueError('full-text OpenSSL notice required')
    notice.decode('utf-8')
    component=dict(id='openssl',name='OpenSSL',version=version,distribution='bundled',linkage='static',source_url=public_url(args.openssl_source_url),notice_kind='full-text',notice_sha256=sha(notice))
    return component,dict(version_text=text,header_sha256=sha(header),libraries=libraries)


def command(argv):return subprocess.run(argv,check=True,capture_output=True,timeout=30).stdout


def git_file(source,commit,name):
    prefix=['git','--no-replace-objects','-C',str(source)]
    entry=command([*prefix,'ls-tree',commit,'--',name])
    if entry.count(b'\n')!=1 or not entry.startswith((b'100644 blob ',b'100755 blob ')):raise ValueError('required immutable source object missing/nonregular: '+name)
    return command([*prefix,'show',commit+':'+name])


def source_data(source,commit,features):
    hex_hash(commit,40)
    if command(['git','--no-replace-objects','-C',str(source),'cat-file','-t',commit]).strip()!=b'commit':raise ValueError('explicit commit must name a commit object')
    cargo_bytes=git_file(source,commit,'Cargo.toml');lock_bytes=git_file(source,commit,'Cargo.lock');provenance_bytes=git_file(source,commit,'licenses/upstream/PROVENANCE.json')
    cargo=tomllib.loads(cargo_bytes.decode());lock=tomllib.loads(lock_bytes.decode());upstream=json_data(provenance_bytes)['source_commit'];hex_hash(upstream,40)
    if cargo['package']['name']!='redis-cli-rs':raise ValueError('unexpected source package')
    version=identifier(cargo['package']['version'])
    if features=='tls' and 'tls' not in cargo.get('features',{}):raise ValueError('TLS feature missing from immutable source')
    objects={'Cargo.toml':sha(cargo_bytes),'Cargo.lock':sha(lock_bytes)}
    for name in ('LICENSE','NOTICE',*('licenses/upstream/'+name for name in UPSTREAM_FILES)):
        objects[name]=sha(git_file(source,commit,name))
    return dict(version=version,lock_sha256=sha(lock_bytes),lock=lock,upstream=upstream,objects=objects)


def toolchain():
    text=command(['rustc','-vV']).decode();lines=text.splitlines()
    if len(lines)!=7 or not text.endswith('\n') or not re.fullmatch(r'rustc [A-Za-z0-9 .()+_-]+',lines[0]):raise ValueError('unsupported rustc-vV provenance')
    prefixes=('binary: ','commit-hash: ','commit-date: ','host: ','release: ','LLVM version: ')
    for line,prefix in zip(lines[1:],prefixes):
        if not line.startswith(prefix) or not re.fullmatch(r'[A-Za-z0-9 .()+_-]+',line[len(prefix):]):raise ValueError('unsafe rustc-vV provenance')
    commit=hex_hash(lines[2][len('commit-hash: '):],40)
    if lines[1]!='binary: rustc':raise ValueError('unexpected compiler binary')
    return dict(rustc_vv=text,commit=commit)


def license_manifest(root,source,compiler):
    data=regular_bytes(root/'MANIFEST.json');manifest=json_data(data)
    fields(manifest,('schema_version','cargo_lock_sha256','scope','license_policy','excluded_scope','source_policy','packages','rust','files'),'license manifest')
    fields(manifest['rust'],('scope','rustc_vv','notices'),'license Rust provenance')
    if type(manifest.get('schema_version')) is not int or manifest['schema_version']!=1 or manifest.get('cargo_lock_sha256')!=source['lock_sha256'] or manifest.get('rust',{}).get('rustc_vv')!=compiler['rustc_vv']:raise ValueError('license bundle lock/compiler/schema mismatch')
    public_metadata(manifest);payloads={'MANIFEST.json':data};seen={'manifest.json','sha256sums'}
    if not isinstance(manifest.get('files'),list) or not isinstance(manifest.get('packages'),list):raise ValueError('license files/packages required')
    for row in manifest['files']:
        fields(row,('path','size','sha256'),'license file')
        name=logical_path(row['path']);checksum=hex_hash(row['sha256'])
        if name.casefold() in seen:raise ValueError('duplicate license file')
        seen.add(name.casefold());value=regular_bytes(root/name)
        if sha(value)!=checksum or type(row['size']) is not int or len(value)!=row['size']:raise ValueError('license payload size/hash mismatch')
        payloads[name]=value
    locked=set()
    for item in source['lock']['package']:
        if item.get('source'):
            if not item['source'].startswith('registry+'):raise ValueError('non-registry lock source unsupported')
            locked.add((item['name'],item['version'],item['source'],item['checksum']))
    for item in manifest['packages']:
        fields(item,('name','version','source','archive_sha256','declared_license','declared_license_file','repository','cargo_toml_sha256','vcs_info','notices'),'license package')
        identifier(item['name']);identifier(item['version']);hex_hash(item['cargo_toml_sha256'])
        if item['repository'] is not None:public_url(item['repository'])
        if item['declared_license_file'] is not None:logical_path(item['declared_license_file'])
    packages=[(p['name'],p['version'],p['source'],p['archive_sha256']) for p in manifest['packages']]
    if len(packages)!=len(set(packages)) or set(packages)!=locked:raise ValueError('license package set differs from immutable lock')
    for p in manifest['packages']:
        for notice in p['notices']:
            fields(notice,('path','size','sha256'),'crate license notice')
            name=logical_path('crates/'+identifier(p['name'])+'-'+identifier(p['version'])+'/'+logical_path(notice['path']))
            if name not in payloads or sha(payloads[name])!=hex_hash(notice['sha256']) or type(notice['size']) is not int or len(payloads[name])!=notice['size']:raise ValueError('license package notice mismatch')
    for name in ('rust/COPYRIGHT.html','rust/licenses/MIT.txt','rust/licenses/Apache-2.0.txt','rust/rustc-Vv.txt'):
        if name not in payloads:raise ValueError('missing required Rust license payload')
    if payloads['rust/rustc-Vv.txt']!=compiler['rustc_vv'].encode():raise ValueError('license compiler report mismatch')
    checksums=''.join(sha(value)+'  '+name+'\n' for name,value in sorted(payloads.items())).encode()
    if regular_bytes(root/'SHA256SUMS')!=checksums:raise ValueError('license checksum list mismatch')
    actual=set()
    for directory,dirs,files in os.walk(root,followlinks=False):
        for name in dirs+files:
            if (Path(directory)/name).is_symlink():raise ValueError('symlink license payload')
        for name in files:actual.add((Path(directory)/name).relative_to(root).as_posix())
    if actual!=set(payloads)|{'SHA256SUMS'}:raise ValueError('unselected extra/missing license files')
    return sha(data)


def smoke_data(root,binary_hash,target,features,upstream):
    raw_manifest=regular_bytes(root/'manifest.json');raw_summary=regular_bytes(root/'summary.json');manifest=json_data(raw_manifest);summary=json_data(raw_summary);tls=features=='tls'
    if manifest.get('candidate',{}).get('sha256')!=binary_hash or manifest.get('reference_self') is not False or manifest.get('tls_feature') is not tls or manifest.get('source_pin')!=upstream:raise ValueError('smoke binary/feature/source/self binding mismatch')
    runtime=manifest.get('runtime',{});system,os_name,machines=TARGETS[target][:3]
    if runtime.get('system')!=system or runtime.get('os_name')!=os_name or str(runtime.get('machine','')).casefold() not in machines:raise ValueError('smoke is not native selected target')
    version=manifest.get('version_hex')
    if not isinstance(version,str) or not re.fullmatch(r'(?:[0-9a-f]{2})+',version):raise ValueError('exact smoke CLI version hex required')
    hex_hash(manifest.get('tool_sha256'))
    names=BASE_CASES+(('tls-ping','tls-binary-echo') if tls else ())
    fields(summary,('all_passed','passed','total','results','manifest'),'smoke summary')
    if summary['all_passed'] is not True or type(summary['passed']) is not int or type(summary['total']) is not int or summary['passed']!=len(names) or summary['total']!=len(names) or not isinstance(summary['results'],list) or len(summary['results'])!=len(names):raise ValueError('smoke requires complete five/default or seven/TLS success')
    seen=set()
    for row in summary['results']:
        fields(row,('case','passed','assertions'),'smoke result');name=row['case']
        if name not in names or name in seen or row['passed'] is not True:raise ValueError('missing/duplicate/failed smoke case')
        seen.add(name);required=BASE_ASSERTIONS|(WIRE_ASSERTIONS if name not in ('version','help') else set())|({'actual_tls_and_sni','assets_unchanged'} if name.startswith('tls-') else set())
        fields(row['assertions'],required,'smoke assertions')
        if any(value is not True for value in row['assertions'].values()):raise ValueError('failed/mistyped smoke assertion')
    return dict(manifest_sha256=sha(raw_manifest),summary_sha256=sha(raw_summary)),version,manifest['tool_sha256']


def collect(args):
    output=Path(args.output).absolute()
    if output.exists() or output.is_symlink():raise FileExistsError('output must be NEW directory')
    for parent in output.parents:
        if parent.is_symlink():raise ValueError('symlink output ancestor')
    if args.target not in TARGETS or args.features not in ('default','tls'):raise ValueError('explicit supported target/features required')
    # Temporary missing-evidence gate; keep planned targets and inspection support.
    # Replace only after actual runner CRT inputs/terms and a schema are reviewed.
    if args.target.endswith('-msvc'):
        raise ValueError('MSVC producer collection temporarily blocked: missing reviewed static CRT selected-input and full-notice provenance; collect actual runner CRT evidence and complete schema review before retrying')
    extras=[args.openssl_header,args.libssl,args.libcrypto,args.openssl_notice,args.openssl_source_url]
    if (args.features=='tls' and not all(v is not None for v in extras)) or (args.features=='default' and any(v is not None for v in extras)):raise ValueError('TLS needs all explicit OpenSSL inputs; default accepts none')
    public_url(args.repository_url);binary=regular_bytes(args.binary)
    if not binary:raise ValueError('nonempty executable required')
    binary_hash=sha(binary);source=source_data(args.source,args.commit,args.features);compiler=toolchain();license_hash=license_manifest(args.license_bundle,source,compiler);smoke,version,smoke_tool=smoke_data(args.smoke_dir,binary_hash,args.target,args.features,source['upstream'])
    raw=regular_bytes(args.dependency_report);inspection=parse_inspection(raw,args.target,args.inspection);components=os_components(inspection['dynamic_libraries'],args.target);openssl=None
    if args.features=='tls':
        component,openssl=openssl_component(args);components.append(component)
    linkage=dict(schema_version=1,binary_sha256=binary_hash,target=args.target,inspection='objdump' if args.inspection=='llvm-objdump' else args.inspection,components=components,evidence=dict(dynamic_libraries=inspection['dynamic_libraries'],openssl=openssl))
    linkage_bytes=encode(linkage)
    record=dict(schema_version=1,compatibility_status='not-accepted',artifact=dict(name='redis-cli-rs',version=source['version'],target=args.target,features=['tls'] if args.features=='tls' else [],binary_sha256=binary_hash,binary_size=len(binary),cli_version_hex=version),source=dict(repository_url=args.repository_url,commit=args.commit,lock_sha256=source['lock_sha256']),toolchain=compiler,license_manifest_sha256=license_hash,smoke=smoke,linkage_report_sha256=sha(linkage_bytes),native_components=components)
    evidence=dict(schema_version=1,policy=POLICY,source_objects_sha256=source['objects'],raw_inspection_sha256=sha(raw),inspection_kind=args.inspection,inspection_format=inspection['format'],inspection_arch=inspection['arch'],smoke_tool_sha256=smoke_tool,collector_sha256=sha(Path(__file__).read_bytes()),native_policy='Only reviewed OS import families; actual basename, version os-provided means unresolved OS version; no runtime/native archives copied.')
    for value in (record,linkage,evidence):public_metadata(value)
    # Re-read asserted inputs before publishing. These checks are consistency,
    # not proof that the producer historically compiled these bytes together.
    if regular_bytes(args.binary)!=binary or regular_bytes(args.dependency_report)!=raw:raise ValueError('producer inputs changed during collection')
    payloads={'build-record.json':encode(record),'linkage.json':linkage_bytes,'producer-evidence.json':encode(evidence)}
    payloads['SHA256SUMS']=''.join(sha(data)+'  '+name+'\n' for name,data in sorted(payloads.items())).encode()
    output.mkdir(exist_ok=False)
    for name,data in payloads.items():
        with (output/name).open('xb') as stream:stream.write(data)
    return dict(build_record_sha256=sha(payloads['build-record.json']),linkage_sha256=sha(linkage_bytes),producer_evidence_sha256=sha(payloads['producer-evidence.json']),compatibility_status='not-accepted')


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('binary','source','license-bundle','smoke-dir','dependency-report','output'):parser.add_argument('--'+name,type=Path,required=True)
    for name in ('commit','repository-url'):parser.add_argument('--'+name,required=True)
    parser.add_argument('--target',choices=TARGETS,required=True);parser.add_argument('--features',choices=('default','tls'),required=True);parser.add_argument('--inspection',choices=('llvm-readobj','llvm-objdump'),required=True)
    for name in ('openssl-header','libssl','libcrypto','openssl-notice'):parser.add_argument('--'+name,type=Path)
    parser.add_argument('--openssl-source-url')
    args=parser.parse_args()
    try:result=collect(args)
    except (OSError,ValueError,KeyError,TypeError,subprocess.SubprocessError) as exc:parser.exit(1,'build record: '+str(exc)+'\n')
    print(json.dumps(result,sort_keys=True))


if __name__=='__main__':raise SystemExit(main())
