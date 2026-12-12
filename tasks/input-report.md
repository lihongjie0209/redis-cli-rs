# Input agent report

Status: initial implementation ready for parent integration; upstream-derived test expansion ongoing as separate commit.

Owned files: src/args.rs, src/input.rs, this report. Branch: input. Reference inspected read-only at /root/code/redis, pinned 666220065b7cd5073fde6d176dbd278b510c263c. Current workspace already assigned by parent under HERDR. No subprocess delegates candidate functionality.

Implemented: -h (including trailing -h help), --help, -v/--version, -p, -s, -r, -i, -n, -a/--pass, --user, -u, --no-auth-warning, -x/-X, -d/-D, --raw/--no-raw/--csv/--json/--quoted-json, --quoted-input, -2/-3, -c, -e. Last output option wins; JSON implies RESP3 but -2 overrides implied RESP3. Explicit -2/-3 conflict, socket/cluster conflict, stdin conflict. Options stop at command; -- is rejected, matching upstream. Unix OsString argument bytes preserved. URI schemes case insensitive; non-TLS rediss diagnostic, percent decoding, IPv6, empty username/password clearing, prior option preservation and overriding. REDISCLI_AUTH fallback only when final CLI auth absent. Command line password warning precedes stdin conflict and precedes environment auth. Integer parsing uses decimal-prefix saturation and atoi's i32 narrowing. Input tokenizer reproduces SDS double/single quoting, escapes, binary output, C NUL termination, quote closing constraints, and the unusual form-feed/vertical-tab whitespace distinction.

API extensions parent must consume:
- host_bytes/socket_bytes: authoritative Unix bytes; contract String fields are lossy display conveniences. Non-UTF8 socket opening must use socket_bytes.
- resp2, resp3_explicit: distinguish explicit -3 from JSON's implied negotiation/fallback.
- warnings: Vec<u8>, emit once on stderr before connect. Error Vec already includes warning when -x/-X conflict follows password warning.
- interval is seconds, while upstream internal storage truncates to signed integer microseconds.
- parse leaves quoted command argv unchanged intentionally: upstream connects before dequoting; parent must split_args EACH argv and require exactly one token. Invalid quoted argv prints `Invalid quoted string\n` on STDOUT, exit 1. Interactive split error is `Invalid argument(s)\n`.
- Parent applies stdin: -x appends all bytes; -X replaces first tag only using C-string comparison, and absent tag prints `Using -X option but stdin tag not match.\n` to stderr. These side effects are not parse's responsibility.

Verification:
- rustfmt src/args.rs src/input.rs: pass.
- rustc --edition=2024 --test src/args.rs -o /tmp/rcli-args-tests; timeout 10 /tmp/rcli-args-tests: 8 passed.
- rustc --edition=2024 --test src/input.rs -o /tmp/rcli-input-tests; timeout 10 /tmp/rcli-input-tests: 3 passed.
- Full app cargo checks deferred until parent registers modules; no Cargo.toml/main.rs/lib.rs edits.

Known gaps / unsupported list (rejected, never silently accepted): -t; --askpass; -4/-6; --verbose; --name; --show-pushes; all TLS switches (reference BUILD_TLS=no rejects these too); all --latency*, --mono, --intrinsic-latency; all --vset-recall*; --lru-test; --slave/--replica; --stat; --scan/--pattern/--count/--quoted-pattern; --rdb/--functions-rdb; --pipe/--pipe-timeout; --bigkeys/--memkeys*/--hotkeys/--keystats*/--cursor/--top; --eval/--ldb/--ldb-sync-mode; all --cluster* manager switches; --test_hint/--test_hint_file. These accepted upstream modes currently receive unknown-option diagnostics and are compatibility gaps. Float parsing handles decimal prefix and infinities/NaN but hexadecimal atof input and upstream float-to-integer overflow are not yet reproduced. Windows non-UTF8 conversion is lossy; target Unix preserves bytes. Invalid embedded-NUL OsStrings are outside OS argv domain. No claim of full compatibility.

New user test migration requirement acknowledged: preserve upstream provenance and exact assertions, minimal unit regressions before differential reruns, retain integration coverage, enumerate unmigrated tests. Read relevant portions of tests/integration/redis-cli.tcl, tests/unit/cluster/cli.tcl, tests/support/cli.tcl and tests/assets/test_cli_hint_suite.txt. Initial tokenizer/args tests derive from Parsing quotes, Quoted input arguments, Invalid quoted input arguments, and Options -X with illegal argument. Parser projections do not claim their server assertions (OK/PONG/value) are migrated. Remaining URI and quoting cases being expanded next. Cluster manager suite, hint expected-output suite, TLS support helpers, and all remaining server-facing CLI integration tests unmigrated here; tester owns external verification.

Commit SHA: initial implementation commit is the commit containing this report (resolve git log -1). No blockers for initial integration.

## Upstream migration and lint follow-up

Initial implementation SHA: a170e53bbbe0773e81a2c547cace67592956a653 (parent integrated).
Follow-up status: complete, awaiting parent instructions. Follow-up SHA: the commit containing this section (resolve `git log -1 --format=%H`).

API CHANGE approved by parent: `Action::Run(Box<Config>)`; parent must dereference at main handoff. This fixes clippy::large_enum_variant without changing parsed behavior. Fixed both collapsible_if findings. Added deterministic private environment injection for tests without process-wide environment mutation. Fixed numeric parsing of leading vertical tab (C isspace accepts it).

Upstream provenance at pinned 666220065b7cd5073fde6d176dbd278b510c263c:
- tests/integration/redis-cli.tcl:377-395 "Parsing quotes": all input/value cases projected into tokenizer tests, including surrounding spaces, escaped literal quotes, tabs, both invalid closing cases with exact `Invalid argument(s)\n`, and quotes after unquoted key.
- :585-604 "Quoted input arguments", "No accidental unquoting of input arguments", "Invalid quoted input arguments": binary NUL/AA token assertions and unterminated/multiple-token checks. The caller still must require exactly one token per quoted argv.
- :1144-1148 "Options -X with illegal argument": exact diagnostics for conflict and missing value, strengthening upstream's wildcard assertions.
- :1539-1616 eight URI auth regression cases: all projected onto user/auth fields, including empty user legacy AUTH, explicit ACL user, previous -a override, previous --user override, stale user clearing, empty userinfo clearing previous password, empty userinfo skipping AUTH, and empty password skipping AUTH. Original PONG/NOAUTH server assertions are NOT claimed migrated; tester was notified to retain them in integration suite.
- Additional minimal regressions: REDISCLI_AUTH binary fallback and warning suppression/ordering, atoi/strtoll prefix/overflow, byte argv, RESP/output precedence, delimiters, vertical-tab number whitespace.

Explicit unmigrated upstream tests: all tests in tests/unit/cluster/cli.tcl (cluster topology/manager, server-facing); every hint expected-output case in tests/assets/test_cli_hint_suite.txt (metadata hint engine outside owned scope); tests/support/cli.tcl helper behavior (TLS harness, process execution/output reading); all other tests in tests/integration/redis-cli.tcl (TTY rendering/history, pubsub, output formats, redirections, stdin process effects, latency, help/hints, RESP handshake, scanning and key statistics, and original server effects of projected cases). These remain parent's/tester's integration responsibility, not a claim of test coverage. No unrelated server-engine tests copied.

Final verification:
- `rustfmt --edition 2024 src/args.rs src/input.rs`: pass. (Explicit edition required for direct rustfmt, Cargo already edition 2024.)
- `rustc --edition=2024 --test src/args.rs -o /tmp/rcli-args-tests; timeout 10 /tmp/rcli-args-tests`: 11 passed.
- `rustc --edition=2024 --test src/input.rs -o /tmp/rcli-input-tests; timeout 10 /tmp/rcli-input-tests`: 4 passed.
- Temporary standalone Cargo harness /tmp/rcli-input-validation imports both owned modules with public path modules; `cargo clippy --manifest-path /tmp/rcli-input-validation/Cargo.toml --all-targets --all-features --locked -- -D warnings`: pass, confirms owned code including test targets is linted.
- Required project `cargo fmt --check`, `cargo test`, `cargo clippy --all-targets --all-features --locked -- -D warnings`: pass. This worktree's parent skeleton has no module registrations and runs 0 tests; standalone tests above are the meaningful checks. Parent separately reported initial integrated app had 35 passing tests.

Known unsupported modes and numeric hex-float gap from initial report remain; no new compatibility claim. No blockers. Waiting for parent feedback after delivering commit.

## Parent input integration review and helper follow-up

Status: helpers and read-only review complete; awaiting parent instructions. Parent files were not edited. Reviewed main.rs SHA256 125080287b90363e4e925e742df1025df9ed697922e6e342367933b7bad5a276 and session.rs SHA256 24820cf2fb620c30ad9f83b80c9751bebbb50e7d6c17a6b05ff9bcc354e3d84a. Parent is actively changing integration; these identify the reviewed baseline.

New public APIs in input.rs (explicit parent request):
- `repeat_prefix(value: &[u8]) -> Option<Result<i64, RepeatError>>`. None means ordinary command token; Some(Ok(n)) means positive repeat; errors distinguish NonPositive and Overflow. Caller applies only when argc > 1. Mirrors Linux x86_64 C strtol decimal semantics: C whitespace, optional sign, full C-string consumption, saturation detection. Overflow followed by trailing junk is None, matching upstream endptr-first check. Empty token / initial NUL is NonPositive despite no numeric conversion; whitespace-only and sign-only tokens are None.
- `c_string(value: &[u8]) -> &[u8]` returns prefix before first NUL. Parent can use for -X strcmp and AUTH's `%s` values. Do not apply globally to binary command payloads, whose lengths upstream preserves.
- Existing split_args now reuses c_string; no tokenization behavior changes.

Minimal unit regressions precede integration reruns: 4 new tests cover confirmed REPL regressions, numeric boundaries/junk/whitespace/NUL, and tag/password C-string views. Provenance: upstream src/redis-cli.c:3726-3743 (`repl` strtol block), :3833 (`-X` strcmp), :1656-1660 (`AUTH %s`). Previously migrated TCL test projections remain intact.

### Concrete differential findings for parent and tester

Verification used `/root/code/redis-cli-rs/artifacts/reference/redis-cli` and `/root/code/redis-cli-rs/target/debug/redis-cli` against pinned reference. All processes had 3-second subprocess/socket deadlines. Tests start a private redis-server with `--port 0 --unixsocket SOCKET --save '' --appendonly no`; cleanup terminates only owned PIDs. Commands below use executable CLI and `-s SOCKET` unless noted. Environment removes REDISCLI_AUTH, FAKETTY, FAKETTY_WITH_PROMPT. Outputs use Python bytes notation. Reference/candidate order is explicit. Repro driver retained at /tmp/rcli-input-review.py (temporary, not a repository artifact).

1. **REPL repeat parser: overflow, empty, and quoted leading space.** No argv command; stdin `b'9223372036854775808 PING\n'`: reference `(exit=0, stdout=b'Invalid redis-cli repeat command option value.\n', stderr=b'')`; candidate `(0, b"ERR unknown command '9223372036854775808', with args beginning with: 'PING' \n\n", b'')`. stdin `b'"" PING\n'`: same reference rejection; candidate sends empty command and prints `b"ERR unknown command '', with args beginning with: 'PING' \n\n"`. stdin `b'" 2" PING\n'`: reference stdout `b'PONG\nPONG\n'`; candidate `b"ERR unknown command ' 2', with args beginning with: 'PING' \n\n"`; both exit 0, empty stderr. Root: main::repl uses Rust parse::<i64> instead of C strtol. Fixed helper above ready for parent consumption.

2. **-X C-string comparison after quoted decoding.** argv `['--quoted-input', '-X', 'tag', 'ECHO', '"tag\\x00suffix"']`, stdin `b'replaced'`. Reference `(0, b'replaced\n', b'')`; candidate `(1, b'', b'Using -X option but stdin tag not match.\n')`. Parent compares full Vec; upstream strcmp sees tag before NUL. Replace only first matching argument as upstream does; helper c_string supports this without truncating emitted data globally.

3. **URI AUTH C-string truncation.** Start private server additionally with `--requirepass pw`. argv `['--no-auth-warning', '-u', 'redis://:pw%00suffix@', 'PING']` (empty host after @ intentionally keeps -s socket and no alternate endpoint). Reference `(0, b'PONG\n', b'')`; candidate `(0, b'NOAUTH Authentication required.\n\n', b'AUTH failed: WRONGPASS invalid username-password pair or user is disabled.\n')`. Root: initialize sends complete decoded password; upstream cliAuth formats user/password using `%s`. Both username and password should use C views; parse should continue preserving decoded bytes.

4. **Manual AUTH does not retry desired database after failed startup SELECT.** Private server requires pw. Setup using reference `--no-auth-warning -a pw -n 1 SET marker db-one`. Test argv `['-n', '1']`, stdin `b'AUTH pw\nGET marker\n'`. Reference `(0, b'OK\ndb-one\n', b'SELECT 1 failed: NOAUTH Authentication required.\n')`; candidate `(0, b'OK\n\n', same stderr)`. Upstream cliSendCommand:2646-2648 calls cliSelect after AUTH argc 2 or 3; candidate execute has no corresponding logic. This changes observable database effects, not just formatting.

5. **Initialization I/O failure aborts before quoted validation.** Controlled fake TCP server accepts a connection, reads full AUTH RESP command, calls shutdown(SHUT_WR), drains to EOF, then closes. Invoke CLI `-p PORT --no-auth-warning -a pw --quoted-input '"unterminated'` with empty stdin. Reference `(1, b'Invalid quoted string\n', b'\nI/O error\n')`; candidate `(1, b'', b'Error: Server closed the connection\n')`. Reference main ignores cliConnect(CC_QUIET) result and proceeds to noninteractive; candidate initialize's ? exits run early. Upstream generic initialization I/O stderr differs as well. Fixture must read full request before half-close to avoid platform-dependent ECONNRESET.

6. **stdin read-error diagnostics and non-TTY REPL exit status.** Pass a directory FD as stdin (`os.open(tempdir, os.O_RDONLY|os.O_DIRECTORY)`), with reachable private server. argv `['-x','ECHO']`: reference `(1,b'',b'Reading from standard input: Is a directory\n')`; candidate `(1,b'',b'Error: Is a directory\n')`. With no argv command: reference `(0,b'',b'')`; candidate `(1,b'',b'Error: Is a directory\n')`. Upstream readArgFromStdin uses perror-specific prefix; linenoiseNoTTY treats fgetc failure as EOF. Candidate propagates both through generic run error handling.

No known unsupported option/mode is counted as a baseline finding above. Warning sequencing for ordinary command-line/environment auth and early option failures matched source; no additional warning bug claimed.

Verification for helper commit:
- `rustfmt --edition 2024 src/input.rs`: pass.
- `rustc --edition=2024 --test src/input.rs -o /tmp/rcli-input-tests; timeout 10 /tmp/rcli-input-tests`: 8 passed.
- standalone owned-module Clippy harness: all targets/all features/locked/-D warnings passes.
- Differential repro script: all six issue groups confirmed; source CR trimming and repeat-prefixed QUIT controls matched and are not reported as bugs.

Commit SHA: the commit containing this section (resolve git log -1); prior implementation commits a170e53 and 45d24e4 already delivered. Parent owns main/session fixes and full compatibility acceptance. No blockers; waiting after commit delivery.

## HELP / completion / hints implementation (new ownership)

Synced parent with `git merge --no-edit main` successfully; no conflicts or untracked files lost. New owned files ONLY: src/help.rs, src/hints.rs, tools/generate-command-metadata.py, data/commands.json and this report. Parent now owns args/input/main/lib/Cargo; none edited for this task. Approved libc and serde_json used. No C CLI forwarding; libc is used only for C-compatible numeric conversion classification/version atoi.

Public API:
- `Help::from_reply(&Reply) -> Result<Help, HelpError>`: validated COMMAND DOCS maps or RESP2 pair arrays, odd dangling keys ignored, subcommands limited to one level. HelpError::Unsupported indicates Error/Nil fallback; Invalid indicates malformed type/bounds. Empty maps yield valid empty help.
- `Help::builtin() -> Help`: pinned embedded static documentation; no source checkout runtime.
- `Help::builtin_for_version(Option<&[u8]>) -> Help`: legacy INFO SERVER version filtering of commands, subcommands and nested arguments. None means disconnected; Some(empty) matches INFO failure. Upstream unusual three-component comparison preserved.
- `Help::integrate_legacy(&mut self, &Reply)`: fallback COMMAND unknown entries, stop on malformed entry, skip arity outside +/-1024, first 4096 entries maximum, preserve unknown-append ordering.
- `help(&self, args: &[Vec<u8>]) -> Vec<u8>`: exact HELP ANSI/CRLF formatting; generic HELP uses existing pinned repl-help.txt; command prefix matches all subcommands; @group matches case insensitively; unknown prints CRLF.
- `complete(&self, line: &[u8]) -> Vec<Vec<u8>>`: full-line replacement candidates, preserves HELP prefix/spacing, HELP groups, case insensitive command matching, sorted builtin/docs order with legacy additions appended.
- `hint(&self, line: &[u8]) -> Option<Vec<u8>>`: RAW getHintForInput output, no terminal leading space. Terminal adds initial space when line does not end in C whitespace. Parent --test_hint prints hint plus LF (None upstream printf yields `(null)`).
- `version_supported(&[u8], Option<&[u8]>) -> bool` exposed for potential parent fallback reuse.

Algorithm faithfully reproduces argument body/token matching, integer/double sscanf-style conversion prefixes, recursive oneof/block arguments, successive optional argument reordering, multiple/multiple_token arguments, longest command prefix and not-yet-space-terminated input words, and upstream repeated-argument bracket quirks (including explicitly documented extra closing brackets).

Metadata regeneration: `python3 tools/generate-command-metadata.py` uses git archive of exact pinned objects, not working-tree files or generated C. Snapshot has 307 top-level + 173 subcommands (480 entries), normalized using upstream generate-command-code.py rules. It embeds full unmodified original hint test asset. Provenance includes upstream repository, pinned SHA, source-path SHA256s, normalization rules and upstream licensing statement RSALv2 OR SSPLv1 OR AGPLv3. No permissive relicensing, package remains publish=false, release policy undecided. This data is retained per explicit user authorization.

Tests migrated with exact upstream expected hint strings:
- FULL tests/assets/test_cli_hint_suite.txt embedded verbatim. Original contains 70 noncomment lines; line 95 is malformed adjacent quotes. Pinned C `--test_hint_file` silently ignores this tokenizer error and reports SUCCESS: 69/69 passed. Unit test asserts exactly 69 matching vectors AND exactly one malformed line at 95; no normalization or silent test skipping. All 69 pass offline.
- tests/integration/redis-cli.tcl malformed COMMAND DOCS modes nested, oddlen, oddspec, oddsubs, oddargs: sentinel `SYNTEST ` -> `synarg123` preserved after malformed earlier entry, nested grandchildren excluded.
- Same file wellformed parent/subcommand: `SYNPARENT ` -> `parentkey`, `SYNPARENT CHILD ` -> `childval`.
- Same file hostile legacy arity/entry bounds: SAFEENTRY present; EVILCMD=1000000 and EVILMIN=i64::MIN absent; INJECTED4094 present, INJECTED4095 absent.
- Additional pure regressions: exact GET HELP bytes, unknown HELP CRLF, case/spacing completion, C-NUL hint boundaries, unknown/partial command hints, invalid server types return errors, legacy version removes GETDEL/LPOP count/SET newer arguments.

Meaningful verification: temporary Cargo harness /tmp/rcli-help-validation imports help/hints/input/resp via public #[path] modules (parent integration registers new modules). `cargo test --manifest-path /tmp/rcli-help-validation/Cargo.toml --locked`: 28 tests passed (8 new help tests, prior input/RESP tests included), full 69-vector asset assertion passes. `cargo clippy --manifest-path /tmp/rcli-help-validation/Cargo.toml --all-targets --all-features --locked -- -D warnings`: pass. `rustfmt --edition 2024 src/help.rs src/hints.rs`: pass. Reference offline original suite independently reports SUCCESS: 69/69 passed.

Integration obligations parent owns: register modules, load help through persistent COMMAND DOCS -> INFO version -> COMMAND fallback ordering, intercept HELP/? before ordinary server dispatch, implement --test_hint/--test_hint_file process diagnostics, wire terminal callbacks, rerun original Tcl integration tests in online/offline/ACL-denied COMMAND DOCS variants. Protocol agent notified directly of raw hint/complete semantics. No full-app compatibility claim from pure suite. Further online/offline differential checks ongoing; report will be updated with evidence/gaps.

Initial HELP commit SHA: commit containing this section (resolve git log -1). No blockers; ready for parent integration while external checks proceed.

## HELP differential correction and final evidence

Initial HELP commit: e3b656e186d28847ea8a8178db3471afd2bd1f7c, integrated by parent. Follow-up SHA: commit containing this section (resolve git log -1).

A broader exact-byte offline HELP comparison found SFLUSH was mistakenly included. Upstream utils/generate-command-code.py:create_command explicitly excludes command_flags EXPERIMENTAL. Added minimal failing unit regression first (`builtin_excludes_experimental_commands_like_upstream_generator`), confirmed failure, then fixed metadata generator to apply the same exclusion. Metadata now contains **306 top-level + 173 subcommands = 479 entries**; provenance explicitly records excluded_experimental_commands=[SFLUSH]. This supersedes initial 480 count. Input JSON SHA provenance retained, including excluded file's hash.

Independent temporary helper /tmp/rcli-help-validation/examples/probe.rs exercises Help directly; /tmp/rcli-help-differential.py compares it against pinned official reference. Candidate never invokes official CLI; reference execution is test-only. Queries cover all 479 command/subcommand topics, all 18 groups, and 5 controls (generic help, unknown topic, extra command arg, uppercase, group extra arg): **502 exact stdout/stderr/status comparisons offline, 502 online, zero HELP mismatches**. Private Unix socket fixtures and owned server cleanup; each reference invocation has 3-second deadline, helper 10 seconds. Both offline builtin and online Help::from_reply pass all 69 valid hint asset vectors, with exactly the same one malformed asset line identified. No byte normalization of HELP outputs.

Correction to earlier report's parent mode note: `Help::hint` returns None for an unknown/no-complete command. Although C source printf uses `%s\n`, pinned optimized binary turns this into puts(NULL) and **segfaults (SIGSEGV, shell status139; Python returncode -11), stdout/stderr empty** for `--test_hint 'UNKNOWN '`. It does NOT print literal `(null)\n`. Helper handles None safely; parent has been notified of this process-level undefined-behavior discrepancy, not requested to introduce a crash. Known-command hint cases and original suites are unaffected. This is an explicit remaining observable gap if parent mode prints `(null)` or handles unknown hints differently.

Independent tester reports original selected Tcl integration **11/11 pass, exit0** on integrated candidate: latest-server full hint suite, offline full hint suite, ACL/legacy full hint suite; all5 malformed DOCS fixtures; wellformed parent/subcommand; odd HELLO3; hostile legacy bounds. Evidence: /root/code/redis-cli-rs/artifacts/upstream-help-candidate-ready/run-*/result.json. Tester tests/upstream-results.json records source/binary hashes. This validates networking/mode dispatch separately from pure helper assertions.

Final checks after correction:
- `cargo test --manifest-path /tmp/rcli-help-validation/Cargo.toml --locked`: 29 tests passed, including 9 HELP tests with the whole asset assertion and malformed fixtures.
- `cargo clippy --manifest-path /tmp/rcli-help-validation/Cargo.toml --all-targets --all-features --locked -- -D warnings`: pass (includes help/hints).
- `cargo fmt --check`, `cargo test --locked`, `cargo clippy --all-targets --all-features --locked -- -D warnings` in worktree: pass (57 inherited integrated tests; current worktree lib does not register new help/hints, so standalone harness remains necessary).
- Re-generated commands.json to /tmp using pinned git archive and compared with cmp: identical; no runtime source dependency.

Unmigrated scope remains full command engine/TTY editing/remote network behavior outside these files. Completion algorithm has direct pure tests; protocol agent owns PTY completion/hints wiring and tests. All requested original hint vectors and targeted malformed DOCS/legacy help assertions are migrated. No edits outside the five owned files. No blockers; awaiting parent instructions after delivering follow-up.

## Cluster manager stage 1

New ownership: src/cluster.rs and this report ONLY. Synced via `git merge --no-edit main`, no conflicts or data loss. No parent files edited.

Public API ready: `ClusterOptions: Default + Clone + Debug`, `enabled() -> bool`; `parse_option(&mut ClusterOptions, &[Vec<u8>], index) -> Result<Option<usize>, Vec<u8>>` returns next index after consumed tokens; `run(&ClusterOptions, &crate::args::Config) -> io::Result<u8>`. Parent registers module, adds Config.cluster_manager and dispatches before ordinary command/REPL.

All pinned --cluster and --cluster-* parser options implemented, including contiguous command argv, multiple weight values and exact duplicate-weight warning, C atoi/atof prefixes, explicit timeout marker, defaults timeout60000/pipeline10/threshold2, flags, source auth, env REDISCLI_CLUSTER_YES. Missing-value/unrecognized options return None for parent diagnostics. Repeated or missing --cluster returns existing pinned usage bytes (stderr/exit1). Parent must handle upstream's late nonflag adoption when manager command initially has no argv. stdin -x/-X currently belongs to parent preprocessing (upstream reads at --cluster parse point; order-sensitive).

Initial runnable paths for all 13 manager commands: create, check, info, fix, reshard, rebalance, add-node, del-node, call, set-timeout, import, backup, help. Creates and maintains actual Rust RESP connections; no official CLI subprocess implementation. Auth uses per-node C-string user/password. Source inspection confirms manager stays DB0 (ignores global -n), unlike ordinary connection handshake. Custom bus ports and -4/-6 hostname discovery supported. Topology CLUSTER NODES parsing, slot ranges/open states, signature agreement and coverage; FUNCTION DUMP/LIST/RESTORE on master add-node; replica assignment/delete reparent; reshard planning; version-based ASM minimum8.4 (IMPORT ranges + dual task polling/cancel on timeout) and legacy MIGRATE with conditional AUTH/AUTH2 only when password exists; weighted rebalance/simulate; source import SCAN + hash tags; backup reuses Rust RDB downloader and writes nodes.json; help output preserves upstream exit1.

Unit tests: 7 added tests pass: parser contiguous args, weight multi-values/duplicate warning, missing values/numeric prefixes, bracketed IPv6 (original cluster test provenance), topology slots/open markers and invalid data, slot range compression, exact hash fixture knowledge from tests/unit/cluster/cli.tcl (tags 06S/Qi/5L5, key9184688->10923, foo->12182). Temporary full-module Cargo harness /tmp/rcli-cluster-validation: inherited63 tests pass plus these7. All-target all-feature locked Clippy -D warnings pass; rustfmt edition2024 pass.

Owned live smoke verification /tmp/rcli-cluster-smoke.py uses private temporary 3-node fixture, startup deadlines and subprocess30s deadlines; only owned PIDs terminated. Pinned server additionally needs cluster-bus-port-protected-mode no, as original Tcl infrastructure configures. Candidate temporary Rust example /tmp/rcli-cluster-validation/examples/cluster-probe.rs uses this module plus parent's parser for ordinary flags. Verified create3 assigns [0-5460],[5461-10922],[10923-16383]; full check coverage; real ASM reshard10923 node3->node1; final check correct coverage and slot counts. All status0, empty stderr. Reference CLI used only by test fixture introspection, never candidate implementation.

Stage1 is NOT full fidelity claim. Remaining work continuing:
- exact replica anti-affinity optimizer (currently interleaving/host selection but no upstream randomized optimization passes), dirty-replica display, TERM-dependent manager color wrappers;
- full upstream fix case distinctions/prompts/random uncovered-slot assignment, owner election conflict/digest verification and legacy BUSYKEY retry handling; initial conservative common repairs present;
- detailed reply/error/validation ordering for import and set-timeout (initial dispatch loads topology first), source --from-askpass mask UI;
- all error-path byte fidelity, backup cluster_errors exact count and JSON unsafe byte escaping parity; timeout/unreachable long-wait diagnostics; order-sensitive -x/-X manager input parent coordination;
- full original20 cluster integration suite and controlled operation/error byte fixtures still required. Do not infer compatibility from smoke; source functions span large state space. TLS not yet supported as agreed initial nonTLS scope.

Commit SHA: initial cluster stage commit containing this report section (git log -1). Ready for parent integration to unblock original20; continuing remaining behavior after first atomic commit.

## Cluster stage 2: repair, migration conflicts, replica optimization

Initial cluster SHA 1eda612ea45e0faeb05052c181cb8ab75f2adde7 integrated. Independent tester reports original tests/unit/cluster/cli.tcl **20/20 pass**, exit0 ~41s, unchanged assertions, immutable artifacts/upstream-cluster-ready/run-*/result.json. This covers create/reshard/blocking/failure/IPv6/function/add-node/last-slot/rebalance auth/custom bus ports; not full manager parity.

Follow-up implementation:
- Ported replica anti-affinity score (same master-host violation10000 per replica; sibling colocations1 per sibling), offender selection and bounded500*nodes swap optimizer; retain changes that do not worsen score. Uses Rust randomized seed/selection, so exact selected replica assignments remain nondeterministic semantic checks, not byte equality. Dirty replica display matches upstream pre-create layout.
- set-timeout<100 and import missing/invalid --cluster-from validated BEFORE topology load; import heading emitted before load. Pure preflight unit regression; byte-verified against reference using unreachable target to prove ordering.
- Legacy MIGRATE always tries without REPLACE first, then BUSYKEY compares binary keys using DEBUG DIGEST-VALUE on both nodes (missing zero digest ignored), rejects conflicting values unless --cluster-replace, retries with REPLACE for equal values or explicit override. Flags placed exactly as upstream (REPLACE then AUTH/AUTH2 then KEYS); no AUTH2 for --user without password. Added pure regressions for original three auth conditions and binary payload/digest behavior.
- Handles a source becoming replica after its last slot by accepting upstream's specific SETSLOT-only-masters error. Fix mode can retry a migration whose source no longer serves the slot after assigning target.
- Replaced initial simplified repair with upstream's four open-slot cases: single migrating/importing, zero migrating+importing key holders, single migrating+multiple empty importers matched by target ID, and lone migrating state closure; unhandled states produce the upstream work-in-progress diagnostic. Multiple-owner conversion, most-key owner election with first-on-ties, per-node STABLE cleanup and topology updates included.
- Coverage repairs split empty/single/multiple key-holder groups; group-specific exact manual prompts bypass --cluster-yes as upstream; random master choice for empty slots, holder choice for single, most-key choice and cold movement for multiple. Local owner changes run MULTI/DELSLOTS/ADDSLOTS/[STABLE]/BUMPEPOCH/EXEC, ignoring errors except ADDSLOTS like upstream callback. Declining all groups preserves failing result. Unreachable-master guard retained.
- Counts check errors for backup nodes.json instead of hardcoding1.

Validation: 11 cluster pure tests pass; prior63 inherited tests included in standalone harness. All-target/all-feature/locked Clippy -D warnings pass. Re-ran private create/check/ASM reshard/check smoke successfully. Controlled SAME-cluster subprocess comparisons against pinned reference: info, check, call PING, invalid timeout on unreachable target, missing import source on unreachable target, help: **six complete stdout/stderr/status tuples identical**. Driver /tmp/rcli-cluster-followup.py; bounded fixtures/owned cleanup.

Still progressing: TERM=xterm logger colors, detailed connection/reply error paths, fallback/failure deadlines/link diagnostics, source password prompt masking, backup error/file nuances, exact interactive reshard read chunking and nondeterministic random ordering. Full repair matrix and import/backup/replicas beyond original20 need separate controlled integration; code paths do not imply verified parity. No edits outside cluster.rs/report. Follow-up SHA is commit containing this section; next stage continues immediately.

## Cluster stage 3: logger, password editor, signed ports, broader fixtures

Follow-up SHA ecf01a3df2e6a9f44ef7428a95453a12d3274d9c delivered. Current stage adds TERM-containing-xterm manager log ANSI wrappers (independent of whether stdout is a TTY), preserving each source log call's separate reset. Healthy info/check/call and help exact-byte tuples match reference with TERM=xterm-256color as well as dumb. Split combined initial setup and info-success/average log calls to preserve ANSI boundaries. Added pure logger regression.

Import source password now uses `crate::terminal::Editor::new().read_password(...)`: masking/single-line behavior and nonTTY no-prompt semantics come from Rust editor, not ad-hoc stderr prompt. It runs before manager subcommand validation/help, as source does. Parent should also consider --cluster-from-askpass on otherwise ordinary (nonmanager) invocations: source asks globally; run() is only dispatched for manager mode, so parent owns that global phase.

Discovered numeric edge through differential probing: source manager retains signed C atoi port in diagnostics, while numeric service resolution wraps nonnegative ports through libc; initial u16 storage displayed a wrong port. Added compile-red type regression first, then changed internal host/bus ports to i32, retaining wire service wrapping. `127.0.0.1:65536` now reports that exact address (not :0) and Connection refused; negative :−1 reports Servname not supported for ai_socktype. Pure address regression passes. DNS/connection errors reported once; INFO transport failure yields source's '[ERR] Node ... is not configured as a cluster node.' rather than generic EOF; ACL INFO error uses '[ERR] Node ... NOPERM ...'. Added minimal INFO-result unit regression.

Broader owned eight-process fixture /tmp/rcli-cluster-extended.py:
- create6 --replicas1 -> exactly3 masters/3 replicas; verify ROLE and healthy state;
- add a seventh empty master, wait for ALL nodes to know it, delete it and verify cluster-known-nodes6. Initial fixture waited only seed node and saw expected CLUSTER FORGET Unknown node during gossip race; fixed fixture convergence, not product semantics.
- info, check, call PING only-masters, valid set-timeout1500: four complete byte/status tuples equal pinned reference on same stable cluster.
- import3 keys from standalone node: reference and Rust outputs equal, source DBSIZE0 after both; each reset/reseed uses owned fixture.
- fix lone migrating state (case4): reference and Rust byte/status tuples equal; marker cleared afterward.
- backup: nodes.json parses with6 records, exactly3 master RDB files written; no claim of RDB payload byte equality (replication/time metadata nondeterministic). Rust RDB downloader reused; candidate never forwards to official CLI.

Temporary scripts are outside repository ownership and use bounded startup/command deadlines and terminate only owned PIDs. All thirteen command paths now have exercised behavior via original20 and additional fixtures, but complete repair/error/interactive state-space fidelity remains unproven. Latest standalone14 cluster tests pass (full harness includes82 inherited module/editor tests); all-target/all-feature/locked Clippy -D warnings pass. Parent worktree not edited. Current-stage SHA: commit containing this section. Continuing repair matrix and remaining error-path validation after delivery.

## Cluster stage 4: boundary semantics and final handoff

Latest delivered stage3 SHA42cfc650442cca9f2f851fba9e619affd9dda6cc. This final follow-up for the current assignment adds:

- Exact configuration signatures from raw CLUSTER NODES slot tokens (lexical token sorting, open markers ignored, no semantic range normalization). More than one node with no claimed ranges is inconsistent; single-node check avoids extra wire command, matching source. INFO and signature errors no longer abort check before coverage diagnostics. Added signature regression.
- Periodic join link diagnostics after source threshold20+floor(nodes*0.15), including handshake/disconnected detection, unreachable bus ports and source-node lists. Pure disconnected-link regression. Group iteration order uses sorted Rust maps where upstream hash-table order is nondeterministic; semantic check only for multi-entry ordering.
- Confirmation reads exactly4 bytes, accepts lowercase 'yes' prefix even when followed by arbitrary bytes, and leaves remaining stdin intact. Interactive reshard reads6-byte count and255-byte ID chunks, discards last byte and drains overlong remainder like source, preserves CR, retries EOF/failed reads as source. Positive/nonzero explicitly supplied --cluster-slots is retained rather than adding stricter validation; negative configured count yields an empty plan like source. Interactive source IDs validated/deduplicated immediately, including source=destination retry behavior and comma edge cases. Added pure read-boundary regressions.
- Multiple-owner repair now sets owner transaction BEFORE other masters' DELSLOTS/SETSLOT and key migration; first-on-equal-most-keys selection retained.
- Import source authentication uses source-specific AUTH stderr diagnostic and I/O handling (including connection trailing period); INFO/DBSIZE/SCAN errors retain 'Source host:port replied with error:' prefix. Source password masking uses editor. Unknown-replica-master warning included.
- Cluster call output/banner and import/conflicting-key displays preserve nonUTF8 bytes and C NUL truncation; no lossy UTF8 conversion for normal command payload output. Minimal binary-call/error newline regression added. No synthetic extra abort line after detailed BUSYKEY conflict diagnostics.

Meaningful verification after these changes:
- Standalone harness: **19 cluster pure tests**, all passing; full harness also runs82 inherited parser/help/RESP/output/session/editor tests (101 total), pass.
- All-target/all-feature/locked Clippy -D warnings pass for full standalone module harness. Project cargo fmt --check, cargo test --locked (70 inherited tests), cargo clippy --all-targets --all-features --locked -- -D warnings pass; parent's module registration remains in parent.
- /tmp/rcli-cluster-fix-matrix.py: all four open-slot repair branches' **full stdout/stderr/status tuples equal reference** on controlled stable topology; empty uncovered-slot repair both succeed and eventually restore16384-slot coverage. Random owner not byte-compared. A second run exposed an invalid test reset: previous migration's higher configEpoch overrode manually restored ownership during gossip, and an immediate coverage assertion preceded gossip convergence. Preserved diagnosis, fixed fixture by bumping reset owner's epoch and waiting all-node ownership/coverage agreement, then reran all comparisons successfully; no output normalization or product workaround.
- /tmp/rcli-cluster-auth-binary.py extends eight-process fixture: source import auth absent, incorrect password, correct password and --cluster-from-askpass all produce **exact reference tuples**; binary cluster call GET ff-a-NUL-b and server-error call produce exact tuples. Replica create/add/delete, valid timeout, import3 keys, case4 repair, backup6 JSON records/3 RDBs continue passing. RDB transfer bytes remain semantic checks due time/replication nondeterminism.
- Reference original20 unchanged cluster scenarios had already passed integrated stage1; parent/tester notified to validate latest atomic follow-ups after integration. No claim that20 scenarios prove all manager compatibility.

All13 requested manager subcommands and every pinned manager parser option have Rust implementation paths; no manager command is stubbed or forwarded to redis-cli. Explicit remaining fidelity/verification limits (do not erase from ledger):
1. Random replica optimizer/uncovered owner uses Rust seed/RNG, not upstream libc rand + hash-table traversal; final random layouts and multi-entry repair/link order are semantic checks, never claimed byte-identical.
2. Global --cluster-from-askpass when no --cluster manager is enabled, parse-point -x/-X input order and late nonflag argument adoption belong to parent's argument/main integration. ClusterOptions exposes all fields; run handles enabled-manager source password prompt before validation.
3. TLS remains outside agreed initial nonTLS implementation; parent's future transport supports it later.
4. Not exhaustively verified: key-bearing multi-owner/open/coverage repair combinations, legacy pre8.4 servers and fault-injected BUSYKEY/ASM cancellation/timeout, import source reconnect semantics, RDB filesystem/I/O failures, nonUTF8 filesystem/node-metadata diagnostics and hostile numeric overflow/NaN weight undefined behavior. Source import reconnect helper has peculiar global-address reuse; current Rust source command I/O returns failure instead of implementing that legacy reconnect loop. This is a known remaining behavior gap, not an unsupported-mode claim.
5. Exact server traffic and rare error logging can still differ on malformed/unreachable peers. Rust guards malformed inputs instead of reproducing C memory errors. Parent retains full compatibility acceptance responsibility.

No edits outside src/cluster.rs and this report. Commit SHA: commit containing this section (resolve git log -1). All stages committed; worktree clean after commit. Report delivered to parent/tester; awaiting parent review/instructions rather than silently stopping.

## Cluster stage 5: source reconnection and assignment completion

Stage4 SHA487dca4bce5f12f9c973c60c4351bdaa5bc85777 delivered. Implemented the remaining import source reconnection loop from pinned reconnectingRedisCommand: after command I/O/EOF, print exact `\r\x1b[0KReconnecting... N\r`, retry global Config host/port (source helper uses GLOBAL address, not --cluster-from), sleep1 second per attempt including success, replace connection and retry command. As source does, reconnect ignores socket, AUTH and SELECT. Context ownership remains memory-safe Rust. Source command errors retain source-node diagnostic prefix. Applied to INFO, DBSIZE, SCAN and MIGRATE import operations.

Added two regressions: exact reconnect notice bytes and owned two-listener socket test proving reconnect switches to global endpoint and sends PING directly without reauthentication/database selection despite configured auth/db. Every fixture accept/read has a deadline; helper has an optional internal test-only deadline, production keeps source's unbounded retry behavior. Test completes in1s and joins both owned workers. Standalone harness **103 tests pass** (21 cluster +82 inherited); all-target/all-feature/locked Clippy -D warnings pass. All changes owned cluster.rs/report only.

External differential retained as a FAILURE, not normalized or skipped: /tmp/rcli-cluster-source-reconnect.py creates an owned3-node cluster, owned standalone global reconnect target, and fake source that supplies INFO standalone/DBSIZE0 then closes on SCAN. With identical argv including -p GLOBAL and --cluster-from FAKE, reference returns **SIGSEGV (-11)** immediately after reconnect notice; Rust returns0. **stdout bytes are identical**, stderr empty for both, status differs. The test assertion remains failing and prints both complete tuples. Source reconnectingRedisCommand frees/replaces only its local redisContext pointer; caller retains stale pointer, consistent with observed fault. No C checkout modified, no source crash reproduced in Rust, no compatibility claim for this undefined C behavior. Parent notified so this remains an explicit compatibility-ledger entry, like unknown --test_hint source crash.

This supersedes stage4's missing-reconnect implementation gap: reconnect functionality is now present, while source crash/status parity remains intentionally unresolved under project instruction to avoid panics on user/network input. Other stage4 caveats remain verification limits, random-semantic differences and parent-owned global phases; TLS remains agreed later transport scope. All13 manager commands and all pinned manager options are implemented in Rust, not a subset or command stub. Original20 integrated pass and controlled cases are evidence only, not full byte-compatibility certification.

Assignment status: implementation and reports committed, ready for parent integration/review. Final cluster SHA is the commit containing this section (git log -1); stage sequence1eda612 -> ecf01a3 ->42cfc65 ->487dca4 -> current. No blockers requiring a user choice. Parent/tester notified; awaiting further review/instructions after delivery.

## Root review evidence: reconnect status is still unresolved

Functional reconnect commit: **16da8b9563d732067eaebe0b52de7a082a843588**. Clarification from root: avoid-panics does NOT rule out a deliberate, narrow terminal signal when exact upstream status requires it. The previous section's safe Rust return0 is **not accepted as a final compatible outcome**. Root will decide any explicit process behavior; input agent has NOT added a broad SIGSEGV rule.

Original failing fixture is retained UNCHANGED at `/tmp/rcli-cluster-source-reconnect.py`; SHA256 **f326f145822c60a2df524e4589dd84e757a475b6033292a9980427b4b00aec7c**. It keeps its failing exact tuple assertion. Parent can run:
```
cargo build --manifest-path /tmp/rcli-cluster-validation/Cargo.toml --example cluster-probe --locked
python3 /tmp/rcli-cluster-source-reconnect.py
```
The temporary manifest imports owned worktree modules and uses libc/serde_json only; candidate example parses manager flags and calls this Rust module directly. The fixture's reference/server paths point at parent's pinned artifacts and its candidate path at the temporary Rust example. It owns all created servers and sockets, with process/socket deadlines and cleanup. No official CLI forwarding in candidate.

Repeated evidence runner is separate: `/tmp/rcli-cluster-source-reconnect-repeat.py` (original unchanged), runnable with python3. It runs5 reference invocations and1 Rust invocation against the same owned cluster/global target/fault model. Complete exact stdout/stderr bytes are saved as hex plus binary/source hashes in **`/tmp/rcli-cluster-reconnect-evidence.json`**. Observed **5/5 reference returncode−11**, Rust0; all six stdout byte strings identical (616 bytes in that fixture), stderr empty. This establishes repeatable observed failure for that fixture/build/platform, NOT proof that every reconnect must crash.

Exact source branch for root review: pinned src/redis-cli.c:2707-2746 `reconnectingRedisCommand` starts with a local redisContext* argument; after EOF on SCAN it prints/flushed reconnect notice, frees c, reconnects GLOBAL conn_info host/port, retries command, and sets only global `context = c` before returning. Import's local `src_ctx` is not updated and cleanup calls redisFree(src_ctx) at :8640 (inspect exact local line via rg if future source shifts). Pointer reuse/allocator behavior determines whether old src_ctx aliases new context. This is **memory-ownership/allocator-dependent UB with deterministic observed outcome in the five controlled trials**, not a proven universal semantic SIGSEGV condition. Do not generalize a signal to all reconnects.

Additional exact-branch detail found during review: C helper also does a buffered `printf("\r\x1b[0K")` after a successful retried command (:2740), before assigning global context. The observed fault loses that unflushed suffix; current Rust port's successful-return path does not append the suffix, so its stdout matches the crashing fixture. A noncrashing reference allocator path may expose that suffix. Root's process-behavior review should consider this buffering point along with cleanup ownership rather than adding an unconditional signal/flush. This is a visible unresolved fidelity detail, not silently accepted.

Status: all functional code committed; **reconnect exactstatus/UB classification remains open for root acceptance**. No Rust panic/UB or signal added. Parent/tester receive evidence paths and commit SHA. This report-only evidence update is the current commit; remaining compatibility goal stays active.

## Whole-CLI option audit and approved regression-only change

New ownership tools/option-fuzz.py/report; parent additionally approved ONLY minimal tests in src/args.rs for lost earlier --show-pushes warnings. Synced latest main with git merge --no-edit main successfully, retained untracked owned option tool, no conflicts. Production parser code NOT edited.

Added args::push_warning_regressions: 21 noTLS /22 TLS tests covering unknown option, missing value, port, timeout, URI scheme/percent decoding, quoted pattern, percentile, analysis conversion/negative samples, unsigned cursor/top, duplicate cluster weights, RESP/socket-cluster conflicts, both LDB missing-EVAL forms, existing warning-retaining stdin/IP/RDB/TLS conflicts, and multiple invalid warning values. Raw ff/80 bytes asserted exactly. Tests explicitly construct controlled full argv[0]='redis-cli' before calling the API that excludes executable; no absolute-path substitution/normalization. CLI audit ALSO sets argv[0] exactly via subprocess executable=PATH for BOTH binaries, so LDB executable diagnostics get independent process validation.

Regression-first results, intentionally RED as requested: `cargo test --locked push_warning_regressions --quiet` ->101, 18 failures/3 passes; `cargo test --locked --features tls push_warning_regressions --quiet` ->101, 18 failures/4 passes. Full untruncated logs /tmp/option-warning-noTLS-red.log and /tmp/option-warning-TLS-red.log. Passing late-conflict assertions prevent parent wrapper fix from double-prefixing warnings; production logic/immediate warning callback remains parent's responsibility. Tests-only commit is the commit containing this section; owned option-fuzz.py intentionally remains untracked until its own useful matrix commit.

First complete matrix evidence (tool still being extended): /tmp/option-fuzz-complete/summary.json, immutable reference/candidate snapshots and per-case argv hex, stdout/stderr binary files/results. 972 cases PER matrix;105/105 source parseOptions spellings covered in BOTH noTLS/TLS. Overall1862 healthy-equal,34 exact mismatches,48 numeric exceptional/possible-cast-UB cases retained separately (not counted healthy). No matching crash/timeout accepted. All controlled wire cases in this version match transcripts and byte tuples.

Confirmed warning bug repro with controlled argv0 redis-cli: `--show-pushes maybe --bad-option` reference stderr is `Unknown --show-pushes value 'maybe' (valid: '[y]es', '[n]o')\nUnrecognized option or bad number of args for: '--bad-option'\n`; candidate loses first line. Same bug affects each early fatal class above and multiple warnings. User approved regressions; parent will fix production.

Separate new finding (NO source test/edit added without approval): TLS `--cluster` alone and repeated --cluster emit noTLS usage text from cluster parser. Source TLS stderr11161 bytes vs candidate9038; noTLS build matches. Repros and exact artifacts /tmp/option-fuzz-complete/TLS/0024 (missing/--cluster), /0453 (repeated command), /0454 (repeated command plus trailing --help, which cannot bypass earlier fatal). Root cause read-only: cluster parse error returns include_bytes(data/help.txt) regardless feature. Parent notified; independent wholeCLI goal stays active.

## Option matrix delivery and corrected-binary rerun

Tool ownership coordinated directly with tester: **tools/option-fuzz.py** is input agent's filename; no other testing tools edited. Standard-library-only Python, reads pinned parseOptions via git show and asserts105 literal option spellings. Each run snapshots executable bytes and SHA256s; current tool also snapshots itself and its hash. Both subprocesses receive EXACT argv[0]=b'redis-cli' via Popen executable=PATH. LC_ALL/LANG C and TERM dumb, REDISCLI auth/preferences/fakeTTY environment cleared except explicit test overrides. No output normalization: each exact stdout/stderr binary file, process status, duration, argv/env hex, expected status label and case result persisted. Selected wire cases record exact argument transcripts against an owned RESP peer. Every subprocess/socket/worker has deadlines; timeout/signal/fixture errors never count healthy, even when both match; IEEE exceptional/possible float-to-integer UB cases stay in a separate retained-exception bucket.

Current deterministic matrix has981 cases per feature build: all105 options' consume+trailing-help, help/version-first ordering, required missing values, consuming another option as a value, conflicts, C numeric whitespace/sign/prefix/hex/overflow, URI schemes/encoding/empty auth/IPv6, raw OsString bytes, quoted input/stdin tags/env auth, output/repeat/DB/HELLO/client name wire effects, warning-before-help/fatal, controlled LDB argv0, and an actual stdin gate for warning timing. No claim of all runtime-mode behavior from parser projections.

Reproduction (choose a NEW artifact directory, snapshots preserve each run):
```
python3 tools/option-fuzz.py --reference /root/code/redis-cli-rs/artifacts/reference/redis-cli --candidate /root/code/redis-cli-rs/target/debug/redis-cli --reference-tls /root/code/redis-cli-rs/artifacts/reference-tls/redis-cli --candidate-tls /root/code/redis-cli-rs/target-tls/debug/redis-cli --artifacts /tmp/option-matrix-new
```
--only selects named cases; inventory still lists105 and empty coverage rows remain explicit. --timeout defaults2s. Exit1 on mismatches OR retained exceptions; zero is reserved for a fully healthy selected run. Numeric held cases must be reviewed separately rather than called passes.

Parent approved warning finding and implemented production fixes independently (including immediate CLI callback, no duplicate warnings, actual argv0 for LDB and TLS-correct cluster usage); input agent edited only approved args regression tests. Parent reports all those unit tests now GREEN in both builds. Local tests-only commit9eef47f remains intentionally red against its pre-fix source and no production logic was edited.

Requested exact original972 matrix rerun used saved immutable old script /tmp/option-fuzz-complete/tool.snapshot.py with fresh current root binary snapshots: **/tmp/option-fuzz-corrected-972/summary.json** ->972 per matrix,105/105 both, **1896 healthy-equal,0 mismatches,48 retained numeric exceptional/possible-UB cases**. noTLS candidate SHA93c554f236965ac7ba1c0e2de6d84ae08bdc4e65cc8dc35b70c782ababa95859; TLS100c407a76cc0013e34ead445b9a32e987dcd18522ced72fdfc60fd38c58720b. Prior first matrix with34 mismatches kept intact. Zero parser mismatches does NOT count48 held cases healthy.

Streaming warning gate rerun: **/tmp/option-fuzz-corrected-streaming/summary.json** ->2/2 healthy,0 mismatches/exception. argv --show-pushes maybe -x --cluster help; stdin left open until stderr observation, then EOF. Both reference/candidate emitted warning BEFORE stdin EOF in both feature builds. The earlier failing gating artifacts remain /tmp/option-fuzz-stdin.

Extended981 matrix evidence **/tmp/option-fuzz-full-extended/summary.json** ->1910 healthy,4 mismatches,48 held exceptions. Only remaining deterministic mismatches were the already-approved password-prefetch issue, twice per build:
- --askpass -x ECHO, stdin b'pw\npayload': reference AUTH pw then ECHO empty, stdout b'\n'; candidate AUTH pw then ECHO b'payload', stdout b'payload\n'. Both status0.
- --cluster-from-askpass -x ECHO, same input: reference ECHO empty vs candidate payload (no AUTH), same stdout difference, status0.
Parent is implementing raw-fd argument/pipe reads to match C's bypass of stdio-prefetched password remainder. No input-agent production edit. Continuing tool state probes for -X/pipe and current-binary revalidation after parent readiness.

Validation: python3 -m py_compile tools/option-fuzz.py passes; actual full matrices and streaming peer cases executed as above; cargo clippy --all-targets --all-features --locked -- -D warnings passes with approved tests. Tool commit is current commit containing this section. Existing reconnect failing fixtures/evidence were not touched. No new Rust regression for unapproved findings. Goal remains active with explicit outstanding prefetch/state issues and held UB cases.

## Prefetch boundaries, delayed delivery, pipe state and finite interval audit

Parent declared both builds stable and explicitly requested immediate snapshots. Preserved them before further edits at **/tmp/option-fuzz-prefetch-ready/** with manifest: noTLS SHA1e30825ce4411200fffc37343c04e4446cd1aa61fced044cb503080fd7742870; TLS2751adcad0e4785a61cb3b4d77ca9d773fadea486aa0104bc76ac05bb61b02bd. These are the libc-getchar/raw-fd prefetch fix, before interval fix; never overwritten.

Extended owned option tool with all requested payload sizes4095,4096,8191,8192,16384 for --askpass and --cluster-from-askpass, each with -x and -X. Three delivery modes:
1. ordinary subprocess communicate (atomic PIPE_BUF chunks);
2. preload ONLY b'pw\n' into an owned pipe BEFORE exec, then release payload only after owned RESP listener accepts client's connection;
3. preload4096 bytes (password3 +payload4093) BEFORE exec, then release remaining payload after the same connection barrier.
Delayed chunks wait50ms after connection, then are written in4096-byte chunks20ms apart. The network connection can only occur after password reading, so this is a real synchronization barrier, not guessing stdio prefetch timing. Producer thread/errors/deadlines are recorded; no source edits. Payload cycles all byte values (including NUL/nonUTF8/newline); exact ECHO arguments and output preserved.

**/tmp/option-fuzz-prefetch-boundaries/summary.json:120/120 healthy-equal,0 mismatches,0 exceptions.** This is5 sizes x2 password flags x2 stdin modes x3 schedules x2 builds. Example4095 payload: immediate delivery ECHO length2, password-only-delayed length4095, initial4k-delayed length2; both clients match exact bytes in every schedule. Confirms buffering mechanism and preserves delayed data rather than blindly discarding a fixed prefix.

Added persistent finite defined interval probes (owned peer, -r2, per-case deadline1s):
- -i4294.967296 => signed long microseconds4294967296 then usleep32 wraps0;
- -i0.0000009 => signed microseconds truncates0.
**/tmp/option-fuzz-interval-current/summary.json:4/4 healthy,0 mismatch/exception**, two PONGs, both builds ~2.6–4.3ms each. Retained red verification on pre-interval-fix immutable snapshots **/tmp/option-fuzz-interval-beforefix/summary.json**: wrap case reference exits0/twoPONG, candidate times out1s afteronePONG and is killed (−9), twice. These are2 concrete mismatches, never healthy; submicrosecond2 cases match. Tool classification now correctly calls healthy-reference/candidate-hang a deterministic mismatch; reference crashes/UB stay retained separately. NaN and out-of-signed-range cast cases remain held, not accepted via these finite probes.

Added ordinary and delayed password+pipe state cases for both password flags. Raw received RESP stream bytes and20-byte ECHO sentinels are retained UNCHANGED. Pipe sentinel randomness is explicitly a separate category; never normalized into deterministic equality. Independent semantic checks require AUTH only for --askpass, then either no payload command (fully prefetched immediate input) or exactly one PING (password-only first chunk, payload released after connection), followed by exactly one20-byte ECHO sentinel. **/tmp/option-fuzz-pipe-prefetch/summary.json: all8 role-pair semantic checks pass, stdout/stderr/status exact in all8; kept as8 nondeterministic records rather than healthy byte-wire claims.** If reference semantic fixture is wrong it is a fixture exception; if reference satisfies it and candidate fails, tool counts a mismatch even though sentinel itself is nondeterministic.

Final fresh full expanded audit **/tmp/option-fuzz-all-current/summary.json**: **1047 cases PER noTLS/TLS build;105/105 option spellings each;2038 healthy-equal;0 mismatches;56 held records** (48 exceptional numeric/possible UB +8 random pipe sentinel records). All8 pipe semantic records true for both roles. Candidate snapshots noTLS99e2622b59e0fa8622c85ddc2dbf967546dc8256b4c2247be9595d39820b3ef0 and TLS2c9afa033491de35aa22e1f4d204af873ab5e962fe90b227c5fbce9da1980533. Run returns1 because held records are not silently promoted to healthy; no timeout/crash counted healthy. Current tool and exact binaries snapshotted inside artifact folder. Old972/981 failures and reconnect crash fixture remain intact.

Checks: python3 -m py_compile passes; all selected boundary/interval/pipe and full matrix executed with deadlines. No production edits. Earlier approved Rust warning regressions9eef47f integrated GREEN by parent; this stage edits ONLY tools/option-fuzz.py/report. Commit SHA is current commit containing this section; earlier useful tool aff78b7 remains independently runnable. Parent/tester notified with exact paths. Whole-CLI goal remains active beyond this deterministic corpus and explicit held cases; await review/new assignment after delivery.

## Raw replication header helper (new ownership, unregistered)

Implemented **src/replication.rs only**, plus this report. No modes/main/module-registration edits. Public API:
```
pub fn send_sync(session: &mut Session, send_sync: bool,
                 diagnostic: &mut dyn std::io::Write)
    -> Result<SyncHeader, SyncError>;
pub struct SyncError(pub Vec<u8>);
pub struct SyncHeader {
    pub length: Option<u64>,
    pub marker: Option<[u8; 40]>,
    pub full_mode: bool,
}
```
All types derive Clone/Debug/PartialEq/Eq. Parent accepted the zero representation explicitly: nonzero numeric is Some(length)/None/full=true; numeric zero (including malformed numeric prefixes) is None/Some([0;40])/full=true; EOF marker is None/Some(exact40)/full=true; CONTINUE is None/None/full=false. Parent's download caller with source out_full_mode=NULL must map CONTINUE to static zero marker separately. Diagnostic writer errors are ignored, as upstream ignores fprintf failures; SyncError contains only the fatal bytes, while prior PSYNC diagnostic is already emitted.

Exact source provenance: Redis **666220065b7cd5073fde6d176dbd278b510c263c**, src/redis-cli.c:9385–9458 `sendSync`. Preserves raw direct I/O, SYNC command vs empty flush, leading LF suppression only, CR retention, 4095 content-byte stopping point of4096 buffer (leaves newline unread), raw C-string diagnostics with NUL truncation, prefix rather than exact matching of +FULLRESYNC/+CONTINUE, mandatory second line even for CONTINUE, no second-line error-prefix check, decimal strtoull whitespace/sign/numeric-prefix/negative wrapping/overflow saturation, exact40 EOF marker with C strlen sufficiency, numeric zero's static zero marker. No arbitrary payload limit added. Standalone module remains unregistered intentionally for parent integration.

Unit-first source-derived tests: **7 tests pass**, covering all above branches, payload preservation, first/second read EOF, raw nonUTF8/NUL errors and write failures. These are migrated assertions derived from the pinned function, not claims of existing named upstream Tcl test migration. Existing upstream replication/RDB integration suites remain unmigrated by this stage and must be exercised by parent/tester after registration; no server-engine tests copied.

Verification commands:
```
rustfmt --check src/replication.rs
rustc --edition=2021 --test /tmp/replication-harness.rs -o /tmp/replication-tests
/tmp/replication-tests
clippy-driver --edition=2021 --test /tmp/replication-harness.rs -o /tmp/replication-clippy-tests -D warnings -A dead_code
python3 /tmp/check-replication-source.py
```
Standalone harness supplies only a minimal Session adapter with the real write_raw/read_raw signatures; tests use an in-memory peer through the same private helper, no sockets/deadlocks. Clippy warning-free (dead_code allowed solely for unregistered public API in standalone harness). Cargo would not compile this unregistered module, so standalone validation is authoritative for this stage; parent must run full cargo checks on integration.

Controlled differential evidence: **/tmp/replication-source-evidence/results.json** contains56 exact matches (28 inputs x send/flush), raw input hex, output/status pairs, pinned source function hash. **write-failure.json** adds2 exact write-failure matches. Script **/tmp/check-replication-source.py** extracts the pinned C function unchanged via git show, compiles it with direct stdin/read and a controlled write stub, and compares to the actual Rust public helper with a stdin Session adapter. Both subprocesses have2s deadlines. Includes full/continue/second-line EOF, malformed numeric/overflow/NUL, raw EOF marker, incomplete/leadingLF/CR, 4094/4095-byte headers; no normalization. Reference/candidate generated harness sources and executables retained in that folder. No crashes or timeouts occurred in these58 cases; this is helper-level evidence, not full CLI/network parity or a claim that UB inputs cannot crash upstream.

Remaining integration: parent must register module and consume it in download/replica; TLS Session transport is reused but no dedicated TLS fixture executed here. No helper functionality intentionally left unsupported. Full CLI RDB writing, final diagnostics and partial-stream behavior belong to parent. Commit is current commit containing this section; report and SHA sent to parent/tester, then await further assignment.

## Connection-only audit ownership: DNS, timeouts, Unix and URI state

New owned files **tools/connection-audit.py**, **tests/test_connection_audit.py** and this report ONLY. Tester notified to remove DNS/connect-timeout fixtures from their queue. No session/parser/main/production edits. Parent is responsible for minimal production unit regressions and fixes for the findings below.

Tool guarantees: Linux `unshare -n` reexec with only loopback enabled; validates interfaces with namespace-aware `ip -j link` (sysfs can describe the original namespace). Therefore no external network or DNS resolver is reachable; `.invalid` names deliberately not used. Requires installed unshare/ip and namespace permission; fails explicitly if unavailable. Controlled argv0 bytes `redis-cli` through subprocess executable=immutable snapshot; no output normalization. Records exact stdout/stderr, argv hex, RESP wire hex+command hex, expected statuses, deadlines, elapsed time and errors. Snapshots both binaries and tool, SHA256s, namespace identity and allocator environment. Isolated synthetic peer observes AUTH/SELECT/PING state. Missing Unix paths are inside owned unique temp directories; cleanup only owned sockets/directories/processes. TCP-refused endpoint is reserved by a bound non-listening socket. TCP backlog1 has two owned connected clients and an independent third connection saturation check. Unix backlog1 has two owned clients and third nonblocking EAGAIN check.

Run (NEW artifact folder, snapshots preserved):
```
python3 tools/connection-audit.py --reference /root/code/redis-cli-rs/artifacts/reference/redis-cli --candidate /root/code/redis-cli-rs/target/debug/redis-cli --artifacts /tmp/connection-audit-new
```
Use TLS-build binary paths for the same matrix; this audits plain transports in both feature builds, not TLS handshakes. --only regex and --timeout (default2s) supported. Exit1 for ANY mismatch or held record. Source provenance: pinned Redis666220065b7cd5073fde6d176dbd278b510c263c, hiredis deps/hiredis/net.c redisContextConnectUnix / redisContextWaitReady / TCP address resolution, redis-cli connection diagnostics and parseOptions URI/flags. These are new source-derived fixtures, not a claim of migration of named existing Tcl tests. Existing original Tcl suite remains tester-owned; no additional original scenarios migrated by this stage.

**/tmp/connection-audit-final-notls/summary.json** and **/tmp/connection-audit-tls/summary.json**: EACH18 cases = **13 healthy-equal,5 concrete mismatches**, including1 candidate process deadline/kill; zero reference process deadlines/signals. DNS badspace/rawFF/empty/::noip all exact; TCP refused and saturated TCP -t.02 exact; Unix missing/rawFF/107-length missing exact; URI auth rawFF+DB, URI then overriding port/password/DB, flags then overriding URI, Unix socket overriding invalid host all exact including server wire/effects. TLS feature build has same five defects. Original initial failure snapshots retained in /tmp/connection-audit-first, /tmp/connection-audit-expanded, /tmp/connection-audit-unix-full.

Concrete unchanged repro findings, sent immediately to parent:
1. `redis-cli -s '' PING`: reference status1 stderr `Could not connect to Redis at : Connection refused\n`; candidate status1 same prefix but `Invalid argument\n`. Source passes full sizeof(sockaddr_un), producing abstract namespace semantics for empty path, unlike std UnixStream.
2. Unix listen(1)+two filled owned clients, `-s OWNED_SOCKET -t .02 PING`: reference immediate status1 `Could not connect to Redis at PATH: Resource temporarily unavailable\n` (nonblocking connect gets EAGAIN, WaitReady rejects errors other than EINPROGRESS); candidate blocks until harness2s kill(-9), stderr empty. This is a mismatch, never a healthy matched timeout. Exact fixture and path in unix--backlog-full/result.json.
3. Path108 and path200: reference status1 ENOENT; candidate status1 `path must be shorter than SUN_LEN`. Source strncpy copies107 path bytes; std UnixStream rejects long paths.
4. Strong endpoint-effects fixture: owned bound107-byte pathname, CLI path is that prefix plus `ignored`. Default reference connects to truncated path, sends exact PING and receives PONG/status0; candidate rejects before connecting/status1. state--unix-truncated-suffix/result.json preserves exact bytes/effects. This is the fifth matrix mismatch (long108/200 counted separately).

**Source allocator caveat confirmed, not silently accepted:** hiredis strncpy107 leaves sun_path[107] uninitialized. Under `MALLOC_PERTURB_=165` the live107-prefix fixture changes reference from success to ENOENT. Evidence **/tmp/connection-audit-allocator165/summary.json**:1 healthy,3 mismatches,1 held-reference-exception; failed reference peer accept held separately, never accepted as healthy or deterministic live-prefix behavior. Empty still ECONNREFUSED and missing long paths still ENOENT in this perturbation. Default observed results are concrete baseline mismatches; universal final-byte behavior is allocator-sensitive UB and cannot be claimed from a native zero-filled sockaddr fix. Tool case records carry this caveat; parent informed before source patch. No crashes observed; the candidate Unix backlog hang is explicitly a process timeout, not UB.

Immutable audited candidate hashes: noTLS4ee925b79e56494a66186700df86eb16db69b74ad9c5a923513548ff0c441c58; TLS395c70d27b5d2dfe3c12acda76e63bd10e49bc8f12cb301286866bc0afa5f912. Reference noTLS295ffaf0bcb64dccdd61023f8b9bf7ccbc1efea269e1db61bb12c5d5f62336cb, TLS6c136c98f2a1269e4a59eeb99d669d21b2d3fa5ad26efe49ae830bc4dd613d29. These are pre-Unix-fix snapshots and remain intact even when root builds change.

Checks: `python3 -m py_compile tools/connection-audit.py tests/test_connection_audit.py`; `python3 -m unittest discover -s tests -p test_connection_audit.py` **8/8 pass**. Unit tests verify classification rejects matched crashes/timeouts/unexpected statuses, candidate hangs/nonconnection, raw byte/wire differences and fixture errors. Actual noTLS/TLS matrices and allocator variant run with deadlines. No Rust source changes; cargo not rerun for Python-only stage. Parent/tester receive current commit SHA and paths; remaining goal is parent native-Unix fix and immutable rerun, then broader connection fidelity (TLS-specific handshakes not covered here).

## Authorized native Unix connection implementation

Parent explicitly transferred **src/session.rs Unix constructor/new native helper+unit regressions ONLY**, with report; parent paused Session edits and continued TLS work separately. Synced main by merge **cf376a2**, inspecting add/add replication and report conflicts: retained parent's integrated replication test/version and preserved connection audit report. No reset, no untracked loss. Actual implementation commit edits ONLY session.rs and report.

Unit-first red evidence **/tmp/unix-session-red.log**:3 regressions failed before production edits (empty path EINVAL instead of ECONNREFUSED; long rawFF path rejected rather than connecting truncated prefix; full backlog stalls past1s). Every owned worker/socket released even on the old blocking failure. After native helper: all3 GREEN; added fourth pure timeout conversion test.

Implementation follows pinned hiredis net.c redisContextConnectUnix/redisSetBlocking/redisContextWaitReady/redisCheckConnectDone and cli_common.c redisConnectUnixWrapper: AF_UNIX/SOCK_STREAM socket; immediate OwnedFd RAII; fcntl nonblocking; C-string path view copied/truncated to107 bytes; fully sized, initialized sockaddr_un; initial EAGAIN fatal (only EINPROGRESS enters WaitReady); poll with configured millisecond budget, EINTR remaining-deadline handling, repeated connect/SO_ERROR checks and source-style failure prefixes; restored blocking before UnixStream handoff. All failure paths release owned fd automatically. Empty full sockaddr has Linux abstract namespace ECONNREFUSED behavior. Raw nonUTF8 path bytes retained.

Timeout conversion ports Config seconds -> truncated timeval seconds/microseconds -> no-timeout if both zero -> ceil microseconds to milliseconds -> long overflow diagnostic/INT_MAX poll clamp. No arbitrary deadline/cap added; clamp is source-defined. C out-of-range float-to-integer casts remain held UB: Rust saturation avoids introducing UB, not a universal equality claim for those undefined values. Only Unix path constructor changed; TCP/DNS/TLS code untouched.

**Explicit retained C allocator gap:** source strncpy107 does NOT initialize sun_path[107]. Rust zero-initializes the entire sockaddr, matching observed default safely, per parent's express authorization. MALLOC_PERTURB_=165 upstream live-prefix failure evidence remains unchanged at /tmp/connection-audit-allocator165; universal allocator-dependent source parity is NOT claimed or emulated. No unsafe uninitialized read introduced.

Checks all GREEN:
- `cargo fmt -- --check`
- `cargo test --locked`: **198 lib +12 main**, doc0.
- `cargo test --all-features --locked`: **199 lib +12 main**, doc0.
- `cargo clippy --all-targets --all-features --locked -- -D warnings`
- Local both-feature builds then immutable copies /tmp/redis-cli-unix-fixed-notls and /tmp/redis-cli-unix-fixed-tls.
- Unchanged owned18-case audit: **/tmp/connection-audit-unix-fixed-notls/summary.json** and **/tmp/connection-audit-unix-fixed-tls/summary.json** EACH **18/18 healthy-equal**, zero mismatch/held, zero process timeouts/signals. Exact output/status+wire/effects, no normalization. Five previous mismatches now pass including empty, backlog EAGAIN, long108/200 and live107+suffix endpoint. TCP/DNS/URI regression cases stay exact. Feature builds tested plain TCP/Unix; TLS-specific handshakes remain parent/tester scope.

Audited candidate SHA256 noTLS **1e9510433278e923665ac32bbb62d9b313d81b128b88c1b1242df9fb102e3bd7**; TLS **466ff94e577ae846530678506166c0dcaa11f275b533ec9dfbcb7566cdd2819e**. Green suite/clippy logs /tmp/unix-session-green.log, /tmp/unix-session-tls-green.log, /tmp/unix-session-clippy.log. Old mismatch snapshots retained. Source-derived unit inventory: empty sockaddr, rawFF107-prefix connection/blocking restoration, full backlog immediate EAGAIN despite positive timeout, timeval rounding/clamp. EINPROGRESS poll branch is ported but Linux Unix backlog produces EAGAIN rather than EINPROGRESS, so this audit does not claim runtime coverage of that branch. Parent must integrate and rerun overall original suite; no full compatibility claim from36 cases. Commit is current commit containing this section; parent/tester notified then await next assignment.

## Actual parent integration rerun and bounded undefined timeout probe

Parent integrated native Unix fix241613d and declared both targets stable. Immediately ran the UNCHANGED default18 matrix against parent target/debug/redis-cli and target-tls/debug/redis-cli. **/tmp/connection-audit-parent-integrated-notls/summary.json** and **/tmp/connection-audit-parent-integrated-tls/summary.json** EACH **18/18 healthy-equal**, zero process timeouts/signals/held. These are parent binary snapshots, not the agent-local earlier builds. Allocator UB caveat remains open separately, not disproved by nominal18 matches.

Added opt-in `--include-undefined-timeouts` to owned connection tool; default18 cases unchanged. With `--only '^undefined-timeout/'`, two owned live Unix probes use -t inf and -t 1e100. New harness regression proves they are opt-in, use owned Unix path and retain exact argv values. **9/9 harness unit tests pass** and py_compile passes. No production edits this stage.

Exact bounded evidence **/tmp/connection-audit-undefined-notls/summary.json** and **/tmp/connection-audit-undefined-tls/summary.json**: EACH2 records classified **held-undefined-float-cast**, EACH raw_classification **mismatch**. This separates observed raw mismatch from source-language UB and does not normalize source or count it healthy. All4 raw tuples:
- Reference: process status0, stdout b'PONG\n', stderr b'', exact RESP PING observed at owned listener.
- Candidate: process status1, stdout b'', stderr b'Could not connect to Redis at '+EXACT_OWNED_PATH+b': Invalid timeout specified\n', no connection/commands/wire. Exact path bytes and full stderr retained in per-case result/output files.
Candidate's peer accept reaches its fixture deadline because the process rejects timeout before connect; candidate process itself exits1 normally, no process deadline/crash. Both source and candidate process timeout/signal counts are zero. Tool exit1 deliberately because held cases remain unresolved.

Pinned source parseOptions converts both seconds and seconds*1e6 to signed long long, out of representable range for these values: C UB. Observed pinned x86 conversion returns MIN rather than Rust saturating MAX, consistent with existing input::interval_micros policy. Source downstream millis arithmetic may additionally overflow signed long for MIN seconds, so universal portable behavior cannot be claimed from this observation. Parent notified with precise tuples; no change to unix_timeout_millis or input helper without parent's narrow policy decision. Earlier MALLOC_PERTURB_ source-address evidence/failing fixtures remain unchanged.

Reproduce against immutable captured parent binaries:
```
python3 tools/connection-audit.py --reference /tmp/connection-audit-parent-integrated-notls/reference --candidate /tmp/connection-audit-parent-integrated-notls/candidate --only '^undefined-timeout/' --include-undefined-timeouts --artifacts /tmp/connection-undefined-new
```
Use TLS snapshot folder for second build. Temporary path remains unnormalized in outputs; optional fixtures are retained in tools/tests and reproducible, reference healthy success is an observed baseline witness rather than a guarantee for UB inputs. Source exception classification and raw result are separate JSON fields. Parent/tester notified with current commit, wait for explicit next production scope. Python-only changes do not require repeating unchanged Rust suites.

## Authorized narrow pinned-x86 timeout conversion correction

Parent explicitly authorized **src/input.rs shared public signed_long + src/session.rs Unix timeout conversion/unit regression**, with optional audit metadata and this report. No other production code edited.

Unit-first **/tmp/unix-x86-timeout-red.log** records `unix_pinned_x86_out_of_range_timeout_uses_int_max` failing before production fix (inf previously returns Invalid timeout specified, expected INT_MAX). Refactored existing interval conversion into **pub fn signed_long(value: f64) -> i64**, with unchanged signed64 half-open range and MIN fallback for NaN/out-of-range, modeling pinned x86 cvttsd2si. `interval_micros(seconds)` now delegates to `signed_long(seconds*1e6)`, preserving interval behavior. Unix timeout now uses `signed_long(seconds) as libc::c_long` for whole seconds and `interval_micros(seconds)%1e6` for micros. No change to Unix socket/address/readiness code, TCP, parser or TLS.

Added helper boundary/truncation regression plus Unix inf/1e100 regression. MIN result is explicitly pinned-x86 observed behavior for language-undefined C casts; universal C/allocator parity remains NOT claimed. Existing source sun_path final-byte allocator gap remains open and its evidence untouched. No UB introduced into Rust.

Validation GREEN:
- cargo fmt -- --check
- cargo test --locked: **200 lib +12 main**, doc0
- cargo test --all-features --locked: **201 lib +12 main**, doc0
- cargo clippy --all-targets --all-features --locked -- -D warnings
- Python audit harness **9/9** and py_compile
Logs /tmp/unix-x86-timeout-{red,green,tls-green,clippy}.log. Local both-feature candidate binaries captured as /tmp/redis-cli-unix-x86-fixed-notls and -tls.

Defined audit kept independent: **/tmp/connection-audit-x86-defined-notls/summary.json** and **/tmp/connection-audit-x86-defined-tls/summary.json** EACH **18/18 healthy-equal**, zero held/process timeout/signal. No normalization. These are new narrow-fix local binaries; previous actual parent integration18/18 evidence remains independently preserved.

Bounded out-of-range audit: **/tmp/connection-audit-x86-rawtuple-notls/summary.json** and **/tmp/connection-audit-x86-rawtuple-tls/summary.json** EACH2 records, ALL **held-undefined-float-cast**, ALL **raw_tuple_equal:true**. Reference AND candidate for inf/1e100: exact (status0, stdout b'PONG\n', stderr b'', RESP PING wire). No process deadlines/signals or peer fixture failures. Original prefixed Invalid-timeout failures retained unchanged under /tmp/connection-audit-undefined-{notls,tls}. Tool adds explicit raw_tuple_equal to avoid conflating raw equality with healthy promotion; raw_classification describes tuple-check result only, overall classification remains HELD even equal. Thus bounded4 cast-UB observations are NOT added to36 healthy cases. Tool exits1 on those held records deliberately. Source cast and possible signed arithmetic overflow are not portable-language guarantees.

Public API addition for parent: `input::signed_long(f64)->i64`; existing `interval_micros(f64)->i64` signature unchanged. Parent receives current commit SHA and evidence, then integration rerun remains parent/tester responsibility. No claim of full CLI compatibility.

## Session command PUSH handling (authorized Session-only scope)

Parent authorized **src/session.rs + report ONLY**, pausing concurrent Session edits. Implemented default hiredis PUSH autofree semantics for command helpers. New API:
```
pub fn set_push_handler(&mut self, handler: impl FnMut(&Reply) + Send + 'static)
```
Session privately stores Option<Box<dyn FnMut(&Reply)+Send>>, defaultNone. `command` sends exactly once then reads until first non-Push, dispatching every Push to the configured callback or discarding it by default. No arbitrary skip cap and no callback Result. `read` remains RAW, `send` unchanged; therefore main's execute/pubsub dispatch keeps ownership of raw PUSH replies. Fresh cluster/raw Sessions defaultdiscard. Parent installs formatting callback AFTER successful initialization only when display enabled; this patch deliberately does not edit main or initialization timing.

Source provenance: pinned666220065b7cd5073fde6d176dbd278b510c263c, deps/hiredis/hiredis.c redisPushAutoFree704, default callback selection837–840 (unless REDIS_OPT_NO_PUSH_AUTOFREE), redisHandledPushReply1035–1042, redisNextInBandReplyFromReader1057–1063 do/while consumption. These are source-derived network unit assertions, not a claim of migrating named original Tcl tests. Parent/tester retains full HELLO/AUTH/SELECT/metadata CLI integration ownership; previously identified initial-PUSH protocol fixture should be rerun after parent callback integration.

Unit-first proof: **/tmp/session-push-default-red.log** default command-beforefix returned Reply::Push(notice), expected Simple(OK). The fixture emits1025 pushes then OK, exercising uncapped consumption. Owned loopback TCP peer has2s accept/read/write deadlines, captures exact sent PING; no external network or borrowed server process. New3 regressions GREEN:
-1025 default pushes discarded, first in-band OK returned; exact single PING observed.
-enabled callback gets both PUSH values in order, including raw0xff/NUL bulk bytes, returns subsequent OK.
-raw read returns PUSH then OK unchanged and DOES NOT invoke installed command handler; send remains exact.

Checks: `cargo fmt -- --check`; `cargo test --locked` **203lib+12main**; `cargo test --all-features --locked` **204lib+12main**; `cargo clippy --all-targets --all-features --locked -- -D warnings`, allGREEN. Logs /tmp/session-push-{green,tls-green,clippy}.log. No input/args/main/TLS/other production changes. Parent integrated tree may have additional independent tests, so these counts refer this worktree. Only remaining integration action is parent's callback wiring and full CLI initialization PUSH differential rerun; no compatibility claim from these3 unit fixtures. Current commit SHA sent to parent/tester, then await assignment.

## Redirect input and REPL CONNECT audit (tests-only ownership)

Owned NEW **tools/redirect-input-audit.py + this report ONLY**. Tester notified; their existing3 redirect tool untouched. No production edits or assertion weakening. Parent receives concrete source tuple/effect counterexamples before deciding production scope/minimal Rust regression.

Source provenance: pinned666220065b7cd5073fde6d176dbd278b510c263c, redis-cli.c cliReadReply2384–2418 (first literalSPACE, second literalSPACE, atoi(slot), lastcolon, untrimmed raw host, atoi(port), interactive %d message), repl CONNECT3769–3774; hiredis net.c554 `snprintf(_port,6,"%d",port)` truncates numeric service to FIVE characters before getaddrinfo. Invalid signed ports use libc service diagnostics; source does not synthesize Invalid port.

Tool: reexec `unshare -n`, enable/verify ONLY loopback, so no external network/DNS; owns origin IPv4 plus targetIPv4/IPv6 listeners (targetport20001 to separate5-digit wrap from6-digit snprintf truncation). Reserves listeners throughout role pair, exact same addresses/ports/bytes, sources/targets have deadlines, owned thread/socket cleanup. Full RESP wire and commands tracked per endpoint/connection. Controlled argv0=b'redis-cli' executable=snapshotted binary; exact stdout/stderr/status/argv/stdin hex, raw_tuple_equal and named expected source status+targetPING count preserved. No output normalization. Runs command and piped-stdin REPL, each FAKETTY/notty; FAKETTY affects output style, stdin is still pipe, not an actual PTY.

Final **/tmp/redirect-input-asserted-notls/summary.json** and **/tmp/redirect-input-asserted-tls/summary.json** EACH **122 scenarios:44 healthy-equal,66 mismatches,12 held-c-null-pointer-ub**. ZERO process timeouts or fixture/reference-expectation exceptions.25 redirect forms x4 modes +11 CONNECT forms x2 styles. Both feature builds same counts and findings. Tool exit1 intentionally. Old first/complete/highport/final intermediate evidence unchanged. All heldNULL fixtures observed reference−11, candidate0; exact tuples kept, never healthy, no broad SIGSEGV emulation proposed.

Concrete minimal counterexamples (ownedtarget20001; PING payload always exact):
- `MOVED 42 127.0.0.1:20001suffix`: source0 stdout b'TARGET\n', targetgetsPING; Rust0 stdout originalMOVED+b'\n\n', no targetconnection. ASK suffix similarly source sends ASKING thenPING, Rust prints originalASK.
- `MOVED 42 127.0.0.1: \t20001junk`: source atoi whitespace-prefix follows; Rust split_whitespace/strictport cannot.
- `MOVED 00042suffix 127.0.0.1:20001` in REPL: source arrow slot[42], Rust slot[00042suffix]; both targetPING. Negative/plus slot prefixes similarly atoi vs literalstring. Empty slot `MOVED  127.0.0.1:20001` source slot[0]/targetPING; Rust returns originalerror.
- `MOVED 42 [::1]:20001`: source1 stderr rawhost[::1] Name or service not known, no target; Rust0 TARGET and target6PING. Unbracketed::1 baseline matches; brackets MUST remain raw, not be stripped.
- `MOVED 42 \xff:20001`: source1 stdoutempty, stderr b'Could not connect to Redis at \xff:20001: Name or service not known\n'; Rust0 stdout originalrawMOVED+b'\n\n', stderrempty/no target. UTF8 conversion improperly prevents redirect processing.
- `MOVED 42 127.0.0.1:20001 ignored:1`: source lastcolon creates rawhost b'127.0.0.1:20001 ignored', port1, failsresolution; Rust ignores tail and reaches target20001.
- signed/large/empty redirect ports: source followsatoi then connectionfails with raw signed/fullint diagnostic, Rust prints error instead of attempting. Example −1 source `Servname not supported for ai_socktype`;65536 source Connection refused with displayed65536. Raw bytes/status differ too.
- **Service counterexamples with actual target effects:** `MOVED 42 127.0.0.1:85537` source decimalservice85537 wraps via getaddrinfo into20001; `:200017` source snprintf keepsfirst5characters20001. Both source0 TARGET+targetPING, Rust originalMOVED/no target. This proves source is neither strictu16 nor simply numericu16wrap for every integer.
- REPL `CONNECT 127.0.0.1 20001suffix` thenPING: source0 TARGET/targetPING; Rust0 no target/two diagnostics displayedport0. CONNECT85537 and200017 same source-success/Rustfailure effect; CONNECT−1/65536/70000 preserve original signedint in TWO source diagnostics while Rust substitutes0. Plus/leadingzeros and junk/empty controls retain exact source assertions.

Source UB separately: missing secondSPACE (`MOVED 42`), no colon (`MOVED 42 nowhere`), TAB replacing secondliteralSPACE.12mode variants perbuild all sourceSIGSEGV observed, candidate outputs originalerror/status0. These are NULL-pointer C UB with raw tuples retained; not claimed compatible and not mixed with66 defined-case mismatches. Port atoi integer overflow and new NUL-containing redirect variants were NOT probed; no claim of all redirect grammar coverage.

Important retained fixture mistake: **/tmp/redirect-input-highport/** expected source targetPING for arbitrary ephemeralport+65536; when sum had6 digits source snprintf truncation reached a different service, so all6 classified held-reference-expectation. Kept unchanged, never accepted as healthy or expectations silently weakened. New fixed-low-ownedtarget counterexamples preserve sourceexpectedtarget=1 and demonstrate BOTH wrap and truncation independently. **/tmp/redirect-input-owned-service/**12 exact counterexamples retained before finalmatrix.

Reproduce (new folder):
```
python3 tools/redirect-input-audit.py --reference /root/code/redis-cli-rs/artifacts/reference/redis-cli --candidate /root/code/redis-cli-rs/target/debug/redis-cli --artifacts /tmp/redirect-audit-new
```
--only regex selects cases; --timeout default2s; TLS feature build tested with corresponding binary paths. Immutable audited candidates: noTLS **a059cab75f71c63e25201437ee4f2ea448e7bd6092099c40d018f0923efa311e**, TLS **193c289b9d2325cfc6808b0a2126a41eb15af23a59ef2194abcf362a423fe6e2**. Manifests retain reference/tool hashes and namespaceidentity. Checks: py_compileGREEN; direct raw RESP decoder assertions cover full binaryFF/NUL command and EVERY partial-byte boundary;25redirect-case inventory asserted. Actual122 matrices both run; no Rust changes, no cargo rerun needed.

These are NEW source-derived fixtures, not migrations of existing named upstream Tcl scenarios; existing originalcluster/redirect integration remains tester scope. No claims of fullCLI parity, realTTY coverage, integeroverflow behavior or CUB equivalence. Currentcommit sent parent/tester; production remains awaiting explicit scope approval, then wait for next assignment.

## Authorized redirect/CONNECT/signed-port/native resolver implementation

Parent transferred production ownership args.rs, main.rs redirect/CONNECT/port adaptations, session.rs TCP resolver/port adaptations, cluster.rs Config.port type adaptations, units/report. Merged latest main **22ae68e**, inspecting conflicts and preserving parent f81fc37 sticky context error field/copy_error/gates/test plus has_push_handler. Parent separately approved the narrow connected_server_version correction below. No other production files edited; Unix native helper, sticky errors, PUSH handler, TLS transports and prior tests retained.

Public API changes: **Config.port is i32** (previouslyu16); **pub args::atoi(&[u8])->i32** provides C whitespace/sign/decimal-prefix/signed-long saturation then pinned int conversion. Explicit-p remains immediate0..65535 validation. REPL CONNECT and redirect keep signedint without that CLI range guard. Cluster changes are ONLY Config.port assignments/test numeric conversions (no manager algorithms). Config.host_bytes is authoritative to TCP lookup; host String remains a lossy companion for existing interfaces.

Main redirect ports/slot now parse C-string bytes, first literalSPACE then second literalSPACE, lastcolon, atoi(slot/port), raw host including brackets/spaces/nonUTF8; empty host retains prior raw host. Arrow writes raw byte message with canonical signed numeric slot/port. Missing separator/colon returnsNone safely, retaining upstreamNULLUB divergence as explicitly held, never emulating memory faults. The old bracket-trimming unit was a false assumption: replaced with source-provenanced exact preserved-bracket assertion; previous source/candidate failure evidence intact at /tmp/redirect-input-asserted-{notls,tls}/redirect--bracket-ipv6--*/result.json and Git22ae68e oldunit. No official assertions weakened.

Unix TCP lookup now directly uses raw host CString + initialized6-byte C service buffer (first5ASCII decimal chars, exact hiredis snprintf size), native getaddrinfo AF_INET/SOCK_STREAM, AF_INET6 retry ONLY on resolutionfailure (not connectfailure). Addresses owned by a Drop/freeaddrinfo guard; checked family/length and unaligned reads copy V4/V6 into std SocketAddr without escaping C pointers. gai_strerror text used directly, no invented u16 rejection; service conversion/wrap remains libc-defined observed behavior. Existing stream I/O/connecttimeout code unchanged. **NonUnix fallback explicitly unvalidated**, including raw/service behavior; only pinned Linux target verified.

Unit-first preserved RED:
- /tmp/redirect-parser-unit-red.log numeric suffix redirect previouslyNone instead of target, wrongslotprefix handling.
- /tmp/redirect-uri-unit-red.log initial URI-wide-int premise (see corrected sourcecaller below).
- /tmp/redirect-service-unit-red.log six-digitservice failed to reach owned five-digit socket using old resolver.
- /tmp/redirect-uri-caller-guard-red.log missing immediate-u guard allowed later--help instead of fatal.
New exact units cover rawFF/NUL arrow/hostname, literalspaces/lastcolon, slot signedprefixes, byte-preservedIPv6brackets, previousrawhost, safe missingseparator behavior, atoi signedint boundaries/C whitespace, service snprintf signedboundaries, libc5-digitwrap/V6sockaddr and actual six-digitservice connection. Existingunitassertions maintained except explicitly corrected false assumptions.

**URI premise corrected from verified caller, parent acknowledged:** cli_common.c522/528 parseRedisUri uses atoi, BUT redis-cli.c2805–2811 immediately checks0..65535 after-u, same as-p. Final parser preserves atoi internally and restores this caller guard before later flags/help. The incorrect intermediate port acceptance and raw failure tuples remain unchanged at **/tmp/redirect-production-uri-{notls,tls}** (not normalized or silently passed). New guarded unit asserts internal signedatoi plus public immediatefailure; parent expressly approved correction. SourceURI85537/200017/-1/65536/intlimits are Invalid server port/no connection, unlike REPL CONNECT/redirect, where those signed/fullint values reach resolver.

INFO correction authorized separately: connected_server_version validates reply, then Bulk/Verbatim returns info_version(info), preservingNone for valid missingredis_version; Error retainsSome(empty). legacy_help I/OErr stillSome(empty), sticky I/O gate remains untouched. Errorfirstassert preserved; missingBulk secondassert nowNone with pinned cliGetServerVersionFromContext sourcecomment and immutable fixtureJSON SHA256 **dc98a0ad9fdd8e026ffedc5317ec06a52bc32d587023962194b14b823e449ed9** (artifacts/help-info-before-review/info-missing-version/reference.json). RED /tmp/help-info-missing-unit-red.log captures oldSome(empty) vsNone. Ran tester-owned **tools/help-metadata-regressions.py UNCHANGED**, exact7cases **7/7 eachfeature** at **/tmp/redirect-final-help-info7-notls/** and **/tmp/redirect-final-help-info7-tls/**. Includes ERROR, missingkey and EOF plus nil/PUSH cases, exact outputdigest/status/wire assertions; no testerfile edits.

Final validation:
- cargo fmt -- --check; git diff --check GREEN
- cargo test --locked **219lib+18main**, doc0 GREEN
- cargo test --all-features --locked **222lib+18main**, doc0 GREEN
- cargo clippy --all-targets --all-features --locked -- -D warnings GREEN
- Python py_compile GREEN; direct RESP full/rawFFNUL/ALLpartial-boundary decoder assertions and default25case inventory retained
- **/tmp/redirect-final-122-notls/summary.json** and **-tls/** EACH unchanged122: **110 healthy-equal,12 held-c-null-pointer-ub, ZERO defined mismatch**. All66 earlier defined failures fixed, including owned20001 effects for85537wrap and200017snprintf truncation, signedCONNECTdiagnostics, rawhostFF/brackets/slots. Held12 stillsource−11/candidate0; neverhealthy.
- Optional separate URI suite added via --include-uri-ports + --only '^uri/'; default122 unchanged. **/tmp/redirect-final-uri38-notls/summary.json** and **-tls/** EACH **28 healthy-equal,10 held-c-atoi-overflow-ub, ZERO defined mismatch**. All10 held raw_tuple_equal:true, but never healthy. Includes signed/intlimits/decimalprefix/empty/junk/DBsuffix, IPv6, rawFFhost, out-of-int-range/strtoloverflow. Caller-guard sourceexpectations corrected from wrong intermediate premise; prior failedfixtures unchanged, no originalofficialassertions changed.
- Native resolver regression **/tmp/redirect-final-connection18-notls/summary.json** and **-tls/** EACH **18/18 exact**, no held/timeouts/signals, covering previous DNS/timeout/Unix/URIstate behavior.
- ALL above final audits have ZERO process timeouts; exceptions remain separatelyheld. TLS feature builds audited plainTCP/Unix; fullTLSengine unit tests passed but no new TLS-specific handshake fixture claimed.

Audited final candidates noTLS **aebec5f00d343f84553fc60a16ccba45d7261bd2a54d51ee46ca874dea5c46e0**, TLS **c1b68c25984c796066ee09bc8b823f533eef5185e7dc7ab10546f8b2d565f365**; immutable binaries /tmp/redis-cli-redirect-final-{notls,tls}, manifests/tool/binaries inside each audit folder. Logs /tmp/redirect-production-{green,tls-green,clippy}.log. Original122 and URI pre-fix failures remain intact. Held NULL-pointer, int overflow and prior allocator-uninitialized-byte/float-cast gaps remain explicit; no universalCUB or fullcompatibility claim. Originalnamed Tcl cluster/CLI suites remain parent/tester integration responsibility; these source-derived units/fixtures do not count unrelatedserverengine tests as coverage. Parent receives currentcombinedcommit SHA to integrate before LDB36, then await nextassignment.

## Final unchanged full option1047 + immediate warning refresh (tests-only)

Parent explicitly requested refresh after Config.port/URI caller/native resolver and f1e1aa0 REPL explicit flush changes. **No production or tool changes, no case expansion, no assertions changed.** Copied BOTH parent binaries immediately before runs at **/tmp/option-final-parent-snapshots/**; manifest records actual parent checkout HEAD **aa1706f5bb074a40b374302f0692f7930e71ba64** at snapshot time (parent reported latest production f1e1aa0), exact original paths and SHA256s. Executed existing tools/option-fuzz.py UNCHANGED; tool SHA256 **5b4e58cb4f3afd7daad13524fa2c0f81f2964aa08c5cbb3126262f8d9e0df12c**, identical to prior /tmp/option-fuzz-all-current run. Immutable noTLS candidate **586f42677e7d76aae1cce0cc7135a51cf76d4a990248c2decfb7773258a9fba9**; TLS **a26f647c3e8594bffba65afe0a1fe4fa53b40847eb9f6bbf33d8b629e242b738**. Pinned reference hashes remain295ffaf0...336cb and6c136c98...13d29. Complete hashes/manifests stored, original binaries not overwritten.

Full invocation:
```
python3 tools/option-fuzz.py --reference /tmp/option-final-parent-snapshots/reference-noTLS --candidate /tmp/option-final-parent-snapshots/candidate-noTLS --reference-tls /tmp/option-final-parent-snapshots/reference-TLS --candidate-tls /tmp/option-final-parent-snapshots/candidate-TLS --artifacts /tmp/option-final-parent-full
```
**/tmp/option-final-parent-full/summary.json**: EXACT **1047 cases PER profile**, all **105/105 pinned source options covered in EACH**, **2038 healthy-equal,0 mismatches,56 retained exceptions**. Total2094 scenario/profile records. Raw stdout/stderr/status and wire retained; controlled argv0 exactlyredis-cli via executable=, unchanged C locale/TERM/environment handling, raw OsString bytes/no normalization. No process timeout or signal occurred, and none counted healthy. Full audit exit1 is intentional because56 held records remain unresolved, not a test regression.

Verified held identity set `(matrix,name,exception_category)` is EXACTLY EQUAL to prior /tmp/option-fuzz-all-current: **36 numeric-exception-or-cast-ub +12 c-float-to-integer-overflow +8 nondeterministic-pipe-sentinel =56**. No held record promoted even when raw tuple equal. All8 pipe reference/candidate semantic_wire_assertions true, random sentinels still raw/unmodified and stillheld. Existing failed fixtures and all earlier UB/allocator evidence untouched. No new concrete mismatch, therefore no broad cases or production followup introduced.

Separate same-binary immediate-warning streaming invocation adds ONLY `--only '^warning-before-blocking-cluster-stdin$'` and fresh --artifacts /tmp/option-final-parent-streaming. **summary.json:2/2 healthy-equal**, zero mismatch/held, exit0. Reference AND candidate in BOTHprofiles set warning_before_stdin_eof:true; exact early bytes b"Unknown --show-pushes value 'maybe' (valid: '[y]es', '[n]o')\n" observed while stdin still held open, then exact full stdout/stderr/status1 after EOF. No duplicate-warning normalization. Full1047 run independently includes same gate and passes both, separate2 records are repeated verification, not additional unique coverage.

Previously PROVIDED actually executed port/redirect evidence recorded here WITHOUT rerunning, per parent request:
- /tmp/redirect-final-122-{notls,tls}/summary.json EACH **110 healthy+12 heldNULLUB**, no defined mismatch.
- /tmp/redirect-final-uri38-{notls,tls}/summary.json EACH **28 healthy+10 heldatoiUB** (raw equal remainsheld), no defined mismatch.
- /tmp/redirect-final-connection18-{notls,tls}/summary.json EACH **18/18 exact**, no held/timeouts.
These prior immutable port-fix snapshots have their own candidate hashes (aebec5f0...c46e0 / c1b68c25...5f365), distinct from CURRENT parent refresh hashes above; do not conflate different binary snapshots. Existing prior7/7 HELPMETADATA BOTH evidence remains /tmp/redirect-final-help-info7-{notls,tls}. No 122/38/18 rerun performed this stage, no fullcompatibility claim.

Checks: actual unchanged1047x2 audit and independent streaming2 completed with deadlines; full summary counters/105coverage/held set/pipe semantic assertions inspected. No Rust or Python code changed, so no redundant cargo or broad test reruns. Commit changes ONLY this report; parent/tester notified with SHA and exact paths, then await next assignment.

## Bounded backup filesystem byte fidelity (cluster-only production)

Ownership: **src/cluster.rs backup filesystem diagnostics +new tests/cluster_backup_paths.py +report ONLY**. Parent/tester notified reserved test filename. Synced native-stdio/current parent integration via35cd68f (main conflict inspected, retained parent's native writer and explicit REPL flush; no agent changes to main/session/args). Later merged parent helper commit **f8fd7a395acc8be24ab90118593963073a2d7871** throughde282f4, preserving workingcluster changes. Final patch edits onlycluster/test/report. Config.port:i32, raw resolver, sticky errors, PUSH and stdio changes preserved.

Provenance: pinned666220065b7cd5073fde6d176dbd278b510c263c, redis-cli.c **clusterManagerCommandBackup8693–8775**, raw `%s` for directory andnodes.json, separate cleanup `clusterManagerLogOk("[ERR] Failed to back cluster!\\n")` despite failure. Source rawRDBfilename path already preserved by modes backend. No cluster algorithms changed.

Reproduction with COMPLETE controlled topology: one fixed-IDmaster, advertised validIPv4 endpoint/busport, all16384slots assigned, consistent INFO/CLUSTERNODES replies, no open slots. Same listener/port/topology AND same raw path reused sequentially for reference/candidate. Paths include byteFF, with missing directory, existing regular file and valid directory. Each runs TERM=dumb/xterm, total6 fixtures perbinaryprofile; Ccluster logs color even redirected forxterm. Source/candidate argv0 exactlyredis-cli via executable=, auth/preferences/faketty env cleared, LC_ALL/LANG C, no normalization. RESP/rawSYNC wire captured; fixture replies andpayload are deterministic. No real server process/external network required, all endpoints owned loopback. Per-process/socket/worker deadlines and owned cleanup.

**Before failure evidence /tmp/cluster-backup-paths-before-complete/**: ALL6 streamtuples mismatch. RawFF was replaced with EF BF BD in directory errors, nodes.json save log and finalOK. Missing directory cleanup incorrectly RED rather thanGREEN. Existingnon-directory incorrectly combined patherror andcleanup under oneRED ANSI call, whereas source hasRED+reset thenGREEN+reset. Valid paths alreadyhad identicalRDBfile/nodesJSONbytes but stderr/wire also differed due extraREPLCONF, preserved rather than normalized. Earlierpartial /tmp/cluster-backup-paths-before records a PythonPath(bytes) fixture bug after4cases and is NOT counted healthy; fixed fixture uses raw-byte open, fullbefore6 rerun retained.

Unit-first seam extracted from current text(path) rendering: **/tmp/backup-path-unit-red.log** newrawpath regression failed FF vsUTF8replacement. Then fixed purebyte formatting and raw logwrapper, without changing existing general ANSI assertions. New2 units GREEN: rawC-string path/NUL termination; separateRED+GREEN exactprefix/suffix and raw nodes.json construction (preserves repeated/trailing separators). New helper builds prefix+rawpath+suffix, writes via **crate::stdio::stdout()**. Existing log_bytes delegates to byteformatter identically, existing ANSIlogtest untouched. backup() uses these rawmessages for missing/stat/non-directory/save/finalOK and sourceGREEN failurecleanup; no path.display()/text() interpolation remains in those logs. nodes.json filepath bytes append exactly as source, filesystem still uses modes::path.

**Parent dependency explicitly authorized:** existing valid-case extraREPLCONF gap reported immediately; sourcegetRDB(node) sendsSYNC directly while candidate calledCLI download_rdb (two extraREPLCONF commands+stderr lines). Parent supplied **pub(crate) modes::backup_rdb(&mut Session,&Config)->io::Result<u8>** in f8fd7a3, direct sharedtransfer backend. Changed ONLY backup's call fromdownload_rdb tobackup_rdb after helperREADY+merge; **functions_rdb=false retained**. Did NOT editmodes. Directbackend contextdisconnect/success and fatalCexit semantics owned/verified by parent; ourfixture now verifies no extraREPLCONF and samewire. This dependency must be integrated before cherry-picking backupcall patch (already on parentmain).

Final **/tmp/cluster-backup-paths-final-notls/summary.json** and **/tmp/cluster-backup-paths-final-tls/summary.json** EACH **6/6 PASS**, exit0: ALL exact stdout/stderr/status tuples, rawwirecommands, filenames/filebytes, expectedstatus and fileassertions. Missingpath status1/no files; existingregularfile status1/owned18bytes unchanged; validdirectory status0 withnodes.json and oneRDBfilename. Same ANSIbyteprefix/reset boundaries preserved forxterm. ZERO timeouts/signals/fixtureerrors. Fixed31-byte syntheticSYNC payload (includingNUL/FF) checks transfer/file-state parity only: it is NOT a realserver-generatedRDB and no engine restore/RDBvalidity claim is made. No dynamic realRDB contents claimed byteequal. NodesJSONbytes and fixed syntheticfile bytes separately captured in per-role file-state, fulloutput/wire not normalized or filtered. Fixture/binaries/SHAmanifest snapshots retained inside each folder.

Checks allGREEN: cargo fmt -- --check; git diff --check; cargo test --locked **225lib+19main**, doc0; cargo test --all-features --locked **228lib+19main**, doc0; cargo clippy --all-targets --all-features --locked -- -D warnings. Newrawpath units2/2 and existing logassertions pass. Pythonpy_compile and actual6x2 controlledmatrix pass. Sharedglobal Cargo target was blocked by unrelatedprojects; stopped ONLY own waiting shell/cargo after verifyingPIDs+cwd, then used **CARGO_TARGET_DIR=/tmp/rcli-backup-path-target** for finalchecks/builds. Aborted waitingrun not a testpass. Final logs /tmp/backup-path-final-{full-green,tls-green,clippy}.log; immutable candidates /tmp/redis-cli-backup-paths-final-{notls,tls}. Broad originalcluster20 NOT rerun, as no manager algorithms changed and parent already haslatest20pass.

Explicit remaining limitations/byte paths: nodes.json fopen/write-failure branch is unchanged and NOT exercised by these3 filesystem states; Rustcurrently propagates std::fs::write error to generic managerlog whereas source prints raw `Could not save nodes to: PATH`+GREENcleanup. This is a source-inspection gap, needs its own failing controlledfixture before claiming those error paths compatible. NonUnix rawfilesystem behavior unvalidated. Metadataerrors other thanENOENT and actual encryptedTLSbackups not exercised; TLSfeaturebuild tested plainownedTCP. No full backup/cluster parity claimed from6fixtures; sourceallocator/NULL/intoverflow gaps elsewhere remain untouched. CommitSHA sent to parent/tester; report thenwait.
