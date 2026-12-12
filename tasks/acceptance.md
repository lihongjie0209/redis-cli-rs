# Current acceptance checkpoint

Full compatibility remains NOT ACCEPTED; the original first-integration record below is historical and superseded only where newer evidence exists.

Latest complete-check checkpoint (390d27c; subsequent test receipts are scoped to their recorded snapshots):

- Locked Rust checks pass: 255 library + 22 executable tests without TLS; 259 library + 22 executable tests with TLS. Formatting and all-target/all-feature Clippy with warnings denied pass.
- All 105 option paths are implemented. Latest unchanged 1047-case audit per build records 2038 healthy exact matches, zero mismatches and 56 explicitly held observations. Held observations remain outside healthy parity.
- Latest unchanged original suites passed default 91/91 after the REPL diagnostic flush fix and TLS 82/82 again after the native SSL-read change (artifacts/native-ssl-read-original-tls82/run-agov7m5n, exit0, 25.167s). Cluster 20/20 passed again after the ASCII ID fix (artifacts/ascii-id-original-cluster20/run-2t5197i2, exit0, 40.339s); TLS-specific 13/13 remains evidence for its earlier snapshot. These results are not automatically transferred to subsequent changes.
- Unified native stdio passed 30/30 cases per build, including 26 exact process cases and four separately classified visibility checks. Earlier 14/30 and 21/30 failures remain retained.
- Encrypted RDB/functions stream audit passed unchanged 60/60 after matching fatal tool exit cleanup. Three optional encrypted pipe cases also passed, with randomized ECHO sentinel bytes retained and validated semantically rather than claimed byte-equal.
- The EVAL fread fix has unit coverage for empty/partial reads after an I/O error; independent unchanged five-case process validation passes on both builds (artifacts/eval-file-reader-fixed-default and -tls). Backup nodes.json save handling passes ten exact process/wire/file-state cases per build. Ordinary TLS command errors pass 20/20 including peer-close behavior; the shared SSL read change also passed the unchanged 63-case encrypted stream regression (snapshot ccc196b46e0313563df08f5af17cc1656eec65bf37115fac19f18739167b5b5c). Hint-file open/read ordering passes four exact cases per build. Python harness unit tests pass 37/37.

Uppercase cluster ID preservation and lookup fixes passed independent expanded backup16 + guarded lookup1 on both builds (17/17 each); preceding14/16 failures remain retained. The Unix pipe transport-read/event-loop fix passed independent controlled modes7 on both builds, encrypted streams63 and notify-order3, and the unchanged original Piping raw protocol scenario on default and encrypted TLS (one assertion group each). Random ECHO sentinels remain separately validated semantics, not claimed byte equality. Ordered migration/import metadata fixes passed independent owner21 on both builds, plus eight independent source-golden cases on the registered raw-presence build, including mixed keys, expansion, duplicates and 2tail; prior17/21 and6/8 failures remain retained. The pinned insertion-only dictionary helper also matched4487 C-oracle cases. The raw-slot repair fix independently passed canonical, numeric-alias and numeric-prefix scenarios on both registered builds, including complete raw RESP, stdout/stderr/status and STABLE effects; configured-owner COUNT queries are absent and legitimate nonowner queries retained. Case3 first-peer selection is unit-covered but its full CLI path is not yet accepted; no general repair parity is inferred from these bounded cases. Raw non-UTF8 cluster metadata remains under review. The unchanged official cluster suite explicitly skips TLS; its zero-assertion guard run is not encrypted coverage. A separate live TLS-only three-node create/check/call fixture passed source-first and candidate semantic checks (TLS1.3, port0, 16384 slots, three masters/PONGs); raw CLI tuples differ and are not byte-parity evidence (artifacts/live-tls-cluster-smoke-corrected). Earlier passing suites do not waive these scopes.

Other open discrepancies include upstream allocator-dependent Lua-debugger restart/import reconnect faults, missing redirect delimiter NULL faults, undefined numeric conversions and Unix pathname termination behavior. These are retained as explicit gaps, not healthy matches. Additional platform and error-path dimensions remain unvalidated. Finite passing suites do not establish complete parity.

## Earlier checkpoint (historical)

At main a3db8d2, after argument warning/stdio, inherited signal, interval and scan fixes:
- Rust:180 library+12 executable tests pass; all-target/all-feature locked Clippy -D warnings passes. Python harness17 tests pass.
- Parent baseline149/149 passes at artifacts/parent-stdio-scan-baseline. Parent did not rebuild the candidate during this run; frame companion snapshots retain candidate SHA25699e2622b59e0fa8622c85ddc2dbf967546dc8256b4c2247be9595d39820b3ef0.
- Parent raw RESP frame60/60 passes at artifacts/parent-stdio-scan-frames; exact raw streams/status and immutable binary snapshots retained.
- Independent option audit corrected972cases/build:1896 healthy exact matches,0 mismatches,48 exceptional/UB observations held separately. Independent password-prefetch boundary120/120 exact matches spans both builds, -x/-X, both password flags, five lengths and three delivery schedules. Agent artifacts and source provenance are recorded in input-report.md; no normalization.
- Earlier original suite milestones91/91 ordinary integration,20/20 cluster,82/82 TLS integration and13/13 TLS-specific assertions remain evidence for their recorded builds; they are not implicitly transferred to current source.

Unit-first regressions added for repeat-delay microsecond truncation/wrap and scan cursor numeric prefixes. Full-process repeat wrapping and complete-RESP two-page scan probes matched outputs/status/wire. An initial quick scan probe used recv without framing and was invalid; it is withdrawn, not counted. Persistent independent scan signal/cursor fixtures and original terminal/stdin reruns are in progress.

Remaining observed discrepancies include upstream Lua-debugger restart and import-reconnection crashes, malformed reply assertions/null dereferences, ordinary latency reconnect/interval fidelity under active repair, and uncompleted platform/build/adversarial matrix dimensions. Healthy finite passes never waive those gaps.

---

# First integration acceptance

Status: foundations implemented and reviewed. FULL COMPATIBILITY NOT ACCEPTED.

Parent reviewed and integrated independent protocol/input/testing commits, plus ordinary-command transport/session implementation. Three HERDR agents remain associated with independent worktrees listed in project.md; implementations have reported and await parent direction, testing completes persisted regression evidence. Parent is responsible for review and final acceptance.

Evidence at this checkpoint:
- 57 integrated Rust unit tests pass (50 library + 7 executable); cargo fmt and all-target/all-feature Clippy with -D warnings pass. Four Python harness regressions pass, including the short-overlay Unix socket budget.
- Independent redirected differential: 149/149 cases pass. artifacts/testing-expanded/summary.json. Includes stdout, stderr, status, command transcripts/server state, URI and quote migration, C repeat/NUL semantics and spontaneous push regressions. Finite partial suite only.
- Command stdout PTY protocol/render fixtures: 112 ordinary cases pass in artifacts/pty-review; the seven explicit upstream BigNumber exit1 cases pass after correcting harness expected-failure rules in artifacts/pty-bignum-reviewed. The original PTY summary labels seven cases unhealthy under the withdrawn generic exit0 rule; corrected rerun evidence is separate. This is not full interactive terminal coverage.
- Official unmodified integration/redis-cli Tcl suite: 91 [ok] assertions, exit0, about 20.35 seconds. artifacts/upstream-reference-short/run-exyocly0/result.json and stdout.log.
- Rust candidate under that same original suite: reverse-search/history assertions fail; timeout at45 seconds, NOT PASS. artifacts/upstream-candidate-short/run-37afpw4n/result.json and stdout.log.
- Earlier original-suite attempts in long artifact paths were HARNESS BLOCKED by Unix socket length and are withdrawn as candidate evidence. Short overlays fixed this; sources and assertions remain unchanged.

Unit-first fixes include custom -d/-D separator ordering, quiet initial connection diagnostics, recursive unsupported BigNumber formatting, spontaneous push rendering, C repeat recognition and C-string views, and failed database selection pending after manual AUTH. Parent independently rechecked manual AUTH database restoration, handshake EOF before quoted-input validation, and directory-stdin diagnostics using the input agent's controlled review script; these four extra scenarios are not yet persisted in the reusable differential suite and are not counted among its149 cases.

Open final acceptance work remains all unimplemented switches/modes (105-option inventory), complete interactive history/editing/completion/hints/preferences/signals, TLS/build/platform matrix, cluster manager and redirection edges, diagnostics/scanning, pipe, replication/RDB, Lua debugger, malformed protocol/error equivalence and parser acceptance limits. See docs/coverage.md and agent reports. No skipped, timed-out or merely semantically equivalent case counts as byte parity.

Next priority: exact line editing and reverse-search behavior using the original suite, while keeping its assertions unchanged. Expand small Rust unit regressions for deterministic logic before exercising expensive process/PTY tests. All release work remains blocked on full ledger validation and license policy; no remote was created or publication performed.

First-round agents have all reported completion and are waiting for parent direction. New Git repository and first integration round are complete; full-equivalence implementation remains open. Parent working tree and original Redis checkout are clean.
