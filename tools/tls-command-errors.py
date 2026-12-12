#!/usr/bin/env python3
"""Tests-only ordinary TLS command/error cleanup audit, pinned redis-cli.

Existing encrypted stream63 defaults/expectations remain untouched. Raw CLI
streams/status/decrypted commands compare exactly; observed TLS close semantics
are recorded independently from encrypted randomness and monotonic timing.
Only normal replies, well-formed Error replies, and defined I/O EOFs are used.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import resource
import shutil
import subprocess
import tempfile

spec = importlib.util.spec_from_file_location('owned_tls_stream', pathlib.Path(__file__).with_name('tls-stream-regressions.py'))
stream = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stream)
ERROR = b'ERR deliberate'
BYTE_ERROR = b'ERR \xff\x00hidden'
SETUP_ERROR = b'ERR setup-denied \xff\x00hidden'


def cases():
    values = []
    for exit_on_error in (False, True):
        values.append(dict(name='success-' + ('with-e' if exit_on_error else 'without-e'),
                           kind='reply', reply=b'+PONG\r\n', error=None, standard=False, exit_on_error=exit_on_error))
        for payload, label in ((ERROR, 'ascii'), (BYTE_ERROR, 'ff-nul')):
            for standard in (False, True):
                values.append(dict(name='error-' + label + '-' + ('standard' if standard else 'raw') + '-' +
                                   ('with-e' if exit_on_error else 'without-e'), kind='reply', error=payload,
                                   reply=b'-' + payload + b'\r\n', standard=standard, exit_on_error=exit_on_error))
        for closure in ('close-notify', 'abrupt-eof'):
            values.append(dict(name='read-' + closure + '-' + ('with-e' if exit_on_error else 'without-e'),
                               kind='read-eof', closure=closure, standard=False, exit_on_error=exit_on_error))
    for setup in ('auth', 'hello-explicit', 'client-name'):
        for caller in ('ordinary', 'scan'):
            values.append(dict(name='setup-' + setup + '-' + caller, kind='setup', setup=setup,
                               caller=caller, standard=False, exit_on_error=False))
    for case in values:
        case.setdefault('closure', 'peer')
    return values


def setup(case):
    return {
        'auth': (['--no-auth-warning', '-a', 'fixture-secret'], [b'AUTH', b'fixture-secret'], b'AUTH failed: '),
        'hello-explicit': (['-3'], [b'HELLO', b'3'], b'HELLO 3 failed: '),
        'client-name': (['--name', 'fixture'], [b'CLIENT', b'SETNAME', b'fixture'], b'CLIENT SETNAME failed: '),
    }[case['setup']]


class CommandFixture(stream.Transfer):
    def serve(self):
        try:
            while not self.stop.is_set():
                try:
                    raw, _ = self.listener.accept()
                    break
                except stream.socket.timeout:
                    continue
            else:
                return
            raw.settimeout(self.timeout)
            conn = self.context.wrap_socket(raw, server_side=True, suppress_ragged_eofs=False)
            self.connection = conn
            self.event('TLS-handshake-complete', protocol=conn.version(), cipher=conn.cipher())
            with conn, conn.makefile('rb', buffering=0) as incoming:
                if self.case['kind'] == 'setup':
                    command = stream.read_command(incoming)
                    self.wire.append(command)
                    if command != stream.record(setup(self.case)[1]):
                        raise ValueError('unexpected setup command: ' + repr(command))
                    self.event('complete-setup-command')
                    conn.sendall(b'-' + SETUP_ERROR + b'\r\n')
                    if self.case['caller'] == 'scan':
                        self.observe_close(conn)
                        return
                command = stream.read_command(incoming)
                self.wire.append(command)
                if command != stream.record([b'PING']):
                    raise ValueError('unexpected ordinary command: ' + repr(command))
                self.event('full-inband-command')
                if self.case['kind'] != 'read-eof':
                    conn.sendall(self.case.get('reply', b'+PONG\r\n'))
                    self.event('inband-reply-sent')
                self.observe_close(conn)
        except (OSError, ValueError) as error:
            if not self.stop.is_set():
                self.errors.append(repr(error))
        finally:
            self.listener.close()


def expected(case):
    prefix = b''
    wire = []
    if case['kind'] == 'setup':
        _, command, diagnostic = setup(case)
        wire.append(stream.record(command))
        prefix = diagnostic + SETUP_ERROR.split(b'\x00', 1)[0] + b'\n'
        if case['caller'] == 'scan':
            return b'', prefix, 1, wire, 'transport-eof-without-close-notify'
    wire.append(stream.record([b'PING']))
    if case['kind'] == 'read-eof':
        return b'', b'Error: Server closed the connection\n', 1, wire, ('transport-eof-without-close-notify' if case['closure'] == 'close-notify' else 'TLS-alert')
    error = case.get('error')
    if error is None:
        return b'PONG\n', prefix, 0, wire, 'close-notify'
    short = error.split(b'\x00', 1)[0]
    if case['exit_on_error']:
        return b'', short + b'\n', 1, wire, 'transport-eof-without-close-notify'
    output = b'(error) ' + short + b'\n' if case['standard'] else error + b'\n\n'
    return output, b'', 0, wire, 'close-notify'


def run(binary, case, assets, timeout):
    fixture = CommandFixture(case, assets, timeout)
    argv = ['redis-cli', '--tls', '--cacert', str(assets / 'ca.crt'), '-h', '127.0.0.1', '-p', str(fixture.port)]
    if case['kind'] == 'setup':
        argv += setup(case)[0]
    if case['standard']:
        argv += ['--no-raw']
    if case['exit_on_error']:
        argv += ['-e']
    argv += ['--scan'] if case.get('caller') == 'scan' else ['PING']
    env = {key: value for key, value in os.environ.items()
           if not key.startswith('REDISCLI_') and key not in ('FAKETTY', 'FAKETTY_WITH_PROMPT', 'RUST_BACKTRACE')}
    env.update(LC_ALL='C', TERM='dumb', RUST_BACKTRACE='0')
    process = None
    expired = False
    try:
        process = subprocess.Popen(argv, executable=str(binary), stdin=subprocess.DEVNULL,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, restore_signals=True)
        try:
            out, err = process.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            expired = True
            process.kill()
            out, err = process.communicate(timeout=2)
    finally:
        if process and process.poll() is None:
            process.kill()
            process.communicate(timeout=2)
        fixture.close()
    expected_out, expected_err, status, wire, peer_kind = expected(case)
    app_valid = (out, err, process.returncode, fixture.wire) == (expected_out, expected_err, status, wire)
    peer = fixture.peer_close or {}
    source_close_valid = peer.get('kind') == peer_kind
    if case['closure'] == 'abrupt-eof':
        source_close_valid = source_close_valid and peer.get('reason') == 'TLSV1_ALERT_DECODE_ERROR'
    return dict(stdout=out, stderr=err, status=process.returncode, timeout=expired,
                wire=fixture.wire, peer_close=fixture.peer_close, events=fixture.events,
                fixture_errors=fixture.errors, application_expectation_valid=app_valid and not expired and not fixture.errors,
                source_peer_expectation_valid=source_close_valid,
                unexpected_signal=-process.returncode if process.returncode < 0 else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('reference', 'candidate', 'artifacts'):
        parser.add_argument('--' + key, type=pathlib.Path, required=True)
    parser.add_argument('--cert-assets', type=pathlib.Path, default=stream.DEFAULT_ASSETS)
    parser.add_argument('--timeout', type=float, default=5)
    parser.add_argument('--only', default='')
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error('timeout must be positive')
    args.artifacts.mkdir(parents=True, exist_ok=True)
    root = pathlib.Path(tempfile.mkdtemp(prefix='run-', dir=args.artifacts.resolve()))
    assets = root / 'certs'
    assets.mkdir()
    for name in ('ca.crt', 'server.crt', 'server.key'):
        shutil.copyfile(args.cert_assets / name, assets / name)
    binaries = {}
    for role in ('reference', 'candidate'):
        original = getattr(args, role).resolve()
        snapshot = root / (role + '.binary')
        shutil.copyfile(original, snapshot)
        snapshot.chmod(0o755)
        binaries[role] = dict(original=str(original), snapshot=str(snapshot), sha256=hashlib.sha256(snapshot.read_bytes()).hexdigest())
    resource.setrlimit(resource.RLIMIT_CORE, (0, resource.getrlimit(resource.RLIMIT_CORE)[1]))
    rows = []
    for case in cases():
        if not case['name'].startswith(args.only):
            continue
        directory = root / case['name']
        directory.mkdir()
        observations = {}
        for role in ('reference', 'candidate'):
            value = run(binaries[role]['snapshot'], case, assets, args.timeout)
            observations[role] = value
            for channel in ('stdout', 'stderr'):
                (directory / (role + '.' + channel)).write_bytes(value[channel])
            (directory / (role + '.json')).write_text(json.dumps({key: value for key, value in value.items() if key not in ('stdout', 'stderr')}, indent=2) + '\n')
        exact_fields = ('stdout', 'stderr', 'status', 'timeout', 'wire')
        differences = [key for key in exact_fields if observations['reference'][key] != observations['candidate'][key]]
        close_equal = all((observations['reference']['peer_close'] or {}).get(key) == (observations['candidate']['peer_close'] or {}).get(key)
                          for key in ('kind', 'reason', 'bytes_hex', 'errno'))
        source_valid = observations['reference']['application_expectation_valid'] and observations['reference']['source_peer_expectation_valid']
        valid = source_valid and observations['candidate']['application_expectation_valid']
        row = dict(case=case['name'], category='defined-TLS-command-error-I/O',
                   source_expectations_valid=source_valid, exact_application_state_equal=not differences,
                   exact_difference_fields=differences, peer_tls_close_semantics_equal=close_equal,
                   signal_difference=observations['reference']['unexpected_signal'] != observations['candidate']['unexpected_signal'],
                   passed=valid and not differences and close_equal)
        rows.append(row)
        print(('PASS ' if row['passed'] else 'FAIL ') + case['name'] + ' ' + ','.join(differences) + ('' if close_equal else ' TLS-peer-close'), flush=True)
    (root / 'summary.json').write_text(json.dumps(dict(source=stream.PIN + ':src/redis-cli.c cliReadReply/cliConnect/noninteractive/main; deps/hiredis/ssl.c redisSSLRead',
                                                     binaries=binaries, cases=rows,
                                                     existing_encrypted63='unchanged; this separate tool does not expand or weaken defaults',
                                                     metadata_policy='Peer close semantics and timestamps are separate from exact decrypted application streams; no randomized TLS record byte-parity claim'), indent=2) + '\n')
    print('ARTIFACTS ' + str(root), flush=True)
    return int(not rows or any(not row['passed'] for row in rows))


if __name__ == '__main__':
    raise SystemExit(main())
