#!/usr/bin/env python3
"""Deadline bounded, byte-exact redis-cli differential runner (Python stdlib only)."""
import argparse
import hashlib
import shutil
import contextlib
import errno
import json
import os
import pathlib
import pty
import select
import socket
import subprocess
import tempfile
import threading
import time


def command(sock, args):
    sock.sendall(b'*%d\r\n' % len(args) + b''.join(b'$%d\r\n' % len(a) + a + b'\r\n' for a in args))


def request(stream):
    line = stream.readline()
    while line in (b'\r\n', b'\n'):
        line = stream.readline()
    if not line:
        return None
    if not line.startswith(b'*'):
        raise ValueError(repr(line))
    args = []
    for _ in range(int(line[1:])):
        size = int(stream.readline()[1:])
        args.append(stream.read(size))
        if stream.read(2) != b'\r\n':
            raise ValueError('invalid command framing')
    return args


class Fixture:
    def __init__(self, reply, auth_eof=False, close_after_reply=False, idle_timeout=1, hello_prefix=b''):
        self.hello_prefix = hello_prefix
        self.idle_timeout = idle_timeout
        self.auth_eof = auth_eof
        self.close_after_reply = close_after_reply
        self.reply = reply
        self.commands = []
        self.errors = []
        self.sock = socket.socket()
        self.sock.bind(('127.0.0.1', 0))
        self.port = self.sock.getsockname()[1]
        self.sock.listen()
        self.sock.settimeout(0.1)
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        while not self.stop.is_set():
            try:
                conn, _ = self.sock.accept()
            except socket.timeout:
                continue
            except OSError:
                return
            try:
                with conn:
                    conn.settimeout(self.idle_timeout)
                    stream = conn.makefile('rb')
                    while not self.stop.is_set():
                        args = request(stream)
                        if args is None:
                            break
                        self.commands.append([a.hex() for a in args])
                        verb = args[0].upper()
                        if verb == b'AUTH' and self.auth_eof:
                            conn.shutdown(socket.SHUT_WR)
                            stream.read()
                            break
                        if verb == b'HELLO':
                            conn.sendall(self.hello_prefix + b'%1\r\n$5\r\nproto\r\n:3\r\n')
                        elif verb in (b'AUTH', b'SELECT', b'CLIENT'):
                            conn.sendall(b'+OK\r\n')
                        else:
                            conn.sendall(self.reply(args) if callable(self.reply) else self.reply)
                            if self.close_after_reply:
                                conn.shutdown(socket.SHUT_WR)
                                stream.read()
                                break
            except (OSError, ValueError) as exc:
                if not self.stop.is_set():
                    self.errors.append(str(exc))

    def close(self):
        self.stop.set()
        self.sock.close()
        self.thread.join(2)
        if self.thread.is_alive():
            raise RuntimeError('fixture did not stop')


ENV = {k: v for k, v in os.environ.items() if not k.startswith('REDISCLI_') and k not in ('FAKETTY', 'FAKETTY_WITH_PROMPT')}
ENV.update(LC_ALL='C', TERM='dumb', REDISCLI_HISTFILE='/dev/null', REDISCLI_RCFILE='/dev/null')


def run(binary, args, data, timeout, terminal=False, extra_env=None, restore_signals=True):
    environment = dict(ENV)
    environment.update(extra_env or {})
    if not terminal:
        proc = subprocess.Popen([binary, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=environment, restore_signals=restore_signals)
        try:
            out, err = proc.communicate(data, timeout=timeout)
            return out, err, proc.returncode, False
        except subprocess.TimeoutExpired:
            proc.kill()
            out, err = proc.communicate()
            return out, err, proc.returncode, True
    # stdout alone is a PTY; stderr remains separately observable. Command mode
    # stdin is a pipe so binary data and EOF stay deterministic.
    master, slave = pty.openpty()
    proc = subprocess.Popen([binary, *args], stdin=subprocess.PIPE, stdout=slave, stderr=subprocess.PIPE, env=environment, restore_signals=restore_signals)
    os.close(slave)
    out = bytearray()
    errors = []
    reader = threading.Thread(target=lambda: errors.append(proc.stderr.read()), daemon=True)
    reader.start()
    proc.stdin.write(data)
    proc.stdin.close()
    deadline = time.monotonic() + timeout
    expired = False
    try:
        while True:
            if time.monotonic() >= deadline:
                expired = True
                proc.kill()
                break
            if select.select([master], [], [], 0.05)[0]:
                try:
                    chunk = os.read(master, 65536)
                except OSError as exc:
                    if exc.errno == errno.EIO:
                        break
                    raise
                if not chunk:
                    break
                out.extend(chunk)
        proc.wait(timeout=1)
        reader.join(1)
        return bytes(out), b''.join(errors), proc.returncode, expired
    finally:
        os.close(master)
        if proc.poll() is None:
            proc.kill()
            proc.wait()


@contextlib.contextmanager
def redis_server(binary):
    with tempfile.TemporaryDirectory(prefix='rcli-diff-') as directory:
        path = str(pathlib.Path(directory) / 'redis.sock')
        with open(pathlib.Path(directory) / 'server.log', 'wb') as log:
            proc = subprocess.Popen([binary, '--port', '0', '--unixsocket', path, '--save', '', '--appendonly', 'no', '--dir', directory], stdout=log, stderr=subprocess.STDOUT)
            try:
                deadline = time.monotonic() + 5
                while True:
                    try:
                        with socket.socket(socket.AF_UNIX) as conn:
                            conn.connect(path)
                            command(conn, [b'PING'])
                            if conn.recv(1024) == b'+PONG\r\n':
                                break
                    except OSError:
                        pass
                    if proc.poll() is not None or time.monotonic() >= deadline:
                        raise RuntimeError('owned Redis failed readiness')
                    time.sleep(0.02)
                yield path
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()


REPLIES = {
    'simple': b'+OK\r\n', 'error': b'-ERR deliberate\r\n', 'integer': b':-42\r\n',
    'binary': b'$7\r\na\x00\xff\t\n"\\\r\n', 'empty': b'$0\r\n\r\n',
    'nil': b'$-1\r\n', 'empty-array': b'*0\r\n',
    'nested': b'*3\r\n:1\r\n*2\r\n+two\r\n$-1\r\n$0\r\n\r\n',
    'map': b'%2\r\n+k\r\n:1\r\n+n\r\n_\r\n', 'set': b'~2\r\n+a\r\n+b\r\n',
    'double': b',1.25\r\n', 'true': b'#t\r\n', 'false': b'#f\r\n',
    'bignum': b'(123456789012345678901234567890\r\n',
    'verbatim': b'=9\r\ntxt:hello\r\n', 'resp3-nil': b'_\r\n',
    'push': b'>2\r\n+notice\r\n+value\r\n+OK\r\n',
}
MODES = {'default': [], 'raw': ['--raw'], 'standard': ['--no-raw'], 'csv': ['--csv'], 'json': ['--json'], 'quoted-json': ['--quoted-json'], 'delimiters': ['--raw', '-d', '|', '-D', '!']}


def healthy_fixture(outputs, expected_status=0):
    return all(item[0][2] == expected_status and not item[0][3] for item in outputs)


def known_bignum_failure(outputs):
    return all(item[0] == (b'', b'Unknown reply type: 13\n', 1, False) for item in outputs)



def persist_observation(directory, label, output, transcript, fixture_errors):
    for channel, value in zip(('stdout', 'stderr'), output[:2]):
        (directory / (label + '.' + channel)).write_bytes(value)
    (directory / (label + '.json')).write_text(json.dumps({'status': output[2], 'timeout': output[3], 'commands_or_state': transcript, 'fixture_errors': fixture_errors}, indent=2))


def freeze_inputs(opts, root):
    """Repoint every executable to one opened-inode snapshot for this run."""
    root = pathlib.Path(root).resolve()
    root.mkdir(parents=True, exist_ok=True)
    directory = pathlib.Path(tempfile.mkdtemp(prefix='inputs-', dir=root))
    manifest = {}
    for role in ('reference', 'candidate', 'server'):
        original = getattr(opts, role)
        source = pathlib.Path(original)
        if not source.is_file():
            found = shutil.which(original)
            if found is None:
                raise FileNotFoundError(original)
            source = pathlib.Path(found)
        with source.open('rb') as stream:
            data = stream.read()
            permissions = os.fstat(stream.fileno()).st_mode & 0o777
        snapshot = directory / role
        snapshot.write_bytes(data)
        snapshot.chmod(permissions)
        setattr(opts, role, str(snapshot))
        manifest[role] = {'source': str(source.resolve()), 'snapshot': str(snapshot), 'sha256': hashlib.sha256(data).hexdigest()}
    (root / 'inputs.json').write_text(json.dumps(manifest, indent=2) + '\n')
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('reference', 'candidate', 'server'):
        parser.add_argument('--' + name, required=True)
    parser.add_argument('--artifacts', default='artifacts/differential')
    parser.add_argument('--timeout', type=float, default=3)
    parser.add_argument('--pty', action='store_true', help='command-mode stdout attached to PTY, separate stderr')
    parser.add_argument('--filter', default='')
    opts = parser.parse_args()
    root = pathlib.Path(opts.artifacts)
    root.mkdir(parents=True, exist_ok=True)
    freeze_inputs(opts, root)
    results = []

    def compare(name, args, data=b'', reply=None, real=False, password=None, expected=None, contains=None, expected_status=0, extra_env=None, exact=None, hello_prefix=b''):
        if opts.filter not in name:
            return
        directory = root / name
        directory.mkdir(exist_ok=True)
        outputs = []
        fixture_failures = []
        for label, binary in [('reference', opts.reference), ('candidate', opts.candidate)]:
            transcript = []
            fixture_errors = []
            if reply is not None:
                fixture = Fixture(reply, hello_prefix=hello_prefix)
                try:
                    output = run(binary, ['-h', '127.0.0.1', '-p', str(fixture.port), *args], data, opts.timeout, opts.pty, extra_env)
                finally:
                    fixture.close()
                transcript = fixture.commands
                fixture_errors = fixture.errors
            elif real:
                with redis_server(opts.server) as path:
                    if password is not None:
                        with socket.socket(socket.AF_UNIX) as setup:
                            setup.settimeout(opts.timeout)
                            setup.connect(path)
                            command(setup, [b'CONFIG', b'SET', b'requirepass', password])
                            assert setup.recv(1024) == b'+OK\r\n'
                    output = run(binary, ['-s', path, *args], data, opts.timeout, opts.pty, extra_env)
                    # Canonical state check: sorted keys and DUMP values, excludes
                    # server IDs, timestamps, scan order, and unrelated server state.
                    with socket.socket(socket.AF_UNIX) as conn:
                        conn.settimeout(opts.timeout)
                        conn.connect(path)
                        if password is not None:
                            command(conn, [b'AUTH', password])
                            assert conn.recv(1024) == b'+OK\r\n'
                        command(conn, [b'EVAL', b"local r={} local k=redis.call('keys','*') table.sort(k) for _,v in ipairs(k) do table.insert(r,v) table.insert(r,redis.call('dump',v)) end return r", b'0'])
                        transcript = read_resp(conn.makefile('rb'))
            else:
                output = run(binary, args, data, opts.timeout, opts.pty, extra_env)
            persist_observation(directory, label, output, transcript, fixture_errors)
            fixture_failures.extend(fixture_errors)
            outputs.append((output, transcript))
        healthy = not fixture_failures and (reply is None or healthy_fixture(outputs, expected_status))
        if reply is not None and expected_status == 1:
            healthy = healthy and known_bignum_failure(outputs)
        passed = healthy and outputs[0] == outputs[1] and not outputs[0][0][3] and not outputs[1][0][3]
        assertions = all((expected is None or item[0][0] == expected) and (contains is None or contains in item[0][0] + item[0][1]) for item in outputs)
        if exact is not None:
            assertions = assertions and all(item[0] == (*exact, False) for item in outputs)
        passed = passed and assertions
        results.append({'case': name, 'passed': passed, 'upstream_assertions': assertions, 'healthy_fixture': healthy})
        print(('PASS ' if passed else 'FAIL ') + name, flush=True)

    for reply_name, reply in REPLIES.items():
        for mode, args in MODES.items():
            compare('fixture-' + reply_name + '-' + mode, [*args, 'TEST'], reply=reply, expected_status=1 if reply_name == 'bignum' else 0, contains=b'Unknown reply type: 13' if reply_name == 'bignum' else None)
    compare('fixture-invalidation-faketty', ['GET', 'k'], reply=b'>2\r\n$10\r\ninvalidate\r\n*1\r\n$1\r\nk\r\n$1\r\nv\r\n', extra_env={'FAKETTY': '1'}, exact=(b'-> invalidate: \'k\'\n"v"\n', b'', 0))
    compare('fixture-initial-hello-push', ['-3', '--show-pushes', 'yes', 'PING'], reply=b'+PONG\r\n', hello_prefix=b'>2\r\n$3\r\nfoo\r\n:1\r\n', extra_env={'FAKETTY': '1'}, exact=(b'PONG\n', b'', 0))
    compare('fixture-info-push-faketty', ['INFO'], reply=b'>2\r\n$3\r\nfoo\r\n:1\r\n$3\r\nabc\r\n', extra_env={'FAKETTY': '1'}, exact=(b'1) "foo"\n2) (integer) 1\nabc', b'', 0))
    for name, args in [('help', ['--help']), ('version', ['--version']), ('unknown', ['--definitely-unknown']), ('missing-port', ['-p']), ('missing-tag', ['-X', 'tag', 'PING']), ('invalid-quoted', ['--quoted-input', 'ECHO', '"bad'])]:
        compare('args-' + name, args)
    for name, args, data in [
        ('ping', ['PING'], b''), ('stdin-binary', ['-x', 'SET', 'key'], b'\x00\xff\n'),
        ('stdin-tag', ['-X', 'tag', 'SET', 'key', 'tag'], b'foo\n'),
        ('quoted-input', ['--quoted-input', 'SET', '"\\x41\\x41"', 'quoted-val'], b''),
        ('repeat', ['-r', '3', 'INCR', 'counter'], b''),
        ('repl-repeat-overflow', [], b'9223372036854775808 PING\n'),
        ('repl-repeat-empty', [], b'"" PING\n'),
        ('repl-repeat-whitespace', [], b'" 2" PING\n'),
        ('repl-repeat-prefix', [], b'3 INCR counter\nGET counter\nquit\n'),
        ('stdin-tag-nul', ['--quoted-input', '-X', 'tag', 'SET', 'key', '"tag\\x00suffix"'], b'replaced'),
        ('repl-quotes', [], b'SET key " bar "\nGET key\nquit\n'),
        ('repl-invalid', [], b'get ""key\nget "key"x\nquit\n'),
        ('repl-adjacent', [], b'set key"" bar\nget key\nquit\n'),
    ]:
        compare('real-' + name, args, data, real=True)
    # Upstream redis-cli.tcl:1539-1615. Retain original PONG/NOAUTH
    # assertions and add exact bytes/status/state differential verification.
    secret = b'uri-no-username-pass'
    for name, prefix, uri, protected in [
        ('nul-password', [], ':uri-no-username-pass%00suffix', True),
        ('empty-user', [], ':uri-no-username-pass', True),
        ('explicit-user', [], 'default:uri-no-username-pass', True),
        ('override-auth', ['-a', 'wrong-pass'], 'default:uri-no-username-pass', True),
        ('override-user', ['--user', 'wronguser'], 'default:uri-no-username-pass', True),
        ('clear-user', ['--user', 'wronguser'], ':uri-no-username-pass', True),
        ('clear-auth', ['-a', secret.decode()], '', True),
        ('empty-info', [], '', False),
        ('empty-password', [], 'default:', False),
    ]:
        compare('real-uri-' + name, ['--no-auth-warning', *prefix, '-u', 'redis://' + uri + '@127.0.0.1:6379', 'PING'], real=True, password=secret if protected else None, expected=None if name == 'clear-auth' else b'PONG\n', contains=b'NOAUTH' if name == 'clear-auth' else None)
    (root / 'summary.json').write_text(json.dumps(results, indent=2) + '\n')
    print(f'{sum(r["passed"] for r in results)}/{len(results)} passed; partial suite only')
    return int(any(not r['passed'] for r in results))


def read_resp(stream):
    line = stream.readline()
    if line[:1] == b'*':
        return [read_resp(stream) for _ in range(int(line[1:]))]
    if line[:1] == b'$':
        size = int(line[1:])
        if size == -1:
            return None
        value = stream.read(size)
        if stream.read(2) != b'\r\n':
            raise ValueError('bad server state framing')
        return value.hex()
    raise ValueError(repr(line))


if __name__ == '__main__':
    raise SystemExit(main())
