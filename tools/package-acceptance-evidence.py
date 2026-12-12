#!/usr/bin/env python3
"""Package an explicitly reviewed local evidence selection; never discover or upload files."""
import argparse
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import re
import stat
import tarfile
import tempfile

CLASSES = {'RED', 'GREEN', 'HELD', 'INVALID', 'LEDGER', 'REPRODUCER', 'LICENSE'}
KINDS = {'summary', 'manifest', 'result', 'record', 'stdout', 'stderr', 'wire',
         'driver-log', 'console-transcript', 'fixture-source', 'ledger', 'license'}
RESERVED = {'manifest.json', 'sha256sums'}
DENIED_DIRS = {'.git', '.reference', '__pycache__', 'source', 'binaries', 'certs',
               'certificates', 'tls-assets', 'backup', 'dependencies', 'keys', 'secrets', 'credentials'}
DENIED_SUFFIXES = {'.exe', '.dll', '.so', '.dylib', '.a', '.o', '.rlib', '.rmeta',
                   '.binary', '.pyc', '.rdb', '.pem', '.key', '.crt', '.cer',
                   '.p12', '.pfx', '.p7b', '.jks', '.history', '.cert', '.der', '.csr', '.pub', '.gpg'}
DUMP_KEYS = {'env', 'environment', 'environ', 'environmentvariables',
             'process_environment', 'credentials', 'private_key', 'privatekey'}


def safe_relative(value):
    if not isinstance(value, str) or not value or '\\' in value or ':' in value:
        raise ValueError('path must be a relative POSIX name')
    if any(ord(char) < 32 or 0xD800 <= ord(char) <= 0xDFFF for char in value):
        raise ValueError('control/surrogate characters in path')
    parts = value.split('/')
    if any(part in ('', '.', '..') for part in parts):
        raise ValueError('absolute, empty or traversal path component')
    return parts


def check_file_policy(relative):
    parts = safe_relative(relative)
    names = [part.lower() for part in parts]
    if any(part in DENIED_DIRS or part == 'target' or part.startswith('target-') for part in names):
        raise ValueError('excluded build/source/secret directory')
    name = names[-1]
    if Path(name).suffix in DENIED_SUFFIXES or name in ('redis-cli', 'redis-server', '.env', 'id_rsa', 'id_dsa', 'id_ecdsa', 'id_ed25519', 'authorized_keys', 'known_hosts'):
        raise ValueError('excluded binary, key, certificate or environment file')
    if any(word in name for word in ('environment', 'env.dump', 'env.json', 'credential', 'password', 'private-key', 'privatekey', 'history')):
        raise ValueError('excluded sensitive file class')
    if name.startswith(('hosts.', 'nsswitch', 'mountinfo')):
        raise ValueError('excluded machine configuration dump')


def validate_selection(selection):
    if not isinstance(selection, dict) or selection.get('version') != 1 or not isinstance(selection.get('roots'), list) or not isinstance(selection.get('files'), list):
        raise ValueError('expected selection version 1 with roots and files lists')
    roots = {}
    for root in selection['roots']:
        if not isinstance(root, dict):
            raise ValueError('root entry must be an object')
        key, value = root.get('id'), root.get('path')
        if not isinstance(key, str) or not re.fullmatch(r'[a-z0-9][a-z0-9_-]*', key) or key in roots:
            raise ValueError('invalid or duplicate root ID')
        if not isinstance(value, str) or not value.startswith('/') or value.startswith('//') or '\0' in value:
            raise ValueError('root must be an absolute local POSIX directory')
        if any(part in ('.', '..') for part in value.split('/')):
            raise ValueError('root traversal component')
        roots[key] = value
    names = set()
    entries = []
    for entry in selection['files']:
        if not isinstance(entry, dict):
            raise ValueError('file entry must be an object')
        root, relative, logical = entry.get('root'), entry.get('path'), entry.get('archive_path')
        if root not in roots:
            raise ValueError('file refers to undeclared root')
        check_file_policy(relative)
        check_file_policy(logical)
        folded = logical.casefold()
        if folded in RESERVED or any(folded.startswith(name + '/') for name in RESERVED) or any(folded == name or folded.startswith(name + '/') or name.startswith(folded + '/') for name in names):
            raise ValueError('duplicate or reserved archive name')
        names.add(folded)
        size, digest = entry.get('size'), entry.get('sha256')
        if type(size) is not int or size < 0 or not isinstance(digest, str) or not re.fullmatch('[0-9a-f]{64}', digest):
            raise ValueError('invalid expected size or SHA-256')
        if entry.get('classification') not in CLASSES or entry.get('kind') not in KINDS:
            raise ValueError('file lacks reviewed classification/kind')
        entries.append(dict(entry))
    if not entries:
        raise ValueError('empty evidence selection')
    return roots, sorted(entries, key=lambda entry: entry['archive_path'])


def open_root(path):
    if os.open not in os.supports_dir_fd or not hasattr(os, 'O_NOFOLLOW'):
        raise ValueError('secure directory-relative opens require a supported POSIX platform')
    descriptor = os.open('/', os.O_RDONLY | os.O_DIRECTORY)
    try:
        for part in path.split('/')[1:]:
            if not part:
                continue
            child = os.open(part, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=descriptor)
            os.close(descriptor)
            descriptor = child
        return descriptor
    except BaseException:
        os.close(descriptor)
        raise


def open_file(root, relative):
    descriptor = open_root(root)
    try:
        parts = safe_relative(relative)
        for part in parts[:-1]:
            child = os.open(part, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=descriptor)
            os.close(descriptor)
            descriptor = child
        result = os.open(parts[-1], os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=descriptor)
        if not stat.S_ISREG(os.fstat(result).st_mode):
            os.close(result)
            raise ValueError('selected payload is not a regular file')
        return result
    finally:
        os.close(descriptor)


def reject_content(data, relative):
    if b'-----BEGIN ' in data and any(marker in data for marker in (b'PRIVATE KEY-----', b'CERTIFICATE-----', b'PUBLIC KEY-----')):
        raise ValueError('key/certificate content in selected record')
    if len(data) >= 52 and data[:4] == b'\x7fELF' and data[4] in (1, 2) and data[5] in (1, 2):
        raise ValueError('executable payload')
    if len(data) >= 64 and data[:2] == b'MZ':
        at = int.from_bytes(data[60:64], 'little')
        if data[at:at + 4] == b'PE\0\0':
            raise ValueError('executable payload')
    if relative.lower().endswith('.json'):
        try:
            record = json.loads(data.decode('utf-8-sig'))
        except (UnicodeError, ValueError):
            return  # Raw byte records are not normalized or re-encoded.
        pending = [record]
        while pending:
            node = pending.pop()
            if isinstance(node, dict):
                if any(str(key).casefold() in DUMP_KEYS for key in node):
                    raise ValueError('environment/credential dump in selected JSON')
                pending.extend(node.values())
            elif isinstance(node, list):
                pending.extend(node)


def stage_file(root, entry, destination):
    descriptor = open_file(root, entry['path'])
    with os.fdopen(descriptor, 'rb') as source:
        before = os.fstat(source.fileno())
        if before.st_size != entry['size']:
            raise ValueError('unexpected source size: ' + entry['archive_path'])
        data = source.read()
        after = os.fstat(source.fileno())
    if (before.st_dev, before.st_ino, before.st_size, before.st_mtime_ns, before.st_ctime_ns) != (after.st_dev, after.st_ino, after.st_size, after.st_mtime_ns, after.st_ctime_ns):
        raise ValueError('selected file changed while reading')
    if len(data) != entry['size'] or hashlib.sha256(data).hexdigest() != entry['sha256']:
        raise ValueError('unexpected source digest: ' + entry['archive_path'])
    reject_content(data, entry['path'])
    destination.write_bytes(data)


def tar_member(archive, name, data=None, path=None, size=None):
    info = tarfile.TarInfo(name)
    info.size = len(data) if data is not None else size
    info.uid = info.gid = info.mtime = 0
    info.uname = info.gname = ''
    info.mode = 0o644
    if data is not None:
        archive.addfile(info, io.BytesIO(data))
    else:
        with path.open('rb') as stream:
            archive.addfile(info, stream)


def package(selection, output):
    output = Path(output).absolute()
    if '..' in output.parts:
        raise ValueError('output traversal component')
    safe_relative(output.name)
    parent = open_root(str(output.parent))
    os.close(parent)
    if os.path.lexists(output):
        raise FileExistsError('refusing to overwrite output')
    roots, entries = validate_selection(selection)
    public_files = [{key: entry[key] for key in ('archive_path', 'size', 'sha256', 'classification', 'kind')} for entry in entries]
    manifest = (json.dumps({'version': 1, 'files': public_files}, sort_keys=True, indent=2) + '\n').encode()
    sums = ''.join(entry['sha256'] + '  ' + entry['archive_path'] + '\n' for entry in entries)
    sums += hashlib.sha256(manifest).hexdigest() + '  MANIFEST.json\n'
    with tempfile.TemporaryDirectory(prefix='.acceptance-evidence-', dir=output.parent) as temporary:
        staging = Path(temporary)
        for index, entry in enumerate(entries):
            stage_file(roots[entry['root']], entry, staging / str(index))
        packed = staging / 'archive.tar.gz'
        with packed.open('xb') as stream:
            with gzip.GzipFile(filename='', mode='wb', fileobj=stream, mtime=0, compresslevel=9) as compressed:
                with tarfile.open(fileobj=compressed, mode='w', format=tarfile.PAX_FORMAT) as archive:
                    tar_member(archive, 'MANIFEST.json', data=manifest)
                    tar_member(archive, 'SHA256SUMS', data=sums.encode())
                    for index, entry in enumerate(entries):
                        tar_member(archive, entry['archive_path'], path=staging / str(index), size=entry['size'])
            stream.flush()
            os.fsync(stream.fileno())
        digest = hashlib.sha256(packed.read_bytes()).hexdigest()
        size = packed.stat().st_size
        # Same-filesystem link is atomic and fails if any output already exists.
        # Only the private TemporaryDirectory is removed on failure or success.
        os.link(packed, output, follow_symlinks=False)
    return {'files': len(entries), 'payload_bytes': sum(entry['size'] for entry in entries),
            'archive_bytes': size, 'archive_sha256': digest,
            'manifest_sha256': hashlib.sha256(manifest).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--selection', type=Path, required=True, help='explicit reviewed local roots/files with expected hashes; no discovery')
    parser.add_argument('--output', type=Path, required=True, help='new local tar.gz path; existing output is never replaced')
    args = parser.parse_args()
    try:
        selection_bytes = args.selection.read_bytes()
        result = package(json.loads(selection_bytes), args.output)
        result['selection_sha256'] = hashlib.sha256(selection_bytes).hexdigest()
    except (OSError, ValueError, TypeError, KeyError) as error:
        parser.exit(1, 'evidence packaging failed: ' + str(error) + '\n')
    print(json.dumps(result, sort_keys=True))


if __name__ == '__main__':
    main()
