# redis-cli-rs

Rust implementation targeting identical arguments, input/output bytes, exit status and observable server effects to the pinned official Redis CLI. **In development: full compatibility has not been achieved.**

The executable is named `redis-cli`. Use an explicit path to distinguish the Rust candidate from the official reference. The implementation does not invoke the official CLI or hiredis.

```sh
cargo build --locked --target-dir target
./target/debug/redis-cli -h 127.0.0.1 -p 6379 PING
cargo test --locked --target-dir target
cargo clippy --all-targets --all-features --locked --target-dir target -- -D warnings
python3 -m unittest discover -s tests -p 'test_*.py' -v
```

Build the pinned reference with `python3 tools/build-reference.py`, then compare:

```sh
python3 tools/differential.py \
  --reference artifacts/reference/redis-cli \
  --candidate target/debug/redis-cli \
  --server artifacts/reference/redis-server \
  --artifacts artifacts/differential
```

Repeat with `--pty` for command stdout attached to a terminal; that does not cover a fully interactive stdin terminal. Always validate the harness against the official reference itself before accepting a candidate run. Tests compare bytes without normalization and retain transcripts, process results and server-state evidence.

Current foundations include byte-safe RESP2/3, standard/raw/CSV/JSON/quoted-JSON output, a subset of CLI switches and URI/auth handling, persistent ordinary commands and piped REPL, and basic cluster redirection. Tests migrate upstream quote, URI, reply formatting and hiredis parser assertions with provenance. Partial coverage is not support for all edge cases.

Open work includes full interactive editing/history/hints/preferences/signals, TLS and platform/build variants, connection and retry edge cases, all diagnostic tools, pipe, replication/RDB, Lua debugging, cluster management, exact parser acceptance limits and remaining upstream regressions. See [compatibility rules](docs/compatibility.md), [coverage ledger](docs/coverage.md), [project coordination](tasks/project.md), and [agent reports](tasks/).

This is a local Git repository with no remote configured. Publication and licensing are undecided (`publish = false`). Upstream text fixtures carry upstream provenance; this repository does not grant a new license to that material.

To run the original upstream CLI integration assertions in a disposable source overlay:

```sh
python3 tools/run-upstream-tests.py \
  --candidate target/debug/redis-cli \
  --server artifacts/reference/redis-server \
  --timeout 180 --artifacts artifacts/upstream
```

This suite currently exposes unsupported interactive behavior and is not passing. The wrapper retains original assertions, a manifest and logs, and terminates only its own process group at the deadline. `--suite cluster` selects the original cluster CLI suite; it remains unvalidated.
