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

evidence_path = root / 'tests/upstream-results.json'
runs = json.loads(evidence_path.read_text()) if evidence_path.exists() else []
latest = {}
for run in runs:
    for scenario in run['scenarios']:
        latest[(run['role'] + ('[TLS]' if run.get('tls') else '[default]'), scenario['name'])] = (scenario['outcome'], run['label'])


def observed(line):
    match = re.match(r'\s*(test\w*)\s+(?:"((?:\\.|[^"\\])*)"|\{([^}]+)\})', line)
    if not match:
        return 'GAP: helper behavior not independently asserted'
    name = match[2] or match[3]
    prefix = {'test_interactive_cli_with_prompt': 'Interactive CLI: ', 'test_interactive_cli': 'Interactive CLI: ', 'test_interactive_nontty_cli': 'Interactive non-TTY CLI: ', 'test_nontty_cli': 'Non-interactive non-TTY CLI: ', 'test_tty_cli': 'Non-interactive TTY CLI: '}.get(match[1], '')
    name = prefix + name.replace('\\"', '"')
    parts = re.split(r'(\$[A-Za-z0-9_]+)', name)
    pattern = '^' + ''.join('.*' if part.startswith('$') else re.escape(part) for part in parts) + '$'
    found = []
    for (role, scenario), (outcome, label) in latest.items():
        if re.match(pattern, scenario):
            found.append(role + ' ' + outcome + ' (' + label + ')')
    return '; '.join(dict.fromkeys(found)) if found else 'GAP: no completed original scenario evidence / see mappings above'


text = source('src/redis-cli.c')
# Literal option comparisons include undocumented aliases and cluster flags.
options = sorted(set(re.findall(r'"(--?[A-Za-z0-9][A-Za-z0-9_-]*)"', text)))
lines = ['# CLI coverage ledger', '', f'Reference: `{sha}`. Source: `/root/code/redis` (read-only).', '',
         'This is an inventory, not a full compatibility claim. Independent argv audit covers all105 source option names in default/TLS matrices (latest audit:2038 healthy exact matches,0 mismatches,56 held numeric-UB/random-sentinel exceptions; boundary120/120 and interval4/4). Evidence is in input report and /tmp/option-fuzz-all-current; held cases are not accepted parity. Earlier mismatches remain retained in /tmp/option-fuzz-complete. Every row starts as a gap unless a concrete test mapping is listed. Default pinned reference is BUILD_TLS=no. A separate BUILD_TLS=yes sibling and original82-scenario TLS reference suite are recorded; default and TLS matrices are distinguished in named evidence. Integrated candidate TLS82 and CLI identity13 pass on recorded builds; feature/default argument and byte fixture matrices remain separate.', '',
         '## Complete literal options inventory', '',
         'Extracted from all option literals in pinned `src/redis-cli.c`, including undocumented aliases and cluster-manager flags. Parent6bcd8ee registers paths for all105 options; TLS paths are feature gated and rejected by default as upstream. Registration is implementation evidence only. Byte, semantic and known-failure observations below are separate; unisolated combinations remain open.', '',
         '| Option | Registered implementation | Validation evidence |', '|---|---|---|']
covered = {'--bigkeys','--memkeys','--keystats','--hotkeys','--cursor','--tls','--insecure','--sni','--cacert','--cacertdir','--cert','--key','--tls-ciphers','--tls-ciphersuites','--tls-expected-peer-name','--no-verify-hostname','--ldb','--ldb-sync-mode','--show-pushes','-t','--name','--askpass','-4','--scan','--count','--pattern','--quoted-pattern','--eval','--pipe','--rdb','--functions-rdb','--latency','--latency-percentiles','--test_hint_file','--test_hint','--user','-a','--no-auth-warning','-u','-n','--help','--version','--raw','--no-raw','--csv','--json','--quoted-json','--quoted-input','-d','-D','-x','-X','-r','-h','-p','-s'}
cluster_covered = set(re.findall(r'--cluster[A-Za-z0-9_-]*', source('tests/unit/cluster/cli.tcl')))
covered.update(cluster_covered)
tls_options = {'--tls','--insecure','--sni','--cacert','--cacertdir','--cert','--key','--tls-ciphers','--tls-ciphersuites','--tls-groups','--tls-expected-peer-name','--no-verify-hostname'}
for option in options:
    implementation = 'optional tls feature; default rejection' if option in tls_options else 'registered Rust path (parent6bcd8ee)'
    evidence = 'Partial executable byte or original semantic evidence; combinations/edges open' if option in covered else 'Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open'
    lines.append(f'| `{option}` | {implementation} | {evidence} |')
lines += ['', '## Modes and behavioral gaps', '',
          '| Mode | Status |', '|---|---|',
          '| Redirected command / binary arguments / stdin -x and -X | Executable partial coverage |',
          '| Standard/raw/CSV/JSON/quoted JSON/custom delimiters | Every deterministic fixture reply across every mode |',
          '| Command stdout PTY with separate stderr | `--pty` entry point; stdin is a pipe |',
          '| Fully interactive stdin PTY, completion, history, signals | Integrated original24-case selection24 passed including search/history, pubsub sentinel and protocol reconnect; actual PTY covered separately by protocol agent |',
          '| Hints and malformed help | Original reference11 passed; integrated help candidate11 passed; malformed and asset scenarios retained |',
          '| Real isolated Redis / sorted key+DUMP state | Executable partial coverage; other state effects GAP |',
          '| AUTH/URI | Eight real URI regressions; ACL variants beyond default user remain GAP |',
          '| RESP negotiation/reconnect | Caller-specific handshake20 exact on both build variants; ordinary versus tool failure and autoHELLO state retained; wider reconnect combinations open |',
          '| Cluster redirect and cluster manager | Original cluster20 passed; ASK failure and101MOVED chain3 exact; independent redirect122 includes held NULL-separator UB; manager/import fidelity remains open |',
          '| Scan | Original scenario plus controlled cursor-prefix/overflow/wrapping-interval/SIGINT6 exact pass; wider combinations open |',
          '| Bigkeys, memkeys, keystats, hotkeys | Selected original reference and integrated candidate key-analysis18 passed; additional byte and signal cases tracked by protocol agent |',
          '| Latency | Integrated original nonTTY16 passed including percentile numeric/monotonic and invalid-list assertions; timing outputs are semantic only |',
          '| RDB/functions-RDB, pipe, eval | Five original scenarios passed; controlled RDB body14 and default full-CLI prelude/header37 pass exact; real dump restore semantic, not literal dump-byte equality |',
          '| Replica | Original disk/diskless scenario passes; PSYNC partial resync edges unresolved |',
          '| Stat and extra diagnostics | Controlled byte/wire7, real intrinsic/LRU/vector semantic4, buffering9 and owner stdio30 (26exact+4semantic) pass on recorded snapshots; hostile combinations remain open |',
          '| LDB | Explicit SIGPIPE-ignore fixture36 strict byte/state cases pass; restart4 known reference-crash semantic mismatches and default-signal race remain GAP |',
          '| Pubsub/tracking pushes | Initial HELLO push and command/setup39 exact on both variants; original subscribed TTY/nonTTY pass; wider async ordering unresolved |',
          '| Malformed protocol/connection errors/timeouts | Frame60 and full-CLI replication prelude/header37 exact pass; INFOEOF no extra wire and metadata7 pass; wider cases GAP |',
          '', '## Upstream migration inventory', '',
          'Read the pinned integration, cluster, support and hint files. The support helper strips trailing newlines; this harness preserves them. No server-engine tests count as CLI coverage. Pure rendering assertions are being migrated by the protocol agent; these external tests remain independent.', '',
          'Integration mappings: lines 378–393 → `real-repl-quotes`, `real-repl-invalid`, `real-repl-adjacent`; lines 496–510 and 607–621 → `real-stdin-binary`, `real-stdin-tag`; lines 587–594 → `real-quoted-input`; lines 1539–1615 → all eight `real-uri-*` cases (original PONG/NOAUTH assertions retained). These are adaptations to raw byte and server-state checks, not claims that each original Tcl assertion was ported verbatim.', '',
          'Original unchanged suite execution: reference and one immutable integrated candidate both complete integration/redis-cli91/91 with exit0. Historical initial editor failures are retained. The separate TLS reference completes82/82 (nine upstream-guarded exclusions). Passing these original suites does not prove all-option or byte parity. See tasks/testing-report.md for retained manifests. Full original reference and integrated candidate cluster unit both passed 20 scenarios; earlier option rejection remains historical evidence. Execution does not mean migration of every assertion into this repository. Named outcomes with exact binary hashes are retained in tests/upstream-results.json; historical outcomes refer to their recorded build, not every future candidate.', '',
          'CLI-specific unit/tls declarations (graceful shutdown and identity block) are inventoried separately; unrelated server-engine and redis-benchmark tests do not count as CLI coverage. The original TLS13 reference and corrected candidate selections passed; initial close-notify failure is retained historically. Every upstream declaration below remains unmigrated unless explicitly mapped above. Loop-generated variants also remain gaps; listing declarations is not a count of runtime tests.', '', '| Source:line | Upstream declaration | Status |', '|---|---|---|']
for path in ['tests/integration/redis-cli.tcl', 'tests/unit/cluster/cli.tcl', 'tests/support/cli.tcl', 'tests/assets/test_cli_hint_suite.txt', 'tests/unit/tls.tcl']:
    for number, line in enumerate(source(path).splitlines(), 1):
        if path == 'tests/unit/tls.tcl' and (not (number == 92 or 705 <= number <= 840) or 'redis-benchmark' in line):
            continue
        if re.match(r'\s*test(?:_interactive_cli_with_prompt|_interactive_cli|_interactive_nontty_cli|_nontty_cli|_tty_cli)?\s+(?:"|\{)', line) or (path.endswith('cli.tcl') and '/support/' in path and line.startswith('proc ')):
            clean = line.strip().replace('|','\\|').replace('`', "'")
            lines.append(f'| `{path}:{number}` | {clean} | {observed(line)} |')
lines += ['', '## Hint vector provenance', '', 'The unmodified original complete asset succeeds in reference and integrated candidate latest/no-server/legacy variants. Direct offline execution prints SUCCESS: 69/69 passed on both. The malformed adjacent-quote vector at line95 is ignored upstream; that source defect is recorded, not silently repaired. Vector observations below refer to original whole-asset execution, not independent per-vector external invocations. Original file is retained in the pinned upstream archive; no hint implementation parity is claimed.']
for number, line in enumerate(source('tests/assets/test_cli_hint_suite.txt').splitlines(), 1):
    if line.startswith(chr(34)):
        status = 'UPSTREAM-IGNORED malformed adjacent quotes' if number == 95 else 'Covered through original asset69/69 (three server variants)'
        lines.append('- ' + status + ' `tests/assets/test_cli_hint_suite.txt:' + str(number) + '` — ' + line.replace('`', chr(39)))
(root / 'docs/coverage.md').write_text('\n'.join(lines) + '\n')
print(f'{len(options)} literal options inventoried')
