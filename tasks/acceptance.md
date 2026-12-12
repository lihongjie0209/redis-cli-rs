# Current acceptance checkpoint

Full compatibility remains NOT ACCEPTED. Results below belong to the recorded immutable builds; they do not automatically transfer to later source changes. Earlier records remain historical evidence.

Current hosted evidence is scoped to production **537c97e12829ac60e957c2558c54c5eb0e800020**, not automatically to this documentation commit:

- Public repository [lihongjie0209/redis-cli-rs](https://github.com/lihongjie0209/redis-cli-rs); [CI4 run48991478456](https://github.com/lihongjie0209/redis-cli-rs/actions/runs/48991478456) completed **13/13 jobs successfully**: five native targets × default/TLS, quality, and two original Linux suite jobs. Linux x64/ARM each passed release288+22 default and292+22 TLS; Mac Intel/ARM each285+22 default and289+22 TLS; native MSVC260+23 default and264+23 TLS. Release Clippy/build passed on each; quality fmt/Clippy and Python181 passed. Independent report/artifact audits, not local cross-compilation, establish these finite native results.
- Every default job passed native smoke5; every TLS job passed smoke7, including **two actual encrypted positive** PING/binary ECHO cases with SNIlocalhost and decrypted-request evidence. These do not establish TLS shutdown/error/identity-negative or encrypted-pipe parity. Each MSVC build additionally passed the actual FILE child regression (pending LF/NUL/non-UTF8 stdout, exact stderr, native status37) and both strict **plaintext** pipe cases, including application bytes/status/known wire/peer EOF. The TLS-feature pipe receipt is still plaintext; prior empty-output MSVC RED receipts remain preserved. See protocol-report's CI4 two-profile receipt and testing-report's overall receipt.
- Original unmodified Linux suites passed reference-first then candidate: **91 default CLI, 82 actualTLS CLI, 20 default cluster each**; all status0, errors/exceptions/skips0, no timeouts/blockers/partial selections or altered assertions. Independent readback verifies raw marker counts and exact result fields. Pinned official source remains666220065b7cd5073fde6d176dbd278b510c263c. These source/build/transport scopes are distinct from matrix package binaries; there is no original TLScluster20 or original Windows/Mac suite claim.
- Separate default-only [manual POSIX run48991484536](https://github.com/lihongjie0209/redis-cli-rs/actions/runs/48991484536), diagnostic a46691b with production base537c97e, passed all three native Linuxx64/MacARM/MacIntel jobs. Each ran two healthy C stdio source observations FIRST, then one valid PUSH/held-PONG CLI observation: all12+12+20 assertions, heldEMPTY, exact final bytes/status/wire and cleanup pass. Prior ARM8a5/Intelc824 early-visibility REDs remain immutable. This closes that measured Mac stdio gap, not official Mac C CLI parity or byte-timing equality. The manual replacement workflow is not merged into main.
- Linux CI archives remain **not-accepted** producer artifacts. Native Windows/macOS archive publication still requires actual selected runtime/native-library notice and linkage provenance review. Static import checks, native execution and the bounded FILE/pipe results do not grant redistribution or full release acceptance. No0.1.0 release is accepted here.

Earlier scoped receipts below retain their original source and feature limits; they are not implicitly rerun at537c97e:

- Registered Windows FILE adapter a6fe938 independently passes complete actual GNU default260 library+22 executable and TLS264 library+22 executable tests. Immutable builds pass strict held-PUSH gate1 each, positive5/7, plainpipe2/encryptedpipe1 and unchanged staged-PING native console restoration control. Source/raw/status/wire/close assertions are checked separately; no MSVC/static-exit/macOS or universal rendering claim. Earlier premature output remains RED. Receipt artifacts/windows-stdio-root-pins/verified-summary.json.
- Registered TLS socket closure77f2c82 separately passes independent GNU encryptedpipe1/plainpipe2/TLS7 on frozen416ce94, including raw-eof-no-notify. Complete native TLS263+22 before the FILE adapter and CRT-inventory12 synthetic guards pass. CRT EINTR4/WSAEINTR10004 fixture errors remain retained; production error mapping is unchanged. Python139 after producer canonical-JSON gates passes; three new inline CI ownership parser tests also pass.
- Registered Windows pipe integration after a232022 and parent fixture/lint corrections: Linux all-feature291 library+22 executable tests; actual GNU Windows default259 library+22 executable tests; Python107; Linux all-feature/all-target and GNU Windows all-target Clippy with warnings denied plus formatting pass. Independent native Python/peer run passes both strict pipe cases, including exact output/status, known RESP framing and orderly peer EOF. Its random20-byte marker remains separately checked, not asserted equal across processes.
- Earlier registered checks at 8a7802a: Linux all-feature 291 library +22 executable tests; actual GNU Windows default-feature 247 library +22 executable tests; Python harness63; formatting and all-target/all-feature locked Clippy with warnings denied pass. Windows is native execution via WSL interoperability, not a cross-check-only claim. Earlier complete checks at c5b3aef: default: 281 library + 22 executable tests, TLS: 285 library + 22 executable tests, formatting and all-target/all-feature locked Clippy with warnings denied pass. Debug and release binaries build. Python harness: 49 tests pass.
- All 105 option paths are implemented. The unchanged 1047-case audit per build records 2038 healthy exact matches, zero mismatches and 56 explicitly held observations. Held cases remain outside healthy parity.
- Optimized f647a89 passed unchanged original default 91/91 (20.831s) and actual TLS 82/82 (21.585s). Optimized c5b3aef passed unchanged original cluster 20/20 (40.403s), after its targeted receipt was sent. TLS-specific 13/13 remains evidence for its earlier snapshot. Named artifacts and binary hashes are in tests/upstream-results.json.
- Optimized390d27c passed general differential 150/150 per feature build, default native stdio 30/30 (26 exact + 4 visibility checks), and encrypted command 20/20 including peer-close behavior. Those checks do not claim encrypted transport from the TLS-feature general suite.
- Raw-flag snapshot/display/JSON fixes passed eight feature-matched comparisons across debug/release and both builds. Extra cross-reference/self observations remain separately recorded. The coherent byte-ID migration at e30575b passed 24 feature-matched FF/NBSP backup and operational Case3/delete-node comparisons across debug/release and both builds. Debug controls passed 35 per build. Separate raw-replica and passive distinct-FF/FE identity fixtures passed eight exact comparisons; old lossy identity failures remain retained. These fixtures use plain TCP even for TLS-feature binaries.
- Registered c5b3aef host migration and comma grammar passed 104 targeted comparisons: host diagnostics/grammar 20 across four builds, private mapped-host backup 16 across four builds, and debug controls 68. Parent checked all 20 runner statuses plus source/raw fields. Complete request streams, output/status, files and effects are retained at artifacts/host-root-c5b3aef-targeted. Namespace probes use private files-only NSS and, for backup, a private hosts mapping; they are not ordinary DNS or encrypted-transport evidence. Old byte-loss/grammar failures and invalid initial setup attempts remain retained. A separate c5b3aef advertised-host MIGRATE fixture passed eight debug/release comparisons, with raw host bytes, complete RESP and modeled key effects. Its private NSS/plain TCP/synthetic ACK scope does not establish a real migration engine or arbitrary MEET behavior.
- Raw-slot repair passed canonical, alias, prefix, first-peer and repeated Case3-cache scenarios on registered builds, including complete RESP, stdout/stderr/status and STABLE effects. Targeted optimized checks also pass. Earlier ordering, extra owner queries, state-casing and cache failures remain retained; these bounded results do not imply arbitrary repair parity.
- Ordered snapshot/backup 21 and independent source-golden 8 pass on their recorded builds. The pinned insertion-only dictionary helper matched 4487 C-oracle cases; tools/cluster-dict-oracle.py preserves the unchanged corpus and source provenance for reproduction.
- Unix pipe acceptance includes controlled modes 7 per build, encrypted streams 63, notify-order 3, and the unchanged original pipe scenario on plain and actual TLS. Random ECHO bytes are retained and checked semantically; they are not claimed byte-equal.
- EVAL-file 5, hint-file 4, INFO/help metadata 7, handshake 20, PUSH 39, replication 37 and RDB-body 14 have scoped independent evidence. Native stdio 30 fixed abort-buffer loss and ignored-write behavior; earlier failures remain retained. See docs/coverage.md and agent reports for exact snapshot/transport scopes.
- The unchanged official cluster suite explicitly skips TLS; its zero-assertion guard is not coverage. A separate TLS-only three-node create/check/call smoke validates TLS 1.3, plaintext port 0, 16384 slots and three masters/PONGs. Raw CLI tuples differ and are not byte-parity evidence.

Other open dimensions include additional advertised-host/MEET behavior, real-engine migration, locale-dependent queries and unvalidated error/platform paths. Windows default executables link and pass owned-loopback PING. The retained real-console silent-exit failure was corrected by the Windows adapter; registered minimal/staged-PONG and three source-gated editing controls pass, with console modes restored. Full terminal rendering, Unicode and advanced TLS/platform paths remain unaccepted; positive encrypted smoke has the limited scope recorded above. The two defined plain-pipe failures now pass after nonblocking reply handling and explicit owned plain-socket closure; native encrypted pipe/lifetime initially failed strictly with reset10054 despite matching application output. The bounded owned-inner-socket closure now passes independent registered-root verification for its GNU/OpenSSL3.5.10 snapshot. Windows FILE buffering has scoped registered GNU evidence and CI4 native staticMSVC FILE-child/plain-pipe acceptance above; the earlier blanket statement that staticMSVC termination is unmeasured is superseded for those cases only. Default Mac stdio held-output behavior now has source-first native evidence on both architectures. Other non-Linux stdio/termination paths, non-Linux assertion diagnostics and advanced platform behavior remain unvalidated; release packaging gates remain open. Raw replica references and passive distinct IDs now have bounded process evidence; this does not validate every identity consumer. Upstream allocator-dependent debugger restart/import reconnect faults, missing redirect delimiter NULL faults, undefined numeric conversions and Unix pathname termination behavior remain explicitly held rather than healthy matches. Finite passing suites do not establish complete parity.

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

## Registered native Windows unit completion and local evidence review

At 8a7802a, fresh GNU Windows default-feature test executables run 247 library and22 binary tests successfully. The first library launch failed in WSL UtilAcceptVsock before entering the test harness; raw stderr is retained separately, and the unchanged executable retry passes247/247. The binary run passes22/22. Records: artifacts/windows-native-unit-final. GNU C99 RESP runtime selection resolves the former hexadecimal-double failures; blocking receive timeout remains fatal as specified by the pinned hiredis source. This does not claim MSVC runtime or Windows TLS parity. Linux all-feature291+22, Python63, fmt and all-feature/all-target Clippy pass.

Parent independently read back the local reviewed evidence archive:1825 regular members,1823 payload hashes/sizes and1824 checksum lines verified; archive SHA256 d9572275733048ebde450bd0d3864cb459de15f03c248b8ae032b9a52b116ee4. The archive is local only, with its original frozen selection/cutoff; no upload, evidence deletion, build-cache cleanup or publication occurred. Held/supplemental sets remain excluded.

## Registered Windows plain-pipe completion

The shared source loop now uses Windows WSAPoll and nonblocking reads. It drains
buffered replies on EOF and avoids applying a blocking receive timeout to pipe
polling. The global Session sticky-timeout rule is unchanged. A standard native
Winsock lifetime oracle separately proves that ExitProcess with a live socket
causes reset10054 in both fixtures, whereas closing the socket first gives EOF.
Only actual plain TCP is disconnected before returning from Windows pipe; TLS
is deliberately untouched. No extra shutdown call was added.

Independent registered binary e0a05736d1dfe1102e69858c8791581d48b77ac7f49af8cd3797e9ed58a9ed86
passes both unchanged strict cases under native Windows Python3.13, with the
peer native as well. All source/app/status/known-wire/peer assertions pass.
Receipt: artifacts/windows-pipe-root-independent/verified-summary.json. Earlier
0/2 application failures and the intermediate0/2 peer-reset failures remain.

Full registered tests found an inherited-nonblocking-mode bug in the owned PUSH
mock, not production: recv returned10035 before its command arrived. The helper
now explicitly sets blocking mode before its finite timeouts, as the earlier
cluster mock already did. Original red and corrected259-pass logs remain at
artifacts/windows-pipe-root-tests and windows-pipe-root-tests-corrected. The
binary22-pass retry follows a retained WSL UtilAcceptVsock startup failure before
the test harness; no product failure was retried or relabeled. Main's non-Unix
success mapping was split from the Unix fallible subscription continuation to
remove an actual cross-target Clippy error without changing I/O behavior.
