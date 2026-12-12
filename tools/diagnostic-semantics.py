#!/usr/bin/env python3
"""Real intrinsic/LRU/vector diagnostics with explicit semantic validation.

Timing counts and PID/time-seeded random streams are retained, never normalized
or claimed byte equal. Real MONITOR samples prove250SET/250GET batching and
vector retrieval/nativeFP32 EF/TRUTH queries. Server data and final report
invariants are checked independently for each binary. Reference-self first.
"""
import argparse
import ast
import hashlib
import importlib.util
import json
import math
import os
import pathlib
import pty
import re
import select
import signal
import socket
import struct
import subprocess
import threading
import time


def load(name, filename):
    spec = importlib.util.spec_from_file_location(name, pathlib.Path(__file__).with_name(filename))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


diff = load('differential', 'differential.py')
owned = load('ldb', 'ldb-regressions.py')


def read_reply(stream):
    line = stream.readline()
    if line[:1] in (b'+', b'-'):
        if line.startswith(b'-'):
            raise ValueError(repr(line))
        return line[1:-2]
    if line.startswith(b':'):
        return int(line[1:])
    if line.startswith(b'*'):
        return [read_reply(stream) for _ in range(int(line[1:]))]
    if line.startswith(b'$'):
        size = int(line[1:])
        if size == -1:
            return None
        value = stream.read(size)
        if stream.read(2) != b'\r\n':
            raise ValueError('invalid reply trailer')
        return value
    raise ValueError(repr(line))


def call(path, args):
    with socket.socket(socket.AF_UNIX) as conn:
        conn.settimeout(3)
        conn.connect(path)
        diff.command(conn, args)
        return read_reply(conn.makefile('rb'))


class Monitor:
    def __init__(self, path):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.settimeout(1)
        self.sock.connect(path)
        diff.command(self.sock, [b'MONITOR'])
        if self.sock.recv(1024) != b'+OK\r\n':
            raise RuntimeError('MONITOR readiness failed')
        self.sock.settimeout(0.1)
        self.stop = threading.Event()
        self.rows = []
        self.raw = bytearray()
        self.thread = threading.Thread(target=self.read, daemon=True)
        self.thread.start()

    def read(self):
        pending = b''
        while not self.stop.is_set() and len(self.rows) < 800 and len(self.raw) < 2_000_000:
            try:
                chunk = self.sock.recv(65536)
            except socket.timeout:
                continue
            except OSError:
                break
            if not chunk:
                break
            self.raw.extend(chunk)
            pending += chunk
            while b'\n' in pending:
                row, pending = pending.split(b'\n', 1)
                if b'] ' in row:
                    values = re.findall(rb'"((?:[^"\\]|\\.)*)"', row.split(b'] ', 1)[1])
                    self.rows.append([ast.literal_eval('b"' + value.decode('ascii') + '"') for value in values])

        try:
            self.sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass

    def close(self):
        self.stop.set()
        try:
            self.sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass
        self.sock.close()
        self.thread.join(2)
        if self.thread.is_alive():
            raise RuntimeError('owned MONITOR reader did not stop')


def interrupt_after_output(binary, argv, predicate, terminal=False):
    master, slave = pty.openpty() if terminal else (None, None)
    proc = subprocess.Popen([binary, *argv], stdin=subprocess.DEVNULL, stdout=slave if terminal else subprocess.PIPE, stderr=subprocess.PIPE, env=diff.ENV)
    if terminal:
        os.close(slave)
    fd = master if terminal else proc.stdout.fileno()
    stderr = []
    reader = threading.Thread(target=lambda: stderr.append(proc.stderr.read()), daemon=True)
    reader.start()
    data = bytearray()
    triggered = False
    expired = False
    deadline = time.monotonic() + 5
    try:
        while True:
            if time.monotonic() > deadline:
                expired = True
                proc.kill()
                break
            if select.select([fd], [], [], 0.05)[0]:
                try:
                    chunk = os.read(fd, 65536)
                except OSError:
                    break
                if not chunk:
                    break
                data.extend(chunk)
                if not triggered and predicate(bytes(data)):
                    triggered = True
                    proc.send_signal(signal.SIGINT)
                    deadline = time.monotonic() + 2
        proc.wait(timeout=2)
        reader.join(1)
        return bytes(data), b''.join(stderr), proc.returncode, expired, triggered
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait(timeout=2)
        if terminal:
            os.close(master)
        elif proc.stdout is not None:
            proc.stdout.close()


def intrinsic(binary, interrupted):
    argv = ['--intrinsic-latency', '3' if interrupted else '1']
    proc = subprocess.Popen([binary, *argv], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=diff.ENV)
    try:
        if interrupted:
            time.sleep(0.15)
            if proc.poll() is None:
                proc.send_signal(signal.SIGINT)
        out, err = proc.communicate(timeout=5)
        expired = False
    except subprocess.TimeoutExpired:
        proc.kill()
        out, err = proc.communicate()
        expired = True
    maxima = [int(value) for value in re.findall(rb'Max latency so far: ([0-9]+) microseconds\.', out)]
    total = re.search(rb'([0-9]+) total runs \(avg latency: ([0-9.]+) microseconds / ([0-9.]+) nanoseconds per run\)', out)
    worst = re.search(rb'Worst run took ([0-9.]+)x longer than the average latency\.', out)
    valid = proc.returncode == 0 and not expired and err == b'' and bool(maxima) and all(a < b for a, b in zip(maxima, maxima[1:])) and bool(total) and bool(worst)
    fields = {}
    if total and worst:
        runs, average, nanos = int(total[1]), float(total[2]), float(total[3])
        fields = {'runs': runs, 'average_us': average, 'average_ns': nanos, 'worst_ratio': float(worst[1]), 'maxima': maxima}
        valid = valid and runs > 0 and average >= 0 and nanos >= 0 and math.isfinite(float(worst[1])) and abs(nanos - average * 1000) <= 0.11
    return (out, err, proc.returncode, expired), valid, fields


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('reference', 'candidate', 'server'):
        parser.add_argument('--' + name, type=pathlib.Path, required=True)
    parser.add_argument('--artifacts', type=pathlib.Path, required=True)
    args = parser.parse_args()
    root = args.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    binaries = {}
    for role in ('reference', 'candidate', 'server'):
        source = getattr(args, role)
        data = source.read_bytes()
        target = root / (role + '.binary')
        target.write_bytes(data)
        target.chmod(0o755)
        binaries[role] = {'snapshot': str(target), 'sha256': hashlib.sha256(data).hexdigest(), 'source': str(source.resolve())}
    results = []
    for name in ('intrinsic-duration', 'intrinsic-sigint', 'lru-real', 'vset-real'):
        directory = root / name
        directory.mkdir(exist_ok=True)
        outcomes = []
        raw = []
        for role in ('reference', 'candidate'):
            binary = binaries[role]['snapshot']
            if name.startswith('intrinsic'):
                output, valid, detail = intrinsic(binary, name.endswith('sigint'))
            else:
                with owned.server(binaries['server']['snapshot'], directory / (role + '.server.log')) as path:
                    before = []
                    if name == 'vset-real':
                        for index in range(16):
                            values = [str(index + 1).encode(), str(index % 4 + 1).encode(), str(index * 7 % 5 + 1).encode()]
                            call(path, [b'VADD', b'vectors', b'VALUES', b'3', *values, ('item' + str(index)).encode()])
                        before = [call(path, [b'VEMB', b'vectors', ('item' + str(index)).encode()]) for index in range(16)]
                    monitor = Monitor(path)
                    try:
                        if name == 'lru-real':
                            output = interrupt_after_output(binary, ['-s', path, '--lru-test', '1000'], lambda out: b'Gets/sec | Hits:' in out, terminal=True)
                        else:
                            output = interrupt_after_output(binary, ['-s', path, '--vset-recall', 'vectors', '--vset-recall-ele', '8', '--vset-recall-count', '16', '--vset-recall-ef', '100', '-i', '0.02'], lambda out: len(re.findall(rb'^Queries:', out, re.M)) >= 2)
                    finally:
                        monitor.close()
                    (directory / (role + '.monitor.raw')).write_bytes(monitor.raw)
                    (directory / (role + '.requests.json')).write_text(json.dumps([[arg.hex() for arg in row] for row in monitor.rows]))
                    out, err, status, expired, triggered = output
                    valid = triggered and not expired and err == b''
                    if name == 'lru-real':
                        rows = [row for row in monitor.rows if row and row[0] in (b'SET', b'GET')]
                        shape = len(rows) >= 500 and all(row[0] == b'SET' and len(row) == 3 and len(row[2]) == 5 and all(65 <= c < 122 for c in row[2]) for row in rows[:250]) and all(row[0] == b'GET' and len(row) == 2 for row in rows[250:500])
                        metrics = re.search(rb'([0-9]+) Gets/sec \| Hits: ([0-9]+) \(([0-9.]+)%\) \| Misses: ([0-9]+) \(([0-9.]+)%\)', out)
                        size = call(path, [b'DBSIZE'])
                        valid = valid and status == -signal.SIGINT and shape and bool(metrics) and 0 < size <= 1001
                        if metrics:
                            valid = valid and int(metrics[1]) == int(metrics[2]) + int(metrics[4]) and abs(float(metrics[3]) + float(metrics[5]) - 100) <= 0.02
                        detail = {'batch_shape': shape, 'dbsize': size, 'monitor_sample_limit': 800, 'random_payload_byte_equality': 'not claimed'}
                    else:
                        rows = [row for row in monitor.rows if row and row[0] == b'VSIM']
                        valid_bits = [{struct.pack('=f', float(vector[j])) for vector in before} for j in range(3)]
                        pairs = []
                        for index in range(0, len(rows) - 1, 2):
                            approx, truth = rows[index:index + 2]
                            pairs.append(approx[2] == truth[2] == b'FP32' and approx[3] == truth[3] and len(approx[3]) == 12 and approx[4:] == [b'COUNT', b'16', b'EF', b'100'] and truth[4:] == [b'COUNT', b'16', b'TRUTH'] and all(approx[3][j * 4:j * 4 + 4] in valid_bits[j] for j in range(3)))
                        after = [call(path, [b'VEMB', b'vectors', ('item' + str(index)).encode()]) for index in range(16)]
                        query_count = re.search(rb'Total queries:\s+([0-9]+)', out)
                        average = re.search(rb'Average recall:\s+([0-9.]+)%', out)
                        thresholds = [(float(a), float(b)) for a, b in re.findall(rb'^\s*([0-9.]+)%\s+([0-9.]+)%\s*$', out, re.M)]
                        valid = valid and status == 0 and len(pairs) >= 2 and all(pairs) and before == after and bool(query_count) and int(query_count[1]) >= 2 and bool(average) and float(average[1]) == 100.0 and [a for a, _ in thresholds] == [0, 50, 60, 70, 80, 85, 90, 95, 99, 100] and all(0 <= b <= 100 for _, b in thresholds) and all(a[1] >= b[1] for a, b in zip(thresholds, thresholds[1:]))
                        detail = {'valid_fp32_ef_truth_pairs': pairs, 'retrieval_count': sum(bool(row) and row[0] == b'VEMB' for row in monitor.rows), 'vectors_unchanged': before == after, 'thresholds': thresholds, 'query_count': int(query_count[1]) if query_count else None}
            (directory / (role + '.stdout')).write_bytes(output[0])
            (directory / (role + '.stderr')).write_bytes(output[1])
            (directory / (role + '.json')).write_text(json.dumps({'status': output[2], 'timeout': output[3], 'semantic_passed': valid, 'detail': detail}, indent=2))
            outcomes.append(bool(valid))
            raw.append(output[:4])
        passed = all(outcomes)
        results.append({'case': name, 'passed': passed, 'comparison_kind': 'semantic-timing-randomness', 'raw_tuple_equal': raw[0] == raw[1]})
        print(('SEMANTIC-PASS ' if passed else 'FAIL ') + name, flush=True)
    (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results, 'byte_parity_claimed': False}, indent=2) + '\n')
    return int(any(not item['passed'] for item in results))


if __name__ == '__main__':
    raise SystemExit(main())
