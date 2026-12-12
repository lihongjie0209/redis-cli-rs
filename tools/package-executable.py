#!/usr/bin/env python3
"""Package a producer-recorded executable, notices and native smoke evidence.

This verifies consistency, not historical build attestation or full compatibility.
No binary execution, fetch, installation, release upload, tagging or cleanup.
All roots are explicit. See schema() for the closed build-record field contract.
"""
import argparse
import gzip
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
import tarfile
import tempfile
import tomllib
from urllib.parse import urlsplit
import zipfile

UPSTREAM_FILES = (
    'CRC16-NOTICE.txt', 'HDR-CC0.txt', 'HDR-LICENSE.txt', 'Redis-CONTRIBUTIONS.txt',
    'Redis-LICENSE.txt', 'SipHash-NOTICE.txt', 'dictionary-NOTICE.txt',
    'hiredis-COPYING.txt', 'linenoise-NOTICE.txt', 'PROVENANCE.json',
)
DEFAULT_CASES = ('version', 'help', 'ping', 'binary-echo', 'stdin-echo')
BASE_ASSERTIONS = ('native_status_zero', 'no_spawn_failure', 'empty_stderr', 'exact_output', 'snapshot_unchanged')
WIRE_ASSERTIONS = ('exact_command', 'exact_raw_resp', 'peer_healthy')
TARGETS = {
    'x86_64-unknown-linux-gnu': ('Linux', 'posix', ('x86_64', 'amd64')),
    'aarch64-unknown-linux-gnu': ('Linux', 'posix', ('aarch64', 'arm64')),
    'x86_64-apple-darwin': ('Darwin', 'posix', ('x86_64', 'amd64')),
    'aarch64-apple-darwin': ('Darwin', 'posix', ('aarch64', 'arm64')),
    'x86_64-pc-windows-msvc': ('Windows', 'nt', ('amd64', 'x86_64')),
    'aarch64-pc-windows-msvc': ('Windows', 'nt', ('arm64', 'aarch64')),
    'x86_64-pc-windows-gnu': ('Windows', 'nt', ('amd64', 'x86_64')),
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def encode(value):
    return (json.dumps(value, indent=2, sort_keys=True, ensure_ascii=True) + '\n').encode()


def fields(value, expected, context):
    if not isinstance(value, dict) or set(value) != set(expected):
        raise ValueError(f'{context}: unexpected or missing fields; expected {sorted(expected)}')


def hex_digest(value, length=64):
    if not isinstance(value, str) or not re.fullmatch(f'[0-9a-f]{{{length}}}', value):
        raise ValueError('invalid digest or full commit hash')
    return value


def identifier(value, context):
    if not isinstance(value, str) or not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_.+-]*', value):
        raise ValueError(f'unsafe logical {context}: {value!r}')
    return value


def url(value):
    if not isinstance(value, str):
        raise ValueError('source URL must be an HTTPS/HTTP public logical URL')
    parsed = urlsplit(value)
    if (parsed.scheme not in ('https', 'http') or not parsed.hostname or parsed.username
            or parsed.password or parsed.query or parsed.fragment
            or any(ord(c) < 33 for c in value) or '\\' in value):
        raise ValueError('source URL must be an HTTPS/HTTP public logical URL, without credentials')


def relative(name):
    if (not isinstance(name, str) or not name or '\\' in name or ':' in name
            or any(ord(c) < 32 for c in name) or name.startswith('/')
            or any(p in ('', '.', '..') for p in name.split('/'))):
        raise ValueError(f'unsafe logical archive path: {name!r}')
    # Portable ZIP extraction: no Windows device names, trailing dots/spaces.
    for part in name.split('/'):
        if part.endswith(('.', ' ')) or re.fullmatch(r'(?i)(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\..*)?', part):
            raise ValueError(f'unsafe portable archive path: {name!r}')
    return name


def regular_bytes(path):
    path = Path(path).absolute()
    for parent in (*reversed(path.parents), path):
        mode = parent.lstat().st_mode
        if stat.S_ISLNK(mode):
            raise ValueError(f'symlink input rejected: {parent}')
        if parent == path and not stat.S_ISREG(mode):
            raise ValueError(f'nonregular input rejected: {parent}')
    return path.read_bytes()


def read_checked(path, expected, context):
    hex_digest(expected)
    data = regular_bytes(path)
    if sha(data) != expected:
        raise ValueError(f'{context} hash mismatch')
    return data


def json_bytes(data, context):
    def pairs(items):
        result = {}
        for key, value in items:
            if key in result:
                raise ValueError(f'{context}: duplicate JSON key {key!r}')
            result[key] = value
        return result
    def constant(value):
        raise ValueError(f'{context}: invalid JSON constant {value}')
    try:
        return json.loads(data, object_pairs_hook=pairs, parse_constant=constant)
    except (UnicodeError, json.JSONDecodeError) as error:
        raise ValueError(f'{context}: invalid JSON') from error


def rustc_provenance(value):
    fields(value, ('rustc_vv', 'commit'), 'toolchain')
    hex_digest(value['commit'], 40)
    text = value['rustc_vv']
    if not isinstance(text, str) or not text.endswith('\n'):
        raise ValueError('rustc-Vv provenance must be exact newline-terminated text')
    lines = text.splitlines()
    if len(lines) != 7 or not re.fullmatch(r'rustc [A-Za-z0-9 .()+_-]+', lines[0]):
        raise ValueError('unsupported or path-containing rustc-Vv provenance')
    prefixes = ('binary: ', 'commit-hash: ', 'commit-date: ', 'host: ', 'release: ', 'LLVM version: ')
    for line, prefix in zip(lines[1:], prefixes):
        if not line.startswith(prefix) or not re.fullmatch(r'[A-Za-z0-9 .()+_-]+', line[len(prefix):]):
            raise ValueError('unsupported or path-containing rustc-Vv provenance')
    if lines[1] != 'binary: rustc' or lines[2] != 'commit-hash: ' + value['commit']:
        raise ValueError('compiler commit provenance mismatch')


def schema(record):
    fields(record, ('schema_version', 'compatibility_status', 'artifact', 'source', 'toolchain',
                    'license_manifest_sha256', 'smoke', 'linkage_report_sha256', 'native_components'), 'build record')
    if type(record['schema_version']) is not int or record['schema_version'] != 1:
        raise ValueError('unsupported build record schema')
    if record['compatibility_status'] not in ('not-accepted', 'accepted'):
        raise ValueError('explicit compatibility_status required')
    artifact = record['artifact']
    fields(artifact, ('name', 'version', 'target', 'features', 'binary_sha256', 'binary_size', 'cli_version_hex'), 'artifact')
    if artifact['name'] != 'redis-cli-rs' or artifact['target'] not in TARGETS:
        raise ValueError('unknown artifact name or target policy')
    # Temporary missing-evidence gate, independent of producer claims/components.
    # Preserve MSVC target definitions until reviewed CRT evidence replaces this.
    if artifact['target'].endswith('-msvc'):
        raise ValueError('MSVC executable packaging temporarily blocked: missing reviewed static CRT selected-input and full-notice provenance; collect actual runner CRT evidence and complete schema review before retrying')
    identifier(artifact['version'], 'project version')
    if artifact['features'] not in ([], ['tls']):
        raise ValueError('unsupported or unknown feature set; schema supports default or tls')
    hex_digest(artifact['binary_sha256'])
    if type(artifact['binary_size']) is not int or artifact['binary_size'] <= 0:
        raise ValueError('positive binary size required')
    if not isinstance(artifact['cli_version_hex'], str) or not re.fullmatch(r'(?:[0-9a-f]{2})+', artifact['cli_version_hex']):
        raise ValueError('exact CLI version hex required separately from project version')
    fields(record['source'], ('repository_url', 'commit', 'lock_sha256'), 'source')
    url(record['source']['repository_url'])
    hex_digest(record['source']['commit'], 40)
    hex_digest(record['source']['lock_sha256'])
    rustc_provenance(record['toolchain'])
    for key in ('license_manifest_sha256', 'linkage_report_sha256'):
        hex_digest(record[key])
    fields(record['smoke'], ('manifest_sha256', 'summary_sha256'), 'smoke binding')
    for value in record['smoke'].values():
        hex_digest(value)
    components = record['native_components']
    if not isinstance(components, list):
        raise ValueError('explicit native component list required')
    seen = set()
    for component in components:
        fields(component, ('id', 'name', 'version', 'distribution', 'linkage', 'source_url', 'notice_kind', 'notice_sha256'), 'native component')
        ident = identifier(component['id'], 'native component id')
        if ident.casefold() in seen:
            raise ValueError('duplicate native component identity')
        seen.add(ident.casefold())
        identifier(component['name'], 'native component name')
        identifier(component['version'], 'native component version')
        url(component['source_url'])
        if component['distribution'] not in ('bundled', 'os-provided') or component['linkage'] not in ('static', 'dynamic'):
            raise ValueError('native distribution/linkage classification required')
        if component['distribution'] == 'bundled' and component['linkage'] != 'static':
            raise ValueError('bundled shared libraries need a separately reviewed payload schema; only static bundling supported')
        if component['distribution'] == 'os-provided' and component['linkage'] != 'dynamic':
            raise ValueError('OS-provided component must not be statically redistributed')
        if component['notice_sha256'] is None:
            if component['distribution'] == 'bundled' or component['notice_kind'] is not None:
                raise ValueError('bundled native component requires full-text notice hash')
        else:
            hex_digest(component['notice_sha256'])
            if component['notice_kind'] != 'full-text':
                raise ValueError('explicit full-text native notice required')
    if artifact['features'] == ['tls']:
        openssl = [c for c in components if c['name'].casefold() == 'openssl']
        if (len(openssl) != 1 or openssl[0]['notice_sha256'] is None
                or not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+[A-Za-z0-9.+_-]*', openssl[0]['version'])):
            raise ValueError('TLS requires named OpenSSL version/linkage and full-text notice hash')


def git_file(source, commit, name):
    try:
        command = ['git', '--no-replace-objects', '-C', str(source)]
        entry = subprocess.run([*command, 'ls-tree', commit, '--', name],
                               check=True, capture_output=True, timeout=30).stdout
        if not entry.startswith((b'100644 blob ', b'100755 blob ')) or entry.count(b'\n') != 1:
            raise ValueError(f'immutable source notice is missing or nonregular: {name}')
        return subprocess.run([*command, 'show', f'{commit}:{name}'],
                              check=True, capture_output=True, timeout=30).stdout
    except (OSError, subprocess.SubprocessError) as error:
        raise ValueError(f'immutable source object unavailable: {commit}:{name}') from error


def source_payloads(source, record):
    commit = record['source']['commit']
    cargo = tomllib.loads(git_file(source, commit, 'Cargo.toml').decode())
    artifact = record['artifact']
    if cargo['package']['name'] != artifact['name'] or cargo['package']['version'] != artifact['version']:
        raise ValueError('project source package/version mismatch (CLI version is separate)')
    if any(f not in cargo.get('features', {}) for f in artifact['features']):
        raise ValueError('feature missing in immutable source')
    lock_data = git_file(source, commit, 'Cargo.lock')
    if sha(lock_data) != record['source']['lock_sha256']:
        raise ValueError('immutable source lock hash mismatch')
    payloads = {name: git_file(source, commit, name) for name in ('LICENSE', 'NOTICE')}
    for name in UPSTREAM_FILES:
        path = 'licenses/upstream/' + name
        payloads[path] = git_file(source, commit, path)
    provenance = json_bytes(payloads['licenses/upstream/PROVENANCE.json'], 'upstream provenance')
    hex_digest(provenance['source_commit'], 40)
    # The source's provenance ledger itself is included byte-for-byte. Fixed
    # known files are read from Git objects, not followed through checkout paths.
    lock = tomllib.loads(lock_data.decode())
    if any(p.get('source') is not None and not p['source'].startswith('registry+') for p in lock['package']):
        raise ValueError('source lock contains unsupported non-registry dependency')
    return payloads, lock, provenance['source_commit']


def public_metadata(value):
    """Reject machine-root leaks in public metadata, not alter notice bytes."""
    if isinstance(value, dict):
        for key, item in value.items():
            public_metadata(key)
            public_metadata(item)
    elif isinstance(value, list):
        for item in value:
            public_metadata(item)
    elif isinstance(value, str):
        if re.search(r'(?:^|[\s"=])(?:/(?:root|home|Users|tmp|private|mnt|temp|var/(?:tmp|folders)|run/user|dev/shm)/|[A-Za-z]:[\\/])', value):
            raise ValueError('physical machine path in public metadata')


def license_payloads(root, record, lock):
    raw_manifest = read_checked(root / 'MANIFEST.json', record['license_manifest_sha256'], 'license manifest')
    manifest = json_bytes(raw_manifest, 'license manifest')
    public_metadata(manifest)
    fields(manifest, ('schema_version', 'cargo_lock_sha256', 'scope', 'license_policy',
                      'excluded_scope', 'source_policy', 'packages', 'rust', 'files'), 'license manifest')
    if manifest.get('schema_version') != 1 or manifest.get('cargo_lock_sha256') != record['source']['lock_sha256']:
        raise ValueError('license bundle lock/schema mismatch')
    fields(manifest['rust'], ('scope', 'rustc_vv', 'notices'), 'license Rust provenance')
    if manifest.get('rust', {}).get('rustc_vv') != record['toolchain']['rustc_vv']:
        raise ValueError('license bundle compiler provenance mismatch')
    locked = {(p['name'], p['version'], p['source'], p['checksum']) for p in lock['package'] if p.get('source', '').startswith('registry+')}
    for package in manifest['packages']:
        fields(package, ('name', 'version', 'source', 'archive_sha256', 'declared_license',
                         'declared_license_file', 'repository', 'cargo_toml_sha256', 'vcs_info', 'notices'), 'license package')
        identifier(package['name'], 'license package')
        identifier(package['version'], 'license package version')
        hex_digest(package['cargo_toml_sha256'])
        if package['repository'] is not None:
            url(package['repository'])
        if package['declared_license_file'] is not None:
            relative(package['declared_license_file'])
        for notice in package['notices']:
            fields(notice, ('path', 'size', 'sha256'), 'crate license notice')
            relative(notice['path'])
            hex_digest(notice['sha256'])
    packaged = [(p['name'], p['version'], p['source'], p['archive_sha256']) for p in manifest['packages']]
    if len(packaged) != len(set(packaged)) or set(packaged) != locked:
        raise ValueError('license bundle package set differs from immutable lock')
    payloads = {'MANIFEST.json': raw_manifest}
    folded = {'manifest.json', 'sha256sums'}
    for entry in manifest['files']:
        fields(entry, ('path', 'size', 'sha256'), 'license file')
        name = relative(entry['path'])
        if name.casefold() in folded:
            raise ValueError('duplicate license bundle member')
        folded.add(name.casefold())
        data = read_checked(root / name, entry['sha256'], 'license payload')
        if type(entry['size']) is not int or len(data) != entry['size']:
            raise ValueError('license file size mismatch')
        payloads[name] = data
    for package in manifest['packages']:
        for notice in package['notices']:
            path = f"crates/{package['name']}-{package['version']}/{notice['path']}"
            if path not in payloads or sha(payloads[path]) != notice['sha256'] or len(payloads[path]) != notice['size']:
                raise ValueError('license package notice metadata/payload mismatch')
    for required in ('rust/COPYRIGHT.html', 'rust/licenses/MIT.txt', 'rust/licenses/Apache-2.0.txt', 'rust/rustc-Vv.txt'):
        if required not in payloads:
            raise ValueError('license bundle missing required Rust report/common terms')
    if payloads['rust/rustc-Vv.txt'] != record['toolchain']['rustc_vv'].encode():
        raise ValueError('license compiler text mismatch')
    checksums = regular_bytes(root / 'SHA256SUMS')
    expected = ''.join(f'{sha(data)}  {name}\n' for name, data in sorted(payloads.items())).encode()
    if checksums != expected:
        raise ValueError('license checksum list missing/extra/tampered entries')
    payloads['SHA256SUMS'] = checksums
    # Enumeration only rejects extras; selection is exclusively manifest-listed.
    actual = set()
    for directory, dirs, files in os.walk(root, followlinks=False):
        for name in dirs + files:
            if (Path(directory) / name).is_symlink():
                raise ValueError('symlink in license bundle')
        for name in files:
            actual.add((Path(directory) / name).relative_to(root).as_posix())
    if actual != set(payloads):
        raise ValueError('license bundle has extra or missing unselected files')
    return {'licenses/dependencies/' + name: data for name, data in payloads.items()}


def smoke_projection(manifest, summary, record, upstream):
    artifact = record['artifact']
    if manifest.get('candidate', {}).get('sha256') != artifact['binary_sha256']:
        raise ValueError('smoke candidate binary hash mismatch')
    if manifest.get('reference_self') is not False:
        raise ValueError('candidate smoke cannot be reference-self surrogate')
    tls = artifact['features'] == ['tls']
    if manifest.get('tls_feature') is not tls or manifest.get('version_hex') != artifact['cli_version_hex']:
        raise ValueError('smoke feature/CLI version mismatch')
    if manifest.get('source_pin') != upstream:
        raise ValueError('smoke upstream pin differs from source notice provenance')
    system, os_name, machines = TARGETS[artifact['target']]
    runtime = manifest.get('runtime', {})
    if (runtime.get('system') != system or runtime.get('os_name') != os_name
            or str(runtime.get('machine', '')).casefold() not in machines):
        raise ValueError('foreign native platform smoke for selected target')
    fields(summary, ('all_passed', 'passed', 'total', 'results', 'manifest'), 'smoke summary')
    names = DEFAULT_CASES + (('tls-ping', 'tls-binary-echo') if tls else ())
    if (summary['all_passed'] is not True or type(summary['passed']) is not int
            or type(summary['total']) is not int or summary['passed'] != len(names)
            or summary['total'] != len(names) or not isinstance(summary['results'], list)
            or len(summary['results']) != len(names)):
        raise ValueError('smoke requires exact complete successful five/default or seven/TLS cases')
    seen = set()
    rows = []
    for row in summary['results']:
        fields(row, ('case', 'passed', 'assertions'), 'smoke result')
        name = row['case']
        if name not in names or name in seen or row['passed'] is not True:
            raise ValueError('smoke missing/duplicate/unknown/failed case')
        seen.add(name)
        required = set(BASE_ASSERTIONS)
        if name not in ('version', 'help'):
            required.update(WIRE_ASSERTIONS)
        if name.startswith('tls-'):
            required.update(('actual_tls_and_sni', 'assets_unchanged'))
        assertions = row['assertions']
        if (not isinstance(assertions, dict) or set(assertions) != required
                or any(value is not True for value in assertions.values())):
            raise ValueError('smoke failed/missing/unknown assertion or timeout/spawn evidence')
        rows.append({'case': name, 'passed': True, 'assertions': assertions})
    hex_digest(manifest['tool_sha256'])
    return {'scope': 'Native selected smoke cases only; not full compatibility acceptance.',
            'binary_sha256': artifact['binary_sha256'], 'upstream_source_pin': upstream,
            'native_system': system, 'native_machine': runtime['machine'].casefold(),
            'tls_feature': tls, 'version_hex': artifact['cli_version_hex'],
            'original_manifest_sha256': record['smoke']['manifest_sha256'],
            'original_summary_sha256': record['smoke']['summary_sha256'],
            'tool_sha256': manifest['tool_sha256'],
            'results': sorted(rows, key=lambda row: row['case'])}


def linkage_evidence(value, record):
    fields(value, ('dynamic_libraries', 'openssl'), 'linkage evidence')
    imported = value['dynamic_libraries']
    if not isinstance(imported, list):
        raise ValueError('linkage evidence dynamic_libraries must be a list')
    seen = set()
    for name in imported:
        if (not isinstance(name, str) or not name or "\\" in name or ':' in name
                or any(ord(c) < 33 for c in name)
                or any(p in ('', '.', '..') for p in name.lstrip('/').split('/'))
                or name.startswith('//')
                or name.casefold() in seen):
            raise ValueError('unsafe or duplicate dynamic library evidence name')
        # Public loader paths such as /usr/lib/libSystem.B.dylib and @rpath
        # names are provenance, not files selected for reading or redistribution.
        public_metadata(name)
        seen.add(name.casefold())
    if any(c['name'].casefold() == 'openssl' and c['linkage'] == 'static'
           for c in record['native_components']):
        for name in imported:
            if re.match(r'(?:libssl|libcrypto|ssleay|libeay)', PurePosixPath(name).name, re.I):
                raise ValueError('static OpenSSL claim contradicts dynamic OpenSSL library import')
    openssl = value['openssl']
    if record['artifact']['features'] != ['tls']:
        if openssl is not None:
            raise ValueError('default linkage evidence requires openssl=null')
        return
    fields(openssl, ('version_text', 'header_sha256', 'libraries'), 'OpenSSL evidence')
    component = next(c for c in record['native_components'] if c['name'].casefold() == 'openssl')
    version = openssl['version_text']
    match = re.fullmatch(r'OpenSSL ([A-Za-z0-9.+_-]+)(?: [A-Za-z0-9 .()+_-]+)?', version) if isinstance(version, str) else None
    if match is None or match.group(1) != component['version']:
        raise ValueError('OpenSSL evidence header version must equal native component version; no Python SSL substitution')
    hex_digest(openssl['header_sha256'])
    libraries = openssl['libraries']
    if not isinstance(libraries, list):
        raise ValueError('OpenSSL archive evidence must be a list')
    if component['linkage'] == 'static':
        if len(libraries) != 2:
            raise ValueError('static OpenSSL evidence needs exactly ssl and crypto archives')
        roles = set()
        names = set()
        for library in libraries:
            fields(library, ('name', 'sha256', 'size'), 'OpenSSL archive evidence')
            name = library['name']
            if not isinstance(name, str):
                raise ValueError('OpenSSL archive logical basename required')
            match = re.fullmatch(r'(?:lib)?(ssl|crypto)\.(?:a|lib)', name, re.I)
            if match is None or name.casefold() in names or match.group(1).casefold() in roles:
                raise ValueError('OpenSSL archive names must be unique ssl/crypto .a/.lib logical basenames')
            names.add(name.casefold())
            roles.add(match.group(1).casefold())
            hex_digest(library['sha256'])
            if type(library['size']) is not int or library['size'] <= 0:
                raise ValueError('OpenSSL archive evidence needs positive byte size')
    elif libraries:
        raise ValueError('dynamic OpenSSL evidence must not claim linked static archives')
    public_metadata(openssl)


def native_payloads(record, report, inputs):
    fields(report, ('schema_version', 'binary_sha256', 'target', 'inspection', 'components', 'evidence'), 'linkage report')
    if (type(report['schema_version']) is not int or report['schema_version'] != 1
            or report['binary_sha256'] != record['artifact']['binary_sha256']
            or report['target'] != record['artifact']['target']
            or report['components'] != record['native_components']
            or report['inspection'] not in ('readelf', 'otool', 'dumpbin', 'objdump', 'llvm-readobj', 'manual-reviewed')):
        raise ValueError('linkage report differs from explicitly bound binary/target/components')
    linkage_evidence(report['evidence'], record)
    expected = {c['id']: c['notice_sha256'] for c in record['native_components'] if c['notice_sha256'] is not None}
    if set(inputs) != set(expected):
        raise ValueError('native notice inputs must exactly match required notice components')
    result = {}
    for ident, checksum in expected.items():
        path = Path(inputs[ident])
        if path.suffix.casefold() in ('.pem', '.key', '.crt', '.cer', '.p12', '.pfx', '.exe', '.dll', '.so', '.env'):
            raise ValueError('key/cert/binary/environment file is not a native notice')
        data = read_checked(path, checksum, 'native notice')
        if (not data or data.startswith((b'\x7fELF', b'MZ'))
                or re.search(br'-----BEGIN [^-]*(?:PRIVATE KEY|CERTIFICATE)-----', data)):
            raise ValueError('native notice is empty or contains key/cert/binary material')
        result[f'licenses/native/{ident}.txt'] = data
    return result


def validate_names(payloads):
    seen = set()
    for name in payloads:
        relative(name)
        if name.casefold() in seen:
            raise ValueError('duplicate/casefold archive member')
        seen.add(name.casefold())
    for name in seen:
        if any('/'.join(name.split('/')[:i]) in seen for i in range(1, len(name.split('/')))):
            raise ValueError('archive file/parent collision')


def write_archive(payloads, root, output, archive_format, executable):
    output = Path(output).absolute()
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'refusing existing output: {output}')
    parent = output.parent
    for path in (parent, *parent.parents):
        if path.is_symlink():
            raise ValueError('output ancestor symlink rejected')
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(prefix='.executable-package-', dir=parent, delete=False) as stream:
            temporary = Path(stream.name)
            if archive_format == 'tar.gz':
                with gzip.GzipFile(filename='', mode='wb', fileobj=stream, mtime=0, compresslevel=9) as compressed:
                    with tarfile.open(fileobj=compressed, mode='w', format=tarfile.USTAR_FORMAT) as archive:
                        for name, data in sorted(payloads.items()):
                            entry = tarfile.TarInfo(root + '/' + name)
                            entry.size = len(data)
                            entry.mode = 0o755 if name == executable else 0o644
                            entry.uid = entry.gid = entry.mtime = 0
                            entry.uname = entry.gname = ''
                            archive.addfile(entry, io.BytesIO(data))
            elif archive_format == 'zip':
                with zipfile.ZipFile(stream, 'w', compression=zipfile.ZIP_STORED) as archive:
                    for name, data in sorted(payloads.items()):
                        entry = zipfile.ZipInfo(root + '/' + name, date_time=(1980, 1, 1, 0, 0, 0))
                        entry.create_system = 3
                        entry.external_attr = (stat.S_IFREG | (0o755 if name == executable else 0o644)) << 16
                        entry.compress_type = zipfile.ZIP_STORED
                        archive.writestr(entry, data)
            else:
                raise ValueError('archive format must be tar.gz or zip')
            stream.flush()
            os.fsync(stream.fileno())
        # Same-filesystem hard link is atomic and cannot replace an existing
        # output, unlike rename onto an attacker-created or preexisting file.
        os.link(temporary, output)
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)


def package(binary, build_record, build_record_sha256, source, license_bundle,
            smoke_manifest, smoke_summary, linkage_report, native_notices,
            output, archive_format, release=False):
    output = Path(output)
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'refusing existing output: {output}')
    raw_record = read_checked(build_record, build_record_sha256, 'build record')
    record = json_bytes(raw_record, 'build record')
    schema(record)
    if raw_record != encode(record):
        raise ValueError('canonical producer input required for build record; use unchanged canonical collect-build-record.py output')
    public_metadata(record)
    if release and record['compatibility_status'] != 'accepted':
        raise ValueError('release packaging requires separately accepted compatibility_status; smoke is insufficient')
    artifact = record['artifact']
    binary_bytes = read_checked(binary, artifact['binary_sha256'], 'binary')
    if len(binary_bytes) != artifact['binary_size']:
        raise ValueError('binary size mismatch')
    payloads, lock, upstream = source_payloads(source, record)
    payloads.update(license_payloads(Path(license_bundle), record, lock))
    sm = json_bytes(read_checked(smoke_manifest, record['smoke']['manifest_sha256'], 'smoke manifest'), 'smoke manifest')
    ss = json_bytes(read_checked(smoke_summary, record['smoke']['summary_sha256'], 'smoke summary'), 'smoke summary')
    projection = smoke_projection(sm, ss, record, upstream)
    raw_linkage = read_checked(linkage_report, record['linkage_report_sha256'], 'linkage report')
    linkage = json_bytes(raw_linkage, 'linkage report')
    if raw_linkage != encode(linkage):
        raise ValueError('canonical producer input required for linkage report; use unchanged canonical collect-build-record.py output')
    payloads.update(native_payloads(record, linkage, native_notices))
    executable = 'bin/redis-cli' + ('.exe' if artifact['target'].split('-')[2] == 'windows' else '')
    payloads[executable] = binary_bytes
    public_metadata(linkage)
    public_metadata(projection)
    payloads['provenance/build-record.json'] = encode(record)
    payloads['provenance/linkage.json'] = encode(linkage)
    payloads['provenance/smoke.json'] = encode(projection)
    feature_label = 'tls' if artifact['features'] else 'default'
    root = f"redis-cli-rs-{artifact['version']}-{artifact['target']}-{feature_label}"
    manifest = {'schema_version': 1, 'archive_root': root,
                'compatibility_status': record['compatibility_status'],
                'provenance_policy': 'Producer-supplied immutable build record; consistency verified, not independent historical build attestation. Selected native smoke is not full compatibility acceptance.',
                'native_policy': 'Bundled native components have explicit supplied full-text notices. OS-provided libraries are named, not physically redistributed or granted a fabricated license. No unrelated runtime/system files collected.',
                'build_record_sha256': build_record_sha256,
                'build': record,
                'files': [{'path': name, 'size': len(data), 'sha256': sha(data), 'mode': '0755' if name == executable else '0644'}
                          for name, data in sorted(payloads.items())]}
    payloads['MANIFEST.json'] = encode(manifest)
    payloads['SHA256SUMS'] = ''.join(f'{sha(data)}  {name}\n' for name, data in sorted(payloads.items())).encode()
    validate_names(payloads)
    write_archive(payloads, root, output, archive_format, executable)
    return {'archive_root': root, 'archive_sha256': sha(output.read_bytes()),
            'manifest_sha256': sha(payloads['MANIFEST.json']), 'members': len(payloads),
            'compatibility_status': record['compatibility_status']}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ('binary', 'build-record', 'source', 'license-bundle', 'smoke-manifest', 'smoke-summary', 'linkage-report', 'output'):
        parser.add_argument('--' + option, type=Path, required=True)
    parser.add_argument('--build-record-sha256', required=True, help='explicit immutable producer-record pin')
    parser.add_argument('--native-notice', action='append', default=[], metavar='ID=PATH', help='exact required native notice inputs; repeatable')
    parser.add_argument('--format', choices=('tar.gz', 'zip'), required=True)
    parser.add_argument('--release', action='store_true', help='reject not-accepted CI artifacts; no upload or tagging')
    args = parser.parse_args()
    try:
        notices = {}
        for value in args.native_notice:
            ident, separator, path = value.partition('=')
            if not separator or not path or ident in notices:
                raise ValueError('native notices must be unique ID=PATH arguments')
            notices[ident] = Path(path)
        result = package(args.binary, args.build_record, args.build_record_sha256, args.source,
                         args.license_bundle, args.smoke_manifest, args.smoke_summary, args.linkage_report,
                         notices, args.output, args.format, args.release)
    except (OSError, ValueError, KeyError, TypeError, tarfile.TarError, zipfile.BadZipFile) as error:
        parser.exit(1, f'executable package: {error}\n')
    print(json.dumps(result, sort_keys=True))


if __name__ == '__main__':
    main()
