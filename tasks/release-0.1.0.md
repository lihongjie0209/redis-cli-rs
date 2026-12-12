# Requested public 0.1.0 release

The user requested a public GitHub repository, GitHub Actions builds for platform executables, and a 0.1.0 release after implementation and compatibility acceptance. This is authorized future release work; it is not evidence that compatibility or publication is complete.

Required deliverables:

- Public GitHub repository containing the reviewed source, provenance, test tooling and documentation. Retained local test artifacts and credentials must not be uploaded accidentally.
- A recorded redistribution/license decision for the implementation and each derived upstream asset. The user selected AGPL-3.0-only; original command metadata and component notices remain preserved. Actual binary dependency/runtime notice bundles remain required.
- GitHub Actions matrix for Linux, macOS and Windows, with explicit architecture and TLS-feature scope. Buildability and runtime behavior must be checked on each advertised platform; Linux-only tests cannot establish cross-platform parity.
- Reproducible versioned executable archives, checksums, build/source provenance, and clean-environment smoke tests. Each TLS artifact must record its OpenSSL linkage/runtime requirements.
- Tag and GitHub release 0.1.0 with downloadable archives, documented supported platforms and accurately scoped compatibility results. Do not describe unvalidated platform behavior or held upstream faults as exact parity.

Current status: compatibility work remains active. The user has now explicitly authorized creating the public development repository and running native GitHub CI before final compatibility acceptance. The public development repository is https://github.com/lihongjie0209/redis-cli-rs; native run48991478456 succeeds for source537c97e12829ac60e957c2558c54c5eb0e800020. Detailed scoped receipts follow below; no0.1.0 release has been published. Cargo package version is already0.1.0; publish=false concerns Cargo registry publication and does not itself prevent GitHub executable releases.

## Initial platform compile check

At source 26c2a2d (production code e30575b), the parent ran offline, locked, default-feature `cargo check` using already installed targets and separate target directories. No target installation, linking, executable launch or platform runtime comparison occurred.

- aarch64-apple-darwin: pass (24.30s).
- x86_64-unknown-linux-musl: pass (24.47s).
- x86_64-pc-windows-msvc: failed with E0425 at extra_diagnostics.rs:151, key_analysis.rs:698 and modes.rs:430: libc::usleep is unavailable. terminal.rs:30 also reported an unused import. A scoped portability fix is assigned; this is retained pre-fix evidence, not an accepted Windows build.

Commands used `cargo check --locked --offline --target TARGET --target-dir /tmp/redis-cli-platform-check-TARGET`. TLS cross compilation/linking remains untested. Successful cargo check alone does not prove a downloadable executable or runtime compatibility.

The connected GitHub account was read-only verified as lihongjie0209. No repository has been created or selected yet. The project release version must remain separate from the emulated Redis CLI --version output; changing that output to 0.1.0 would break the existing compatibility contract.

## Post-release local cleanup requested by user

After public source publication and successful GitHub CI/Release verification, stop project subagents and remove this project's associated child worktrees, local build caches and temporary build/test files. Keep the main source checkout for editing. Subsequent builds should use GitHub CI rather than accumulating local build output.

Before cleanup, verify every required implementation, regression, provenance/license file and durable acceptance record is committed and pushed. Record the released commit, CI runs and release artifact checksums. Preserve any uncommitted work until integrated; do not remove unrelated projects' workspaces/caches. Inventory project-owned target directories, /tmp experiment roots and local reference/artifact caches before deleting them. Do not treat the user's future-publication wording as evidence that a remote or release already exists.

## First linked executable smoke checks

At 484ea96, default-feature full checks (library and binary) pass for Windows MSVC (6.79s), macOS ARM64 (3.37s) and Linux musl (3.38s). Offline debug builds linked successfully for Windows GNU (32.79s) and Linux musl (33.28s). These are distinct from TLS and optimized release builds.

Both linked executables ran --version and --help with status 0 and empty stderr. Each also passed an owned-local PING fixture: Windows executable against a Windows loopback TcpListener via WSL interoperability, musl executable against Linux loopback. Exact request was `*1\r\n$4\r\nPING\r\n`; status 0, stdout `PONG\n`, stderr empty. The Windows supervisor and CLI processes both exited 0. Full records, binary hashes and scripts: artifacts/platform-484ea96-corrected/summary.json (original version/help records at artifacts/platform-484ea96).

The first PowerShell supervisor failed to retain a process ExitCode (null); that record is excluded from status acceptance. The corrected runner obtains the CLI status directly from Python's subprocess result and keeps the Windows listener in a separate owned process. Earlier artifacts remain retained. These two smoke tests do not prove terminal, signal, error-path or TLS parity on either platform. macOS linking/runtime remains untested.

After the portability integration, the parent full all-feature test suite passes 277 library +22 binary tests; locked/offline all-target/all-feature Clippy with warnings denied and formatting pass. Python harness45 passes after private-NSS guard persistence. Windows GNU and musl --version/--help outputs also match the pinned default C reference exactly in four comparisons (artifacts/platform-484ea96/local-output-comparisons.json). These local checks do not replace future native CI, and do not cover the still-unsupported real Windows console editor.

## License selected

The user selected AGPL-3.0-only on 2026-12-12 after reviewing the proposal. Root LICENSE, NOTICE, Cargo license metadata and docs/licensing.md now record that choice; original upstream documents and hashes are retained under licenses/upstream. This supersedes the earlier unresolved-project-license status. Artifact-specific Rust/runtime/native-library notices remain packaging work before publication.

## Native CI configuration prepared

The parent prepared `.github/workflows/ci.yml`: five native 64-bit targets times
default/TLS, plus Linux format/Clippy/Python checks and reference-first unchanged
upstream 91/82 CLI and default cluster20. Actionlint1.7.12 passes; the parsed
native matrix contains exactly ten target/feature combinations. This is local
configuration validation only, not a hosted CI or platform acceptance claim.
The strict upstream result gate has six meaningful regression tests and was
checked against the retained actual c5b3aef cluster20 result. Its first local
draft used incorrect count-field names; the actual manifest check rejected it,
and the fields were corrected to `original_*` before commit. No runner/tool
assertions were weakened. See docs/ci.md for exact platform/linkage scope.

Downloaded executable packaging remains gated on complete native smoke,
dependency/runtime/native-library license bundles and linkage records. No
release/tag, binary upload, public source push or cleanup has occurred.

## Verified notice bundle and Linux static OpenSSL experiment

The offline license packager at e8b459b covers all29 potential locked registry
packages,59 original notices, full installed Rust copyright report and its
MIT/Apache texts. Parent independently rebuilt the directory and verified64
checksum lines; manifest SHA256 is
9cd141edd296f89ae3ab1a8a1e07a44ecae0f44d6da018a24b058cb1a78ce919.
It explicitly does not prove every package is linked or cover native libraries.

The first local Linux build with only OPENSSL_STATIC=1 still imported shared
libssl/libcrypto. Its failed linkage receipt is retained at
artifacts/static-openssl-link-before. Explicit OpenSSL library/include directories
produce actual static OpenSSL linkage (only OS/runtime shared libraries remain),
binary eb932af009f7df85a43bab3c151e1b5b11d7da6c0323f8edeabbbab513b7f9de.
Parent inspected every row: positiveTLS7, unchanged encrypted-command20 and
encrypted-stream63 pass, including app/status/decrypted-wire/file effects and
peer-close expectations. Random pipe sentinels remain separately categorized.
Artifacts: static-openssl-positive7, static-openssl-command20/run-nobnd_9g,
static-openssl-stream63/run-ukifequ9, and static-openssl-full-summary.json.
This uses installed OpenSSL3.0.13 (libssl-dev3.0.13-0ubuntu3.18), not a new
vendored dependency. No static Windows/macOS claim or public archive follows.

CI now requests static OpenSSL and matching static Windows CRT, checks actual
dependencies, and adds two encrypted positive smoke cases with private pinned
upstream fixture assets. Local actionlint passes; hosted jobs remain unrun.
The provenance-bound executable packager is separate work; final archives must
include explicit native notices and verified per-platform build/linkage records.

Independent CI review identified missing api-ms-win-crt API-set imports in the
static-CRT check and incomplete native library/build provenance. The import
filter now includes those DLLs, and the selected reference build manifest is
included in report uploads. A separate collector is being prepared to bind
project Git/lock/compiler/target/feature/binary/smoke hashes, actual imported
libraries, and OpenSSL header/archive versions/hashes. Python's SSL version
does not identify the candidate's linked OpenSSL. Until that collector and
archive validation are integrated, native binary packaging remains incomplete.

## Checkout byte policy

Parent found and reproduced a cross-platform checkout hazard before hosted CI:
with core.autocrlf=true and no attributes, both embedded help files, Cargo.lock,
root LICENSE and the linenoise notice changed bytes. Actual Git recheckout
regression produced five assertion failures (artifacts/checkout-bytes-red.log),
while input-mode and binary controls passed. `.gitattributes` now enforces LF
for source/lock text and no conversion for data/original notices. Both real-Git
checkout regressions pass; original payloads and tracked object hashes remain
unchanged. This is a reproduced configuration hazard, not a claim that a hosted
Windows run has already failed or passed.

## Registered Windows pipe and private package checkpoint

Windows GNU default pipe now passes the two unchanged native strict fixtures,
including orderly peer EOF. The later TLS pipe fix closes only the owned inner
TCP socket while preserving the outer SSL context; owner encrypted1/plain2/TLS7
receipts pass. Parent registered full native TLS tests now pass263 library plus22
binary tests at c98c411. Independent registered-root native encrypted1/plain2/TLS7
validation is in progress; owner results are not transferred to a different build.
The earlier encrypted pipe reset10054 strict failure remains recorded at055d340.

The actual private Linux TLS packaging rehearsal from exact4a6f8c5 is integrated
at e9f5b98. Parent independently verified archive SHA3247b508d399db834c117ae5881631acb7997082ad92080671757362d87faf8a,
all84 regular members, metadata and147 checksum entries across the root and
nested dependency bundles. Fresh/extracted positive smoke7 pass; --release
correctly rejects not-accepted compatibility status. This is a private rehearsal,
not a published release or a public source offer.

Windows CRT metadata inventory416ce94 passes12 native PowerShell5.1 synthetic
guards. It inventories candidate files only; no license grant, actual hosted
linker selection or complete MSVC static-runtime redistribution acceptance is
implied. Public development repository creation before final acceptance is a
pending user timing choice. No remote, tag, upload, release or cleanup has occurred.

The prepared Windows native CI lane now runs the bounded CRT metadata inventory
and its12 self-checks, and preserves only its logical candidate JSON alongside
native reports. This supplies future hosted evidence for review, not permission
or actual linker provenance. Local native PowerShell5.1 self-checks and local
actionlint1.7.12 pass; no hosted job has run. Root Linux all-feature291+22,
formatting, locked all-target/all-feature Clippy and Python129 pass after the
registered test-domain correction. Windows packaging remains fail-closed.

## Linux CI package and extracted-program gate prepared

Prepared Linux native matrix jobs now stage four verbatim OpenSSL notice texts,
verify actual header/ssl/crypto/copyright dpkg owners against one source package
and source version, collect producer records, package without --release, verify
all archive members/pins, and smoke the extracted executable from an empty CWD.
Only explicitly selected successful Linux CI archives/reports are uploaded;
macOS/Windows packaging remains gated. A real shared multiarch dpkg copyright
record exposed an owner-parser bug: unit-first3 tests retained RED7 assertions,
then all3 pass; exact YAML staging succeeds for all4 inputs. Substituting an owned
symlink to the installed zlib archive rejects source mismatch before any notice
output. Staged/working source changes are compared to GITHUB_SHA; archive version
comes from the bound producer record, not mutable Cargo.toml.

Parent independently ran new verifier b86027c against unchanged real private
archive3247b508d399db834c117ae5881631acb7997082ad92080671757362d87faf8a:
84members and embedded producer/license/source/binary pins pass. The exact new
YAML verifier/extracted-smoke body also succeeds locally, extracted TLS7/7,
clean CWD and binary14c digest preserved, compatibility_status stays not-accepted.
Receipt artifacts/ci-linux-extracted-gate/summary.json; provider positive/negative
receipts ci-linux-provider-staging and ci-linux-provider-mismatch. This is local
script execution using the older exact4a6f8c5 archive, not a hosted matrix result
or current-commit binary claim. Root Python164, syntax/fmt/actionlint pass.
User authorization to create the public development repository and run native
CI was received after these local checks. No release/cleanup is implied.

## Public development repository and first native CI

Following the user's explicit instruction, parent created PUBLIC
https://github.com/lihongjie0209/redis-cli-rs (repository id1493968898), then
pushed only reviewed main f476ef42c96b4a59116c1ba5b4c95e5030cefd7d.
Remote ref was read back identical; local binaries/caches/keys/raw artifacts were
not pushed. Finite main-history preflight reviewed745 blobs/35,339,816bytes,
with zero explicit key/token pattern matches and zero tracked binary/key/cache
paths; this is not a universal secret guarantee.

Push triggered native run48983229317. It completed with8 successful jobs and5
failed jobs, not an accepted all-platform result. Quality, four Linux native
lanes, both complete upstream jobs and Windows MSVC default passed. Independent
readback180da1d checks10 allowlisted artifact digests, four strict package
archives and original/extracted native receipts, plus all six official
reference/candidate91/82/20 runs. Windows MSVC default actually passes260+22 and
smoke5; TLS passes264+22 and linkage inspection but never reaches smoke7 because
MSYS converts certificate subjects to filesystem paths and CA generation fails.
Four macOS jobs fail: default Bash3.2 empty-array/nounset behavior, TLS four
Linux-only unit-fixture assumptions. Complete first-run evidence is retained;
no skipped failures are promoted.

Parent prepared nonempty native argument arrays and actual native-shell
argument tests. Certificate generation now preserves only /O= subject arguments
from MSYS conversion, enables child errexit/pipefail without upstream changes,
and requires nonempty assets plus localhost verification. Generator-masked-error
unit first fails2 observations, then all3 shell tests pass; root Python167 pass.
These corrections are not yet hosted acceptance. A separate manual oracle-macos
branch/run observes native C libc/filesystem behavior before changing Rust unit
expectations. Its first strict-C build fails due to hidden mkdtemp declaration;
public Darwin namespace fix is separately reviewed/rerun, no fabricated libc
result. This diagnostic workflow is not merged into main.

No0.1.0 tag/release or project-wide cleanup has occurred. The public development
repository and native CI do not waive full compatibility or native notice gates.

## Second native run and narrow follow-up

Main b9af20fdc0ce15d4db95f47752cae380e2db8eb2 triggered run48987625655.
Windows MSVC default AND TLS now succeed, including actual encrypted smoke7
for TLS after the MSYS certificate fix. Linux lanes/upstream/quality remain
successful. Mac native tests now pass (ARM TLS289+22 observed), but strict
Clippy exposes a UnixFixture helper compiled on Mac while all its consumers
are Linux-only. Follow-up scopes only that helper/impl/Drop to Linux, with no
allow(dead_code), test removal or production change. Native verification remains
necessary on the next source snapshot.

The exact previously accepted plain-pipe source receipt d4567dbbf8db38d1f0b7de152d73120f9ac693b5bd5eeb5bb2b1fc4499c32b88
is now tracked unchanged after explicit field privacy review. Its six offline
guards preserve source/refself/bytes/status/RESP evidence and opaque20 policy.
Windows native CI additionally runs the existing two strict plain-pipe cases
against each optimized feature build; no local CLI execution, assertion change
or DLL/runtime license inference is involved. This measures standalone process
exit separately from the already passing normal-return smoke, and may expose
additional real differences rather than declaring all Windows modes accepted.


## Third native run: measured MSVC standalone stdout loss

Run48989790719 at8a2683b passes Linux lanes/upstream and Mac ARM default/TLS;
Mac Intel default also passes. Windows default and TLS build/tests/normal-return
smoke pass, but both new strict pipe checks fail. The independently inspected
default summary f412ff27c3a839ebceb8f26089230aafb49c6f812f6af48eeadba7921830c75e
has exactly stdout=false in both cases: zero bytes instead of the source transfer
and completion lines. All other twelve assertions per case pass, including
status1/0, stderr, full RESP, delay and orderly client EOF. No socket-policy or
source-expectation change is warranted. The old RED receipt remains preserved.

Pinned Rust1.96 source ac68faa shows explicit Windows process::exit calls
ExitProcess after Rust LineWriter cleanup, whereas normal main returns to CRT
startup. That path does not supply a static CRT FILE flush guarantee. The narrow
follow-up explicitly flushes the existing C stdout/stderr streams immediately
before standalone exit on Windows only, ignoring flush errors like upstream;
process::exit, live transport ownership and TLS no-close-notify behavior remain.
It does not emulate all C termination callbacks or modify other immediate-exit
paths. A bounded native child test writes actual pending LF/NUL/FF C output and
stderr, invokes this same function, and verifies the complete bytes/status37.
The actual integration RED precedes this patch; the new native child and unchanged
pipe fixtures still require hosted CI verification. Local cargo fmt --check and
git diff --check pass; no local Cargo build or CLI probe is performed.

Separate manual-only branch probe-posix-stdio af8af745833c46fc110a2f8f8a7d58d33ac96ad9
was reviewed and pushed, then run48990876909 dispatched. It builds only a native
standard C buffering oracle and default Rust CLI on Linux/Mac ARM/Mac Intel,
requires healthy C source+repeat before ONE valid held-PONG PUSH observation,
and uploads explicit source/report/stream files without binaries. Its replacement
workflow is NOT merged into main. Mac buffering behavior is not inferred before
its actual result. No0.1.0 release, Windows package gate waiver or cleanup yet.


## Fourth native run — all thirteen jobs successful

Actual GitHub run [48991478456](https://github.com/lihongjie0209/redis-cli-rs/actions/runs/48991478456)
completes SUCCESS at exact production source
537c97e12829ac60e957c2558c54c5eb0e800020: quality, ten native target/feature
lanes and two unchanged Linux upstream jobs all pass. Native targets are Linux
x64/ARM64, macOS Intel/ARM64 and Windows x64 MSVC, each default/TLS. Both C and
candidate original CLI91/default,82/TLS and cluster20/default pass their strict
count/error/exception/skip/timeout gates. These are semantic upstream assertions,
not universal input/output equivalence or an original TLS cluster20 claim.

MSVC default260+23 and TLS264+23 pass, including the actual pending-C-FILE
child exit regression. Ordinary smoke5/7 and unchanged plain pipe2 per feature
are independently inspected for all exact bytes/status/RESP/cleanup/source
assertions. Both status1 and status0 pipe exits now retain stdout and strict peer
EOF. TLS smoke includes actual encrypted PING/ECHO with SNIlocalhost; plain pipe
on that executable remains plain transport, not encrypted-pipe acceptance.

Separate fixed manual run48991484536 at a46691b (production base537c97e)
passes all three default native lanes. Six C source observations validate before
three candidate held-PONG observations. All source12+12/candidate20 assertions
per platform and raw reports pass; prior Mac early-flush RED remains retained.
The final Intel TLS main lane also independently passes native smoke7,289+22
release tests and Clippy; its slow Homebrew source build is a prerequisite, not
a product failure. The diagnostic replacement workflow is never merged main.

Post-run commits only record reviewed acceptance evidence; they do not change
production or transfer the tested source identity to a new binary. Report-only
publication can skip redundant CI explicitly. No downloaded executable was run
by the read-only artifact auditors. Linux CI package/extracted-smoke guards pass;
Mac/Windows executable distribution still requires complete native notice and
linkage packaging gates, especially selected static MSVC CRT evidence. All
previous compatibility limits, held upstream undefined faults and unmeasured
platform behavior remain open. No0.1.0 tag/release or project cache/worktree
cleanup occurs at this checkpoint; native builds continue in GitHub CI.


## Manual MSVC final-link evidence preparation (diagnostic branch only)

A separate manual-only probe-msvc-link branch starts at ab225fcd5836a864f9c09994e9f0f7a0134df555;
its replacement workflow is never intended for main. One native Windows2025
x64 default lane uses unchanged Rust1.96/Cargo source with +crt-static. Warm
build has no tracing; cargo rustc then adds only /VERBOSE:LIB to force the final
CLI relink. Cargo JSON must bind one non-Fresh, non-test executable to the exact
expected path and a successful final build. Its reported SHA/size and fresh
native smoke5 bind the traced executable; raw dependency inspection is retained.

Pinned Rust ac68faa compiler/rustc_codegen_ssa/src/back/link.rs lines697-703,
880-886 and1057-1058 show info-level command/stdout/stderr retention for an actual
successful linker invocation. RUSTC_LOG selects only that backend module during
the final cargo rustc invocation; no wrapper, linker replacement, production
code/exit/socket change or inferred selected-input list is introduced. Raw
compiler command text is producer diagnostic output (possibly before response-
file rewriting), not a kernel process attestation. Actual loaded-versus-searched
library format remains unparsed-awaiting-native-format-review. Existing bounded
CRT candidate hashes remain explicitly candidates; VS product/edition/catalog
metadata is recorded separately. No license contents/native libraries/binaries
are uploaded, and no MSVC collection/package completion gate is removed.

Static preparation catches the real smoke manifest shape: candidate.sha256,
not a nonexistent top-level binary_sha256, and role files are first.json/
first.stdout/first.stderr. Four small unit guards first fail for missing binding
helper, then pass for actual nested shape, wrong binary/manifest pins, hidden
failed assertions and duplicate/missing cases. Test sources stay on this
manual diagnostic branch. YAML/manual-only/action pins and three embedded Python
ASTs pass; native Windows PowerShell parser validates all five independent run
blocks without execution. An oversized first encoded parser command fails in
WSL launch before parsing; the file-based correction explicitly checks five
blocks (avoiding PowerShell5 nested-array enumeration). Neither is a native CLI
or linker runtime result. No local Cargo/CC build/CLI probe was run.

This commit prepares actual source-format capture only. Parent independent
review precedes push/manual dispatch, and actual logs precede consumed-library
classification or redistribution decisions. Packaging remains not accepted;
source/lock/compiler/hash bindings and full applicable native notices still
require completion. Existing CI4/RED evidence is preserved independently.


Independent diagnostic review flags timeout handling before actual execution:
old taskkill/wait errors could bypass driver result JSON, and an outer smoke
subprocess timeout did not explicitly terminate its tree. Added smallest fake-
process regressions: both errors reproduce before the fix. The shared invocation
function now always records spawn/timeout/status/cleanup failures in finally,
uses only owned PID tree termination, and records any fallback/unknown cleanup
rather than claiming success. The exact traced smoke now uses that same driver
in the build step; no second unprotected supervisor timeout remains. Seven
focused guards pass (including fallback owned-parent kill); updated two embedded
Python ASTs and four independently counted native PowerShell syntax blocks pass.
Build/CLI native capture remains unrun here; no selected-input/terms claims.

## Full verbose + native map diagnostic prepared (not dispatched)

New clean **probe-msvc-map** starts at EXACT **0c3dc1f37b2be48b81e0a2bf211cd5f984498dda**; probe-msvc-link and acceptance-ci4/report47eba43 remain preserved. Owned only replacement diagnostic ci.yml, tests/test_msvc_link_probe.py and this release report. No production/tools/schema/collector/packager changes, no selected-input or terms gate removed. Replacement workflow remains manual-only/off main, readonly permissions/full action pins; branchguard now refs/heads/probe-msvc-map, productionbase remains ab225fcd5836a864f9c09994e9f0f7a0134df555 and changed-source allowlist stays these3 files.

The first native /VERBOSE:LIB receipt run48995419426/0c3dc1f remains SEARCHED-only, not consumed closure: full rawtrace had no Found/Loaded/member lines. This follow-up changes ONLY final CLI link arguments to full **/VERBOSE** plus **/MAP:<absolute owned artifacts/native-final-link.map>**, each passed as a structured subprocess argument through cargo rustc. No shell-string interpolation/linker replacement/responsefile invention. Warmbuild/noTLS/default/Rust1.96/+crt-static and existing final nonFresh/path/profile/success/CargoSHA/smoke5 checks retained. Warm600/final240/smoke90 deadlines and all existing seven timeout/spawn/cleanup/binding guards unchanged. No assumption that deps/redis_cli.exe OUTpath equals Cargo's published release/redis-cli.exe; optional alias hash capture not added.

Map path MUST be absent before final link (including dangling symlink guard); after successful invocation it must be a regular nonsymlink, nonempty/non-whitespace UTF-8 text file without NUL. Record raw SHA256/size/path/encoding/statusunparsed in same final-binary record as Cargo CLI pin/rawdrivertrace. Recheck exact map record after samepin native smoke; final-check binds mapSHA+CLI SHA and retains selected_inputs_statusunparsed-awaiting-native-format-review/compatibility_statusnot-accepted. No line-ending/output normalization or map grammar/parser/classification introduced. Native encoding/content and diagnostic availability remain unmeasured/failclosed until actual remote run. A map's public-symbol/object associations will NOTautomatically establish all-loaded archive closure or terms.

Explicit artifact msvc-default-map-evidence adds ONLY textmap to prior34 metadata/rawdriver/CargoJSON/smokeJSON+stream paths:35 exact paths/no glob. No compiled binary/library/object/license payload, targetdir or snapshot upload. Hashes are producer-bound evidence, not kernel/historical attestation. Parent reviews then owns push/manual dispatch; NOjobs dispatched by tester.

Unit-first4 new meaningful guards initiallyRED missinghelpers, then complete **11/11 PASS** (existing7 plus map4): exact CRLF bytes/hash/size preserved with statusunparsed; missing/empty/whitespace/NUL/invalidUTF8 rejected; stale existing emptyfile rejected BEFORElink; directory rejected as nonregular. Tests invoke extracted pure helper functions and fake processmodels only, no native compiler/CLI/probe. OriginalRED logs /tmp/rcli-msvc-map-unit-red.{stdout,stderr}, GREEN companion retained. Static YAML/manual-trigger/actionpin/sourcebase/uploadallowlist checks PASS; two embeddedPython ASTs PASS; actual Windows PowerShell parser independently parses allfourrunblocks PASS without execution, using retained /tmp/rcli-msvc-map-static.ps1 and JSONblocks file. git diff --check PASS. No local Cargo/CC/CLI build or native behavior proof. Commitready for parentreview; do not merge diagnostic workflow into main, wait before any new scope.

## Actual full verbose + map native receipt (first format, not closure acceptance)

READONLY audit run **48996868144**, job **150704066437** terminalSUCCESS, head **dac2ff25d8427a2d6387bba0096de237b21947ec** / branchprobe-msvc-map / productionbase **ab225fcd5836a864f9c09994e9f0f7a0134df555**. Nativecode unchanged frombase; only approved diagnosticworkflow/test/report differ. Connected job/artifactmetadata and logs FIRST; exactlynamed **msvc-default-map-evidence16626087229**, size592537/outerSHA256 **8b3b6e269af0c56e79776aaa49501eb698ca7f924aaa55dde58082ca9c5ee574** verified BEFORE35member listing. Explicitallowlisted metadata/mapTEXT/rawdriver/CargoJSON/smokeJSON+streams materialized under **/tmp/rcli-msvc-map-audit-48996868144/reports** only, no extractall/binary/library/object/fullnotice/sourcepayload downloads or executions. No local probe/build/CIaction/production/parser/schema edit. Firstactualformat andCRTidentitypaths sentparent BEFORE any parser/schema proposal; no proposal made.

Source/ref/repo/defaulttarget/+crt-static metadata checked; unchanged fourinputpins independently match both exacthead/base Gitobjects. Actual rustc1.96.0/ac68faa20c58cbccd01ee7208bf3b6e93a7d7f96/nativeMSVChost/LLVM22.1.2/rawvVhash match. NativeWindowsPython3.13.17/AMD64, 11diagnostic guards passed. VSproduct remains Enterprise2026/productIdMicrosoft.VisualStudio.Product.Enterprise/instance0b793446/installationVersion18.12.12412.261/catalog18.12.1 and18.12.1+12412.261; inventory defaulttoolset14.52.37025/28metadata candidates/skips[] retained, not terms approval.

All warm/final/smokedriver records status0/timeoutfalse/failurenull/cleanupnull with original600/240/90deadlines; final3.110s. Final structuredargs full/VERBOSE + /MAP:D:\a\redis-cli-rs\redis-cli-rs\artifacts\native-final-link.map match captureddrivercommand. ActualCargo stdout16508bytes/SHA **423577f15d284cb30a47550ae421a2dc4fed51ce22f945401dbb3e06a947c763**, 23validJSONmessages. One actualCLI artifact freshfalse, optimizedprofile3/debuginfo0/debugassertionsfalse/overflowchecksfalse/testfalse, features[default], successfulbuildfinished. Cargo publishes release\redis-cli.exe; loggedlinkerOUT remains release\deps\redis_cli.exe, distinct paths recorded honestly/no aliasbytes assumption.

Final executable reported size1910784/SHA **45b633fa3e08a8deb359cd2b84988a47d1376a98b9aff52137ce09e48adff59e**, warmSHA87159c5eda8fde3eeab4a2e309522719849786c2f8ba50599e7894642bf01253. Finalpin matches snapshotmanifest and final-check aftersmoke. All5smoke cases independently rawreadback: version/help5assertionseach, PING/binaryECHO/stdin8each ALLTRUE, exactstdout/stderr/hash/pinnedhelp9038/exactversion, nativeDWORD0/noUnixsignal/timeout/failure, completeknownRESP/NUL+FF/stdin bytes/singleconnection/threadstopped/nopeererrors. DefaultplainTCPonly. ManifestSHA **a24e44e04b1a7af3543096597544d7ac8441e294c47c18a55561efa1bfd01911**, summarySHA **707529b5ce7468fcf2fe4365115fd67e136d41d0bc41c0b291e5ec9712282644**. No binarydownload means producerpin consistency, not locally rehashed executable attestation; no compatibility promotion.

Actualmap **1928353rawbytes**, nonempty strictUTF8/noNUL, **SHA25671b4b4bc43778204d14d3c3ce47fa09bb042040571342e9d4aa1a7e7f9b6443f**,9982textlines. Path/size/hash/encoding/statusunparsed equal final-binary.native_map and final-check.native_map_sha256. Pinnedworkflow rejects pre-existingpath before final link and recomputes exactmaprecord AFTERsamepin smoke; successfulrun and records establish that producerfreshness/unchanged check, not independent historicalfilesystem attestation. No text/newline normalization. Map header redis_cli/preferredloadaddress140000000; sections Start/Length/Name/Class, **Address/Publics by Value/Rva+Base/Lib:Object**, entrypoint and **Static symbols** retained; timestamp observed SatDec12 16:21:23UTC2026, not used as sole identityproof.

ActualfullVERBOSE trace **5626965rawbytes/SHA2562d0428571d04fcc8c98559000bc7eb1c471a808ece1e67e8877f523f57a566f6**,36050lines, matched final-binary.raw_linker_trace_sha256. Compilerinfo command names **C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\bin\HostX64\x64\link.exe**, then reportingMsvc(No), linkerstdout and Startingpass1. Unlike first /VERBOSE:LIB receipt47eba43/search-only, this actual fullVERBOSE contains native **Found / Referenced in / Loaded archive(member)** format. Exactexamples (rawtrace line numbers retained in independent exact-trace-excerpts.json):

```text
     Searching C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\lib\x64\libcmt.lib:
         Loaded libcmt.lib(fltused.obj)
     Searching C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Tools\MSVC\14.52.37025\lib\x64\libvcruntime.lib:
         Loaded libvcruntime.lib(memcpy.obj)
     Searching C:\Program Files (x86)\Windows Kits\10\lib\10.0.26100.0\ucrt\x64\libucrt.lib:
       Found atoi
         Referenced in libredis_cli_rs-855514494ac37d8c.rlib(redis_cli_rs-855514494ac37d8c.redis_cli_rs.53c71e966b25cd86-cgu.05.rcgu.o)
         Referenced in libredis_cli_rs-855514494ac37d8c.rlib(redis_cli_rs-855514494ac37d8c.redis_cli_rs.53c71e966b25cd86-cgu.00.rcgu.o)
         Loaded libucrt.lib(atox.obj)
```

These are exactseparate excerpts, not fabricatedadjacentlines: firstLoadedCRTlines831/979/1115, searchedfullpaths803/945/1111. Fullrawtrace records all interveningFound/reference/directive rows. 964Found and964Loaded rawlineoccurrences include backendrepeatedoutput; NOT964uniqueconsumedobjects or an exhaustiveness count. Context identifies observedloadedmembers from libcmt/libvcruntime/libucrt, which is stronger than searched-only. Compiler command/output remains producerRUSTC_LOGbeforepossible responsefile rewriting, NOTkernelprocessattestation.

Exactmaprows include:

```text
 0001:001064c0       mainCRTStartup             00000001401074c0 f   libcmt:exe_main.obj
 0001:00106f00       ?FrameUnwindToEmptyState@__FrameHandler3@@SAXPEA_KPEAU_xDISPATCHER_CONTEXT@@PEBU_s_FuncInfo@@@Z 0000000140107f00 f   libvcruntime:risctrnsctrl.obj
 0001:001096a4       ??$parse_integer@KV?$c_string_character_source@D@__crt_strtox@@$00@__crt_strtox@@YAKAEAV__crt_cached_ptd_host@@V?$c_string_character_source@D@0@H_N@Z 000000014010a6a4 f i libucrt:atox.obj
```

Rawmap/exact-map-excerpts.json retain originalspacing, complete symbols and addresses; rows describe observedmapped/surviving publicsymbol/object owners, NOTallloadedmembers. Some loaded input contributions may not survive optimization or appear as publicsymbols. Searched legacy_stdio_definitions.lib has NO Loaded legacy line and NOmapowner in this capture; it remainssearched-only here. Inventory libcpmtcandidate is NOTimplicitly consumed. No generalized grammar/classification or exhaustive selectedCRTclosure inferred, no terms/notice grant from paths/edition/inventoryhashes. Actualarchivehash correspondence/applicablefullterms/nativepackaging gates remainOPEN; selected_inputs_status staysunparsed-awaiting-native-format-review, compatibility_statusnot-accepted.

Firstnative Searching-only receipt47eba43/run48995419426 remainsunchanged; this separate fullVERBOSE/MAPreceipt does not rewrite it or claim identical oldbinarySHA. Independentreadback review.py/independent-review.json/exactrawexcerpts+metadata/memberinventory retained inNEWownedroot. No TLS/allmode/fullcompat/release acceptance, no newtests/probes/jobs. Report-onlycommit onprobe-msvc-map; parentowns furtherprovenance decisions and no diagnosticworkflowmerge to main. Wait.
