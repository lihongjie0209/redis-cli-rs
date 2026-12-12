#!/usr/bin/env python3
"""Build the pinned upstream from an archive, never inside its checkout."""
import argparse
import hashlib
import json
import pathlib
import shutil
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--source', type=pathlib.Path, help='upstream checkout (default: historical source path in docs/reference.json)')
parser.add_argument('--tls', action='store_true', help='build separate BUILD_TLS=yes reference in .reference/tls-source')
parser.add_argument('--output', type=pathlib.Path, help='shared artifact directory (default: repository artifacts/reference)')
args = parser.parse_args()
ROOT = pathlib.Path(__file__).resolve().parents[1]
pin = json.loads((ROOT / 'docs/reference.json').read_text())
source = (args.source or pathlib.Path(pin['source'])).resolve()
sha = subprocess.check_output(['git', '-C', str(source), 'rev-parse', pin['commit']]).decode().strip()
work = ROOT / '.reference'
if args.tls:
    work = work / 'tls-source'
work.mkdir(parents=True, exist_ok=True)
archive = subprocess.Popen(['git', '-C', str(source), 'archive', sha], stdout=subprocess.PIPE)
subprocess.run(['tar', '-x', '-C', str(work)], stdin=archive.stdout, check=True)
archive.stdout.close()
if archive.wait():
    raise SystemExit('git archive failed')
# Override the Makefile's release_hdr shell evaluation: an archive has no
# .git and upstream's script otherwise discovers the enclosing worktree.
(work / 'src/release.h').write_text(
    '#define REDIS_GIT_SHA1 "' + sha[:8] + '"\n'
    '#define REDIS_GIT_DIRTY "0"\n'
    '#define REDIS_BUILD_ID "pinned-reference"\n'
    '#include "version.h"\n'
    '#define REDIS_BUILD_ID_RAW REDIS_VERSION REDIS_BUILD_ID REDIS_GIT_DIRTY REDIS_GIT_SHA1\n')
# Upstream make evaluates the shell expression even with a command-line
# variable override on this make version. Disable generation in this isolated
# copy only, after explicitly writing the pinned header above.
(work / 'src/mkreleasehdr.sh').write_text('#!/bin/sh\nexit 0\n')
(work / 'src/release.o').unlink(missing_ok=True)
flags = ['MALLOC=libc', 'BUILD_TLS=yes' if args.tls else 'BUILD_TLS=no', 'OPT=-O2', 'release_hdr=']
with (work / 'build.log').open('wb') as log:
    subprocess.run(['make', '-C', str(work / 'src'), '-j4', *flags, 'redis-cli', 'redis-server'], stdout=log, stderr=subprocess.STDOUT, check=True, timeout=600)
out = (args.output or ROOT / ('artifacts/reference-tls' if args.tls else 'artifacts/reference')).resolve()
out.mkdir(parents=True, exist_ok=True)
manifest = {'source': str(source), 'commit': sha, 'flags': flags, 'binaries': {}}
for name in ('redis-cli', 'redis-server'):
    shutil.copy2(work / 'src' / name, out / name)
    manifest['binaries'][name] = {'path': str(out / name), 'sha256': hashlib.sha256((out / name).read_bytes()).hexdigest()}
manifest['reported_version'] = subprocess.check_output([str(out / 'redis-cli'), '--version']).decode().strip()
assert sha[:8] in manifest['reported_version'], manifest['reported_version']
manifest['release_metadata'] = {'git_sha1': sha[:8], 'dirty': '0', 'build_id': 'pinned-reference'}
(out / 'build-manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
print(out)
