# Pinned CLI dictionary oracle (test only)

Run from any directory:

```sh
python3 tools/cluster-dict-oracle.py --source /root/code/redis \
  --output-dir /tmp/cluster-dict-evidence --smoke
# Omit --smoke to run the original 4,487 comparisons.
```

`--source` is a Git repository containing commit
`666220065b7cd5073fde6d176dbd278b510c263c`. Only `git archive` reads it;
working-tree files are neither compiled nor modified. Alternatively create
`git -C /root/code/redis archive --format=tar 666220065b7cd5073fde6d176dbd278b510c263c src > pinned-src.tar`
and pass `--source-archive pinned-src.tar`. The exact uncompressed archive SHA256
must be `0f4ede7f601a710922953c209506a7887ca371ced917b0553ffb5695ab01762f`.
No download or original-source build/write occurs. No upstream source is vendored
by this tool; upstream source retains its existing license notices in snapshots.

Each invocation creates a fresh `run-*` directory below the required output
parent. It retains the verified archive, read-only extracted source/module
snapshots, drivers, compiler commands/log, binary hashes/tool versions, framed
input/output, corpus identity, and per-case summary. Do not reuse or modify a run.
`--module` selects a later helper to compare; its hash is recorded separately
from the original module hash
`2ba25931abb3394003006685783a4f21d7e5d0e18d0d3118c9897f870db6e208`.
The candidate driver executes Rust `ordered_keys`, never C forwarding.

Dependencies: Linux 64-bit little-endian, Python with `Random.randbytes` and
`tarfile` data extraction filter (tested Python 3.11), Git when using `--source`,
GNU-compatible C compiler/linker supporting function/data sections, shared PIC
libraries and `--gc-sections`, libc development headers, and Rust supporting
edition 2024. `--cc` and `--rustc` override compiler executable names.
Build steps have 60-second deadlines; each oracle invocation has 40 seconds.
There are no network endpoints or background processes. Failures retain artifacts.

## Original evidence and unchanged behavior

Original script `/tmp/rcli-cluster-dict-diff.py` SHA256:
`215b5ad98d8272a73042071587161a85a55d4b3a5af3239b33ac2cd91ca62f47`.
Original run `/tmp/rcli-cluster-dict-diff/summary.json`: **4,487/4,487 exact**,
all frames equal and an independent second source process equal; 378 collision
keys. Full input SHA256:
`e9d619ea4c289360e6592ed67879ce12f720bda97159d385b69982e01e76de2f`.
The persisted generator preserves every original case, ordering, seed 666220065,
zero 16-byte SipHash seed, random calls and binary framing. It always regenerates
and verifies this full corpus digest, including in smoke mode. Smoke selects four
existing cases only; it does not add cases or replace full-run evidence.

Framing is a concatenation of cases: little-endian u32 key count, followed by
u32 byte length and raw bytes for each key; output uses the same layout for
ordered unique keys. C framing is native little-endian, explicitly platform gated.
NUL/nonUTF8/empty keys are preserved. Comparisons/assertions and source repeat
check are retained from the original script. First mismatch fails the run rather
than being skipped or normalized.

`oracle.c` is the unchanged original custom driver (SHA256
`7656845dbbd8e6b029249b7543e2ce992c1c3ac78e9a5639a674e65c776bc43a`).
It calls pinned `dictReplace`/`dictNext` using length-aware SDS callbacks equivalent
to redis-cli.c's clusterManagerDictType (hash around381/type4019), a dummy value
and assertion shim. CLI open_slots insertion/iteration is redis-cli.c:7103–7168.
The oracle links unchanged pinned dict.c/siphash.c/sds.c/zmalloc.c, without
REDIS_TEST, custom resize policy, or seed initialization. `siphash.so` is used only
for choosing the original deterministic colliding inputs. The Rust driver is the
original `/tmp/rcli-cluster-dict-driver.rs`, with only the module path changed to
the isolated snapshot. Existing source-derived hash/expansion/collision unit
vectors remain in `src/cluster_dict.rs`; this task does not alter them.

Scope remains insertion/replacement followed by stable iteration on the pinned
64-bit implementation. No deletion/shrink/concurrent mutation, 32-bit layout,
OOM or extreme allocation behavior is claimed. This harness is not full CLI or
repair coverage; those fixtures remain independent.
