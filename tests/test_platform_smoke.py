"""Cross-platform smoke guards; no external services or production edits."""
import importlib.util
import io
from pathlib import Path
import unittest

spec=importlib.util.spec_from_file_location('platform_smoke',Path(__file__).resolve().parents[1]/'tools/platform-smoke.py');module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)


class Fragmented(io.BytesIO):
    def read(self,count=-1):return super().read(min(count,1))


class PlatformSmokeGuards(unittest.TestCase):
    def test_binary_resp_lengths_and_fragmented_reads(self):
        expected=[b'ECHO',b'a\0\xff\r\n']
        wire=module.encode(expected)
        self.assertIn(b'$5\r\na\0\xff\r\n\r\n',wire)
        self.assertEqual(module.request(Fragmented(wire)),expected)

    def test_truncated_and_invalid_resp_fail(self):
        for wire in (b'*2\r\n$4\r\nECHO\r\n$3\r\nx',b'*1\r\n$4\r\nPINGxx',b'+PING\r\n',b'*3\r\n'):
            with self.assertRaises(ValueError):module.request(io.BytesIO(wire))

    def test_native_windows_dword_is_never_a_signal(self):
        self.assertEqual(module.native_status(-1073741819,'nt'),{'raw_returncode':-1073741819,'windows_dword':3221225477,'unix_signal':None})
        self.assertEqual(module.native_status(-13,'posix')['unix_signal'],13)
        self.assertFalse(module.passed_status(0,True));self.assertFalse(module.passed_status(1,False));self.assertTrue(module.passed_status(0,False))

    def test_case_bytes_and_exact_output_no_newline_normalization(self):
        args,data,expected,out=module.case_spec('stdin-echo')
        self.assertEqual(data,b'\0\xffstdin\r\nlast');self.assertEqual(expected,[b'ECHO',data]);self.assertEqual(out,data+b'\n')
        self.assertFalse(module.output_valid('ping',b'PONG\r\n',b'PONG\n',False))
        self.assertFalse(module.output_valid('help',b'Usage: redis-cli\n',None,False))
        self.assertEqual(module.VERSION,b'redis-cli 255.255.255 (git:66622006)\n')

    def test_deadline_kills_owned_process_and_stays_failed_even_with_zero_code(self):
        import subprocess
        import tempfile
        from unittest.mock import patch, MagicMock
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);binary=root/'frozen';binary.write_bytes(b'fixture')
            proc=MagicMock();proc.returncode=0;proc.poll.return_value=0
            proc.communicate.side_effect=[subprocess.TimeoutExpired('owned',.01),(b'',b'')]
            with patch.object(module.subprocess,'Popen',return_value=proc):
                result=module.run_case(binary,'version',root,'timeout',False,.01,module.digest(b'fixture'))
            proc.kill.assert_called_once();self.assertTrue(result['timeout'])
            self.assertFalse(result['assertions']['native_status_zero']);self.assertFalse(result['passed'])

    def test_tls_is_explicit_and_default_five_are_unchanged(self):
        self.assertEqual(module.selected_cases(None,False),module.CASES)
        self.assertEqual(module.selected_cases(None,True),module.CASES)
        self.assertEqual(module.selected_cases(Path('assets'),True),module.CASES+('tls-ping','tls-binary-echo'))
        with self.assertRaises(ValueError):module.selected_cases(Path('assets'),False)
        self.assertEqual(module.case_spec('tls-binary-echo'),module.case_spec('binary-echo'))

    def test_tls_evidence_cannot_accept_plaintext_missing_or_wrong_sni(self):
        self.assertFalse(module.tls_evidence_valid(None))
        self.assertFalse(module.tls_evidence_valid({'version':None,'sni':'localhost'}))
        self.assertFalse(module.tls_evidence_valid({'version':'TLSv1.3','sni':'server'}))
        self.assertTrue(module.tls_evidence_valid({'version':'TLSv1.3','sni':'localhost'}))

    def test_missing_explicit_assets_fail_without_generating_or_binding(self):
        import tempfile
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as directory, patch.object(module.socket,'socket') as bind:
            with self.assertRaises(ValueError):module.tls_asset_manifest(Path(directory))
            bind.assert_not_called();self.assertEqual(list(Path(directory).iterdir()),[])

    def test_unexpected_peer_command_is_retained_as_failure(self):
        import socket
        peer=module.Peer([b'PING'],.5);peer.start()
        with socket.create_connection(('127.0.0.1',peer.port),timeout=.5) as client:
            client.sendall(module.encode([b'NOPE']));client.shutdown(socket.SHUT_WR)
            self.assertEqual(client.recv(100),b'')
        wire=peer.finish();self.assertEqual(wire['commands_hex'],[[b'NOPE'.hex()]]);self.assertTrue(wire['errors']);self.assertTrue(wire['thread_stopped'])


if __name__=='__main__':unittest.main()
