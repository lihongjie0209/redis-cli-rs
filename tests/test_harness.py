"""Regression for a fake HELLO map that crashed upstream cliSwitchProto.

The pinned CLI requires bulk-string HELLO keys, not RESP simple strings.
Reference-self equality must never accept equal fixture crashes.
"""
import importlib.util
import pathlib
import socket
import unittest

spec = importlib.util.spec_from_file_location('differential', pathlib.Path(__file__).resolve().parents[1] / 'tools/differential.py')
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)


class FixtureTests(unittest.TestCase):
    def test_equal_crashes_are_unhealthy(self):
        crash = ((b'', b'assertion failed', -6, False), [])
        self.assertFalse(diff.healthy_fixture([crash, crash]))
        timeout = ((b'', b'', -9, True), [])
        self.assertFalse(diff.healthy_fixture([timeout, timeout]))
        self.assertTrue(diff.healthy_fixture([((b'OK\n', b'', 0, False), [])]))

    def test_known_bignum_failure_is_not_a_crash(self):
        failure = ((b'', b'Unknown reply type: 13\n', 1, False), [])
        self.assertFalse(diff.healthy_fixture([failure]))
        self.assertTrue(diff.healthy_fixture([failure], expected_status=1))
        self.assertFalse(diff.healthy_fixture([((b'', b'', -6, False), [])], expected_status=1))
        self.assertTrue(diff.known_bignum_failure([failure]))
        self.assertFalse(diff.known_bignum_failure([((b'oops', b'Unknown reply type: 13\n', 1, False), [])]))
        self.assertFalse(diff.known_bignum_failure([((b'', b'other', 1, False), [])]))

    def test_auth_half_close_follows_complete_request(self):
        fixture = diff.Fixture(b'', auth_eof=True)
        try:
            with socket.create_connection(('127.0.0.1', fixture.port), timeout=1) as conn:
                diff.command(conn, [b'AUTH', b'pw'])
                self.assertEqual(conn.recv(1024), b'')
                conn.shutdown(socket.SHUT_WR)
        finally:
            fixture.close()
        self.assertEqual(fixture.commands, [[b'AUTH'.hex(), b'pw'.hex()]])
        self.assertEqual(fixture.errors, [])

    def test_blank_line_before_resp_pipeline_command(self):
        import io
        self.assertEqual(diff.request(io.BytesIO(b'\r\n*1\r\n$4\r\nPING\r\n')), [b'PING'])

    def test_signal_failure_requires_named_exact_expectation(self):
        spec = importlib.util.spec_from_file_location('failures', pathlib.Path(__file__).resolve().parents[1] / 'tools/process-failures.py')
        failures = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(failures)
        import signal
        expected = (b'', b'', -signal.SIGSEGV, False)
        self.assertTrue(failures.exact_known_failure(expected))
        self.assertFalse(failures.exact_known_failure((b'', b'', -signal.SIGABRT, False)))
        self.assertFalse(failures.exact_known_failure((b'', b'', -signal.SIGSEGV, True)))
        self.assertFalse(failures.exact_known_failure((b'noise', b'', -signal.SIGSEGV, False)))

    def test_reply_half_close_keeps_partial_frame_bytes(self):
        fixture = diff.Fixture(b'$5\r\nab', close_after_reply=True)
        try:
            with socket.create_connection(('127.0.0.1', fixture.port), timeout=1) as conn:
                diff.command(conn, [b'TEST'])
                stream = conn.makefile('rb')
                self.assertEqual(stream.read(), b'$5\r\nab')
                conn.shutdown(socket.SHUT_WR)
                stream.close()
        finally:
            fixture.close()
        self.assertEqual(fixture.errors, [])

    def test_controlled_sigpipe_disposition_is_explicit(self):
        import signal
        default = diff.run('/bin/sh', ['-c', 'kill -PIPE $$; printf alive'], b'', 1)
        controlled = diff.run('/bin/sh', ['-c', 'kill -PIPE $$; printf alive'], b'', 1, restore_signals=False)
        self.assertEqual(default, (b'', b'', -signal.SIGPIPE, False))
        self.assertEqual(controlled, (b'alive', b'', 0, False))

    def test_ldb_restart_failure_is_named_and_bounded(self):
        import signal
        spec = importlib.util.spec_from_file_location('ldb', pathlib.Path(__file__).resolve().parents[1] / 'tools/ldb-regressions.py')
        ldb = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(ldb)
        observed = (b'Lua debugging session started, please use:\n\n(integer) 8\n', b'free(): invalid pointer\n', -signal.SIGABRT, False)
        self.assertTrue(ldb.known_restart_failure(observed))
        self.assertTrue(ldb.known_restart_failure((observed[0], b'free(): double free detected in tcache 2\n', observed[2], False)))
        self.assertFalse(ldb.known_restart_failure((observed[0], b'other', observed[2], False)))
        self.assertFalse(ldb.known_restart_failure((observed[0], observed[1], -signal.SIGSEGV, False)))
        self.assertFalse(ldb.known_restart_failure((observed[0], observed[1], observed[2], True)))

    def test_ldb_disconnect_state_matches_reference(self):
        spec = importlib.util.spec_from_file_location('ldb', pathlib.Path(__file__).resolve().parents[1] / 'tools/ldb-regressions.py')
        ldb = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(ldb)
        for name in ('quit-active', 'eof-active', 'continue', 'abort-after-write'):
            self.assertEqual(ldb.expected_state('--ldb-sync-mode', name), ['31', '73616d706c65'])
            self.assertEqual(ldb.expected_state('--ldb', name), [None, None])
        self.assertEqual(ldb.expected_state('--ldb-sync-mode', 'abort-before-write'), [None, None])

    def test_fixture_idle_budget_exceeds_stat_sleep(self):
        import time
        fixture = diff.Fixture(b'+OK\r\n', idle_timeout=2)
        try:
            with socket.create_connection(('127.0.0.1', fixture.port), timeout=2) as conn:
                time.sleep(1.1)
                diff.command(conn, [b'INFO'])
                self.assertEqual(conn.recv(1024), b'+OK\r\n')
        finally:
            fixture.close()
        self.assertEqual(fixture.errors, [])

    def test_hello_bulk_key(self):
        fixture = diff.Fixture(b'+OK\r\n')
        try:
            with socket.create_connection(('127.0.0.1', fixture.port), timeout=1) as conn:
                diff.command(conn, [b'HELLO', b'3'])
                self.assertEqual(conn.recv(1024), b'%1\r\n$5\r\nproto\r\n:3\r\n')
                diff.command(conn, [b'TEST'])
                self.assertEqual(conn.recv(1024), b'+OK\r\n')
        finally:
            fixture.close()
        self.assertEqual(fixture.errors, [])


class OverlayTests(unittest.TestCase):
    def test_original_log_exception_is_failure_evidence(self):
        spec = importlib.util.spec_from_file_location('upstream_runner', pathlib.Path(__file__).resolve().parents[1] / 'tools/run-upstream-tests.py')
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        self.assertEqual(runner.log_counts('[ok]: a\n[err]: b\n*** [err]: b (summary repeat)\n[exception]: Executing test client: bad\n[skip]: c\n'), {'original_ok_count': 1, 'original_error_count': 1, 'original_exception_count': 1, 'original_skip_count': 1})

    def test_binary_snapshot_survives_parent_rebuild(self):
        import tempfile
        spec = importlib.util.spec_from_file_location('upstream_runner', pathlib.Path(__file__).resolve().parents[1] / 'tools/run-upstream-tests.py')
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source = root / 'parent-cli'
            source.write_bytes(b'original')
            source.chmod(0o755)
            snapshot, digest = runner.snapshot_binary(source, root / 'binaries', 'redis-cli')
            source.write_bytes(b'rebuild')
            self.assertEqual(snapshot.read_bytes(), b'original')
            import hashlib
            self.assertEqual(digest, hashlib.sha256(b'original').hexdigest())
            self.assertTrue(snapshot.stat().st_mode & 0o111)

    def test_tls_asset_copy_isolated_from_cached_fixture(self):
        import tempfile
        spec = importlib.util.spec_from_file_location('upstream_runner', pathlib.Path(__file__).resolve().parents[1] / 'tools/run-upstream-tests.py')
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source = root / 'cached'
            source.mkdir()
            (source / 'ca.crt').write_bytes(b'fixture')
            runner.stage_tls_assets(source, root / 'overlay/tests/tls')
            (root / 'overlay/tests/tls/ca.crt').write_bytes(b'changed')
            self.assertEqual((source / 'ca.crt').read_bytes(), b'fixture')

    def test_preparation_timeout_cleans_owned_children(self):
        import tempfile
        import subprocess
        import sys
        import time
        spec = importlib.util.spec_from_file_location('upstream_runner', pathlib.Path(__file__).resolve().parents[1] / 'tools/run-upstream-tests.py')
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        child = 'import time; time.sleep(0.5); open("marker", "w").write("alive")'
        code = 'import subprocess,sys,time; subprocess.Popen([sys.executable, "-c", ' + repr(child) + ']); time.sleep(30)'
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            with self.assertRaises(subprocess.TimeoutExpired):
                runner.run_preparation([sys.executable, '-c', code], root, root / 'prep.log', 0.1)
            time.sleep(0.7)
            self.assertFalse((root / 'marker').exists())

    def test_controller_port_reserves_cluster_bus_offset(self):
        spec = importlib.util.spec_from_file_location('upstream_runner', pathlib.Path(__file__).resolve().parents[1] / 'tools/run-upstream-tests.py')
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        self.assertTrue(runner.valid_baseport(55111))
        self.assertTrue(runner.valid_baseport(55535))
        self.assertFalse(runner.valid_baseport(56111))
        self.assertFalse(runner.valid_baseport(0))

    def test_differential_repoints_inputs_to_immutable_snapshots(self):
        import argparse
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            source = root / 'source-executable'
            source.write_bytes(b'before-build')
            source.chmod(0o755)
            opts = argparse.Namespace(reference=str(source), candidate=str(source), server=str(source))
            manifest = diff.freeze_inputs(opts, root / 'artifacts')
            source.write_bytes(b'after-build')
            for role in ('reference', 'candidate', 'server'):
                passed_path = pathlib.Path(getattr(opts, role))
                self.assertNotEqual(passed_path, source)
                self.assertEqual(passed_path.read_bytes(), b'before-build')
                self.assertEqual(manifest[role]['snapshot'], str(passed_path))

    def test_only_arguments_preserve_selectors(self):
        spec = importlib.util.spec_from_file_location('upstream_runner', pathlib.Path(__file__).resolve().parents[1] / 'tools/run-upstream-tests.py')
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        self.assertEqual(runner.only_arguments(['Status reply', '/Non-interactive.*']), ['--only', 'Status reply', '--only', '/Non-interactive.*'])
        self.assertEqual(runner.only_arguments([]), [])

    def test_short_overlay_socket_budget(self):
        import os
        import shutil
        spec = importlib.util.spec_from_file_location('upstream_runner', pathlib.Path(__file__).resolve().parents[1] / 'tools/run-upstream-tests.py')
        runner = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(runner)
        overlay = runner.create_overlay()
        try:
            self.assertLess(len(os.fsencode(overlay / 'tests/tmp/server.9999999999.999999/socket')), 108)
            self.assertEqual(overlay.parent, pathlib.Path('/tmp'))
        finally:
            shutil.rmtree(overlay)


if __name__ == '__main__':
    unittest.main()

class ReplicationStageTests(unittest.TestCase):
    def test_zero_header_enters_marker_mode_not_success(self):
        stage_spec = importlib.util.spec_from_file_location('replication_stage', pathlib.Path(__file__).resolve().parents[1] / 'tools/replication-stage-regressions.py')
        stage = importlib.util.module_from_spec(stage_spec)
        stage_spec.loader.exec_module(stage)
        for case in stage.cases():
            if case['name'] in ('header-zero', 'header-empty-numeric', 'header-eof-short'):
                self.assertEqual(stage.expected_status(case), 1)

    def test_header_limit_preserves_unconsumed_body(self):
        stage_spec = importlib.util.spec_from_file_location('replication_stage', pathlib.Path(__file__).resolve().parents[1] / 'tools/replication-stage-regressions.py')
        stage = importlib.util.module_from_spec(stage_spec)
        stage_spec.loader.exec_module(stage)
        self.assertEqual(stage.expected_stdout({'name': 'header-limit'}), b'\nrest')
        self.assertEqual(stage.expected_stdout({'name': 'header-limit-before-lf'}), b'rest')

class HandshakeTests(unittest.TestCase):
    def test_continuing_tool_wire_is_not_ordinary_command_shape(self):
        path = pathlib.Path(__file__).resolve().parents[1] / 'tools/handshake-regressions.py'
        module_spec = importlib.util.spec_from_file_location('handshake', path)
        module = importlib.util.module_from_spec(module_spec)
        module_spec.loader.exec_module(module)
        self.assertEqual(module.tool_requests('scan', b''), [[b'SCAN', b'0', b'COUNT', b'10']])
        self.assertEqual(module.tool_requests('stat', b''), [[b'CONFIG', b'GET', b'databases'], [b'INFO']])


class InitialPushTests(unittest.TestCase):
    def test_fixture_push_precedes_bulk_key_hello_map(self):
        push = b'>2\r\n$3\r\nfoo\r\n:1\r\n'
        fixture = diff.Fixture(b'+PONG\r\n', hello_prefix=push)
        try:
            with socket.create_connection(('127.0.0.1', fixture.port), timeout=1) as conn:
                diff.command(conn, [b'HELLO', b'3'])
                stream = conn.makefile('rb')
                expected = push + b'%1\r\n$5\r\nproto\r\n:3\r\n'
                self.assertEqual(stream.read(len(expected)), expected)
        finally:
            fixture.close()
        self.assertEqual(fixture.errors, [])

class FailureArtifactTests(unittest.TestCase):
    def test_fixture_reset_preserves_child_diagnostics(self):
        import json
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            diff.persist_observation(root, 'candidate', (b'', b'assertion\n', -6, False), [], ['connection reset'])
            self.assertEqual((root / 'candidate.stderr').read_bytes(), b'assertion\n')
            record = json.loads((root / 'candidate.json').read_text())
            self.assertEqual(record['status'], -6)
            self.assertEqual(record['fixture_errors'], ['connection reset'])

class InfoFallbackTests(unittest.TestCase):
    def test_missing_version_differs_from_info_error(self):
        path = pathlib.Path(__file__).resolve().parents[1] / 'tools/help-metadata-regressions.py'
        module_spec = importlib.util.spec_from_file_location('metadata_edge', path)
        module = importlib.util.module_from_spec(module_spec)
        module_spec.loader.exec_module(module)
        self.assertNotEqual(module.expected_output_digest('info-missing-version'), module.expected_output_digest('info-error'))
        self.assertEqual(module.expected_output_digest('info-eof'), module.expected_output_digest('info-error'))

class TlsClusterNetworkTests(unittest.TestCase):
    def test_actual_cluster_bus_matches_owned_advertised_port(self):
        path = pathlib.Path(__file__).resolve().parents[1] / 'tools/tls-cluster-smoke.py'
        module_spec = importlib.util.spec_from_file_location('tls_cluster', path)
        module = importlib.util.module_from_spec(module_spec)
        module_spec.loader.exec_module(module)
        lines = module.network_config(60000, 21001)
        self.assertIn('port 0', lines)
        self.assertIn('tls-port 60000', lines)
        self.assertIn('cluster-port 21001', lines)
        self.assertIn('cluster-announce-bus-port 21001', lines)

class OrderedClusterSourceTests(unittest.TestCase):
    def test_each_nonempty_direction_contributes_source_error(self):
        path = pathlib.Path(__file__).resolve().parents[1] / 'tools/cluster-ordered-regressions.py'
        module_spec = importlib.util.spec_from_file_location('ordered_cluster', path)
        module = importlib.util.module_from_spec(module_spec)
        module_spec.loader.exec_module(module)
        self.assertEqual(module.source_error_count([(b'2', b'B')], [(b'3', b'C')]), 2)
        self.assertEqual(module.source_error_count([(b'2tail', b'B')], []), 1)

class RepairSourceWireTests(unittest.TestCase):
    def test_nonowner_is_counted_in_both_source_passes(self):
        path = pathlib.Path(__file__).resolve().parents[1] / 'tools/cluster-repair-order.py'
        module_spec = importlib.util.spec_from_file_location('repair_order', path)
        module = importlib.util.module_from_spec(module_spec)
        module_spec.loader.exec_module(module)
        self.assertEqual(module.expected_nonowner_counts(), [7, 7, 2, 2])

class Case3SourceWireTests(unittest.TestCase):
    def test_source_sets_slot_operation_case_is_preserved(self):
        path = pathlib.Path(__file__).resolve().parents[1] / 'tools/cluster-repair-order.py'
        module_spec = importlib.util.spec_from_file_location('case3_repair', path)
        module = importlib.util.module_from_spec(module_spec)
        module_spec.loader.exec_module(module)
        sequence = module.expected_first_peer_sequence()
        self.assertEqual(sequence[0][1][3], b'importing')
        self.assertEqual(sequence[1][1][3], b'migrating')
        self.assertEqual(sequence[3][1][3], b'node')
        self.assertEqual(sequence[-1][1][3], b'STABLE')

class ManagerHostIsolationTests(unittest.TestCase):
    def test_unknown_nss_providers_block_before_host_probe(self):
        path = pathlib.Path(__file__).resolve().parents[1] / 'tools/cluster-host-bytes.py'
        module_spec = importlib.util.spec_from_file_location('host_bytes', path)
        module = importlib.util.module_from_spec(module_spec)
        module_spec.loader.exec_module(module)
        self.assertTrue(module.namespace_contained_nss([b'files', b'dns']))
        self.assertFalse(module.namespace_contained_nss([b'files', b'mdns4_minimal', b'dns', b'mymachines']))
        self.assertFalse(module.namespace_contained_nss([]))

class PrivateNssMountGuardTests(unittest.TestCase):
    def module(self):
        path = pathlib.Path(__file__).resolve().parents[1] / 'tools/cluster-host-bytes.py'
        spec = importlib.util.spec_from_file_location('private_nss_host', path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    def test_files_only_changes_exactly_one_hosts_line(self):
        module = self.module()
        original = b'passwd: files systemd\r\nhosts: files dns\r\nnetworks: files\r\n'
        self.assertEqual(module.files_only_nss(original), b'passwd: files systemd\r\nhosts: files\r\nnetworks: files\r\n')
        with self.assertRaises(RuntimeError):
            module.files_only_nss(b'hosts: files\nhosts: dns\n')

    def test_shared_descendant_blocks_before_any_bind(self):
        from unittest.mock import patch
        from types import SimpleNamespace
        import tempfile
        module = self.module()
        mountinfo = b'1 0 8:1 / / rw - ext4 /dev/root rw\n2 1 0:2 / /run rw shared:9 - tmpfs tmpfs rw\n'
        with tempfile.TemporaryDirectory() as tmp, patch.object(module.os, 'readlink', return_value='mnt:new'), patch.object(module.Path, 'read_bytes', return_value=mountinfo), patch.object(module.subprocess, 'run') as run:
            with self.assertRaises(RuntimeError):
                module.prepare_private_nss(SimpleNamespace(origin_mntns='mnt:old'), pathlib.Path(tmp))
            self.assertEqual([call.args[0] for call in run.call_args_list], [['mount', '--make-rprivate', '/']])

    def test_unchanged_mount_namespace_blocks_all_mounts(self):
        from unittest.mock import patch
        from types import SimpleNamespace
        import tempfile
        module = self.module()
        with tempfile.TemporaryDirectory() as tmp, patch.object(module.os, 'readlink', return_value='mnt:same'), patch.object(module.subprocess, 'run') as run:
            with self.assertRaises(RuntimeError):
                module.prepare_private_nss(SimpleNamespace(origin_mntns='mnt:same'), pathlib.Path(tmp))
            run.assert_not_called()

    def test_dangling_nscd_socket_symlink_is_not_absent(self):
        import tempfile
        module = self.module()
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp) / 'socket'
            self.assertEqual(module.path_status(path)['status'], 'absent')
            path.symlink_to(pathlib.Path(tmp) / 'missing-target')
            self.assertEqual(module.path_status(path)['status'], 'present')

    def test_readonly_command_success_is_not_proof_of_readonly_mount(self):
        from unittest.mock import patch
        from types import SimpleNamespace
        import tempfile
        module = self.module()
        mountinfo = b'1 0 8:1 / / rw - ext4 /dev/root rw\n'
        original = b'passwd: files\nhosts: files dns\n'
        def read(path):
            if str(path) == '/proc/self/mountinfo':
                return mountinfo
            if str(path) == '/etc/nsswitch.conf':
                return original if run.call_count < 2 else module.files_only_nss(original)
            raise AssertionError(str(path))
        with tempfile.TemporaryDirectory() as tmp, patch.object(module.os, 'readlink', return_value='mnt:new'), patch.object(module.subprocess, 'run') as run, patch.object(module.Path, 'read_bytes', read), patch.object(module.os, 'statvfs', return_value=SimpleNamespace(f_flag=0)):
            with self.assertRaises(RuntimeError):
                module.prepare_private_nss(SimpleNamespace(origin_mntns='mnt:old'), pathlib.Path(tmp))
            self.assertEqual(len(run.call_args_list), 3)

    def test_nscd_failure_prevents_cli_spawn(self):
        from unittest.mock import patch
        module = self.module()
        with patch.object(module, 'check_nscd', side_effect=RuntimeError('socket present')), patch.object(module.subprocess, 'Popen') as spawn:
            with self.assertRaises(RuntimeError):
                module.execute('/unused', b'h-\xff:1', 1, pathlib.Path('/unused/case'), 'reference')
            spawn.assert_not_called()

class PrivateHostsBackupGuardTests(unittest.TestCase):
    def module(self):
        path = pathlib.Path(__file__).resolve().parents[1] / 'tools/cluster-host-backup.py'
        spec = importlib.util.spec_from_file_location('private_hosts_backup', path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    def test_mapping_preserves_original_and_rejects_alias_or_unsafe_label(self):
        module = self.module()
        original = b'127.0.0.1 localhost'
        self.assertEqual(module.private_hosts(original), original + b'\n127.0.0.1 h-\xff\n')
        for label in (b'h\0x', b'h/x', b'h x'):
            with self.assertRaises(RuntimeError):
                module.private_hosts(original, label)
        with self.assertRaises(RuntimeError):
            module.private_hosts(b'127.0.0.1 h-\xff\n')

    def test_second_bind_requires_private_propagation(self):
        from unittest.mock import patch
        from types import SimpleNamespace
        import tempfile
        module = self.module()
        with tempfile.TemporaryDirectory() as tmp, patch.object(module.Path, 'read_bytes', return_value=b'shared'), patch.object(module.subprocess, 'run') as run:
            with self.assertRaises(RuntimeError):
                module.bind_hosts(pathlib.Path(tmp), SimpleNamespace(private_mounts=lambda value: False))
            run.assert_not_called()

    def test_second_bind_requires_kernel_readonly_proof(self):
        from unittest.mock import patch
        from types import SimpleNamespace
        import tempfile
        module = self.module()
        original = b'127.0.0.1 localhost\n'
        def read(path):
            if str(path) == '/proc/self/mountinfo':
                return b'private'
            if str(path) == '/etc/hosts':
                return original if run.call_count == 0 else module.private_hosts(original)
            raise AssertionError(str(path))
        with tempfile.TemporaryDirectory() as tmp, patch.object(module.Path, 'read_bytes', read), patch.object(module.subprocess, 'run') as run, patch.object(module.os, 'statvfs', return_value=SimpleNamespace(f_flag=0)):
            with self.assertRaises(RuntimeError):
                module.bind_hosts(pathlib.Path(tmp), SimpleNamespace(private_mounts=lambda value: True))
            self.assertEqual(len(run.call_args_list), 2)

class HostGrammarSelectionTests(unittest.TestCase):
    def test_explicit_group_preserves_default_and_raw_grammar(self):
        spec = importlib.util.spec_from_file_location('host_selection', pathlib.Path(__file__).resolve().parents[1] / 'tools/cluster-host-bytes.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        self.assertEqual(module.cases_for_group('default'), {'raw-manager-host': b'h-\xff:1', 'ascii-closed-control': b'127.0.0.1:1'})
        self.assertEqual(module.cases_for_group('address-grammar'), {'comma-in-host': b'h,tail:1', 'comma-before-last-colon': b'h:1,tail:2', 'ascii-closed-control': b'127.0.0.1:1'})
        with self.assertRaises(ValueError):
            module.cases_for_group('unknown')
