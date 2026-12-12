# Native CI and release preparation

The public development repository is [lihongjie0209/redis-cli-rs](https://github.com/lihongjie0209/redis-cli-rs).
[Native CI4 run 48991478456](https://github.com/lihongjie0209/redis-cli-rs/actions/runs/48991478456)
completed all 13 jobs successfully at source
`537c97e12829ac60e957c2558c54c5eb0e800020`: ten native target/feature jobs,
quality, and two Linux upstream jobs. This is a finite hosted-run receipt,
not full compatibility or release acceptance; it does not automatically apply
to later commits.

The native matrix tests and builds optimized executables with Rust 1.96.0:

| Runner | Target | Feature sets |
| --- | --- | --- |
| Ubuntu 22.04 | x86_64-unknown-linux-gnu | default, tls |
| Ubuntu 24.04 ARM | aarch64-unknown-linux-gnu | default, tls |
| macOS 15 Intel | x86_64-apple-darwin | default, tls |
| macOS 15 ARM | aarch64-apple-darwin | default, tls |
| Windows 2025 | x86_64-pc-windows-msvc | default, tls |

CI4 exercised each target with default and TLS features. Cross-platform
rendering, signals, assertions, paths and network errors remain subject to the
compatibility ledger. Windows GNU local evidence remains separate from these
actual native MSVC runs.

| CI4 native release tests | Default library + executable | TLS library + executable |
| --- | --- | --- |
| Linux x64 and ARM, each | 288 + 22 | 292 + 22 |
| macOS Intel and ARM, each | 285 + 22 | 289 + 22 |
| Windows MSVC | 260 + 23 | 264 + 23 |

All native jobs passed release Clippy/build and smoke5/7. Quality passed
formatting, all-feature Clippy and 181 Python tests. Exact job, artifact and
source scopes are retained in [testing receipts](../tasks/testing-report.md)
and [MSVC receipts](../tasks/protocol-report.md).

Checkout must preserve byte oracles. `.gitattributes` keeps source/lock text
on LF and disables conversion for embedded data and original notices. A real
Git fixture with `core.autocrlf=true` reproduced changes to help output,
Cargo.lock and license bytes before this policy; its two checkout regressions
now preserve all payloads, including a binary/NUL control. This prevents a
Windows checkout setting from silently invalidating source hashes or CLI output.

Every native job also runs the five-case executable smoke under native Python:
exact pinned version/help, PING, quoted binary ECHO and binary stdin ECHO.
These verify complete plaintext loopback requests and raw output/status; the
TLS feature selects its own help digest and does not turn these into encrypted
tests. The TLS jobs additionally require encrypted PING and binary ECHO,
using ephemeral loopback assets from the unchanged pinned upstream generator
and SNI `localhost`, which matches its server certificate SAN. These two
checks require actual TLS and decrypted request equality; they do not compare
random TLS records or prove shutdown/error-path parity. Snapshot executables
and private TLS fixture keys stay within the job. Selected JSON and raw
stdout/stderr reports are uploaded; verified Linux executable archives are
handled separately below. CI4 passed five cases per default job and seven per
TLS job, including the two positive encrypted cases. These hosted receipts
remain distinct from earlier local Linux and GNU Windows evidence.

Both CI4 MSVC builds also passed the actual FILE child regression: pending
LF/NUL/non-UTF8 output and stderr survive the standalone exit with status37.
Each passed both source-gated plain-pipe cases, with exact application bytes,
status, known RESP and orderly peer EOF. The pipe transport is plaintext even
on the TLS-feature build; smoke7's two encrypted commands do not establish
MSVC encrypted-pipe or arbitrary TLS-close/error behavior. Earlier empty-output
MSVC failures remain recorded.

A separate manual [POSIX stdio run 48991484536](https://github.com/lihongjie0209/redis-cli-rs/actions/runs/48991484536)
used diagnostic head `a46691b37ba73b04bf1f1ae9b8961a1f4172235d` with the same
production base `537c97e`. Linux x64, macOS ARM and macOS Intel default release
jobs each passed two healthy native C oracle observations before one valid
PUSH/held-PONG CLI case. All source and candidate assertions passed, including
held-empty visibility and exact final bytes/status/wire/cleanup. The unchanged
C/tool receipts preserve prior Mac early-visibility failures. This is native
stdio-layer calibration and a bounded callback visibility check, not an
official macOS C redis-cli reference or byte-timing parity. The replacement
diagnostic workflow remains off main.

Linux statically links the runner's packaged OpenSSL archives, with explicit
library/include directories to prevent pkg-config selecting shared libraries.
macOS statically selects Homebrew `openssl@3`. Windows builds OpenSSL 3.5.10
with pinned vcpkg commit `db20020a4860fff83f4345c0f67f24eba553b7d7`, using its
static-library/static-CRT triplet and matching Rust CRT setting. There is no
new vendored Cargo feature. System/Homebrew library
versions can change between runs; actual versions and executable linkage must
be recorded before creating downloadable packages. CI4 logged Ubuntu OpenSSL
3.0.2-0ubuntu1.31 on x64 and 3.0.13-0ubuntu3.18 on ARM, Homebrew 3.5.10 on
both Macs, and vcpkg OpenSSL 3.5.10 on MSVC. These provider logs and actual
import checks do not replace archive/notice provenance review; Python's SSL
version does not identify the candidate's provider. Earlier Linux OpenSSL
3.0.13 differential results do not transfer to other library versions.
Every native job inspects the actual executable and rejects shared OpenSSL
dependencies. Windows also rejects unexpected Visual C++ runtime DLL imports.
This avoids accepting an environment variable as proof of static linkage.
OS libraries and certificate trust configuration remain platform requirements;
this is not a claim of fully static executables or universal default CA paths.

Local Linux static-link evidence uses OpenSSL 3.0.13 and binary
`eb932af009f7df85a43bab3c151e1b5b11d7da6c0323f8edeabbbab513b7f9de`:
no shared OpenSSL dependencies, positive encrypted smoke7, encrypted command20
and encrypted stream63 pass. The three pipe sentinels retain their separate
randomness/semantic category. An earlier `OPENSSL_STATIC=1`-only binary actually
depended on libssl/libcrypto shared objects and remains excluded from static
acceptance at artifacts/static-openssl-link-before. The native CI4
Windows/macOS results above were measured separately; none was inferred from
this older Linux binary.

The Linux upstream jobs archive the pinned Redis source, preserving original
assertions. Each feature build first runs the official CLI against the same
official server, then runs the candidate. Complete CLI counts are 91 for the
default build and 82 for actual TLS. The default job also requires all 20
cluster assertions. The upstream cluster suite excludes TLS, so there is no
invented encrypted cluster result. `tools/check-upstream-result.py` rejects
partial selections, missing counts, skips, exceptions, blockers, modified
assertions, nonzero status and timeouts, even if the log has a success trailer.
CI4's reference and candidate each passed complete default91, actualTLS82 and
default cluster20, with zero errors, exceptions, skips or timeouts. Independent
readback checked result fields and raw log counts. These are Linux original
suite assertions, not original suites on Windows/macOS or nondeterministic
server-output byte equality; their binaries differ from native package builds.

Actions and third-party source checkouts use full commit IDs; checkout does
not persist credentials. Jobs have read-only repository permission. Report
uploads select only upstream result JSON and stdout/stderr logs, excluding
source overlays, binaries and generated certificates/private keys.

Linux jobs collect a hash-bound producer record and create versioned CI archives
with source, Rust/dependency and explicit native notices. TLS inputs must have
exact dpkg ownership records, all associated with the same OpenSSL source
package/version; shared multiarch copyright owners are checked individually.
The source URL uses the source-package version, not a guessed library version.
The archive verifier checks every member, checksum and internal binding before
writing a fresh extraction. The extracted binary then passes native smoke5/7
from an empty directory, with its digest matched to the verified archive.
Only successful Linux jobs upload those explicit archives and producer reports.
They remain `not-accepted` CI artifacts, not an accepted compatibility release.

macOS and Windows archive publication remains gated on actual native notice
and linkage review. MSVC producer collection and packaging currently reject
missing reviewed static CRT provenance, even for a hand-written record. The
workflow does not create a release/tag. Project version0.1.0 remains separate
from the emulated Redis `--version` output. See
[release requirements](../tasks/release-0.1.0.md).

Windows jobs also run the bounded CRT inventory self-test and retain logical
notice/archive candidate metadata. The inventory never exports license contents
or physical installation paths. Candidate metadata and a static import check
do not prove the actual selected CRT archive set or redistribution terms;
Windows executable packaging remains gated on that separate review.
