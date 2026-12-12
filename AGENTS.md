# Project instructions

Goal: a Rust redis-cli with identical arguments, stdin, stdout, stderr, exit status and observable server effects to the pinned upstream reference. Do not claim full compatibility from a partial suite.

All branches use lowercase. Each agent works in its assigned HERDR worktree, edits only owned files, commits its work, and reports progress/blockers to parent. No silent completion. Do not merge other branches yourself. Parent integrates and accepts.

Reference source: /root/code/redis at commit 666220065 (resolve full SHA from docs/reference.json). Do not modify this source checkout. Build reference from an isolated copy under .reference. Never delegate candidate functionality to official redis-cli, hiredis, or a subprocess wrapper. Implementation must execute in Rust. Do not silently accept unsupported options. Record every gap.

Byte compatibility includes NUL/non-UTF8 values, exact newlines, TTY vs redirected behavior, stdout vs stderr and exit codes. Do not normalize outputs or skip failing comparisons. Nondeterministic behavior requires controlled fixtures or separately documented semantic checks, not a claim of byte equality.

Use std-only foundations initially; coordinate dependency changes with parent. Avoid panics on user/network input. Run cargo fmt, cargo test, cargo clippy --all-targets --all-features --locked -- -D warnings. Tests must have deadlines and clean up only processes they own.

Report through tasks/<role>-report.md with completed work, commands/results, known gaps, commit SHA and blockers. Parent polls reports and git status. Task completion means report then wait for parent instructions.

The user selected AGPL-3.0-only; retain LICENSE, NOTICE and all third-party provenance. publish=false concerns Cargo registry publication. Public GitHub/0.1.0 publication is requested after compatibility acceptance; do not copy upstream generated documentation wholesale without review.

Migrate relevant upstream unit/integration scenarios and assertions with source commit/path/test-name provenance. Maintain migrated/unmigrated inventory. Every discovered bug should first receive a small unit regression when its behavior can be isolated, followed by differential/integration coverage. Network/PTY/cluster/replication bugs still need integration tests. Do not replace exact assertions with weaker checks.
