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

This task launches the project; milestone 1 progress is not completion of full equivalence.
