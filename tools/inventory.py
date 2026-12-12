#!/usr/bin/env python3
"""Inventory pinned CLI tests/options without copying generated documentation."""
import json
import pathlib
import re
import subprocess

root = pathlib.Path(__file__).resolve().parents[1]
pin = json.loads((root / 'docs/reference.json').read_text())
sha = pin['commit']
def source(path):
    return subprocess.check_output(['git', '-C', pin['source'], 'show', sha + ':' + path]).decode()

text = source('src/redis-cli.c')
# Literal option comparisons include undocumented aliases and cluster flags.
options = sorted(set(re.findall(r'"(--?[A-Za-z0-9][A-Za-z0-9_-]*)"', text)))
lines = ['# CLI coverage ledger', '', f'Reference: `{sha}`. Source: `/root/code/redis` (read-only).', '',
         'This is an inventory, not a full compatibility claim. Every row starts as a gap unless a concrete test mapping is listed. TLS is disabled in this reference build; TLS arguments and rejection behavior still require coverage.', '',
         '## Complete literal options inventory', '',
         'Extracted from all option literals in pinned `src/redis-cli.c`, including undocumented aliases and cluster-manager flags. A listed flag may be compile-time gated; presence does not imply support in the Rust candidate.', '',
         '| Option | Validation status |', '|---|---|']
covered = {'--help','--version','--raw','--no-raw','--csv','--json','--quoted-json','--quoted-input','-d','-D','-x','-X','-r','-h','-p','-s'}
for option in options:
    lines.append(f'| `{option}` | ' + ('Partial differential cases; edge cases remain gaps' if option in covered else 'GAP: no executable differential coverage yet') + ' |')
lines += ['', '## Modes and behavioral gaps', '',
          '| Mode | Status |', '|---|---|',
          '| Redirected command / binary arguments / stdin -x and -X | Executable partial coverage |',
          '| Standard/raw/CSV/JSON/quoted JSON/custom delimiters | Every deterministic fixture reply across every mode |',
          '| Command stdout PTY with separate stderr | `--pty` entry point; stdin is a pipe |',
          '| Fully interactive stdin PTY, hints, completion, history, signals | GAP |',
          '| Real isolated Redis / sorted key+DUMP state | Executable partial coverage; other state effects GAP |',
          '| AUTH/URI | Eight real URI regressions; ACL variants beyond default user remain GAP |',
          '| RESP negotiation/reconnect | GAP (fixture supports handshake, not assertions for every path) |',
          '| Cluster redirect and cluster manager | GAP: requires isolated multi-node topology |',
          '| Scan, bigkeys, memkeys, keystats, hotkeys | GAP |',
          '| Latency, stat, replica, RDB, functions-RDB, pipe, LDB/eval | GAP; nondeterminism requires semantic assertions |',
          '| Pubsub/tracking pushes | Deterministic push fixture only; asynchronous ordering GAP |',
          '| Malformed protocol/connection errors/timeouts | GAP |',
          '', '## Upstream migration inventory', '',
          'Read the pinned integration, cluster, support and hint files. The support helper strips trailing newlines; this harness preserves them. No server-engine tests count as CLI coverage. Pure rendering assertions are being migrated by the protocol agent; these external tests remain independent.', '',
          'Integration mappings: lines 378–393 → `real-repl-quotes`, `real-repl-invalid`, `real-repl-adjacent`; lines 496–510 and 607–621 → `real-stdin-binary`, `real-stdin-tag`; lines 587–594 → `real-quoted-input`; lines 1539–1615 → all eight `real-uri-*` cases (original PONG/NOAUTH assertions retained). These are adaptations to raw byte and server-state checks, not claims that each original Tcl assertion was ported verbatim.', '',
          'Original unchanged suite execution: reference integration/redis-cli exit0 with 91 assertions; candidate timed out at 45s after eight interactive reverse-search/history failures. See tasks/testing-report.md for retained manifests. Cluster unit remains unrun; execution does not mean migration of every assertion into this repository.', '',
          'Every upstream declaration below remains unmigrated unless explicitly mapped above. Loop-generated variants also remain gaps; listing declarations is not a count of runtime tests.', '', '| Source:line | Upstream declaration | Status |', '|---|---|---|']
for path in ['tests/integration/redis-cli.tcl', 'tests/unit/cluster/cli.tcl', 'tests/support/cli.tcl', 'tests/assets/test_cli_hint_suite.txt']:
    for number, line in enumerate(source(path).splitlines(), 1):
        if re.match(r'\s*test(?:_interactive_cli_with_prompt|_interactive_cli|_interactive_nontty_cli|_nontty_cli|_tty_cli)?\s+(?:"|\{)', line) or (path.endswith('cli.tcl') and '/support/' in path and line.startswith('proc ')):
            clean = line.strip().replace('|','\\|').replace('`', "'")
            lines.append(f'| `{path}:{number}` | {clean} | GAP / see mappings above |')
lines += ['', '## Unmigrated hint vectors', '', 'All quoted vectors in `tests/assets/test_cli_hint_suite.txt` remain GAP. Original file is retained in the pinned upstream archive; no hint implementation parity is claimed.']
for number, line in enumerate(source('tests/assets/test_cli_hint_suite.txt').splitlines(), 1):
    if line.startswith(chr(34)):
        lines.append('- GAP `tests/assets/test_cli_hint_suite.txt:' + str(number) + '` — ' + line.replace('`', chr(39)))
(root / 'docs/coverage.md').write_text('\n'.join(lines) + '\n')
print(f'{len(options)} literal options inventoried')
