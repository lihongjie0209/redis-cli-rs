# Current acceptance checkpoint

Full compatibility remains NOT ACCEPTED. Results below belong to the recorded immutable builds; they do not automatically transfer to later source changes. Earlier records remain historical evidence.

- Complete checks at c5b3aef: default: 281 library + 22 executable tests, TLS: 285 library + 22 executable tests, formatting and all-target/all-feature locked Clippy with warnings denied pass. Debug and release binaries build. Python harness: 49 tests pass.
- All 105 option paths are implemented. The unchanged 1047-case audit per build records 2038 healthy exact matches, zero mismatches and 56 explicitly held observations. Held cases remain outside healthy parity.
- Optimized f647a89 passed unchanged original default 91/91 (20.831s) and actual TLS 82/82 (21.585s). Optimized c5b3aef passed unchanged original cluster 20/20 (40.403s), after its targeted receipt was sent. TLS-specific 13/13 remains evidence for its earlier snapshot. Named artifacts and binary hashes are in tests/upstream-results.json.
- Optimized390d27c passed general differential 150/150 per feature build, default native stdio 30/30 (26 exact + 4 visibility checks), and encrypted command 20/20 including peer-close behavior. Those checks do not claim encrypted transport from the TLS-feature general suite.
- Raw-flag snapshot/display/JSON fixes passed eight feature-matched comparisons across debug/release and both builds. Extra cross-reference/self observations remain separately recorded. The coherent byte-ID migration at e30575b passed 24 feature-matched FF/NBSP backup and operational Case3/delete-node comparisons across debug/release and both builds. Debug controls passed 35 per build. Separate raw-replica and passive distinct-FF/FE identity fixtures passed eight exact comparisons; old lossy identity failures remain retained. These fixtures use plain TCP even for TLS-feature binaries.
- Registered c5b3aef host migration and comma grammar passed 104 targeted comparisons: host diagnostics/grammar 20 across four builds, private mapped-host backup 16 across four builds, and debug controls 68. Parent checked all 20 runner statuses plus source/raw fields. Complete request streams, output/status, files and effects are retained at artifacts/host-root-c5b3aef-targeted. Namespace probes use private files-only NSS and, for backup, a private hosts mapping; they are not ordinary DNS or encrypted-transport evidence. Old byte-loss/grammar failures and invalid initial setup attempts remain retained. Advertised-friend, MIGRATE and MEET host behavior is still separately unmeasured.
- Raw-slot repair passed canonical, alias, prefix, first-peer and repeated Case3-cache scenarios on registered builds, including complete RESP, stdout/stderr/status and STABLE effects. Targeted optimized checks also pass. Earlier ordering, extra owner queries, state-casing and cache failures remain retained; these bounded results do not imply arbitrary repair parity.
- Ordered snapshot/backup 21 and independent source-golden 8 pass on their recorded builds. The pinned insertion-only dictionary helper matched 4487 C-oracle cases; tools/cluster-dict-oracle.py preserves the unchanged corpus and source provenance for reproduction.
- Unix pipe acceptance includes controlled modes 7 per build, encrypted streams 63, notify-order 3, and the unchanged original pipe scenario on plain and actual TLS. Random ECHO bytes are retained and checked semantically; they are not claimed byte-equal.
- EVAL-file 5, hint-file 4, INFO/help metadata 7, handshake 20, PUSH 39, replication 37 and RDB-body 14 have scoped independent evidence. Native stdio 30 fixed abort-buffer loss and ignored-write behavior; earlier failures remain retained. See docs/coverage.md and agent reports for exact snapshot/transport scopes.
- The unchanged official cluster suite explicitly skips TLS; its zero-assertion guard is not coverage. A separate TLS-only three-node create/check/call smoke validates TLS 1.3, plaintext port 0, 16384 slots and three masters/PONGs. Raw CLI tuples differ and are not byte-parity evidence.

Other open dimensions include advertised cluster hosts, host-bearing MIGRATE/MEET, locale-dependent query behavior and unvalidated error/platform paths. Windows default executables now link and pass owned-loopback PING, but a verified real-console fixture observes silent exit before its prompt; the native console editor adapter is active work. Non-Linux stdio/assertion semantics and TLS packaging remain unaccepted. Raw replica references and passive distinct IDs now have bounded process evidence; this does not validate every identity consumer. Upstream allocator-dependent debugger restart/import reconnect faults, missing redirect delimiter NULL faults, undefined numeric conversions and Unix pathname termination behavior remain explicitly held rather than healthy matches. Finite passing suites do not establish complete parity.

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

## Native Windows unit audit after console integration

The registered GNU Windows test targets first failed to compile: test-only fs imports were unavailable and a Unix-native service test referenced its Unix-only helper. aa2e7df fixes those test compilation scopes without removing Unix assertions. Actual native execution then found library240 pass/4 fail; binary22 pass. Full records: artifacts/windows-adapter-root-checks/windows-library-tests.stdout and windows-binary-tests.stdout.

The session/source-reconnect fixes retain blocking timeout poisoning. Pinned hiredis net.c explicitly treats Windows blocking recv timeout as fatal. The partial-frame test now uses actual Windows nonblocking polling, waits until the partial bytes are buffered, then restores blocking mode; a new native timeout test verifies the original fatal error remains even after the peer sends a reply. No production polling-timeout exemption was retained. The reconnect fixture explicitly resets accepted sockets to blocking because Winsock inherits the nonblocking listener mode. Abstract TimedOut diagnostics no longer reinterpret CRT ETIMEDOUT as a Windows system error number; Unix diagnostics are unchanged.

Actual Windows filtered session14/14 and reconnect1/1 pass; the two matching Unix regressions pass, formatting and all-feature Clippy pass. Records: windows-session-source-semantics.json and matching logs in artifacts/windows-adapter-root-checks. RESP hex-double failure is separately assigned to the standard MinGW C99 runtime binding; full-library acceptance remains pending its integration. This is not general Windows networking or non-Unix pipe acceptance.
