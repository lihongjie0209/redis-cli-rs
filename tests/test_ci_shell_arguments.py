"""Run the real native CI shell bodies with argument-recording stand-ins.

On macOS this uses the runner's actual Bash3.2, including nounset behavior.
No Rust build, executable smoke, install or network operation happens here.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import textwrap
import unittest


def body(name):
    workflow = (Path(__file__).resolve().parents[1] / '.github/workflows/ci.yml').read_text()
    section = workflow.split('      - name: ' + name + '\n', 1)[1].split('\n      - ', 1)[0]
    if '        run: |\n' in section:
        return textwrap.dedent(section.split('        run: |\n', 1)[1])
    return next(line.removeprefix('        run: ') for line in section.splitlines()
                if line.startswith('        run: '))


@unittest.skipIf(os.name == 'nt', 'Unix Bash3 portability; Windows MSYS paths are outside this stand-in fixture')
class NativeUnixShellArgumentTests(unittest.TestCase):
    def run_step(self, name, feature, runner):
        with tempfile.TemporaryDirectory(prefix='rcli CI arguments with spaces ') as directory:
            root = Path(directory)
            command_dir = root / 'commands'
            command_dir.mkdir()
            logger = root / 'logger.py'
            logger.write_text('import json, os, sys\n'
                              'with open(os.environ["RCLI_FAKE_COMMAND_LOG"], "a") as stream:\n'
                              '    stream.write(json.dumps(sys.argv[1:]) + "\\n")\n')
            for command in ('cargo', 'python'):
                stand_in = command_dir / command
                stand_in.write_text('#!/bin/sh\nexec "$RCLI_STUB_PYTHON" "$RCLI_STUB_LOGGER" '
                                    + command + ' "$@"\n')
                stand_in.chmod(0o755)
            log = root / 'commands.jsonl'
            environment = {**os.environ, 'PATH': str(command_dir) + os.pathsep + os.environ['PATH'],
                           'RCLI_STUB_PYTHON': sys.executable, 'RCLI_STUB_LOGGER': str(logger),
                           'RCLI_FAKE_COMMAND_LOG': str(log), 'FEATURE_SET': feature,
                           'BUILD_TARGET': 'target with spaces', 'RUNNER_OS': runner}
            result = subprocess.run(['bash', '--noprofile', '--norc', '-euo', 'pipefail', '-c', body(name)],
                                    cwd=root, env=environment, capture_output=True, timeout=15)
            self.assertEqual(result.returncode, 0, result.stderr.decode(errors='replace'))
            rows = [json.loads(line) for line in log.read_text().splitlines()]
            self.assertTrue(all(argument for row in rows for argument in row))
            return rows

    def test_release_commands_preserve_default_and_tls_selection(self):
        for feature in ('default', 'tls'):
            with self.subTest(feature=feature):
                rows = self.run_step('Native release tests and executable', feature, 'macOS')
                self.assertEqual([row[:2] for row in rows],
                                 [['cargo', 'test'], ['cargo', 'clippy'], ['cargo', 'build']])
                for row in rows:
                    self.assertEqual(row[row.index('--target') + 1], 'target with spaces')
                    selected = row[row.index('--features') + 1] if '--features' in row else 'default'
                    self.assertEqual(selected, feature)

    def test_smoke_optional_flags_and_binary_paths(self):
        for feature in ('default', 'tls'):
            for runner in ('Linux', 'macOS', 'Windows'):
                with self.subTest(feature=feature, runner=runner):
                    rows = self.run_step('Native executable smoke', feature, runner)
                    self.assertEqual(rows[0], ['python', '-m', 'unittest', 'discover', '-s', 'tests',
                                               '-p', 'test_platform_smoke.py'])
                    binary = 'target/target with spaces/release/redis-cli'
                    if runner == 'Windows':
                        binary += '.exe'
                    expected = ['python', 'tools/platform-smoke.py', '--candidate', binary,
                                '--artifacts', 'artifacts/native-smoke']
                    if feature == 'tls':
                        expected += ['--tls-feature', '--tls-assets', '.ci-tls-reference/tests/tls']
                    self.assertEqual(rows[1], expected)

    def test_certificate_generator_failure_cannot_be_hidden_by_later_success(self):
        for runner in ('Linux', 'Windows'):
            with self.subTest(runner=runner), tempfile.TemporaryDirectory(prefix='rcli generator gate ') as directory:
                root = Path(directory)
                (root / 'utils').mkdir()
                generator = root / 'utils/gen-test-certs.sh'
                generator.write_text('printf "%s" "${MSYS2_ARG_CONV_EXCL-}" > "$RCLI_DN_LOG"\n'
                                     'false\n'
                                     'printf "must not continue" > "$RCLI_LATE_LOG"\n')
                environment = {**os.environ, 'RUNNER_OS': runner,
                               'RCLI_DN_LOG': str(root / 'dn.txt'),
                               'RCLI_LATE_LOG': str(root / 'later.txt')}
                environment.pop('MSYS2_ARG_CONV_EXCL', None)
                result = subprocess.run(['bash', '--noprofile', '--norc', '-euo', 'pipefail', '-c',
                                         body('Generate private loopback TLS test assets')],
                                        cwd=root, env=environment, capture_output=True, timeout=15)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((root / 'later.txt').exists())
                self.assertEqual((root / 'dn.txt').read_text(), '/O=' if runner == 'Windows' else '')
