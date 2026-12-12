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
