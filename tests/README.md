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
