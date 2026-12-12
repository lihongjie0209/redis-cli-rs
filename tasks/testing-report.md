# Independent testing report

In progress. Owns tools/, tests/, docs/coverage.md and this report only.

Reference pinned to 666220065b7cd5073fde6d176dbd278b510c263c. Read AGENTS.md,
docs/contracts.md, upstream tests/integration/redis-cli.tcl,
tests/unit/cluster/cli.tcl, tests/support/cli.tcl and
 tests/assets/test_cli_hint_suite.txt. Source checkout is never modified.

Reference build initially inherited enclosing repository Git metadata. This was
caught by parent before acceptance. Rebuild now injects pinned release.h,
overrides Makefile release_hdr and removes release.o. Shared binary manifest
records source SHA independently of reported version/build metadata.

Harness: Python stdlib, all modes crossed with deterministic RESP fixtures,
stdout/stderr/status/request byte comparisons, explicit deadlines, retained
artifacts, per-side isolated Redis and sorted key/DUMP state checks, command
stdout PTY entry point. Fully interactive PTY remains a gap.

New requirement accepted: migrate as many upstream CLI tests as practical,
preserve provenance/exact assertions, enumerate unmigrated tests; prioritize
minimal parser/input/format unit regression before bug fixes, retaining external
verification. Pure rendering unit assertions are being migrated by protocol
agent; no duplicate external-work request is delegated. Inventory contains all
literal CLI options including cluster flags, and all upstream CLI declarations
and hint vectors. Cluster/server-engine tests are not claimed as coverage.

Validation results and commit SHA pending. Candidate binary not compiled yet;
parent integration is required before candidate validation.

First reference-self-test (before metadata correction): 133/133 passed, raw
artifacts /tmp/rcli-self and log /tmp/rcli-self.log. Not accepted as final
provenance validation. Corrected rebuild is running. Discovered outer upstream
Makefile races its recursive builds when passing both targets with -j4; build
script now invokes src/Makefile directly to share one dependency graph.

Added all eight URI integration regressions from redis-cli.tcl:1539-1615,
preserving exact PONG newline assertions and NOAUTH substring assertion, plus
byte/status/state comparisons. These complement input-agent parser unit tests.

CORRECTION: all initial self-test pass counts are WITHDRAWN. Parent found an
invalid HELLO map key (+proto) that caused upstream JSON mode assertion aborts.
Byte equality alone accepted identical crashes. Fixed to bulk $5/proto, added
socket-level fixture regression and equal-crash rejection regression, and now
require exit 0/no timeout for every valid reply fixture. Never change candidate
to reproduce a fixture-induced assertion abort. Healthy self-test is rerunning.

Provenance rebuild complete: shared CLI reports
`redis-cli 255.255.255 (git:66622006)`. Source full SHA in manifest. Make's shell
expression still ran with release_hdr override; final script disables the
metadata generator ONLY in the isolated copy after injecting pinned release.h.
Rebuilt release.o and relinked both binaries. Manifest asserts reported SHA.

## Accepted redirected milestone

Corrected reference self-test: 141/141 passed, /tmp/rcli-self-accepted/summary.json
and /tmp/rcli-self-accepted.log. Ordinary valid fixtures require exit0; the seven
BigNumber modes require exactly stdout empty, stderr `Unknown reply type: 13\n`,
exit1, no timeout. The explicit exception is pinned upstream behavior, not an
allowance for crashes. Added failing-then-passing harness unit regression for
this distinction; three harness tests pass.

Integrated candidate: 141/141 passed using
/root/code/redis-cli-rs/target/debug/redis-cli (parent build ae7043d).
Artifacts retained at /root/code/redis-cli-rs/artifacts/testing-candidate;
log /tmp/rcli-candidate.log. No candidate failures in this partial suite.
Every reply crosses seven output modes including custom -d/-D delimiters;
state checks cover binary -x/-X, repeat, quoted input and REPL parsing; all eight
URI original PONG/NOAUTH assertions retained with real Redis. PTY command stdout
verification is being run by parent separately; full interactive PTY remains GAP.

Inventory corrected: underscores in option names (including --test_hint and
--test_hint_file), actual test_* invocation names instead of fixture strings,
separate unported hint vectors, and partial AUTH/URI status. Builder default is
repository artifacts/reference; --output selects the absolute shared directory.

Checks: Python compile and three harness unittests pass. cargo fmt --check passed.
cargo test --locked and clippy --locked cannot run in this testing worktree:
Cargo.lock absent in base checkout, and owned scope excludes lockfile. Parent
reports 47 integrated unit tests passing; integrated checks remain parent-owned.
Commit for final milestone follows; original Tcl runner is next separate commit.

## Original upstream runner

Added tools/run-upstream-tests.py: fresh pinned git archive per run, symlinks
candidate CLI/reference server into overlay only, original assertions unchanged,
Tcl dependency checked, no package installs, explicit outer and Tcl deadlines,
new process group cleanup, retained overlay/logs/manifest and binary hashes.
Default integration/redis-cli; --suite cluster selects unit/cluster/cli.
Initial candidate smoke run with 15-second deadline TIMED OUT (exit124), not a
pass. Evidence: artifacts/upstream-candidate/run-0tvr1hho/result.json in main
shared workspace. Requested 45-second candidate/reference runs follow.

## Expanded targeted review probes

149/149 redirected cases pass at artifacts/testing-expanded (main shared root),
log /tmp/rcli-expanded.log. Added exact invalidation and INFO FAKETTY push bytes,
three strtol REPL edge cases, positive REPL repetition, quoted NUL -X tag and URI
NUL password truncation. Both new push fixture expectations also self-tested
2/2 against official reference, /tmp/rcli-self-push. This supersedes only the
case count of the 141-case milestone; it does not imply broad parity.

Original 45-second runs at artifacts/upstream-{candidate,reference}-45 both
blocked by HARNESS path length: server logs report Unix socket path too long.
The Tcl harness misreported repeated busy ports. These are NOT candidate failure
or upstream pass evidence. Short /tmp overlays are now retained via artifact
symlink; short-path reference/candidate reruns are in progress.

## Original assertion execution evidence (short overlays)

Reference: original integration/redis-cli Tcl suite completed exit0 in 20.350s,
91 `[ok]:` assertions, zero `[err]:`. No assertions edited. Evidence:
/root/code/redis-cli-rs/artifacts/upstream-reference-short/run-exyocly0/result.json
and stdout.log. Underlying source /tmp/rcli-up-avh30fw7 retained via source link.
This validates the original CLI integration unit, not cluster suite or all CLI
modes. Cluster original unit remains UNRUN.

Candidate: same unchanged suite hit the explicit 45-second deadline, runner
exit124, child status -15. Zero `[ok]:`, eight `[err]:` observed before timeout:
reverse-search first result, first result use, no result, submit clears prompt,
second result ctrl+r, second result ctrl+s, exit ctrl+g, exit up arrow. Candidate
lacks line editor/history/search behavior. Remaining tests were not reached;
no conclusion about those tests from this run. Evidence:
/root/code/redis-cli-rs/artifacts/upstream-candidate-short/run-37afpw4n/result.json
and stdout.log. Source /tmp/rcli-up-ytyge_la retained. Exact binary SHA256s in
both manifests. Do not treat the earlier long-path runs as candidate failures.

Runner fix: actual overlay allocated under /tmp, linked from artifact directory,
retained with explicit manifest cwd; unit regression reserves path budget for
upstream tests/tmp/server.<pid>.<sequence>/socket below Linux 108-byte limit.
Runner also records original ok/error counts and recognizes socket path blockers
from underlying Redis logs instead of trusting Tcl's busy-port diagnostic.
Four harness unittests pass. No rerun needed for this metadata-only addition.
Interactive :set preferences remain an explicit candidate gap.

## Round completion / handoff

Ready for parent integration; waiting for further validation instructions.
Delivered commits: 93dc3bd (initial), 3202ed6 (fixture/provenance correction),
d133676 (141-case milestone), 3f84484 (original Tcl runner), 71281fe (149-case
expanded suite), 71fe3d0 (short overlay regression/evidence), plus final report
commit containing this section. Parent must integrate, no branches merged here.

Current checks: Python compilation passes; four harness unit tests pass. Exact
redirected candidate result 149/149; reference original integration 91 original
assertions/exit0; candidate original integration timed out after eight line
editor/search failures. Parent reports separate PTY ordinary 112 cases and seven
BigNumber cases; these are parent evidence, not claimed rerun by this agent.

Four parent-verified additional probes remain NOT persisted here at this round
boundary: manual AUTH retry SELECT, graceful AUTH EOF preceding invalid quoted
argv, directory stdin -x error, directory stdin REPL EOF behavior. Parent retained
/tmp/rcli-input-review.py and reported byte equality after fixes. They must be
migrated before being counted as permanent regression coverage. Bare HELP/? also
not in this external suite yet. No broad work started after checkpoint request.

Known gaps: full interactive PTY/editor/history/hints/completion/:set; original
cluster unit unrun; many options/modes in docs/coverage.md lack executable tests;
malformed-protocol and asynchronous/reconnect cases incomplete; all unexecuted
original candidate assertions remain unresolved. No full parity accepted.

Source/binary provenance: shared build-manifest.json is authoritative; parent
owns docs/reference.json synchronization. Builder never mutates source checkout;
all test overlays retained independently from .reference. No external unrelated
processes cleaned up. Final report delivered and agent remains available.

## Continued parity work

Authorized merge of main into testing worktree complete; ownership remains
 tools/ (excluding input-owned generate-command-metadata.py), tests/,
docs/coverage.md and this report. Goal remains active, full parity not accepted.

Persisted four previously temporary review probes in tools/session-regressions.py:
manual AUTH desired database restoration; graceful initial AUTH half-close before
invalid quoted argv; directory stdin -x exact perror; directory stdin REPL silent
EOF. Exact reference/candidate output/stderr/status assertions pass 4/4 against
current shared candidate, artifacts/session-persisted. The fake AUTH server reads
the complete request before half-close; added socket-level regression test.

Original runner --only is repeatable, forwarded verbatim as Tcl argv; unit test
checks repeated names and regexp preservation. Manifest marks partial selection
and records selectors. First selected original noninteractive reference run is
in progress; candidate follows only after reference validation.

### Selected original noninteractive results

Reference partial selection `/Non-interactive non-TTY CLI:`: exit0,16 ok,0 err,
4.915s, artifacts/upstream-selected-reference/run-g1rdsudr/result.json.
Candidate same selection: exit1 after10 ok; Tcl exception at requested latency
percentiles, because --latency is rejected. Not a timeout; hint tests were not
reached. artifacts/upstream-selected-candidate/run-7c7h0v_q/stdout.log.
No original assertion changed. Sent concrete option rejection to parent.

Runner previously only counted [err] lines; added failing-then-passing unit
regression for [exception] evidence and now records exception+skip counts too.
Seven harness tests pass. Separate reference hints/malformed-help selection
passed (artifact upstream-help-reference/run-mpw1qc_6); matching candidate run
in progress. Original RDB/functions, scan, pipe and eval reference selection
started; candidate awaits parent mode build readiness.

### Independent expanded original suites

Help/hints partial selection: original reference11 ok/exit0; candidate1 ok,
10 distinct failed scenarios/exit1 (not20: Tcl repeats each failure in its final
summary). Passing candidate case is odd-length HELLO3. Failing cases: latest,
no-server, legacy hint asset variants; nested/oddlen/oddspec/oddsubs/oddargs
COMMAND DOCS; wellformed subcommands; hostile legacy help target presence.
Most fail because --test_hint_file is rejected; legacy help fails its exact
presence assertion. Parent and input agent notified. Manifests under
artifacts/upstream-help-{reference,candidate}. No assertion changed.

Reference modes partial selection: 5 completed scenarios, exit0, ~4s:
Dumping an RDB functions-only:no and yes (each disk/diskless transfers and exact
reload/function/key assertions), Scan mode (1000 keys and both patterns),
Piping raw protocol (1000 increments, large values, errors0/reply count), and
eval argv separation. Exact original tests retained; candidate awaits new mode
build readiness. artifacts/upstream-modes-reference.

Full original unit/cluster/cli: reference20 scenarios passed/exit0 in~39s.
Candidate exits1 on rejected --cluster-yes during cluster creation before ANY
scenario completion; all later cluster scenarios remain unresolved. Evidence:
artifacts/upstream-cluster-{reference,candidate}. This is a candidate option gap,
not a missing harness dependency. Both use isolated3+ node server fixtures.

Added tests/upstream-results.json with named original scenario outcomes, exact
source SHA, candidate/server binary hashes, selectors and retained log/manifest
paths. tools/record-upstream-run.py updates it without changing source evidence.
Inventory now maps original declarations and loop-generated variants onto these
named observations. A recorded old-build success is not a future-build claim.
Skipped selections remain gaps. Complete hint asset candidate vectors remain
unaccepted. Runner unit regression prevents counting repeated final-summary
[err] lines twice; original logs remain untouched. Seven Python harness tests
pass; py_compile passes; cargo fmt --check, cargo test --locked (57 tests), and
cargo clippy --all-targets --all-features --locked -- -D warnings pass after sync.

### Mode-ready candidate original group

New candidate binary SHA256
8ea0bddec4647e40ffc1ff8a8483aea6b53ac96ab3f2f07e0a3a8b3f5d508437:
original five-mode partial group5 ok/exit0 in3.979s, matching reference5 ok.
Evidence artifacts/upstream-modes-candidate/run-w2oowxw3/result.json. RDB and
functions-only variants retain upstream disk/diskless reload and key/function
assertions; nondeterministic RDB bytes were NOT compared or normalized. All86
unselected scenarios remain unvalidated by this run. Parent notified promptly.

Controlled scan/pipe fixtures under development: binary/multipage scan, exact
server-error/nonarray/invalid-count diagnostics, empty/success/error pipe output.
Pipe's random20-byte ECHO sentinel is retained and checked for shape/echo
semantics separately; only stdout/stderr/status are claimed byte equality.
Harness request decoder needed valid blank-line separator before piped RESP;
added failing-then-passing socket parser unit regression first. Eight Python
harness tests pass; reference-self mode fixture validation in progress.

### Integrated help and controlled mode validation

Integrated help original partial group now11/11 ok, exit0 in3.526s. Evidence
artifacts/upstream-help-candidate-ready/run-cya14id7/result.json; named build
hash/scenario evidence recorded as help-candidate-ready. Prior10 failures remain
historical evidence and are superseded only for the scenarios rerun here.
Source asset unchanged; direct offline reference and candidate both emit exactly
`SUCCESS: 69/69 passed\n`. Line95 malformed adjacent quotes is upstream-ignored,
recorded explicitly in coverage ledger instead of silently repairing asset.

Mode fixtures: reference-self7/7 and candidate7/7 pass; scan binary pages and
exact server/nonarray/count errors; pipe empty/success/error exact stdout/stderr/
status. Artifacts /tmp/rcli-mode-self and artifacts/mode-fixtures-candidate.
Random ECHO sentinel requests have semantic validation only, not byte identity.

Latest help-build baseline149/149 passes (artifacts/differential-help-build,
/tmp/rcli-help-baseline.log); session-regressions4/4 passes at
artifacts/session-help-build. Full terminal integration and latency await parent
ready notification. Full original candidate integration and cluster remain
unaccepted; no skipped stage is claimed accepted.

### Integrated terminal original evidence

Original /^Interactive CLI selection:22 ok/2err, exit1 in10.402s at
artifacts/upstream-terminal-candidate/run-bcfgn4dj. All14 search/history cases
pass (initial stage failures resolved), as do scalar/array/quotes and DB reconnect.
Remaining exact failures delivered to parent and protocol agent:
- Subscribed mode lacks `Reading messages... (press Ctrl-C to quit or any key to type command)\n` after subscribe acknowledgements.
- RESP3 upgrade forced reconnect returns CLIENT INFO resp=2 instead of3.
Separate /^Interactive non-TTY CLI selection hits45s deadline with zero completed
scenarios at artifacts/upstream-nontty-pubsub-candidate/run-nenm46gt; underlying
source retained /tmp/rcli-up-sixgmt_q. No skip or timeout accepted as pass.

Runner hardening: disposable overlay CLI/server symlinks now target immutable
binary snapshots under artifact/binaries, not changing parent build paths.
Manifest hashes exactly the snapshotted bytes and records original plus snapshot
paths. Added failing-then-passing rebuild-isolation unit test; nine harness tests
pass. This avoids mixing builds during a Tcl suite spawning multiple CLI children.
Earlier evidence retains original paths/start hashes; future full reruns use
snapshots. Parent terminal/latency updated;16-case nonTTY selection rerunning now
against immutable snapshot. Timing values use original semantic assertions only.

### Integrated latency original selection

Original Non-interactive non-TTY group16/16 ok, exit0 in5.425s at
artifacts/upstream-nontty-ready/run-57e744bk/result.json. Immutable candidate and
reference-server snapshots retained with content hashes. Reference equivalent
selection16/16 passed earlier. The source percentile tests assert numeric
nonnegative/monotonic values and JSON labels; no claim of byte equality for
wallclock-derived latency numbers. This resolves the earlier --latency rejection
only for these scenarios, not all latency history/distribution modes.

Key-analysis reference partial selection started with unchanged selectors
/^key.*analysis, /^keystats, /^bigkeys; artifact upstream-key-analysis-reference.
Sent exact invocation to input/key-analysis agent; candidate validation awaits
integrated key build. Goal remains active; remaining pubsub/reconnect and full
cluster manager gaps remain unaccepted.

### Key reference and extra session probes

Key-analysis partial original reference selection18/18 ok/exit0 in7.563s:
artifacts/upstream-key-analysis-reference/run-2g9j481c/result.json. Exact selectors
/^key.*analysis, /^keystats, /^bigkeys. Includes three NO-TOUCH LRU/LFU/ACL fallback
scenarios, empty/no-match/resume/interruption cases and bitmap zero/nonzero
cardinality. Input/key agent has log paths. Candidate awaits integration.

Session-regressions now9/9 exact assertions pass after reference-self9/9:
manual AUTH DB, AUTH EOF-before-quote, directory stdin cases, --askpass nonTTY
line/EOF/override prior auth (all no prompt), valid/unknown :set preferences and
unknown internal command diagnostics, --name observable CLIENT GETNAME.
Reference-self artifacts /tmp/rcli-session-expanded-self; candidate artifacts
artifacts/session-preferences-askpass. Real-PTY askpass bytes/termios remains
protocol agent's independent coverage; no duplicate work here.

Post-main sync checks: cargo fmt --check, cargo test --locked (87lib+7main=94),
cargo clippy all-targets/all-features/locked/-D warnings pass; Python9 harness
unit tests pass. Reported evidence remains partial, full parity unaccepted.

### Pubsub and reconnect fixes independently validated

Immutable snapshot original terminal24/24 ok/exit0 in5.927s:
artifacts/upstream-terminal-session-ready/run-7zthzom0. Separate nonTTY subscribed
1/1 ok/exit0 in2.172s: artifacts/upstream-nontty-pubsub-ready/run-mcc_qksz. Both
original subscription indicator and negotiated RESP3 restoration failures are
resolved in rerun cases. Stable TTY/stdin/URI native group18/18 passes too:
artifacts/upstream-remaining-stable-candidate/run-695dde3d (reference18/18).
Parent informed before report commit. These are recorded-build partial results,
not yet a full same-build original suite pass.

Added tools/process-failures.py for the pinned UNKNOWN-space --test_hint NULL
SIGSEGV case, separate from healthy reply fixtures. Exact expected stdout empty,
stderr empty, status-SIGSEGV, no timeout passes reference and candidate with
immutable snapshots; artifacts/process-failures/summary.json. Core dumps disabled
in owned subprocesses only. Added failing-then-passing harness unit regression
requiring the named exact signal result and rejecting SIGABRT/noise/timeouts.
Ten harness tests pass. This does not relax ordinary fixture health assertions.
Replica-ready original disk/diskless single scenario launched; key18 candidate
and full cluster20 still await integration.

### Replica and TLS preparation

Original Connecting as a replica scenario1/1 passes/exit0 in3.931s at
artifacts/upstream-replica-ready/run-14j_135j; checks disk/diskless,100 updates,
and expected EOF diagnostic unchanged. Parent informed. Full original candidate
integration now pending key-analysis18 only, plus same-build full rerun.
Cluster manager20 remains unaccepted candidate-side.

Portable reference builder now has --tls: isolated .reference/tls-source and
separate default artifacts/reference-tls (explicit shared output selected), never
replacing default BUILD_TLS=no binaries. Pinned-SHA release metadata remains
explicit. BUILD_TLS=yes reference build is in progress. OpenSSL3.0.13 installed;
Tcl TLS original-suite prerequisite is missing (`package require tls 1.6` fails).
No packages installed or original assertions edited. TLS original suite is
BLOCKED by Tcl dependency until provisioned; stdlib ssl fixture tests can still
exercise success/failure once candidate TLS feature build is ready.

### TLS reference-self fixture validation

Official BUILD_TLS=yes sibling completed: artifacts/reference-tls/redis-cli and
redis-server plus build-manifest.json; full sourceSHA666220065b7cd5073fde6d176dbd278b510c263c,
reported git66622006. Default BUILD_TLS=no binaries untouched. Manifest CLI hash
6c136c98f2a1269e4a59eeb99d669d21b2d3fa5ad26efe49ae830bc4dd613d29;
TLS server676c40ea93f3e0bbe82b4fb220e01560d6e76b47cf150ac474a0bfd577772020.

New stdlib/OpenSSL TLS runner reference-self11/11 passed, retained
/tmp/rcli-tls-self-corrected. Real owned TLS server with one-day local cert;
verified/insecure/SNI/expected DNS list/wrong identity/hostname bypass/override,
binary stdin, rediss URI and missing CA diagnostics. Same server/cert/port for
both sides avoids endpoint/path normalization; output bytes/status compared
exactly with explicit expected healthy/error statuses. Immutable binary snapshots
retained. TLS candidate not yet tested; parent preparing feature build.

Initial fixture assumptions were corrected by pinned cli_common.c: expected peer
DNS lists use spaces, not commas; missing CA diagnostic is Invalid CA Certificate
File/Directory. Initial self-test failures were harness defects, not candidate
bugs; initial /tmp/rcli-tls-self remains retained. No candidate assertions weakened.
Original Tcl TLS suite remains separately blocked on missing Tcl tls1.6 package.

### Integrated cluster original suite accepted at scenario scope

Immutable candidate original unit/cluster/cli20/20 ok, exit0 in41.412s, matching
reference20/20. Manifest artifacts/upstream-cluster-ready/run-mqqzx_nh/result.json;
Exact CLI snapshot hash is retained in the authoritative manifest and
tests/upstream-results.json. No assertions changed. Parent and cluster
agent informed immediately. All original scenarios include node create/reshard,
blocking-command movement/failover, endpoint fallback, IPv6 check, function
transfer, last-slot migration, rebalance auth variants, and -4 cluster-port paths.

Earlier --cluster-yes rejection resolved for this build's20 scenarios; remaining
manager commands/flags/observable output gaps from implementation report remain
unaccepted. Coverage ledger updated only for options exercised by retained
original scenarios or controlled byte fixtures; other options remain explicit
GAP. Waiting key-analysis integration to run original18 then full same-build91.

### Full original integration milestone (same immutable build)

Full unchanged tests/integration/redis-cli.tcl91/91 ok,0err,0exceptions, exit0
in22.601s. Manifest artifacts/upstream-full-key-build/run-wf_iddp_/result.json.
Uses the exact immutable key18-run binary snapshot, not a live rebuilding path.
Includes all interactive/pubsub/hints/malformed-help/latency/RDB/scan/replica/pipe/
eval/NO-TOUCH/key-analysis/URI scenarios. No original assertion skipped by local
selection (only upstream platform/feature guards apply). Reference91 passed
previously. Named source and binary evidence retained in tests/upstream-results.
This is a suite milestone, NOT full observable CLI parity or all-option coverage.

Full original TLS-enabled reference integration82/82 ok/exit0 in22.798s:
artifacts/upstream-tls-reference/run-nar8rgwx. Nine upstream TLS-guarded exclusions
are not accepted as covered. Tcl tls1.7.22 was provisioned by parent, not runner.
Original cert generation runs only inside disposable overlay with60s deadline;
runner --tls forwards untouched upstream mode. Candidate TLS not yet ready.
Evidence collector now retains TLS feature/Tcl package matrix explicitly.

Finite frame35 reference-self passes at /tmp/rcli-frame-self, now running parser-
ready candidate. Frames cover unknown type, malformed/overflow integers, bulk
lengths including >old512MiB declaration without payload, arbitrary two-byte
trailer, partial EOF, aggregate count bounds, booleans/nil/doubles (hex/overflow/
long), verbatim format/minimum, embedded LF before CRLF, nesting129/512.
Graceful half-close after complete request avoids reset races. Added unit-first
half-close fixture regression;11 Python tests pass. Ordinary frame tests require
normal status0/1 and no timeout/signal, never accepting equal crashes.

### Corrected finite frames and new argument-order evidence

Expanded finite frame60/60 passes reference-self (/tmp/rcli-frame-expanded-self)
and corrected immutable candidate (artifacts/frame-corrected). Initial expanded
candidate56/60 failed exactly simple/error embeddedCR/LF validation; parent added
unit regressions then corrected. Earlier35-case run33/35 isolated same LF cause.
Reference output is stdoutempty, stderr `Error: Bad simple string value\n`, exit1.
No fixture assertion changed. Corrected same snapshot baseline149/149 also passes
at artifacts/differential-parser-corrected (/tmp/rcli-parser-baseline.log).

Argument-only suite57/57 reference-self; candidate55/57. Two exact mismatches:
--show-pushes '' --help and --show-pushes other --help lose the upstream immediate
warning on stderr. Help stdout9038bytes and exit0 otherwise match. Official stderr
`Unknown --show-pushes value 'other' (valid: '[y]es', '[n]o')\n` (empty variant
substitutes ''). Parent notified for unit-first fix. Script tools/argument-regressions.py
covers timeout numeric syntax, push validation/early help, percentile validation,
port narrowing, quoted patterns, and11 default nonTLS switch rejections. Uses
immutable snapshots, deadlines and raw output/status; no network or timing values.
Argument-mode success does not claim runtime mode semantics.

Original CLI-specific TLS identity/graceful shutdown selection13/13 reference
passes exit0 in2.481s, artifacts/upstream-tls-cli-reference/run-jk7qo94l. Includes
verify-beforeAUTH/server ACL log assertions, missing identity, SNI/explicit list/
wildcards/parent-domain warning/contradictory flags. Excludes unrelated TLS server
engine and redis-benchmark assertions. Inventory adds only those CLI declarations;
full TLS candidate validation still pending. Eleven harness unittests pass.

### Remaining diagnostic-mode controlled fixtures

Added tools/diagnostic-fixtures.py, reference-self7/7 passes at
/tmp/rcli-diagnostic-self. Fixed INFO counters produce a stat row (including CSV
option ignored by stat as upstream), CONFIG denial/default16 warning and INFO
error behavior. VDIM denial/empty vector member set produce deterministic recall
mode error paths. Invalid type on first latency-dist PING produces exact protocol
error without sampling-time comparisons. Infinite modes end through controlled
server errors; explicit deadlines and normal exit1 are required. Wire command
sequences and stdout/stderr/status compared exactly; fixture errors abort harness.
Candidate validation in progress; these modes remain gaps until results accepted.
No claim of full latency spectrum/LRU/intrinsic timing behavior from these cases.

### TLS/default pipeline matrix and shutdown regression

Retained immutable matrix artifacts/matrix-1nj6ixcd: default byte modes7/7,
argument57/57 (both warning-beforehelp regressions resolved), TLS byte11/11 pass.
TLS-feature argument57/57 also passes separately at artifacts/argument-tls-candidate;
TLS reference-self57/57 at /tmp/rcli-argument-tls-self. Default noTLS flags reject
exactly; feature TLS flags/help parse matches TLS official. Binary hashes in matrix.json.

Full original TLS integration82/82 ok/exit0 in26.416s:
matrix-1nj6ixcd/tls82/run-jbmi88ws. Original TLS identity group initially12/13:
missing clean close-notify server log (not a byte-output mismatch). Exact original
tests/unit/tls.tcl92 assertion exposed observable server effect. Parent fixed
SslStream.shutdown on Transport drop; unchanged group13/13 passes/exit0 at
artifacts/upstream-tls-cli-close-fixed/run-1v125trc. Underlying server logs now
retained and include Client closed connection; no assertion modified.

Harness setup correction: initial TLSCLI candidate attempt
artifacts/upstream-tls-cli-candidate/run-6osm8_a5 never ran assertions because
upstream openssl DH parameter generation exceeded60s. This is fixture preparation
failure, NOT candidate failure. --tls-assets now copies previously generated,
reference-validated upstream certs/keys/DH into each disposable overlay. No shared
asset modified. Unit-first regressions verify copied fixture isolation and
preparation timeout kills only owned process group including descendants.
Runner certificate preparation now has dedicated process-group cleanup.
Original upstream --dont-clean retention option keeps server logs instead of
Tcl deleting them on suite exit; source assertions remain untouched. Thirteen
harness unittests pass. Runner stays package-install-free.

Goal remains active: LDB, remaining diagnostic modes, flag interactions and broader
cluster fidelity still unaccepted despite original default91/TLS82/cluster20.

### LDB verification and explicit upstream nondeterminism

New tools/ldb-regressions.py uses immutable CLI/server snapshots, identical Lua
script path/content, separate private real Redis process groups, exact raw stdout/
stderr/status and MGET state. TERMdumb/xterm ANSI sequences are never stripped.
commands: list, step, print local/all, eval Lua verbatim and alias, help, continue,
abort before/after writes, quit, EOF; both --ldb fork and --ldb-sync-mode.
Read relevant redis-cli.c evalMode/repl/color and scripting.tcl debug parser tests;
these inform CLI fixtures, not a claim of entire server-engine suite migration.

Initial default-signal reference-self17/40 passes only: pinned C --eval LDB path
does not install interactive SIGPIPE ignore, so post-debug cliInitHelp races its
closed connection (same inputs produce status-SIGPIPE or0, different end banner).
Retained /tmp/rcli-ldb-self. Added unit-first controlled signal-disposition fixture:
restore_signals=False explicitly inherits Python SIGPIPE ignored in BOTH children.
Default-signal parity remains UNRESOLVED, not normalized or silently accepted.

Controlled healthy reference36/36 and candidate36/36 strict byte/status/state pass:
/tmp/rcli-ldb-healthy-reference and artifacts/ldb-candidate. Async writes always
roll back; sync continue/abort-after-write/quit/EOF persist counter1/value sample;
abort-before-write remains empty. An initial test assumption that sync disconnect
would abort was wrong: reference completes script on disconnect. Corrected fixture
policy from exact paired reference evidence with dedicated unit regression.

Restart four cases are NOT healthy byte parity: source evalMode frees argv2[1]
(script) then frees same script again on next loop. Reference SIGABRT after first
execution; stderr varies between `free(): invalid pointer\n` and
`free(): double free detected in tcache 2\n`, even in identical reference pairs.
Both raw outputs and byte_equal are retained. Separate bounded semantic reference
probes4/4 pass at /tmp/rcli-ldb-restart-semantic-self; this is NOT byte equality.
Candidate restart semantic0/4 FAIL at artifacts/ldb-restart-candidate: Rust exits0,
empty stderr, prints two sessions, sync counter2 versus reference counter1.
Parent notified; no undefined memory behavior or broad signal handling requested.
Reference allocator/SIGPIPE evidence remains visible and full LDB parity open.

Fifteen then16 Python harness tests pass (signal control, bounded restart category,
and explicit disconnect state regressions added before harness corrections).
Core dumps disabled only in owned LDB harness/children; server/debug-fork cleanup
targets only its own process group. No case deadline or comparison weakened.

### Fresh registered extras, LDB and retained source-reconnect probe

New registered extras candidate: controlled diagnostic7/7 exact stdout/stderr/
status/wire passes at artifacts/diagnostic-idle-corrected. Reference-self7/7 at
/tmp/rcli-diagnostic-idle-self. Initial fresh run stopped after2passes because
fixture idle1s raced upstream stat's intentional1s sleep. Added failing-then-passing
idle-budget unit; fixture idle2s, overall CLI deadline3s and exact assertions
unchanged. Harness errors now retained per case instead of losing partial files.
Initial artifact diagnostic-ready is not a candidate failure classification.

Real semantic4/4 reference-self and candidate pass at
/tmp/rcli-diagnostic-semantic-reference and artifacts/diagnostic-semantic-candidate:
intrinsic1s duration +configured3s SIGINT numeric reports; actualPTY LRU row/default
SIGINT plus real250SET/250GET MONITOR batches/five-byte value/domain/data-size
checks;16-vector VEMB/nativeFP32 component/EF/TRUTH pairs,100%complete-set average,
ten recall-threshold rows, graceful SIGINT and unchanged vector content. Raw timing
and random streams retained, NOT byte compared/normalized. MONITOR sample cap800
records/2MB explicit; source-seeded generator oracle comparisons remain agent
provenance. Extra buffering follow-up ee37f926 still needs integration before
final redirected/merged-stream checks (separate byte-level scope).

Fresh inherited-SIGPIPE/NULL-help-fallback candidate still passes controlled LDB36
at artifacts/ldb-help-fallback-ready. Default-signal race and restart4 mismatches
remain OPEN, no successful-restart acceptance implied.

Persisted tools/cluster-reconnect-regression.py from owner's temporary fixture.
Reference-self2+1 official executions all exactSIGSEGV/empty stderr/identical raw
stdout on one owned topology. Independent actual mainCLI run5reference repeats
allSIGSEGV/616bytes; candidate prefunctional integration exits1/622bytes with
`Server closed the connection\n` instead of reference reconnectUI. All4DBSIZE
replies remain0. Artifact artifacts/cluster-reconnect-candidate. Owner confirmed
functional16da8b9 helper not integrated in that binary; its example's0/616bytes
is separate historical evidence, not silently substituted. Fresh unchanged probe
awaits parent integration. No status normalized or skipped.

Ownership update: tools/option-fuzz.py is reserved to input agent, as is
 generate-command-metadata.py; tester does not edit either. Independent source
option audit reports972cases per default/TLS,105/105names,1862healthy/34mismatches/
48separate exception cases, artifact /tmp/option-fuzz-complete. Inventory now marks
all105 registered paths separately from byte/semantic/known-failure evidence.
No stale unsupported-mode claim; all untested interactions remain open.

### Redirected buffering and refreshed terminal/stdin targets

New tools/buffering-regressions.py reference-self9/9 and candidate9/9 exact pass
at /tmp/rcli-buffering-self and artifacts/buffering-candidate. Four statSIGINT
cases prove first row was processed via nextINFO before signal: redirected short
stdoutempty,70row run exactly4096rawbytes, withFAKETTYoff/on unchanged Cstdio
buffering. Four stderrSTDOUTmerged error/config-denied cases verify complete raw
ordering (stderr before pending header/rows). Closedstdout intrinsic explicitly
expectsSIGPIPE and empty stderr, separately named intentional FD failure.
Ordinary LRU semantic smoke earlier used ACTUAL stdoutPTY; no redirected buffer
parity was inferred from it. Dedicated9byte cases now cover that distinction.

Refreshed rawfd/libcgetchar build original terminal24/24 pass at
artifacts/upstream-terminal-rawstdin; stable TTY/stdin/URI18/18 pass at
artifacts/upstream-stable-rawstdin-retry. First stable attempt atbase56111 was
SETUP BLOCKED beforecandidate: pinned Tcl find_available_port also probes port+
10000, exceeding65535. Retained upstream-stable-rawstdin/run-g7iy8_k1. Added
unit-first baseport guard1024..55535; valid41111 retry passes unchanged assertions.
Python18harness tests pass (previous17 retained plus this guard).

After sync main through8aee747, fmt and allfeature/alltarget Clippy pass; cargo
unit run157/175 passed,18 warning regressions intentionally RED awaiting parent's
args fix. Parent subsequently reported those regressionsGREEN177lib+11main and
provided fresh builds; tester did not remove/skip failing source tests. Later
source synchronization will verify updated core checks in this worktree.

Option-fuzz.py remains input-owned. Latest owner audit reports2038healthy exact,
0mismatches,56held (numeric UB/random sentinel exceptions), boundary120/120 and
wrap/submicrosecond4/4; /tmp/option-fuzz-all-current and
/tmp/option-fuzz-prefetch-boundaries. No parsing result claims runtime exhaustiveness.
Ordinary latency reconnect8target fixture reference-self8/8; current pre-port root
CLI0/8 (immediateI/O error, no reconnect). Protocol owner now reports local port8/8;
root integration validation pending. Scan6cursor/SIGINT/wrap reference-self6/6
prepared; bounded RDB/DNS fixtures next. No broad repeat of passed91 requested.


### Registered latency, scan controls, RDB transfer bodies, immutable harness inputs

All three tools were reference-self-tested before candidate execution, with finite
process/socket deadlines and retained raw streams, status, requests and effects.
Registered default candidate latency8/8 passes at
artifacts/latency-reconnect-registered: four exact bytes/wire/status cases and
four timing-semantic CSV cases (raw timing tuples differ and are not byte passes).
Reconnect variants include auth/DB, RESP3 and Unix initial connection switching
to global TCP; no AUTH/SELECT/HELLO replay is silently assumed.
Candidate SHA256:4ee925b79e56494a66186700df86eb16db69b74ad9c5a923513548ff0c441c58.
The earlier pre-port0/8 artifacts remain valid historical failures.

Scan6/6 exact passes at artifacts/scan-control-candidate, snapshot
31a23d42d9b858fb3d56953654cd278de96ea0d9296f395f2f22b44527da724b.
Cases read complete RESP, exercise cursor numeric prefixes/sign/overflow,
32-bit usleep wrapping, and SIGINT during interval after the first page. Signal
control timestamps and owned-process sleep observation are retained.

RDB14/14 exact passes at artifacts/rdb-body-candidate, same snapshot as latency.
Includes nonUTF8 filename, transfer-start before open error, stdout, partial fixed
and EOF payload effects, EOF stdout marker, /dev/full, /dev/null fsync, shortwrite
RLIMIT_FSIZE, existing file tail, umask000 mode0644, and functions REPLCONF.
Malformed replication headers are explicitly excluded from this body acceptance;
shared header integration still needs its own full-CLI fixture stage. TLS RDB
file-mode checks are unrun against the later default-only build.

Differential.py now snapshots all supplied reference/candidate/server executables
before running cases, records input hashes, and runs only those copied paths.
The small harness regression was RED before implementation and now GREEN;
reference-self fixture-simple-default passes using snapshots. No broad suite was
repeated merely for snapshot hardening. Python harness checks:19 pass.

Connection audit remains input-owned (c542b50): both build matrices13 exact,
5 Unix mismatches each; DNS/TCP/URI cases pass. Parent is fixing native Unix
sockaddr/nonblocking behavior; no Unix acceptance claimed. Owner protocol's live
TLS reconnect alert6 and ignored-SIGPIPE abrupt6 pass separately, while default
abrupt TLS SIGPIPE remains open. LDB restart/default-SIGPIPE and cluster import
reconnect status gaps remain open. Full compatibility is not established.


### TLS reconnect BIO snapshot follow-up

Protocol owner reports all15 exact stdout/stderr/status/decrypted-RESP comparisons
passing on immutable candidate SHA256
cbfb6b321752d31a3570ed6aba7f40d8f269480b7cdf460320acf8952b09acbd.
Tester inspected /tmp/rcli-tls-bio-ready/{abrupt,alert,ignore}/summary.json:
all3 abrupt-default,6 fatal-alert/retry and6 inherited-SIGPIPE-ignore cases record
exact_output_status_wire_equal=true with expected connection counts. Abrupt
cases observe SIGPIPE(-13) and two connections. Timing is separately classified.
Owner's GDB evidence locates native OpenSSL alert send EPIPE/SIGPIPE during the
replacement SSL_connect. The previously open abrupt EOF gap is resolved for
this snapshot; parent TLS commit/integration remains pending. This updates the
historical open-gap statements above without claiming broader SSL parity.


### Final source241613d immutable original-suite checkpoint

Parent BUILD READY permitted snapshotting both targets after native Unix, BIO,
disconnect, shared replication headers, RDB0644 and latency integration.
Original assertions unchanged; separate owned ports23111/33111/43111, retained
short overlays and original logs. All runs exit0, no timeouts/blockers/errors:

- default integration/redis-cli91/91,23.911s:
  artifacts/final241613d-default91/run-ftu9y2lu/result.json;
  SHA256455c656a2966e2b173da976498acf55115895d210f978aadaf3a0993260d78b1.
- TLS integration/redis-cli82/82,26.177s (upstream TLS guards retained):
  artifacts/final241613d-tls82/run-pb4uiktu/result.json.
- TLS original unit/tls CLI-only selection13/13,2.576s:
  artifacts/final241613d-tls-cli13/run-h14ddj21/result.json.
  TLS binary SHA2562335fb4a638fd52d953cae5264000c5b66397ecf14061446bc4ebb748a25cf57
  is identical across both TLS runs. Remaining unit/tls server-engine scenarios
  are excluded explicitly by selection, not claimed as CLI coverage.

Validated original TLS assets were copied into each disposable overlay; Tcl
TLS1.7.22 used. Named observations/provenance retained in upstream-results.json.
Optional RDB body14/14 exact also passes against that frozen TLS-enabled binary
and pinned TLS reference at artifacts/final241613d-tls-rdb14. This exercises
plain TCP transfer with TLS-feature binaries, not encrypted RDB transport.
No broad scan/frame repeat was run. Full-CLI malformed replication-header stage
remains next: helper unit/oracle evidence does not substitute for CLI integration.
Existing LDB restart/import reconnect/reference-UB gaps remain separately open;
these suites do not establish all-state-space parity.


### Native Unix integrated audit and separately held timeout casts

Input owner confirms actual parent-integrated default/TLS matrices18/18 exact
per build, no held cases/timeouts/signals, at
/tmp/connection-audit-parent-integrated-notls and -tls. This supersedes the
historical five Unix mismatches for those tested snapshots.
Tests-only follow-up34e7d4be08d866e2439df8f2647f57ef4d9dfb4a adds optional
bounded inf/1e100 Unix timeout probes without changing the baseline18. Across
both builds four observations are held-undefined-float-cast with raw mismatch:
reference exit0/PONG/PING wire; candidate exit1/Invalid timeout/no connection.
Raw mismatches remain unnormalized in /tmp/connection-audit-undefined-notls
and -tls. Parent owns pinned x86 cast/overflow policy; no tester production
change. Owner reports9 harness tests green. Allocator-dependent final sun_path
byte behavior remains separately open; baseline passes do not resolve it.


### Full CLI replication prelude/header bounded stage

New tools/replication-stage-regressions.py maps pinned redis-cli.c
sendReplconf9339/sendSync/slaveMode/getRDB, not server replication engine tests.
Reference-self37/37 exact passes /tmp/rcli-replication-stage-self-final, followed
by refreshed default candidate37/37 exact at artifacts/replication-stage-final.
Candidate snapshot SHA256
5de7030f29f4ae6e7b90e12d18adf1a8ae519aa3473d1aadf0229c44b2fa959b.
Fourteen first/second/functions-third prelude EOF/malformed cases, two replica
ACK EOF/malformed cases, and21 header cases retain stdout/stderr/status/full
RESP requests. Prelude failures require exact no-further-command wire and final
newline I/O error diagnostic. ACK cases consume valid EOF transfer then wait for
complete ACK. Header cases include numeric signs/overflow/NUL/prefix, error rawFF
and NUL, missing/partial lines, PSYNC missing second line/FULLRESYNC variants,
and4095-byte stopping behavior. All finite intentional errors require exit1;
no crash or timeout is accepted as reference-self health.

Two harness assumptions were caught before final acceptance and received RED
then GREEN unit regressions: numeric zero enters EOF marker mode (closing is
exit1), and bytes beyond header4095 remain raw RDB stdout (LF/rest distinctions).
Earlier self/candidate artifacts with those wrong harness expectations remain
retained but are superseded; candidate bytes already matched there. Python21
checks pass; diff-check and py_compile pass. Existing RDB14 unchanged; no broad
original suite rerun for prelude-only fix. TLS new prelude helper binary is not
rebuilt yet, so this37 acceptance is default only. Write-side abrupt failures,
PSYNC partial command-stream variants and remaining replication combinations
are not exhausted by this bounded stage.


### Cluster ASKING failure and finite MOVED redirect regression

Persisted parent complete-RESP probes as tools/redirect-regressions.py.
Reference-self3/3 exact passes /tmp/rcli-redirect-self-exact, then default
candidate3/3 exact at artifacts/redirect-197c3bf. Snapshot SHA256
e08cbd284e0e3cf49c1889c7a5a6de5fd94e78aea146c2d94df313d29e6f013f.
ASKING -NOPERM rawFF requires stdoutempty, stderr exactly
ASKING failed: NOPERM rawFF LF Error: SPACE LF, exit1; wire is PING then ASKING
with no user command on the second connection. ASKING EOF requires newline
I/O error newline plus Error: Server closed the connection newline, exit1 and
the same exact wire. Finite101 MOVED redirects then PONG requires102 complete
PING requests, stdoutPONG LF, stderrempty and exit0. Explicit expected tuples
protect reference-self health; each process has5s deadline, fixture errors fail,
and binaries are snapshotted. Parent owns unit-first ASKING fix and removal of
private100-hop cap. No production edits, normalization or broad reruns.


### Initial setup failure policy by caller: retained RED then GREEN

New tools/handshake-regressions.py reference-self20/20 at
/tmp/rcli-handshake-self-corrected. Complete owned RESP peers return ERR setup-denied
rawFF to AUTH, SELECT2, explicitHELLO3, CLIENTSETNAME, and automatic--json HELLO.
Each crosses ordinaryPING, --scan, --stat and --eval same temporary Lua script.
Quiet initial ordinary probe ignores rejected setup status and still sendsPING;
tool/EVAL must stop after explicit setup rejection. AutomaticHELLO rejection
continues and still sets current_resp3: stat CONFIG response is a RESP3 map.

Frozen pre-fix e08cbd284e0e3cf49c1889c7a5a6de5fd94e78aea146c2d94df313d29e6f013f
passes7/20 at artifacts/handshake-before-fix. All12 explicit-failure/tool cases
incorrectly continued. AutoHELLOstat additionally aborted(-6) on CONFIG map
instead of issuingINFO, exposing missing negotiated-state update. Ordinary4
and autoHELLOordinary/scan/eval passed. Exact requests/outputs/status remain.
Parent added unit regressions first and provided refreshed default binary:
20/20 exact now passes artifacts/handshake-after-fix, snapshot
37c182d736e6527697153a7c564c68fd00d59aebfcbd57f676aa9efee551487c.
Harness requires finite status0/1 and correct wire; stop cases require exact
empty stdout and diagnostic. No byte normalization or equal-crash acceptance.
Reference-self initially exposed toolwire assumptions (SCANCOUNT10 and stat
CONFIG-beforeINFO); added RED/GREEN harness unit regression before correction.
Python22 checks pass. Core dumps disabled for subsequent process fixtures.
No source edits and no broad original rerun for this bounded change. TLS20
and malformed HELLO assertion families remain separate pending build/readiness.


### Registered TLS-feature bounded follow-up after typed handshake/HELLO wiring

Both targets BUILD READY; independently snapshotted TLS-enabled candidate and
pinned TLS reference. All60 exact stdout/stderr/status/wire cases pass:
handshake20/20 at artifacts/registered-tls-handshake20,
replication prelude/header37/37 at artifacts/registered-tls-replication37,
ASKING/finite MOVED3/3 at artifacts/registered-tls-redirect3.
All three snapshots have identical candidate SHA256
f9dda58a30098a6ea03f393e91264e2d2262c86601f2cf0a7c06316e12af18c1.
These fixtures use plain loopback TCP despite TLS-enabled builds; encrypted
transport is not claimed here. Initial PUSH handling is a known pending fix,
so no full original suite rerun was started. Parent separately owns integrated
HELLO18 expected-assertion/healthy checks. No production edits or assertion changes.


### Initial HELLO PUSH retained before callback integration

Added fixture-initial-hello-push to differential.py (baseline grows149→150 when
run fully; previous149 evidence remains scoped to its original fixture set).
Complete RESP Push foo:1 precedes valid HELLO map with bulk proto key, thenPING
getsPONG. Explicit-3/show-pushesyes/FAKETTY requires stdoutPONGLF, empty stderr,
exit0 and HELLO→PING wire. Reference-self1/1 passes
/tmp/rcli-initial-push-self-final. Frozen pre-integration candidate fails at
artifacts/initial-push-before-fix-retained: status0/empty stderr but prints HELLO
map as the PING reply (1# "proto" => (integer)3), leaves truePONG unread and resets
peer. No crash was observed. Parent callback integration readiness pending.

Unit-first fixture HELLO-prefix support verifies bulk-key map remains intact.
Peer reset exposed harness artifact-loss defect: raising fixtureerrors before
writing child stdout/stderr/status. Added RED/GREEN persistence regression;
now fixtureerrors are retained in role.json and force unhealthy/FAIL while child
diagnostics survive. They are not suppressed or normalized. Python24 pass;
diff-check pass. No broad original rerun and no source edits.


### Integrated PUSH callback validation

Filtered initialHELLOPush now passes default and TLS-enabled frozen builds at
artifacts/push-ready-default and push-ready-tls. Same previously failing fixture,
no expectation changes. New tools/push-command-regressions.py reference-self39/39
passes /tmp/rcli-push-command-self, then default39/39 and TLS-feature39/39 exact
at artifacts/push-command-default and push-command-tls. Complete requests and
raw stdout/stderr/status retained, finite4s process deadlines, fixtureerrors fail.
36cases cover direct COMMANDDOCS, SCAN and CONFIGGET with standard/raw/CSV/JSON/
quotedJSON/custom-d/-D modes, showpushesyes/no. Push includes rawFF/NUL nested
array payload. Three setup HELLO/AUTH/SELECT push cases prove even explicit
showpushesyes discards before successful initialization. All status0/emptyerr;
wire is exact, HELLO keys remain bulkstrings. These direct metadata command
cases do not substitute for HELP cache/metadata-validation tests. Plain TCP on
both build variants; no encrypted-PUSH claim. Candidate hashes:
default: 3415df4013359b5c180c5bb78c5b12efc85556628738b034a61212674ccb60b2
tls: 193c289b9d2325cfc6808b0a2126a41eb15af23a59ef2194abcf362a423fe6e2
No full original rerun while known help metadata validation work settles.
Next bounded fixture is original nilCOMMANDDOCS HELPGET behavior, parent default
ready/TLS refresh pending. Parent source fix uses unit-first regression.


### Nil COMMAND DOCS HELP metadata edge

New tools/help-metadata-regressions.py retains parent nil-DOCS repro plus RESP2
bulk/array nil and push-before-nil variants. Reference-self4/4 exact passes
/tmp/rcli-help-nil-self; refreshed default4/4 exact passes artifacts/help-nil-default.
HELPGET requires exactly COMMANDDOCS once, stdoutCRLF, empty stderr, exit0;
INFO+COMMAND fallback or builtinGET help is a failure. showpushesno also confirms
callback consumes prefixPush before returning nil metadata. Snapshot SHA256
a059cab75f71c63e25201437ee4f2ea448e7bd6092099c40d018f0923efa311e.
Complete RESP requests,4s deadlines, immutable copies, fixtureerrors fail; no
production edits. Parent's original pre-fix repro/unit evidence retained by
parent; this tester run is after fix. TLS nil4 remains unrun until rebuildready;
malformed metadata assertions/INFO guard remain separate owner work. No full
original rerun while that known work is pending.


### INFO fallback edges: reference correction and retained missing-version failure

Extended help-metadata-regressions.py4→7 with INFO Error, validBulk missing
version and graceful half-close EOF. EOF peer shuts its write side after a
completeINFO request and retains any further client command: source sends no
COMMAND afterEOF. Error and missing-version request COMMAND normally.
Reference-self7/7 passes /tmp/rcli-help-info-self-corrected. Current default6/7
at artifacts/help-info-before-review: nil4/INFOError/INFOEOF pass, but validBulk
missing-version source emits builtinGEThelp137B vs candidateCRLF (same3wire,
status0). Parent informed immediately; not accepted as parity.

The requested missing-key→Someempty premise was disproved by reference and
source921-950: NULLreply/Error returns sdsempty; validBulk without version key
returnsNULL. Added RED/GREEN harness unit for this distinction; exact builtin
help hash assertion avoids copying generated docs, raw output still compared
byte-for-byte. Python25 checks pass. No production edits. HealthyLDB36 rerun
awaits correctedBUILDREADY so stickyEOF guard and missing-version fixes can be
validated on one frozen candidate; no other broad repeat.


### INFO missing-version local correction and independent stdio handoff

Metadata7/7 exact passes local /tmp/redis-cli-redirect-fixed-notls at
artifacts/help-info-local-correction, snapshotSHA256
8c5b7749a8a4a8cdb81810a16e1d6b330cae5fe208fdabccd5013ab8fe0aef27.
This validates the owner's Bulk/Verbatim missing-key None correction while
Error/EOF Someempty behavior stays intact; parent integration not yet asserted.
Healthy LDB36 remains pending integratedBUILDREADY as requested.

Protocol owner tests-only stdio017a2e4 reported source30/30, candidate14/30:
13/26 exact plus1/4 gated semantic. Five ignoredSIGPIPE closedstdout errors,
eight named assertion1878 diagnostic/status mismatches and redirected early
PUSH flush remain open. Three redirected gate profiles expose early flush
without relying on later assertion; actualPTY line visible in both. Final byte
equality after release does not imply timing-semantic equality. Exact and gated
results remain separately classified at /tmp/rcli-stdio-buildready/final-results/
run-g8qroc4q; no tester edits to tools/stdio-regressions.py (owner reserved).


### Native C stdio + integrated INFO correction targeted checkpoint

Parent BOTHBUILDREADY targets frozen before running at artifacts/native-stdio-ready:
defaultSHA2569b0d20cec9de07311bddfaf0f14630ddd014d8e020a8aee1c47b012fbb6583c5;
TLS-featureSHA2566a92ba39d7ad5427d7e57002f568df5246eb6bd85b48d429c582fe963074712c.
Metadata7/7 exact on BOTH (native-stdio-info-default/-tls) confirms integrated
validBulk-missing-key builtin fallback, Error empty-version cache and EOF no
subsequent COMMAND wire, plus nil4. Healthy real LDB36/36 exact/default passes
artifacts/native-stdio-ldb36: TERMdumb/xterm, asyncrollback/syncpersist, same raw
streams/status/state, inherited-SIGPIPEignore fixture remains explicit.
Restart-known-failure/default-signal cases are not included in this healthy36.
PUSH39/39 exact BOTH (native-stdio-push39-default/-tls) and replication37/37 exact
BOTH (native-stdio-replication37-default/-tls) also pass on identical snapshots,
plainTCP transports. No frame repeat, no duplicate stdio30 owned by protocol.
Broad original default91/cluster20/TLS82/TLSCLI13 refresh remains authorized but
held until owner stdio30 result, as requested. No new source edits or bugs found
by these targeted checks; this does not close existing known-failure/UB scopes.


### Global native stdio broad refresh exposes local REPL flush regression

Owner stdio30/30 BOTH (26exact+4gatedsemantic, allsourcevalid) independently
inspected; original assertions unchanged and prior14/30,21/30 RED retained.
Both frozen targets match owner-tested hashes defaultb5c3e6c552234420abbf376778110f7e9c27dee23d55da516771d54767834ef0
and TLSb9cbf98a95888fc36ac12200d157c1ac5cc3f7e4852762e52af66b13d46a4fc5.
Metadata7 BOTH and healthyLDB36 default pass again on these exact snapshots
(stdio-green-info7-default/-tls, stdio-green-ldb36). Broader unchanged original
runs, authorized due global stdio/getaddrinfo changes, retained at:

- stdio-green-original-cluster20/run-y3mgt7qe:20/20 exit0,42.459s.
- stdio-green-original-tls-cli13/run-q9fnkn_4:13/13 exit0,2.072s.
- stdio-green-original-default91/run-rw_tnydf:TIMEOUT120.003s,19 completed[ok],
  no completed[err], SIGTERM-15 from owned deadline cleanup. No91-pass claim.
- stdio-green-original-tls82/run-hfnljpg7:TIMEOUT120.003s,19 completed[ok],
  no completed[err], same-15 cleanup. No82-pass claim.

Both stalled in original InteractiveCLI Parsingquotes, immediately after
Multi-bulk reply. New tools/repl-output-regressions.py reference-self2/2 passes
/tmp/rcli-repl-output-self; same frozen candidate0/2 at
artifacts/repl-output-before-fix. Holdstdin after two original invalidquote forms:
source displays Invalid argument(s)LF within500ms observation; candidate shows
nothing untilquit. Both finalstreams/status equal. These are held-input visibility
SEMANTIC checks, not timing-byte equality. Real privateRedis, complete owned
lifecycle, finite3s child deadline; raw visibility events/timestamps retained.
Parent notified for unit-first local diagnostic flush correction. No assertions
weakened; timeout results are failures despite19[ok]. No source edits. Fullsuite
rerun justified only after bounded fix passes; other knownUB/restart gaps open.


### Local REPL diagnostic flush fix: gated RED→GREEN and original suites restored

Parent unit-first mainFlushSpy and explicit source3715 diagnosticfflush fix
BUILDREADY; no extra preference/repeat/HELP flush asserted. Fresh frozen hashes:
default586f42677e7d76aae1cce0cc7135a51cf76d4a990248c2decfb7773258a9fba9;
TLSa26f647c3e8594bffba65afe0a1fe4fa53b40847eb9f6bbf33d8b629e242b738.
Same two held-input semantic gates now2/2 BOTH at
artifacts/repl-flush-fixed-gate-default/-tls. Untouched original InteractiveCLI
Parsingquotes selected1/1 BOTH (repl-flush-fixed-quotes-default/run-91g75dh7,
repl-flush-fixed-quotes-tls/run-_1q0degw), exit0/no timeout.
Then full original suites using those same snapshots pass:
- full-default91: 91 completed[ok],0errors, exit0, 22.416s, no timeout; repl-flush-fixed-full-default91/run-x6eeigx5/result.json.
- full-tls82: 82 completed[ok],0errors, exit0, 23.577s, no timeout; repl-flush-fixed-full-tls82/run-4utgcslj/result.json.
Earlier120s default/TLS timeouts and failed gate artifacts remain retained;
no source assertions were weakened. Cluster20 and TLSCLI13 from immediately
prior native stdio snapshot remain recorded passes and were not repeated for
this local flush-only fix. Owner stdio30 not duplicated. Updated mode ledger
removes stale scan/handshake GAP descriptions using exact named scoped evidence;
unknown async, UB, LDBrestart and import allocator domains remain open. No full
compatibility claim from these finite checks. No source edits.


### EVAL script file read behavior bounded pre-fix receipt

New tools/eval-file-regressions.py maps pinned evalMode3894 fopen/fread loop.
Reference-self5/5 exact passes /tmp/rcli-eval-file-self, current default4/5 at
artifacts/eval-file-before-fix, frozen SHA256
9d4a41c1ee6d4b67772356d178b356b8ac9fcc7c581ce0f40ee0d58484c2f29d. Directory-as-script is the sole failure:
reference fopen succeeds/fread returns no bytes, sends EVAL empty 0, prints raw
nil LF/emptyerr/exit0. Candidate std::fs::read reports Can't open Is a directory,
exit1 without EVAL. Parent notified before reader change for unit-first fix.
Empty file, binary script embeddedNUL/rawFF, missingrawFF filename exact openerror,
and normal script with comma-separated keys/args (includingrawFF argument) pass.
Complete RESP requests, explicit expected outputs/status/wire,3s process and
owned-loopback-peer deadlines, immutable executables retained. Script files are
owned artifact paths; no external network or Lua engine coverage claimed.
Parent will handle partial-read-error retention in isolated unit; this bounded
external stage does not simulate arbitrary filesystem partial failures.
TLS fclose/exit peer behavior remains protocol-owned stream work; no duplicate.
Awaiting correctedBUILDREADY for bounded5 rerun, no full91 repeat for this change.


### EVAL reader registered fix bounded verification

Parent09d99aa BOTHBUILDREADY; unchanged eval-file5/5 exact passes EACH build at
artifacts/eval-file-reader-fixed-default and eval-file-reader-fixed-tls.
Directory now sends EVAL empty0 and receives nilLF/exit0 as source; emptyfile,
binaryNUL/rawFF script, missingrawFF openerror and commaargs remain exact.
Snapshots:
default SHA256 4a6a042c7abc7af9fb1a391ad93d71e8061efd5fe862380301356118b9e63fe0
tls SHA256 24503626135c496c8c2d90abbb06550a69eb922d64dc7ef38455c6cfeb6eb586
Earlier directory4/5 failure remains retained; no assertions or toolcases
changed. Parent isolated-unit coverage handles partial-read-error retention;
these external5 do not simulate arbitrary partial filesystem errors. TLS-enabled
binary uses plainTCP here; encrypted openfailure close behavior remains separate
protocol-owned tool. No full91 or originalmodegroup repeated for this smallfix.


### Approved four-case hint-suite file I/O stage: source-first failures

New tools/hint-file-regressions.py tests only directory, emptyfile, missingrawFF
and one valid GET vector from pinned assetline5. Original69 vectors, oversized
lines and NULL-hint UB untouched. Source testHintSuite10801 fopen occurs before
cliInitHelp metadata requests; readHintSuiteLine treats fgets errors as EOF.
Reference-self4/4 exact passes /tmp/rcli-hint-file-self, current default2/4 at
artifacts/hint-file-before-fix, immutable SHA256
4a6a042c7abc7af9fb1a391ad93d71e8061efd5fe862380301356118b9e63fe0.
Directory: sourceSUCCESS0/0LF/stderrempty/status0 after normal three metadata
requests; candidateCantopenIsdirectory/255, same metadata wire. MissingrawFF:
sourceCan'topenNoSuchFile diagnostic/status255 and ZERO metadata requests;
candidate has identical streams/status but sends COMMANDDOCS, INFOSERVER,
COMMAND first. Emptyfile and original GET→key vector pass. All raw outputs,
complete RESP requests, filenameshex and statuses retained. Controlled fallback
returns latestINFO version and empty legacyCOMMAND; no external network.
Three-second process/peer deadlines, immutable snapshots, fixtureerrors fail.
Findings sent and accepted by parent before production changes; parent owns
unit-first fopen-before-metadata/fgets-error fix. No implementation edits or
broad reruns. py_compile/diff-check pass; this task added no harness logic change
requiring another unit run. Both-build corrected4 await BUILDREADY.


### Hint-file registered fix: unchanged four cases GREEN both builds

Parent BOTHBUILDREADY after unit-first open-before-initialize and fgets
read-error handling changes. Unchanged tests-only fixture b5ced8c reference
expectations now4/4 exact EACH at artifacts/hint-file-fixed-default and -tls.
DirectorySUCCESS0/0 and missingrawFF no-metadata-wire policies both fixed;
emptyfile and original singleGET vector stay green. Snapshots:
default SHA256 1d7776bffc6506d81ef677313437efbe6599bdaef34d0a3c15691ccbb7e66550
tls SHA256 ccc196b46e0313563df08f5af17cc1656eec65bf37115fac19f18739167b5b5c
Previous2/4 RED retained. No parser concern emerged from the single original
GET vector or read-only diff scope, so original69 asset was not redundantly
repeated; prior full69 observations remain recorded by their hashes. No broad91
run or production edits. TLS-enabled fixture transport is plainTCP, encrypted
file-open exit behavior belongs to protocol's separate tool.

Protocol separately reports TLS ordinary command20/20 on8072b8ba snapshot;
application and peer-close expectations equal, prior12/20 RED retained. This
owner receipt is not a tester rerun and remains separate from hint-file checks.


### Read-only ledger review, approved annotations, native SSL_read TLS82 refresh

Reviewed CURRENT parent acceptance header separately from this worktree's older
historical copy. Current header correctly prevents transferring old default91/
cluster20/TLSCLI13 evidence to newer code. Proposed stale SSLread-regression
"undergoing" line to parent; parent owns acceptance update, tester did not edit
that file or clearly historical sections. Coverage option rows from narrow
original mapper incorrectly omitted newer namedtools; parent approved DOCSONLY
superseding annotations after TLS82, generator/tool logic unchanged.

Authorized only unchanged original TLS integration82 after shared nativeSSL_read.
Runner freezes current target before tests: SHA256
ccc196b46e0313563df08f5af17cc1656eec65bf37115fac19f18739167b5b5c,
same as owner encrypted63 native-read receipt. PinnedTLSreference and validated
originalTLSassets, TclTLS1.7.22, isolatedbaseport37111, deadline90s. Result82/82,
exit0,25.167s, no timeout/errors/exceptions/harnessblockers:
artifacts/native-ssl-read-original-tls82/run-agov7m5n/result.json.
Named provenance retained in upstream-results.json. No default91/cluster20/
TLSCLI13 repeat, no assertions changed. Earlier passes remain their own snapshots.

Approved docs/coverage.md changes annotate proven individual option cases via
stat/latencydist/replica/intrinsic/handshake/redirect/interval and owner-e tools,
addEVAL5/hintfile4/metadata7/encrypted60+optional3 scopes, update finaloptionaudit
artifact reference, and add full-hash TLS82 receipt. Exact/plainTCP/semantic/
encrypted distinctions and knownUB gaps retained. These are manual superseding
annotations; rerunning unchanged inventory generator would overwrite them, so
no regeneration was performed. Diff-check passes; no production edits/newtests.


### Independent integrated-root backup filesystem10 verification

Parent authorized unchanged ORIGINAL10 root tests/cluster_backup_paths.py only.
Read --help and case list: five path kinds xTERMdumb/xterm; no uncommitted16
serializer variants or epoch/uppercase inputs used. Both current root binaries
snapshotted by untouched tool, which also retains fixture.snapshot.py and hash.
Each default/TLS-enabled run10/10 exact PASS, fullsummary invariants independently
checked: rawstdout/stderr/status, completewire, fixturevalid, filebytes/state,
expectedstatus and fileassertions alltrue. Paths:
artifacts/backup-paths-integrated-default/summary.json and -tls/summary.json.
Three-second per-child deadline, no timeout/failures. Candidate snapshots:
default SHA256 1d7776bffc6506d81ef677313437efbe6599bdaef34d0a3c15691ccbb7e66550
tls SHA256 ccc196b46e0313563df08f5af17cc1656eec65bf37115fac19f18739167b5b5c
fixture SHA256 b6f3d0f177fb313ad83c4d904463b6b7265524ea503a86f2bb6c6c0679ca5148 (same both runs).
Controlled one-master/all16384slots, rawFF missingdir/existingfile/validbackup,
nodes.json directory and /dev/full symlink cases. Synthetic SYNC payload validates
transfer/file-state only, not real RDB engine validity. TLS-enabled executable
uses plainTCP; no encrypted-backup claim. Original10 assertions and toolunchanged;
no production edits, serializer16 claims or cluster20 rerun.


### Independent integrated epoch-only serializer16 receipt:14/16, runnerFAIL

Parentfe26594 BOTHBUILDREADY; checked root tool --help, used unchanged opt-in
--serializer-atomic only. Current root tests/cluster_backup_paths.py retains
original10 and adds epochnegative/prefix/uppercaseID xTERMdumb/xterm.
EACH integrated run14/16 exact, runnerEXIT1 (not accepted fullgreen):
artifacts/backup-serializer-epoch-integrated-default/summary.json and -tls.
Original10 plus definedepoch4 all stream/status/wire/file-state invariants pass.
UppercaseID2 remainFAIL BOTH: stream_tuple_equal=false, file_state_equal=false;
wire_equal/fixture_valid/expected_status/file_assertions/source-shape alltrue.
JSON/display/RDBfilename byte and file-state differences remain knownopen,
not normalized or skipped. Full stdout/stderr/status/wire/files retained,
three-second child deadlines and immutable tool/binary snapshots. Hashes:
default SHA256 2240eec020f7176e75c250e63992cd0738609d55ad232233b3d275c57141a8bf
tls SHA256 a2040399c81ad8f5ac7f3ccec76b4d9ae816bc0f838902ecb71dcc7df8cd089c
PlainTCP for TLS-enabled executable; fixed synthetic RDB payload proves
transfer/file effects only. No edits to owner backup tool/production or broad
cluster20/default91 runs. Awaiting ASCII-ID/Unix-pipe BUILDREADY; Session buffer
helpers alone are not production pipe integration evidence.


### Independent ASCII-ID integrated receipt and original cluster20

Parent84d0d5e BOTHBUILDREADY; inspected root backup toolhelp, ran unchanged
--serializer-atomic --lookup-ascii. Combined17/17 EACH runnerEXIT0: original10,
definedepoch4, uppercaseID2 and guarded nonmutatinglookup1 all exact. Artifacts
ascii-id-integrated-default and -tls summaries retain fullstdout/stderr/status/
wire/files, tool/binarysnapshots; seven invariant fields independently alltrue.
DefaultSHA256a4181d26e95c1075c417fcede6b692d2ba67b0698469afa9dfd819ccd7a4a53e;
TLSSHA2560d1a62240dd9b692dbd3e7e6b11bb80007c2e71d5e9621f918b87cd7e36972f2.
Prior epoch-only14/16 runnerEXIT1 and uppercase raw failures remain preserved.
PlainTCP/syntheticRDB scope unchanged; guardedlookup issues onlyINFO/NODES,
no mutation. No changes to tool/expectations or source.

Authorized semantic regression original unit/cluster/cli DEFAULT20/20 passes,
exit0,40.339s, no errors/timeout, base24111/deadline90s. Same frozen default above,
manifest artifacts/ascii-id-original-cluster20/run-2t5197i2/result.json, original
assertions unchanged, logs retained and namedprovenance added upstream-results.
No default91/TLS82/CLI13 repeats or claim these outcomes transfer to later
Unix-pipe changes. All-state cluster/allocator/UB dimensions remain open.


### Independent registered Unix pipe acceptance: bounded7 and original Pipe

Parent55fcbf7 BOTHBUILDREADY. Frozen input manifest
artifacts/unix-pipe-root-ready/inputs.json includes both references and targets:
default886c07b14bf09b5ce09a691547f489d1478e370c8658b15d6eaad45b0597792e;
TLS8086a3d7a536dd30cdb7feb461d0307a9986129a67e1998cf743581cbd1def54.
Unchanged tools/mode-fixtures.py7/7 EACH passes at unix-pipe-modes7-default/-tls:
four scan controls plus three pipe empty/success/error controls. Raw application
stdout/stderr/status and known requests exact; upstream random20byteECHOpayload
is retained/validated separately, not claimed universally byte-equal. PlainTCP
for these7 even with TLS-enabled binary. Per-case3s deadlines, no failures.

Inspected pinned source testname and selected only unchanged "Piping raw protocol"
(originalline1112), ownbase15111/38111,deadline60s. Default1[ok]/exit0/2.527s:
artifacts/unix-pipe-original-default/run-3cjf3sp1/result.json. Actual--tls1[ok]/
exit0/3.892s: unix-pipe-original-tls/run-4fofojhd/result.json, validated original
TLSassets and pinnedTLSserver. No errors/timeouts/exceptions/blockers. Original
semantic assertions check counter1000 and All data transferred/errors0/expected
reply-count pattern after mixed large commands; this is not fullbyte equality.
Same frozen default/TLS hashes above; named provenance in upstream-results.json.

Protocol owner separately ran SAME TLS8086a3d7 snapshot encrypted63/63 and
notify3/3, receipt7e9ad459138ef2aa179432af80d63f4e8b4785cc, rawroots
/tmp/rcli-unix-pipe-root-ready/streams/run-yr20noj_ and notify/run-4d0096hv.
Owner reports allsource expectations/orderpredicates/knownwire/peerclose green;
60exact application/wire/file +3 randomized-sentinel semantic remain separated.
Tester did not duplicate or claim owner runs as own execution. PriorRED receipts
retained. No whole91/82, cluster20, CLI13 or frame repeats; no source/tool edits.


### New matrix dimension: unchanged original cluster TLS is unsupported

Read-only pinned tests/unit/cluster/cli.tcl18-19 explicitly comments TLS cluster
creation is not needed and wraps ENTIRE suite in tags{tls:skip external:skip
cluster}. Its direct execsrc/redis-cli calls omit TLS/cert arguments; general
support/cli.tcl rediscli_tls_config is not used by these calls. Server harness
supports tls-port/tls-cluster/tls-replication but cannot override this guard or
supply missing CLI flags without changing the original test code.

One officialTLSreference --suitecluster --tls guard probe with validated assets,
base41111/deadline90, unchanged archive, exits0 in0.115s at
artifacts/original-cluster-tls-reference-guard/run-8c10yia_/result.json.
Actual stdout:[ignore]: Not supported in tls mode. Completedassertions0,
errors0, exceptions0, literal[skip]0, ONE[ignore] unitblock. Runner manifest
original_skip_count0 counts literal[skip] only; this report explicitly retains
ignore separately. Generic Tcl All tests passed trailer is NOT cluster20
coverage. No test server/CLI encrypted traffic exercised, no source20 pass.
Named metadata retained as referenceguard only; sourceexpectation is unsupported.

Candidate NOTRUN because source does not establish actualTLS scenario validity.
No TLS-feature/plainTCP inference, tag/assertion edits, dependency installs or
defaultcluster20 repeat. Actual encrypted cluster-manager validation would need
a separately authorized controlledfixture or explicit upstream-test adaptation;
that would not be unchanged originalcluster20 evidence. No production edits.


### New actual-encryption live three-master cluster semantic smoke

Approved NEW tools/tls-cluster-smoke.py; not an originalcluster20 adaptation.
Two explicit phases enforce source-first validity beforecandidate; all CLI/server
binaries and validatedcertassets copied/hashrecorded before firstphase. Only
create3masters/replicas0, check, callPING. Six independently reserved free TLS/
busports, port0 (plaintextdisabled), actualcluster-port plusannouncebus, tls-cluster
and tls-replication yes, ownedTLSreference servers/processgroups/datadirs. TLS
client queries verify CA/localhost identity and clientcert, allobservedTLSv1.3.
Startup5s/node, CLIcreate25s/check10s/call10s, query2s and converge12s bounds;
finallyowned cleanup/logsretained, no dependencyinstalls/sourceedits.

First source-only fixture attempt failedSETUP dueannouncebus without actual
cluster-port, letting defaultTLSport+10000 exceedlimit. No CLIstage/candidate
executed; artifactlive-tls-cluster-smoke/reference retained as HARNESSDEFECT,
notreference/candidatebehavior. Added unitREDmissingnetworkhelper→GREEN verifies
actualboundbus equalsreservedadvertisedbus evenTLSport60000. Corrected source
phase VALID (reportedparent BEFOREcandidatephase): create/check/call all0;
all3nodes cluster_stateOK,16384assigned+unique completeSLOTScoverage,3masters,
3knownnodes/directPONG, CONFIGport0 and plaintextprobesnoPONG. Calloutput has3PONG.
Sourcephase2.816s. Then SAME frozen candidate passes same independent predicates,
all3CLIstage0,2.738s. Artifactroot:
artifacts/live-tls-cluster-smoke-corrected/{reference,candidate}/result.json;
raw CLI.stdout/.stderr, statuses/argv/timeouts, states/completeTLSquerytranscripts,
configs/serverlogs and manifest retained. Summarysource_expectations_valid=true,
candidate_semantic_valid=true, raw_tuple_equal=FALSE. No streamnormalization;
IDs/ports/order/timingvary, so classified SEMANTIC actual-encryption evidence,
NOT byteparity, unchangedoriginal20 or broaderclusteracceptance.
CandidateSHA2568086a3d7a536dd30cdb7feb461d0307a9986129a67e1998cf743581cbd1def54;
referenceTLSCLI6c136c98f2a1269e4a59eeb99d669d21b2d3fa5ad26efe49ae830bc4dd613d29;
referenceTLSserver676c40ea93f3e0bbe82b4fb220e01560d6e76b47cf150ac474a0bfd577772020.
Python26 tests pass, py_compile/diff-check pass. No reshard/backup stages, original
assertion/tag edits, othermatrixreruns or productionchanges.


### Independent ordered-union registered boundary and new source-golden scenarios

Parentbe10cb8 BOTHBUILDREADY frozen via unchanged owner tool --serializer-atomic
--lookup-ascii --ordered-metadata. Owner21/21 EACH runner0 at
artifacts/ordered-union-owner21-integrated-default/-tls. Eight complete invariant
fields independently checked including source warning/JSON shapes. Snapshots:
default05de7d9fc19ca5bed19a5eba14652706c898b5487c0ef6cf76c5c519f882366f;
TLS1d70cf9bd8db767ac63b7ae6041a3d415ae5bb2f43baa7c016efbf15f35f9560.
No edit to input-owned tests/cluster_backup_paths.py; dependency snapshot/hash
bd7d2a3c39f5884a9fb223fb4dfa88b4dc42170ba0863ab8f0e48fc2e2fb546f retained.

New tools/cluster-ordered-regressions.py fourexplicitASCII scenarios xTERM=
eightcases. Mixed0002/2/10/01 duplicates,40unique growth migratingthenimporting,
sevenunique+duplicateattempts near expansion, and sole2tail safeatoi-prefix2.
Allnormalownedslots0-16383, one-master topology, onlyINFO/NODES/SYNC; no FIX,
newrawFF, numerical repair calls or productionhelper used for expectedordering.
Source-only8/8 valid at ordered-union-independent-source-corrected; source-self
8/8 fulltuple passes /tmp/rcli-cluster-ordered-reference-self. Every sourcegolden
stdout/JSON/wire/file record and SHA provenance saved BEFORE candidate executes;
union raworder captured directly, explicit inputarrays/duplicate JSON/nodewarning
fragments validated withoutsorting. Setmembership validates unioncoverage only,
never transforms comparedoutput. Per-case sameownedlistener/path reused eachrole.

Frozen candidates EACH6/8 runnerEXIT1 at ordered-union-independent-default/-tls,
all8sourceoraclesvalid. Firstthree xTERM sixcases full stdout/stderr/status/wire/
files exact, including40-key sourceunionorder. Only2tailxTERM fails: sourceprints
pernodewarningAND The following slots are open: 2tail. plusJSONcluster_errors1;
candidate prints samepernodewarning but omitsunionwarning AND cluster_errors
field entirely (notnumeric0). Bothstatus0/stderr/wire/RDBpayload match; stdout
andnodesJSON filebytes mismatch. Parent notified forunit-first rawdict-presence
gating correction. No assertions weakened; allRED receipts retained.

Initialsource-oracle cluster_errors1 assumption for BOTHdirections waswrong:
referencecounts2, singlemigratingcounts1. Added RED/GREEN smallharness unit before
correctingexpectedcount; originalsource bytes retained as superseded expectation
artifact, no candidateclaim made there. Python27 tests/pycompile/diffcheck PASS.
Tool/sourcefixture cleanup bounded3s; rawartifacts and dependencyhash retained.
PlainTCP on TLS-feature executable, syntheticRDBpayload only. No cluster20 or
otherbroad reruns. Awaiting defined2tail correction BUILDREADY.


### Raw ordered-union presence fix: unchanged independent8 GREEN

Owner immutable /tmp/redis-cli-cluster-raw-presence-notls and -tls provided after
unit-first raw2tail/numeric-empty gate regression. Unchanged independent8/8 exact
EACH passes, runnerEXIT0, allsourcegoldens8valid beforecandidate execution at
artifacts/ordered-union-presence-fixed-default and -tls. Complete raw stdout/
stderr/status/wire/files unchanged requirements; firstthree6 staygreen and2tail
unionwarning+cluster_errors field nowexact. Snapshots:
default SHA256 7745652fe38f17e787935fa8b273cec2d4e3f473cc6a2be5c4ccad542e65dedd
tls SHA256 f64c708ded0bfc080719b3474422fb132e3111dd56ec16cede133d69d295bc77
Prior6/8 EXIT1 retained. Owner separately reports original21BOTHgreen and
commit160c737c3e07db930226dae00152e92d03ae7be5; tester did not duplicate those
runs. No numeric repair/order/lifecycle broad claim, plainTCP/syntheticRDB scope
unchanged, no production/tool/assertion edits or broader suite repeats.


### Registered root raw-presence acceptance0a36fc1

Only unchanged independent8 rerun on parent BOTHBUILDREADY root targets, each
snapshotted before sourcegoldens/candidate comparison. Root8/8 EACH runner0,
allsource8valid and full raw streams/status/wire/files exact at
artifacts/ordered-union-presence-root-default and -tls. Snapshots:
default SHA256 234d79d97e0eda57514ea4b27a0363c2d7c87798abb5d54d6432ea5ec61f2ee4
tls SHA256 f7d93e113761e01a5aea47d42c239dcd963badcb4b5139197a5eb9e0cfce3576
This registered-main receipt is separate from earlier owner-provided binaries
in d5666c5. Original6/8 RED retained, no expectations/tool changes. No owner21 or
broad repeats. Holding for protocol canonical7,2 repair-order fixture proposal;
backup union success does not imply repair-order/lifecycle acceptance.


### Canonical7,2 repair ordering and extra configured-owner COUNT baseline

Approved NEW tools/cluster-repair-order.py only. Two ownedfake masters with
consistent per-endpointmetadata: A all0-16383 and sole migrator7then2→B, B no
slots/importers. CLUSTERfixA/--cluster-yes, COUNTinteger0, STABLE+OK modeled;
normalINFO/NODES/CLUSTERINFO/DBSIZE supported, GETKEYS unneeded sourceCase4.
No realRedis, keys/moves, FIXfilesystem effects or alias/prefix/invalidslot cases.
Reference source-first then SAMEreference repeat passes exactfullstreams/status/
wire including actualRESPbytes perendpoint and global orderedcommand events.
Source repairs banner/Case4/STABLE7,2, queries ownerA ZEROtimes; legitimate B
COUNTsequence7,7,2,2 fromtwo sourcepasses6731owners+6795importerdetection.
All legitimate nonowner queries retained, notremoved/normalized.

Baseline BOTH runnerEXIT1 at artifacts/cluster-repair-order-baseline-default/-tls,
allsource expectationsvalid and reference_self_equal=true. Candidate repairs
banner/Case4/STABLE2,7; extraownerA COUNT2,7; legitimateB COUNT2,2,7,7.
CLIstatus0/stderrempty match, stdout/fullwire differ. Separate comparison fields
retain ordering andownerextra-query defects independently; completeendpointargs,
actualRESPrawrequests, metadata, fakeSTABLEeffects and snapshots kept.
Frozen before productionchanges: default234d79d97e0eda57514ea4b27a0363c2d7c87798abb5d54d6432ea5ec61f2ee4;
TLSf7d93e113761e01a5aea47d42c239dcd963badcb4b5139197a5eb9e0cfce3576.
TLS-feature binary uses plainTCP in thisfixture. Parent sentvalidsource receipt
BEFOREcandidateinterpretation and baseline BEFOREproductionfix.

Initial sourcefixture omitted normalDBSIZE and expected oneBcount/slot; raw
reference showedtwo validpasses and finalsummaryDBSIZE. AddedunitRED/GREEN
forlegitimateBcountsequence; integer0DBSIZE response correctedfixture. Initial
source-onlyinvalidexpectation retained ascluster-repair-order-source, notcounted
as sourcefailure/candidateevidence. Corrected source-only golden at
cluster-repair-order-source-corrected; finalbothbaseline includesreference-repeat
validation. Five-secondchild,2speerread/3sthreadjoin bounds and ownedcleanup.
Python28tests/pycompile/diffcheck pass. No source edits, sorting, normalization,
ownerquery filtering, other probes or broadsuite reruns. Await unit-first fixes.


### Approved repair alias and safe-prefix dimensions: source-first RED baseline

Extended SAME tool with opt-in --scenario aliases/prefix; canonical remains
default and its assertions unchanged. Source-only+reference-repeat exactvalid:
artifacts/cluster-repair-aliases-source and cluster-repair-prefix-source.
Aliases0002+2 retain two rawdictionarymembers and sourceperforms repair2twice:
STABLE/banner2,2, zeroownerAcounts, legitimateBcounts2,2,2,2. Sole2tail safe
atoi-prefix2 sourceperforms one repair2/STABLE, zeroAcounts, Bcounts2,2.
Canonical source/self again passes /tmp/rcli-repair-canonical-preserved with
same7,2 and B7,7,2,2. No productionhelpers used inexpectedvalues.

Pinned pre-coherentpatch binaries from canonical baseline reused immutably.
All four candidate runsFAIL runnerEXIT1, sourcevalid/reference-self equaltrue:
artifacts/cluster-repair-aliases-before-default/-tls and
cluster-repair-prefix-before-default/-tls. Alias candidate collapses repair to
one2/STABLE, addsownerAcount2, retains legitimateB2,2. Fakephysicalslotstate
clearsbothaliasmarkers onfirstSTABLE inboth roles; source stillsendssecondrepair
because distinct rawiterator entries persist, so attempt/effectorder is explicit.
Prefixcandidate no repairbanner/STABLE/count atall; fakestate retains numeric2
and raw2tail versus sourceclosedstate. Initialrawmembership/unionwarning equal,
CLIstatus0/stderrempty equal; stdout, repaireffects andfullendpointwire differ.
No ownerquery filtering or nonownerBquery removal. Sourcegoldens written before
candidate; rawRESPbytes/args/per-endpointevents/status/topologymembership kept.
SameAallslots/Bnone/noimporters/Case4, explicit safe mappings only7/2/0002/2tail;
no undefined atoi, invalidslot/index, actualRedis/keymutation or newbroadcases.
Parent sentfullbaselinebeforeproductionrepair changes. Python28tests,
pycompile/diffcheck pass. No source edits or broadsuite reruns.


### Coherent raw-slot repair registered root390d27c acceptance

Parent BOTHBUILDREADY snapshots frozen ONCE at artifacts/cluster-repair-root-ready:
defaultff05dbd75c036538c7d8f0255d5e3af7b8c0b0326230a39a6cef0ad1790b50a8;
TLS17fe3beb26b1aca117f82bdefe355e1856930d19c26ec98626268cd4e427abf6.
Unchanged canonical/aliases/prefix EACH on EACH build:3/3 perbuild, all six
runnerEXIT0, sourcevalid/reference-self equal and ALL raw comparison fields true.
Roots artifacts/cluster-repair-root-{canonical,aliases,prefix}-{default,tls}.
Canonical banners/Case4/STABLE7,2 and Bcounts7,7,2,2; aliases two repair2
attempts/STABLE2,2 and Bcounts2,2,2,2; prefix one repair2/STABLE and Bcounts2,2.
Configured-ownerA COUNT empty inALL. Complete stdout/stderr/status/actualRESP,
perendpointqueries/globalevents/rawmembership/unionwarning and STABLEeffects
match; allsafe rawstates endclosed. Same source-golden and canonical assertions,
no production/helperexpectedvalues. Priororder/owner/alias/prefix FAIL receipts
remain retained; no field filtered or normalized.

Registeredroot receipt separate from owner09eb75c immutable acceptance. No
backup21/independent8 or original20 repeats (latter has noFIX scenarios), no other
new scope/probes. TLS-feature uses plainTCP; no broad repair-case3/invalid/OOB/
overflow/allocator acceptance implied. Await parent nextscope after this receipt.


### Opt-in three-master zero-key Case3 first-peer CLI proof and raw-wire RED

Approved --scenariofirst-peer added to SAMEownedrepairtool; defaultcanonical,
alias/prefix sourceassertions unchanged. Threefake masters Aallslots/B,Cnone;
A rawmigrating2toB thenSAMEraw2toC; B/C importing2fromA. One rawdictionarykey
=>one repair2. EmptyGETKEYS, integer0COUNT and +OKSETSLOT responses only, no
MIGRATE/keys/realservers or invalidslots. Normalmetadata/DBSIZE fullyrecorded.
Source-only +complete reference-self valid at
artifacts/cluster-repair-first-peer-source-corrected; reported beforecandidate.
Sourceactualmovement sequence exactly:
B SETSLOT2 importing A; A SETSLOT2 migrating B; A GETKEYSINSLOT2 10 (empty);
B NODE B, A NODE B, C NODE B (alllowercase node onwire); C STABLE (uppercase).
Case3banner actualendpointB confirms firstpeer selection, ownerCOUNT[];
B/C eachCOUNT2,2. No normalization of comparedRESP bytes or arguments.

Accepted390d27c frozen roots ff05dbd7.../17fe3beb... reused. BOTH firstpeer
baseline runnersEXIT1, allsourceexpectationsvalid/reference-self equal:
artifacts/cluster-repair-first-peer-baseline-default/-tls. Candidate chooses B
correctly and matches fullstdout/stderr/status0, counts, modeled effects,
remainingmembership and actualendpoint/ID ordering. ONLY observed mismatch is
rawSETSLOT operationcase: IMPORTING/MIGRATING/NODE uppercase vs source lowercase.
GETKEYS2 10 and uppercaseSTABLE exact. Thus wire/movement_sequence comparefalse,
not acceptedfulltuple. Earlierbefore-default/-tls captures also retained.

Initialoracle assumeduppercase operations from semanticproposal; source fullwire
disproved it beforecandidateacceptance. AddedunitRED/GREEN preserving exactsource
lowercase importing/migrating/node and uppercaseSTABLE; sourceexpectations now
valid without transforming observedbytes. Python29/pycompile/diffcheck PASS.
No production edits, existing29scenario acceptance transfer or broaderprobes.

Read-only protocol cachecaller map remains latentUNMEASURED discrepancy: source
Case3 MoveSlot usesVERBOSE withoutUPDATE while Rust commonmove_slot updatescached
bitmap. SourceShowClusterInfo runs BEFORECheck, notafter; fixturefabricates NO
finalfooter/count mismatch. Modeled configured_node_views are fakeendpointstate
afteractualNODE commands, NOT sourceCLIinternalcache. Snapshot/lifecyclecache
claims require separate authorized observablefixture. No rawnumeric-aliasCase3
followup or cacheprobe performed. Parent received rawwirebaseline before fixes.


### New optimized-build matrix at parent-declared source390d27c

Parent release BOTHBUILDREADY; snapshots acknowledged BEFORElatercasingpatch
rebuilds. Buildprofile release, manifest artifacts/release-390d27c-pins:
defaultSHA256d6482872627a4aea5cd7baa640d13c9c67ee46ba051a99ff55ed79104e22cb7b;
TLS-featureSHA256456004968ac153ba65b7bfdef8a92dfb530287c6e6715d4e45003930ec6723ea.
Unchanged generaldifferential150/150 exact EACH exit0, fullsummary checked at
release-390d27c-differential-default/-tls; matching pinnednoTLS/TLSreferences,
reference/candidate/server immutableinput copies+hashes retained. Everycase pass
includes explicit sevenBigNumber exit1 known diagnostics (notgenericcrashpass).
Realstate/URI/quoting and initialPUSH case retained. TLS-enabled150 usesplainTCP/
Unix fixturetransport, NOTnewencryptedcoverage. No scripts/assertions changed.

Unchanged ROOTtools/stdio-regressions.py defaultRELEASE30/30 exit0/allsource
expectationsvalid, fullsummary verified at
release-390d27c-stdio-default/run-0wihhn2d/summary.json.26exact process/output/
wire/signal cases and4gatedvisibilitysemantic remain distinct; optimizednative
assertion/stdio behavior validated only within these cases. NoTLSstdio30rerun,
protocolownsactualencryptedcommand20release. No full91/82 repeat.

ThisNEWprofile scope does not close knownCase3casing defect absentfrom150/30.
Atomic1f05b60 ownerdebugreceipt4scenariosgreen is separatelyreported, nottested
bythis release matrix; await registeredrootBUILDREADY. Sourceparentdeclared
checkpoint390d27c and exactbinaryhashes identify evidence; latercode gets no
implicitcredit. No production/tool changes or broaderparityclaim.


### Registered Case3 casing rootd04866c: four build profiles accepted narrowly

Parent ALL4BUILDREADY, snapshottedall BEFOREtest at
artifacts/case3-casing-root-pins/manifest.json. Unchanged --scenariofirst-peer
ONLY on default/TLS xdebug/release: FOURrunnerEXIT0. Fullsummaries independently
asserted sourcevalid/reference-self equal/passed and ALL14rawcomparisonfields
true. Combinedfullreceipt case3-casing-root-pins/summary.json embedsallfour;
individual roots case3-casing-root-{default,tls}-{debug,release}/summary.json.
All CLIstdout/stderr/status, actualRESPperendpoint/events, rawmembership/union,
Case3firsttargetB, lowercaseimporting/migrating/node, uppercaseSTABLE, keyqueries,
COUNTs and modeled effects match. One rawdictkey=>one repair, no actualkeys or
MIGRATE. Matching noTLS/TLSreferences; fixturetransport plainTCP only.
Snapshot hashes:
default-debug SHA256 550b3b46b0d88d7de5f2283c27c84ac879477738ea76ac5ec8a898823fe0ec92
default-release SHA256 2ffb5ccfb48f8872e1ecdd9bfaa6f21eb11d017e3495dd195a7803b3da496871
tls-debug SHA256 6451487fc1bf10de539ae64447d04df181ba9a6eb673e323d665b9cadf433c8b
tls-release SHA256 412d325f89769188aa3a0e35bea0cab4efccf4e1faa8e57dfa63ff0373f64a47
EarlierCase3wireRED retained. This sourcepoint/profile-specific acceptance
is separate from source390d27c release150/stdio30 receipt; noCase3credit was
transferred from those tests. No old3/backup21/independent8/general150 or full
originalsuite repeats; tool/expectations unchanged, no production edits.
SourcecacheUPDATE caller-map remains latentUNMEASURED; no fabricatedfinalfooter
or newprobe. Receipt reported before any nextscope.


### Newly observable non-UPDATE Case3 cache discrepancy via distinct raw aliases

Approved ONLY opt-in --scenariofirst-peer-alias. Existingfour default/assertions
unchanged. Same3fake masters, A raw0002→B then2→C, B/C importing2A, allsafe slot2
and no realkeys/MIGRATE/engine/invalidslots. Source-only complete reference-self
valid at artifacts/cluster-repair-cache-alias-source BEFOREcandidate. Distinct
rawdictkeys produceTWO repair2 attempts, sourcefirstnumericpeerB both; complete
movementsequence repeatedtwice/CSTABLEtwice. Source noACOUNT, B/C eachfour2COUNT.
Rawinitialmembership/unionwarning, metadata/DBSIZE requests and allRESP retained.

Acceptedcasingd04866c debug snapshots550b3b46.../6451487f... tested EACH:
artifacts/cluster-repair-cache-alias-before-default/-tls. BOTH runnerEXIT1,
allsourcevalid/refselfequal, CLIstatus0/emptystderr/fullstdout and twoCase3firstB
movement/effects MATCH. Actualwire/count difference onSECONDattempt: source
A[], B[2,2,2,2], C[2,2,2,2]; candidateA[2], B[2,2,2], C[2,2,2,2]. Thus oneextra
configured-initial-ownerA query and oneomittedB query prove cacheUPDATE policy
observable, rather than hypothesizedfooter. SourcecachedownerA afterCase3noUPDATE;
candidatecachedbitmapmovesownershipB. Fakeendpointconfiguredviews afterNODE B
match bothroles, but CLIcachedowners differ; no syntheticfinalsummary assertion.

Parent received sourceexpectations BEFOREcandidateinterpretation and fullrawRED
beforeproductionpatch. Full stdout/status/stderr/query/membership/STABLE effects
remain unnormalized; extra/missingqueries not filtered. Firstpeerunique4profile
GREEN remains scoped to thatcase, not thisnewaliasdimension. Python29tests,
pycompile/diffcheck PASS. No source edits, releasealiasclaim or othernewprobe/
broadrepeat. Await unit-first cachedbitmap UPDATE-gate repair and BUILDREADY.


### CacheUPDATE gate registered rootf647a89 targeted receipt BEFOREoriginalruns

ParentALL4BUILDREADY frozenallprofiles at cache-gate-root-f647a89-pins/manifest.
Debugdefault/TLS unchangedfive scenarios5/5 EACH; release default/TLS ONLYcache
first-peer-alias1/1 EACH: twelve total runnersEXIT0, allsourcevalid/refselfequal
andALLrawcomparisonfieldstrue. Fullcombinedreceipt targeted-summary.json under
samepinsroot. Individual cache-gate-root-debug-{scenario}-{default,tls} and
cache-gate-root-release-first-peer-alias-{default,tls}. Rawaliascachedefect now
observablyfixed: bothrepairs retain initialconfiguredownerA, zeroACOUNT and4B/4C
counts, movementsequence/rawRESP/fullCLI/effects match source; oldquerywireRED
retained. No tool/expectation edits. PlainTCP onTLS-feature targetedfixtures.
Hashes:
default-debug SHA256 77a517b326ab0693b8ff2cfc6c40294d5f74cc742a3c206c9654a8d4c0adcdb4
default-release SHA256 7e6c3b70ffc216ebc70d96dab49fd0237ce461a624a13b14ebfb528a33c9494b
tls-debug SHA256 3aa37ec8c5ec520c39613af82876be729f4b6d5f685453a25b2edc40cc5f2229
tls-release SHA256 9e2eab128881f448b513efe6dd934643e09e6e2810686a4c41d99752784bbedc
This targetedreceipt sent BEFOREauthorized NEWreleaseofficial default91/
actualTLS82 runs onSAMEfrozenreleasebinaries. No originalcluster20 (heldforrawflag
slice), CLI13 or general150 repeat. KnownopaqueFFflag stdout/JSON defect remains
open and cannotbe waived by passing targeted or upcoming original suites.


### NEW optimized original integration matrix: release default91 and actualTLS82

After targetedf647a89 receiptc90a41f was sent, ONLYauthorized unchanged original
integration/redis-cli ran onSAME frozenreleasebinaries (notcurrentmutabletargets).
Parent-declaredsourcef647a89, profileRELEASE:
default7e6c3b70ffc216ebc70d96dab49fd0237ce461a624a13b14ebfb528a33c9494b;
TLS9e2eab128881f448b513efe6dd934643e09e6e2810686a4c41d99752784bbedc.
First optimizedprofileoriginalsuite evidence, distinct from prior debug91/82
and older source390d27c optimizedgeneral150/stdio30. Results:
- default91: 91 completed[ok] scenarios, exit0, 20.831s, errors0/exceptions0/literal-skips0, no timeout/blockers; release-f647a89-original-default91/run-defnydh8/result.json.
- tls82: 82 completed[ok] scenarios, exit0, 21.585s, errors0/exceptions0/literal-skips0, no timeout/blockers; release-f647a89-original-tls82/run-ijcy5ui6/result.json.
Ownedbaseports18111/40111,deadline90s, retainedshortoverlays/logs/serverstate;
actual--tls usesvalidatedoriginalcertassets/TclTLS1.7.22/pinnedTLSserver. Source
assertions andhelpersemanticsunchanged, no byte-equality claim for nondeterministic
originalsemantic checks or helpernewline handling. Namedoutcomes/hash provenance
in upstream-results.json. No originalcluster20 (deferredrawflag), CLI13/general150
or unrelatedrepeat. KnownopaqueFFflagreplacementstdout/JSON discrepancy remains
OPEN: these passing finite suites do not contain thatfixture or waiveit.
No production/tool/assertion edits or othernewscope. EarlierRED receipts retained.


### Rawflag registered693fd41 ALL4 targeted receipt BEFOREoriginalcluster20

ParentALL4BUILDREADY frozenonce at rawflags-root-693fd41-pins/manifest.json.
Read owner tool --help: one --reference shared by feature-labeledcandidatepair.
ToolUNCHANGED. Ran debug/releasepairs againstBOTHmatching sourcefeatures, retaining
allrows:8feature-matched dumb/xterm comparisons PASS,8auxiliarycross-reference
comparisons PASS,8reference-self comparisons PASS. All32raw observations healthy,
status0/emptyfixtureerrors/no timeouts and bothrawdisplay/JSON predicatesvalid;
fullstdout/stderr/status/rawRESP/files exact. No row/byte normalization/filtering
or UTF8parse ofnodes.json. TLS-feature fixturetransport plainTCPexplicit.
Combined targeted-summary.json underpins embeds allfourfullsummaries;
individualrawflags-root-{debug,release}-reference-{default,tls} roots retain tool
androotdependency snapshots/hashes, initialtopology/rawRDBfileeffects. The extra
cross-reference rows are labeledauxiliary, never confused with matched profiles.
Snapshot hashes:
default-debug SHA256 f357bc28e8159d0f4b50c41733813cafb3b41faf249c6c55849b57ab8a254191
default-release SHA256 768d226aa8a21085e8ee18d326e54b9bf36b45073957771a5c2a2617de79c2f8
tls-debug SHA256 957db0ca6b4d56335e48194622247ce9f2d9d02f215f24a22abd7f1bed4095f1
tls-release SHA256 ec1bebc8637a2abc6ad87ac0111b9c90407e30fe0149850107a583c85befe8b7
This independentlyresolves prioropaqueFFFLAG4/4RED for thesefourbinarysnapshots;
priorrawflagRED retained. NEWprotocol opaqueFFID display/name/RDBfilename failures
are a SEPARATE OPENgap, not waived. Targetedreceipt sent BEFOREauthorized original
cluster20 DEFAULToptimized sharednode-info regression onSAMEreleasebinary.
No owner21/independent8/repair5 or full91/82/CLI13/150/stdio repeats. No production
or ownertool/dependency/assertion edits; rawIDs toolreserveduntouched.


### Optimized originalcluster20 after shared rawflag/node-info slice

Targetedreceipt e563595 sent BEFOREoriginalrun. Parent693fd41 optimizedDEFAULT
samefrozenSHA256768d226aa8a21085e8ee18d326e54b9bf36b45073957771a5c2a2617de79c2f8,
profileRELEASE; originalunchangedunit/cluster/cli20/20 [ok]scenarios, exit0,
39.373s, errors0/exceptions0/literal-skips0/no timeout orharnessblockers. Own
base25111/deadline90, pinneddefaultRedisserver, retainedshortoverlay/logs/state:
artifacts/rawflags-release-original-cluster20/run-r4qb4_4y/result.json.
Newoptimized cluster semantic evidence, notinferred frompreviousdebug20 or
TLS-feature plainfixture. Originalassertions/helpersemantics unchanged; no
byte-parity claim for dynamicIDs/timing/outputorder. Namedhash/provenance in
upstream-results.json; laterpatches receive no automaticcredit.

KnownNEWopaqueFFID display/JSON/RDBfilename/stderr replacement remainsOPEN and
is notexercised/waived by ordinaryASCII-node original20. Rawflagtargeted8matched
comparisons remain scope-specificfourprofiles. No full91/82/CLI13/general150/
stdio or owner21/independent8/repair5 repeats, production/tool edits or other
newscope. Await parentnextboundary after this receipt.


### NEW call-specific ASCII prefix weight query baseline for byte-ID refactor

Approved tools/cluster-id-queries.py, no edit to protocolbyte-id-ops/tool or
existingowner21/repair5. Two fakefullnormalmasters A=a40(allslots)/B=a39+b(none),
both shareprefixa. CLIrebalanceA --cluster-weight a=1 --cluster-simulate, no
use-empty-masters. PeerALLOWLIST onlyread-onlyINFO/NODES/CLUSTERINFO/DBSIZE/
validCOUNT, anyunexpectedASM/mutation refused+fixturefailure; no realservers.
Source-only+fullreference-self VALID beforecandidate at
artifacts/cluster-id-query-source. Sourceactualbalanced/Norebalancingneeded,
all16384covered, exit0/emptyerr; actualwire AINFO,NODES,NODES; BNODES,NODES,
noCOUNT/DBSIZE/ASM/mutation. AllcompleteRESP/metadata/status/streams retained.

Source4496 abbreviatedlookup function snapshotted from pinnedgitshow, SHA256
e6ae5b7e020ceef4303c39662f0a23a719787d1a7474e3818c5039272769d978;
actualimplementation firstprefixmatch+break despiteunique-prefixcomment. Declared
inputorderAfirst yields sourcecontractfirstIDa40. OBSERVABILITYLIMIT explicit:
a=1/defaultweights1 withBexcluded cannot distinguishfirst-vs-last runtimechoice.
This CLIcaseproves acceptingasharedprefix/norejectambiguity/no-movepath, NOT
independentlywhichcandidateID wasselected. No inferredselected-ID footer/log.
Sourcecontractprovenance is separate from actualruntimecomparison evidence.

Accepted693fd41 debugpinsf357bc28... default/957db0ca... TLS-feature EACH1/1 exact
PASS at artifacts/cluster-id-query-before-default/-tls, runnersEXIT0. Allsource
valid/refselfequal, fullstdout/stderr/status and completeperendpointRESP/events
wire equal. PlainTCP evenTLS-feature; no release/encryptedclaim. Sourceexpectations
sent beforecandidateinterpretation, no productionhelperexpectedvalues or code
proposal. Tool snapshotsbinary/requestparser and hashes/provenance;5schild/2speer/
3sthread bounds withownedcleanup. pycompile/diffcheck PASS. Rawbyte-ID operational
failures remain protocol-owned OPEN, notwaived by thisASCII case.


### Coherent byte-ID registerede30575b ALL4 targeted receipt BEFOREoriginal20

ParentALL4BUILDREADY frozenall at byte-ids-root-e30575b-pins/manifest.json.
Unchangedowner tools/cluster-raw-ids.py defaultFF40byte and opt-inNBSP40byte,
plus cluster-byte-id-ops.py Case3/delnode, strict allrawCLI/status/wire/filename/
files/effects across debug/release xdefault/TLSfeature. Feature-matched24/24PASS:
FFbackup8+NBSPbackup8 (dumb/xterm eachprofile), operationalCase3/delnode8. Each
sourcevalid/refself exact. Toolsrequirepaircandidates andone sharedreference;
ranbothsourcefeatures perbuildprofile to retain correctmatchedlabels. Auxiliary
24cross-reference comparisons alsoPASS, allpreserved separately, no rowfiltering
or claim auxiliarypairs arematchingfeatures. Fullcombinedtargeted-summary.json
underpins embeds everyownertoolsummary andcontrol receipt. Backuproots
byte-ids-root-{debug,release}-reference-{default,tls}-{ff,nbsp}; opsroots
byte-ids-root-ops-{debug,release}-reference-{default,tls}. AllrunnersEXIT0,
sourceexpectations valid, no timeout/fixtureerrors. LiteralFF/NBSP display/name/
RDBfilename and rawpeerIDs/FORGET query nowexact; oldRED receipts remain intact.
AllTLS-feature targetedtransport is plainTCP, syntheticRDBpayload noengineclaim.

Requested debugcontrols unchanged: owner21/21, independentunion8/8, repair5/5,
ASCIIquery1/1 EACHfeature=35/35 EACH/70 controlcasesPASS withfullsource/wire/files
invariants. Rootsbyte-ids-root-control-{owner21,union8,query}-{default,tls} and
byte-ids-root-control-repair-{scenario}-{default,tls}. ASCIIweight1 case onlyproves
sharedprefixacceptance onbalancedpath; runtimefirst-vs-last remainsunobservable,
sourcefirstmatchcontractprovenance unchanged. No ownertool/dependency/assertion
edits, productionhelperexpectedvalues or UTF8parse/normalization ofrawnodesJSON.
Snapshots:
default-debug SHA256 bbef66b017c094f15febb350c34055075d6ad08f1f3f8f1cc48cb526ff37dfe2
default-release SHA256 9245edf5d1590554f5d15da4c676f5e47a812c1fde423b74ea82b04751d16589
tls-debug SHA256 b1d29b1f3f5dff31bdb30a40391c939a3e27421c5e92f0037f0322dc9f642003
tls-release SHA256 09a32caaf2b34e9aa9e88befd8793f4686c7b2e05c80e5013f17f5251f0c487f
Thisreceipt sent BEFOREauthorized originalcluster20 DEFAULToptimized onSAME
releasepin. No91/82/CLI13/150 repeats. NEWrawreplica/passiveFFFEcollision/locale
categories remain explicitlyUNCLAIMED, protocoltoolsreservednotduplicated;
passing targetedcases neverpromotes those separate unrun/active dimensions.


### Originalcluster20 optimized semantic regression after coherent byte-ID refactor

Targetedreceipt4b65678 sent BEFOREoriginalrun. Parent-e30575b frozenDEFAULT
RELEASE9245edf5d1590554f5d15da4c676f5e47a812c1fde423b74ea82b04751d16589,
samepin asfourprofilebyte-IDtargetedmatrix; unchangedoriginalunit/cluster/cli
20/20 completed[ok], exit0, 44.393s, no timeout/errors/exceptions/harnessblockers;
literal[skip]0. Artifactbyte-ids-release-original-cluster20/run-sewppxv5/result.json,
ownedbase26111/deadline90,pinnedreferenceRedisserver, shortoverlay/logs/state kept.
Namedhash/provenance retained in upstream-results.json. Semantics oforiginal
assertions unchanged; dynamicIDs/timing/order aren't claimedbyteparity.

No91/82/CLI13/150 repeat, orlater-source evidence transfer. Known FF/NBSPbackup
and rawoperationalIDcases areGREEN only ontheirrecordedsnapshots/profiles; NEW
rawreplica/passiveFFFEcollision/localecategories remainseparateUNCLAIMED/active,
not coveredbyordinaryASCII-IDoriginal20. No tool/assertion/productionedits or
scopeexpansion aftertargetedreceipt. All priorraw-IDRED receipts retained.


### Atomic default manager-host guard: BLOCKED, zero behavior coverage

Persisted tools/cluster-host-bytes.py defaultguard and meaningfulNSS unit only.
Read originalconnection-audit.py networknamespace setup before implementation.
Default unshare-n verifies changednetnamespace, ONLYlo, routeslo, then denies
unreviewedNSS providers before any resolver/CLI/control. Currenthosts sources
files/mdns4_minimal/dns/mymachines failguard. Source/candidate cases0, noDNS or
CLIprocess launched, nothealthy-equal timeout/crash. Artifactsretained:
cluster-host-byte-source/summary.json initialBLOCKED;
cluster-host-byte-guard-blocked/summary.json+manifest.json guard-onlyBLOCKEDexit2.
Manifestnet4026532558 vsorigin4026531833, ONLYlo/routeslo, NSSsha256
0b955d14e07f12048c0eb69d9bf1a2c693636014d5007381286b2163fbeac8b8,
resolver_or_cli_started=false. Guardonly never launches cases even ifprereqs pass.
Sourcepathsintended but binarybehavior NOTexercised. MinimalunitREDmissingguard
helper→GREEN validates files/dns permitted, unknownproviders/empty blocked;
Python30pass. Dirtytool/tests preserved duringcapacityhold; no source/candidate
probe orfileedit afterHOLD untilparentreleased ONLYpersistence. No productcode.

Parent separately took over privatefiles-only experiment /tmp/rcli-host-files-only.py:
source4/4valid /tmp/rcli-host-files-source-corrected; old/currentbaseline
/tmp/rcli-host-files-candidates has4rawstderr mismatches+4ASCIIexact. Initialdriver
missingguard_only AttributeError beforeCLI excluded. Theseare PARENTexecutions,
not transferred todefaultguard. Approved opt-in privateNSS persistence follows
SEPARATEcommit; defaultblocked behavior remains. No newbehaviorrerun authorized
untilunit/persistence reviewed. No ordinaryenvironment DNScoverage claimed.


### Separate approved opt-in private files-only NSS persistence (no behavior rerun)

Defaultblockedguard atomiccommit126dfa3965c4b4cd2182afe262f70ddef221ca72 first.
THEN persisted --files-only-nss mode in ownhosttool, based onparent-reviewed
/tmp/rcli-host-files-only.py. NEWmount+netNS checked againstoutside namespaceIDs;
FIRSTmountoperation --make-rprivate / recursively, verifies no shared/master/
propagate_from tags acrossrootANDdescendants beforeanybind. Retained NSSsnapshot
changes ONLYsinglehostsline tohosts:files (lineendings preserved); privatebind to
/etc/nsswitch.conf remountbindro, actualbytes/hash and kernelST_RDONLY verified.
Retainsoriginal/privateNSS, before/private/aftermountinfo andhosts.snapshot,
assertsh-rawFF absent. No /etc/hosts edits/globalfilechanges/preload/DNSserver.
Parent NSS/hosts beforehashes verifiedunchanged afterchildexit. Manifestpolicy
explicitprivateNSSscope, not incorrectno-mounts orordinaryDNScoverage.

Nscdguardrecords lstat BOTH/run/nscd/socket and/var/run/nscd/socket plusdirs,
requiresabsence atsetup ANDbefore/afterEVERYCLI. Any leafobject/danglingsymlink
blocks; noresolverdaemonaccess silentlyallowed. Source/candidate assertions and
twoaddresses unchanged. Default currentNSSmdns/mymachines stillBLOCKED. Mount/
namespace/NSS/readonly/nscd failures BLOCKED/nocoverage. Guard-only returnsbefore
closedportcontrol/CLI/resolver calls. No hostbehaviorrerun beforethiscommit.

Meaningfulunit-first4RED→GREEN plus2additionalguard tests: exactsinglehostsline,
sharedchild blocksbind, unchangedmountNS blocksallmounts, danglingnscdsymlink
isNOTabsent, mountcommand0 doesnotreplacekernelreadonlyproof, nscdfailureblocks
Popen. Python36tests PASS, pycompile/diffcheck PASS. ONLYguard-onlyvalidation:
artifacts/cluster-host-private-nss-guard-only exits0/NO_BEHAVIOR_COVERAGE;
net4026532716≠origin4026531833, mnt4026532715≠origin4026532215, ONLYlo,
recursiveprivate+bindrotrue, actual/privateNSSSHA256both
8c1dc1745c970dc9b84dc5c5f24daf7305e3e0bcb3de2d7a35a214c620fceea0,
NSCDsocketpaths/dirsabsent, parentfilesunchanged, source/candidatecases0 and
resolver_or_cli_started=false. Defaultguard-only cluster-host-default-guard-preserved
stillBLOCKEDexit2; no source/candidatecase launched bytester.

Read-onlyinspected PARENTbehavior receipts separately: /tmp/rcli-host-files-source-
corrected/summary.json source4valid; /tmp/rcli-host-files-candidates/summary.json
4rawstderr mismatches(old/current xfeatures) and4ASCIIexact, allsourcevalid.
Initialdriver missingguard_only AttributeError beforeCLI remains excluded. These
are parentexperiment evidence, not executionofthispersistedopt-in mode. Source
andfixacceptance awaitparentreview/authorization; no ordinaryenvironmentDNSclaim
or productioncode changes. Existingconnection-audit/otherowner tools untouched.


### NEW private mapped manager-host backup source baseline BEFOREcandidates

Approved separate tools/cluster-host-backup.py; existinghostdiagtool unchanged.
Explicit --private-hosts requires NEWmount/netNS, readonlyhashed47db isolation
helper snapshot andinputFixture/file_state snapshot. RecursiveprivateFIRST then
NSSfiles-only RO bind, SECONDRO/etc/hosts bindretainsoriginalbytes plusONLYowned
127.0.0.1 h-rawFF mapping. LABELrejectsNUL/slash/ASCIIspace, originalmustnotalready
containrawhost. BothkernelRO/actualbytes/hash+privatepropagation verified;
ONLYlo/routeslo, nscd2socketpaths absentsetup+before/aftereachCLI. Parentglobal
NSS/hosts unchanged; noDNS/preload/ordinaryenvironmentcoverage. Originalhosts
snapshot rawhostabsence refers BEFOREauthorizedmapped snapshot, explicitlyscoped.

New meaningfulguards mappingretainsoriginal/rejectsaliasunsafe labels, secondbind
blockedifpropagationnotprivate andkernelROflagrequired evenmountcommand0.
Python39tests/pycompile/diffcheck PASS; guard-only0 at
artifacts/cluster-host-backup-guard-only, source/candidatecases0. No infoblocker:
source-onlystartedhandle92248 afterguards andcompletedEXIT0. Sourcebaseline
SENTparent/accepted BEFOREanycandidate at artifacts/cluster-host-backup-source:
8/8sourcevalid+8/8reference-self exact (noTLS/TLSreference xraw/ASCII xTERMdumb/
xterm),16sourceCLIstatus0/no timeouts/fixtureerrors,candidate0. ActualfilesNSS
acceptsrawhFF, sourcekeepsARGVhost AFTERcanonical127advertisedself metadata in
display/JSONhost/exactRDBfilename. Fullstdout/stderr/status/INFO,NODES,SYNC+31B
syntheticfileeffects strictsourceassertionspass; no realRDBengine/advertisedfriend/
MIGRATE/MEET inference. RawJSONnotUTF8parsed ornormalized. Bothbindings/global
unchanged proof retainedmanifests/hostssnapshots/mountinfo/NSCDlogs/sourcefiles.

Parent nextauthorized separateold693/currente305debug BEFOREroot and reviewed
host780pre-comma ownerAFTERroot, unchangedcases/expectations. Thiscommitcontains
ONLYsource/harnessreadiness, notcandidateacceptance; no source/prodcode edits.
Commafollowup a3ebfab and grammarselector queue remain separate fromthisbaseline.


### Private mapped host backup before/owner-reviewed-after receipt

Sourcebaseline668e924 was SENT andaccepted beforecandidates. Unchangedtool/cases/
sourceexpectations then separateauthorized runs:
artifacts/cluster-host-backup-before: source8valid/refself8exact, old693/currente305
debugdefault/TLSfeatures rawhFFxTERMs8FAIL andASCII8exact, runnerEXIT1. Rawhost
loss causesresolverfailure inprivatefiles mapping; CLI1 vs source0, noapplication
INFO/NODES/SYNC orRDBfiles, diagnosticreplacementFF→EFBFBD retained. No fallback
alias invented; exactonlyownedhFF mapping. OldRED preservedwithrawCLI/status/
endpointwire/files andnamespaceprovenance.

artifacts/cluster-host-backup-reviewed-after: SAMEsource8valid/refself8exact,
reviewedpre-comma780host owner snapshots BOTHfeatures raw/ASCIIxTERMs8/8exact,
runner0. Strictdisplay/JSONhost/exactfilename,31Bpayload/fullINFO,NODES,SYNC/files
allmatch; no production/assertion/tool edits. SourceCLI16processes/root all0,
NSonlylo/privateNSS+secondhostsRO/nschange/nscdabsence/globalparentfilesunchanged
verified ineachroot. Thisis OWNERIMMUTABLE snapshot evidence, NOT registeredroot:
current-default source /tmp/redis-cli-cluster-byte-hosts-reviewed-notls SHA256 377a8996e873661969c180aa4bcf58fa338cc2f1f77ecb5f7adc4a7caf96b9e9
current-tls source /tmp/redis-cli-cluster-byte-hosts-reviewed-tls SHA256 94320ab0eeb3ef3d47065086a2ae89688aab239d22eadc52d05a5b8a67efab3c
No ordinaryDNS/actualTLS/advertisedfriend/MIGRATE/MEET/realengine inference.
Parent c5b3aef rootpins andcommaselector acceptednext, nottransferredfromthese
owner780 snapshots. Existinghostdiagunchanged duringbackups; grammarpersistence
followsseparately withoutduplicatingparent/tmpbehaviorprobes.

### Explicit host grammar selection persistence

Added opt-in `--case-group address-grammar` to cluster-host-bytes.py: untouched default two cases; grammar selects exact raw `h,tail:1`, `h:1,tail:2`, and ASCII closed control. Parent source-first artifacts cluster-host-grammar-source and reviewed-before remain provenance; no behavior rerun in this persistence step. Selection regression observed RED (missing helper), then all40 harness unit checks GREEN. Existing files-only NSS isolation guards and default blocked policy unchanged. No production edits.

### Registered c5b3aef host targeted acceptance

Frozen parent pins artifacts/host-root-c5b3aef-pins (source c5b3aef3fc25e60086d82eb8b6f924271069e128), all four debug/release default/TLS-feature profiles. Artifacts host-root-c5b3aef-targeted/verified-full-summary.json: full arrays verified, **104/104 exact controlled comparisons PASS**, all20 driver processes exit0. Host diagnostics default2 plus grammar3:20 matched comparisons; mapped host backup:16 matched comparisons, fresh source8/refself8 valid in each debug/release pair. Debug controls owner21 + independent union8 + repair5:34 each feature,68 total. No auxiliary cross-feature rows. Source validation and raw streams/status/RESP/files/effects preserved; all source expectations valid. NSS-only diagnostics and private NSS+hosts mapped backup isolation scopes remain explicit; all connections plaintext even TLS-feature binaries. Synthetic backup payload validates file transfer, not RDB engine validity. No advertised-friend/MIGRATE/MEET inference. Before raw-host failures retained. Original optimized cluster20 authorized only after this receipt; not yet counted here.

### c5b3aef optimized original cluster semantic refresh

After targeted104/104 receipt was sent, unchanged pinned original unit/cluster/cli completed **20/20 [ok], exit0**, elapsed40.40349025998148s, deadline90s/base27111. Zero original errors/exceptions/skips, no timeout/blocker/assertion changes. Artifact host-root-release-original-cluster20/run-g9f43umw/result.json and retained stdout/stderr/server state; disposable /tmp/rcli-up-i9s2ych7. Same frozen default optimized binary SHA17d2a88337d6534420b51b3d7363d43f4b691bde9dcd5850c381890ca1fc60f4 at source c5b3aef3fc25e60086d82eb8b6f924271069e128, official server SHAbabdbc9b045e8aa3d7722a4937550f2bce34edc6365e49e09b0931bee38e905b. Ledger named host-root-c5b3aef-default-release-cluster20. Semantic original-suite evidence, not universal byte compatibility or encrypted TLS coverage. No91/82/CLI13/150/stdio repeated. Advertised manager friend/MEET/MIGRATE host paths and other untested state remain unclaimed. Awaiting parent instructions.

### Advertised raw manager host MIGRATE source-first baseline

New tools/cluster-host-migrate.py, hashed read-only snapshots of first-peer repair/WireReader, redirect parser, private NSS and hosts guards. Approved plan sent before execution. Source-only artifact artifacts/cluster-host-migrate-source: **source4/4 valid + full reference-self4/4 exact**, exit0, no candidates. Summary SHA2565b541478961bbc3a37ddd6f2dfa13a929bbd554200888d0080f1ea2cd8898c49. Feature refs default/TLS each TERMdumb/xterm, plaintext private loopback only. NEW mount/net, recursive-private before two verified RO binds; retained original NSS hosts:files and original hosts+owned127 h-FF mapping, absent nscd, global files unchanged.

Observed key owned-migrate-13608 CRC16slot2; A/B/C each accepted one actual connection. Initial DBsize A1/B0/C0; B/C each two COUNT slot2 queries, A none. Actual A GETKEYS2 10 returns key, exact MIGRATE h-FF Bport empty 0 60000 KEYS key gets synthetic+OK, modeledA→B once; next GETKEYS empty. Full lowercase importing/migrating/node sequence and C STABLE, endpoint rawRESP/events/effects/initial metadata/stdout/stderr/status preserved and self-repeat equal. Output includes literalFF and one progress dot. Unknown commands/wrong lossy host fail model; two new model guard tests pass. No real engine migration, DNS, advertised MEET, TLS encryption or universal caller coverage claimed. Baseline sent to parent BEFORE candidates; current c5 frozen pins authorized next.

### Registered c5b3aef advertised-host MIGRATE all-profile receipt

Source baseline commit0a7295d was sent before any candidates. Unchanged tool debug pair artifacts/cluster-host-migrate-root-c5b3aef: source4/self4 valid/exact, candidate4/4 fulltuple exact PASS (summary SHA4d4f6ebcb0d5ef72cbf91aea01e17db30449cdb0d482e3dc35a26169f602d308). Full arrays/strict assertions inspected before authorized release pair. Release artifacts/cluster-host-migrate-root-c5b3aef-release: fresh source4/self4 valid/exact, candidate4/4 fulltuple exact PASS. All processes0, no timeout/fixture error; full endpoint rawRESP including MIGRATE raw h-FF/actual Bport/KEYS, subsequent lowercase SETSLOT/CSTABLE, stdout/stderr, key membership, connection counts and synthetic transfer effects equal. All4 frozen c5 profiles accepted8/8 candidate comparisons total, no normalization/tool/assertion changes. Debug default SHA0cae708e3d7bf117d8d9990950e7fa3683e7381b4fc0dfa7a618e3984a0e9954/TLSa5638304a356a0b0741599dbf50600e31a0eaf21d2084ff91b062156920d9097; release default17d2a88337d6534420b51b3d7363d43f4b691bde9dcd5850c381890ca1fc60f4/TLS8be609cc7a8e8c60fafab4f14d5674625caf68c2da1aa2608d08aece175d2aa4. Python40 harness +2 model guard checks pass. Plain TCP features, approved private files-only NSS+hosts mapping; modeled ACK effects only, NOT actual migration-engine or encrypted transport validation. No production edits or broad original repeats. Await next instructions.

### Linux actual-PTY key input source oracle (Windows adapter input provenance)

New tools/terminal-key-inputs.py source-only (no candidate option). Declared controls/commands before implementation: PINX DEL G CR, ING CtrlA P CtrlE CR, JUNK CtrlU PING CR each yield exact wire PING. Strict owned loopback peer permits only COMMAND DOCS (emptyMap %0) then PING/PONG; unknown/extra/out-of-order commands fail. Actual Linux stdin AND stdout same PTY, stderr separate pipe, ioctl80x24, TERMxterm/C, owned empty/reset history/rc. Initial prompt gate, edited command, actual rendered PONG gate AND following prompt gate before local exit CR. Full rawPTY/stderr/status/endpoint RESP/history/termios pre/post retained without normalization. All source/repeat roles reuse same listener port/history path.

Source baseline artifacts/terminal-key-inputs-source-gated: **3/3 source valid +3/3 fulltuple reference-self exact**, all6 processes0/emptyerr/no timeout/peererror; each wire only COMMAND DOCS and PING; termios restoredall. Summary SHA25613d882cf15c5c1b2df2ecb0d4896687a12c77345651732b25ea956e420d72c1a. Sourcebinary SHA295ffaf0bcb64dccdd61023f8b9bf7ccbc1efea269e1db61bb12c5d5f62336cb pinned666220065b7cd5073fde6d176dbd278b510c263c. Four meaningful guards cover fixed scripts, strict peer order/unknowns, rendered-PONG gate, and next-prompt readiness. The last regression was RED missingguard then GREEN. First artifact terminal-key-inputs-source retained INVALID driver evidence: delete firstsource exited by deadline after exitCR raced canonical/raw transition immediately after PONG; repeat and othercases passed. It is not source acceptance. Driver fix requires nextprompt AFTER PONG beforeexit; no edited scripts/command assertions weakened.

No candidates or Windows executed; Linux source terminal oracle only, not Windows ConPTY rendering parity. Protocol ConPTY tools untouched. Source baseline coordination attempted after full-array inspection, HERDR rejected with agent_blocked (parent pane requires interactive input); this committed report preserves receipt for parent polling. No further runs pending; await parent instructions.

### Native executable CI smoke (five cases, no CI edits)

New owned tools/platform-smoke.py + tests/test_platform_smoke.py only. API `python3 tools/platform-smoke.py --candidate PATH [--tls-feature] [--reference-self] [--artifacts NEW_DIR] [--timeout 5]`. Artifacts defaults to fresh retained temporary directory. --tls-feature selects exact pinned help digest ONLY; no TLS cases/encrypted claim. --reference-self repeats each case and compares full raw stdout/stderr/status/RESP/timeout/failure. Five cases: exact37-byte pinned version; exact help length/SHA(noTLS9038/56e588ced662c780242bf9c3dc1ca736c02f5c4adbe8a8f1053ac1579ca093ab, TLS11161/ce397024da93b78a3618fc8726b1244b0ea575dbe61fdc052a03b7a32c95b217); PING/PONG; quoted ASCII argv→binaryECHO smoke00FFCRLF; -x binary00FFstdinCRLFlast. Reply payload+LF exact, no newline normalization. Empty stderr/nativeexit0 required. Help hashes derive retained pinned reference receipts, no documentation copied into tool.

Native subprocess shellFalse, immutable retained candidate snapshot+SHA before/after each run, owned IPv4 loopback listener/strict complete RESP command and raw wire, finite child and thread/socket cleanup, no external networking/envdump. Windows statuses retain raw returncode + DWORD32, never Unix signal classification; POSIX negative status separately interpreted as signal. Six meaningful guard tests cover fragmented binary RESP lengths, invalid/truncated frames, exact binary/newline behavior, DWORD semantics, deadline ownedkill (even mockexit0 remainsFAIL), and unknown peer command retention. All6 pass LinuxPython3.12.3 AND nativeWindowsPython3.13.0; syntax/diff checks pass. No production/CI/other tool edits or dependency installation.

Reference-first receipts completed BEFORE candidate runs: artifacts/platform-smoke-reference-default and platform-smoke-reference-tls each **5/5 cases+5/5 fulltuple reference-self exact**, allstrict assertions green, pinned SHA295ffaf0.../6c136c98... . Two initial Linux candidate runs artifacts/platform-smoke-root-linux-default and -tls completed before parent BUILDREADY hold arrived, retained explicitly PRE-BUILDREADY/nonacceptance; no Windows candidate ran before ready. Initial py launcher interop error was retained/rechecked; boundedprobe artifacts/platform-smoke-windows-prerequisite/py-launcher-probe.json confirmed installedPython3.13/3.12, no install.

On explicit registered1611d75 BUILDREADY copied/hash-confirmed all3 binaries FIRST into artifacts/platform-smoke-root-1611d75-pins and sent snapshotACK before runs. Accepted results: artifacts/platform-smoke-ready-linux-default **5/5 exact PASS**, SHAec0053f721e4afb8dd38dae76e2f9f1beae11b31d06a8ee2a3d1a52af92593da; platform-smoke-ready-linux-tls **5/5 exact PASS**, SHAc93d4722656aec78365330028a9e47bfa23be141e1e2e2f4d1d5c6f630be5276. NativeWindows GNU **5/5 exact PASS**, SHAf20715b8926186aa7402710e17dcea8400b5283ea2496551e6f4fa09b1349f40: BOTH harness AND owned peer run under nativeWindowsPython3.13.0, no WSL-loopback assumption. Windows files /mnt/c/Users/lihongjie/AppData/Local/Temp/rcli-platform-smoke-dpii17j7/results; supervisor artifacts/platform-smoke-ready-windows/supervisor.json; native6unit receipts adjacent. All childstatuses0/no timeout/fixtureerror/forcedcleanup, fullassertions inspected. Combined inspected roots/runtime/hash/summary digests in platform-smoke-ready-windows/verified-full-summaries.json. Windows result summarySHA65a8ffcd301fbd372a48f70ca9fd0ef3d5a4701ab7c542f0421cd65e963eaff8. Scope five native executable cases, not overall compatibility, interactive terminal, TLS encryption, MSVC, macOS, or other platforms. Existing Windows renderer/key unknowns and held sets unchanged. No broad original runs. Await parent review/integration.

### Opt-in positive encrypted platform smoke (default five unchanged)

Approved design correction BEFORE implementation/source acceptance: pinned666220065 utils/gen-test-certs.sh makes server.crt/key CNServer-only, SANlocalhost/127.0.0.1/::1. Earlier literalSNIserver premise withdrawn. CLI uses --tls --cacert DIR/ca.crt --sni localhost, dialing127.0.0.1. API adds `--tls-assets DIR`, requires --tls-feature; withoutassets originalCASES/defaultfive unchanged even whenTLSfeature set. Explicit ca.crt/server.crt/server.key only; no certificate generation/install/key copying or key contents in metadata. External asset path+SHA recorded/checkedunchanged. Assets reused retained pinned-generator live-tls-cluster-smoke-corrected/certs: caSHA70b9898a96faa6e20a5da78943facfbeb76968943f0ff29cb3ee84946abc930c, certSHA4d906c81a0b1d5d3ce0acb34ac3c2745900b17d3291df0c092c6551d32e50aee, keySHAef02a112acdbc4482afa09dbb05f85b0f55dab74caf39a4c7aca57e439cdf1d4. No sourcecheckout mutations.

Two added cases tls-ping/tls-binary-echo use same exact PING and binaryECHO application expectations over Pythonssl ownedpeer. Actual acceptedSSLSocket version/cipher/SNI evidence stored separately; SNIlocalhost +TLS1.2/1.3 semantic guard required, not inferred from TLS-feature flag. Default peer wire unchanged; TLS decrypted commands/rawRESP checkedexactly. Contextwrap uses handshake-off first, exposes ownedwrapped socket BEFORE bounded handshake so forcedcleanup can interrupt it; no clientcertrequired. Existing ownedchild/socket/thread deadlines retained. Three new guard regressions observed RED missinghelpers then all9 testsGREEN: opt-in/default5/flagrequirement, cannotacceptplaintext/missing/wrongSNI evidence, missingassets failwithoutgenerating/binding. No network identity-negative or TLS-close assertions added.

Source-first artifact platform-smoke-tls7-reference: **7/7 +fulltuple self7/7 PASS**, all14children0/emptyerr/no timeout/cleanupfailure. Source summarySHA53110db728860c78104bf3cdf28f951219a0a93953849c51b3ae47662440ed6c, inspected+SENT and parentaccepted BEFORE candidate. Bothencryptedcases actualSNIlocalhost/TLSv1.3. Pinned TLSreference SHA6c136c98f2a1269e4a59eeb99d669d21b2d3fa5ad26efe49ae830bc4dd613d29. Then unchanged frozen registered1611 TLSbinary SHA c93d4722656aec78365330028a9e47bfa23be141e1e2e2f4d1d5c6f630be5276 reverifiedBEFORE snapshot/run. Artifact platform-smoke-tls7-root-c93 **7/7 PASS** fullarrays/allassertions, allsourceappstdout/stderr/status/decryptedwire/timeout/failure equal; bothactualTLSv1.3/SNIlocalhost. Candidate summarySHA654dd989de1c8316f28c56b4f40178713d127d1cc2f88100c5b8a3c182c2652f. No keys copied in eitherartifactroot; originalexternalkey retainedonlyinexistingassetlocation.

No WindowsTLSbinary available/tested; GNUdefault fivecase receipt is NOT transferred. No encryptedTLSrecord/cipher-choice byteparity, TLS-close/error/identitynegative/generalTLSparity claim. Source/self compares exactapplication/decryptedwire; negotiatedversion/cipher are separately retained semantics. No CI/production/other tools edits or broaderuns. Await parent review/integration.

### Read-only planned native/upstream CI review

Reviewed root dirty .github/workflows/ci.yml SHA256e491d86e5c9667df87c091b2f35ebd0fc761afa6c20414b4b840a348b44be218, check-upstream-result.py SHA69194288eb85ab2447efcf4eaded31f090391f0e77c74e62de9e95105f159859, platform-smoke.py SHA6afb1e132b4e63c683b40e8316d5329b593ed42fa7833c8a3ef44b5140e83f60 and docs/ci.md SHAee7c5e989a28a7be3bf6e4a841fa84719470043894063a43e20304f9193cf50b. Read-only review: no remoteCI/GitHub creation/publication, dependency install, fixture probe, source/CI/collector edit. Parent-owned actionlint/Python87 expectations not rerun or relabeled as hosted execution.

Two findings accepted by parent BEFORE CI commit: (1) Windows static-CRT import rejection at workflow149 misses api-ms-win-crt-* imports, allowing a dynamic CRT API-set dependency past the stated check. Parent will add that family; unexpected C++runtime DLLs remain failure despite staticclaim. (2) Uploaded native reports lack actual candidate OpenSSL/link-builder provenance; platform-smoke python_ssl describes Python's SSL library ONLY, never candidate-linked version. Reference build-manifest flags/reportedversion also omitted selected uploads. Parent will upload it explicitly and separately review a native provenance collector: explicitOpenSSLroot opensslv.h versiontext, hashes of actual static libssl/libcrypto archives, package-sourceversion/sourceURL and actual dependency inspection; builder Gitcommit/Cargo.lockSHA/rustc-vV/target/features/binarySHA/smokehashes/nativecomponents for packager. This records the actual inputs and inspection, not an inference from PythonSSLversion or OPENSSL_STATIC alone. Collector not implemented/run in this task.

Other reviewed wiring correct statically: five native platform targets xdefault/TLS (10lanes), optimized native tests/build+nativePython five default/seven positiveTLSsmokes; localhost matches pinned generator SAN. Upstream reference-first91/default and82/actualTLS, default-onlycluster20 use actual original_ok_count/error/exception/skip fields with typed zero/no-timeout/no-partial/no-blocker/assertionsunchanged gate; sourceTLScluster excluded rather than invented. All external action/source refs fullSHA, checkout persistcredentialsfalse, contentsread only, no release/pushpermissions. Upload globs explicitly JSON/rawstdout/stderr/linkage reports, exclude executable snapshots/privatekeys/sourceoverlays. GitBash arrays/binary/sysroot paths and PowerShell OpenSSL/GITHUB_ENV paths quoted; no concrete path-with-spaces bug found by inspection, no WindowsGitBashruntimeproof asserted. Mac/Windowsstatic native lanes remain unrun; parent localLinux staticeb9327 +7/20/63 evidence not transferred. No overallcompatibility/platformsupport acceptance. Report-only commit; await parent collector/CI review scope.

### Explicit build-record collector implementation (synthetic acceptance only)

New tools/collect-build-record.py + tests/test_collect_build_record.py ONLY. Approved API: required --binary --source --commit FULL40 --repository-url --target --features default|tls --license-bundle --smoke-dir --dependency-report RAW_LLVM_FILE --inspection llvm-readobj|llvm-objdump --output NEWDIR. TLS additionally requires --openssl-header --libssl --libcrypto --openssl-notice --openssl-source-url; default rejects any TLS extras. No defaults to HEAD, environment capture, candidate execution, compilation, fetching, installation, archive packaging or GitHub actions. Explicit bounded subprocesses only git --no-replace-objects and rustc-vV. Current compiler text/commit bound to license bundle; immutable Git commit regular blobs supply Cargo package/version/lock and LICENSE/NOTICE/all upstream notice objects. Dirty checkout contents do not replace explicit object data. This is a trusted-producer assertion with consistency checks, NOT independent historical build/linked-input attestation or compatibility acceptance.

Collector validates full license manifest/file checksums/registry lock package set/Rust compiler payload and exact native smoke5/default or7/TLS bindings/counts/boolean assertions/binary/features/OS+machine/upstream pin. Candidate and raw inspection rehashed before publication. Explicit public URL validation, safe regular inputs/no symlinks, source objects regular mode, NEW output/no overwrite/ancestor symlink refusal. Outputs only build-record.json (compatibility_status always not-accepted), linkage.json, producer-evidence.json, SHA256SUMS. No native libraries/binaries/keys/notices copied. Public records contain no physical roots. Raw LLVM report remains external input and exact SHA is separately in producer-evidence; physical File/objdump headings are parsed for single-binary consistency but not exported as source paths or rewritten reports. Linkage report uses EXACT integrated required closed evidence dynamic_libraries and openssl schema; its hash binds top build record. Mach-O actual inspection kind llvm-objdump maps to packager-supported objdump while producer-evidence preserves llvm-objdump. No top build-record schema additions.

Strict bounded single-binary typed ELF/COFF/Mach-O parser checks Format/Arch/64bit/executable header vs explicit target, expected dependency sections and known import fields, no unrecognized format/section fallback. COFF regular and DelayImport block names retained; redundant NeededLibraries summary cross-checked against normal imports, not duplicated or sorted into actual import order. Casefold duplicates rejected. Only named OS-family allowlists become actual-basename/version os-provided/dynamic-unbundled/nullnotice components with public OS loader documentation URLs; unknown DLLs/libs fail, no runtime file access/distribution or fabricated resolved OS version. SharedOpenSSL prefixes rejected. MSVC CRT/C++ imports include api-ms-win-crt/vcruntime/msvcp/ucrtbase/msvcr rejection. GNU msvcrt.dll may be explicitly OS-provided dynamic (no staticCRT claim transferred). Public /usr/lib/libSystem.B.dylib accepted, private home/user/temp/drive/dot paths rejected. TLS evidence reads one literal OPENSSL_VERSION_TEXT, version matches emitted named component; explicit full-text notice/source URL; exactly ssl+crypto logical .a/.lib roles and actual size/SHA; ar magic nonempty and thin archive rejection. No PythonSSL version substitution or claim selected headers/archives independently prove historical link inputs.

Unit-first: initial6 parser/helper tests RED missing collector, then GREEN; actual retained COFF format exposed previously rejected NeededLibraries summary, added focused RED then GREEN; missing immutable NOTICE initially incorrectly allowed, focused RED then required object checks GREEN. Final **20/20 focused synthetic tests PASS**, platform-smoke9/9 guard controls PASS, syntax/help/diff checks PASS. Tests cover typed formats+delay shape, malformed/multiple/foreign/missing sections, sharedSSL/CRT/unknown/private/duplicate imports, OS labels, literal header/thin/wrong archive role, credential URLs/JSON duplicates/symlinks, bounded compiler parsing, full default/TLS producer bindings, Git HEAD alias/nonexistent/missing/symlink object rejection and dirty-checkout isolation, lock/license/payload/compiler/extra files, smoke missing/false/foreign/wrong-binary/surrogate/typed-count guards, TLS explicitness and no output overwrite/file copying. All inputs synthetic except read-only format checks below; no real executable archive.

Read-only format artifact artifacts/collector-parser-review/format-summary.json: parent-provided tiny cross-linked Mach-O arm64/x86_64 actual LLVM formats parse with zero dylibs (NO macOS runtime/systemlibrarylink claim); retained1611 LinuxELF and GNUPE inspected only with installed LLVM22 --file-header --needed-libs --coff-imports, no execution. Actual GNUPE has no delayed imports; DelayImport parser currently validated by declared synthetic shape, not a real delay-load fixture. Installed LLVMhelp has no --coff-delay-imports; parent notified to use --coff-imports. Initial parser rejection retained in unit RED transcript, not product failure. Synthetic default/TLS collector outputs separately passed integrated parent packager schema/public metadata/immutable source/license/smoke/native evidence validators without archive creation; tool hashes and all validation flags retained artifacts/collector-parser-review/packager-validation-summary.json. No claim full collector/packager real-production pipeline or native macOS/MSVC execution. Parent CI/production/packager untouched; await atomic review before real build records/packages.

### Registered Windows TLS full-unit error-domain correction

Parent registered77f2c82 production close fix unchanged. Two retained native full-suite runs exposed a fixture assumption: CRT EINTR4 and then WSAEINTR10004 both classify Uncategorized under actual Rust1.96 Windows, unlike Unix EINTR. Exact Rust commit ac68faa20c58cbccd01ee7208bf3b6e93a7d7f96 library/std/src/sys/io/error/windows.rs reviewed; no production error policy changed. Unix Interrupted assertion retained; Windows regression now verifies negative SSL read preserves each raw Windows code and std classification (4,10004,10035,995), while zero remains UnexpectedEof and positive count unchanged.

Fresh actual GNU Windows native Python3.13 supervisor ran both complete test executables, serial test threads: **263 library +22 binary passed**, status0 each. Receipt artifacts/windows-tls-native-units-final/supervisor.stdout; native root rcli-native-tls-units-final-7e5j39v4. Library SHA85579ec90b374d7cf2caadff77e7347ccf5402434d8c19f4903cc7f7f9183938, binary-test SHAd75825a17dcee8b767694cd3a6c352420e7511f7bbd4561a7537f9a5e1393873. Prior native-unit baseline and incorrect10004 attempt kept as RED, not compatibility failures or silent skips. Cross compilation/fmt succeeded; independent registered encrypted pipe/platform-smoke acceptance remains separately pending.
### Actual private Linux TLS packaging rehearsal (explicit frozen4a6f8c5)

Artifacts/report ONLY; no tracked tools/Cargo/CI/production edits or remote actions. Froze parentGit **4a6f8c5d45d894b92bd911906b1166b6f9d51808** using exact gitarchive; source.tar SHA25602f205acaa036310bcb4b643cddd1e1a7e0e05083f9c565ecc85d25bd7a3277b, git get-tar-commit-id confirms sameobject. Owned source /tmp/rcli-private-tls-package-pxbfylg6/source, own target sibling, private receipts artifacts/private-linux-tls-4a6f8c5-rehearsal. Build/sourceACK livehandle43042 sent in commentary and attempted HERDR; pane rejected agent_blocked requiringinteractiveinput, so no silent claim of parentmessage delivery. Build `cargo +1.96.0 build --release --locked --offline --features tls --target x86_64-unknown-linux-gnu --target-dir /tmp/rcli-private-tls-package-pxbfylg6/target` with explicit OPENSSL_STATIC1, OPENSSL_LIB_DIR/usr/lib/x86_64-linux-gnu, OPENSSL_INCLUDE_DIR/usr/include. Buildexit0/21.008452s; all140 archived regular sourcefiles remain byte-identical afterbuild. No implicitHEAD/historicalbuild inference. Actual binary SHA256**14c063917e67867f88fb41e35e89301554df083d571336b0226f00cf9627a526**, independently new scope, NOT oldstaticeb93 acceptance transfer.

Compiler actualRust1.96.0 ac68faa20c58cbccd01ee7208bf3b6e93a7d7f96/LLVM22.1.2, explicit1.96sysroot/rustc for ROOTpackage-licenses. Frozen lockSHA651cd936114eb94443b0e4bebb08990d7d29a8e3c28b5845560b88b2afa8be1a. Actual LLVM --file-header --needed-libs --coff-imports records only ld-linux-x86-64.so.2/libc.so.6/libgcc_s.so.1/libm.so.6, no sharedSSL/crypto. Owned openssl-sys output explicitly static=ssl/static=crypto/search=/usr/lib/x86_64-linux-gnu, hash2d9bfa9263b77f48666fac6e844b37f34a025bcb1913489eff6948421c550816. Installed libssl-dev3.0.13-0ubuntu3.18; explicit provider URL https://launchpad.net/ubuntu/+source/openssl/3.0.13-0ubuntu3.18. HeaderSHA724c362124239abc4b77decaf5d5f70af61476ea0fa84b1cb7a97c15957c1415, libssl.a1241282bytes SHA8c64c9a98224daf8b5f0b58285adb8276e8037bdc5daa198b8e015fb54db6c40, libcrypto.a10024038bytes SHA178b8b933933f7ed25e1ca65d3719ac25ea0f2062144b2e5fdf7e47a6ba6caa8. Original archives/header rechecked unchanged. Dependency inspection is actualbinary metadata; selected compile/link inputs and immutable source are recorded producer evidence, not independent attestation.

Composed ONE OpenSSLnotice from verbatim /usr/share/doc/libssl-dev/copyright (OSsymlink resolveslibssl3t64) and referenced full /usr/share/common-licenses/Apache-2.0, Artistic, GPL-1. Only labeledseparators added, sourcebytes/SHA/path provenance private notice-source-hashes.json. No license-option selection/grant invention. Notice33142bytes SHA98e963d85969ebdc992e2c651d9ff0c5cc5c00a7057040dc1ef42a12397e8bc9. ROOTpackage-licenses freshoffline bundle **29packages/63files** succeeds using frozenlock+explicit1.96Rustsysroot. ROOTplatform-smoke7 freshly builtbinary **7/7 fullstrict PASS** with existing pinned-generator assets source53110 scope; bothTLS actualSNIlocalhost/versionevidence. ROOTcollect-build-record used --source parentGit --commit explicit4a6f8c5, planned URL https://github.com/lihongjie0209/redis-cli-rs as identifier ONLY, not a public repository/sourceoffer claim. Collector0, recordstatusnot-accepted, buildrecordSHA6502fa8a0c4549124776630de818f48b71ccd0e11dda5884d66b262c93d370e2, linkageSHA c30315903b561a2b0dae88e9aaf5655c1499f64df8f860846897d79aaf495966. ROOTtool hashes pinned beforebuild/recheckedunchanged throughrehearsal; no source/helper changes to make actual inputs pass.

ROOTpackage-executable tar.gz succeeds0, **privatearchive SHA3247b508d399db834c117ae5881631acb7997082ad92080671757362d87faf8a**, 84members/rootredis-cli-rs-0.1.0-x86_64-unknown-linux-gnu-tls. Explicit --release attempt correctly **exit1**, exactreason separatelyacceptedcompatibility_statusrequired; must-not-release.tar.gz remainsABSENT. This is the expectednegative gate, not a bypass/fix. Independent readback all84 memberbytes/hashes/modes/uid/gid/mtime, exactselectedsourceGit/notices/license/rawbinary/provenancepayloads/manifest/checksums PASS. ExtractedONLYowned /tmp/rcli-private-tls-package-pxbfylg6/extract afterregular-path validation; all extractedbytes/modes unchanged. Extractedbinarysame14cSHA, ROOTsmoke from emptyclean-cwd **7/7 fullstrict PASS**, emptycwd remainsclean. No cert/key payloads inarchive; approvedassets/privatearchive/source/temp/cache retained, no deletion/upload/publication/tag/release.

Full inspected receipt verified-rehearsal-summary.json SHA25660915a9812d61f157a97ff11f485a0473de392a7d77dd4b914e1ce76a5d71ee2. Allphases0 exceptexpectedrelease1, no unexpected schema/integrityRED or timeout; completecommands/status/rawlogs/proofs retainedprivate. Realpipeline exercises selected LinuxstaticTLS packaging/smokes only, no universalparity/new original91/82/20/Windows/macOS/MSVC acceptance. Planned repository remainsuncreated/unverified by this task; no publicsourceoffer assertion. Report-only commit, await parent review.

### Independent registered-root Windows GNU encrypted-pipe acceptance

Approved scope ONLY unchanged native encryptedpipe1/plainpipe2/TLSplatformsmoke7, no production/tool/CI changes/new probes/broad reruns. Root advanced during preflight fromc98 to **416ce947fc467c30e1b94df2ca3caecf5b937e6f** (report/notice tooling only); first sourceguard stopped BEFOREbuild/candidate. Verified77f2c82 production ancestry and froze exactcurrentcommit gitarchiveSHA857aae3e7cac0f29f34b6cd3f93f51649c35e5cf771b17cc9f95c6e9cab1a7a8. Ownedsource /tmp/rcli-root-windows-tls-tcqwvvyu/source and own target sibling; all141 source regularfiles remain unchanged. First explicit +1.96.0 buildfailed101/E0463(no GNUtargetstd installed), logs/result retained as ENVIRONMENT RED, no candidate. Reported promptly; parent approved installedstable retry, no install. Actualstable Rust1.96.0/ac68faa20c58cbccd01ee7208bf3b6e93a7d7f96/LLVM22.1.2, sysroot/root/.rustup/toolchains/stable-x86_64-unknown-linux-gnu with installedGNUstd. Offline locked debugTLS crossbuild targetx86_64-pc-windows-gnu succeeded0/27.318606626s. No parent build interference.

External approved MinGWOpenSSL3.5.10 prefix /tmp/rcli-openssl-mingw-3.5.10/prefix, explicit INCLUDE_DIR=prefix/include LIB_DIR=prefix/lib64 STATIC1 LIBSssl:crypto:ws2_32:gdi32:crypt32:user32:advapi32. HeaderSHA65f9132bde42e74bb029fa7999dfdba7b0404350dfb0f1a82ea2c8dc60310d04/libsslSHA7228c54d92d7be082894b627300fa410513b901d5d92695cc4a64562ecdea0cf/libcryptoSHAd27e55d84468d2a2afcdd9b9645f9b917b83f72726c51de9857bd712b4ea89ec, unchangedafterruns. Prefix provider build provenance inherited as explicitly approved, no freshOpenSSL build/universalized version claim. ActualPEinspection no sharedSSL/crypto imports; GNUmsvcrt.dll OS dependency retained, NOTMSVCstaticCRT evidence. Froze executable FIRST **SHAf9145c0afb63a5cd8f0705bdcf3b1ef595890a80c5e67381145d5df1d0444bca** into artifacts/windows-tls-pipe-root-416ce94-independent/candidate.exe and againWindowsnative root; all tool child snapshots hash-identical.

NativeWindowsPython3.13.0 harness AND ownedpeers ran unchanged toolcopies (runpy main entry under SAME nativePythonprocess, not Windowsclient/WSLpeer inference) in C:/Users/lihongjie/AppData/Local/Temp/rcli-windows-root-tls-1g328aka. Tools exactapprovedSHAplainc03e037582394856f8f7600c96c5bd071f70c9a47156f3195bfa93bacbbe21b4/encryptedc085fcc965341fa8b00205e2af041e9029e5dc72d55ff4e3a6e7938a00de8787/smoke6afb1e132b4e63c683b40e8316d5329b593ed42fa7833c8a3ef44b5140e83f60. Accepted source receipts verifiedBEFOREcandidate: plain d4567dbbf8db38d1f0b7de152d73120f9ac693b5bd5eeb5bb2b1fc4499c32b88, encrypted d24d880f0e39335962a6095eadb00af2f561af9fe55b5baa3cae857797adab4d, TLSsmoke53110db728860c78104bf3cdf28f951219a0a93953849c51b3ae47662440ed6c. Existing pinned-generator assets/SNIlocalhost unchanged, no newcert/key copy. All3 nativeharness statuses0, no timeout/error/forcedcleanup.

Fullstrict summaries independently inspected, no tail-onlypass inference:
- encrypted **1/1 PASS**, all13 actualassertions true, exactsourceappstdout/stderr/status +knownfullPING/ECHO20 framing/response, actualTLS/SNI/delaysemantic/worker health. Peer **raw-eof-no-notify**, neither reset nor TLSclose_notify; DWORD0/posix_signalnull. Native encrypted/summary.json SHA8dbc0f3f0e08aa7549ada159baaa7d7134037d27e853a9102233c96a63291aad.
- plain **2/2 PASS**, allassertions/deterministic_source_equal true, **client-eof BOTH**. BufferedEOF CLIstatus1/exactERRownedLF, delayedmarkerstatus0/emptyerr and sourceexactsummary. Raw20marker retained/independentlysemantic, not asserted equal acrosssource/native processes. Native plain/summary.json SHAc97370da8909f65d92349071697ee78e9d735528faa27f0c0ef5088c6b49dc16.
- positiveTLS platformsmoke **7/7 PASS**, allassertions and appstdout/stderr/knownwire match source; native statusesDWORD0/signalsnull, no timeout/spawn/peererrors. Encrypted cases actualTLS/SNIlocalhost/unchangedassets. Native smoke/summary.json SHA3379c3d042dd53404f88c58a80537ecde184f886201ec882c40863bc366672f1.

Rawnativecommands/streams/peerrecords/runtime/ownedPID and supervisors retained; aggregate artifacts/windows-tls-pipe-root-416ce94-independent/verified-native-summary.json SHAd8be507ebe178badf350e2af3095ff1bcc590f84d1ed66cae8dad11d0c04ef71. Verified priorencrypted a293 strict0/1 summary2e5debee72fad7b340fbd293ec64adb622bd53cbc0c591ef01525860e1a62901 and oldplainstrict0/2 summary87fa885331524397271923a527ecc935936b7203a72d9f21ad06927eb8f2982f still byte-identical at originalWindowsroots, not overwritten/reclassified. Earlier named-toolchain environmentRED retained; private preflightnotes distinguish sourceguard/verification-reader bookkeeping from product failures. No assertions weakened or tools changed. Accepts only this registered GNU/OpenSSL3.5.10 encryptedpipe and unchanged controls; randommarkers/TLSrecords/cipher/timing separate semantics, no generalTLSclose/error/othermode/MSVC/nativeCWindows parity claim. No remote actions/install/upload/delete. Report-only commit; wait for parent.

### Registered Windows CRT stdio independent acceptance

Parent froze exactGit a6fe938e80c91ba691ccb5e2a914a3dc1ad57ce4 (including the Windows FILE adapter), built both features from its Gitarchive in owned /tmp/rcli-windows-stdio-root-h4ynagcc/source with installed stable Rust1.96/ac68 and unchanged verified OpenSSL3.5.10 prefix. Uncommitted parent CI preparation was excluded by the archive. Build commands/results/sourcearchiveSHA and FIRST binary snapshots retained artifacts/windows-stdio-root-pins/manifest.json. Actual GNU defaultfb5c33bcaaffe237b852e34c8abd40b40ab63d99748fd90a61ca89963c1961e5 and TLSf4d49a662c8595a5b2d6cc09901678ecd17baa31091e19e922b62c81dd93ed44 remain immutable.

Native WindowsPython3.13 supervisor and peers: complete default260library+22binary and TLS264library+22binary tests PASS; strict held-PUSH gate1 per feature PASS all13checks (heldempty/exactfinalLF); positive default5/TLS7 PASS; unchanged plainpipe2 and encryptedpipe1 PASS all source/app/knownwire/close fields. SourceCrt4da/sourceplain d456/encrypted d24 and tools remained unchanged. All11 supervisor phases0. Raw markers/cipher/timing separately semantic, not normalized. Fresh original ConPTY staged-PING control PASS: native console verified, actual COMMAND DOCS thenPING requests, prompt/input/PONG-before-exit, status0, child program modes matchbefore beforehelper restoration, parent modes unchanged, all owned handles/readers/job cleaned. No exact Linux rendering claim.

Full case summaries/readback assertions independently inspected. artifacts/windows-stdio-root-pins/verified-summary.json SHA27fef4a361ff75e937daed81c45e19cd6f91bb43f8a76fd668416d9bc28f6d3c; native root rcli-stdio-root-native-qga51267. Every referenced rawsummary digest recorded. Earlier a293 early-PUSHstrictRED and CRTtextCRLF oracle remain distinct retained evidence; normalGNU exitflush observed. StaticMSVCExitProcess flushing, macOSFILE fallback and general Windowsstdio/assertion behavior remain unaccepted. No source/expectation changes to make checks pass, no remote/publication/deletion.
### Pinned executable-package verifier and safe extraction (synthetic only)

New owned tools/verify-executable-package.py + tests/test_verify_executable_package.py ONLY. API `python3 tools/verify-executable-package.py --archive PATH --archive-sha256 SHA64 --format tar.gz|zip --output NEWDIR`. Reads ONLY explicitly supplied regular archive, compares exact SHA FIRST before parsing; no execution/network/install/archive discovery or external cleanup. Supports the existing schema1 packager's fixed USTAR/gzip9 and storedZIP metadata, not a permissive general-purpose archive extractor. Full regular-only/unique/casefold namespace, portable logicalpaths/single declared+derivedroot, no absolute/drive/dot/device/trailing-dot-space paths, no symlink/hardlink/directories/file-parent collision. USTAR canonicalheaders/zero uid/gid/mtime/uname/gname/padding/endmarkers, gzip fixedheader/singlemember/no trailingbytes; ZIP CRC/regularattrs/epoch/store and exactcanonical local+central container reject prefix/trailer/comments/hidden metadata. Actual opaque payload bytes retained unchanged; no text/newline normalization.

Before creating ANYoutput verifies exact root MANIFEST files set/digests/literal sizes/modes/schema/root/version/target/feature/status/policies, exact SHA256SUMS; source/root/binary/buildrecord/linkage/smoke internalbindings. Parent explicitly approved strict embeddedpins: buildrecord/linkage must hash to recordedpins and canonical embedded JSON; noncanonical-input archives cannot recover overwritten originals and are rejected. Input owner independently fixed producercanonicalgate9eccdc3; no packager/collector/CI edits here. Nested dependencylicense manifest/hash/lock/compiler/cratenotice refs/fullfile sets and nested checksumset checked; required source/upstream/native notice namespaces exact, no arbitrary extra files. Linkage required nativeevidence/OpenSSL version/roles/sizes/hash syntax/static-dynamic contradictions and native notice payloadhashes checked; original projected native smoke5/default or7/TLS strictboolean/case/target/binary/upstream bindings validated. This is archive integrity/internal-consistency verification, NOT independent source/crate/build/notice-license attestation or compatibility acceptance. Producer compatibility_status always preserved verbatim, never promoted; machine result explicitly verification_kind=integrity-and-consistency-not-attestation.

After ALL validation create NEWoutput only, refuseexisting/symlink/reparse ancestors, write verified regular payloads exclusively (NOextractall). POSIX descriptor-anchored nofollow directory traversal/exclusivefiles, fchmod and sameFD byte/mode reread; Windows path/reparse checks/exclusivewrites and byte reread with nativechmod semantics, no falsePOSIXexecutebit claim. Caller owns outputparent; not a hostile concurrent Windows host/ACL sandbox. I/O failure may retain own partialnewoutput, never deletes/replaces externalpaths. Return logicalarchive_root/output-relative binary_relpath plus archive/manifest/buildrecord/binary digests, membercount and unchangedstatus; no physicalprivate paths. Implementation holds pinned archive/payloads in memory, no unbounded filesystem scan or silent unsupported-format skip.

Unit-first **22 tests initially RED missing helper**, then **22/22 focused PASS**. Success bothformats exactpayloadbytes+POSIXmodes, TLSnotice/evidence and producerstatuspreservation; independent malformed paths/links/dirs/duplicate/casefold/file-parent/multipleroot/gzip-tar-ZIPmetadata/trailing/payload/checksum/manifest/pin/root/status/binary/nestedlicense/linkage/smoke/JSON/schema/overwrite/ancestor cases with matching archiveSHA and where needed rehashedoutermanifest/checksums, not just mirrors of writer. Reuses existing packager fixture SETUP by modulecomposition, doesNOTinherit/discoveritsfullsuite. Integrated default siblingtestfixture; localassignedworktree uses explicit read-only `RCLI_PACKAGER_FIXTURE=/root/code/redis-cli-rs/tests/test_package_executable.py`, no hardcoded defaultparentpath, no missing-fixture skip. Final assignedworktree **fullPython97/97 PASS** with same override (not a claim integratedparentfullsuite count). Syntax/help/diff checks PASS. Rootfixture/provider script read-only; no real production executable archive creation or execution in tests.

Per finalscope instruction STOPPEDcorpusgrowth and DIDNOT read/verify/extract the existing private84member rehearsalarchive in this task. Parent will independently review/integrate then authorize/run verifier against its pin/freshownedoutput/extracted7. No production/CI/packager/collector edits, no remote actions/upload/release or cleanup. Report+twofile atomiccommit, wait for parent.

### Read-only public first-main Linux CI artifact acceptance

Explicit approved repo lihongjie0209/redis-cli-rs/run48983229317, actual run/artifact head **f476ef42c96b4a59116c1ba5b4c95e5030cefd7d**. GitHub connector metadata FIRST (jobs/artifacts), then connector materialized downloads successfully (no ghfallback). NEWowned artifacts/ci-run-48983229317-independent. Exactallowlist TEN existing names: four executable-ci-{x86_64,aarch64}-unknown-linux-gnu-{default,tls}, four matching native-smoke reports required to inspect original rawcase evidence, upstream-default/upstream-tls. No Windows/macOS/unrelatedrun artifacts, credentials/certs/keys/sourceoverlays downloaded. All10 outerZIP bytes/size/SHA match GitHub API artifact digests; metadata.json/verified-downloads.json retainIDs/digests/sourcehead. Outer members explicitly path/type/allowlist checked and regular-file materialized; no extractall. No remoteCI action/write/upload/release/tag, builds, downloadedbinary execution or cleanup. GitHub metadata confirms fourLinuxnative+twoUpstream+qualitysuccess; doesNOTmakeglobalCIgreen (otherplatformfailures outside this accepted scope).

Four inner tar.gz sidecarpins verified, trusted local strictverifier hash-matches runsource tool and passesfullreadback/freshownedextraction for each, **no binary executed, including ARM**. Localverification JSON matches uploadedCIverification exactly; sourceURLactual https://github.com/lihongjie0209/redis-cli-rs, builder/sourcecommitf476, target/feature/ELFmachine/runtime consistent, compatibility_statusnot-accepted unchanged. Uploadedproducerrecord/linkage/evidence checksums match embeddedpayloads and originalsmokehashes/rawLLVMreport; all14 declaredsourceobjecthashes perrecord independently match localGit publicf476objects (not today'sHEAD). Allcompiler records Rust1.96.0/ac68faa20c58cbccd01ee7208bf3b6e93a7d7f96 LLVM22.1.2 with matchingnativehost. Allfour licensebundles29packages/63files and fullsource/native/dependency/Rustnotice checksums/modes verified.

| Linux target/feature | BinarySHA256 | InnerarchiveSHA256 | Members |
| --- | --- | --- | --- |
| x86_64 default | e83324d455d6c0b3507d692a126eeebb7511cc54205f8597d89ec5c613bfbcb6 | 00f5243a63147f65c96095b2e8574985598be0832386957068f0daeb6f81299d | 83 |
| x86_64 tls | 1bf471a7b7937bead3003487716f1f2769b78db1161f78f9b7f69246bb5dfe2d | 6bb046218284d7394e3d39d3449afdc78f94e51274fea812e3f4a5301d2cf8cb | 84 |
| aarch64 default | 227b10b70f3b58ad23ffbfeb7085ba36b6a86828f4bca0620d303bac3b68d7d8 | 2e025b8f670a23c1f0a66a0eb79b3d6ab17f1194d246f357099ca06c2569070f | 83 |
| aarch64 tls | dc44be806d7486a5070150f918a325f961e606ac29ccb471fd821cb418cb1b2f | 9a641e2b547838d4fc543afcbd1d38e053d154aef6d16fdfe904ce734be2e1d3 | 84 |

Originalhosted smoke: eachdefault5/5/eachtls7/7, **24cases allfullassertions**, independently recomputed exactversion/helpdigest/PING/binaryECHO/stdinbytes + fullknownRESP framing and crosscheckedrawstdout/stderr files againstcaseJSON/digests; no normalization. NativeTLS actualSNIlocalhost/TLSversionevidence checked. Extractedhosted smoke: matchingcandidateSHA/nativepath and each5/7 summarycomplete/allassertionstrue, **24summarycases**; projected originalsmoke provenance exactlybound to sourceoriginalmanifest/summary hashes. These are hostedexecutions inspected as evidence; this task executesNONE locally. Nativeprovider x64Ubuntu22 staticOpenSSL3.0.2 (3.0.2-0ubuntu1.31), ARMUbuntu24 staticOpenSSL3.0.13 (3.0.13-0ubuntu3.18), distinctsourceURLs preserved. All4 selected provider inputroles ownership/sourceversion/hash/size records crossmatchactualheader/ssl+crypto evidence and copyright; each4 verbatimnoticeparts reconstructed by labeledlength+SHA fromembeddednotice (no grantselection). No sharedSSL imports inrawLLVM/record; OSprovidedlibraries remain dynamic, no fullystatic-runtime or providercrossparity claim. PythonSSLversion is NOTcandidateproviderproof.

Explicit upstream artifacts contain **six complete originalruns**: defaultreference91/candidate91, defaultclusterreference20/candidate20, TLSreference82/candidate82. Everytrustedstrictgate PASS; rawstdout marker counts independently match original_ok_count; original_error_count/exception_count/skip_count all0, status0/timed_outfalse, blockers[], only[], partial_selectionfalse, assertions_modifiedfalse. Officialreferencebuildmanifest source666220065b7cd5073fde6d176dbd278b510c263c/reportedgit66622006/dirty0 and BUILD_TLSno/yes asappropriate; officialserverSHA consistent betweenreference/candidate perfeature. TLS82 actual --tls/TclTLSversion recorded; no TLScluster20 invented. Native staticpackages and upstreamjobbuilds have separatebinary/build/transport scopes, not assumedsameartifact or OpenSSLprovider. Run/artifactmetadatahead f476 and pinnedworkflowbind candidatebuildcheckout; Redis result.source_commit is the upstreamsourcepin, NOTtheRustprojectcommit.

Concrete retained-evidence limits (not silently filled): (1) extractedsmoke upload includesmanifest/summary but NOTpercase rawstdout/stderr/wire JSON; cannotindependentlyrecompute those24 extractedrawtuples. (2) no standalone clean-CWD receipt uploaded; pinnedf476workflow explicitlyassertsemptytemporarycwd aftersmoke and that jobstep succeeded, but directorycontents cannotbe independentlyinspected afterthefact. (3) upstreamresult.json has no separatecandidateRustGitHEAD field; run/artifacthead metadata and pinned source/build workflow providef476 association. No normalization or sourceversioninvention to fill these fields. Overallclaim limitedto reviewedLinuxartifactintegrity/producerevidence and finite hostedtests; no fullparity/globalCIgreen/formal0.1release/otherplatformacceptance. Producerclaims remainconsistency-checked, notindependenthistoricalattestation.

Fullreceipt verified-readonly-summary.json SHA256**8dd097c7dc89389665a3e70e24bccc5bf1db8896ea203539b783adad4c4c1ae6**, plus linux-executable-review.json/upstream-review.json/source-object-review.json and exactmetadata/download/memberinventories retained inNEWownedroot. Rootplatformsmoke/collector/verifier/strictgate toolhashes independentlymatchf476Gitobjects. Report-onlycommit; no source/CI/tool edits, pushes/remoteactions or cleanup; wait forparent review before broaderclaims.

### POSIX native stdio gate preparation only (no runtime acceptance)

Approved newtools ONLY tools/posix-stdio-oracle.c (16lines), tools/posix-stdio-regressions.py and tests/test_posix_stdio_regressions.py +report. Existing Windowsstdio/helper files unchanged; no CI/production/adapter/build/push edits. DIDNOTcompileC, runoracle/realCLI/nativeprobe, fetchSDK, startrealserver or implementDarwinFILEfallback. Parent owns actualsource validation/runtimeCI wiring afterreview. This preparation is NOTMacorLinuxstdio/runtime acceptance and NOTanofficialMacredis-clireference.

C helper standardPOSIX stdio only: fwrite literal noticeLFpayloadLF (15bytes), fputs READYLF tostderr+fflushstderr, blockingrawread(stdin,1), normalreturn0 triggersCflush. No stdoutfflush/setvbuf/FILEinput/file/network/assert/signal/fault/privateSDK. PythonAPI required --oracle PATH --oracle-sha256 SHA --candidate PATH --candidate-sha256 SHA --artifacts NEWDIR, nativeLinux/Darwin only. BOTHinputs hash-check/copied/frozen BEFORE any child. StandaloneC source+repeat FIRST, sourceeachrequiresREADY/heldEMPTYwhilealivefor>=300ms semanticwindow, exactfinal15bytes/exactstderrmarker/status0/no timeout/error/allreadersstopped. Exactsource-self tuple independentofmeasuredtimestamps; identicalunhealthy results never accepted. Writes source-validation.json BEFORE candidate. Invalidsource/selfblocks candidate andreturnsfailure; no healthy-equalcrash policy.

Afterhealthy source/self only ONE declaredraw/show-pushes-yes PING case onownedIPv4loopback. Exact complete14-byte PING, validRESP PUSH notice/payload, inbandPONGhelduntilafter300ms observation; then expected final noticeLFpayloadLFPONGLF20bytes/status0/emptystderr. Fullrawcommand/trailingbytes/response/event/peer/reader cleanup checks, exactbytesno normalization. Observation means held-output semanticvisibility, not exactbyte-timing or proof of internalcallbackcompletiontime. Sourcebasis pinned666220065 cliPushHandlerfwrite/nofflush andcliReadReplyflush, independentnativeCstdio layer notdelegationtoofficialCLI. NativePOSIXnegative returncodes honestlyrecorded asposix_signal, no WindowsDWORD reinterpretation. Ownedprocess/readers/socket/thread boundeddeadlines; unexpectedsource/peer/spawn errors preservedasfailure, no extra CLI/errorfaultcases.

Unit-first eight guards initiallyRED missinghelper then **8/8PASS**: fixed15/14/20-byte constants andPOSIXstatus; memoryreader rawNUL/FF/CRLF+completion; sourcehealthycriteria/invalidmodels; held/final/fullwire/peer cleanupmodels; fragmentedPING+unexpected/incomplete virtualrequests; hashmismatch beforeprocess/snapshot; identicalinvalidsourceblockscandidate; mockedsource/source-repeat/candidate causalordering. Newtests usememorymodels/mocks/tempfiles, no Ccompiler/oracle/realCLI invocation or realpeer. Final assignedworktree **fullPython105/105PASS**, syntax/diffchecksPASS (existingpackagerfixture override read-only, countnottransferredtointegratedparent). No corpusgrowth beyond8guards. Tools are ready for parentcompile/source-first nativeproof; no actualcandidate/runtime receipts claimed. Atomicthreefiles+report commit; wait for parent.

### Independent fixed manual POSIX native proof acceptance — run48991484536

Read-only source review BEFORE artifacts: diagnostic head **a46691b37ba73b04bf1f1ae9b8961a1f4172235d**, production base **537c97e12829ac60e957c2558c54c5eb0e800020**, branch probe-posix-stdio-fixed. Head differs from base ONLY in diagnostic ci.yml. Reviewed base public Darwin __stdoutp/__stderrp FILE selection and libc fwrite/fflush cfg slice. Relative to earlier8a production there are also separately recorded Windowsmain/report/release changes; this is NOT falsely described as a one-file total production diff. Exact C oracle and Python gate Git blobs match earlier8a and fixedhead: sourceSHA **c569543f827ae3e8d533cacd8e2dce1dd219f60529a3d35361f678ae5b39d640**, toolSHA **378bd74fdde77058d538ea06f49a55dd112d8669327c2fc58cef0ba53e25b8e0**; Cargo.lock651cd936 unchanged. No source/tool/expectation edits or builds/probes/CI actions performed.

Waited until ALL3 jobs terminal before artifact audit: Linux150686839046, ARM150686838705, Intel150686839042 each SUCCESS including source gate/strict review/upload. Connected GitHub API metadata+decoded logs reviewed, actual gate JSON alltrue in each native job; latest artifact metadata binds exact run/head/ref. Downloaded ONLY three named small POSIX reportZIPs through connected artifact tool into NEW /tmp/rcli-posix-fixed-audit-48991484536. Verified advertised exact bytes/size/SHA256 FIRST, then listed all29 regular unique safe members each. Extracted only18 explicit JSON/raw observation payloads per platform; C/Python source payloads, compiler/build text and logs only inspected in archive memory or API, no binaries present/downloaded/executed. No extractall or source payload materialization. Retained metadata, exactmember inventories, reports, review.py/readbackreceipts; no unrelated artifact/run scans.

| Native default release lane | Artifact / size | GitHub ZIP SHA256 | Full summary SHA256 |
| --- | --- | --- | --- |
| Linux x64 | 16624226265 / 15289 | 6ae4e69d90f8f1de034ae9ae27750e9f8e16e508e57925f1ebfe56df0cd884f6 | b45232320f92ed2d1cdf12af62b5e97c92912305f558e3990ff5fefaf457bbfd |
| macOS ARM | 16623653294 / 15246 | fca338673446f488b6e8874819840eb1d9dfcd95028cf7d2b43ee615b003015b | 6ec4a3b3100c1c324cc820764c9d97c303972df782a0453d1244c9e608533c4e |
| macOS Intel | 16624108094 / 15264 | 04163c58e9a4e692eac13ef3eccdb822b9509fa83a8a17d05779477fcc0e64e7 | 01e4995fcc01925283da23b854535b90c4aeea6d460a1f069e91d86b4a4e5005 |

**Each full platform summary sent parent separately BEFORE this aggregate.** Each native source+repeat all12/12 typed assertions true, candidate all20/20 true; all raw per-role reports equal summary rows and stdout/stderr bytes. Persisted source-validation proves source_valid/selfequal=true with candidate_executed=false/candidate=null and identical source rows BEFORE candidate; all_passed=false there is the pre-candidate state, not unhealthy source. Verified monotonic source READY/held/release events, source-repeat after first, candidate PUSH after both source observations, PONG after held gate. Every role status0/noPOSIXsignal/no timeout/failure/readerror, allreaderstopped/alivebefore/duringhold true. Source heldEMPTY, exact final15bytes noticeLFpayloadLF, stderrREADYLF; candidate heldEMPTY, exact final20bytes noticeLFpayloadLFPONGLF/emptyerr. Complete exact14byte PING wire/no trailing, valid PUSH bytes, held inband, release/PONG bytes, worker stopped/no forced cleanup/no peererrors. No stream normalization or timing-value equality asserted.

| Lane | CLI SHA256 | C oracle SHA256 | Held ns source / repeat / candidate |
| --- | --- | --- | --- |
| Linux | 1d610cb8b880fb011d44d2d862437391c8bd786fa67cb9581a828a920897f7b8 | a5eb6c3d3912cacb00084299f72fe50868649fc8637711605a8a5e2c063ab6d8 | 304221883 / 304270110 / 304337250 |
| ARM | 913dd53894a1688d5d47054356edab39e622f7a3855e2cee988adf9605498c5a | 5530381c1c807a13d8ee2dd505cbcf5c65a6936996acc9825eb8deb59e53aa5b | 302974833 / 301524459 / 313322750 |
| Intel | 41d3d41f204e433937f73908a5319bbed4603eb13d1f235d6ebc011efeac53c4 | d2ea3485879c2ad1b946cc840c7fc1d79e6bd52183d2aaebe3abab7841bdbd70 | 304758395 / 304028628 / 303543020 |

Source-validation SHA256 Linux488488935214206fcffc30c9b3dc245ed09eedc0d910fdc2b905858993ab3bff, ARM25019ee58289313a01d11e2ad265478a6a2c5058e9becfdc98ce54a81e0b13d5, Intel07a8eed24c19d1fb500c9116bcb6b269cb7107a2d7b845dc5dfdda17c8e0114f. Runtime native Linuxx86_64/Python3.13.18, Darwinarm64+Darwinx86_64/Python3.13.17. Source/compiler identity+cc/rustc text hashes checked, rustc1.96.0/host matches exacttarget, defaultfeatures=[], source/ref/clean checkout metadata correct. Exact cargo lockedrelease/nativetarget and standardcc commands status0/no timeout; oracle/CLI pins match harness manifests; C/tool source hashes match Git objects. Strictreview every boolean true/gateexit0. No downloaded executable hash independently recomputed because compiled binaries intentionally excluded; matching reported pin consistency is accurately scoped producer evidence, not binary attestation.

Prior immutable ARM **8a5dc2140ae38b495943f755ec8ccfeed13d5190719286a21c1b89090360b62e** and Intel **c82424214adcb562c97cc16ce265a3213acedaf4c8bcd7143a789df86731a0b2** summaries rehashed/read-only: both source valid; only candidate held_stdout_empty false, priorheld15bytes visible whilealive. Original receipts untouched. Current heldEMPTY resolves that measured defined visibility failure on both Mac arches; Linux control remains healthy. Different oracle binary hashes across Mac runs are retained honestly, no compiler-binary identity assertion from unchanged C source.

Aggregate finite acceptance: **six healthy C source observations + three valid CLI callback observations**, allstrict assertions passed on the three native remote DEFAULT release targets. Held-window visibility is semantic, NOT byte-timing parity; C calibration is stdio-layer oracle, NOT official Mac C redis-cli, TLS, advanced terminal/error/fault paths, full compatibility or global/main CI green. Replacement diagnostic workflow remains off main. Report-only commit on existing clean probe branch; no merge/push/dispatch/source/tool edits, local builds/native probes or additional cases. Wait for parent review.

### CI4 overall finite receipt — native main run48991478456 / source537c97e

Waited for ENTIRE run terminal before aggregate: GitHub jobs metadata confirms **13/13 completed SUCCESS**, exact main head **537c97e12829ac60e957c2558c54c5eb0e800020**. Reviewed eleven non-MSVC job decoded logs/sourcecheckout/toolchain/test results; both MSVC job statuses are API facts ONLY, their artifact acceptance explicitly belongs to protocol and was NOT duplicated. No cancel/rerun/dispatch/push/CI/source/tool changes, builds/test executions or executable downloads. Report-only task; no new cases or broad reruns. Prior package workflow unchanged; four executable-ci artifacts NOT downloaded/reverified here, no prior artifact identity or full-parity acceptance transferred.

Remaining IntelMacTLS150686903420 first spent its active time in Homebrew prerequisite; this was NOT a product failure. Actual logs: preinstalled3.6.3 replaced with Homebrew3.5.10, completed /usr/local/Cellar/openssl@3/3.5.10 build in7minutes, then release tests/build/Clippy/smoke passed. **Intel actual fullsummary sent parent BEFORE aggregate**: native Darwinx86_64/Python3.13.17, 7/7 strict cases. Version/help5assertions each; plainPING/binaryECHO/stdin8each; encryptedPING/binaryECHO10each, ALLTRUE. Exactrawstreams/status0/no signals/timeouts/failures, known/decryptedRESP, singleownedconnection/peerthreadstopped; both TLSv1.3/SNIlocalhost. CandidateSHA1f7519f10d13633d3a46a0d85bfad9152ab926f9ada402c288799ac4879699bb, summarySHAdd1e838c2e61c986549a2ac41dbba8830aa3d7255667abf23b1ab7666df15101.

Native release log counts (all zero failures/ignored/filtered; main22 each, doctests0):

| Native target | Default lib+main / smoke | TLS lib+main / smoke |
| --- | --- | --- |
| Linux x64 | 288+22 / 5 | 292+22 / 7 |
| Linux ARM | 288+22 / 5 | 292+22 / 7 |
| Mac ARM | 285+22 / 5 | 289+22 / 7 |
| Mac Intel | 285+22 / 5 | 289+22 / 7 |

Each native lane also logged locked release Clippy/build success, nativeUnix shell3 checks and platform-smoke guard9 checks. Quality logged fmt/Clippy success and Python181/181. Compiler actually logged Rust1.96.0 ac68faa20/nativehost, not fabricated full -vV evidence. Sourcecheckout logs bind exact537c97e across reviewedjobs. Nativeprovider scope: Linuxx64 libssl-dev3.0.2-0ubuntu1.31, LinuxARM3.0.13-0ubuntu3.18 from aptlogs; MacARM Homebrewopenssl@3 already3.5.10, MacIntel actualbuild3.5.10. All eight retained native-linkage reports contain no sharedSSL/crypto dependency. These are actual logged provider/inspection scopes, NOT independent staticarchive hash/notice provenance revalidation; PythonSSLversion is NOT candidate OpenSSLversion. No Mac/Windows packaging readiness claim.

Connected metadata FIRST; downloaded ONLY ten explicit small reportZIPs (eight non-MSVC native-smoke + upstream-default/upstream-tls) under **/tmp/rcli-ci4-readonly-48991478456**. ExactGitHub size/digest verified before memberlisting; native default18members/TLS24, upstreamdefault13/TLS7, regular/safe/uniquenames and exactallowedsets checked before explicit report materialization. No binaries/keys/cert/sourceoverlay/archivepackages downloaded; no extractall. All48 Unix native case rawoutputs/status/knownRESP recomputed, help/version pinned length+SHA verified, percase assertions equal summaryprojection and alltrue; TLSpositiveversions/SNI/decryptedwire checked. Each manifest toolSHA matches actual537c97e Gitobject; source_pin is Redis666220065b7cd5073fde6d176dbd278b510c263c, NOT Rustcommit. Native manifests do not separately record RustGitHEAD: source association is run/artifactmetadata and actualcheckout logs. Candidate hashes are reported pins (binaries deliberately not downloaded). No scope transfer between native-smoke/package/upstream build variants.

| Allowed small artifact | ID | ZIP SHA256 |
| --- | --- | --- |
| native-smoke-aarch64-apple-darwin-default | 16624067231 | 1c4bc487d711c339f58e8cc47d7716e13b9212b55f1fdebd208f5f655733db8e |
| native-smoke-aarch64-apple-darwin-tls | 16623903068 | 57f053065c384087114ff1a236dbfe0b2d76200d82d568b646ca4d00fc5ed9fa |
| native-smoke-aarch64-unknown-linux-gnu-default | 16624067129 | 779755f89ea50caba86d666883aae5430c73e82cc5e744b46098267bf8241da0 |
| native-smoke-aarch64-unknown-linux-gnu-tls | 16623937444 | ca869a3dce4ec254754595b47f866a2dd0e3643531135d3654725408571c43d5 |
| native-smoke-x86_64-apple-darwin-default | 16624062842 | da1bffc3fc18f3c7f2eac773f137cf1b4aba37b9cdef6ed3e24701dbcdaffaa0 |
| native-smoke-x86_64-apple-darwin-tls | 16624900105 | e839cda445137e3b2ee41303a6045cf969ff5c7bf70a5111c34ae36dfbc2f630 |
| native-smoke-x86_64-unknown-linux-gnu-default | 16623828546 | 66c9908d942cf7be50877dc92ac30b4bfdd7451ace6f28148e152696cf9f6415 |
| native-smoke-x86_64-unknown-linux-gnu-tls | 16623808149 | 54f00cc4cc1dadaf56ba90214c43397118f4bd15e00c94d370fc46e0952dea5f |
| upstream-default | 16624246760 | 05e12125b35b7016f2c7a93fcddc1841741af1c76b7b1521c59a26ba3399cf8f |
| upstream-tls | 16623923487 | 84f18cdfc8b9b671d2e20e558aefdf07508a8aa4f67c5bfa256f10fffbf7e513 |

Original Linux source-first six-run evidence independently verified from exact resultJSON AND fullrawstdout marker counts: reference91/candidate91 default CLI, reference82/candidate82 actualTLS CLI, reference20/candidate20 defaultcluster. Everyrun status0, timeoutfalse, original_error_count/exception_count/skip_count0, blockers[], only[], partial_selectionfalse, assertions_modifiedfalse, deadline180. Logs show strict check-upstream-result complete-count gates passed in reference-before-candidate order. Defaultelapsed reference19.957s/candidate20.056s; cluster38.396s/39.197s; TLS20.115s/20.615s. All six stderr empty. TLS --tls explicitly present, TclTLS1.7.22; no TLScluster20 inference. Optional tls_assets_source=null is valid runner-generated overlay-assets mode, not missingTLS: initial independent review had overstrict nonnull assumption, corrected after reading result+runner; correction retained privately, artifacts/assertions unchanged.

Both officialbuild manifests pin source666220065b7cd5073fde6d176dbd278b510c263c/reportedgit66622006/dirty0, BUILD_TLSno/yes respectively. ServerSHA matches reference/candidate within feature; refCLI hash matches buildmanifest. Default candidateCLI+clusterSHAa155cba50f858bebf2b0ea06769fc806c30384060bf34fbbae5791876791594b; TLScandidateSHAaf8f5736138b12df2262027bce66ad86b3edc15a84a3f299c7cff62e9afac381. These upstreamUbuntu24 builds differ from native matrix package binaries; original result.source_commit denotes Redis, candidateRustHEAD is bound by run/artifactmetadata+checkout log, not an invented resultfield. Originalsuite success is preserved source assertions/semantic behavior, not raw nondeterministicserver output equality.

Overall receipt is this run's finite **13-job success**, eight reviewed Unix native smoke reports48/48, six unchanged source-first originalruns; MSVC artifact specifics delegated separately. No universal compatibility/advancedpath coverage/release acceptance from greenCI. Prior rawRED/held/UB/open categories not waived. Diagnostic POSIX run48991484536 is a separately accepted stdio proof, not merged workflow or an extra CI4job. Evidence initial/final-metadata.json, exactmemberinventories, independent-review.json and perartifactreports retained; no downloaded executable executed. Report-only atomiccommit then wait; parent owns docs-only acceptance publishing, no production changes.

### Current CI/acceptance documentation correction after CI4

Created clean **acceptance-ci4** FROM exact current main **3b7072cdf0ea68c8cb734e228b767e3008daed78**; preserved probe-posix-stdio/probe-posix-stdio-fixed branches and their receipts. Owned ONLY docs/ci.md, tasks/acceptance.md and this report. Read incorporated independent CI4 overall/raw report and protocol MSVC two-profile receipts plus fixed POSIX source-first receipt BEFORE editing. No source/tool/workflow edits, builds/probes/CI pushes/newcases or remote actions.

Current docs no longer claim GitHub CI unrun. Record actual public repository and CI4 run48991478456/source537c97e, 13jobs/five native targets/default+TLS; exact Linux288/292+22, Mac285/289+22, MSVC260/264+23 and qualityPython181 counts. Preserve original reference/candidate counts and scopes:91 default CLI,82 actualTLS CLI,20 default cluster each; no originalMac/Windows or TLScluster claim. MSVC actualFILE-child/status37 and strictplainpipe2 are scoped default/TLS-feature native evidence, NOTencryptedpipe. Positive smoke7 twoencryptedcommands/localhost separate from plaintextcases. Default POSIX sourcegate48991484536/a466production537 runs twohealthyCsource observations FIRST on Linuxx64+MacARM+MacIntel, all12+12+20 assertions; measured earlyvisibility gap closed, no officialMacCLI/byte-timing claim.

Removed blanket current claims that staticMSVC termination and allMacstdio are unmeasured; retained actual unvalidated nonLinuxassertion/advancedstdio/error/terminal/platform gaps and held upstreamfaults. Linuxpackages remainnot-accepted; Windows/mac native archive/runtime notice and linkage provenance gates unchanged. No fullparity/release acceptance or automatic transfer to latercommit; old sourceSHAs/hashes/transportreceipts retained. Historical tasks/acceptance.md content beginning Earlier checkpoint (historical) verified byte-identical to3b7072c. Superseded prior checkpoint within CURRENT section labeled earlier, not silently promoted. No acceptance definition relaxed or priorREDdeleted.

Validation only docs readback/diff check, allowedfile guard and historicalsection byte comparison. No test reruns warranted for prose. Atomicdocs/report commit, parent reviews/integrates; wait for nextscope.

### Actual manual MSVC final-link evidence audit — run48995419426

READONLY actual hosted diagnostic: run48995419426/job150699335564 terminalSUCCESS, head **0c3dc1f37b2be48b81e0a2bf211cd5f984498dda**, production base **ab225fcd5836a864f9c09994e9f0f7a0134df555**, branchprobe-msvc-link. Sourcefields reviewed before conclusions; head-base changes confined to diagnostic workflow/test/release report, production/tools unchanged. Connected GitHub joblogs/metadata FIRST; exactlynamed small artifact **16625995054 msvc-default-link-evidence**, size27548, GitHub/container SHA256 **88a8f5e05eb65cb464d2ccf8e848a78d2540476b7b6f3bd55245b482a8a48d88** verified BEFORE listing34 unique safe regular members. Explicit metadata/rawdriver/CargoJSON/smokeJSON+streams materialized under **/tmp/rcli-msvc-link-audit-48995419426/reports**; no binary/library/fulllicense/sourcepayload downloaded/executed, no extractall. No local build/probe/CI action/code/parser/schema edits. Parentreceived first actual native format/search-only finding BEFORE this report or any parser proposal.

Source metadata binds exacthead/base/ref/repo/target/defaultfeatures/+crt-static; tool/inventory/Cargo.toml/lock hashes independently match BOTH exactGit objects. rustc-vV actual1.96.0, commitac68faa20c58cbccd01ee7208bf3b6e93a7d7f96, hostx86_64-pc-windows-msvc, LLVM22.1.2; rawhash2efe229f7908c2c19f459ca734101a5b35cb482476b8bee1357f94a18c766078 matches metadata. Logs nativeWindowsServer2025/imagewindows-2025-vs2026. Seven diagnostic guardtests pass in0.043s; earlier meaningfulRED and static/parser-launch corrections remain preserved, no claim those tests exercised a linker.

Actualwarm/final/smokedriver records each status0/timeoutfalse/failurenull/cleanupnull with deadlines600/240/90. Final native Cargo invocation explicitly /VERBOSE:LIB and RUSTC_LOGbackendinfo, elapsed2.953s. **Actual stdout available**, 16508bytes/SHA256 **f1ef06514d30496ae4da8de182f839e0fd730aded13fa5811cead8294dd4d75b**, all23 nonempty lines validCargoJSON; exactlyone CLI binary compiler-artifact equals embedded final-binary.cargo_artifact, freshfalse, features[default], profile opt_level3/debuginfo0/debug_assertionsfalse/overflow_checksfalse/testfalse, successful build-finished. Cargo target.test=true means the target supports tests; actual profile.test=false proves this is NOTa testexe. Executable recorded **D:\a\redis-cli-rs\redis-cli-rs\target\x86_64-pc-windows-msvc\release\redis-cli.exe**. Driver command's /OUT is release\deps\redis_cli.exe; Cargo publishes the release CLI path. These distinct observed paths are retained, not falsely asserted identical or kernel-attested.

Finalreported executable size1910784/SHA256 **80303208508c9e676a25ad4050e0f5d7469acdb4c85dd189d1353f37899810de**; warmbinarySHA8af2dd581af2614c140e3f7f145aac4acabdaf80f2a8735916e5ae829c1b9fb3. Finalpin equals native smoke candidate.snapshotSHA and final-check aftersmoke, compatibility_status remainsnot-accepted. Independently read EVERY defaultsmoke row:5/5, version/help5assertionseach and PING/binaryECHO/stdin8each, allTRUE; exact rawstdout+stderr equals JSONhex/length/hash, nativeDWORD0/notUnixsignal/no timeout/failure; pinnedhelp9038/SHA56e588ce..., versionexact, complete knownRESP/binaryNUL+FF/stdin data/exactrequests/nopeererror/singleconnection/threadstopped. NativePython3.13.17/AMD64; defaultplainTCP only. Smoke manifestSHA **a195a16603bef7a6dad8195df1c20c5f05171f0ac5bc4863fe2cff79be96d661**, fullsummarySHA **707529b5ce7468fcf2fe4365115fd67e136d41d0bc41c0b291e5ec9712282644**. Binary deliberately not downloaded: these are independently crosschecked producer-reported pins, not local executable rehash/attestation.

Actual **final-link.stderr available**, raw63084bytes/SHA256 **04aa4a94d70d34da688511cc858d21a5b21b70fc890711e573cffdf669f596ad** matches final-binary record. 466textlines retained verbatim. Compilerlogged program is **C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\bin\HostX64\x64\link.exe**; quoteddriverline includes /defaultlib:libcmt, /OUT release\deps\redis_cli.exe and /VERBOSE:LIB. This is pinnedRust info-level compiler command/output BEFOREpossible response-file rewriting, NOTkernelprocessattestation. Exactwholecommand and numbered excerpt records retained privately in exact-trace-excerpts.json; no guess about response-filecontents.

Exact native format evidence from final-link.stderr (unmodified lines):

```text
 INFO rustc_codegen_ssa::back::link reporting linker output: flavor=Msvc(No)
 INFO rustc_codegen_ssa::back::link linker stderr:
 INFO rustc_codegen_ssa::back::link linker stdout:
 Searching libraries
     Searching C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\lib\x64\legacy_stdio_definitions.lib:
     Searching C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\lib\x64\libcmt.lib:
     Searching C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\lib\x64\libvcruntime.lib:
     Searching C:\Program Files (x86)\Windows Kits\10\lib\10.0.26100.0\ucrt\x64\libucrt.lib:
 Finished searching libraries
```

**No Found or Loaded lines and no archive(member) extraction lines observed.** There are426 Searching-path lines across8 Searching-libraries blocks; backend's later inferredMSVClink.exe/line log repeats searchtext, NOTevidence of multiple successful finalexecutablelinks. Therefore actualformat establishes SEARCHEDpaths, not a consumed-member grammar or complete selectedCRTset. /defaultlib and Searching cannotbe promoted to loadedmembers. No parser/schema/classification proposed from absentformat. Nativeimport report lists api-ms-win-core-synch-l1-2-0.dll,bcryptprimitives.dll,WS2_32.dll,KERNEL32.dll,ntdll.dll; no sharedSSL/staticCRT runtimeDLL claim inferred beyond that actual report.

Actual VSproductJSON: instance0b793446, installationVersion **18.12.12412.261**, productId **Microsoft.VisualStudio.Product.Enterprise**, displayName **Visual Studio Enterprise2026**; catalog productDisplayVersion **18.12.1**, productLineVersion18, productSemanticVersion **18.12.1+12412.261**, productNameVisualStudio. Its stated scope discoverycandidate remains intact. Candidateinventory independently reports sameVSversion/defaulttoolset14.52.37025,28filemetadata records/skips[], selftest12passed. Inventoryhashes are candidatemetadata ONLY; libcpmt candidate exists but is not even mentioned in finaltrace, while searchedlegacy_stdio_definitions is not one of the inventory's threeVS library candidates. This is concrete reason NOTto treat inventory as selectedarchiveclosure. No licensecontents reviewed/termsgrant made; packagecollector/distribution gates remainunchanged.

All bindings/source/raw5smoke checks pass for this finite DEFAULTnative diagnostic; actualconsumedCRTmembers/closure/archivehash correspondence and applicablefullterms remainOPEN. No TLS/othermode/fullcompat/release acceptance, no inferCI4binaryidentity from newdiagnosticpin. InitialcleanupRED+7guards evidence retained; current invocation did not exercise timeoutcleanup. Report-onlycommit on existing cleanacceptance-ci4 branch, no diagnosticworkflowmerge/mainchange; parent owns furtherprovenance decisions, wait.
