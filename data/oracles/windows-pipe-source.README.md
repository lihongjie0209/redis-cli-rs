# Plain pipe source oracle

`windows-pipe-source.json` is the **unchanged original receipt**, recorded on
2026-12-12 and accepted before any Windows candidate run. SHA256:
`d4567dbbf8db38d1f0b7de152d73120f9ac693b5bd5eeb5bb2b1fc4499c32b88`.
It was copied byte for byte from `/tmp/rcli-windows-pipe-source/summary.json`;
no metadata, output, random marker, PID, or timing was rewritten.

Provenance:

- Redis source: `666220065b7cd5073fde6d176dbd278b510c263c`.
- Isolated Linux C reference binary SHA256:
  `295ffaf0bcb64dccdd61023f8b9bf7ccbc1efea269e1db61bb12c5d5f62336cb`.
- Test tool `tools/windows-pipe-regressions.py` SHA256:
  `c03e037582394856f8f7600c96c5bd071f70c9a47156f3195bfa93bacbbe21b4`.
- Source behavior: pinned `src/redis-cli.c:9632–9783` (`pipeMode`) and
  `src/ae.c` (`aeWait`). Binary build provenance is in `docs/reference.json`.
- Original invocation: `python3 tools/windows-pipe-regressions.py --source-only
  --reference /root/code/redis-cli-rs/artifacts/reference/redis-cli
  --artifacts /tmp/rcli-windows-pipe-source`.

Both `buffered-eof` and `delayed-marker` have valid source and repeat results,
all source assertions true, and equal deterministic stdout/stderr/status.
The first expects status 1 and `ERR owned\n`; the second expects status 0 and
the complete last-reply summary after a 1.4-second peer delay. Both require
client EOF, not reset. These are controlled fake PING/ECHO peers, not engine
coverage or a native Windows C reference.

The raw 20-byte ECHO markers remain opaque sentinels. Their command/response
framing and length are checked; marker values, process IDs, monotonic timing,
and elapsed time are **not** deterministic cross-process byte expectations.
No Rust candidate generated these expectations. Do not normalize the receipt
or weaken the consuming tool's strict comparisons.

All fields were reviewed before copying: public source/binary/tool hashes,
public runtime path `/usr/bin/python3`, owned PIDs and timing, fake commands and
responses, booleans and assertions. There are no auth values, keys, environment
dumps, private paths, TLS material, or unrelated records. This receipt permits
bounded CI consumption with the existing source-summary hash guard; it does
not authorize release, payload distribution, or changes to privacy gates.
