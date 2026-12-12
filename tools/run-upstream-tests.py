#!/usr/bin/env python3
"""Run original pinned Tcl CLI assertions in a disposable archive overlay.

Neither the source checkout nor .reference nor supplied binaries are modified.
The entire overlay and logs remain under --artifacts for inspection.
"""
import argparse
import hashlib
import json
import os
import pathlib
import shutil
import signal
import subprocess
import time


def main():
    root = pathlib.Path(__file__).resolve().parents[1]
    pin = json.loads((root / 'docs/reference.json').read_text())
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=pathlib.Path, default=pathlib.Path(pin['source']), help='upstream checkout (default: historical source path in docs/reference.json)')
    parser.add_argument('--candidate', required=True, type=pathlib.Path)
    parser.add_argument('--server', required=True, type=pathlib.Path)
    parser.add_argument('--suite', choices=['cli', 'cluster'], default='cli')
    parser.add_argument('--single', help='original Tcl suite path; defaults to integration/redis-cli')
    parser.add_argument('--tls', action='store_true', help='run original --tls mode; requires existing Tcl tls and OpenSSL, generates overlay-only test certificates')
    parser.add_argument('--tls-assets', type=pathlib.Path, help='copy previously generated upstream TLS fixture assets into disposable overlay')
    parser.add_argument('--only', action='append', default=[], help='unchanged upstream test name/regexp selector; repeatable, partial validation')
    parser.add_argument('--timeout', type=float, default=180)
    parser.add_argument('--baseport', type=int, default=22111)
    parser.add_argument('--artifacts', type=pathlib.Path, default=root / 'artifacts/upstream')
    args = parser.parse_args()
    source = args.source.resolve()
    if not valid_baseport(args.baseport):
        parser.error('--baseport must be1024..55535 so Redis +10000 bus probes fit TCP ports')
    if args.timeout <= 0:
        parser.error('--timeout must be positive')
    for binary in (args.candidate, args.server):
        if not binary.is_file() or not os.access(binary, os.X_OK):
            parser.error('executable missing: ' + str(binary))
    tcl = next((shutil.which(name) for name in ('tclsh9.0', 'tclsh8.7', 'tclsh8.6', 'tclsh8.5') if shutil.which(name)), None)
    if tcl is None:
        parser.error('Tcl 8.5 or later required; no packages installed automatically')
    source_commit = subprocess.check_output(['git', '-C', str(source), 'rev-parse', pin['commit']]).decode().strip()
    args.artifacts.mkdir(parents=True, exist_ok=True)
    directory = pathlib.Path(tempfile_mkdir(args.artifacts.resolve()))
    # Upstream creates AF_UNIX sockets below cwd; Linux caps paths at 108
    # bytes. Keep the actual overlay short even with long artifact paths.
    overlay = create_overlay()
    (directory / 'source').symlink_to(overlay, target_is_directory=True)
    archive = subprocess.Popen(['git', '-C', str(source), 'archive', source_commit], stdout=subprocess.PIPE)
    subprocess.run(['tar', '-x', '-C', str(overlay)], stdin=archive.stdout, check=True, timeout=30)
    archive.stdout.close()
    if archive.wait(timeout=5):
        raise RuntimeError('archive failed')
    tls_version = None
    if args.tls:
        probe = subprocess.run([tcl], input=b'if {[catch {package require tls 1.6} result]} {puts stderr $result; exit 1}; puts $result\n', stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=5)
        if probe.returncode:
            raise RuntimeError('Tcl TLS prerequisite unavailable: ' + probe.stderr.decode(errors='replace'))
        tls_version = probe.stdout.decode().strip()
        if args.tls_assets:
            stage_tls_assets(args.tls_assets, overlay / 'tests/tls')
        else:
            run_preparation(['bash', 'utils/gen-test-certs.sh'], overlay, directory / 'certificate-generation.log', 60)
    identities = {}
    for name, binary in [('redis-cli', args.candidate), ('redis-server', args.server)]:
        binary = binary.resolve()
        target = overlay / 'src' / name
        if target.exists():
            raise RuntimeError('archive unexpectedly contains binary ' + str(target))
        snapshot, digest = snapshot_binary(binary, directory / 'binaries', name)
        target.symlink_to(snapshot)
        identities[name] = {'path': str(binary), 'snapshot': str(snapshot), 'sha256': digest}
    single = args.single or ('unit/cluster/cli' if args.suite == 'cluster' else 'integration/redis-cli')
    cmd = [tcl, 'tests/test_helper.tcl', '--single', single, '--clients', '1', '--dont-clean', '--timeout', str(max(1, int(args.timeout))), '--baseport', str(args.baseport)]
    cmd.extend(only_arguments(args.only))
    if args.tls:
        cmd.append('--tls')
    env = {k: v for k, v in os.environ.items() if not k.startswith('REDISCLI_') and k not in ('FAKETTY', 'FAKETTY_WITH_PROMPT')}
    env.update(LC_ALL='C', TERM='dumb')
    manifest = {'source_checkout': str(source), 'source_commit': source_commit, 'suite': single, 'command': cmd, 'cwd': str(overlay), 'binaries': identities, 'timeout_seconds': args.timeout, 'status': 'running', 'assertions_modified': False, 'server_logs_retained': True, 'only': args.only, 'partial_selection': bool(args.only), 'tls': args.tls, 'tcl_tls_version': tls_version, 'tls_assets_source': str(args.tls_assets.resolve()) if args.tls_assets else None}
    report = directory / 'result.json'
    report.write_text(json.dumps(manifest, indent=2) + '\n')
    started = time.monotonic()
    timed_out = False
    with (directory / 'stdout.log').open('wb') as stdout, (directory / 'stderr.log').open('wb') as stderr:
        proc = subprocess.Popen(cmd, cwd=overlay, stdout=stdout, stderr=stderr, env=env, start_new_session=True)
        try:
            status = proc.wait(timeout=args.timeout)
        except subprocess.TimeoutExpired:
            timed_out = True
            os.killpg(proc.pid, signal.SIGTERM)
            try:
                status = proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)
                status = proc.wait(timeout=3)
        finally:
            # Only our new process group: Tcl can leave owned server children.
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
    log_text = (directory / 'stdout.log').read_text(errors='replace')
    blockers = []
    for path in overlay.glob('tests/tmp/**/stdout'):
        if b'unix socket path too long' in path.read_bytes():
            blockers.append('AF_UNIX path exceeds platform limit: ' + str(path))
    manifest.update(status=status, timed_out=timed_out, elapsed_seconds=time.monotonic() - started, harness_blockers=blockers, **log_counts(log_text))
    report.write_text(json.dumps(manifest, indent=2) + '\n')
    print(report)
    return 124 if timed_out else status


def valid_baseport(port):
    # Pinned find_available_port always probes both port and port+10000,
    # including the Tcl controller's32-port range before any Redis starts.
    return 1024 <= port <= 65535 - 10000


def stage_tls_assets(source, target):
    shutil.copytree(source, target, dirs_exist_ok=True)


def run_preparation(command, cwd, log_path, timeout):
    with log_path.open('wb') as log:
        proc = subprocess.Popen(command, cwd=cwd, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            status = proc.wait(timeout=timeout)
            if status:
                raise subprocess.CalledProcessError(status, command)
        finally:
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            proc.wait(timeout=3)


def snapshot_binary(source, directory, name):
    directory.mkdir(parents=True, exist_ok=True)
    target = directory / name
    # Read one opened inode; cargo replaces its output path during rebuild.
    # Snapshot bytes and manifest hash therefore always describe the same file.
    with source.open('rb') as stream:
        data = stream.read()
        mode = os.fstat(stream.fileno()).st_mode & 0o777
    target.write_bytes(data)
    target.chmod(mode)
    return target.resolve(), hashlib.sha256(data).hexdigest()


def log_counts(text):
    return {name: sum(line.startswith(marker) for line in text.splitlines()) for name, marker in [('original_ok_count', '[ok]:'), ('original_error_count', '[err]:'), ('original_exception_count', '[exception]:'), ('original_skip_count', '[skip]:')]}


def only_arguments(selectors):
    return [argument for selector in selectors for argument in ('--only', selector)]


def create_overlay():
    import tempfile
    overlay = pathlib.Path(tempfile.mkdtemp(prefix='rcli-up-', dir='/tmp'))
    # Upstream server dirs use tests/tmp/server.<pid>.<sequence>/socket.
    budget = overlay / 'tests/tmp/server.9999999999.999999/socket'
    if len(os.fsencode(budget)) >= 108:
        raise RuntimeError('overlay exceeds Linux AF_UNIX path budget')
    return overlay


def tempfile_mkdir(parent):
    import tempfile
    return tempfile.mkdtemp(prefix='run-', dir=parent)


if __name__ == '__main__':
    raise SystemExit(main())
