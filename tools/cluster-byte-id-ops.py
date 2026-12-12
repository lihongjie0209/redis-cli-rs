#!/usr/bin/env python3
"""Operational raw-byte node ID fixtures: Case3 first peer and empty del-node.

Pinned redis-cli.c:6942 first-peer, 5529 MoveSlot, 7908 lookup,
7938 FORGET/7951 RESET. Test-only owned fake peers; no real Redis mutation.
Existing repair/redirect tools are imported from hashed read-only snapshots.
No malformed indices, NUL, raw hosts or additional nonASCII fields.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess

PIN = '666220065b7cd5073fde6d176dbd278b510c263c'
RAW_B = b'b'*39+b'\xff'


def snap(source, dest, executable=False):
    shutil.copyfile(source, dest)
    dest.chmod(0o555 if executable else 0o444)
    return dict(source=str(source.resolve()), snapshot=str(dest),
                sha256=hashlib.sha256(dest.read_bytes()).hexdigest())


def encode(events):
    return [dict(endpoint=node, args_hex=[v.hex() for v in args]) for node, args in events]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path, required=True)
    parser.add_argument('--candidate-default', type=Path)
    parser.add_argument('--candidate-tls', type=Path)
    parser.add_argument('--repair-tool', type=Path, default=Path('/root/code/redis-cli-rs-testing/tools/cluster-repair-order.py'))
    parser.add_argument('--redirect-tool', type=Path, default=Path('/root/code/redis-cli-rs-testing/tools/redirect-regressions.py'))
    parser.add_argument('--artifacts', type=Path, required=True)
    parser.add_argument('--source-only', action='store_true')
    parser.add_argument('--scenario', choices=['case3', 'del-node', 'both'], default='both')
    parser.add_argument('--timeout', type=float, default=5)
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error('positive timeout required')
    if not args.source_only and (not args.candidate_default or not args.candidate_tls):
        parser.error('both candidate profiles required unless --source-only')
    root = args.artifacts.resolve()
    root.mkdir(parents=True, exist_ok=False)
    deps = root/'dependencies'
    deps.mkdir()
    manifest = dict(source_commit=PIN, raw_b_id_hex=RAW_B.hex(),
                    transport='plain TCP, default/TLS-feature are separate build profiles',
                    fixture_policy='owned synthetic acknowledgements; not real cluster mutation')
    manifest['dependencies'] = [snap(args.repair_tool, deps/'cluster-repair-order.py'),
                                snap(args.redirect_tool, deps/'redirect-regressions.py')]
    manifest['tool'] = snap(Path(__file__), root/'tool.snapshot.py')
    binaries = {'reference': snap(args.reference, root/'reference.binary', True)}
    if not args.source_only:
        for role, source in [('candidate-default', args.candidate_default), ('candidate-tls', args.candidate_tls)]:
            binaries[role] = snap(source, root/(role+'.binary'), True)
    manifest['binaries'] = binaries
    (root/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    spec = importlib.util.spec_from_file_location('byte_id_repair', deps/'cluster-repair-order.py')
    repair = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(repair)
    # In-memory test configuration only: imported files are never edited.
    repair.IDS['B'] = RAW_B

    class Peers(repair.Peers):
        def __init__(self, scenario):
            self.operation = scenario
            super().__init__('first-peer' if scenario == 'case3' else 'canonical')

        def start(self):
            super().start()
            if self.operation == 'del-node':
                self.raw_slots = []
                self.raw_targets = []
                self.open_slots = []
                self.imports = set()
            self.owner_id_hex = {name: repair.IDS['A'].hex() for name in self.names}
            self.forgotten = []
            self.reset_nodes = []

        def serve(self, name, conn):
            try:
                with conn, conn.makefile('rb') as stream:
                    conn.settimeout(2)
                    reader = repair.WireReader(stream)
                    while not self.stop.is_set():
                        reader.raw.clear()
                        command = repair.redirect.request(reader)
                        if command is None:
                            return
                        with self.lock:
                            self.wire[name].append(command)
                            self.raw_wire[name].append(bytes(reader.raw).hex())
                            self.events.append(dict(endpoint=name, args_hex=[v.hex() for v in command]))
                            upper = [v.upper() for v in command]
                            data = None
                            if upper == [b'INFO']:
                                data = b'# Server\r\nredis_version:8.0.0\r\ncluster_enabled:1\r\n'
                            elif upper == [b'CLUSTER', b'NODES']:
                                data = self.topology(name)
                            elif upper == [b'DBSIZE']:
                                response = b':0\r\n'
                            elif self.operation == 'case3' and upper == [b'CLUSTER', b'COUNTKEYSINSLOT', b'2']:
                                response = b':0\r\n'
                            elif self.operation == 'case3' and upper == [b'CLUSTER', b'GETKEYSINSLOT', b'2', b'10'] and name == 'A':
                                response = b'*0\r\n'
                            elif (self.operation == 'case3' and len(command) in (4, 5) and
                                  upper[:3] == [b'CLUSTER', b'SETSLOT', b'2'] and
                                  ((len(command) == 5 and upper[3] in (b'IMPORTING', b'MIGRATING', b'NODE')) or
                                   (len(command) == 4 and upper[3] == b'STABLE'))):
                                # Acknowledge well-formed synthetic commands, retaining even
                                # an incorrect peer ID verbatim; never alias it to an endpoint.
                                effect = upper[3].decode('ascii')
                                peer = command[4].hex() if len(command) == 5 else None
                                self.effects.append(dict(endpoint=name, slot=2, effect=effect, peer_hex=peer))
                                if effect == 'NODE':
                                    self.owner_id_hex[name] = peer
                                    self.imports.discard(name)
                                    if name == 'A':
                                        self.raw_slots = []
                                        self.raw_targets = []
                                        self.open_slots = []
                                elif effect == 'STABLE':
                                    self.imports.discard(name)
                                response = b'+OK\r\n'
                            elif self.operation == 'del-node' and len(command) == 3 and upper[:2] == [b'CLUSTER', b'FORGET'] and name == 'A':
                                self.forgotten.append(dict(endpoint=name, id_hex=command[2].hex()))
                                response = b'+OK\r\n'
                            elif self.operation == 'del-node' and upper == [b'CLUSTER', b'RESET', b'SOFT'] and name == 'B':
                                self.reset_nodes.append(name)
                                response = b'+OK\r\n'
                            else:
                                self.errors.append('unexpected '+name+' '+repr(command))
                                response = b'-ERR unexpected fixture command\r\n'
                            if data is not None:
                                response = b'$'+str(len(data)).encode()+b'\r\n'+data+b'\r\n'
                        conn.sendall(response)
            except (OSError, ValueError) as error:
                if not self.stop.is_set():
                    self.errors.append(name+': '+repr(error))

        def finish(self):
            value = super().finish()
            value.update(owner_id_hex=self.owner_id_hex, forgotten=self.forgotten,
                         reset_nodes=self.reset_nodes)
            return value

    def capture(peers, binary, folder, role):
        peers.start()
        initial = {n: peers.topology(n).hex() for n in peers.names}
        child = folder/(role+'.cwd')
        child.mkdir()
        env = {k: v for k, v in os.environb.items() if not k.startswith(b'REDISCLI_')
               and k not in (b'FAKETTY', b'FAKETTY_WITH_PROMPT', b'LD_PRELOAD')}
        env.update({b'LC_ALL': b'C', b'LANG': b'C', b'TERM': b'dumb'})
        argv = [b'redis-cli', b'--cluster', b'fix' if peers.operation == 'case3' else b'del-node',
                b'127.0.0.1:'+str(peers.ports['A']).encode(),
                b'--cluster-yes' if peers.operation == 'case3' else RAW_B]
        proc = subprocess.Popen(argv, executable=os.fsencode(binary), cwd=child,
                                stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE, env=env)
        expired = False
        try:
            out, err = proc.communicate(timeout=args.timeout)
        except subprocess.TimeoutExpired:
            expired = True
            proc.kill()
            out, err = proc.communicate(timeout=2)
        wire = peers.finish()
        record = dict(status=proc.returncode, timeout=expired, stdout_hex=out.hex(),
                      stderr_hex=err.hex(), wire=wire, initial_topology=initial,
                      child_files=[os.fsencode(p.name).hex() for p in child.iterdir()])
        for channel, data in [('stdout', out), ('stderr', err)]:
            (folder/(role+'.'+channel)).write_bytes(data)
        (folder/(role+'.json')).write_text(json.dumps(record, indent=2)+'\n')
        return record

    def expected(peers):
        metadata = [('A', [b'INFO']), ('A', [b'CLUSTER', b'NODES']),
                    ('B', [b'CLUSTER', b'NODES'])]
        if peers.operation == 'del-node':
            return metadata+[('A', [b'CLUSTER', b'FORGET', RAW_B]),
                             ('B', [b'CLUSTER', b'RESET', b'SOFT'])]
        metadata.append(('C', [b'CLUSTER', b'NODES']))
        metadata += [(n, [b'DBSIZE']) for n in peers.names]
        metadata += [(n, [b'CLUSTER', b'NODES']) for n in peers.names]
        counts = [(n, [b'CLUSTER', b'COUNTKEYSINSLOT', b'2']) for n in ('B', 'C', 'B', 'C')]
        return metadata+counts+repair.expected_first_peer_sequence()

    def valid(peers, record):
        wire = record['wire']
        out = bytes.fromhex(record['stdout_hex'])
        healthy = (record['status'] == 0 and not record['timeout'] and record['stderr_hex'] == '' and
                   not wire['errors'] and record['child_files'] == [] and
                   wire['events'] == encode(expected(peers)))
        if peers.operation == 'del-node':
            return (healthy and b'>>> Removing node '+RAW_B+b' from cluster ' in out and
                    b'>>> Sending CLUSTER RESET SOFT to the deleted node.\n' in out and
                    wire['forgotten'] == [dict(endpoint='A', id_hex=RAW_B.hex())] and wire['reset_nodes'] == ['B'])
        effects = [dict(endpoint=n, slot=2, effect=cmd[3].upper().decode('ascii'),
                        peer_hex=cmd[4].hex() if len(cmd) == 5 else None)
                   for n, cmd in repair.expected_first_peer_sequence() if cmd[1] == b'SETSLOT']
        return (healthy and b'M: '+RAW_B+b' 127.0.0.1:' in out and
                out.count(b'>>> Fixing open slot 2\n') == 1 and
                out.count(b'>>> Case 3: Moving slot 2 ') == 1 and
                wire['effects'] == effects and wire['remaining_open'] == [] and
                wire['remaining_importing_nodes'] == [] and
                wire['owner_id_hex'] == {n: RAW_B.hex() for n in peers.names})

    scenarios = ['case3', 'del-node'] if args.scenario == 'both' else [args.scenario]
    summary = dict(manifest=manifest, scenarios=[])
    failed = False
    for scenario in scenarios:
        folder = root/scenario
        folder.mkdir()
        peers = Peers(scenario)
        try:
            ref = capture(peers, binaries['reference']['snapshot'], folder, 'reference')
            repeat = capture(peers, binaries['reference']['snapshot'], folder, 'reference-self')
            source_valid = valid(peers, ref) and valid(peers, repeat)
            self_equal = ref == repeat
            result = dict(scenario=scenario, source_expectations_valid=source_valid,
                          reference_self_equal=self_equal, candidate_comparisons=[])
            print('SOURCE', scenario, source_valid, self_equal, flush=True)
            (folder/'source-summary.json').write_text(json.dumps(result, indent=2)+'\n')
            if not source_valid or not self_equal:
                result['held'] = 'unknown source shape; no candidate execution'
                failed = True
            else:
                for role in binaries:
                    if role == 'reference':
                        continue
                    candidate = capture(peers, binaries[role]['snapshot'], folder, role)
                    differences = [key for key in ref if ref[key] != candidate[key]]
                    row = dict(role=role, differences=differences,
                               strict_expectations_valid=valid(peers, candidate), passed=ref == candidate)
                    result['candidate_comparisons'].append(row)
                    failed |= not row['passed']
                    print(role, scenario, row, flush=True)
            summary['scenarios'].append(result)
        finally:
            peers.close()
    (root/'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
    print('ARTIFACTS', root, flush=True)
    return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
