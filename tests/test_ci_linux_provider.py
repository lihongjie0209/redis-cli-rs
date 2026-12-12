"""Exercise the actual inline CI parser using observed dpkg ownership records."""
import ast
from pathlib import Path
import re
import textwrap
import unittest


def parser():
    workflow = (Path(__file__).resolve().parents[1] / '.github/workflows/ci.yml').read_text()
    step = workflow.split('      - name: Stage explicit Linux OpenSSL notices\n', 1)[1]
    script = step.split("          python3 - <<'PY'\n", 1)[1].split('          PY\n', 1)[0]
    tree = ast.parse(textwrap.dedent(script))
    function = next(node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == 'owners_for')
    namespace = {'re': re}
    exec(compile(ast.Module(body=[function], type_ignores=[]), '<actual CI owners_for>', 'exec'), namespace)
    return namespace['owners_for']


class LinuxProviderOwnershipTests(unittest.TestCase):
    def test_shared_multiarch_copyright_has_two_package_owners(self):
        path = '/usr/share/doc/libssl3t64/copyright'
        rows = ['libssl3t64:i386, libssl3t64:amd64: ' + path]
        self.assertEqual(parser()(rows, path), ['libssl3t64:i386', 'libssl3t64:amd64'])

    def test_single_archive_owner_and_unrelated_path(self):
        path = '/usr/lib/x86_64-linux-gnu/libssl.a'
        self.assertEqual(parser()(['other: /unrelated', 'libssl-dev:amd64: ' + path], path),
                         ['libssl-dev:amd64'])

    def test_ambiguous_missing_and_invalid_claims_fail(self):
        path = '/usr/include/openssl/opensslv.h'
        for rows in ([], ['pkg: /other'], ['one: ' + path, 'two: ' + path],
                     ['pkg, pkg: ' + path], ['bad*owner: ' + path], [': ' + path]):
            with self.subTest(rows=rows), self.assertRaises(SystemExit):
                parser()(rows, path)
