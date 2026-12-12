The independent byte differential suite is `tools/differential.py`.

Run `python3 tools/build-reference.py` first. Binaries and build provenance are
published at `/root/code/redis-cli-rs/artifacts/reference/`.

Reference self-test (required before candidate acceptance):

```
python3 tools/differential.py --reference /root/code/redis-cli-rs/artifacts/reference/redis-cli --candidate /root/code/redis-cli-rs/artifacts/reference/redis-cli --server /root/code/redis-cli-rs/artifacts/reference/redis-server --artifacts /tmp/rcli-self
```

Replace `--candidate` with `/root/code/redis-cli-rs/target/debug/redis-cli` after
integration. `--pty` attaches command stdout to a PTY (stderr remains separate;
stdin is piped); this is not full interactive terminal coverage. `--filter`
selects case names for regression-first reruns. Both timeout results always fail,
even if equal. Each case retains exact stdout/stderr and status, timeout, request
transcript or sorted key/DUMP state. No output normalization occurs.

Provenance: `docs/reference.json` pins the upstream source; `docs/coverage.md`
records CLI-only test migration mappings and all unmigrated declarations. Do not
copy server-engine tests and report them as CLI coverage. Minimize discovered
bugs into parser/input/formatter unit regressions before implementation fixes;
retain differential and integration verification. Pure rendering migration is
owned by the protocol agent; external fixtures here exercise every output mode.

Run original pinned Tcl assertions unchanged in a fresh archive overlay:

```
python3 tools/run-upstream-tests.py --candidate /path/to/redis-cli --server /path/to/redis-server --timeout 45 --baseport 22111 --artifacts /tmp/original-cli
```

`--suite cluster` selects `unit/cluster/cli`; `--single` can select another
original unit. Tcl 8.5+ and Git/tar must already be installed. No dependencies
are fetched, no assertion is edited, and no build/reference source is reused.
The disposable source overlay, stdout/stderr and manifest remain for inspection.
Timeout is a failure (exit124); cleanup targets only this runner's process group.
The manifest records exact binary hashes, Tcl invocation, source SHA and status.

`--only` on the upstream runner is repeatable and forwarded unchanged to Tcl.
For example, `--only '/Non-interactive non-TTY CLI:'` runs only matching original
scenarios; every skipped category remains unresolved. Exit status, exceptions,
selected names and skip counts are retained; a zero `[err]` count alone cannot
establish success when Tcl exits on an exception.

The four session integration probes from the input review are permanent:

```
python3 tools/session-regressions.py --reference /path/to/reference-cli --candidate /path/to/candidate --server /path/to/reference-server --artifacts /tmp/session-probes
```

Each new original-suite run snapshots the supplied CLI and server binaries,
then points overlay src/ symlinks at those snapshots. This keeps all Tcl child
invocations on one recorded build while the parent continues compiling. The
manifest records original paths, snapshot paths and matching content hashes.

TLS reference is optional and isolated:

```
python3 tools/build-reference.py --tls --output /absolute/shared/reference-tls
python3 tools/tls-regressions.py --reference /path/to/tls-reference-cli --candidate /path/to/tls-candidate-cli --server /path/to/tls-reference-server --artifacts /tmp/tls-run
```

TLS fixtures generate a one-day local certificate with OpenSSL, run only an owned
server, and compare exact stdout/stderr/status on stable PING/binary/identity/error
cases. They require no Tcl TLS package and do not replace original TLS suites.
Default reference binaries remain BUILD_TLS=no. TLS option support must be
reported separately for default and feature-enabled candidate builds.

Lua debugger tests use real isolated Redis servers and the identical script file:

```
python3 tools/ldb-regressions.py --reference /path/ref --candidate /path/candidate --server /path/server --category healthy --artifacts /tmp/ldb-run
```

`--category healthy` runs36 byte/status/state comparisons over asynchronous and
synchronous modes, TERM=dumb/xterm, list/print/eval/help/continue/abort/quit/EOF.
Both children explicitly inherit SIGPIPE ignored: the pinned C client otherwise
races a post-debug help probe on its closed connection. This controlled signal
fixture does not establish default-signal parity.

`--category restart` retains four separate semantic known-failure probes. The
pinned client aborts after its first run, with allocator-dependent diagnostic;
raw stderr and a separate `byte_equal` value are always retained. These semantic
checks never count as byte equality, and a successful Rust restart is still an
observable status/state mismatch against this pinned reference. No original
scripting server-engine suite is claimed migrated by these CLI tests.

Additional real diagnostics are explicitly semantic:

```
python3 tools/diagnostic-semantics.py --reference /path/ref --candidate /path/candidate --server /path/server --artifacts /tmp/diagnostic-semantic
```

Raw output remains retained. Intrinsic timing and SIGINT reports receive numeric
invariant checks; LRU uses actual stdout PTY, real Redis, sampled MONITOR250SET/
250GET batches and default SIGINT status. Vector tests use16 real vectors, actual
VEMB retrieval, nativeFP32 EF/TRUTH queries and threshold/unchanged-vector checks.
Time/PID-seeded rates and random payloads are not claimed byte equal. MONITOR
sampling is explicitly capped at800 records/2MB; it is not a full-wire transcript.

`tools/cluster-reconnect-regression.py` permanently retains the source-close-SCAN
cluster import failure probe, including repeated reference failures, exact raw
streams/status, empty database state and immutable hashes. Use a new artifact
directory and non-conflicting baseport. It remains a failure unless the entire
observed tuple matches; a successful candidate is not silently accepted.
