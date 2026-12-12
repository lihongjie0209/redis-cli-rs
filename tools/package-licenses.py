#!/usr/bin/env python3
"""Build an offline notice directory for all locked registry packages and Rust.

No license-option selection or per-binary linkage claim is made. Source notices
are authenticated against checksum-verified Cargo archives, never fetched.
Requires Python 3.11+ (tomllib) and an installed toolchain with rust-docs.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import stat
import subprocess
import tarfile
import tempfile
import tomllib


NOTICE = re.compile(r'^(?:licen[cs]e|copying|copyright|notice|unlicense)(?:$|[._-])', re.I)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def safe_relative(name):
    path = PurePosixPath(name)
    if (not name or path.is_absolute() or '\\' in name or ':' in name
            or any(part in ('', '.', '..') for part in name.split('/'))
            or any(ord(char) < 32 for char in name)):
        raise ValueError(f'unsafe path: {name!r}')
    return path


def read_file(root, relative):
    """Read only regular files below an explicit root; reject child symlinks."""
    path = root
    parts = safe_relative(relative).parts
    for index, part in enumerate(parts):
        path = path / part
        mode = path.lstat().st_mode
        if stat.S_ISLNK(mode):
            raise ValueError(f'symlink not allowed: {path}')
        expected = stat.S_ISREG if index == len(parts) - 1 else stat.S_ISDIR
        if not expected(mode):
            raise ValueError(f'nonregular source path: {path}')
    return path.read_bytes()


def archive_files(path, prefix, checksum):
    data = path.read_bytes()
    if sha(data) != checksum:
        raise ValueError(f'Cargo.lock archive checksum mismatch: {path}')
    result = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode='r:*') as archive:
        seen = set()
        for member in archive:
            name = member.name.rstrip('/') if member.isdir() else member.name
            parts = safe_relative(name).parts
            if parts[0] != prefix:
                raise ValueError(f'archive path outside package: {name}')
            if name in seen:
                raise ValueError(f'duplicate archive path: {name}')
            seen.add(name)
            if member.isdir():
                continue
            if not member.isfile() or len(parts) < 2:
                raise ValueError(f'nonregular archive path: {name}')
            relative = '/'.join(parts[1:])
            # Read only metadata and notices, not crate code/build payloads.
            if relative in ('Cargo.toml', '.cargo_vcs_info.json') or NOTICE.match(parts[-1]):
                with archive.extractfile(member) as stream:
                    result[relative] = stream.read()
    return result


def source_notice_names(root):
    result = set()
    for directory, dirs, files in os.walk(root, followlinks=False):
        for name in dirs + files:
            path = Path(directory) / name
            if path.is_symlink():
                raise ValueError(f'symlink not allowed in package source: {path}')
        for name in files:
            if NOTICE.match(name):
                result.add((Path(directory) / name).relative_to(root).as_posix())
    return result


def collect(lockfile, cargo_home, source_roots, sysroot, rustc_vv):
    lock_data = lockfile.read_bytes()
    lock = tomllib.loads(lock_data.decode())
    payloads = {}
    packages = []
    identities = set()
    for package in lock.get('package', []):
        source = package.get('source')
        if source is None:  # Workspace packages have their own project notices.
            continue
        if not source.startswith('registry+'):
            raise ValueError(f'unsupported locked source {source!r}; supply a separately reviewed source policy')
        name, version = package['name'], package['version']
        if (not re.fullmatch(r'[A-Za-z0-9_-]+', name)
                or not re.fullmatch(r'[A-Za-z0-9.+_-]+', version)):
            raise ValueError(f'unsafe package identity: {name!r} {version!r}')
        prefix = f'{name}-{version}'
        safe_relative(prefix)
        if '/' in prefix or prefix in identities:
            raise ValueError(f'duplicate or unsafe package identity: {prefix}')
        identities.add(prefix)
        checksum = package.get('checksum', '')
        if not re.fullmatch('[0-9a-f]{64}', checksum):
            raise ValueError(f'missing/invalid lock checksum: {prefix}')
        archives = sorted((cargo_home / 'registry/cache').glob(f'*/{prefix}.crate'))
        sources = [root / prefix for root in source_roots if (root / prefix).exists()]
        if not archives or len(sources) != 1:
            raise ValueError(f'{prefix}: need cached archives and exactly one source directory; '
                             'provide --cargo-home and --registry-source-root for an offline Cargo cache')
        archive = archives[0]
        # Resolve explicitly selected roots, but never accept symlink children.
        for cached in archives:
            archive_data = read_file(cargo_home, cached.relative_to(cargo_home).as_posix())
            if sha(archive_data) != checksum:
                raise ValueError(f'Cargo.lock archive checksum mismatch: {cached}')
        source_dir = sources[0]
        if source_dir.is_symlink():
            raise ValueError(f'symlink package root: {source_dir}')
        archived = archive_files(archive, prefix, checksum)
        cargo_toml = read_file(source_dir, 'Cargo.toml')
        if archived.get('Cargo.toml') != cargo_toml:
            raise ValueError(f'Cargo.toml differs from verified archive: {prefix}')
        metadata = tomllib.loads(cargo_toml.decode())['package']
        if (metadata.get('name'), metadata.get('version')) != (name, version):
            raise ValueError(f'package identity differs from lock: {prefix}')
        notice_names = {p for p in archived if NOTICE.match(PurePosixPath(p).name)}
        license_file = metadata.get('license-file')
        if license_file:
            safe_relative(license_file)
            # Nonstandard named license files require explicit archive support,
            # never silently omit them or guess another license text.
            if license_file not in archived:
                raise ValueError(f'{prefix}: license-file {license_file!r} needs explicit inventory support')
            notice_names.add(license_file)
        if not notice_names or source_notice_names(source_dir) != notice_names:
            raise ValueError(f'notice set differs from verified archive or is empty: {prefix}')
        records = []
        for relative in sorted(notice_names):
            data = read_file(source_dir, relative)
            if data != archived[relative]:
                raise ValueError(f'notice differs from verified archive: {prefix}/{relative}')
            target = f'crates/{prefix}/{relative}'
            payloads[target] = data
            records.append({'path': relative, 'size': len(data), 'sha256': sha(data)})
        vcs = None
        if '.cargo_vcs_info.json' in archived:
            data = read_file(source_dir, '.cargo_vcs_info.json')
            if data != archived['.cargo_vcs_info.json']:
                raise ValueError(f'VCS provenance differs from archive: {prefix}')
            vcs = json.loads(data)
        packages.append({'name': name, 'version': version, 'source': source,
                         'archive_sha256': checksum, 'declared_license': metadata.get('license'),
                         'declared_license_file': license_file, 'repository': metadata.get('repository'),
                         'cargo_toml_sha256': sha(cargo_toml), 'vcs_info': vcs, 'notices': records})
    if not packages:
        raise ValueError('no registry packages found in Cargo.lock')
    runtime_records = []
    for relative in ('COPYRIGHT.html', 'licenses/MIT.txt', 'licenses/Apache-2.0.txt'):
        try:
            data = read_file(sysroot, 'share/doc/rust/' + relative)
        except FileNotFoundError as error:
            raise ValueError(f'missing Rust notice {relative}; install rust-docs for the selected '
                             'toolchain before running this offline tool (no automatic fetch)') from error
        path = 'rust/' + relative
        payloads[path] = data
        runtime_records.append({'path': path, 'source_relative_path': 'share/doc/rust/' + relative,
                                'size': len(data), 'sha256': sha(data)})
    payloads['rust/rustc-Vv.txt'] = rustc_vv.encode('utf-8')
    manifest = {
        'schema_version': 1, 'cargo_lock_sha256': sha(lock_data),
        'scope': 'All potential locked registry packages, including optional, build and target-specific packages; not a claim all are linked.',
        'license_policy': 'Verbatim supplied notices and literal declared license expressions; no license option chosen or grant invented. Installed Apache text is also a common full text for pointer-only notices such as shlex.',
        'excluded_scope': 'Native OpenSSL, libc, CRT and other system-library distribution notices require separate per-artifact packaging; not covered by this bundle.',
        'source_policy': 'Every crate archive verified against Cargo.lock; every packaged crate notice and metadata verified against that archive. No network or installation performed.',
        'packages': sorted(packages, key=lambda p: (p['name'], p['version'])),
        'rust': {'scope': 'Installed full compiler/toolchain and runtime third-party report; includes broader compiler/build components, not a claim all components are linked.',
                 'rustc_vv': rustc_vv, 'notices': runtime_records},
        'files': [{'path': p, 'size': len(data), 'sha256': sha(data)} for p, data in sorted(payloads.items())],
    }
    payloads['MANIFEST.json'] = (json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=True) + '\n').encode()
    payloads['SHA256SUMS'] = ''.join(f'{sha(data)}  {name}\n' for name, data in sorted(payloads.items())).encode()
    return payloads, manifest


def build_bundle(lockfile, cargo_home, source_roots, sysroot, rustc_vv, output):
    output = Path(output).absolute()
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'refusing to overwrite output: {output}')
    payloads, manifest = collect(Path(lockfile), Path(cargo_home).resolve(),
                                 [Path(p).resolve() for p in source_roots], Path(sysroot).resolve(), rustc_vv)
    # Stage verified bytes completely before creating output. mkdir is the
    # exclusive no-overwrite reservation; only our own directory is cleaned.
    with tempfile.TemporaryDirectory(prefix='.license-bundle-', dir=output.parent) as temporary:
        stage = Path(temporary)
        for name, data in sorted(payloads.items()):
            path = stage / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        output.mkdir(mode=0o755, exist_ok=False)
        try:
            for name in sorted(payloads):
                target = output / name
                target.parent.mkdir(parents=True, exist_ok=True)
                with target.open('xb') as stream:
                    stream.write((stage / name).read_bytes())
                target.chmod(0o644)
                os.utime(target, (0, 0))
            for directory, _, _ in os.walk(output, topdown=False):
                Path(directory).chmod(0o755)
                os.utime(directory, (0, 0))
        except BaseException:
            shutil.rmtree(output)
            raise
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lockfile', type=Path, required=True)
    parser.add_argument('--cargo-home', type=Path, required=True, help='offline cache root containing registry/cache')
    parser.add_argument('--registry-source-root', type=Path, action='append', required=True,
                        help='registry source directory containing name-version directories; repeatable')
    parser.add_argument('--sysroot', type=Path, required=True, help='installed Rust toolchain with rust-docs')
    parser.add_argument('--rustc', default='rustc', help='compiler executable, resolved using PATH by default')
    parser.add_argument('--output', type=Path, required=True, help='new directory; never overwritten')
    args = parser.parse_args()
    try:
        actual = subprocess.run([args.rustc, '--print', 'sysroot'], check=True, capture_output=True,
                                text=True, timeout=30).stdout.strip()
        if Path(actual).resolve() != args.sysroot.resolve():
            raise ValueError('--rustc sysroot differs from --sysroot; select the matching compiler explicitly')
        vv = subprocess.run([args.rustc, '-Vv'], check=True, capture_output=True, text=True, timeout=30).stdout
        manifest = build_bundle(args.lockfile, args.cargo_home, args.registry_source_root,
                                args.sysroot, vv, args.output)
    except (OSError, ValueError, KeyError, tarfile.TarError, subprocess.SubprocessError) as error:
        parser.exit(1, f'license bundle: {error}\n')
    print(json.dumps({'packages': len(manifest['packages']), 'files': len(manifest['files']),
                      'manifest_sha256': sha((args.output / 'MANIFEST.json').read_bytes())}, sort_keys=True))


if __name__ == '__main__':
    main()
