# Compatibility acceptance

Reference is pinned to the exact source commit and build configuration in reference.json, not a moving latest release. First target is Linux/WSL, C locale, controlled environment; other OSes/build variants remain explicit matrix dimensions.

The end goal includes every CLI option, argument precedence, malformed input, stdin and binary data, interactive PTY/history/completion/configuration, RESP2/3, output formats, authentication/TLS, cluster redirection and management, Lua debugging, pipe, replication/RDB and all diagnostic/statistical modes. Staging implementation does not reduce the final scope.

For deterministic cases compare raw stdout bytes, raw stderr bytes, exit status/signals and relevant server state. No whitespace stripping, JSON parsing or output normalization. Use deterministic RESP fixture servers for protocol/render checks, isolated real servers for behavior, and PTYs for interactive behavior. Match relevant environment, build features and input for both programs.

Timestamps, random sampling, ephemeral addresses, timing and server identifiers require deterministic control where possible. If impossible, report semantic validation separately; never label it byte-equality. TLS and build-specific help require a matching build matrix. Reference version/build metadata is part of compatibility and must be explicitly handled.

A passing milestone is only acceptance of its enumerated cases. Full compatibility requires the entire ledger to be implemented and verified, no unreviewed skips or expected failures, plus upstream CLI/cluster regression suites, adversarial fixtures and release-platform checks. Finite tests are evidence, not a proof of equivalence for all possible inputs.

Parent reviews code, runs checks and differential tests, records gaps, then accepts commits. Testing agent must not change expected results to conceal candidate defects.

## Upstream test migration

Track redis-cli.tcl, cluster/cli.tcl, CLI support helpers, hint suite, and relevant hiredis SDS/parser tests. Preserve test-name-to-Rust-case mapping and exact source commit. Reuse upstream Tcl suites by parameterizing executable paths where practical; migrate deterministic logic into Rust unit tests. Keep expensive tests for effects only observable externally. A failure fix includes its smallest unit regression whenever possible, then a differential case.
