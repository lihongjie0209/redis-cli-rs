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

Every native job also runs the five-case executable smoke under native Python:
exact pinned version/help, PING, quoted binary ECHO and binary stdin ECHO.
These verify complete plaintext loopback requests and raw output/status; the
TLS feature selects its own help digest and does not turn these into encrypted
tests. Snapshot executables stay within the job; only selected JSON and raw
stdout/stderr reports are uploaded. Existing local Linux and GNU Windows
smoke receipts do not establish the as-yet-unrun hosted matrix.

Linux uses the runner's packaged OpenSSL development libraries. macOS selects
Homebrew `openssl@3`. Windows builds OpenSSL 3.5.10 with the pinned vcpkg commit
`db20020a4860fff83f4345c0f67f24eba553b7d7`, using its static-library/dynamic-CRT
triplet. There is no new vendored Cargo feature. System/Homebrew library
versions can change between runs; actual versions and executable linkage must
be recorded before creating downloadable packages. Existing Linux OpenSSL
3.0.13 differential results do not transfer to these other library versions.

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

Executable archive creation, the full license/runtime bundle, native smoke
receipts and a verified publication workflow are still release work. The
current workflow does not upload incomplete executable bundles or create a
release/tag. The project version 0.1.0 remains separate from the emulated
Redis `--version` output. See [release requirements](../tasks/release-0.1.0.md).
