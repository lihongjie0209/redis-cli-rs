#!/usr/bin/env python3
"""Real Redis Lua debugger byte/state differential (finite piped commands).

Provenance pinned redis-cli.c evalMode, cliSplitArgs, cliFormatReplyRaw/LDB and
repl; scripting.tcl debug parser cases inform commands only. No server-engine
suite is claimed migrated. Child SIGPIPE is explicitly inherited ignored to
control an upstream post-debug help-probe race; default-signal parity is separate. TERM controls are compared separately without ANSI
stripping. Each side has a private Redis process group and database.
"""
import argparse
import contextlib
import hashlib
import importlib.util
import json
import os
import pathlib
import signal
import resource
import socket
import subprocess
import tempfile
import time

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)

SCRIPT = b"local value = 7\nredis.call('INCR', 'ldb:counter')\nredis.call('SET', 'ldb:value', ARGV[1])\nreturn value + 1\n"
COMMANDS = {
    'continue': b'continue\nquit\n',
    'list-print-eval-help': b'list\nstep\nprint value\neval return value + 2\nhelp\ncontinue\nquit\n',
    'eval-verbatim': b"eval return 'space value'\ncontinue\nquit\n",
    'list-all-locals': b'step\nprint\nlist 1 4\ncontinue\nquit\n',
    'eval-alias': b'e return {1,2,3}\nc\nquit\n',
    'abort-before-write': b'abort\nquit\n',
    'abort-after-write': b'step\nstep\nstep\nabort\nquit\n',
    'restart': b'continue\nrestart\ncontinue\nquit\n',
    'quit-active': b'quit\n',
    'eof-active': b'',
}


@contextlib.contextmanager
def server(binary, log_path):
    with tempfile.TemporaryDirectory(prefix='rcli-ldb-') as directory:
        path = str(pathlib.Path(directory) / 'socket')
        with log_path.open('wb') as log:
            proc = subprocess.Popen([binary, '--port', '0', '--unixsocket', path, '--save', '', '--appendonly', 'no', '--dir', directory], stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            try:
                deadline = time.monotonic() + 5
                while True:
                    try:
                        with socket.socket(socket.AF_UNIX) as conn:
                            conn.settimeout(1)
                            conn.connect(path)
                            diff.command(conn, [b'PING'])
                            if conn.recv(1024) == b'+PONG\r\n':
                                break
                    except OSError:
                        pass
                    if proc.poll() is not None or time.monotonic() > deadline:
                        raise RuntimeError('owned debugger Redis failed readiness')
                    time.sleep(0.01)
                yield path
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    pass
                try:
                    os.killpg(proc.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                proc.wait(timeout=3)


def state(path, timeout):
    with socket.socket(socket.AF_UNIX) as conn:
        conn.settimeout(timeout)
        conn.connect(path)
        diff.command(conn, [b'MGET', b'ldb:counter', b'ldb:value'])
        return diff.read_resp(conn.makefile('rb'))


def known_restart_failure(result):
    out, err, status, expired = result
    return (status == -signal.SIGABRT and not expired
            and err in (b'free(): invalid pointer\n', b'free(): double free detected in tcache 2\n')
            and out.startswith(b'Lua debugging session started, please use:\n')
            and out.endswith(b'\n(integer) 8\n')
            and out.count(b'Lua debugging session started, please use:') == 1)


def expected_state(mode, name):
    if mode == '--ldb' or name == 'abort-before-write':
        return [None, None]
    # A sync debugger disconnect resumes the script. Restart reaches the pinned
    # client's allocator abort after the first completed run, before run two.
    return ['31', '73616d706c65']


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('reference', 'candidate', 'server'):
        parser.add_argument('--' + name, type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('artifacts/ldb-regressions'))
    parser.add_argument('--timeout', type=float, default=5)
    parser.add_argument('--filter', default='')
    parser.add_argument('--category', choices=['all', 'healthy', 'restart'], default='all', help='explicit category; restart is semantic-only because upstream allocator diagnostics vary')
    args = parser.parse_args()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    root = args.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    script = root / 'script.lua'
    script.write_bytes(SCRIPT)
    binaries = {}
    for role in ('reference', 'candidate', 'server'):
        source = getattr(args, role)
        with source.open('rb') as stream:
            data = stream.read()
        snapshot = root / (role + '.binary')
        snapshot.write_bytes(data)
        snapshot.chmod(0o755)
        binaries[role] = {'path': str(source.resolve()), 'snapshot': str(snapshot), 'sha256': hashlib.sha256(data).hexdigest()}
    results = []
    for mode in ('--ldb', '--ldb-sync-mode'):
        for term in ('dumb', 'xterm'):
            for name, commands in COMMANDS.items():
                case = mode[2:] + '-' + term + '-' + name
                if (args.category == 'healthy' and name == 'restart') or (args.category == 'restart' and name != 'restart'):
                    continue
                if args.filter not in case:
                    continue
                directory = root / case
                directory.mkdir(exist_ok=True)
                (directory / 'stdin').write_bytes(commands)
                outputs = []
                states = []
                errors = []
                for role in ('reference', 'candidate'):
                    with server(binaries['server']['snapshot'], directory / (role + '.server.log')) as path:
                        output = diff.run(binaries[role]['snapshot'], ['-s', path, mode, '--eval', str(script), ',', 'sample'], commands, args.timeout, extra_env={'TERM': term}, restore_signals=False)
                        try:
                            observed = state(path, args.timeout)
                            error = None
                        except (OSError, ValueError) as exc:
                            observed = None
                            error = str(exc)
                    outputs.append(output)
                    states.append(observed)
                    errors.append(error)
                    (directory / (role + '.stdout')).write_bytes(output[0])
                    (directory / (role + '.stderr')).write_bytes(output[1])
                    (directory / (role + '.json')).write_text(json.dumps({'status': output[2], 'timeout': output[3], 'state_hex': observed, 'state_read_error': error, 'sigpipe_fixture': 'inherited ignored, restore_signals=False'}, indent=2))
                known_failure = name == 'restart'
                healthy = all(known_restart_failure(out) if known_failure else out[2] == 0 and not out[3] for out in outputs) and errors == [None, None]
                byte_equal = outputs[0] == outputs[1]
                passed = healthy and (known_failure or byte_equal) and states[0] == states[1]
                expected = expected_state(mode, name)
                passed = passed and states == [expected, expected]
                results.append({'case': case, 'passed': passed, 'known_upstream_failure': known_failure, 'comparison_kind': 'semantic-known-failure' if known_failure else 'exact-bytes-status-state', 'byte_equal': byte_equal})
                print((('SEMANTIC-PASS ' if known_failure else 'PASS ') if passed else 'FAIL ') + case, flush=True)
    (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results, 'selected_category': args.category, 'signal_fixture': 'SIGPIPE inherited ignored in both clients; default-signal race not accepted'}, indent=2) + '\n')
    return int(any(not case['passed'] for case in results))


if __name__ == '__main__':
    raise SystemExit(main())
