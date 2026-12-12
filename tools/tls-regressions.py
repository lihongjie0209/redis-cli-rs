#!/usr/bin/env python3
"""Independent real TLS byte tests without a Tcl TLS package dependency.

Requires explicit TLS-enabled reference/candidate and reference server. Original
Tcl TLS suites remain a separate validation stage; no assertion there is edited.
"""
import argparse
import hashlib
import importlib.util
import json
import pathlib
import socket
import ssl
import subprocess
import time

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).with_name('differential.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('reference', 'candidate', 'server'):
        parser.add_argument('--' + name, type=pathlib.Path, required=True)
    parser.add_argument('--timeout', type=float, default=5)
    parser.add_argument('--artifacts', type=pathlib.Path, default=pathlib.Path('artifacts/tls-regressions'))
    args = parser.parse_args()
    root = args.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=True)
    binaries = {}
    for role in ('reference', 'candidate', 'server'):
        source = getattr(args, role)
        with source.open('rb') as stream:
            data = stream.read()
        target = root / (role + '.binary')
        target.write_bytes(data)
        target.chmod(0o755)
        binaries[role] = {'source': str(source.resolve()), 'snapshot': str(target), 'sha256': hashlib.sha256(data).hexdigest()}
    cert = root / 'cert.pem'
    key = root / 'key.pem'
    with (root / 'certificate-generation.log').open('wb') as log:
        subprocess.run(['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', str(key), '-out', str(cert), '-days', '1', '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost,IP:127.0.0.1,IP:::1'], stdout=log, stderr=subprocess.STDOUT, check=True, timeout=30)
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        port = probe.getsockname()[1]
    proc = None
    results = []
    cases = [
        ('verified', ['--tls', '--cacert', str(cert)], b'', ['PING'], b'PONG\n', 0, None),
        ('insecure', ['--tls', '--insecure'], b'', ['PING'], b'PONG\n', 0, None),
        ('sni', ['--tls', '--cacert', str(cert), '--sni', 'localhost'], b'', ['PING'], b'PONG\n', 0, None),
        ('expected-name', ['--tls', '--cacert', str(cert), '--tls-expected-peer-name', 'localhost'], b'', ['PING'], b'PONG\n', 0, None),
        ('expected-names', ['--tls', '--cacert', str(cert), '--tls-expected-peer-name', 'bad.invalid localhost'], b'', ['PING'], b'PONG\n', 0, None),
        ('wrong-sni', ['--tls', '--cacert', str(cert), '--sni', 'bad.invalid'], b'', ['PING'], b'', 1, b"expected identity 'bad.invalid'"),
        ('skip-hostname', ['--tls', '--cacert', str(cert), '--sni', 'bad.invalid', '--no-verify-hostname'], b'', ['PING'], b'PONG\n', 0, None),
        ('override-sni', ['--tls', '--cacert', str(cert), '--sni', 'bad.invalid', '--tls-expected-peer-name', 'localhost'], b'', ['PING'], b'PONG\n', 0, None),
        ('binary-stdin', ['--tls', '--cacert', str(cert), '-x'], b'\x00\xff\n', ['ECHO'], b'\x00\xff\n\n', 0, None),
        ('rediss-uri', ['--cacert', str(cert), '-u', f'rediss://127.0.0.1:{port}'], b'', ['PING'], b'PONG\n', 0, None),
        ('missing-ca', ['--tls', '--cacert', str(root / 'missing.pem')], b'', ['PING'], b'', 1, b'Invalid CA Certificate File/Directory'),
    ]
    try:
        with (root / 'server.log').open('wb') as log:
            proc = subprocess.Popen([binaries['server']['snapshot'], '--bind', '127.0.0.1', '--port', '0', '--tls-port', str(port), '--tls-cert-file', str(cert), '--tls-key-file', str(key), '--tls-ca-cert-file', str(cert), '--tls-auth-clients', 'no', '--save', '', '--appendonly', 'no', '--dir', str(root)], stdout=log, stderr=subprocess.STDOUT)
            context = ssl.create_default_context(cafile=str(cert))
            deadline = time.monotonic() + 5
            while True:
                try:
                    with socket.create_connection(('127.0.0.1', port), timeout=1) as raw:
                        with context.wrap_socket(raw, server_hostname='localhost') as conn:
                            diff.command(conn, [b'PING'])
                            if conn.recv(1024) == b'+PONG\r\n':
                                break
                except OSError:
                    pass
                if proc.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError('owned TLS server failed readiness; see server.log')
                time.sleep(0.02)
            for name, flags, data, command, expected_out, expected_status, diagnostic in cases:
                directory = root / name
                directory.mkdir(exist_ok=True)
                outputs = []
                for role in ('reference', 'candidate'):
                    output = diff.run(binaries[role]['snapshot'], ['-h', '127.0.0.1', '-p', str(port), *flags, *command], data, args.timeout)
                    outputs.append(output)
                    (directory / (role + '.stdout')).write_bytes(output[0])
                    (directory / (role + '.stderr')).write_bytes(output[1])
                    (directory / (role + '.json')).write_text(json.dumps({'status': output[2], 'timeout': output[3]}))
                passed = outputs[0] == outputs[1] and all(out[0] == expected_out and out[2] == expected_status and not out[3] and (diagnostic in out[1] if diagnostic else out[1] == b'') for out in outputs)
                results.append({'case': name, 'passed': passed})
                print(('PASS ' if passed else 'FAIL ') + name, flush=True)
    finally:
        if proc is not None:
            proc.terminate()
            try:
                proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=3)
        (root / 'summary.json').write_text(json.dumps({'binaries': binaries, 'cases': results, 'original_tcl_suite': 'separate stage; not covered by this script'}, indent=2) + '\n')
    return int(any(not item['passed'] for item in results))


if __name__ == '__main__':
    raise SystemExit(main())
