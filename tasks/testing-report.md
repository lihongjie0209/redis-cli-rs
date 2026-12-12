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
