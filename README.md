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

Provide a local Redis checkout containing the commit pinned in `docs/reference.json`; these tools do not fetch or install it. Set `--source /path/to/redis` for a new checkout. Omitting `--source` retains the historical `/root/code/redis` default. The provenance file is unchanged.

Build the pinned reference with `python3 tools/build-reference.py --source /path/to/redis`, then compare:

```sh
python3 tools/differential.py \
  --reference artifacts/reference/redis-cli \
  --candidate target/debug/redis-cli \
  --server artifacts/reference/redis-server \
  --artifacts artifacts/differential
```

Repeat with `--pty` for command stdout attached to a terminal; that does not cover a fully interactive stdin terminal. Always validate the harness against the official reference itself before accepting a candidate run. Tests compare bytes without normalization and retain transcripts, process results and server-state evidence.

Implemented families include RESP2/3 and all output formats, binary arguments and URI/authentication, interactive editing/history/search/hints/preferences, TLS (optional feature), cluster routing and management, scan/key analysis, latency and diagnostic modes, pipe, replication/RDB/functions transfer, and Lua debugging. The option audit exercises all 105 pinned upstream option spellings in both build variants. Implemented paths still require edge-case validation.

Retained original upstream results include one immutable default build passing all 91 CLI integration scenarios, cluster CLI 20/20, TLS integration 82/82, and CLI-specific TLS identity/shutdown 13/13. These results belong to the recorded binary hashes; they do not establish parity for every input or later build. The [coverage ledger](docs/coverage.md) records test scope and evidence.

Open differences include upstream crash behavior during Lua debugger restart and cluster import reconnection, plus ongoing malformed-input, input-buffering, signal, retry and platform/build audits. Exact compatibility has not been accepted. See [compatibility rules](docs/compatibility.md), [project coordination](tasks/project.md), and [agent reports](tasks/).

Build TLS separately:

```sh
cargo build --locked --features tls --target-dir target-tls
```

This is a local Git repository with no remote configured. The [native CI configuration](docs/ci.md) is prepared but has not run on GitHub. A public repository, downloadable platform executables and a 0.1.0 release are requested after acceptance; see [release work](tasks/release-0.1.0.md). The project uses [AGPL-3.0-only](LICENSE), with upstream component notices preserved in [NOTICE](NOTICE) and [licenses/upstream](licenses/upstream). Cargo registry publication remains disabled (`publish = false`).

To run the original upstream CLI integration assertions in a disposable source overlay:

```sh
python3 tools/run-upstream-tests.py \
  --source /path/to/redis \
  --candidate target/debug/redis-cli \
  --server artifacts/reference/redis-server \
  --timeout 180 --artifacts artifacts/upstream
```

The wrapper retains original assertions, a manifest and logs, and terminates only its own process group at the deadline. `--suite cluster` selects the cluster CLI suite; `--tls` enables TLS suites. Each new result must retain the exact candidate binary hash and scope.

`tools/cluster-id-queries.py` also accepts `--source /path/to/redis` for its pinned source-function evidence. New run manifests record the resolved selected checkout and commit.
