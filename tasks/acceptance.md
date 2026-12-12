# Current acceptance checkpoint

Full compatibility remains NOT ACCEPTED; the original first-integration record below is historical and superseded only where newer evidence exists.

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
