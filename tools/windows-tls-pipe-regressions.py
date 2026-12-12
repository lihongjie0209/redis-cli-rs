#!/usr/bin/env python3
"""One encrypted delayed-marker pipe fixture; source/refself BEFORE native Windows.
MemoryBIO records raw TCP EOF/reset independently from TLS close_notify.
No TLS record injection, certificate generation or production forwarding.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import ssl
import subprocess
import sys
import threading
import time

REF_SHA = '6c136c98f2a1269e4a59eeb99d669d21b2d3fa5ad26efe49ae830bc4dd613d29'
PING = b'*1\r\n$4\r\nPING\r\n'
PREFIX = b'\r\n*2\r\n$4\r\nECHO\r\n$20\r\n'
OUT = (b'All data transferred. Waiting for the last reply...\n'
       b'Last reply received from server.\nerrors: 0, replies: 1\n')


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def assets(directory):
    return {name: sha(directory/name) for name in ('ca.crt', 'server.crt', 'server.key')}


class Peer:
    def __init__(self, directory):
        self.context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.context.load_cert_chain(str(directory/'server.crt'), str(directory/'server.key'))
        self.record = dict(sni=None, tls_version=None, cipher=None, plaintext_hex='',
                           raw_in_hex='', raw_out_hex='', close_kind=None,
                           errors=[], events=[], response_sent=False, known_wire_valid=False)
        self.context.set_servername_callback(lambda obj, name, ctx: self.record.update(sni=name))
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen(1)
        self.listener.settimeout(6)
        self.port = self.listener.getsockname()[1]
        self.active = None
        self.worker = threading.Thread(target=self.serve, daemon=True)

    def serve(self):
        try:
            conn, _ = self.listener.accept()
            self.active = conn
            with conn:
                conn.settimeout(6)
                incoming, outgoing = ssl.MemoryBIO(), ssl.MemoryBIO()
                tls = self.context.wrap_bio(incoming, outgoing, server_side=True)

                def flush():
                    while outgoing.pending:
                        data = outgoing.read()
                        self.record['raw_out_hex'] += data.hex()
                        conn.sendall(data)

                def receive():
                    try:
                        data = conn.recv(16384)
                    except ConnectionResetError as error:
                        self.record.update(close_kind='raw-reset', reset_errno=error.errno)
                        return False
                    self.record['raw_in_hex'] += data.hex()
                    if not data:
                        self.record['close_kind'] = 'raw-eof-no-notify'
                        return False
                    incoming.write(data)
                    return True

                while True:
                    try:
                        tls.do_handshake()
                        flush()
                        break
                    except ssl.SSLWantReadError:
                        flush()
                        if not receive():
                            raise ValueError('transport ended during handshake')
                self.record.update(tls_version=tls.version(), cipher=tls.cipher())
                plain = bytearray()
                target = len(PING+PREFIX)+20+2
                while len(plain) < target:
                    try:
                        data = tls.read(65536)
                        if not data:
                            raise ValueError('TLS close before EOF ECHO')
                        plain.extend(data)
                    except ssl.SSLWantReadError:
                        flush()
                        if not receive():
                            raise ValueError('transport ended before EOF ECHO')
                self.record['plaintext_hex'] = bytes(plain).hex()
                if len(plain) != target or not plain.startswith(PING+PREFIX) or plain[-2:] != b'\r\n':
                    raise ValueError('exact PING/EOF ECHO20 framing mismatch')
                marker = bytes(plain[-22:-2])
                self.record.update(known_wire_valid=True, marker_hex=marker.hex())
                started = time.monotonic_ns()
                self.record['events'].append(dict(event='full-echo-delay-start', ns=started))
                time.sleep(1.4)
                self.record['events'].append(dict(event='delay-finished', ns=time.monotonic_ns()))
                response = b'+PONG\r\n$20\r\n'+marker+b'\r\n'
                offset = 0
                while offset < len(response):
                    offset += tls.write(response[offset:])
                    flush()
                self.record.update(response_sent=True, response_hex=response.hex())
                # No unwrap/write_eof/close here: keep TCP read half open and
                # observe SSLObject alerts versus raw transport termination.
                while True:
                    try:
                        data = tls.read(65536)
                        if not data:
                            self.record['close_kind'] = 'tls-close-notify'
                            break
                        raise ValueError('unexpected trailing application bytes '+data.hex())
                    except ssl.SSLZeroReturnError:
                        self.record['close_kind'] = 'tls-close-notify'
                        break
                    except ssl.SSLWantReadError:
                        flush()
                        if not receive():
                            break
        except Exception as error:
            self.record['errors'].append(repr(error))
        finally:
            self.active = None

    def finish(self):
        self.worker.join(7)
        forced = self.worker.is_alive()
        if forced and self.active:
            self.active.close()
            self.worker.join(1)
        self.listener.close()
        self.record.update(worker_stopped=not self.worker.is_alive(), forced_cleanup=forced)
        return self.record


def run(binary, directory, folder, name):
    peer = Peer(directory)
    peer.worker.start()
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith('REDISCLI_')
           and k not in ('FAKETTY', 'FAKETTY_WITH_PROMPT', 'LD_PRELOAD', 'LD_AUDIT')}
    env.update(LC_ALL='C', LANG='C', TERM='dumb')
    argv = [str(binary), '-h', '127.0.0.1', '-p', str(peer.port), '--tls',
            '--cacert', str((directory/'ca.crt').resolve()), '--sni', 'localhost',
            '--pipe', '--pipe-timeout', '3']
    proc = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
    expired = False
    try:
        out, err = proc.communicate(PING, timeout=8)
    except subprocess.TimeoutExpired:
        expired = True
        proc.kill()
        out, err = proc.communicate(timeout=2)
    observed = peer.finish()
    events = {e['event']: e['ns'] for e in observed['events']}
    checks = dict(status_zero=proc.returncode == 0, stdout=out == OUT, stderr=err == b'',
                  no_timeout=not expired, known_wire=observed['known_wire_valid'],
                  response_sent=observed['response_sent'], no_peer_error=not observed['errors'],
                  stopped=observed['worker_stopped'], no_forced_cleanup=not observed['forced_cleanup'],
                  sni=observed['sni'] == 'localhost', actual_tls=observed['tls_version'] in ('TLSv1.2', 'TLSv1.3'),
                  delay='delay-finished' in events and events['delay-finished']-events['full-echo-delay-start'] >= 1_400_000_000,
                  source_no_notify_eof=observed['close_kind'] == 'raw-eof-no-notify')
    row = dict(status=proc.returncode, windows_dword=(proc.returncode & 0xffffffff) if os.name == 'nt' else None,
               posix_signal=-proc.returncode if os.name == 'posix' and proc.returncode < 0 else None,
               timeout=expired, stdout_hex=out.hex(), stderr_hex=err.hex(), peer=observed,
               assertions=checks, passed=all(checks.values()))
    (folder/(name+'.stdout.raw')).write_bytes(out)
    (folder/(name+'.stderr.raw')).write_bytes(err)
    (folder/(name+'.json')).write_text(json.dumps(row, indent=2)+'\n')
    return row


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--binary', type=Path, required=True)
    p.add_argument('--tls-assets', type=Path, required=True)
    p.add_argument('--artifacts', type=Path, required=True)
    p.add_argument('--source-only', action='store_true')
    p.add_argument('--source-baseline', type=Path)
    p.add_argument('--source-sha256')
    a = p.parse_args()
    if a.source_only:
        if os.name != 'posix' or sha(a.binary) != REF_SHA:
            p.error('source requires pinned Linux TLS reference')
    else:
        if os.name != 'nt' or not a.source_baseline or sha(a.source_baseline) != a.source_sha256:
            p.error('native Windows and accepted source receipt/hash required')
        baseline = json.loads(a.source_baseline.read_text())
        if not baseline.get('source_valid') or not baseline.get('repeat_equal'):
            p.error('source baseline invalid')
    a.artifacts.mkdir(parents=True, exist_ok=False)
    binary = a.artifacts/('candidate.exe' if os.name == 'nt' else 'reference.binary')
    shutil.copyfile(a.binary, binary)
    binary.chmod(0o700)
    before = assets(a.tls_assets)
    rows = [run(binary.resolve(), a.tls_assets, a.artifacts, 'first')]
    equal = None
    if a.source_only:
        rows.append(run(binary.resolve(), a.tls_assets, a.artifacts, 'repeat'))
        equal = all(rows[0][k] == rows[1][k] for k in ('status', 'stdout_hex', 'stderr_hex', 'timeout')) and all(r['peer']['known_wire_valid'] for r in rows) and rows[0]['peer']['close_kind'] == rows[1]['peer']['close_kind']
    summary = dict(kind='single-encrypted-delayed-marker-pipe', source_valid=a.source_only and all(r['passed'] for r in rows),
                   repeat_equal=equal, all_passed=all(r['passed'] for r in rows), results=rows,
                   binary_sha256=sha(binary), tool_sha256=sha(__file__), assets=before,
                   assets_unchanged=before == assets(a.tls_assets), runtime=dict(os_name=os.name, python=sys.version),
                   randomness_policy='opaque marker/cipher/TLS records/timing raw retained; no random byte equality claim')
    (a.artifacts/'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
    print(json.dumps(dict(all_passed=summary['all_passed'], repeat_equal=equal)))
    return 0 if summary['all_passed'] and summary['assets_unchanged'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
