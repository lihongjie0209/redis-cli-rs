#!/usr/bin/env python3
"""Pipe-only native CRT gate oracle, then one valid PUSH/held-inband CLI gate.
No production adapter, invalid network reply/assertion, signal or reset injection.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import threading
import time

PING = b'*1\r\n$4\r\nPING\r\n'
PUSH = b'>2\r\n$6\r\nnotice\r\n$7\r\npayload\r\n'


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class Capture:
    def __init__(self, stream):
        self.data = bytearray()
        self.lock = threading.Lock()
        def drain():
            while True:
                chunk = stream.read(1)
                if not chunk:
                    break
                with self.lock:
                    self.data.extend(chunk)
        self.thread = threading.Thread(target=drain, daemon=True)
        self.thread.start()

    def snapshot(self):
        with self.lock:
            return bytes(self.data)


def finish(proc, out, err):
    expired = False
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        expired = True
        proc.kill()
        proc.wait(timeout=2)
    out.thread.join(2)
    err.thread.join(2)
    return dict(status=proc.returncode, windows_dword=proc.returncode & 0xffffffff,
                posix_signal=None, timeout=expired, stdout_hex=out.snapshot().hex(),
                stderr_hex=err.snapshot().hex(), readers_stopped=not out.thread.is_alive() and not err.thread.is_alive())


def wait_for(capture, token, timeout=5):
    deadline = time.monotonic()+timeout
    while time.monotonic() < deadline:
        if token in capture.snapshot():
            return True
        time.sleep(.005)
    return False


def oracle(binary):
    rows = []
    for mode in ('exitprocess', 'normal'):
        proc = subprocess.Popen([str(binary), mode], stdin=subprocess.PIPE,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        out, err = Capture(proc.stdout), Capture(proc.stderr)
        ready = wait_for(err, b'FWRITE_RETURNED')
        time.sleep(.3)
        before = out.snapshot()
        proc.stdin.write(b'G')
        proc.stdin.flush()
        proc.stdin.close()
        row = finish(proc, out, err)
        row.update(mode=mode, gate_ready=ready, held_stdout_hex=before.hex(),
                   policy='default CRT text mode retained; CRLF conversion is observed, never normalized')
        rows.append(row)
    return rows


def candidate(binary):
    listener = socket.socket()
    listener.bind(('127.0.0.1', 0))
    listener.listen(1)
    listener.settimeout(5)
    record = dict(commands_hex=[], raw_hex='', errors=[], push_sent=False,
                  inband_held=True, release_gate=False)
    sent, release = threading.Event(), threading.Event()
    def serve():
        try:
            with listener.accept()[0] as conn:
                conn.settimeout(5)
                # No HELLO/init options: RESP push callback is installed by
                # --show-pushes yes; pinned hiredis accepts valid RESP3 PUSH.
                raw = bytearray()
                while len(raw) < len(PING):
                    data = conn.recv(len(PING)-len(raw))
                    if not data:
                        raise ValueError('incomplete PING')
                    raw.extend(data)
                record['raw_hex'] = raw.hex()
                if bytes(raw) != PING:
                    raise ValueError('unexpected complete command')
                record['commands_hex'] = [[b'PING'.hex()]]
                conn.sendall(PUSH)
                record['push_sent'] = True
                sent.set()
                if not release.wait(5):
                    raise TimeoutError('inband release deadline')
                record['release_gate'] = True
                conn.sendall(b'+PONG\r\n')
                record['inband_held'] = False
        except Exception as error:
            record['errors'].append(repr(error))
            sent.set()
    worker = threading.Thread(target=serve, daemon=True)
    worker.start()
    proc = subprocess.Popen([str(binary), '-h', '127.0.0.1', '-p', str(listener.getsockname()[1]),
                             '--raw', '--show-pushes', 'yes', 'PING'],
                            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    out, err = Capture(proc.stdout), Capture(proc.stderr)
    ready = sent.wait(5)
    time.sleep(.3)
    before = out.snapshot()
    alive = proc.poll() is None
    release.set()
    row = finish(proc, out, err)
    worker.join(6)
    listener.close()
    record['worker_stopped'] = not worker.is_alive()
    row.update(gate_ready=ready, alive_before_release=alive, held_stdout_hex=before.hex(), peer=record)
    return row


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--oracle', type=Path)
    p.add_argument('--candidate', type=Path)
    p.add_argument('--oracle-baseline', type=Path)
    p.add_argument('--oracle-sha256')
    p.add_argument('--artifacts', type=Path, required=True)
    p.add_argument('--strict-compatible-gate', action='store_true')
    a = p.parse_args()
    if os.name != 'nt' or bool(a.oracle) == bool(a.candidate):
        p.error('native Windows and exactly one oracle/candidate required')
    if a.candidate:
        if not a.oracle_baseline or sha(a.oracle_baseline) != a.oracle_sha256:
            p.error('accepted native CRT baseline/hash required')
    a.artifacts.mkdir(parents=True, exist_ok=False)
    binary = a.oracle or a.candidate
    summary = dict(kind='native-CRT-buffering-oracle' if a.oracle else 'valid-PUSH-held-inband',
                   binary_sha256=sha(binary), tool_sha256=sha(Path(__file__)),
                   rows=oracle(binary) if a.oracle else [candidate(binary)])
    if a.strict_compatible_gate:
        if not a.candidate:
            p.error('strict gate requires candidate')
        row = summary['rows'][0]
        peer = row['peer']
        checks = dict(held_stdout_empty=row['held_stdout_hex'] == '',
                      exact_final=row['stdout_hex'] == b'notice\npayload\nPONG\n'.hex(),
                      status_zero=row['status'] == 0, empty_stderr=row['stderr_hex'] == '',
                      gate_ready=row['gate_ready'], alive_before_release=row['alive_before_release'],
                      no_timeout=not row['timeout'], complete_wire=peer['raw_hex'] == PING.hex(),
                      no_peer_errors=not peer['errors'], push_sent=peer['push_sent'],
                      released=peer['release_gate'], worker_stopped=peer['worker_stopped'],
                      readers_stopped=row['readers_stopped'])
        summary.update(assertions=checks, passed=all(checks.values()))
    (a.artifacts/'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
    print(json.dumps(summary))
    return 1 if summary.get('passed') is False else 0


if __name__ == '__main__':
    raise SystemExit(main())
