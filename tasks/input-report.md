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
