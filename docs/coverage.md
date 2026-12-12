# CLI coverage ledger

Reference: `666220065b7cd5073fde6d176dbd278b510c263c`. Source: `/root/code/redis` (read-only).

This is an inventory, not a full compatibility claim. Every row starts as a gap unless a concrete test mapping is listed. TLS is disabled in this reference build; TLS arguments and rejection behavior still require coverage.

## Complete literal options inventory

Extracted from all option literals in pinned `src/redis-cli.c`, including undocumented aliases and cluster-manager flags. A listed flag may be compile-time gated; presence does not imply support in the Rust candidate.

| Option | Validation status |
|---|---|
| `--askpass` | GAP: no executable differential coverage yet |
| `--bigkeys` | GAP: no executable differential coverage yet |
| `--cacert` | GAP: no executable differential coverage yet |
| `--cacertdir` | GAP: no executable differential coverage yet |
| `--cert` | GAP: no executable differential coverage yet |
| `--cluster` | GAP: no executable differential coverage yet |
| `--cluster-copy` | GAP: no executable differential coverage yet |
| `--cluster-fix-with-unreachable-masters` | GAP: no executable differential coverage yet |
| `--cluster-from` | GAP: no executable differential coverage yet |
| `--cluster-from-askpass` | GAP: no executable differential coverage yet |
| `--cluster-from-pass` | GAP: no executable differential coverage yet |
| `--cluster-from-user` | GAP: no executable differential coverage yet |
| `--cluster-master-id` | GAP: no executable differential coverage yet |
| `--cluster-only-masters` | GAP: no executable differential coverage yet |
| `--cluster-only-replicas` | GAP: no executable differential coverage yet |
| `--cluster-pipeline` | GAP: no executable differential coverage yet |
| `--cluster-replace` | GAP: no executable differential coverage yet |
| `--cluster-replicas` | GAP: no executable differential coverage yet |
| `--cluster-search-multiple-owners` | GAP: no executable differential coverage yet |
| `--cluster-simulate` | GAP: no executable differential coverage yet |
| `--cluster-slave` | GAP: no executable differential coverage yet |
| `--cluster-slots` | GAP: no executable differential coverage yet |
| `--cluster-threshold` | GAP: no executable differential coverage yet |
| `--cluster-timeout` | GAP: no executable differential coverage yet |
| `--cluster-to` | GAP: no executable differential coverage yet |
| `--cluster-use-empty-masters` | GAP: no executable differential coverage yet |
| `--cluster-weight` | GAP: no executable differential coverage yet |
| `--cluster-yes` | GAP: no executable differential coverage yet |
| `--count` | GAP: no executable differential coverage yet |
| `--csv` | Partial differential cases; edge cases remain gaps |
| `--cursor` | GAP: no executable differential coverage yet |
| `--eval` | GAP: no executable differential coverage yet |
| `--functions-rdb` | GAP: no executable differential coverage yet |
| `--help` | Partial differential cases; edge cases remain gaps |
| `--hotkeys` | GAP: no executable differential coverage yet |
| `--insecure` | GAP: no executable differential coverage yet |
| `--intrinsic-latency` | GAP: no executable differential coverage yet |
| `--json` | Partial differential cases; edge cases remain gaps |
| `--key` | GAP: no executable differential coverage yet |
| `--keystats` | GAP: no executable differential coverage yet |
| `--keystats-samples` | GAP: no executable differential coverage yet |
| `--latency` | GAP: no executable differential coverage yet |
| `--latency-dist` | GAP: no executable differential coverage yet |
| `--latency-history` | GAP: no executable differential coverage yet |
| `--latency-percentiles` | GAP: no executable differential coverage yet |
| `--ldb` | GAP: no executable differential coverage yet |
| `--ldb-sync-mode` | GAP: no executable differential coverage yet |
| `--lru-test` | GAP: no executable differential coverage yet |
| `--memkeys` | GAP: no executable differential coverage yet |
| `--memkeys-samples` | GAP: no executable differential coverage yet |
| `--mono` | GAP: no executable differential coverage yet |
| `--name` | GAP: no executable differential coverage yet |
| `--no-auth-warning` | GAP: no executable differential coverage yet |
| `--no-raw` | Partial differential cases; edge cases remain gaps |
| `--no-verify-hostname` | GAP: no executable differential coverage yet |
| `--pass` | GAP: no executable differential coverage yet |
| `--pattern` | GAP: no executable differential coverage yet |
| `--pipe` | GAP: no executable differential coverage yet |
| `--pipe-timeout` | GAP: no executable differential coverage yet |
| `--quoted-input` | Partial differential cases; edge cases remain gaps |
| `--quoted-json` | Partial differential cases; edge cases remain gaps |
| `--quoted-pattern` | GAP: no executable differential coverage yet |
| `--raw` | Partial differential cases; edge cases remain gaps |
| `--rdb` | GAP: no executable differential coverage yet |
| `--replica` | GAP: no executable differential coverage yet |
| `--scan` | GAP: no executable differential coverage yet |
| `--show-pushes` | GAP: no executable differential coverage yet |
| `--slave` | GAP: no executable differential coverage yet |
| `--sni` | GAP: no executable differential coverage yet |
| `--stat` | GAP: no executable differential coverage yet |
| `--tls` | GAP: no executable differential coverage yet |
| `--tls-ciphers` | GAP: no executable differential coverage yet |
| `--tls-ciphersuites` | GAP: no executable differential coverage yet |
| `--tls-expected-peer-name` | GAP: no executable differential coverage yet |
| `--tls-groups` | GAP: no executable differential coverage yet |
| `--top` | GAP: no executable differential coverage yet |
| `--user` | GAP: no executable differential coverage yet |
| `--verbose` | GAP: no executable differential coverage yet |
| `--version` | Partial differential cases; edge cases remain gaps |
| `--vset-recall` | GAP: no executable differential coverage yet |
| `--vset-recall-count` | GAP: no executable differential coverage yet |
| `--vset-recall-ef` | GAP: no executable differential coverage yet |
| `--vset-recall-ele` | GAP: no executable differential coverage yet |
| `-2` | GAP: no executable differential coverage yet |
| `-3` | GAP: no executable differential coverage yet |
| `-4` | GAP: no executable differential coverage yet |
| `-6` | GAP: no executable differential coverage yet |
| `-D` | Partial differential cases; edge cases remain gaps |
| `-X` | Partial differential cases; edge cases remain gaps |
| `-a` | GAP: no executable differential coverage yet |
| `-c` | GAP: no executable differential coverage yet |
| `-d` | Partial differential cases; edge cases remain gaps |
| `-e` | GAP: no executable differential coverage yet |
| `-h` | Partial differential cases; edge cases remain gaps |
| `-i` | GAP: no executable differential coverage yet |
| `-n` | GAP: no executable differential coverage yet |
| `-p` | Partial differential cases; edge cases remain gaps |
| `-r` | Partial differential cases; edge cases remain gaps |
| `-s` | Partial differential cases; edge cases remain gaps |
| `-t` | GAP: no executable differential coverage yet |
| `-u` | GAP: no executable differential coverage yet |
| `-v` | GAP: no executable differential coverage yet |
| `-x` | Partial differential cases; edge cases remain gaps |

## Modes and behavioral gaps

| Mode | Status |
|---|---|
| Redirected command / binary arguments / stdin -x and -X | Executable partial coverage |
| Standard/raw/CSV/JSON/quoted JSON/custom delimiters | Every deterministic fixture reply across every mode |
| Command stdout PTY with separate stderr | `--pty` entry point; stdin is a pipe |
| Fully interactive stdin PTY, hints, completion, history, signals | GAP |
| Real isolated Redis / sorted key+DUMP state | Executable partial coverage; other state effects GAP |
| AUTH/ACL/URI/RESP negotiation/reconnect | GAP (fixture supports handshake, not assertions for every path) |
| Cluster redirect and cluster manager | GAP: requires isolated multi-node topology |
| Scan, bigkeys, memkeys, keystats, hotkeys | GAP |
| Latency, stat, replica, RDB, functions-RDB, pipe, LDB/eval | GAP; nondeterminism requires semantic assertions |
| Pubsub/tracking pushes | Deterministic push fixture only; asynchronous ordering GAP |
| Malformed protocol/connection errors/timeouts | GAP |

## Upstream migration inventory

Read the pinned integration, cluster, support and hint files. The support helper strips trailing newlines; this harness preserves them. No server-engine tests count as CLI coverage. Pure rendering assertions are being migrated by the protocol agent; these external tests remain independent.

Integration mappings: lines 378–393 → `real-repl-quotes`, `real-repl-invalid`, `real-repl-adjacent`; lines 496–510 and 607–621 → `real-stdin-binary`, `real-stdin-tag`; lines 587–594 → `real-quoted-input`. These are adaptations to raw byte and server-state checks, not claims that each original Tcl assertion was ported verbatim.

Every upstream declaration below remains unmigrated unless explicitly mapped above. Loop-generated variants also remain gaps; listing declarations is not a count of runtime tests.

| Source:line | Upstream declaration | Status |
|---|---|---|
| `tests/integration/redis-cli.tcl:108` | test "Interactive CLI: $name" $code | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:115` | test "Interactive non-TTY CLI: $name" $code | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:172` | test "Non-interactive non-TTY CLI: $name" $code | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:178` | test "Non-interactive TTY CLI: $name" $code | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:569` | "SET foo bar" "-ASK 12182 127.0.0.1:$port2" &] | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:571` | "ASKING" "+OK" \ | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:572` | "SET foo bar" "+OK" &] | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:712` | ":0\n" ":0\n" ":0\n"]] | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:722` | "INFO SERVER" [string range $info 0 end-1] \ | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:723` | "COMMAND" [string range $command_reply 0 end-1]] | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:897` | "COMMAND DOCS" $reply &] | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:950` | test "redis-cli survives malformed COMMAND DOCS reply ($mode)" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:958` | test "redis-cli parses well-formed COMMAND DOCS with subcommands" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:965` | test "redis-cli survives an odd-length HELLO 3 reply" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:973` | "HELLO 3" [string range $hello 0 end-1] "PING" "+PONG" &] | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:985` | test "redis-cli bounds hostile legacy help entries and arities" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1050` | test "Dumping an RDB - functions only: $functions_only" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1063` | test "Scan mode" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1101` | test "Connecting as a replica" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1112` | test "Piping raw protocol" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1144` | test "Options -X with illegal argument" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1152` | test "DUMP RESTORE with -x option" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1166` | test "DUMP RESTORE with -X option" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1180` | test "Send eval command by using --eval option" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1210` | test "key size analysis does not alter key LRU metadata" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1224` | test "key analysis modes do not alter key LFU metadata" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1246` | test "key size analysis continues when CLIENT NO-TOUCH is unavailable" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1345` | test "keystats exits before scanning an empty database" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1354` | test "keystats reports when no keys match the pattern" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1367` | test "keystats reports when no keys match the pattern after a cursor" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1378` | test "keystats still reports statistics when a pattern matches" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1391` | test "keystats clears live no-match statistics (interrupted: $interrupt, resumed: $resumed)" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1430` | test "keystats reports interrupted no-match scans without terminal escapes" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1443` | test "keystats interruption with sampled keys still reports statistics (options: $options)" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1460` | test "bigkeys reports native bitmap cardinality" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1478` | test "keystats reports native bitmap cardinality" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1495` | test "bigkeys and keystats report a zero-cardinality native bitmap" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1515` | test "bigkeys reports a zero-size key as the biggest key of its type" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1539` | test "redis-cli -u with empty username falls back to legacy AUTH" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1545` | test "redis-cli -u with explicit username uses ACL AUTH" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1551` | test "redis-cli -u after -a overrides auth without leaking" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1560` | test "redis-cli -u after --user overrides user without leaking" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1567` | test "redis-cli -u with explicit empty username clears stale --user" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1578` | test "redis-cli -u with empty userinfo overrides previously set -a" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1606` | test "redis-cli -u with empty userinfo skips AUTH" { | GAP / see mappings above |
| `tests/integration/redis-cli.tcl:1612` | test "redis-cli -u with empty password skips AUTH" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:31` | test {Create 3 node cluster} { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:46` | test "Run blocking command on cluster node3" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:58` | test "Perform a Resharding" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:65` | test "Verify command got unblocked after resharding" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:75` | test "Wait for cluster to be stable" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:93` | test "use previous hostip in \"cluster-preferred-endpoint-type unknown-endpoint\" mode" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:110` | test "Sanity test push cmd after resharding" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:130` | test "Run blocking command again on cluster node1" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:143` | test "Kill a cluster node and wait for fail state" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:155` | test "Verify command got unblocked after cluster failure" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:169` | test {redis-cli --cluster check accepts bracketed IPv6 address} { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:187` | test {Functions are added to new node on redis-cli cluster add-node} { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:247` | test {Migrate the last slot away from a node using redis-cli} { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:356` | test {Rebalance without --user and without -a should succeed} { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:372` | test {Rebalance with --user but no -a should not CROSSSLOT} { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:392` | test {Rebalance with --user and -a should succeed} { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:425` | test "redis-cli -4 --cluster create using $ip_or_localhost with cluster-port" { | GAP / see mappings above |
| `tests/unit/cluster/cli.tcl:445` | test "redis-cli -4 --cluster add-node using $ip_or_localhost with cluster-port" { | GAP / see mappings above |
| `tests/support/cli.tcl:1` | proc rediscli_tls_config {testsdir} { | GAP / see mappings above |
| `tests/support/cli.tcl:15` | proc rediscli {host port {opts {}}} { | GAP / see mappings above |
| `tests/support/cli.tcl:23` | proc rediscli_unixsocket {unixsocket {opts {}}} { | GAP / see mappings above |
| `tests/support/cli.tcl:29` | proc rediscli_exec {level args} { | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:5` | "GET " "key" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:6` | "GET abc " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:9` | "DECRBY xyz 2 " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:10` | "DECRBY xyz " "decrement" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:11` | "DECRBY " "key decrement" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:14` | "LPOP key " "[count]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:15` | "LPOP key 3 " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:18` | "XRANGE " "key start end [COUNT count]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:19` | "XRANGE k 4 2 " "[COUNT count]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:20` | "XRANGE k 4 2 COU" "[COUNT count]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:21` | "XRANGE k 4 2 COUNT" "[COUNT count]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:22` | "XRANGE k 4 2 COUNT " "count" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:25` | "BITFIELD_RO k " "[GET encoding offset [GET encoding offset ...]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:26` | "BITFIELD_RO k GE" "[GET encoding offset [GET encoding offset ...]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:27` | "BITFIELD_RO k GET" "[GET encoding offset [GET encoding offset ...]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:29` | "BITFIELD_RO k GET " "encoding offset [GET encoding offset ...]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:30` | "BITFIELD_RO k GET xyz " "offset [GET encoding offset ...]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:31` | "BITFIELD_RO k GET xyz 12 " "[GET encoding offset ...]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:32` | "BITFIELD_RO k GET xyz 12 GET " "encoding offset [GET encoding offset ...]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:33` | "BITFIELD_RO k GET enc1 12 GET enc2 " "offset [GET encoding offset ...]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:34` | "BITFIELD_RO k GET enc1 12 GET enc2 34 " "[GET encoding offset ...]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:37` | "CONFIG SET param " "value [parameter value ...]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:38` | "CONFIG SET param val " "[parameter value ...]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:39` | "CONFIG SET param val param2 val2 " "[parameter value ...]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:42` | "ZRANDMEMBER k " "[count [WITHSCORES]]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:43` | "ZRANDMEMBER k 3 " "[WITHSCORES]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:44` | "ZRANDMEMBER k 3 WI" "[WITHSCORES]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:45` | "ZRANDMEMBER k 3 WITHSCORES " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:47` | "ZRANDMEMBER k cnt " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:50` | "MGET " "key [key ...]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:51` | "MGET k " "[key ...]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:52` | "MGET k k " "[key ...]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:55` | "SCAN 2 MATCH " "pattern [COUNT count] [TYPE type]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:56` | "SCAN 2 COUNT " "count [MATCH pattern] [TYPE type]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:59` | "BLMOVE src dst LEFT " "LEFT\|RIGHT timeout" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:62` | "ZRANGE k 1 2 " "[BYSCORE\|BYLEX] [REV] [LIMIT offset count] [WITHSCORES]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:63` | "ZRANGE k 1 2 bylex " "[REV] [LIMIT offset count] [WITHSCORES]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:64` | "ZRANGE k 1 2 bylex rev " "[LIMIT offset count] [WITHSCORES]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:65` | "ZRANGE k 1 2 limit 2 4 " "[BYSCORE\|BYLEX] [REV] [WITHSCORES]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:66` | "ZRANGE k 1 2 bylex rev limit 2 4 WITHSCORES " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:67` | "ZRANGE k 1 2 rev " "[BYSCORE\|BYLEX] [LIMIT offset count] [WITHSCORES]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:68` | "ZRANGE k 1 2 WITHSCORES " "[BYSCORE\|BYLEX] [REV] [LIMIT offset count]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:71` | "SET key value " "[NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET] [EX seconds\|PX milliseconds\|EXAT unix-time-seconds\|PXAT unix-time-milliseconds\|KEEPTTL]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:72` | "SET key value EX" "[NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET] [EX seconds\|PX milliseconds\|EXAT unix-time-seconds\|PXAT unix-time-milliseconds\|KEEPTTL]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:73` | "SET key value EX " "seconds [NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:74` | "SET key value EX 23 " "[NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:75` | "SET key value EXAT" "[NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET] [EX seconds\|PX milliseconds\|EXAT unix-time-seconds\|PXAT unix-time-milliseconds\|KEEPTTL]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:76` | "SET key value EXAT " "unix-time-seconds [NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:77` | "SET key value PX" "[NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET] [EX seconds\|PX milliseconds\|EXAT unix-time-seconds\|PXAT unix-time-milliseconds\|KEEPTTL]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:78` | "SET key value PX " "milliseconds [NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:79` | "SET key value PXAT" "[NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET] [EX seconds\|PX milliseconds\|EXAT unix-time-seconds\|PXAT unix-time-milliseconds\|KEEPTTL]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:80` | "SET key value PXAT " "unix-time-milliseconds [NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:81` | "SET key value KEEPTTL " "[NX\|XX\|IFEQ ifeq-value\|IFNE ifne-value\|IFDEQ ifdeq-digest\|IFDNE ifdne-digest] [GET]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:82` | "SET key value XX " "[GET] [EX seconds\|PX milliseconds\|EXAT unix-time-seconds\|PXAT unix-time-milliseconds\|KEEPTTL]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:85` | "SET key value FOOBAR " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:87` | "SET key value EX sec " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:90` | "GEORADIUS key " "longitude latitude radius M\|KM\|FT\|MI [WITHCOORD] [WITHDIST] [WITHHASH] [COUNT count [ANY]] [ASC\|DESC] [STORE key\|STOREDIST key]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:91` | "GEORADIUS key 1 2 3 M " "[WITHCOORD] [WITHDIST] [WITHHASH] [COUNT count [ANY]] [ASC\|DESC] [STORE key\|STOREDIST key]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:92` | "GEORADIUS key 1 2 3 M COUNT " "count [ANY] [WITHCOORD] [WITHDIST] [WITHHASH] [ASC\|DESC] [STORE key\|STOREDIST key]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:93` | "GEORADIUS key 1 2 3 M COUNT 12 " "[ANY] [WITHCOORD] [WITHDIST] [WITHHASH] [ASC\|DESC] [STORE key\|STOREDIST key]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:94` | "GEORADIUS key 1 2 3 M COUNT 12 " "[ANY] [WITHCOORD] [WITHDIST] [WITHHASH] [ASC\|DESC] [STORE key\|STOREDIST key]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:95` | "GEORADIUS key 1 -2.345 3 M COUNT 12 " "[ANY] [WITHCOORD] [WITHDIST] [WITHHASH] [ASC\|DESC] [STORE key\|STOREDIST key]"" "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:97` | "GEORADIUS key 1 X " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:99` | "GEORADIUS key 1 2 3 M COUNT 12 ASC " "[WITHCOORD] [WITHDIST] [WITHHASH] [STORE key\|STOREDIST key]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:102` | "GEOSEARCH k FROMLONLAT " "longitude latitude BYRADIUS radius M\|KM\|FT\|MI\|BYBOX width height M\|KM\|FT\|MI [ASC\|DESC] [COUNT count [ANY]] [WITHCOORD] [WITHDIST] [WITHHASH]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:103` | "GEOSEARCH k FROMLONLAT 2.34 4.45 BYRADIUS badvalue " "" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:106` | "ZADD key " "[NX\|XX] [GT\|LT] [CH] [INCR] score member [score member ...]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:107` | "ZADD key CH LT " "[NX\|XX] [INCR] score member [score member ...]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:108` | "ZADD key 0 " "member [score member ...]" | GAP / see mappings above |
| `tests/assets/test_cli_hint_suite.txt:111` | "MIGRATE " "host port key\|\"\" destination-db timeout [COPY] [REPLACE] [AUTH password\|AUTH2 username password] [KEYS key [key ...]]" | GAP / see mappings above |
