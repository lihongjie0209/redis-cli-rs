#!/usr/bin/env python3
"""Tests-only encrypted RDB/functions stream audit against pinned redis-cli.

Extends (does not replace) plain replication-stage37 and RDB-body14 fixtures.
Exact stdout/stderr/status/decrypted RESP/file effects are compared separately
from observed TLS peer shutdown semantics. TLS random records/timestamps are
retained as metadata where available, never normalized into byte parity.
"""
import argparse
import hashlib
import json
import os
import pathlib
import resource
import shutil
import socket
import ssl
import stat
import subprocess
import tempfile
import threading
import time

PIN = '666220065b7cd5073fde6d176dbd278b510c263c'
MARKER = b'0123456789' * 4
BODY = b'RDB\x00\xffdata'
PARTIAL = b'partial\x00\xff'
DEFAULT_ASSETS = pathlib.Path('/root/code/redis-cli-rs/artifacts/upstream-tls-cli-reference/run-jk7qo94l/source/tests/tls')


def read_command(stream):
    line = stream.readline()
    if not line:
        return None
    if line == b'SYNC\r\n':
        return {'kind': 'inline', 'bytes_hex': line.hex()}
    if not line.startswith(b'*'):
        raise ValueError(repr(line))
    values = []
    for _ in range(int(line[1:])):
        length = stream.readline()
        if not length.startswith(b'$'):
            raise ValueError(repr(length))
        size = int(length[1:])
        value = stream.read(size)
        if len(value) != size or stream.read(2) != b'\r\n':
            raise ValueError('incomplete owned-fixture command')
        values.append(value.hex())
    return {'kind': 'RESP', 'args_hex': values}


def prelude(mode):
    commands = [[b'REPLCONF', b'capa', b'eof'], [b'REPLCONF', b'rdb-only', b'1']]
    if mode == 'functions':
        commands.append([b'REPLCONF', b'rdb-filter-only', b'functions'])
    return commands


def record(command):
    return {'kind': 'RESP', 'args_hex': [value.hex() for value in command]}


def cases():
    result = []
    for mode in ('rdb', 'functions'):
        for closure in ('close-notify', 'abrupt-eof'):
            for stage in range(1, len(prelude(mode)) + 1):
                result.append(dict(name=f'{mode}-{closure}-replconf-{stage}', mode=mode,
                                   closure=closure, stage=stage, phase='prelude', destination='file'))
            for shape in ('empty', 'partial'):
                result.append(dict(name=f'{mode}-{closure}-header-{shape}', mode=mode,
                                   closure=closure, phase='header', shape=shape, destination='file'))
            for framing in ('fixed', 'marker'):
                for destination in ('file', 'stdout'):
                    for partial in (False, True):
                        result.append(dict(name=f'{mode}-{closure}-{framing}-{destination}-' + ('partial' if partial else 'valid'),
                                           mode=mode, closure=closure, phase='body', framing=framing,
                                           partial=partial, destination=destination))
        for destination in ('dev-full', 'dev-null'):
            for framing in ('fixed', 'marker'):
                result.append(dict(name=f'{mode}-{destination}-{framing}', mode=mode, closure='peer',
                                   phase='body', framing=framing, partial=False, destination=destination))
        result.append(dict(name=f'{mode}-existing-tail', mode=mode, closure='peer',
                           phase='body', framing='fixed', partial=False, destination='file', existing=True))
    return result


class Transfer:
    def __init__(self, case, assets, timeout):
        self.case, self.timeout = case, timeout
        self.wire, self.events, self.errors = [], [], []
        self.peer_close = None
        self.stop = threading.Event()
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.port = self.listener.getsockname()[1]
        self.listener.listen()
        self.listener.settimeout(0.1)
        self.connection = None
        self.context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.context.load_cert_chain(assets / 'server.crt', assets / 'server.key')
        self.thread = threading.Thread(target=self.serve)
        self.thread.start()

    def event(self, name, **fields):
        self.events.append(dict(event=name, time_ns=time.monotonic_ns(), **fields))

    def observe_close(self, conn):
        try:
            if self.case['closure'] == 'close-notify':
                self.event('send-close-notify')
                raw = conn.unwrap()
                self.connection = raw
                self.peer_close = {'kind': 'close-notify', 'detail': 'TLS unwrap completed'}
                raw.close()
                return
            if self.case['closure'] == 'abrupt-eof':
                # Bypass SSLSocket.shutdown, which discards its SSL state.
                # A TCP write half-close supplies EOF without a TLS close_notify;
                # the read half stays alive to observe the client's TLS response.
                self.event('send-abrupt-write-half-eof')
                socket.socket.shutdown(conn, socket.SHUT_WR)
            extra = conn.recv(65536)
            if extra:
                self.peer_close = {'kind': 'unexpected-application-data', 'bytes_hex': extra.hex()}
            else:
                self.peer_close = {'kind': 'close-notify', 'detail': 'SSL recv returned zero'}
        except ssl.SSLEOFError as error:
            self.peer_close = {'kind': 'transport-eof-without-close-notify', 'exception': type(error).__name__, 'reason': error.reason, 'message': str(error)}
        except ssl.SSLError as error:
            self.peer_close = {'kind': 'TLS-alert', 'exception': type(error).__name__, 'reason': error.reason, 'message': str(error)}
        except ConnectionResetError as error:
            self.peer_close = {'kind': 'transport-reset-without-close-notify', 'exception': type(error).__name__, 'errno': error.errno, 'message': str(error)}
        except (OSError, TimeoutError) as error:
            self.peer_close = {'kind': 'observation-error', 'exception': type(error).__name__, 'message': str(error)}
            if not self.stop.is_set():
                self.errors.append('peer close observation: ' + repr(error))
        finally:
            self.event('peer-close-observed', observation=self.peer_close)

    def serve(self):
        try:
            while not self.stop.is_set():
                try:
                    raw, _ = self.listener.accept()
                    break
                except socket.timeout:
                    continue
            else:
                return
            raw.settimeout(self.timeout)
            conn = self.context.wrap_socket(raw, server_side=True, suppress_ragged_eofs=False)
            self.connection = conn
            self.event('TLS-handshake-complete', protocol=conn.version(), cipher=conn.cipher())
            with conn:
                # Stream object does not read ahead beyond exact command bytes.
                with conn.makefile('rb', buffering=0) as stream:
                    for index, expected in enumerate(prelude(self.case['mode']), 1):
                        received = read_command(stream)
                        self.wire.append(received)
                        if received != record(expected):
                            raise ValueError('unexpected REPLCONF: ' + repr(received))
                        self.event('full-prelude-command', stage=index)
                        if self.case['phase'] == 'prelude' and index == self.case['stage']:
                            self.observe_close(conn)
                            return
                        conn.sendall(b'+OK\r\n')
                    received = read_command(stream)
                    self.wire.append(received)
                    if received != {'kind': 'inline', 'bytes_hex': b'SYNC\r\n'.hex()}:
                        raise ValueError('unexpected SYNC: ' + repr(received))
                    self.event('full-SYNC')
                    if self.case['phase'] == 'header':
                        if self.case['shape'] == 'partial':
                            conn.sendall(b'$123')
                    else:
                        if self.case['framing'] == 'marker':
                            header = b'$EOF:' + MARKER + b'\r\n'
                            body = PARTIAL if self.case['partial'] else BODY + MARKER
                        else:
                            body = PARTIAL if self.case['partial'] else BODY
                            declared = len(PARTIAL) + 3 if self.case['partial'] else len(BODY)
                            header = b'$%d\r\n' % declared
                        conn.sendall(header + body)
                        self.event('body-sent', header_hex=header.hex(), body_hex=body.hex())
                    self.observe_close(conn)
        except (OSError, ValueError) as error:
            if not self.stop.is_set():
                self.errors.append(repr(error))
        finally:
            self.listener.close()

    def close(self):
        self.thread.join(self.timeout + 1)
        if self.thread.is_alive():
            self.stop.set()
            self.listener.close()
            if self.connection:
                self.connection.close()
            self.thread.join(1)
            if self.thread.is_alive():
                raise RuntimeError('owned TLS fixture did not stop')


def filename(case, directory):
    if case['destination'] == 'stdout':
        return b'-'
    if case['destination'] == 'dev-full':
        return b'/dev/full'
    if case['destination'] == 'dev-null':
        return b'/dev/null'
    return os.fsencode(directory / 'dump.rdb')


def expected(case, name):
    commands = prelude(case['mode'])
    if case['phase'] == 'prelude':
        commands = commands[:case['stage']]
    wire = [record(command) for command in commands]
    errors = b''.join(b'sending REPLCONF ' + b' '.join(command[1:]) + b'\n' for command in commands)
    file_bytes = None
    output = b''
    if case['phase'] == 'prelude':
        return output, errors + b'\nI/O error\n', 1, wire, file_bytes
    wire.append({'kind': 'inline', 'bytes_hex': b'SYNC\r\n'.hex()})
    if case['phase'] == 'header':
        return output, errors + b'Error reading bulk length while SYNCing\n', 1, wire, file_bytes
    data = PARTIAL if case['partial'] else BODY
    marker = case['framing'] == 'marker'
    if marker:
        errors += b"SYNC sent to master, writing bytes of bulk transfer until EOF marker to '" + name + b"'\n"
    else:
        count = len(PARTIAL) + 3 if case['partial'] else len(BODY)
        errors += b"SYNC sent to master, writing %d bytes to '" % count + name + b"'\n"
    if case['destination'] == 'dev-full':
        return output, errors + b'Error writing data to file: No space left on device\n', 1, wire, None
    if case['destination'] == 'stdout':
        output = data + (MARKER if marker and not case['partial'] else b'')
    elif case['destination'] == 'file':
        file_bytes = data
        if case.get('existing'):
            file_bytes += b'-TAIL'
    if case['partial']:
        return output, errors + b'I/O Error reading RDB payload from socket\n', 1, wire, file_bytes
    if marker:
        if case['destination'] == 'dev-null':
            errors += b'ftruncate failed: Invalid argument.\n'
        errors += b'Transfer finished with success after %d bytes\n' % len(BODY)
    else:
        errors += b'Transfer finished with success.\n'
    if case['destination'] == 'dev-null':
        return output, errors + b"Fail to fsync '/dev/null': Invalid argument\n", 1, wire, None
    return output, errors, 0, wire, file_bytes


def run(binary, case, directory, assets, timeout):
    name = filename(case, directory)
    regular = case['destination'] == 'file'
    if regular:
        pathlib.Path(os.fsdecode(name)).unlink(missing_ok=True)
        if case.get('existing'):
            pathlib.Path(os.fsdecode(name)).write_bytes(BODY + b'-TAIL')
    fixture = Transfer(case, assets, timeout)
    flag = b'--functions-rdb' if case['mode'] == 'functions' else b'--rdb'
    argv = [b'redis-cli', b'--tls', b'--cacert', os.fsencode(assets / 'ca.crt'),
            b'-h', b'127.0.0.1', b'-p', str(fixture.port).encode(), flag, name]
    process = None
    expired = False
    try:
        process = subprocess.Popen(argv, executable=os.fsencode(binary), stdin=subprocess.DEVNULL,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                   env={**{key: value for key, value in os.environ.items() if not key.startswith('REDISCLI_') and key not in ('FAKETTY', 'FAKETTY_WITH_PROMPT')}, 'LC_ALL': 'C'}, restore_signals=True)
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
    file_bytes, file_mode = None, None
    if regular and pathlib.Path(os.fsdecode(name)).exists():
        file_bytes = pathlib.Path(os.fsdecode(name)).read_bytes()
        file_mode = stat.S_IMODE(os.stat(name).st_mode)
    result = dict(stdout=out, stderr=err, status=process.returncode, timeout=expired, wire=fixture.wire,
                  filename_hex=name.hex(), file_bytes=file_bytes, file_mode=file_mode,
                  peer_close=fixture.peer_close, events=fixture.events, fixture_errors=fixture.errors)
    actual = (out, err, process.returncode, fixture.wire, file_bytes)
    valid = actual == expected(case, name) and not expired and not fixture.errors and fixture.peer_close is not None and fixture.peer_close['kind'] not in ('unexpected-application-data', 'observation-error')
    if file_bytes is not None:
        valid = valid and file_mode == 0o644
    result['expected_application_state_valid'] = valid
    return result


def resp_command(values):
    return b'*%d\r\n' % len(values) + b''.join(b'$%d\r\n' % len(value) + value + b'\r\n' for value in values)


def pipe_cases():
    return [dict(name='pipe-' + name, phase='pipe', closure='peer', mode='pipe',
                 destination='stdout', pipe_error=name == 'server-error', pipe_empty=name == 'empty')
            for name in ('empty', 'payload', 'server-error')]


class RecordedStream:
    def __init__(self, stream):
        self.stream = stream
        self.chunks = []

    def readline(self):
        data = self.stream.readline()
        self.chunks.append(data)
        return data

    def read(self, size):
        data = self.stream.read(size)
        self.chunks.append(data)
        return data


class PipeTransfer(Transfer):
    def serve(self):
        self.decrypted = b''
        try:
            while not self.stop.is_set():
                try:
                    raw, _ = self.listener.accept()
                    break
                except socket.timeout:
                    continue
            else:
                return
            raw.settimeout(self.timeout)
            conn = self.context.wrap_socket(raw, server_side=True, suppress_ragged_eofs=False)
            self.connection = conn
            self.event('TLS-handshake-complete', protocol=conn.version(), cipher=conn.cipher())
            with conn, conn.makefile('rb', buffering=0) as stream:
                recorded = RecordedStream(stream)
                while not self.stop.is_set():
                    # Redis ignores the source pipe sentinel's leading CRLF.
                    line = recorded.readline()
                    while line in (b'\r\n', b'\n'):
                        line = recorded.readline()
                    if not line:
                        return
                    if not line.startswith(b'*'):
                        raise ValueError(repr(line))
                    values = []
                    for _ in range(int(line[1:])):
                        length = recorded.readline()
                        if not length.startswith(b'$'):
                            raise ValueError(repr(length))
                        size = int(length[1:])
                        data = recorded.read(size)
                        if len(data) != size or recorded.read(2) != b'\r\n':
                            raise ValueError('partial encrypted pipe request')
                        values.append(data)
                    self.wire.append(record(values))
                    self.event('full-pipe-command', args_hex=[value.hex() for value in values])
                    if values[0] == b'ECHO':
                        if len(values) != 2 or len(values[1]) != 20:
                            raise ValueError('invalid pipe sentinel shape')
                        marker = values[1]
                        conn.sendall(b'$20\r\n' + marker + b'\r\n')
                        self.decrypted = b''.join(recorded.chunks)
                        self.observe_close(conn)
                        return
                    if values[0] == b'SET':
                        conn.sendall(b'-ERR deliberate\r\n' if self.case['pipe_error'] else b'+OK\r\n')
                    elif values == [b'PING']:
                        conn.sendall(b'+PONG\r\n')
                    else:
                        raise ValueError(repr(values))
        except (OSError, ValueError) as error:
            if not self.stop.is_set():
                self.errors.append(repr(error))
        finally:
            self.listener.close()


def run_pipe(binary, case, directory, assets, timeout):
    commands = [] if case['pipe_empty'] else [[b'SET', b'key', b'\x00\xffvalue'], [b'PING']]
    payload = b''.join(resp_command(command) for command in commands)
    fixture = PipeTransfer(case, assets, timeout)
    argv = [b'redis-cli', b'--tls', b'--cacert', os.fsencode(assets / 'ca.crt'), b'-h', b'127.0.0.1',
            b'-p', str(fixture.port).encode(), b'--pipe', b'--pipe-timeout', b'1']
    process = None
    expired = False
    try:
        process = subprocess.Popen(argv, executable=os.fsencode(binary), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   stderr=subprocess.PIPE, env={**{key: value for key, value in os.environ.items()
                                                               if not key.startswith('REDISCLI_') and key not in ('FAKETTY', 'FAKETTY_WITH_PROMPT')}, 'LC_ALL': 'C'},
                                   restore_signals=True)
        try:
            out, err = process.communicate(payload, timeout=timeout)
        except subprocess.TimeoutExpired:
            expired = True
            process.kill()
            out, err = process.communicate(timeout=2)
    finally:
        if process and process.poll() is None:
            process.kill()
            process.communicate(timeout=2)
        fixture.close()
    marker = None
    if fixture.wire and fixture.wire[-1] and fixture.wire[-1]['kind'] == 'RESP':
        values = [bytes.fromhex(value) for value in fixture.wire[-1]['args_hex']]
        if len(values) == 2 and values[0] == b'ECHO' and len(values[1]) == 20:
            marker = values[1]
    known_wire_valid = marker is not None and fixture.wire[:-1] == [record(command) for command in commands]
    if marker is not None:
        known_wire_valid = known_wire_valid and fixture.decrypted == payload + b'\r\n' + resp_command([b'ECHO', marker])
    expected_out = (b'All data transferred. Waiting for the last reply...\n'
                    b'Last reply received from server.\nerrors: %d, replies: %d\n' %
                    (int(case['pipe_error']), len(commands)))
    expected_err = b'ERR deliberate\n' if case['pipe_error'] else b''
    valid = (out, err, process.returncode) == (expected_out, expected_err, int(case['pipe_error']))
    valid = valid and known_wire_valid and not expired and not fixture.errors and fixture.peer_close is not None and fixture.peer_close['kind'] not in ('unexpected-application-data', 'observation-error')
    return dict(stdout=out, stderr=err, status=process.returncode, timeout=expired, wire=fixture.wire,
                filename_hex=None, file_bytes=None, file_mode=None, peer_close=fixture.peer_close,
                events=fixture.events, fixture_errors=fixture.errors, expected_application_state_valid=valid,
                random_sentinel_semantic_valid=known_wire_valid,
                random_sentinel_hex=marker.hex() if marker is not None else None,
                decrypted_bytes_hex=fixture.decrypted.hex(),
                comparison_note='Exact known wire bytes and command payload; independently validated randomized20byte ECHO sentinel retained raw, not claimed byte-equal')

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('reference', 'candidate', 'artifacts'):
        parser.add_argument('--' + key, required=True, type=pathlib.Path)
    parser.add_argument('--cert-assets', type=pathlib.Path, default=DEFAULT_ASSETS)
    parser.add_argument('--timeout', type=float, default=5)
    parser.add_argument('--with-pipe', action='store_true', help='Add three separately classified randomized-sentinel encrypted pipe probes')
    parser.add_argument('--only', default='', help='Case-name prefix, without weakening expectations')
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
        source = getattr(args, role).resolve()
        snapshot = root / (role + '.binary')
        shutil.copyfile(source, snapshot)
        snapshot.chmod(0o755)
        binaries[role] = dict(original=str(source), snapshot=str(snapshot), sha256=hashlib.sha256(snapshot.read_bytes()).hexdigest())
    resource.setrlimit(resource.RLIMIT_CORE, (0, resource.getrlimit(resource.RLIMIT_CORE)[1]))
    os.umask(0o022)
    rows = []
    for case in cases() + (pipe_cases() if args.with_pipe else []):
        if not case['name'].startswith(args.only):
            continue
        directory = root / case['name']
        directory.mkdir()
        observations = {}
        for role in ('reference', 'candidate'):
            observation = (run_pipe if case['phase'] == 'pipe' else run)(binaries[role]['snapshot'], case, directory, assets, args.timeout)
            observations[role] = observation
            for stream in ('stdout', 'stderr'):
                (directory / (role + '.' + stream)).write_bytes(observation[stream])
            if observation['file_bytes'] is not None:
                (directory / (role + '.file-bytes')).write_bytes(observation['file_bytes'])
            metadata = {key: value for key, value in observation.items() if key not in ('stdout', 'stderr', 'file_bytes')}
            metadata['file_bytes_hex'] = observation['file_bytes'].hex() if observation['file_bytes'] is not None else None
            (directory / (role + '.json')).write_text(json.dumps(metadata, indent=2) + '\n')
        exact_fields = ('stdout', 'stderr', 'status', 'timeout', 'file_bytes', 'file_mode')
        if case['phase'] != 'pipe':
            exact_fields += ('wire',)
        differences = [key for key in exact_fields if observations['reference'][key] != observations['candidate'][key]]
        # Peer TLS close is an independently labeled protocol observation, not a
        # comparison of randomized encrypted record bytes or event timestamps.
        close_reference = observations['reference']['peer_close'] or {}
        close_candidate = observations['candidate']['peer_close'] or {}
        close_equal = all(close_reference.get(key) == close_candidate.get(key) for key in ('kind', 'reason', 'bytes_hex', 'errno'))
        valid = all(observation['expected_application_state_valid'] for observation in observations.values())
        row = dict(case=case['name'], category='encrypted-pipe-random-sentinel-semantic' if case['phase'] == 'pipe' else 'defined-encrypted-stream-and-file-effects',
                   raw_decrypted_wire_equal=observations['reference']['wire'] == observations['candidate']['wire'],
                   expected_application_states_valid=valid, exact_application_state_equal=not differences,
                   exact_difference_fields=differences, peer_tls_close_semantics_equal=close_equal,
                   passed=valid and not differences and close_equal)
        rows.append(row)
        print(('PASS ' if row['passed'] else 'FAIL ') + case['name'] + ' ' + ','.join(differences) + ('' if close_equal else ' TLS-peer-close'), flush=True)
    (root / 'summary.json').write_text(json.dumps(dict(source=PIN + ':src/redis-cli.c sendReplconf/sendSync/getRDB' + ('/pipeMode' if args.with_pipe else ''),
                                                     binaries=binaries, cases=rows,
                                                     extends='plain replication-stage37 and RDB-body14, unchanged',
                                                     excluded=('Three optional encrypted pipe probes separately classify randomized20byte ECHO sentinel; ' if args.with_pipe else 'Optional encrypted pipe not covered; ') + 'TLS random records and monotonic timestamps are not byte-equality claims'), indent=2) + '\n')
    print('ARTIFACTS ' + str(root), flush=True)
    return int(not rows or any(not row['passed'] for row in rows))


if __name__ == '__main__':
    raise SystemExit(main())
