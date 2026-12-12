#!/usr/bin/env python3
"""Controlled one-master cluster backup filesystem byte regression.

Pinned redis-cli.c clusterManagerCommandBackup (666220065), all slots covered.
The SYNC payload is fixed synthetic bytes: validates transfer/file state only,
not server RDB validity. Exact stdout/stderr/status compared without normalization.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import threading

PAYLOAD = b'REDIS0012\0\xffBACKUP_PATH_FIXTURE\n'
NODE = b'a' * 40


class Fixture:
    def __init__(self):
        self.listener = socket.socket()
        self.listener.bind(('127.0.0.1', 0))
        self.listener.listen(4)
        self.listener.settimeout(.05)
        self.port = self.listener.getsockname()[1]
        self.nodes = NODE+b' 127.0.0.1:'+str(self.port).encode()+b'@'+str(self.port+10000 if self.port <= 55535 else self.port-10000).encode()+b' myself,master - 0 0 1 connected 0-16383\n'

    def configure_serializer(self, kind):
        if not hasattr(self, 'base_nodes'):
            self.base_nodes = self.nodes
        parts = self.base_nodes.split(b' ')
        expected = []
        self.expected_warning_fragments = []
        if kind == 'serializer-epoch-negative':
            parts[6] = b'-1'
            expected = [b'"current_epoch": 18446744073709551615']
        elif kind == 'serializer-epoch-prefix':
            parts[6] = b'7tail'
            expected = [b'"current_epoch": 7']
        elif kind in ('serializer-uppercase-id', 'lookup-uppercase-id'):
            parts[0] = b'A'*40
            expected = [b'"name": "'+b'A'*40+b'"'] if kind == 'serializer-uppercase-id' else []
        elif kind in ('serializer-migrating-ordered', 'serializer-importing-ordered'):
            direction = b'migrating' if kind == 'serializer-migrating-ordered' else b'importing'
            marker = b'->-' if direction == b'migrating' else b'-<-'
            parts[-1] = (parts[-1].rstrip(b'\n')+b' [0002'+marker+b'B'*40+b'] [0002'+marker+b'C'*40+b']\n')
            expected = [b'"'+direction+b'": {"0002": "'+b'B'*40+b'","0002": "'+b'C'*40+b'"}',
                        b'"cluster_errors": 1']
            self.expected_warning_fragments = [
                b'[WARNING] Node 127.0.0.1:'+str(self.port).encode()+b' has slots in '+direction+b' state 0002,0002.\n',
                b'[WARNING] The following slots are open: 0002.\n',
            ]
        self.nodes = b' '.join(parts)
        return expected

    def start(self):
        self.stop = threading.Event()
        self.commands = []
        self.raw = bytearray()
        self.errors = []
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self):
        try:
            while not self.stop.is_set():
                try:
                    conn, _ = self.listener.accept()
                    break
                except TimeoutError:
                    continue
            else:
                return
            with conn:
                conn.settimeout(2)
                stream = conn.makefile('rb')
                def line():
                    value = stream.readline(65536)
                    self.raw.extend(value)
                    return value
                while not self.stop.is_set():
                    first = line()
                    if not first:
                        break
                    if first == b'SYNC\r\n':
                        self.commands.append([b'SYNC'])
                        conn.sendall(b'$'+str(len(PAYLOAD)).encode()+b'\r\n'+PAYLOAD)
                        continue
                    if not first.startswith(b'*'):
                        raise ValueError('unexpected protocol '+repr(first))
                    command = []
                    for _ in range(int(first[1:])):
                        length = line()
                        if not length.startswith(b'$'):
                            raise ValueError('expected bulk length')
                        size = int(length[1:])
                        if not 0 <= size <= 65536:
                            raise ValueError('fixture argument bound')
                        value = stream.read(size+2)
                        self.raw.extend(value)
                        if len(value) != size+2 or value[-2:] != b'\r\n':
                            raise ValueError('incomplete fixture command')
                        command.append(value[:-2])
                    self.commands.append(command)
                    upper = [value.upper() for value in command]
                    if upper[0] == b'INFO':
                        data = b'# Server\r\nredis_version:8.0.0\r\ncluster_enabled:1\r\n'
                    elif upper == [b'CLUSTER', b'NODES']:
                        data = self.nodes
                    elif upper == [b'CLUSTER', b'INFO']:
                        data = b'cluster_state:ok\r\ncluster_slots_assigned:16384\r\ncluster_known_nodes:1\r\n'
                    elif upper[0] == b'REPLCONF':
                        conn.sendall(b'+OK\r\n')
                        continue
                    else:
                        self.errors.append('unhandled '+repr(command))
                        conn.sendall(b'-ERR unexpected fixture command\r\n')
                        continue
                    conn.sendall(b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n')
        except Exception as error:
            self.errors.append(repr(error))

    def finish(self):
        self.stop.set()
        self.thread.join(timeout=3)
        if self.thread.is_alive():
            self.errors.append('owned fixture deadline')
        return {'commands_hex': [[v.hex() for v in cmd] for cmd in self.commands],
                'raw_hex': self.raw.hex(), 'errors': self.errors}

    def close(self):
        self.listener.close()


def file_state(directory):
    if os.path.isfile(directory):
        with open(directory, 'rb') as stream:
            data = stream.read()
        return {'existing_regular_file': {'hex': data.hex(), 'size': len(data)}}
    if not os.path.isdir(directory):
        return {}
    state = {}
    for entry in os.scandir(directory):
        key = os.fsencode(entry.name).hex()
        if entry.is_symlink():
            state[key] = {'symlink_target_hex': os.fsencode(os.readlink(entry.path)).hex()}
        elif entry.is_file():
            with open(entry.path, 'rb') as stream:
                data = stream.read()
            state[key] = {'size': len(data), 'sha256': hashlib.sha256(data).hexdigest(), 'hex': data.hex()}
        else:
            state[key] = {'directory': entry.is_dir()}
    return state


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ('reference', 'candidate', 'artifacts'):
        parser.add_argument('--'+flag, type=Path, required=True)
    parser.add_argument('--only')
    parser.add_argument('--ordered-metadata', action='store_true', help='add two one-raw-key ordered metadata fixtures per TERM; existing flags unchanged')
    parser.add_argument('--lookup-ascii', action='store_true', help='add one non-mutating source uppercase lookup case')
    parser.add_argument('--serializer-atomic', action='store_true', help='add defined epoch/uppercase serializer cases, preserving ten controls')
    parser.add_argument('--timeout', type=float, default=3)
    args = parser.parse_args()
    args.artifacts.mkdir(parents=True, exist_ok=False)
    root = args.artifacts.resolve()
    binaries = {}
    manifest = {'source_commit': '666220065b7cd5073fde6d176dbd278b510c263c',
                'synthetic_sync_payload_hex': PAYLOAD.hex(), 'binaries': {}}
    for role in ('reference', 'candidate'):
        data = getattr(args, role).resolve().read_bytes()
        binary = root/(role+'.binary')
        binary.write_bytes(data)
        binary.chmod(0o755)
        binaries[role] = binary
        manifest['binaries'][role] = {'source': str(getattr(args, role).resolve()), 'sha256': hashlib.sha256(data).hexdigest()}
    tool = Path(__file__).read_bytes()
    (root/'fixture.snapshot.py').write_bytes(tool)
    manifest['fixture_sha256'] = hashlib.sha256(tool).hexdigest()
    (root/'manifest.json').write_text(json.dumps(manifest, indent=2))
    fixture = Fixture()
    rows = []
    try:
        kinds = ['missing', 'not-directory', 'valid', 'nodes-json-directory', 'nodes-json-full']
        if args.serializer_atomic:
            kinds += ['serializer-epoch-negative', 'serializer-epoch-prefix', 'serializer-uppercase-id']
        if args.lookup_ascii:
            kinds.append('lookup-uppercase-id')
        if args.ordered_metadata:
            kinds += ['serializer-migrating-ordered', 'serializer-importing-ordered']
        for kind in kinds:
            if args.only and kind != args.only:
                continue
            expected_json_fragments = fixture.configure_serializer(kind)
            is_valid = kind == 'valid' or kind.startswith('serializer-')
            for term in (('dumb',) if kind == 'lookup-uppercase-id' else ('dumb', 'xterm')):
                name = kind+'-'+term
                folder = root/name
                folder.mkdir()
                directory = os.fsencode(folder)+b'/backup-\xff'
                if kind == 'not-directory':
                    with open(directory, 'wb') as stream:
                        stream.write(b'owned regular file')
                elif is_valid or kind in ('nodes-json-directory', 'nodes-json-full'):
                    os.mkdir(directory)
                row = {'expected_status': 0 if is_valid or kind == 'nodes-json-full' else 1, 'case': name, 'directory_hex': directory.hex(), 'topology_hex': fixture.nodes.hex()}
                for role in ('reference', 'candidate'):
                    if is_valid:
                        for entry in os.scandir(directory):
                            os.unlink(entry.path)
                    if kind in ('nodes-json-directory', 'nodes-json-full'):
                        for entry in os.scandir(directory):
                            if entry.is_dir(follow_symlinks=False):
                                os.rmdir(entry.path)
                            else:
                                os.unlink(entry.path)
                        nodes = directory+b'/nodes.json'
                        if kind == 'nodes-json-directory':
                            os.mkdir(nodes)
                        else:
                            os.symlink(b'/dev/full', nodes)
                    fixture.start()
                    env = {k: v for k, v in os.environb.items() if not k.startswith(b'REDISCLI_')
                           and k not in (b'FAKETTY', b'FAKETTY_WITH_PROMPT', b'LD_PRELOAD')}
                    env.update({b'LC_ALL': b'C', b'LANG': b'C', b'TERM': term.encode()})
                    argv = [b'--cluster', b'backup', b'127.0.0.1:'+str(fixture.port).encode(), directory]
                    if kind == 'lookup-uppercase-id':
                        argv = [b'--cluster', b'del-node', b'127.0.0.1:'+str(fixture.port).encode(), b'A'*40]
                    proc = subprocess.Popen([b'redis-cli', *argv], executable=os.fsencode(binaries[role]),
                                            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                            stderr=subprocess.PIPE, env=env)
                    expired = False
                    try:
                        out, err = proc.communicate(timeout=args.timeout)
                    except subprocess.TimeoutExpired:
                        expired = True
                        proc.kill()
                        out, err = proc.communicate(timeout=2)
                    wire = fixture.finish()
                    state = file_state(directory)
                    (folder/(role+'.stdout')).write_bytes(out)
                    (folder/(role+'.stderr')).write_bytes(err)
                    row[role] = dict(status=proc.returncode, timeout=expired, stdout_hex=out.hex(), stderr_hex=err.hex(),
                                     wire=wire, files=state)
                ref, cand = row['reference'], row['candidate']
                row['stream_tuple_equal'] = all(ref[k] == cand[k] for k in ('status', 'stdout_hex', 'stderr_hex'))
                row['stdout_equal'] = ref['stdout_hex'] == cand['stdout_hex']
                row['stderr_equal'] = ref['stderr_hex'] == cand['stderr_hex']
                row['file_state_equal'] = ref['files'] == cand['files']
                row['wire_equal'] = ref['wire']['commands_hex'] == cand['wire']['commands_hex']
                row['fixture_valid'] = all(not r['timeout'] and r['status'] >= 0 and not r['wire']['errors'] for r in (ref, cand))
                if is_valid:
                    for r in (ref, cand):
                        values = r['files']
                        r['file_assertions'] = (b'nodes.json'.hex() in values and
                            sum(bytes.fromhex(k).endswith(b'.rdb') and v.get('hex') == PAYLOAD.hex() for k, v in values.items()) == 1)
                if kind == 'missing':
                    for r in (ref, cand):
                        r['file_assertions'] = r['files'] == {}
                elif kind == 'not-directory':
                    for r in (ref, cand):
                        r['file_assertions'] = r['files'] == {'existing_regular_file': {
                            'hex': b'owned regular file'.hex(), 'size': len(b'owned regular file')}}
                if kind in ('nodes-json-directory', 'nodes-json-full'):
                    for r in (ref, cand):
                        values = r['files']
                        marker = {'directory': True} if kind == 'nodes-json-directory' else {'symlink_target_hex': b'/dev/full'.hex()}
                        r['file_assertions'] = (values.get(b'nodes.json'.hex()) == marker and
                            sum(bytes.fromhex(k).endswith(b'.rdb') and v.get('hex') == PAYLOAD.hex() for k, v in values.items()) == 1)
                row['expected_source_warning_fragments_hex'] = [v.hex() for v in fixture.expected_warning_fragments]
                source_stdout = bytes.fromhex(ref['stdout_hex'])
                row['source_warning_shape_valid'] = all(v in source_stdout for v in fixture.expected_warning_fragments)
                row['expected_source_json_fragments_hex'] = [v.hex() for v in expected_json_fragments]
                if expected_json_fragments:
                    source_json = bytes.fromhex(ref['files'].get(b'nodes.json'.hex(), {}).get('hex', ''))
                    row['source_serializer_shape_valid'] = all(fragment in source_json for fragment in expected_json_fragments)
                else:
                    row['source_serializer_shape_valid'] = True
                if kind == 'lookup-uppercase-id':
                    expected = (b'>>> Removing node '+b'A'*40+b' from cluster 127.0.0.1:'+str(fixture.port).encode()+
                                b'\n[ERR] No such node ID '+b'A'*40+b'\n')
                    row['source_serializer_shape_valid'] = (ref['stdout_hex'] == expected.hex() and
                        ref['stderr_hex'] == '' and ref['wire']['commands_hex'] ==
                        [[b'INFO'.hex()], [b'CLUSTER'.hex(), b'NODES'.hex()]] and ref['files'] == {})
                row['expected_status_equal'] = all(r['status'] == row['expected_status'] for r in (ref, cand))
                row['file_assertions_valid'] = all(r.get('file_assertions', True) for r in (ref, cand))
                rows.append(row)
                (folder/'result.json').write_text(json.dumps(row, indent=2))
                print(name, 'streams', row['stream_tuple_equal'], 'files', row['file_state_equal'],
                      'wire', row['wire_equal'], 'fixture', row['fixture_valid'], flush=True)
    finally:
        fixture.close()
    (root/'summary.json').write_text(json.dumps({'manifest': manifest, 'results': rows}, indent=2))
    return int(any(not all(r[key] for key in ('stream_tuple_equal', 'fixture_valid', 'file_state_equal',
                                              'wire_equal', 'expected_status_equal', 'file_assertions_valid', 'source_serializer_shape_valid', 'source_warning_shape_valid')) for r in rows))


if __name__ == '__main__':
    raise SystemExit(main())
