"""Models/mocks only: no C compiler, oracle binary or real CLI execution."""
import copy
import importlib.util
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[1]


def module():
    spec=importlib.util.spec_from_file_location('posix_stdio',ROOT/'tools/posix-stdio-regressions.py');m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m


def source(m):
    return dict(status=0,posix_signal=None,timeout=False,stdout_hex=m.NOTICE.hex(),stderr_hex=m.READY.hex(),reader_errors=[],readers_stopped=True,failure=None,gate_ready=True,alive_before_release=True,held_stdout_hex='',hold_elapsed_ns=300_000_000,hold_while_alive=True)


def candidate(m):
    row=source(m);row.update(stdout_hex=m.FINAL.hex(),stderr_hex='',peer=dict(raw_hex=m.PING.hex(),trailing_client_hex='',errors=[],push_sent=True,inband_held_during_observation=True,released=True,response_sent=True,worker_stopped=True,forced_cleanup=False))
    return row


class PosixStdioGuards(unittest.TestCase):
    def test_literal_bytes_lengths_and_posix_status_only(self):
        m=module();self.assertEqual(m.NOTICE,b'notice\npayload\n');self.assertEqual(len(m.NOTICE),15);self.assertEqual(m.READY,b'READY\n');self.assertEqual(len(m.PING),14);self.assertEqual(m.FINAL,b'notice\npayload\nPONG\n');self.assertEqual(m.status_record(-13),{'status':-13,'posix_signal':13});self.assertNotIn('windows_dword',m.status_record(0))

    def test_capture_preserves_raw_bytes_and_reader_completion(self):
        m=module();capture=m.Capture(io.BytesIO(b'\0\xff\r\n'));capture.thread.join(1);self.assertEqual(capture.snapshot(),b'\0\xff\r\n');self.assertFalse(capture.thread.is_alive());self.assertEqual(capture.errors,[])

    def test_healthy_source_requires_all_observed_gates_and_exact_bytes(self):
        m=module();row=source(m);self.assertTrue(all(m.source_assertions(row).values()))
        mutations=(dict(status=-6,posix_signal=6),dict(timeout=True),dict(stdout_hex=b'notice\r\npayload\r\n'.hex()),dict(stderr_hex=b'READY\r\n'.hex()),dict(gate_ready=False),dict(alive_before_release=False),dict(hold_while_alive=False),dict(held_stdout_hex=b'n'.hex()),dict(hold_elapsed_ns=299_999_999),dict(readers_stopped=False),dict(reader_errors=['reader failed']))
        for change in mutations:
            with self.subTest(change=change):self.assertFalse(all(m.source_assertions(dict(row,**change)).values()))

    def test_candidate_gate_and_exact_full_wire_not_only_success_exit(self):
        m=module();row=candidate(m);self.assertTrue(all(m.candidate_assertions(row).values()))
        for change in (dict(held_stdout_hex=m.NOTICE.hex()),dict(stdout_hex=m.NOTICE.hex()),dict(stderr_hex=b'error\n'.hex()),dict(status=1),dict(readers_stopped=False)):
            with self.subTest(change=change):self.assertFalse(all(m.candidate_assertions(dict(row,**change)).values()))
        for change in (dict(raw_hex=(m.PING+b'extra').hex()),dict(trailing_client_hex='00'),dict(inband_held_during_observation=False),dict(errors=['unknown command']),dict(worker_stopped=False),dict(forced_cleanup=True)):
            changed=copy.deepcopy(row);changed['peer'].update(change)
            with self.subTest(change=change):self.assertFalse(all(m.candidate_assertions(changed).values()))

    def test_fragmented_ping_and_invalid_complete_request_models(self):
        m=module()
        class Connection:
            def __init__(self,value):self.stream=io.BytesIO(value)
            def recv(self,count):return self.stream.read(min(1,count))
        self.assertEqual(m.read_ping(Connection(m.PING)),m.PING)
        for value in (m.PING[:-1],m.PING.replace(b'PING',b'NOPE')):
            with self.assertRaises(ValueError):m.read_ping(Connection(value))

    def test_hash_mismatch_prevents_any_process_or_snapshot(self):
        m=module()
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);binary=root/'input';binary.write_bytes(b'model bytes')
            with patch.object(m.subprocess,'Popen') as spawn:
                with self.assertRaises(ValueError):m.freeze(binary,'0'*64,root/'snapshot')
                spawn.assert_not_called();self.assertFalse((root/'snapshot').exists())

    def test_identical_invalid_source_blocks_candidate(self):
        m=module();bad=source(m);bad.update(status=-6,posix_signal=6)
        with tempfile.TemporaryDirectory() as directory,patch.object(m,'observe_oracle',return_value=bad) as oracle,patch.object(m,'observe_candidate') as cli:
            summary=m.run_suite(Path('unused-oracle'),Path('unused-cli'),Path(directory));self.assertEqual(oracle.call_count,2);cli.assert_not_called();self.assertFalse(summary['source_valid']);self.assertFalse(summary['candidate_executed']);self.assertFalse(summary['all_passed'])

    def test_source_repeat_precedes_candidate_and_source_self_is_exact(self):
        m=module();events=[]
        def oracle(*args):events.append('source');return source(m)
        def cli(*args):events.append('candidate');return candidate(m)
        with tempfile.TemporaryDirectory() as directory,patch.object(m,'observe_oracle',side_effect=oracle),patch.object(m,'observe_candidate',side_effect=cli):
            summary=m.run_suite(Path('unused-oracle'),Path('unused-cli'),Path(directory));self.assertEqual(events,['source','source','candidate']);self.assertTrue(summary['source_valid']);self.assertTrue(summary['reference_self_equal']);self.assertTrue(summary['all_passed'])


if __name__=='__main__':unittest.main()
