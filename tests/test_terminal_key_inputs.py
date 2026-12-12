"""Strict guard checks for the Linux terminal source oracle."""
import importlib.util
from pathlib import Path
import unittest

spec=importlib.util.spec_from_file_location('terminal_key_inputs',Path(__file__).resolve().parents[1]/'tools/terminal-key-inputs.py')
module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)


class TerminalKeyInputGuards(unittest.TestCase):
    def test_fixed_scripts_and_command_expectations(self):
        self.assertEqual(module.CASES,{'delete':b'PINX\x7fG\r','home-end':b'ING\x01P\x05\r','kill-line':b'JUNK\x15PING\r'})
        self.assertEqual(module.EXPECTED_COMMANDS,[[b'COMMAND',b'DOCS'],[b'PING']])

    def test_exit_waits_for_new_prompt_after_pong(self):
        prompt=b'127.0.0.1:1234> '
        self.assertFalse(module.ready_for_exit(prompt+b'PONG\r\n',prompt))
        self.assertFalse(module.ready_for_exit(prompt,prompt))
        self.assertTrue(module.ready_for_exit(prompt+b'PONG\r\n'+prompt,prompt))

    def test_peer_rejects_extra_wrong_and_out_of_order_commands(self):
        self.assertEqual(module.response_for([b'COMMAND',b'DOCS'],0),b'%0\r\n')
        self.assertEqual(module.response_for([b'PING'],1),b'+PONG\r\n')
        for args,index in (([b'PING'],0),([b'PINXG'],1),([b'EXIT'],2),([b'PING'],2)):
            with self.assertRaises(ValueError):module.response_for(args,index)

    def test_exit_gate_needs_rendered_pong_not_prompt_or_wire_encoding(self):
        self.assertFalse(module.pong_visible(b'127.0.0.1:1234> PING\r\n'))
        self.assertFalse(module.pong_visible(b'PONG'))
        self.assertTrue(module.pong_visible(b'\r\nPONG\r\n'))


if __name__=='__main__':unittest.main()
