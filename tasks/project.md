# Project coordination

Parent repository: /root/code/redis-cli-rs, main branch.
HERDR parent workspace: wBG.

| Role | Agent | Branch | Worktree | Workspace |
|---|---|---|---|---|
| Protocol and formatting | rcli-protocol | protocol | /root/code/redis-cli-rs-protocol | wBH |
| Arguments and input | rcli-input | input | /root/code/redis-cli-rs-input | wBJ |
| Independent testing | rcli-testing | testing | /root/code/redis-cli-rs-testing | wBK |

Parent owns integration, transport, session behavior, architecture, task acceptance, compatibility gaps and release decision. All tasks remain open until independent tests and parent review pass. User requires upstream unit/integration test migration and unit-first bug regressions.

## Milestones (all required for final parity)

1. Foundation: byte protocol, argument/input semantics, output formats, differential runner, pinned reference, ordinary commands and piped REPL.
2. Connection/session: TLS build matrix, auth variants, reconnect and state recovery, all input/output switches, scripts and error cases.
3. Interactive: PTY, line editing, history, hints/completion, rc preferences, terminal/signal behavior, migrated hint suite.
4. Tools: scan/stat/latency/key analysis, pipe, replication/RDB/functions, Lua debugger.
5. Cluster: redirect edge cases, all management subcommands, failures and recovery, upstream CLI cluster suites.
6. Release acceptance: full option/scenario ledger, all supported platforms/builds, upstream suites, fuzz/adversarial differential tests, zero unexplained discrepancies.

All feature families now have implementation paths. Final acceptance remains open: finite passing suites do not establish full equivalence.

## Active full-replication round

User goal remains active until every CLI feature is reproduced. Current ownership: parent integrates and fixes args/session/tool behavior; rcli-protocol owns ordinary latency diagnostics and extra diagnostic fidelity; rcli-input owns the complete option/stdio differential audit; rcli-testing owns independent original suites and retained byte/state/signal fixtures. Agents synchronize main before work and commit owned files separately.

Latest integrated fidelity fixes include immediate argument warnings before fatal errors or blocking input, TLS-specific cluster usage, C stdio password prefetch versus raw -x/-X/pipe reads, inherited SIGPIPE policy, repeated-command microsecond truncation/wrap, and scan cursor prefix/graceful interruption. New findings receive a unit regression first when their behavior can be tested locally, then an independent process comparison.

Remaining observed differences include Lua debugger restart and cluster import source-reconnect behavior where the pinned C build crashes, plus newly audited retry/error and platform/build paths. No safe-success substitute is accepted as exact parity. Nondeterministic upstream crash messages/races retain separate raw evidence. See the coverage ledger and individual reports for exact build hashes and scenario scope.

libc, optional OpenSSL, HDR histogram and serde_json support syscalls/TLS/statistics/metadata; production code never invokes the official CLI or hiredis. Milestone pass counts are evidence only, never a reduced final objective.
