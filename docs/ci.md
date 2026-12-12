# Native CI and release preparation

`.github/workflows/ci.yml` defines the planned GitHub validation. It has not
run on GitHub yet; local syntax validation is not a hosted-run receipt.

The native matrix tests and builds optimized executables with Rust 1.96.0:

| Runner | Target | Feature sets |
| --- | --- | --- |
| Ubuntu 22.04 | x86_64-unknown-linux-gnu | default, tls |
| Ubuntu 24.04 ARM | aarch64-unknown-linux-gnu | default, tls |
| macOS 15 Intel | x86_64-apple-darwin | default, tls |
| macOS 15 ARM | aarch64-apple-darwin | default, tls |
| Windows 2025 | x86_64-pc-windows-msvc | default, tls |

These are requested validation dimensions, not a declaration of supported
behavior. Cross-platform rendering, signals, assertions, paths and network
errors remain subject to the compatibility ledger. Windows GNU has separate
local execution evidence; it does not establish MSVC behavior.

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
handled separately below. Existing local Linux and GNU Windows
smoke receipts do not establish the as-yet-unrun hosted matrix.

Linux statically links the runner's packaged OpenSSL archives, with explicit
library/include directories to prevent pkg-config selecting shared libraries.
macOS statically selects Homebrew `openssl@3`. Windows builds OpenSSL 3.5.10
with pinned vcpkg commit `db20020a4860fff83f4345c0f67f24eba553b7d7`, using its
static-library/static-CRT triplet and matching Rust CRT setting. There is no
new vendored Cargo feature. System/Homebrew library
versions can change between runs; actual versions and executable linkage must
be recorded before creating downloadable packages. Existing Linux OpenSSL
3.0.13 differential results do not transfer to these other library versions.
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
acceptance at artifacts/static-openssl-link-before. No Windows/macOS static
link or runtime result has been inferred from the Linux result.

The Linux upstream jobs archive the pinned Redis source, preserving original
assertions. Each feature build first runs the official CLI against the same
official server, then runs the candidate. Complete CLI counts are 91 for the
default build and 82 for actual TLS. The default job also requires all 20
cluster assertions. The upstream cluster suite excludes TLS, so there is no
invented encrypted cluster result. `tools/check-upstream-result.py` rejects
partial selections, missing counts, skips, exceptions, blockers, modified
assertions, nonzero status and timeouts, even if the log has a success trailer.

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
