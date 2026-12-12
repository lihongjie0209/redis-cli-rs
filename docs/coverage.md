# CLI coverage ledger

Reference: `666220065b7cd5073fde6d176dbd278b510c263c`. Source: `/root/code/redis` (read-only).

This is an inventory, not a full compatibility claim. Independent argv audit covers all105 source option names in default/TLS matrices (latest audit:2038 healthy exact matches,0 mismatches,56 held numeric-UB/random-sentinel exceptions; boundary120/120 and interval4/4). Final unchanged audit evidence is in input report and /tmp/option-final-parent-full (default586f4267…, TLSa26f647c…); held cases are not accepted parity. Earlier mismatches remain retained in /tmp/option-fuzz-complete. Every row starts as a gap unless a concrete test mapping is listed. Default pinned reference is BUILD_TLS=no. A separate BUILD_TLS=yes sibling and original82-scenario TLS reference suite are recorded; default and TLS matrices are distinguished in named evidence. Integrated candidate TLS82 and CLI identity13 pass on recorded builds; feature/default argument and byte fixture matrices remain separate.

Current named receipt: unchanged original TLS integration82/82 passes exit0 in25.167s after native SSL_read, candidate SHA256 `ccc196b46e0313563df08f5af17cc1656eec65bf37115fac19f18739167b5b5c`, manifest `artifacts/native-ssl-read-original-tls82/run-agov7m5n/result.json`, deadline90s. This encrypted run does not transfer earlier default91, cluster20 or TLSCLI13 evidence to that snapshot. Those passes remain attached to their recorded hashes in `tests/upstream-results.json`.

The named annotations below supersede stale option-row discovery labels from the original narrow tool mapper. They identify proven individual cases, not every combination of a flag. Generator/tool logic is unchanged.

## Complete literal options inventory

Extracted from all option literals in pinned `src/redis-cli.c`, including undocumented aliases and cluster-manager flags. Parent6bcd8ee registers paths for all105 options; TLS paths are feature gated and rejected by default as upstream. Registration is implementation evidence only. Byte, semantic and known-failure observations below are separate; unisolated combinations remain open.

| Option | Registered implementation | Validation evidence |
|---|---|---|
| `--askpass` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--bigkeys` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cacert` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cacertdir` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cert` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cluster` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cluster-copy` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-fix-with-unreachable-masters` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-from` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cluster-from-askpass` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-from-pass` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-from-user` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-master-id` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-only-masters` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-only-replicas` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-pipeline` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-replace` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-replicas` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-search-multiple-owners` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-simulate` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-slave` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-slots` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cluster-threshold` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-timeout` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cluster-to` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cluster-use-empty-masters` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--cluster-weight` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cluster-yes` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--count` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--csv` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--cursor` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--eval` | registered Rust path (parent6bcd8ee) | `tools/eval-file-regressions.py` unchanged5 exact cases per build (plainTCP), including directory, NUL script and rawFF missing path; partial-read-error logic has separate parent units |
| `--functions-rdb` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--help` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--hotkeys` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--insecure` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--intrinsic-latency` | registered Rust path (parent6bcd8ee) | `tools/buffering-regressions.py` closed-stdout SIGPIPE byte/status case; live intrinsic measurements are semantic |
| `--json` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--key` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--keystats` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--keystats-samples` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--latency` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--latency-dist` | registered Rust path (parent6bcd8ee) | `tools/diagnostic-fixtures.py` finite protocol-error byte case; live histogram values and broader timing remain separately semantic |
| `--latency-history` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--latency-percentiles` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--ldb` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--ldb-sync-mode` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--lru-test` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--memkeys` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--memkeys-samples` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--mono` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--name` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--no-auth-warning` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--no-raw` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--no-verify-hostname` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--pass` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--pattern` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--pipe` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--pipe-timeout` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--quoted-input` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--quoted-json` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--quoted-pattern` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--raw` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--rdb` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--replica` | registered Rust path (parent6bcd8ee) | `tools/replication-stage-regressions.py` prelude and ACK EOF/malformed byte/wire cases; partial-stream combinations open |
| `--scan` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--show-pushes` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--slave` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--sni` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--stat` | registered Rust path (parent6bcd8ee) | `tools/diagnostic-fixtures.py` stat cases and `tools/buffering-regressions.py` exact byte/wire cases; recorded snapshots only, interactions open |
| `--test_hint` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--test_hint_file` | registered Rust path (parent6bcd8ee) | `tools/hint-file-regressions.py` unchanged4 exact cases per build: directory, empty, missingrawFF before metadata, originalGET vector; original69 asset coverage remains separate |
| `--tls` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--tls-ciphers` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--tls-ciphersuites` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--tls-expected-peer-name` | optional tls feature; default rejection | Partial executable byte or original semantic evidence; combinations/edges open |
| `--tls-groups` | optional tls feature; default rejection | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--top` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--user` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--verbose` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--version` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `--vset-recall` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--vset-recall-count` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--vset-recall-ef` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `--vset-recall-ele` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `-2` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `-3` | registered Rust path (parent6bcd8ee) | `tools/handshake-regressions.py` explicit HELLO failure and `tools/push-command-regressions.py` setup/callback byte cases; broader negotiation open |
| `-4` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-6` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `-D` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-X` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-a` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-c` | registered Rust path (parent6bcd8ee) | `tools/redirect-regressions.py` ASKING denial/EOF and101MOVED finite chain exact wire/status; malformed NULL-delimiter cases held separately |
| `-d` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-e` | registered Rust path (parent6bcd8ee) | Owner `tools/tls-command-errors.py` FF/NUL error-output and exit-policy cases within20; encrypted peer-close receipt at8072b8ba…; other combinations open |
| `-h` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-i` | registered Rust path (parent6bcd8ee) | `tools/scan-control-regressions.py` wrap32/SIGINT cases and `tools/buffering-regressions.py` stat intervals; untested numeric conversions remain held |
| `-n` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-p` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-r` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-s` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-t` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-u` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |
| `-v` | registered Rust path (parent6bcd8ee) | Not yet isolated in tester byte cases; independent105-option audit exercised all flags; reported interactions remain open |
| `-x` | registered Rust path (parent6bcd8ee) | Partial executable byte or original semantic evidence; combinations/edges open |

## Modes and behavioral gaps

| Mode | Status |
|---|---|
| Redirected command / binary arguments / stdin -x and -X | Executable partial coverage |
| Standard/raw/CSV/JSON/quoted JSON/custom delimiters | Every deterministic fixture reply across every mode |
| Command stdout PTY with separate stderr | `--pty` entry point; stdin is a pipe |
| Fully interactive stdin PTY, completion, history, signals | Integrated original24-case selection24 passed including search/history, pubsub sentinel and protocol reconnect; actual PTY covered separately by protocol agent |
| Hints and malformed help | Original11 and whole-asset69 pass on recorded snapshots; metadata7 and hint-file4 exact on both variants; owner malformed-assertion evidence is separate |
| Real isolated Redis / sorted key+DUMP state | Executable partial coverage; other state effects GAP |
| AUTH/URI | Eight real URI regressions; ACL variants beyond default user remain GAP |
| RESP negotiation/reconnect | Caller-specific handshake20 exact on both build variants; ordinary versus tool failure and autoHELLO state retained; wider reconnect combinations open |
| Cluster redirect and cluster manager | Original cluster20 passed; ASK failure and101MOVED chain3 exact; independent redirect122 includes held NULL-separator UB; manager/import fidelity remains open |
| Scan | Original scenario plus controlled cursor-prefix/overflow/wrapping-interval/SIGINT6 exact pass; wider combinations open |
| Bigkeys, memkeys, keystats, hotkeys | Selected original reference and integrated candidate key-analysis18 passed; additional byte and signal cases tracked by protocol agent |
| Latency | Integrated original nonTTY16 passed including percentile numeric/monotonic and invalid-list assertions; timing outputs are semantic only |
| RDB/functions-RDB, pipe, eval | Five original scenarios passed; plainTCP body14, prelude/header37 and EVAL-file5 exact on both variants at their recorded snapshots; real dump restore semantic, not literal dump-byte equality |
| Encrypted RDB/functions/pipe and ordinary commands | Owner TLS stream unchanged60 +optional3 pipe pass, including application/file/wire/peer close; pipe20-byte random sentinels separately semantic. Native SSL_read rerun63 passes at ccc196b4…; ordinary TLS command20 passes at8072b8ba…; no snapshot transfer between receipts |
| Replica | Original disk/diskless scenario passes; PSYNC partial resync edges unresolved |
| Stat and extra diagnostics | Controlled byte/wire7, real intrinsic/LRU/vector semantic4, buffering9 and owner stdio30 (26exact+4semantic) pass on recorded snapshots; hostile combinations remain open |
| LDB | Explicit SIGPIPE-ignore fixture36 strict byte/state cases pass; restart4 known reference-crash semantic mismatches and default-signal race remain GAP |
| Pubsub/tracking pushes | Initial HELLO push and command/setup39 exact on both variants; original subscribed TTY/nonTTY pass; wider async ordering unresolved |
| Malformed protocol/connection errors/timeouts | Frame60 and full-CLI replication prelude/header37 exact pass; INFOEOF no extra wire and metadata7 pass; wider cases GAP |

## Upstream migration inventory

Read the pinned integration, cluster, support and hint files. The support helper strips trailing newlines; this harness preserves them. No server-engine tests count as CLI coverage. Pure rendering assertions are being migrated by the protocol agent; these external tests remain independent.

Integration mappings: lines 378–393 → `real-repl-quotes`, `real-repl-invalid`, `real-repl-adjacent`; lines 496–510 and 607–621 → `real-stdin-binary`, `real-stdin-tag`; lines 587–594 → `real-quoted-input`; lines 1539–1615 → all eight `real-uri-*` cases (original PONG/NOAUTH assertions retained). These are adaptations to raw byte and server-state checks, not claims that each original Tcl assertion was ported verbatim.

Original unchanged suite execution: reference and one immutable integrated candidate both complete integration/redis-cli91/91 with exit0. Historical initial editor failures are retained. The separate TLS reference completes82/82 (nine upstream-guarded exclusions). Passing these original suites does not prove all-option or byte parity. See tasks/testing-report.md for retained manifests, including the subsequent native SSL_read TLS82-only refresh above. Full original reference and integrated candidate cluster unit both passed 20 scenarios; earlier option rejection remains historical evidence. Execution does not mean migration of every assertion into this repository. Named outcomes with exact binary hashes are retained in tests/upstream-results.json; historical outcomes refer to their recorded build, not every future candidate.

CLI-specific unit/tls declarations (graceful shutdown and identity block) are inventoried separately; unrelated server-engine and redis-benchmark tests do not count as CLI coverage. The original TLS13 reference and corrected candidate selections passed; initial close-notify failure is retained historically. Every upstream declaration below remains unmigrated unless explicitly mapped above. Loop-generated variants also remain gaps; listing declarations is not a count of runtime tests.

| Source:line | Upstream declaration | Status |
|---|---|---|
| `tests/integration/redis-cli.tcl:108` | test "Interactive CLI: $name" $code | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:115` | test "Interactive non-TTY CLI: $name" $code | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:172` | test "Non-interactive non-TTY CLI: $name" $code | reference[default] ok (reference-nontty); reference[default] ok (help-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:178` | test "Non-interactive TTY CLI: $name" $code | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:182` | test_interactive_cli_with_prompt "should find first search result" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:193` | test_interactive_cli_with_prompt "should find and use the first search result" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:208` | test_interactive_cli_with_prompt "should be ok if there is no result" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:218` | test_interactive_cli_with_prompt "upon submitting search, (reverse-i-search) prompt should go away" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:227` | test_interactive_cli_with_prompt "should find second search result if user presses ctrl+r again" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:241` | test_interactive_cli_with_prompt "should find second search result if user presses ctrl+s" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:256` | test_interactive_cli_with_prompt "should exit reverse search if user presses ctrl+g" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:266` | test_interactive_cli_with_prompt "should exit reverse search if user presses up arrow" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:276` | test_interactive_cli_with_prompt "should exit reverse search if user presses right arrow" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:286` | test_interactive_cli_with_prompt "should exit reverse search if user presses down arrow" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:296` | test_interactive_cli_with_prompt "should exit reverse search if user presses left arrow" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:306` | test_interactive_cli_with_prompt "should disable and persist line if user presses tab" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:319` | test_interactive_cli_with_prompt "should disable and persist search result if user presses tab" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:332` | test_interactive_cli_with_prompt "should disable and persist line and move the cursor if user presses tab" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:348` | test_interactive_cli "INFO response should be printed raw" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:358` | test_interactive_cli "Status reply" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:362` | test_interactive_cli "Integer reply" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:366` | test_interactive_cli "Bulk reply" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:371` | test_interactive_cli "Multi-bulk reply" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:377` | test_interactive_cli "Parsing quotes" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:396` | test_interactive_cli "Subscribed mode" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:443` | test_interactive_nontty_cli "Subscribed mode" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:473` | test_tty_cli "Status reply" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:478` | test_tty_cli "Integer reply" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:483` | test_tty_cli "Bulk reply" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:488` | test_tty_cli "Multi-bulk reply" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:495` | test_tty_cli "Read last argument from pipe" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:503` | test_tty_cli "Read last argument from file" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:515` | test_tty_cli "Escape character in JSON mode" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:539` | test_nontty_cli "Status reply" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:544` | test_nontty_cli "Integer reply" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:549` | test_nontty_cli "Bulk reply" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:554` | test_nontty_cli "Multi-bulk reply" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:562` | test_nontty_cli "ASK redirect test" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91) |
| `tests/integration/redis-cli.tcl:585` | test_nontty_cli "Quoted input arguments" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:590` | test_nontty_cli "No accidental unquoting of input arguments" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:597` | test_nontty_cli "Invalid quoted input arguments" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:606` | test_nontty_cli "Read last argument from pipe" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:614` | test_nontty_cli "Read last argument from file" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:626` | test_nontty_cli "Latency mode reports requested percentiles" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:650` | test_nontty_cli "Latency mode reports percentiles as JSON object" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:656` | test_nontty_cli "Latency mode rejects invalid percentiles" { | reference[default] ok (reference-nontty); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:668` | test_nontty_cli "Test command-line hinting - latest server" { | reference[default] ok (help-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:674` | test_nontty_cli "Test command-line hinting - no server" { | reference[default] ok (help-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:680` | test_nontty_cli "Test command-line hinting - old server" { | reference[default] ok (help-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:950` | test "redis-cli survives malformed COMMAND DOCS reply ($mode)" { | reference[default] ok (help-reference); candidate[default] ok (repl-flush-fixed-full-default91) |
| `tests/integration/redis-cli.tcl:958` | test "redis-cli parses well-formed COMMAND DOCS with subcommands" { | reference[default] ok (help-reference); candidate[default] ok (repl-flush-fixed-full-default91) |
| `tests/integration/redis-cli.tcl:965` | test "redis-cli survives an odd-length HELLO 3 reply" { | reference[default] ok (help-reference); candidate[default] ok (repl-flush-fixed-full-default91) |
| `tests/integration/redis-cli.tcl:985` | test "redis-cli bounds hostile legacy help entries and arities" { | reference[default] ok (help-reference); candidate[default] ok (repl-flush-fixed-full-default91) |
| `tests/integration/redis-cli.tcl:1050` | test "Dumping an RDB - functions only: $functions_only" { | reference[default] ok (modes-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1063` | test "Scan mode" { | reference[default] ok (modes-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1101` | test "Connecting as a replica" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1112` | test "Piping raw protocol" { | reference[default] ok (modes-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1144` | test "Options -X with illegal argument" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1152` | test "DUMP RESTORE with -x option" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1166` | test "DUMP RESTORE with -X option" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1180` | test "Send eval command by using --eval option" { | reference[default] ok (modes-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1188` | test_interactive_cli_with_prompt "db_num showed in redis-cli after reconnected" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1210` | test "key size analysis does not alter key LRU metadata" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1224` | test "key analysis modes do not alter key LFU metadata" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1246` | test "key size analysis continues when CLIENT NO-TOUCH is unavailable" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1261` | test_interactive_cli_with_prompt "RESP3 upgrade persists across a forced reconnect" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1280` | test_interactive_cli_with_prompt "explicit HELLO 2 downgrade is not silently reverted by a later reconnect" { | reference[default] ok (reference-original-cli); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1345` | test "keystats exits before scanning an empty database" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1354` | test "keystats reports when no keys match the pattern" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1367` | test "keystats reports when no keys match the pattern after a cursor" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1378` | test "keystats still reports statistics when a pattern matches" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1391` | test "keystats clears live no-match statistics (interrupted: $interrupt, resumed: $resumed)" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1430` | test "keystats reports interrupted no-match scans without terminal escapes" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1443` | test "keystats interruption with sampled keys still reports statistics (options: $options)" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1460` | test "bigkeys reports native bitmap cardinality" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1478` | test "keystats reports native bitmap cardinality" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1495` | test "bigkeys and keystats report a zero-cardinality native bitmap" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1515` | test "bigkeys reports a zero-size key as the biggest key of its type" { | reference[default] ok (key-analysis-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1539` | test "redis-cli -u with empty username falls back to legacy AUTH" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1545` | test "redis-cli -u with explicit username uses ACL AUTH" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1551` | test "redis-cli -u after -a overrides auth without leaking" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1560` | test "redis-cli -u after --user overrides user without leaking" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1567` | test "redis-cli -u with explicit empty username clears stale --user" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1578` | test "redis-cli -u with empty userinfo overrides previously set -a" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1606` | test "redis-cli -u with empty userinfo skips AUTH" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/integration/redis-cli.tcl:1612` | test "redis-cli -u with empty password skips AUTH" { | reference[default] ok (remaining-stable-reference); candidate[default] ok (repl-flush-fixed-full-default91); reference[TLS] ok (tls-reference); candidate[TLS] ok (repl-flush-fixed-full-tls82) |
| `tests/unit/cluster/cli.tcl:31` | test {Create 3 node cluster} { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:46` | test "Run blocking command on cluster node3" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:58` | test "Perform a Resharding" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:65` | test "Verify command got unblocked after resharding" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:75` | test "Wait for cluster to be stable" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:93` | test "use previous hostip in \"cluster-preferred-endpoint-type unknown-endpoint\" mode" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:110` | test "Sanity test push cmd after resharding" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:130` | test "Run blocking command again on cluster node1" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:143` | test "Kill a cluster node and wait for fail state" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:155` | test "Verify command got unblocked after cluster failure" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:169` | test {redis-cli --cluster check accepts bracketed IPv6 address} { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:187` | test {Functions are added to new node on redis-cli cluster add-node} { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:247` | test {Migrate the last slot away from a node using redis-cli} { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:356` | test {Rebalance without --user and without -a should succeed} { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:372` | test {Rebalance with --user but no -a should not CROSSSLOT} { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:392` | test {Rebalance with --user and -a should succeed} { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:425` | test "redis-cli -4 --cluster create using $ip_or_localhost with cluster-port" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/unit/cluster/cli.tcl:445` | test "redis-cli -4 --cluster add-node using $ip_or_localhost with cluster-port" { | reference[default] ok (cluster-reference); candidate[default] ok (stdio-green-original-cluster20) |
| `tests/support/cli.tcl:1` | proc rediscli_tls_config {testsdir} { | GAP: helper behavior not independently asserted |
| `tests/support/cli.tcl:15` | proc rediscli {host port {opts {}}} { | GAP: helper behavior not independently asserted |
| `tests/support/cli.tcl:23` | proc rediscli_unixsocket {unixsocket {opts {}}} { | GAP: helper behavior not independently asserted |
| `tests/support/cli.tcl:29` | proc rediscli_exec {level args} { | GAP: helper behavior not independently asserted |
| `tests/unit/tls.tcl:92` | test {TLS: a graceful client shutdown is not logged as a connection error} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:705` | test {TLS: redis-cli verifies the dialed IP against the certificate by default} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:709` | test {TLS: redis-cli verifies the dialed DNS name against the certificate by default} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:713` | test {TLS: redis-cli verifies the name given to --sni} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:723` | test {TLS: redis-cli rejects contradictory identity options} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:730` | test {TLS: redis-cli validates --tls-expected-peer-name values} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:751` | test {TLS: redis-cli rejects a trusted certificate lacking the dialed address} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:757` | test {TLS: --no-verify-hostname and --insecure accept a certificate lacking the address} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:764` | test {TLS: the identity is verified before AUTH is sent} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:792` | test {TLS: a certificate without the dialed IP is accepted when --sni names it} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:800` | test {TLS: --tls-expected-peer-name overrides the dialed host and SNI} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:810` | test {TLS: --tls-expected-peer-name honors a full-label wildcard SAN but not a partial one} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |
| `tests/unit/tls.tcl:819` | test {TLS: --tls-expected-peer-name warns about parent-domain entries} { | reference[TLS] ok (tls-cli-reference); candidate[TLS] ok (stdio-green-original-tls-cli13) |

## Hint vector provenance

The unmodified original complete asset succeeds in reference and integrated candidate latest/no-server/legacy variants. Direct offline execution prints SUCCESS: 69/69 passed on both. The malformed adjacent-quote vector at line95 is ignored upstream; that source defect is recorded, not silently repaired. Vector observations below refer to original whole-asset execution, not independent per-vector external invocations. Original file is retained in the pinned upstream archive; no hint implementation parity is claimed.
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:5` — "GET " "key"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:6` — "GET abc " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:9` — "DECRBY xyz 2 " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:10` — "DECRBY xyz " "decrement"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:11` — "DECRBY " "key decrement"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:14` — "LPOP key " "[count]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:15` — "LPOP key 3 " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:18` — "XRANGE " "key start end [COUNT count]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:19` — "XRANGE k 4 2 " "[COUNT count]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:20` — "XRANGE k 4 2 COU" "[COUNT count]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:21` — "XRANGE k 4 2 COUNT" "[COUNT count]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:22` — "XRANGE k 4 2 COUNT " "count"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:25` — "BITFIELD_RO k " "[GET encoding offset [GET encoding offset ...]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:26` — "BITFIELD_RO k GE" "[GET encoding offset [GET encoding offset ...]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:27` — "BITFIELD_RO k GET" "[GET encoding offset [GET encoding offset ...]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:29` — "BITFIELD_RO k GET " "encoding offset [GET encoding offset ...]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:30` — "BITFIELD_RO k GET xyz " "offset [GET encoding offset ...]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:31` — "BITFIELD_RO k GET xyz 12 " "[GET encoding offset ...]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:32` — "BITFIELD_RO k GET xyz 12 GET " "encoding offset [GET encoding offset ...]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:33` — "BITFIELD_RO k GET enc1 12 GET enc2 " "offset [GET encoding offset ...]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:34` — "BITFIELD_RO k GET enc1 12 GET enc2 34 " "[GET encoding offset ...]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:37` — "CONFIG SET param " "value [parameter value ...]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:38` — "CONFIG SET param val " "[parameter value ...]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:39` — "CONFIG SET param val param2 val2 " "[parameter value ...]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:42` — "ZRANDMEMBER k " "[count [WITHSCORES]]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:43` — "ZRANDMEMBER k 3 " "[WITHSCORES]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:44` — "ZRANDMEMBER k 3 WI" "[WITHSCORES]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:45` — "ZRANDMEMBER k 3 WITHSCORES " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:47` — "ZRANDMEMBER k cnt " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:50` — "MGET " "key [key ...]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:51` — "MGET k " "[key ...]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:52` — "MGET k k " "[key ...]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:55` — "SCAN 2 MATCH " "pattern [COUNT count] [TYPE type]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:56` — "SCAN 2 COUNT " "count [MATCH pattern] [TYPE type]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:59` — "BLMOVE src dst LEFT " "LEFT|RIGHT timeout"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:62` — "ZRANGE k 1 2 " "[BYSCORE|BYLEX] [REV] [LIMIT offset count] [WITHSCORES]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:63` — "ZRANGE k 1 2 bylex " "[REV] [LIMIT offset count] [WITHSCORES]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:64` — "ZRANGE k 1 2 bylex rev " "[LIMIT offset count] [WITHSCORES]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:65` — "ZRANGE k 1 2 limit 2 4 " "[BYSCORE|BYLEX] [REV] [WITHSCORES]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:66` — "ZRANGE k 1 2 bylex rev limit 2 4 WITHSCORES " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:67` — "ZRANGE k 1 2 rev " "[BYSCORE|BYLEX] [LIMIT offset count] [WITHSCORES]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:68` — "ZRANGE k 1 2 WITHSCORES " "[BYSCORE|BYLEX] [REV] [LIMIT offset count]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:71` — "SET key value " "[NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET] [EX seconds|PX milliseconds|EXAT unix-time-seconds|PXAT unix-time-milliseconds|KEEPTTL]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:72` — "SET key value EX" "[NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET] [EX seconds|PX milliseconds|EXAT unix-time-seconds|PXAT unix-time-milliseconds|KEEPTTL]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:73` — "SET key value EX " "seconds [NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:74` — "SET key value EX 23 " "[NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:75` — "SET key value EXAT" "[NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET] [EX seconds|PX milliseconds|EXAT unix-time-seconds|PXAT unix-time-milliseconds|KEEPTTL]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:76` — "SET key value EXAT " "unix-time-seconds [NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:77` — "SET key value PX" "[NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET] [EX seconds|PX milliseconds|EXAT unix-time-seconds|PXAT unix-time-milliseconds|KEEPTTL]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:78` — "SET key value PX " "milliseconds [NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:79` — "SET key value PXAT" "[NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET] [EX seconds|PX milliseconds|EXAT unix-time-seconds|PXAT unix-time-milliseconds|KEEPTTL]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:80` — "SET key value PXAT " "unix-time-milliseconds [NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:81` — "SET key value KEEPTTL " "[NX|XX|IFEQ ifeq-value|IFNE ifne-value|IFDEQ ifdeq-digest|IFDNE ifdne-digest] [GET]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:82` — "SET key value XX " "[GET] [EX seconds|PX milliseconds|EXAT unix-time-seconds|PXAT unix-time-milliseconds|KEEPTTL]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:85` — "SET key value FOOBAR " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:87` — "SET key value EX sec " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:90` — "GEORADIUS key " "longitude latitude radius M|KM|FT|MI [WITHCOORD] [WITHDIST] [WITHHASH] [COUNT count [ANY]] [ASC|DESC] [STORE key|STOREDIST key]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:91` — "GEORADIUS key 1 2 3 M " "[WITHCOORD] [WITHDIST] [WITHHASH] [COUNT count [ANY]] [ASC|DESC] [STORE key|STOREDIST key]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:92` — "GEORADIUS key 1 2 3 M COUNT " "count [ANY] [WITHCOORD] [WITHDIST] [WITHHASH] [ASC|DESC] [STORE key|STOREDIST key]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:93` — "GEORADIUS key 1 2 3 M COUNT 12 " "[ANY] [WITHCOORD] [WITHDIST] [WITHHASH] [ASC|DESC] [STORE key|STOREDIST key]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:94` — "GEORADIUS key 1 2 3 M COUNT 12 " "[ANY] [WITHCOORD] [WITHDIST] [WITHHASH] [ASC|DESC] [STORE key|STOREDIST key]"
- UPSTREAM-IGNORED malformed adjacent quotes `tests/assets/test_cli_hint_suite.txt:95` — "GEORADIUS key 1 -2.345 3 M COUNT 12 " "[ANY] [WITHCOORD] [WITHDIST] [WITHHASH] [ASC|DESC] [STORE key|STOREDIST key]"" ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:97` — "GEORADIUS key 1 X " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:99` — "GEORADIUS key 1 2 3 M COUNT 12 ASC " "[WITHCOORD] [WITHDIST] [WITHHASH] [STORE key|STOREDIST key]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:102` — "GEOSEARCH k FROMLONLAT " "longitude latitude BYRADIUS radius M|KM|FT|MI|BYBOX width height M|KM|FT|MI [ASC|DESC] [COUNT count [ANY]] [WITHCOORD] [WITHDIST] [WITHHASH]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:103` — "GEOSEARCH k FROMLONLAT 2.34 4.45 BYRADIUS badvalue " ""
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:106` — "ZADD key " "[NX|XX] [GT|LT] [CH] [INCR] score member [score member ...]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:107` — "ZADD key CH LT " "[NX|XX] [INCR] score member [score member ...]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:108` — "ZADD key 0 " "member [score member ...]"
- Covered through original asset69/69 (three server variants) `tests/assets/test_cli_hint_suite.txt:111` — "MIGRATE " "host port key|\"\" destination-db timeout [COPY] [REPLACE] [AUTH password|AUTH2 username password] [KEYS key [key ...]]"
