# Native Mac original CLI result facts

`macos-cli-case-names.json` contains public **static test-name facts**, not raw
runtime logs or candidate-generated expectations. SHA256:
`4f093fece84577b2d88ac55efc48907190615f50da7d6de49293aee1bb56f058`.

The 91 ordered CLI names come from the original C reference in CI4 run
48991478456, job 150686903381, artifact 16624246760, source receipt
`ci-reference-cli/run-kq7fva3h`. Upstream pin is
`666220065b7cd5073fde6d176dbd278b510c263c`. Source stdout SHA256 is
`64bcf2c17190ea9d93184848f48075fca67f152b8ce5ac5b678369e28ef6e1f1`;
source CLI SHA256 is
`3dad1830e7ba210e3578784fd0a0354d611e83b3497ce5e32fc8f0c9178683ad`.
The JSON also records the source result and server hashes. Facts were reviewed
and extracted on 2026-12-13. All 91 strings are public, static upstream names;
no PIDs, credentials, auth values, payloads, environment dumps, private paths,
or unrelated log records were copied. Names mentioning AUTH describe tests,
without embedding authentication data.

The pinned `tests/support/server.tcl:59–108` adds a dynamic cleanup test at
line 89, guarded by non-external operation, live PID, no `skipleaks`, Darwin
`uname`, and accepted `leaks` tags. Cleanup runs at lines 884–891. Ten relevant
`start_server` blocks are recorded with source lines and their preceding core
case occurrence. The three reconnect cases kill/wait before restarting, with
the helper's dead-PID guard applicable to old processes. This is source-derived
coverage, not a rule that any arbitrary 101 passing records are acceptable.

Manual official native Mac run 48994755395 showed both architectures execute
all 91 names in the same order plus ten cleanup records. No ignore/skip/error
or exception markers occurred. The original exact-91 gate correctly rejected
101; that raw RED receipt remains unchanged and no Rust comparison ran.

`tools/check-macos-cli-result.py` preserves and counts all raw records. It
requires ordered core names, ten independently recognized cleanup records at
the source block boundaries, total 101, zero error/exception/skip/ignore, exact
original flags/pins and workflow metadata. PID values remain raw run data;
they are not compared across runs. It never rewrites streams or deduplicates
counts. Linux's generic 91-result gate is unchanged. Linux's recorded 91 names
classify as core-only, not a complete Mac result.

The checker can validate recorded JSON/logs offline on Linux; this is not
native runtime proof. Actual Mac/architecture/compiler identity remains the
workflow's responsibility. The new workflow requires checker/facts hash
bindings; historical recorded metadata can be audited without those newer
fields. No original assertions, selectors, source gates, or native tests are
weakened, and ten server-cleanup checks are not claimed as extra CLI coverage.
