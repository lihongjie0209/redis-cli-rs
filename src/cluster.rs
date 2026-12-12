//! Rust implementation of the pinned Redis CLI cluster manager.
#[path = "cluster_dict.rs"]
mod cluster_dict;
use crate::args::Config;
use crate::input::c_string;
use crate::resp::Reply;
use crate::session::{Session, error_text};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
#[cfg(not(unix))]
use std::net::ToSocketAddrs;
use std::time::{Duration, Instant};

fn color_term() -> bool {
    std::env::var_os("TERM").is_some_and(|v| v.to_string_lossy().contains("xterm"))
}
fn log_bytes(level: u8, body: &str, color: bool) -> Vec<u8> {
    raw_log_bytes(level, body.as_bytes(), color)
}
fn raw_log_bytes(level: u8, body: &[u8], color: bool) -> Vec<u8> {
    if !color {
        return body.to_vec();
    }
    let code = match level {
        0 => "29;1m",
        1 => "33;1m",
        2 => "31;1m",
        3 => "32;1m",
        _ => "0m",
    };
    [b"\x1b[".as_slice(), code.as_bytes(), body, b"\x1b[0m"].concat()
}
// Pinned clusterManagerCommandBackup uses raw %s, with C NUL termination.
fn backup_path_message(prefix: &[u8], path: &[u8], suffix: &[u8]) -> Vec<u8> {
    [prefix, c_string(path), suffix].concat()
}
fn backup_nodes_path(directory: &[u8]) -> Vec<u8> {
    let mut path = c_string(directory).to_vec();
    if !path.ends_with(b"/") {
        path.push(b'/');
    }
    path.extend_from_slice(b"nodes.json");
    path
}
fn backup_log_path(level: u8, prefix: &[u8], path: &[u8], suffix: &[u8]) {
    let message = backup_path_message(prefix, path, suffix);
    let _ = crate::stdio::stdout().write_all(&raw_log_bytes(level, &message, color_term()));
}

// Pinned clusterManagerCommandBackup uses fopen("w+"), then ignores both
// fputs and fclose results. Only failure to open makes the backup fail.
fn backup_save_nodes(path: &[u8], json: &[u8]) -> io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(crate::modes::path(c_string(path)))?;
    let _ = file.write_all(c_string(json));
    // File's drop ignores close errors, as the source ignores fclose's return.
    Ok(())
}

fn cluster_log(level: u8, body: &str) {
    let bytes = log_bytes(level, body, color_term());
    let _ = crate::stdio::stdout().write_all(&bytes);
}
macro_rules! logln { ($level:expr, $($arg:tt)*) => { cluster_log($level,&format!("{}\n",format_args!($($arg)*))) }; }

#[derive(Clone, Debug)]
pub struct ClusterOptions {
    pub command: Option<Vec<u8>>,
    pub args: Vec<Vec<u8>>,
    pub replicas: i32,
    pub master_id: Option<Vec<u8>>,
    pub from: Option<Vec<u8>>,
    pub to: Option<Vec<u8>>,
    pub from_user: Option<Vec<u8>>,
    pub from_pass: Option<Vec<u8>>,
    pub from_askpass: bool,
    pub weights: Vec<Vec<u8>>,
    pub slots: i32,
    pub timeout: i32,
    pub timeout_explicit: bool,
    pub pipeline: i32,
    pub threshold: f64,
    pub yes: bool,
    pub simulate: bool,
    pub replace: bool,
    pub copy: bool,
    pub slave: bool,
    pub use_empty_masters: bool,
    pub search_multiple_owners: bool,
    pub fix_with_unreachable_masters: bool,
    pub only_masters: bool,
    pub only_replicas: bool,
}
impl Default for ClusterOptions {
    fn default() -> Self {
        Self {
            command: None,
            args: vec![],
            replicas: 0,
            master_id: None,
            from: None,
            to: None,
            from_user: None,
            from_pass: None,
            from_askpass: false,
            weights: vec![],
            slots: 0,
            timeout: 60000,
            timeout_explicit: false,
            pipeline: 10,
            threshold: 2.0,
            yes: false,
            simulate: false,
            replace: false,
            copy: false,
            slave: false,
            use_empty_masters: false,
            search_multiple_owners: false,
            fix_with_unreachable_masters: false,
            only_masters: false,
            only_replicas: false,
        }
    }
}
impl ClusterOptions {
    pub fn enabled(&self) -> bool {
        self.command.is_some()
    }
}

fn atoi(value: &[u8]) -> i32 {
    let mut value = c_string(value).to_vec();
    value.push(0);
    // SAFETY: value is an owned NUL-terminated allocation.
    unsafe { libc::atoi(value.as_ptr().cast()) }
}
// atoll's signed decimal prefix, then assignment to source uint64_t epoch.
// strtoll is identical on defined signed64 inputs and safely saturates instead
// of invoking C atoll overflow UB; overflow parity is deliberately unclaimed.
fn node_epoch(value: &[u8]) -> u64 {
    let mut value = c_string(value).to_vec();
    value.push(0);
    // SAFETY: value is a live NUL-terminated allocation; end pointer is optional.
    unsafe { libc::strtoll(value.as_ptr().cast(), std::ptr::null_mut(), 10) as u64 }
}
fn atof(value: &[u8]) -> f64 {
    let mut value = c_string(value).to_vec();
    value.push(0);
    // SAFETY: value is an owned NUL-terminated allocation.
    unsafe { libc::atof(value.as_ptr().cast()) }
}

/// Parse one manager option; Some points AFTER all consumed argv tokens.
/// Unknown/missing-value options return None so the parent's exact diagnostics apply.
pub fn parse_option(
    o: &mut ClusterOptions,
    args: &[Vec<u8>],
    index: usize,
) -> Result<Option<usize>, Vec<u8>> {
    let Some(flag) = args.get(index) else {
        return Ok(None);
    };
    let value = args.get(index + 1);
    let mut next = index + 1;
    match flag.as_slice() {
        b"--cluster" => {
            if o.enabled() || value.is_none() {
                return Err(include_bytes!("../data/help.txt").to_vec());
            }
            o.command = value.cloned();
            next += 1;
            while args.get(next).is_some_and(|a| !a.starts_with(b"-")) {
                o.args.push(args[next].clone());
                next += 1;
            }
        }
        b"--cluster-yes" => o.yes = true,
        b"--cluster-simulate" => o.simulate = true,
        b"--cluster-replace" => o.replace = true,
        b"--cluster-copy" => o.copy = true,
        b"--cluster-slave" => o.slave = true,
        b"--cluster-use-empty-masters" => o.use_empty_masters = true,
        b"--cluster-search-multiple-owners" => o.search_multiple_owners = true,
        b"--cluster-fix-with-unreachable-masters" => o.fix_with_unreachable_masters = true,
        b"--cluster-only-masters" => o.only_masters = true,
        b"--cluster-only-replicas" => o.only_replicas = true,
        b"--cluster-from-askpass" => o.from_askpass = true,
        b"--cluster-weight" if value.is_some() => {
            if !o.weights.is_empty() {
                return Err(b"WARNING: you cannot use --cluster-weight more than once.\nYou can set more weights by adding them as a space-separated list, ie:\n--cluster-weight n1=w n2=w\n".to_vec());
            }
            while args
                .get(next)
                .is_some_and(|a| !a.starts_with(b"--") && a.contains(&b'='))
            {
                o.weights.push(args[next].clone());
                next += 1;
            }
        }
        b"--cluster-replicas"
        | b"--cluster-master-id"
        | b"--cluster-from"
        | b"--cluster-to"
        | b"--cluster-from-user"
        | b"--cluster-from-pass"
        | b"--cluster-slots"
        | b"--cluster-timeout"
        | b"--cluster-pipeline"
        | b"--cluster-threshold"
            if value.is_some() =>
        {
            let value = &args[next];
            next += 1;
            match flag.as_slice() {
                b"--cluster-replicas" => o.replicas = atoi(value),
                b"--cluster-master-id" => o.master_id = Some(value.clone()),
                b"--cluster-from" => o.from = Some(value.clone()),
                b"--cluster-to" => o.to = Some(value.clone()),
                b"--cluster-from-user" => o.from_user = Some(value.clone()),
                b"--cluster-from-pass" => o.from_pass = Some(value.clone()),
                b"--cluster-slots" => o.slots = atoi(value),
                b"--cluster-timeout" => {
                    o.timeout = atoi(value);
                    o.timeout_explicit = true;
                }
                b"--cluster-pipeline" => o.pipeline = atoi(value),
                b"--cluster-threshold" => o.threshold = atof(value),
                _ => {}
            }
        }
        _ => return Ok(None),
    }
    Ok(Some(next))
}

fn preflight(options: &ClusterOptions, command: &str) -> Option<Vec<u8>> {
    if command == "set-timeout" && options.args.get(1).is_some_and(|v| atoi(v) < 100) {
        return Some(
            b"Setting a node timeout of less than 100 milliseconds is a bad idea.\n".to_vec(),
        );
    }
    if command == "import" {
        let Some(from) = &options.from else {
            return Some(
                b"[ERR] Option '--cluster-from' is required for subcommand 'import'.\n".to_vec(),
            );
        };
        if address(from).is_none_or(|(_, port, _)| port == 0) {
            return Some(b"[ERR] Invalid --cluster-from host. You need to pass a valid address (ie. 120.0.0.1:7000).\n".to_vec());
        }
    }
    None
}

const INVALID_HOST: &str = "[ERR] Invalid arguments: you need to pass either a valid address (ie. 120.0.0.1:7000 or [::1]:7000) or space separated IP and port (ie. 120.0.0.1 7000)\n";
const COMMANDS: &[(&str, i32, &str, &str)] = &[
    (
        "create",
        -1,
        "host1:port1 ... hostN:portN",
        "replicas <arg>",
    ),
    (
        "check",
        -1,
        "<host:port> or <host> <port> - separated by either colon or space",
        "search-multiple-owners",
    ),
    (
        "info",
        -1,
        "<host:port> or <host> <port> - separated by either colon or space",
        "",
    ),
    (
        "fix",
        -1,
        "<host:port> or <host> <port> - separated by either colon or space",
        "search-multiple-owners,fix-with-unreachable-masters",
    ),
    (
        "reshard",
        -1,
        "<host:port> or <host> <port> - separated by either colon or space",
        "from <arg>,to <arg>,slots <arg>,yes,timeout <ms>,pipeline <arg>,replace",
    ),
    (
        "rebalance",
        -1,
        "<host:port> or <host> <port> - separated by either colon or space",
        "weight <node1=w1...nodeN=wN>,use-empty-masters,timeout <ms>,simulate,pipeline <arg>,threshold <arg>,replace",
    ),
    (
        "add-node",
        2,
        "new_host:new_port existing_host:existing_port",
        "slave,master-id <arg>",
    ),
    ("del-node", 2, "host:port node_id", ""),
    (
        "call",
        -2,
        "host:port command arg arg .. arg",
        "only-masters,only-replicas",
    ),
    ("set-timeout", 2, "host:port milliseconds", ""),
    (
        "import",
        1,
        "host:port",
        "from <arg>,from-user <arg>,from-pass <arg>,from-askpass,copy,replace",
    ),
    ("backup", 2, "host:port backup_directory", ""),
    ("help", 0, "", ""),
];
fn manager_help() -> Vec<u8> {
    let mut out = String::from("Cluster Manager Commands:\n");
    for (name, _, args, options) in COMMANDS {
        out.push_str(&format!("  {name:15}{args}\n"));
        for option in options.split(',').filter(|s| !s.is_empty()) {
            out.push_str(&format!("                 --cluster-{option}\n"));
        }
    }
    out.push_str("\nFor check, fix, reshard, del-node, set-timeout, info, rebalance, call, import, backup you can specify the host and port of any working node in the cluster.\n\nCluster Manager Options:\n  --cluster-yes  Automatic yes to cluster commands prompts\n\n");
    out.into_bytes()
}
fn text(value: &[u8]) -> String {
    String::from_utf8_lossy(c_string(value)).into_owned()
}
#[derive(Debug)]
struct ByteDiagnostic(Vec<u8>);
impl std::fmt::Display for ByteDiagnostic {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match std::str::from_utf8(&self.0) {
            Ok(message) => formatter.write_str(message),
            Err(_) => formatter.write_str("cluster error (byte diagnostic)"),
        }
    }
}
impl std::error::Error for ByteDiagnostic {}
fn fail(message: impl AsRef<[u8]>) -> io::Error {
    io::Error::other(ByteDiagnostic(message.as_ref().to_vec()))
}
fn diagnostic_bytes(error: &io::Error) -> Vec<u8> {
    error
        .get_ref()
        .and_then(|error| error.downcast_ref::<ByteDiagnostic>())
        .map_or_else(|| error_text(error).into_bytes(), |error| error.0.clone())
}
fn error_contains(error: &io::Error, needle: &[u8]) -> bool {
    diagnostic_bytes(error)
        .windows(needle.len())
        .any(|part| part == needle)
}
fn cluster_log_raw(level: u8, body: &[u8]) {
    let _ = crate::stdio::stdout().write_all(&raw_log_bytes(level, body, color_term()));
}
fn cluster_log_raw_line(level: u8, body: &[u8]) {
    cluster_log_raw(level, &[body, b"\n"].concat());
}
fn payload(reply: Reply) -> io::Result<Vec<u8>> {
    match reply {
        Reply::Bulk(v) | Reply::Simple(v) | Reply::Verbatim(_, v) => Ok(v),
        Reply::Error(e) => Err(fail(text(&e))),
        _ => Err(fail("Unexpected server reply")),
    }
}
fn number(reply: Reply) -> io::Result<i64> {
    match reply {
        Reply::Integer(n) => Ok(n),
        Reply::Error(e) => Err(fail(text(&e))),
        _ => Err(fail("Unexpected integer reply")),
    }
}
fn words(values: &[&str]) -> Vec<Vec<u8>> {
    values.iter().map(|v| v.as_bytes().to_vec()).collect()
}
type NodeId = Vec<u8>;
type NodeHost = Vec<u8>;
type RawSlotPairs = Vec<(Vec<u8>, NodeId)>;
#[derive(Clone, Debug, Default)]
struct NodeInfo {
    dirty: bool,
    id: NodeId,
    host: NodeHost,
    port: i32,
    bus: i32,
    flags: Vec<String>,
    // Source flags_str snapshot; None retains flags fallback for constructed nodes.
    flags_raw: Option<Vec<Vec<u8>>>,
    replica: Option<NodeId>,
    slots: BTreeSet<u16>,
    migrating: BTreeMap<u16, NodeId>,
    importing: BTreeMap<u16, NodeId>,
    // Ordered snapshot text for display/serialization; repair maps stay numeric.
    migrating_raw: RawSlotPairs,
    importing_raw: RawSlotPairs,
    epoch: u64,
}
impl NodeInfo {
    fn master(&self) -> bool {
        self.replica.is_none() && !self.flags.iter().any(|f| f == "slave")
    }
    fn address(&self) -> Vec<u8> {
        [c_string(&self.host), format!(":{}", self.port).as_bytes()].concat()
    }
}
fn split_node_flags(value: &[u8]) -> Vec<Vec<u8>> {
    let value = c_string(value);
    if value.is_empty() {
        return Vec::new();
    }
    let mut flags: Vec<_> = value
        .split(|&byte| byte == b',')
        .map(<[u8]>::to_vec)
        .collect();
    if value.ends_with(b",") {
        flags.pop();
    }
    flags
}
fn lower_id_query(value: &[u8]) -> Vec<u8> {
    c_string(value).to_ascii_lowercase()
}
fn backup_node_filename(node: &NodeInfo) -> Vec<u8> {
    let mut out = [
        b"redis-node-".to_vec(),
        (node.host).to_vec(),
        b"-".to_vec(),
        format!("{}", node.port).into_bytes(),
        b"-".to_vec(),
    ]
    .concat();
    out.extend_from_slice(c_string(&node.id));
    out.extend_from_slice(b".rdb");
    out
}
fn id_command(prefix: &[&str], id: &[u8]) -> Vec<Vec<u8>> {
    let mut args = words(prefix);
    args.push(c_string(id).to_vec());
    args
}
fn id_message(prefix: &[u8], id: &[u8], suffix: &[u8]) -> Vec<u8> {
    [prefix, c_string(id), suffix].concat()
}
fn log_id(level: u8, prefix: &[u8], id: &[u8], suffix: &[u8]) {
    let body = id_message(prefix, id, suffix);
    let _ = crate::stdio::stdout().write_all(&raw_log_bytes(level, &body, color_term()));
}
fn replica_matches_delete_query(replica: &[u8], query: &[u8]) -> bool {
    c_string(replica).eq_ignore_ascii_case(c_string(query))
}

fn id_matches_lowered_query(stored: &[u8], query: &[u8]) -> bool {
    stored == lower_id_query(query)
}
fn id_has_lowered_prefix(stored: &[u8], query: &[u8]) -> bool {
    stored.starts_with(&lower_id_query(query))
}

fn node_connection_config(base: &Config, info: &NodeInfo) -> Config {
    let mut config = base.clone();
    // Session (including TLS) consumes host_bytes directly; do not regenerate
    // a String shadow or reconstruct bytes through Config.host.
    config.host_bytes = c_string(&info.host).to_vec();
    config.port = info.port;
    config.socket = None;
    config.socket_bytes = None;
    config
}
fn node_connection_message(info: &NodeInfo, error: &str, source: bool) -> Vec<u8> {
    [
        b"Could not connect to Redis at ".as_slice(),
        &info.address(),
        b": ",
        error.as_bytes(),
        if source { b".\n" } else { b"\n" },
    ]
    .concat()
}

fn node_flag_bytes(node: &NodeInfo) -> Vec<u8> {
    let flags: Vec<&[u8]> = match &node.flags_raw {
        Some(flags) => flags.iter().map(Vec::as_slice).collect(),
        None => node.flags.iter().map(String::as_bytes).collect(),
    };
    let mut out = Vec::new();
    for (index, flag) in flags
        .into_iter()
        .filter(|flag| *flag != b"myself")
        .enumerate()
    {
        if index > 0 {
            out.push(b',');
        }
        out.extend_from_slice(flag);
    }
    out
}

fn node_info_bytes(n: &NodeInfo, indent: usize, replicas_count: usize) -> Vec<u8> {
    let spaces = " ".repeat(indent);
    let dirty_replica = n.dirty && n.replica.is_some();
    let role = if dirty_replica || !n.master() {
        "S"
    } else {
        "M"
    };
    let mut out = format!("{spaces}{role}: ").into_bytes();
    out.extend_from_slice(c_string(&n.id));
    out.extend_from_slice([b" ".to_vec(), (n.address()).to_vec()].concat().as_slice());
    if !dirty_replica {
        out.extend_from_slice(
            format!(
                "\n{spaces}   slots:{} ({} slots) ",
                slots_string(&n.slots),
                n.slots.len()
            )
            .as_bytes(),
        );
        out.extend_from_slice(&node_flag_bytes(n));
    }
    if let Some(replica) = &n.replica {
        out.extend_from_slice(format!("\n{spaces}   replicates ").as_bytes());
        out.extend_from_slice(c_string(replica));
    } else if replicas_count > 0 {
        out.extend_from_slice(
            format!("\n{spaces}   {replicas_count} additional replica(s)").as_bytes(),
        );
    }
    out
}

fn slot_state_warning(node: &NodeInfo, importing: bool) -> Vec<u8> {
    let (kind, pairs) = if importing {
        ("importing", &node.importing_raw)
    } else {
        ("migrating", &node.migrating_raw)
    };
    let mut message = [
        b"[WARNING] Node ".to_vec(),
        (node.address()).to_vec(),
        format!(" has slots in {kind} state ").into_bytes(),
    ]
    .concat();
    for (index, (slot, _)) in pairs.iter().enumerate() {
        if index > 0 {
            message.push(b',');
        }
        message.extend_from_slice(slot);
    }
    message.extend_from_slice(b".\n");
    message
}

fn open_slots_warning(keys: &[Vec<u8>]) -> Vec<u8> {
    let mut message = b"[WARNING] The following slots are open: ".to_vec();
    for (index, slot) in cluster_dict::ordered_keys(keys).iter().enumerate() {
        if index > 0 {
            message.push(b',');
        }
        message.extend_from_slice(slot);
    }
    message.extend_from_slice(b".\n");
    message
}

fn open_slots_warning_if_present(keys: &[Vec<u8>]) -> Option<Vec<u8>> {
    (!keys.is_empty()).then(|| open_slots_warning(keys))
}

// Source7159–7168 converts each dictionary key only after dictionary iteration.
fn open_slot_repair_attempts(keys: &[Vec<u8>]) -> io::Result<Vec<u16>> {
    cluster_dict::ordered_keys(keys)
        .iter()
        .map(|key| {
            let slot = crate::args::atoi(key);
            if !(0..16384).contains(&slot) {
                return Err(fail(format!("Invalid open slot: {}", text(key))));
            }
            Ok(slot as u16)
        })
        .collect()
}
fn first_slot_peer(pairs: &RawSlotPairs, slot: u16) -> Option<&[u8]> {
    pairs
        .iter()
        .find(|(key, _)| crate::args::atoi(key) == i32::from(slot))
        .map(|(_, peer)| peer.as_slice())
}
fn open_slot_membership(node: &NodeInfo, slot: u16) -> (bool, bool) {
    let migrating = first_slot_peer(&node.migrating_raw, slot).is_some();
    (
        migrating,
        !migrating && first_slot_peer(&node.importing_raw, slot).is_some(),
    )
}
fn fix_open_needs_count(node: &NodeInfo, slot: u16) -> bool {
    node.master() && !node.slots.contains(&slot)
}

#[derive(Clone, Copy)]
struct MoveSlotOptions {
    quiet: bool,
    cold: bool,
    update: bool,
}
impl MoveSlotOptions {
    fn update_cached_slot(self, slots: &mut BTreeSet<u16>, slot: u16, owns: bool) {
        if !self.update {
            return;
        }
        if owns {
            slots.insert(slot);
        } else {
            slots.remove(&slot);
        }
    }
}

#[derive(Clone, Copy)]
enum MoveSlotState {
    Importing,
    Migrating,
    Node,
}
fn move_slot_setslot_args(slot: &str, state: MoveSlotState, peer: &[u8]) -> Vec<Vec<u8>> {
    let state = match state {
        MoveSlotState::Importing => "importing",
        MoveSlotState::Migrating => "migrating",
        MoveSlotState::Node => "node",
    };
    id_command(&["CLUSTER", "SETSLOT", slot, state], peer)
}

struct Node {
    info: NodeInfo,
    session: Session,
}
fn address(value: &[u8]) -> Option<(NodeHost, i32, i32)> {
    let value = c_string(value);
    // Source4199 parses the full C string; commas do not delimit addresses.
    let (addr, bus) = match value.iter().rposition(|&byte| byte == b'@') {
        Some(at) => (&value[..at], atoi(&value[at + 1..])),
        None => (value, 0),
    };
    let (host, port) = if let Some(rest) = addr.strip_prefix(b"[") {
        let close = rest.iter().position(|&byte| byte == b']')?;
        if rest.get(close + 1) != Some(&b':') {
            return None;
        }
        (&rest[..close], &rest[close + 2..])
    } else {
        let colon = addr.iter().rposition(|&byte| byte == b':')?;
        (&addr[..colon], &addr[colon + 1..])
    };
    Some((host.to_vec(), atoi(port), bus))
}
fn host_args(args: &[Vec<u8>]) -> Option<(NodeHost, i32, i32)> {
    if args.len() == 1 {
        address(&args[0]).filter(|(_, port, _)| *port != 0)
    } else {
        Some((c_string(args.first()?).to_vec(), atoi(args.get(1)?), 0))
            .filter(|(_, port, _)| *port != 0)
    }
}

fn parse_nodes(value: &[u8]) -> io::Result<Vec<NodeInfo>> {
    let mut nodes = vec![];
    for raw_line in value.split_inclusive(|&byte| byte == b'\n') {
        let raw_line = raw_line.strip_suffix(b"\n").unwrap_or(raw_line);
        // Identity slices are taken from original bytes before any text decode.
        let raw_fields: Vec<&[u8]> = c_string(raw_line).split(|&byte| byte == b' ').collect();
        if raw_fields.len() < 8 {
            return Err(fail("invalid CLUSTER NODES reply"));
        }
        let (host, port, bus) =
            address(raw_fields[1]).ok_or_else(|| fail("invalid CLUSTER NODES reply"))?;
        let flags = String::from_utf8_lossy(raw_fields[2]);
        let mut node = NodeInfo {
            id: raw_fields[0].to_vec(),
            host,
            port,
            bus,
            flags: flags.split(',').map(str::to_owned).collect(),
            // Flags and identity fields retain raw source bytes. Host/numeric
            // decoding and operational known-flag checks remain unchanged.
            flags_raw: Some(split_node_flags(raw_fields[2])),
            replica: flags
                .split(',')
                .any(|flag| flag == "slave")
                .then(|| raw_fields[3].to_vec()),
            epoch: node_epoch(raw_fields[6]),
            ..NodeInfo::default()
        };
        for &raw_token in &raw_fields[8..] {
            if let Some(raw) = raw_token.strip_prefix(b"[") {
                for (separator, importing) in
                    [(b"->-".as_slice(), false), (b"-<-".as_slice(), true)]
                {
                    if let Some(split) = raw
                        .windows(separator.len())
                        .position(|part| part == separator)
                    {
                        let (slot, peer) = (&raw[..split], &raw[split + separator.len()..]);
                        let peer = peer.split(|&byte| byte == b']').next().unwrap_or(peer);
                        let pairs = if importing {
                            &mut node.importing_raw
                        } else {
                            &mut node.migrating_raw
                        };
                        pairs.push((slot.to_vec(), peer.to_vec()));
                        if let Some(slot) = std::str::from_utf8(slot)
                            .ok()
                            .and_then(|slot| slot.parse::<u16>().ok())
                        {
                            let map = if importing {
                                &mut node.importing
                            } else {
                                &mut node.migrating
                            };
                            map.insert(slot, peer.to_vec());
                        }
                        break;
                    }
                }
            } else {
                // Preserve accepted CRLF numeric ranges without extending slot grammar.
                let raw_token = raw_token.strip_suffix(b"\r").unwrap_or(raw_token);
                let token = std::str::from_utf8(raw_token)
                    .map_err(|_| fail("invalid CLUSTER NODES slot"))?;
                let (first, last) = token.split_once('-').unwrap_or((token, token));
                let (Ok(first), Ok(last)) = (first.parse::<u16>(), last.parse::<u16>()) else {
                    return Err(fail("invalid CLUSTER NODES slot"));
                };
                if last >= 16384 || first > last {
                    return Err(fail("invalid CLUSTER NODES slot"));
                }
                node.slots.extend(first..=last);
            }
        }
        nodes.push(node);
    }
    Ok(nodes)
}
fn ranges(slots: &BTreeSet<u16>) -> Vec<(u16, u16)> {
    let mut out: Vec<(u16, u16)> = vec![];
    for &slot in slots {
        if let Some(last) = out.last_mut()
            && last.1.checked_add(1) == Some(slot)
        {
            last.1 = slot;
            continue;
        }
        out.push((slot, slot));
    }
    out
}
fn slots_string(slots: &BTreeSet<u16>) -> String {
    ranges(slots)
        .iter()
        .map(|(a, b)| {
            if a == b {
                format!("[{a}]")
            } else {
                format!("[{a}-{b}]")
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}
#[derive(Debug)]
struct ReportedDiagnostic(io::Error);
impl std::fmt::Display for ReportedDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for ReportedDiagnostic {}
fn connection_error(error: &io::Error) -> String {
    let message = error_text(error);
    message
        .strip_prefix("failed to lookup address information: ")
        .unwrap_or(&message)
        .to_owned()
}
fn connect_node(config: &Config, info: NodeInfo) -> io::Result<Node> {
    connect_node_mode(config, info, false)
}
fn connect_node_mode(config: &Config, info: NodeInfo, source: bool) -> io::Result<Node> {
    let config = node_connection_config(config, &info);
    if info.port < 0 {
        let _ = crate::stdio::stderr().write_all(&node_connection_message(
            &info,
            "Servname not supported for ai_socktype",
            source,
        ));
        return Err(io::Error::from(io::ErrorKind::AddrNotAvailable));
    }
    let mut session = match Session::connect(&config) {
        Ok(session) => session,
        Err(error) => {
            let _ = crate::stdio::stderr().write_all(&node_connection_message(
                &info,
                &connection_error(&error),
                source,
            ));
            return Err(io::Error::new(error.kind(), ReportedDiagnostic(error)));
        }
    };
    if let Some(auth) = &config.auth {
        let mut cmd = words(&["AUTH"]);
        if let Some(user) = &config.user {
            cmd.push(c_string(user).to_vec());
        }
        cmd.push(c_string(auth).to_vec());
        let reply = match session.command(&cmd) {
            Ok(reply) => reply,
            Err(error) => {
                if source {
                    crate::cli_eprintln!("\nI/O error");
                    return Err(io::Error::other(ReportedDiagnostic(error)));
                }
                return Err(io::Error::other(ReportedDiagnostic(error)));
            }
        };
        if let Reply::Error(e) = reply {
            if source {
                crate::cli_eprintln!("AUTH failed: {}", text(&e));
                return Err(io::Error::other(ReportedDiagnostic(fail(text(&e)))));
            }
            return Err(fail(
                [
                    b"Node ".to_vec(),
                    (info.address()).to_vec(),
                    b" replied with error:\n".to_vec(),
                    text(&e).into_bytes(),
                ]
                .concat(),
            ));
        }
    }
    // Upstream cluster-manager connections deliberately stay in DB0 (not -n).
    Ok(Node { info, session })
}
struct Manager<'a> {
    options: &'a ClusterOptions,
    config: &'a Config,
    nodes: Vec<Node>,
    unreachable: usize,
    errors_count: usize,
}
impl<'a> Manager<'a> {
    fn command(&mut self, node: usize, args: &[Vec<u8>]) -> io::Result<Reply> {
        let reply = self.nodes[node].session.command(args)?;
        match reply {
            Reply::Error(e) => Err(fail(
                [
                    b"Node ".to_vec(),
                    (self.nodes[node].info.address()).to_vec(),
                    b" replied with error:\n".to_vec(),
                    text(&e).into_bytes(),
                ]
                .concat(),
            )),
            _ => Ok(reply),
        }
    }
    fn cmd(&mut self, node: usize, args: &[&str]) -> io::Result<Reply> {
        self.command(node, &words(args))
    }
    fn open(&mut self, host: NodeHost, port: i32) -> io::Result<usize> {
        let node = connect_node(
            self.config,
            NodeInfo {
                host,
                port,
                ..NodeInfo::default()
            },
        )?;
        self.nodes.push(node);
        Ok(self.nodes.len() - 1)
    }
    fn refresh(&mut self, index: usize) -> io::Result<Vec<NodeInfo>> {
        let nodes = parse_nodes(&payload(self.cmd(index, &["CLUSTER", "NODES"])?)?)?;
        let mut myself = nodes
            .iter()
            .find(|n| n.flags.iter().any(|f| f == "myself"))
            .cloned()
            .ok_or_else(|| fail("CLUSTER NODES has no myself entry"))?;
        myself.host = self.nodes[index].info.host.clone();
        myself.port = self.nodes[index].info.port;
        self.nodes[index].info = myself;
        Ok(nodes)
    }
    fn ensure_cluster(&mut self, index: usize) -> io::Result<()> {
        let address = self.nodes[index].info.address();
        let reply = self.nodes[index].session.command(&words(&["INFO"]));
        check_cluster_info(&address, reply)
    }
    fn ensure_empty(&mut self, index: usize) -> io::Result<()> {
        let info = payload(self.cmd(index, &["INFO"])?)?;
        let ci = payload(self.cmd(index, &["CLUSTER", "INFO"])?)?;
        if info.windows(4).any(|w| w == b"db0:") || info_field(&ci, "cluster_known_nodes") != 1 {
            return Err(fail([b"[ERR] Node ".to_vec(), (self.nodes[index].info.address()).to_vec(), b" is not empty. Either the node already knows other nodes (check with CLUSTER NODES) or contains some key in database 0.".to_vec()].concat()));
        }
        Ok(())
    }
    fn load(&mut self, host: NodeHost, port: i32) -> io::Result<()> {
        self.nodes.clear();
        let root = self.open(host, port)?;
        self.ensure_cluster(root)?;
        let friends = self.refresh(root)?;
        for friend in friends {
            if friend.id == self.nodes[0].info.id {
                continue;
            }
            if friend
                .flags
                .iter()
                .any(|f| matches!(f.as_str(), "noaddr" | "fail" | "disconnected"))
            {
                if friend.master() {
                    self.unreachable += 1;
                }
                continue;
            }
            match connect_node(self.config, friend.clone()) {
                Ok(node) => {
                    let index = self.nodes.len();
                    self.nodes.push(node);
                    if self.refresh(index).is_err() {
                        self.nodes.pop();
                        if friend.master() {
                            self.unreachable += 1;
                        }
                    }
                }
                Err(_) => {
                    if friend.master() {
                        self.unreachable += 1;
                    }
                }
            }
        }
        for node in &self.nodes {
            if let Some(id) = &node.info.replica
                && self.find_id(id).is_none()
            {
                log_id(
                    1,
                    [
                        b"*** WARNING: ".to_vec(),
                        (node.info.address()).to_vec(),
                        b" claims to be slave of unknown node ID ".to_vec(),
                    ]
                    .concat()
                    .as_slice(),
                    id,
                    b".\n",
                );
            }
        }
        Ok(())
    }
    fn node_info(&self, i: usize, indent: usize) -> Vec<u8> {
        let n = &self.nodes[i].info;
        let count = self
            .nodes
            .iter()
            .filter(|x| x.info.replica.as_deref() == Some(n.id.as_slice()))
            .count();
        node_info_bytes(n, indent, count)
    }
    fn print_node_info(&self, i: usize, indent: usize) {
        let mut info = self.node_info(i, indent);
        info.push(b'\n');
        let _ = crate::stdio::stdout().write_all(&info);
    }
    fn show_nodes(&self) {
        for i in 0..self.nodes.len() {
            self.print_node_info(i, 0);
        }
    }
    fn show_info(&mut self) -> io::Result<()> {
        let (mut masters, mut keys) = (0, 0i64);
        for i in 0..self.nodes.len() {
            if !self.nodes[i].info.master() {
                continue;
            }
            let size = number(self.cmd(i, &["DBSIZE"])?)?;
            let n = &self.nodes[i].info;
            let replicas = self
                .nodes
                .iter()
                .filter(|x| x.info.replica.as_deref() == Some(n.id.as_slice()))
                .count();
            let mut line = [(n.address()).to_vec(), b" (".to_vec()].concat();
            line.extend_from_slice(&n.id[..n.id.len().min(8)]);
            line.extend_from_slice(
                format!(
                    "...) -> {} keys | {} slots | {} slaves.\n",
                    size,
                    n.slots.len(),
                    replicas
                )
                .as_bytes(),
            );
            let _ = crate::stdio::stdout().write_all(&line);
            masters += 1;
            keys += size;
        }
        logln!(3, "[OK] {keys} keys in {masters} masters.");
        crate::cli_println!("{:.2} keys per slot on average.", keys as f32 / 16384.0);
        Ok(())
    }
    fn consistent(&mut self) -> io::Result<bool> {
        if self.nodes.len() <= 1 {
            return Ok(true);
        }
        let mut first = None;
        for node in &mut self.nodes {
            let signature = node
                .session
                .command(&words(&["CLUSTER", "NODES"]))
                .ok()
                .and_then(|reply| payload(reply).ok())
                .and_then(|data| config_signature(&data));
            let Some(signature) = signature else {
                return Ok(false);
            };
            if first
                .as_ref()
                .is_some_and(|previous| previous != &signature)
            {
                return Ok(false);
            }
            first = Some(signature);
        }
        Ok(true)
    }
    fn wait_join(&mut self) -> io::Result<()> {
        crate::cli_println!("Waiting for the cluster to join");
        let mut counter = 0;
        let check_after = 20 + (self.nodes.len() as f32 * 0.15) as usize;
        while !self.consistent()? {
            crate::cli_print!(".");
            crate::stdio::stdout().flush()?;
            std::thread::sleep(Duration::from_secs(1));
            counter += 1;
            if counter > check_after {
                let mut status: BTreeMap<Vec<u8>, Vec<Vec<u8>>> = BTreeMap::new();
                for node in &mut self.nodes {
                    let reply = node.session.command(&words(&["CLUSTER", "NODES"]));
                    if let Ok(Reply::Bulk(data)) = reply {
                        for address in disconnected_links(&data) {
                            status.entry(address).or_default().push(node.info.address());
                        }
                    }
                }
                if !status.is_empty() {
                    crate::cli_println!();
                    logln!(2, "Warning: {} node(s) may be unreachable", status.len());
                    for (addr, from) in status {
                        if let Some((host, _, bus)) = address(&addr).filter(|(_, _, bus)| *bus != 0)
                        {
                            cluster_log_raw(
                                2,
                                &[
                                    format!(" - The port {bus} of node ").as_bytes(),
                                    &host,
                                    b" may be unreachable from:\n",
                                ]
                                .concat(),
                            );
                        } else {
                            cluster_log_raw(
                                2,
                                &[
                                    b" - Node ".as_slice(),
                                    &addr,
                                    b" may be unreachable from:\n",
                                ]
                                .concat(),
                            );
                        }
                        for source in from {
                            cluster_log_raw(2, &[b"   ".as_slice(), &source, b"\n"].concat());
                        }
                        cluster_log(
                            2,
                            "Cluster bus ports must be reachable by every node.\nRemember that cluster bus ports are different from standard instance ports.\n",
                        );
                    }
                }
                counter = 0;
            }
        }
        crate::cli_println!();
        Ok(())
    }
    fn check(&mut self, quiet: bool, fix: bool) -> io::Result<bool> {
        cluster_log_raw(
            0,
            &[
                b">>> Performing Cluster Check (using node ".to_vec(),
                (self.nodes[0].info.address()).to_vec(),
                b")\n".to_vec(),
            ]
            .concat(),
        );
        if !quiet {
            self.show_nodes();
        }
        self.errors_count = 0;
        let mut success = self.consistent()?;
        if success {
            logln!(3, "[OK] All nodes agree about slots configuration.");
        } else {
            logln!(2, "[ERR] Nodes don't agree about configuration!");
            self.errors_count += 1;
        }
        logln!(0, ">>> Check for open slots...");
        let mut raw_open_keys = Vec::new();
        for node in &self.nodes {
            for (importing, pairs) in [
                (false, &node.info.migrating_raw),
                (true, &node.info.importing_raw),
            ] {
                if pairs.is_empty() {
                    continue;
                }
                let message = slot_state_warning(&node.info, importing);
                let _ = crate::stdio::stdout().write_all(&raw_log_bytes(2, &message, color_term()));
                self.errors_count += 1;
                // Keep every dictReplace attempt, in source node/direction/pair order.
                raw_open_keys.extend(pairs.iter().map(|(slot, _)| slot.clone()));
            }
        }
        if let Some(message) = open_slots_warning_if_present(&raw_open_keys) {
            success = false;
            let _ = crate::stdio::stdout().write_all(&raw_log_bytes(2, &message, color_term()));
            if fix {
                for slot in open_slot_repair_attempts(&raw_open_keys)? {
                    self.fix_open(slot)?;
                }
                success = true;
            }
        }
        logln!(0, ">>> Check slots coverage...");
        let covered: BTreeSet<_> = self
            .nodes
            .iter()
            .filter(|n| n.info.master())
            .flat_map(|n| n.info.slots.iter().copied())
            .collect();
        if covered.len() == 16384 {
            logln!(3, "[OK] All 16384 slots covered.");
        } else {
            logln!(2, "[ERR] Not all 16384 slots are covered by nodes.\n");
            self.errors_count += 1;
            success = false;
            if fix {
                success = self.fix_coverage(&covered)?;
            }
        }
        if self.options.search_multiple_owners {
            success &= self.multiple_owners(fix)?;
        }
        Ok(success)
    }
}
fn config_signature(data: &[u8]) -> Option<Vec<u8>> {
    let mut configs = vec![];
    for line in c_string(data).split_inclusive(|&c| c == b'\n') {
        if !line.ends_with(b"\n") {
            continue;
        }
        let line = &line[..line.len() - 1];
        let fields: Vec<&[u8]> = line.split(|&c| c == b' ').collect();
        if fields.len() < 9 {
            continue;
        }
        let mut slots: Vec<_> = fields[8..]
            .iter()
            .filter(|slot| !slot.starts_with(b"[") && !slot.is_empty())
            .copied()
            .collect();
        if slots.is_empty() {
            continue;
        }
        slots.sort_unstable();
        let mut entry = fields[0].to_vec();
        entry.push(b':');
        entry.extend(slots.join(&b','));
        configs.push(entry);
    }
    if configs.is_empty() {
        None
    } else {
        configs.sort_unstable();
        Some(configs.join(&b'|'))
    }
}
fn disconnected_links(data: &[u8]) -> Vec<Vec<u8>> {
    let mut links = vec![];
    for line in c_string(data).split_inclusive(|&c| c == b'\n') {
        if !line.ends_with(b"\n") {
            continue;
        }
        let fields: Vec<_> = line[..line.len() - 1].split(|&c| c == b' ').collect();
        if fields.len() < 8 {
            continue;
        }
        let flags = text(fields[2]);
        let state = text(fields[7]);
        if !flags.contains("myself")
            && (flags.contains("disconnected")
                || flags.contains("handshake")
                || state.contains("disconnected"))
        {
            links.push(c_string(fields[1]).to_vec());
        }
    }
    links
}

fn check_cluster_info(address: &[u8], reply: io::Result<Reply>) -> io::Result<()> {
    let fallback = || {
        fail(
            [
                b"[ERR] Node ".as_slice(),
                address,
                b" is not configured as a cluster node.",
            ]
            .concat(),
        )
    };
    match reply {
        Ok(Reply::Error(error)) => Err(fail(
            [b"[ERR] Node ".as_slice(), address, b" ", c_string(&error)].concat(),
        )),
        Ok(reply) => {
            if payload(reply).is_ok_and(|data| info_field(&data, "cluster_enabled") != 0) {
                Ok(())
            } else {
                Err(fallback())
            }
        }
        Err(_) => Err(fallback()),
    }
}

fn reply_error(error: &io::Error) -> Vec<u8> {
    let message = diagnostic_bytes(error);
    let prefix = b"replied with error:\n";
    message
        .windows(prefix.len())
        .position(|part| part == prefix)
        .map_or_else(
            || message.clone(),
            |at| message[at + prefix.len()..].to_vec(),
        )
}

fn info_field(data: &[u8], field: &str) -> i64 {
    String::from_utf8_lossy(data)
        .lines()
        .find_map(|l| {
            l.strip_prefix(field)
                .and_then(|s| s.strip_prefix(':'))
                .map(|v| i64::from(atoi(v.as_bytes())))
        })
        .unwrap_or_default()
}

fn read_confirmation<R: Read>(reader: &mut R) -> io::Result<bool> {
    let mut answer = [0u8; 4];
    let count = reader.read(&mut answer)?;
    Ok(count > 0 && &answer[..3] == b"yes")
}
fn confirm(prompt: &str, yes: bool) -> io::Result<bool> {
    if yes {
        return Ok(true);
    }
    crate::cli_print!("{prompt} (type 'yes' to accept): ");
    crate::stdio::stdout().flush()?;
    read_confirmation(&mut io::stdin().lock())
}
fn read_input_chunk<R: Read>(reader: &mut R, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let mut buffer = vec![0u8; limit];
    let count = reader.read(&mut buffer)?;
    if count == 0 {
        return Ok(None);
    }
    if buffer[count - 1] != b'\n' {
        let mut byte = [0u8; 1];
        while reader.read(&mut byte)? > 0 {
            if byte[0] == b'\n' {
                break;
            }
        }
    }
    buffer.truncate(count - 1);
    Ok(Some(buffer))
}
/// Same-host affinity scoring from clusterManagerGetAntiAffinityScore.
fn affinity_score(nodes: &[NodeInfo]) -> (i32, Vec<usize>) {
    type AffinityGroups<'a> = BTreeMap<(&'a [u8], &'a [u8]), (bool, Vec<usize>)>;
    let mut related: AffinityGroups<'_> = BTreeMap::new();
    for (i, node) in nodes.iter().enumerate() {
        let master = node.replica.as_deref().unwrap_or(node.id.as_slice());
        let entry = related.entry((node.host.as_slice(), master)).or_default();
        if node.replica.is_some() {
            entry.1.push(i);
        } else {
            entry.0 = true;
        }
    }
    let mut score = 0;
    let mut offenders = vec![];
    for (_, (master, replicas)) in related {
        if replicas.is_empty() || (!master && replicas.len() < 2) {
            continue;
        }
        score += if master {
            10000 * replicas.len() as i32
        } else {
            replicas.len() as i32
        };
        offenders.push(replicas[0]);
    }
    (score, offenders)
}
fn optimize_anti_affinity(nodes: &mut [NodeInfo]) {
    if affinity_score(nodes).0 == 0 {
        return;
    }
    logln!(
        0,
        ">>> Trying to optimize slaves allocation for anti-affinity"
    );
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut random = |limit: usize| {
        seed ^= seed.wrapping_shl(13);
        seed ^= seed.wrapping_shr(7);
        seed ^= seed.wrapping_shl(17);
        (seed as usize) % limit
    };
    for _ in 0..500 * nodes.len() {
        let (score, offenders) = affinity_score(nodes);
        if score == 0 || offenders.is_empty() {
            break;
        }
        let first = offenders[random(offenders.len())];
        let others: Vec<_> = nodes
            .iter()
            .enumerate()
            .filter(|(i, n)| *i != first && n.replica.is_some())
            .map(|(i, _)| i)
            .collect();
        if others.is_empty() {
            break;
        }
        let second = others[random(others.len())];
        let a = nodes[first].replica.clone();
        let b = nodes[second].replica.clone();
        nodes[first].replica = b;
        nodes[second].replica = a;
        if affinity_score(nodes).0 > score {
            let a = nodes[first].replica.take();
            nodes[first].replica = nodes[second].replica.take();
            nodes[second].replica = a;
        }
    }
    let score = affinity_score(nodes).0;
    if score == 0 {
        logln!(3, "[OK] Perfect anti-affinity obtained!");
    } else if score >= 10000 {
        logln!(
            1,
            "[WARNING] Some slaves are in the same host as their master"
        );
    } else {
        logln!(
            1,
            "[WARNING] Some slaves of the same master are in the same host"
        );
    }
}

#[cfg(unix)]
fn resolve(host: &[u8], _port: i32, config: &Config) -> io::Result<Vec<u8>> {
    use std::ffi::CString;
    struct Addresses(*mut libc::addrinfo);
    impl Drop for Addresses {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: this guard owns the successful getaddrinfo list and
                // drops it once, after all borrowed sockaddr reads are finished.
                unsafe { libc::freeaddrinfo(self.0) };
            }
        }
    }
    let host_c = CString::new(c_string(host)).map_err(|_| fail("Invalid host"))?;
    // SAFETY: addrinfo is a C integer/pointer structure; zeroed hints are valid.
    let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
    hints.ai_family = if config.ipv4 && !config.ipv6 {
        libc::AF_INET
    } else if config.ipv6 && !config.ipv4 {
        libc::AF_INET6
    } else {
        libc::AF_UNSPEC
    };
    hints.ai_socktype = libc::SOCK_STREAM;
    let mut addresses = std::ptr::null_mut();
    // SAFETY: host_c, hints and the output pointer stay live for the call;
    // the null service matches anetResolve's host-only lookup.
    let mut result =
        unsafe { libc::getaddrinfo(host_c.as_ptr(), std::ptr::null(), &hints, &mut addresses) };
    if result != 0 && hints.ai_family != libc::AF_UNSPEC {
        hints.ai_family = if hints.ai_family == libc::AF_INET {
            libc::AF_INET6
        } else {
            libc::AF_INET
        };
        // SAFETY: the same live inputs are reused with only ai_family changed.
        result =
            unsafe { libc::getaddrinfo(host_c.as_ptr(), std::ptr::null(), &hints, &mut addresses) };
    }
    if result != 0 || addresses.is_null() {
        return Err(fail(
            [
                b"Invalid IP address or hostname specified: ".as_slice(),
                c_string(host),
            ]
            .concat(),
        ));
    }
    let addresses = Addresses(addresses);
    // SAFETY: success plus the non-null check gives a live first addrinfo;
    // the guard retains the allocation throughout the reads below.
    let entry = unsafe { &*addresses.0 };
    if entry.ai_addr.is_null() {
        return Err(fail("Invalid resolved address"));
    }
    let ip = match entry.ai_family {
        libc::AF_INET if entry.ai_addrlen as usize >= std::mem::size_of::<libc::sockaddr_in>() => {
            // SAFETY: getaddrinfo supplies aligned sockaddr storage; family,
            // length and the pointer were checked before this typed read.
            let address = unsafe { &*entry.ai_addr.cast::<libc::sockaddr_in>() };
            std::net::Ipv4Addr::from(address.sin_addr.s_addr.to_ne_bytes()).to_string()
        }
        libc::AF_INET6
            if entry.ai_addrlen as usize >= std::mem::size_of::<libc::sockaddr_in6>() =>
        {
            // SAFETY: family/length match sockaddr_in6 and the successful
            // getaddrinfo allocation remains live under the guard.
            let address = unsafe { &*entry.ai_addr.cast::<libc::sockaddr_in6>() };
            std::net::Ipv6Addr::from(address.sin6_addr.s6_addr).to_string()
        }
        _ => return Err(fail("Invalid resolved address")),
    };
    Ok(ip.into_bytes())
}
#[cfg(not(unix))]
fn resolve(host: &[u8], port: i32, _config: &Config) -> io::Result<Vec<u8>> {
    let host = std::str::from_utf8(c_string(host))
        .map_err(|_| fail("Non-UTF8 host resolution is unvalidated on this platform"))?;
    (host, port as u16)
        .to_socket_addrs()?
        .next()
        .map(|address| address.ip().to_string().into_bytes())
        .ok_or_else(|| fail("Invalid resolved address"))
}

impl Manager<'_> {
    fn meet(&mut self, index: usize, reference: usize) -> io::Result<()> {
        let n = self.nodes[reference].info.clone();
        let ip = resolve(&n.host, n.port, self.config)?;
        let mut cmd = vec![
            b"CLUSTER".to_vec(),
            b"MEET".to_vec(),
            ip,
            n.port.to_string().into_bytes(),
        ];
        if n.bus != 0 && i64::from(n.bus) != i64::from(n.port) + 10000 {
            cmd.push(n.bus.to_string().into_bytes());
        }
        self.command(index, &cmd)?;
        Ok(())
    }
    fn create(&mut self) -> io::Result<bool> {
        for addr in &self.options.args {
            let Some((host, port, _)) = address(addr) else {
                let _ = crate::stdio::stderr().write_all(
                    &[
                        b"Invalid address format: ".as_slice(),
                        c_string(addr),
                        b"\n",
                    ]
                    .concat(),
                );
                return Ok(false);
            };
            let i = self.open(host, port)?;
            self.ensure_cluster(i)?;
            self.refresh(i)?;
            self.ensure_empty(i)?;
        }
        let count = self.nodes.len();
        let replicas = self.options.replicas;
        let masters = if replicas >= 0 {
            count / (replicas as usize + 1)
        } else {
            0
        };
        if masters < 3 {
            cluster_log(
                2,
                &format!(
                    "*** ERROR: Invalid configuration for cluster creation.\n*** Redis Cluster requires at least 3 master nodes.\n*** This is not possible with {count} nodes and {replicas} replicas per node."
                ),
            );
            logln!(
                2,
                "\n*** At least {} nodes are required.",
                3i64 * (i64::from(replicas) + 1)
            );
            return Ok(false);
        }
        logln!(
            0,
            ">>> Performing hash slots allocation on {count} nodes..."
        );
        // Interleave hosts in first-seen order before selecting masters.
        let mut hosts: Vec<NodeHost> = vec![];
        for node in &self.nodes {
            if !hosts.contains(&node.info.host) {
                hosts.push(node.info.host.clone());
            }
        }
        let mut order = vec![];
        let mut offset = 0;
        while order.len() < count {
            for host in &hosts {
                if let Some((i, _)) = self
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| &n.info.host == host)
                    .nth(offset)
                {
                    order.push(i);
                }
            }
            offset += 1;
        }
        let mut cursor = 0.0f32;
        let per = 16384.0f32 / masters as f32;
        let mut first = 0u16;
        for (m, &i) in order.iter().take(masters).enumerate() {
            let last = if m == masters - 1 {
                16383
            } else {
                (cursor + per - 1.0)
                    .round()
                    .clamp(f32::from(first), 16383.0) as u16
            };
            crate::cli_println!("Master[{m}] -> Slots {first} - {last}");
            self.nodes[i].info.slots.extend(first..=last);
            first = last + 1;
            cursor += per;
        }
        let mut unused = order[masters..].to_vec();
        if !unused.is_empty() {
            unused.rotate_left(1);
        }
        let mut assignments = vec![];
        for &master in order.iter().take(masters) {
            for _ in 0..replicas {
                if unused.is_empty() {
                    break;
                }
                let pos = unused
                    .iter()
                    .position(|&i| self.nodes[i].info.host != self.nodes[master].info.host)
                    .unwrap_or(0);
                let replica = unused.remove(pos);
                assignments.push((replica, master));
            }
        }
        if !unused.is_empty() {
            crate::cli_println!("Adding extra replicas...");
            for (p, replica) in unused.into_iter().enumerate() {
                assignments.push((replica, order[p % masters]));
            }
        }
        for &(replica, master) in &assignments {
            let id = self.nodes[master].info.id.clone();
            self.nodes[replica].info.replica = Some(id);
            self.nodes[replica].info.dirty = true;
            {
                let _ = crate::stdio::stdout().write_all(
                    &[
                        b"Adding replica ".to_vec(),
                        (self.nodes[replica].info.address()).to_vec(),
                        b" to ".to_vec(),
                        (self.nodes[master].info.address()).to_vec(),
                        b"\n".to_vec(),
                    ]
                    .concat(),
                );
            };
        }
        let mut layout: Vec<_> = self.nodes.iter().map(|n| n.info.clone()).collect();
        optimize_anti_affinity(&mut layout);
        for (node, info) in self.nodes.iter_mut().zip(layout) {
            node.info = info;
        }
        assignments = self
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(replica, node)| {
                node.info
                    .replica
                    .as_ref()
                    .and_then(|id| self.nodes.iter().position(|n| &n.info.id == id))
                    .map(|master| (replica, master))
            })
            .collect();
        self.show_nodes();
        let yes =
            self.options.yes || std::env::var_os("REDISCLI_CLUSTER_YES").is_some_and(|v| v == "1");
        if !confirm("Can I set the above configuration?", yes)? {
            return Ok(true);
        }
        for i in 0..count {
            if !self.nodes[i].info.master() {
                continue;
            }
            let mut cmd = words(&["CLUSTER", "ADDSLOTS"]);
            cmd.extend(
                self.nodes[i]
                    .info
                    .slots
                    .iter()
                    .map(|s| s.to_string().into_bytes()),
            );
            self.command(i, &cmd)?;
        }
        logln!(0, ">>> Nodes configuration updated");
        logln!(0, ">>> Assign a different config epoch to each node");
        for i in 0..count {
            self.cmd(i, &["CLUSTER", "SET-CONFIG-EPOCH", &(i + 1).to_string()])?;
        }
        logln!(0, ">>> Sending CLUSTER MEET messages to join the cluster");
        for i in 1..count {
            self.meet(i, 0)?;
        }
        std::thread::sleep(Duration::from_secs(1));
        self.wait_join()?;
        for (replica, master) in assignments {
            let id = self.nodes[master].info.id.clone();
            self.command(replica, &id_command(&["CLUSTER", "REPLICATE"], &id))?;
        }
        let host = self.nodes[0].info.host.clone();
        let port = self.nodes[0].info.port;
        self.load(host, port)?;
        self.check(false, false)?;
        Ok(true)
    }
    fn add_node(&mut self) -> io::Result<bool> {
        let Some((host, port, _)) = address(&self.options.args[0]) else {
            crate::cli_eprint!("{INVALID_HOST}");
            return Ok(false);
        };
        let Some((refhost, refport, _)) = address(&self.options.args[1]) else {
            crate::cli_eprint!("{INVALID_HOST}");
            return Ok(false);
        };
        cluster_log_raw(
            0,
            &[
                b">>> Adding node ".as_slice(),
                &host,
                format!(":{port} to cluster ").as_bytes(),
                &refhost,
                format!(":{refport}\n").as_bytes(),
            ]
            .concat(),
        );
        self.load(refhost, refport)?;
        if !self.check(false, false)? {
            return Ok(false);
        }
        let master = if self.options.slave {
            if let Some(id) = &self.options.master_id {
                let Some(i) = self.find_id(id) else {
                    log_id(2, b"[ERR] No such master ID ", id, b"\n");
                    return Ok(false);
                };
                Some(i)
            } else {
                let i = self
                    .least_replicas(None)
                    .ok_or_else(|| fail("No master available"))?;
                {
                    let _ = crate::stdio::stdout().write_all(
                        &[
                            b"Automatically selected master ".to_vec(),
                            (self.nodes[i].info.address()).to_vec(),
                            b"\n".to_vec(),
                        ]
                        .concat(),
                    );
                };
                Some(i)
            }
        } else {
            None
        };
        let new = self.open(host, port)?;
        self.ensure_cluster(new)?;
        self.refresh(new)?;
        self.ensure_empty(new)?;
        if master.is_none() {
            logln!(0, ">>> Getting functions from cluster");
            let dump = self.nodes[0]
                .session
                .command(&words(&["FUNCTION", "DUMP"]))?;
            match dump {
                Reply::Error(e) => logln!(
                    0,
                    ">>> Failed retrieving Functions from the cluster, skip this step as Redis version do not support function command (error = '{}')",
                    text(&e)
                ),
                Reply::Bulk(data) => {
                    cluster_log_raw(
                        0,
                        &[
                            b">>> Send FUNCTION LIST to ".to_vec(),
                            (self.nodes[new].info.address()).to_vec(),
                            b" to verify there is no functions in it\n".to_vec(),
                        ]
                        .concat(),
                    );
                    if let Reply::Array(list) = self.cmd(new, &["FUNCTION", "LIST"])?
                        && !list.is_empty()
                    {
                        cluster_log(
                            2,
                            ">>> New node already contains functions and can not be added to the cluster. Use FUNCTION FLUSH and try again.\r\n",
                        );
                        return Ok(false);
                    }
                    cluster_log_raw(
                        0,
                        &[
                            b">>> Send FUNCTION RESTORE to ".to_vec(),
                            (self.nodes[new].info.address()).to_vec(),
                            b"\n".to_vec(),
                        ]
                        .concat(),
                    );
                    self.command(new, &[b"FUNCTION".to_vec(), b"RESTORE".to_vec(), data])?;
                }
                _ => return Err(fail("unexpected FUNCTION DUMP reply")),
            }
        }
        cluster_log_raw(
            0,
            &[
                b">>> Send CLUSTER MEET to node ".to_vec(),
                (self.nodes[new].info.address()).to_vec(),
                b" to make it join the cluster.\n".to_vec(),
            ]
            .concat(),
        );
        self.meet(new, 0)?;
        if let Some(master) = master {
            std::thread::sleep(Duration::from_secs(1));
            self.wait_join()?;
            cluster_log_raw(
                0,
                &[
                    b">>> Configure node as replica of ".to_vec(),
                    (self.nodes[master].info.address()).to_vec(),
                    b".\n".to_vec(),
                ]
                .concat(),
            );
            let id = self.nodes[master].info.id.clone();
            self.command(new, &id_command(&["CLUSTER", "REPLICATE"], &id))?;
        }
        logln!(3, "[OK] New node added correctly.");
        Ok(true)
    }
    fn find_id(&self, id: &[u8]) -> Option<usize> {
        // Source lowercases the query only, then compares unchanged stored IDs.
        self.nodes
            .iter()
            .position(|n| id_matches_lowered_query(&n.info.id, id))
    }
    fn least_replicas(&self, exclude: Option<usize>) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(i, n)| Some(*i) != exclude && n.info.master())
            .min_by_key(|(_, n)| {
                self.nodes
                    .iter()
                    .filter(|r| r.info.replica.as_deref() == Some(n.info.id.as_slice()))
                    .count()
            })
            .map(|(i, _)| i)
    }
    fn delete_node(&mut self) -> io::Result<bool> {
        let Some((host, port, _)) = address(&self.options.args[0]) else {
            crate::cli_eprint!("{INVALID_HOST}");
            return Ok(false);
        };
        let id = c_string(&self.options.args[1]).to_vec();
        log_id(
            0,
            b">>> Removing node ",
            &id,
            &[
                b" from cluster ".as_slice(),
                &host,
                format!(":{port}\n").as_bytes(),
            ]
            .concat(),
        );
        self.load(host, port)?;
        let Some(deleted) = self.find_id(&id) else {
            log_id(2, b"[ERR] No such node ID ", &id, b"\n");
            return Ok(false);
        };
        if !self.nodes[deleted].info.slots.is_empty() {
            cluster_log_raw(
                2,
                &[
                    b"[ERR] Node ".to_vec(),
                    (self.nodes[deleted].info.address()).to_vec(),
                    b" is not empty! Reshard data away and try again.\n".to_vec(),
                ]
                .concat(),
            );
            return Ok(false);
        }
        logln!(0, ">>> Sending CLUSTER FORGET messages to the cluster...");
        for i in 0..self.nodes.len() {
            if i == deleted {
                continue;
            }
            if self.nodes[i]
                .info
                .replica
                .as_ref()
                .is_some_and(|replica| replica_matches_delete_query(replica, &id))
            {
                let master = self
                    .least_replicas(Some(deleted))
                    .ok_or_else(|| fail("No replacement master"))?;
                cluster_log_raw(
                    0,
                    &[
                        b">>> ".to_vec(),
                        (self.nodes[i].info.address()).to_vec(),
                        b" as replica of ".to_vec(),
                        (self.nodes[master].info.address()).to_vec(),
                        b"\n".to_vec(),
                    ]
                    .concat(),
                );
                let mid = self.nodes[master].info.id.clone();
                self.command(i, &id_command(&["CLUSTER", "REPLICATE"], &mid))?;
            }
            self.command(i, &id_command(&["CLUSTER", "FORGET"], &id))?;
        }
        logln!(0, ">>> Sending CLUSTER RESET SOFT to the deleted node.");
        self.cmd(deleted, &["CLUSTER", "RESET", "SOFT"])?;
        Ok(true)
    }
    fn asm_enabled(&mut self) -> io::Result<bool> {
        for i in 0..self.nodes.len() {
            let info = payload(self.cmd(i, &["INFO", "SERVER"])?)?;
            let version = String::from_utf8_lossy(&info)
                .lines()
                .find_map(|l| l.strip_prefix("redis_version:").map(str::to_owned));
            if !version
                .is_some_and(|v| crate::help::version_supported(v.as_bytes(), Some(b"8.4.0")))
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn asm_state(&mut self, index: usize, id: &[u8]) -> io::Result<i32> {
        let reply = self.command(
            index,
            &[
                b"CLUSTER".to_vec(),
                b"MIGRATION".to_vec(),
                b"STATUS".to_vec(),
                b"ID".to_vec(),
                id.to_vec(),
            ],
        )?;
        let Reply::Array(tasks) = reply else {
            return Ok(0);
        };
        let Some(task) = tasks.first() else {
            return Ok(0);
        };
        let pairs: Vec<_> = match task {
            Reply::Map(v) => v.iter().map(|(k, v)| (k, v)).collect(),
            Reply::Array(v) => v.chunks_exact(2).map(|p| (&p[0], &p[1])).collect(),
            _ => return Ok(0),
        };
        for (k, v) in pairs {
            if let (Reply::Bulk(k), Reply::Bulk(v)) = (k, v)
                && k == b"state"
            {
                return Ok(match v.as_slice() {
                    b"canceled" => 2,
                    b"completed" => 3,
                    _ => 1,
                });
            }
        }
        Ok(0)
    }
    fn atomic_move(
        &mut self,
        src: usize,
        dst: usize,
        slots: &[u16],
        quiet: bool,
    ) -> io::Result<()> {
        if slots.is_empty() {
            return Ok(());
        }
        let ordered: BTreeSet<_> = slots.iter().copied().collect();
        let mut cmd = words(&["CLUSTER", "MIGRATION", "IMPORT"]);
        for (a, b) in ranges(&ordered) {
            cmd.push(a.to_string().into_bytes());
            cmd.push(b.to_string().into_bytes());
        }
        let id = payload(self.command(dst, &cmd)?)?;
        if !quiet {
            crate::cli_print!("Waiting for migration task {} to complete", text(&id));
            crate::stdio::stdout().flush()?;
        }
        let timeout = if self.options.timeout_explicit {
            self.options.timeout
        } else {
            3600000
        };
        let start = Instant::now();
        loop {
            let target = self.asm_state(dst, &id)?;
            let source = self.asm_state(src, &id)?;
            if target == 3 && source == 3 {
                break;
            }
            if target == 2 || source == 2 {
                return Err(fail("atomic slot migration is canceled"));
            }
            if timeout > 0 && start.elapsed() >= Duration::from_millis(timeout as u64) {
                let _ = self.command(
                    dst,
                    &[
                        b"CLUSTER".to_vec(),
                        b"MIGRATION".to_vec(),
                        b"CANCEL".to_vec(),
                        b"ID".to_vec(),
                        id.clone(),
                    ],
                );
                return Err(fail(format!(
                    "timed out after {timeout} ms, task {} cancelled",
                    text(&id)
                )));
            }
            if !quiet {
                crate::cli_print!(".");
                crate::stdio::stdout().flush()?;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        if !quiet {
            crate::cli_println!();
        }
        for &slot in slots {
            self.nodes[src].info.slots.remove(&slot);
            self.nodes[dst].info.slots.insert(slot);
        }
        Ok(())
    }
    fn migration_auth(&self, cmd: &mut Vec<Vec<u8>>) {
        if let Some(auth) = &self.config.auth {
            if let Some(user) = &self.config.user {
                cmd.push(b"AUTH2".to_vec());
                cmd.push(c_string(user).to_vec());
            } else {
                cmd.push(b"AUTH".to_vec());
            }
            cmd.push(c_string(auth).to_vec());
        }
    }
    fn move_slot(
        &mut self,
        src: usize,
        dst: usize,
        slot: u16,
        options: MoveSlotOptions,
    ) -> io::Result<()> {
        let MoveSlotOptions { quiet, cold, .. } = options;
        let source = self.nodes[src].info.clone();
        let target = self.nodes[dst].info.clone();
        let s = slot.to_string();
        if !quiet {
            {
                let _ = crate::stdio::stdout().write_all(
                    &[
                        format!("Moving slot {slot} from ").into_bytes(),
                        (source.address()).to_vec(),
                        b" to ".to_vec(),
                        (target.address()).to_vec(),
                        b": ".to_vec(),
                    ]
                    .concat(),
                );
            };
            crate::stdio::stdout().flush()?;
        }
        if !cold {
            self.command(
                dst,
                &move_slot_setslot_args(&s, MoveSlotState::Importing, &source.id),
            )?;
            self.command(
                src,
                &move_slot_setslot_args(&s, MoveSlotState::Migrating, &target.id),
            )?;
        }
        loop {
            let reply = self.cmd(
                src,
                &[
                    "CLUSTER",
                    "GETKEYSINSLOT",
                    &s,
                    &self.options.pipeline.to_string(),
                ],
            )?;
            let Reply::Array(keys) = reply else {
                return Err(fail("Unexpected GETKEYSINSLOT reply"));
            };
            if keys.is_empty() {
                break;
            }
            let keys: Vec<Vec<u8>> = keys.into_iter().map(payload).collect::<io::Result<_>>()?;
            let count = keys.len();
            let cmd =
                migrate_keys_command(self.config, &target, self.options.timeout, false, &keys);
            let mut reply = self.nodes[src].session.command(&cmd)?;
            if let Reply::Error(error) = &reply {
                let busy = error.windows(7).any(|v| v == b"BUSYKEY");
                if busy {
                    logln!(1, "\n*** Target key exists");
                    if !self.options.replace {
                        logln!(1, "*** Checking key values on both nodes...");
                        let mut digest = words(&["DEBUG", "DIGEST-VALUE"]);
                        digest.extend(keys.clone());
                        let a = self.command(src, &digest)?;
                        let b = self.command(dst, &digest)?;
                        let diffs = different_digest_keys(&keys, a, b)?;
                        if !diffs.is_empty() {
                            cluster_log_raw(2, &[b"*** Found ".to_vec(), format!("{}", diffs.len()).into_bytes(), b" key(s) in both source node and target node having different values.\n    Source node: ".to_vec(), (source.address()).to_vec(), b"\n    Target node: ".to_vec(), (target.address()).to_vec(), b"\n    Keys(s):\n".to_vec()].concat());
                            for key in diffs {
                                if color_term() {
                                    crate::stdio::stdout().write_all(b"\x1b[31;1m")?;
                                }
                                crate::stdio::stdout().write_all(b"    - ")?;
                                crate::stdio::stdout().write_all(c_string(&key))?;
                                crate::stdio::stdout().write_all(b"\n")?;
                                if color_term() {
                                    crate::stdio::stdout().write_all(b"\x1b[0m")?;
                                }
                            }
                            logln!(
                                2,
                                "Please fix the above key(s) manually and try again or relaunch the command \nwith --cluster-replace option to force key overriding."
                            );
                            return Err(io::Error::other(ReportedDiagnostic(fail(
                                "MIGRATE conflict",
                            ))));
                        }
                    }
                    logln!(1, "*** Replacing target keys...");
                    reply = self.nodes[src].session.command(&migrate_keys_command(
                        self.config,
                        &target,
                        self.options.timeout,
                        true,
                        &keys,
                    ))?;
                } else if !self.slot_served(src, slot)? {
                    if self.options.command.as_deref() == Some(b"fix") {
                        cluster_log_raw(
                            1,
                            &[
                                b"*** Slot was not served, setting owner to node ".to_vec(),
                                (target.address()).to_vec(),
                                b".\n".to_vec(),
                            ]
                            .concat(),
                        );
                        self.command(
                            src,
                            &move_slot_setslot_args(&s, MoveSlotState::Node, &target.id),
                        )?;
                    }
                    reply = self.nodes[src].session.command(&cmd)?;
                }
            }
            if let Reply::Error(error) = reply {
                crate::cli_println!();
                return Err(fail(
                    [
                        b"Node ".to_vec(),
                        (source.address()).to_vec(),
                        b" replied with error:\n".to_vec(),
                        text(&error).into_bytes(),
                    ]
                    .concat(),
                ));
            }
            if !quiet {
                crate::cli_print!("{}", ".".repeat(count));
                crate::stdio::stdout().flush()?;
            }
        }
        if !cold {
            self.command(
                dst,
                &move_slot_setslot_args(&s, MoveSlotState::Node, &target.id),
            )?;
            if let Err(error) = self.command(
                src,
                &move_slot_setslot_args(&s, MoveSlotState::Node, &target.id),
            ) && !error_contains(&error, b"ERR Please use SETSLOT only with masters.")
            {
                return Err(error);
            }
            for i in 0..self.nodes.len() {
                if i != src && i != dst && self.nodes[i].info.master() {
                    self.command(
                        i,
                        &move_slot_setslot_args(&s, MoveSlotState::Node, &target.id),
                    )?;
                }
            }
        }
        options.update_cached_slot(&mut self.nodes[src].info.slots, slot, false);
        options.update_cached_slot(&mut self.nodes[dst].info.slots, slot, true);
        if !quiet {
            crate::cli_println!();
        }
        Ok(())
    }
    fn slot_served(&mut self, node: usize, slot: u16) -> io::Result<bool> {
        let Reply::Array(entries) = self.cmd(node, &["CLUSTER", "SLOTS"])? else {
            return Err(fail("Unexpected CLUSTER SLOTS reply"));
        };
        Ok(entries.iter().any(|entry|match entry{Reply::Array(fields) if fields.len()>=2=>matches!((&fields[0],&fields[1]),(Reply::Integer(first),Reply::Integer(last)) if i64::from(slot)>=*first&&i64::from(slot)<=*last),_=>false}))
    }
    fn reshard_table(&self, sources: &[usize], count: usize) -> Vec<(usize, u16)> {
        let mut sources = sources.to_vec();
        sources.sort_by_key(|&i| std::cmp::Reverse(self.nodes[i].info.slots.len()));
        let total: usize = sources
            .iter()
            .map(|&i| self.nodes[i].info.slots.len())
            .sum();
        if total == 0 {
            return vec![];
        }
        let mut table = vec![];
        for (pos, src) in sources.into_iter().enumerate() {
            let n = count as f32 / total as f32 * self.nodes[src].info.slots.len() as f32;
            let max = if pos == 0 { n.ceil() } else { n.floor() } as usize;
            for &slot in self.nodes[src].info.slots.iter().take(max) {
                if table.len() >= count {
                    break;
                }
                table.push((src, slot));
            }
        }
        table
    }
    fn input(prompt: &str, limit: usize) -> io::Result<Vec<u8>> {
        loop {
            crate::cli_print!("{prompt}");
            crate::stdio::stdout().flush()?;
            if let Ok(Some(line)) = read_input_chunk(&mut io::stdin().lock(), limit) {
                return Ok(line);
            }
        }
    }
    fn reshard(&mut self) -> io::Result<bool> {
        if !self.check(false, false)? {
            crate::cli_eprintln!("*** Please fix your cluster problems before resharding");
            return Ok(false);
        }
        let mut count = self.options.slots;
        if count == 0 {
            while count <= 0 || count > 16384 {
                count = atoi(&Self::input(
                    "How many slots do you want to move (from 1 to 16384)? ",
                    6,
                )?);
            }
        }
        let to = if let Some(v) = &self.options.to {
            v.clone()
        } else {
            loop {
                let line = Self::input("What is the receiving node ID? ", 255)?;
                if !line.is_empty() {
                    break line;
                }
            }
        };
        let Some(dst) = self.find_id(&to).filter(|&i| self.nodes[i].info.master()) else {
            log_id(
                2,
                b"*** The specified node (",
                &to,
                b") is not known or not a master, please retry.\n",
            );
            return Ok(false);
        };
        let from = if let Some(v) = &self.options.from {
            v.clone()
        } else {
            crate::cli_println!(
                "Please enter all the source node IDs.\n  Type 'all' to use all the nodes as source nodes for the hash slots.\n  Type 'done' once you entered all the source nodes IDs."
            );
            let mut ids = vec![];
            loop {
                let id = Self::input(&format!("Source node #{}: ", ids.len() + 1), 255)?;
                if id == b"all" {
                    ids = vec![id];
                    break;
                }
                if id == b"done" {
                    break;
                }
                let Some(src) = self.find_id(&id).filter(|&i| self.nodes[i].info.master()) else {
                    log_id(
                        2,
                        b"*** The specified node (",
                        &id,
                        b") is not known or not a master, please retry.\n",
                    );
                    return Ok(false);
                };
                if src == dst {
                    logln!(
                        2,
                        "*** It is not possible to use the target node as source node."
                    );
                    continue;
                }
                if !ids
                    .iter()
                    .any(|existing: &Vec<u8>| self.find_id(existing) == Some(src))
                {
                    ids.push(id);
                }
            }
            ids.join(&b',')
        };
        let mut sources = vec![];
        let source_ids: Vec<_> = from.split(|&c| c == b',').collect();
        for (position, id) in source_ids.iter().copied().enumerate() {
            if id == b"all" {
                sources = (0..self.nodes.len())
                    .filter(|&i| i != dst && self.nodes[i].info.master())
                    .collect();
                break;
            }
            if id.is_empty() && position == source_ids.len() - 1 {
                continue;
            }
            let Some(src) = self.find_id(id).filter(|&i| self.nodes[i].info.master()) else {
                log_id(
                    2,
                    b"*** The specified node (",
                    id,
                    b") is not known or not a master, please retry.\n",
                );
                return Ok(false);
            };
            if src == dst {
                logln!(
                    2,
                    "*** It is not possible to use the target node as source node."
                );
                continue;
            }
            if !sources.contains(&src) {
                sources.push(src);
            }
        }
        if sources.is_empty() {
            crate::cli_eprintln!("*** No source nodes given, operation aborted.");
            return Ok(false);
        }
        crate::cli_println!("\nReady to move {count} slots.\n  Source nodes:");
        for &src in &sources {
            self.print_node_info(src, 4);
        }
        crate::cli_println!("  Destination node:");
        self.print_node_info(dst, 4);
        crate::cli_println!("  Resharding plan:");
        let table = self.reshard_table(&sources, usize::try_from(count).unwrap_or_default());
        for &(src, slot) in &table {
            let _ = crate::stdio::stdout().write_all(&id_message(
                format!("    Moving slot {slot} from ").as_bytes(),
                &self.nodes[src].info.id,
                b"\n",
            ));
        }
        if !self.options.yes && !confirm_reshard()? {
            return Ok(false);
        }
        if self.asm_enabled()? {
            for src in sources {
                let slots: Vec<_> = table
                    .iter()
                    .filter(|(i, _)| *i == src)
                    .map(|(_, s)| *s)
                    .collect();
                if slots.is_empty() {
                    continue;
                }
                {
                    let _ = crate::stdio::stdout().write_all(
                        &[
                            b"Moving ".to_vec(),
                            format!("{}", slots.len()).into_bytes(),
                            b" slots from ".to_vec(),
                            (self.nodes[src].info.address()).to_vec(),
                            b" to ".to_vec(),
                            (self.nodes[dst].info.address()).to_vec(),
                            b"\n".to_vec(),
                        ]
                        .concat(),
                    );
                };
                self.atomic_move(src, dst, &slots, false)?;
            }
        } else {
            for (src, slot) in table {
                self.move_slot(
                    src,
                    dst,
                    slot,
                    MoveSlotOptions {
                        quiet: false,
                        cold: false,
                        update: false,
                    },
                )?;
            }
        }
        Ok(true)
    }
}
fn confirm_reshard() -> io::Result<bool> {
    crate::cli_print!("Do you want to proceed with the proposed reshard plan (yes/no)? ");
    crate::stdio::stdout().flush()?;
    read_confirmation(&mut io::stdin().lock())
}
impl Manager<'_> {
    fn rebalance(&mut self) -> io::Result<bool> {
        let mut weights = vec![1.0f32; self.nodes.len()];
        for raw in &self.options.weights {
            let Some(eq) = raw.iter().position(|&c| c == b'=') else {
                log_id(2, b"*** invalid input ", raw, b"\n");
                return Ok(false);
            };
            let prefix = lower_id_query(&raw[..eq]);
            let Some(i) = self
                .nodes
                .iter()
                .position(|n| id_has_lowered_prefix(&n.info.id, &raw[..eq]))
            else {
                log_id(2, b"*** No such master node ", &prefix, b"\n");
                return Ok(false);
            };
            weights[i] = atof(&raw[eq + 1..]) as f32;
        }
        let involved: Vec<_> = (0..self.nodes.len())
            .filter(|&i| {
                self.nodes[i].info.master()
                    && (self.options.use_empty_masters || !self.nodes[i].info.slots.is_empty())
            })
            .collect();
        if !self.check(true, false)? {
            logln!(2, "*** Please fix your cluster problems before rebalancing");
            return Ok(false);
        }
        let total: f32 = involved.iter().map(|&i| weights[i]).sum();
        if !total.is_finite() || total <= 0.0 {
            return Err(fail("Invalid total cluster weight"));
        }
        let mut balance = vec![0i32; self.nodes.len()];
        let (mut threshold, mut sum) = (false, 0i32);
        for &i in &involved {
            let expected = (16384.0f32 / total * weights[i]) as i32;
            let actual = self.nodes[i].info.slots.len() as i32;
            balance[i] = actual - expected;
            sum += balance[i];
            if self.options.threshold > 0.0
                && ((actual > 0
                    && (100.0 - 100.0 * f64::from(expected) / f64::from(actual)).abs()
                        > self.options.threshold)
                    || (actual == 0 && expected > 1))
            {
                threshold = true;
            }
        }
        if !threshold {
            logln!(
                1,
                "*** No rebalancing needed! All nodes are within the {:.2}% threshold.",
                self.options.threshold
            );
            return Ok(true);
        }
        while sum > 0 {
            let mut progress = false;
            for &i in &involved {
                if balance[i] <= 0 && sum > 0 {
                    balance[i] -= 1;
                    sum -= 1;
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        let mut sorted = involved.clone();
        sorted.sort_by_key(|&i| balance[i]);
        logln!(
            0,
            ">>> Rebalancing across {} nodes. Total weight = {:.2}",
            involved.len(),
            total
        );
        if self.config.verbose {
            for &i in &sorted {
                {
                    let _ = crate::stdio::stdout().write_all(
                        &[
                            (self.nodes[i].info.address()).to_vec(),
                            b" balance is ".to_vec(),
                            format!("{}", balance[i]).into_bytes(),
                            b" slots\n".to_vec(),
                        ]
                        .concat(),
                    );
                };
            }
        }
        let atomic = !self.options.simulate && self.asm_enabled()?;
        let (mut lo, mut hi) = (0, sorted.len().saturating_sub(1));
        while lo < hi {
            let (dst, src) = (sorted[lo], sorted[hi]);
            let count = balance[dst].unsigned_abs().min(balance[src].unsigned_abs()) as usize;
            if count > 0 {
                {
                    let _ = crate::stdio::stdout().write_all(
                        &[
                            format!("Moving {count} slots from ").into_bytes(),
                            (self.nodes[src].info.address()).to_vec(),
                            b" to ".to_vec(),
                            (self.nodes[dst].info.address()).to_vec(),
                            b"\n".to_vec(),
                        ]
                        .concat(),
                    );
                };
                let slots: Vec<_> = self.nodes[src]
                    .info
                    .slots
                    .iter()
                    .copied()
                    .take(count)
                    .collect();
                if slots.len() != count {
                    return Err(fail(
                        "*** Assertion failed: Reshard table != number of slots",
                    ));
                }
                if self.options.simulate {
                    crate::cli_print!("{}", "#".repeat(count));
                } else if atomic {
                    self.atomic_move(src, dst, &slots, true)?;
                    crate::cli_print!("{}", "#".repeat(count));
                } else {
                    for slot in slots {
                        self.move_slot(
                            src,
                            dst,
                            slot,
                            MoveSlotOptions {
                                quiet: true,
                                cold: false,
                                update: true,
                            },
                        )?;
                        crate::cli_print!("#");
                        crate::stdio::stdout().flush()?;
                    }
                }
                crate::cli_println!();
            }
            balance[dst] += count as i32;
            balance[src] -= count as i32;
            if balance[dst] == 0 {
                lo += 1;
            }
            if balance[src] == 0 {
                hi = hi.saturating_sub(1);
            }
            if count == 0 && balance[dst] != 0 && balance[src] != 0 {
                break;
            }
        }
        Ok(true)
    }
    fn set_timeout(&mut self) -> io::Result<bool> {
        let timeout = atoi(&self.options.args[1]);
        if timeout < 100 {
            crate::cli_eprintln!(
                "Setting a node timeout of less than 100 milliseconds is a bad idea."
            );
            return Ok(false);
        }
        logln!(0, ">>> Reconfiguring node timeout in every cluster node...");
        let (mut ok, mut errors) = (0, 0);
        for i in 0..self.nodes.len() {
            let result = self
                .cmd(
                    i,
                    &[
                        "CONFIG",
                        "SET",
                        "cluster-node-timeout",
                        &timeout.to_string(),
                    ],
                )
                .and_then(|_| self.cmd(i, &["CONFIG", "REWRITE"]));
            match result {
                Ok(_) => {
                    cluster_log_raw(
                        1,
                        &[
                            b"*** New timeout set for ".to_vec(),
                            (self.nodes[i].info.address()).to_vec(),
                            b"\n".to_vec(),
                        ]
                        .concat(),
                    );
                    ok += 1;
                }
                Err(e) => {
                    cluster_log_raw(
                        2,
                        &[
                            b"ERR setting node-timeout for ".to_vec(),
                            (self.nodes[i].info.address()).to_vec(),
                            b": ".to_vec(),
                            (reply_error(&e)).to_vec(),
                            b"\n".to_vec(),
                        ]
                        .concat(),
                    );
                    errors += 1;
                }
            }
        }
        logln!(0, ">>> New node timeout set. {ok} OK, {errors} ERR.");
        Ok(true)
    }
    fn call(&mut self) -> io::Result<bool> {
        let args: Vec<_> = self.options.args[1..]
            .iter()
            .map(|v| c_string(v).to_vec())
            .collect();
        cluster_log(0, ">>> Calling");
        for arg in &args {
            crate::stdio::stdout().write_all(b" ")?;
            crate::stdio::stdout().write_all(c_string(arg))?;
        }
        crate::cli_println!();
        for i in 0..self.nodes.len() {
            if (self.options.only_masters && !self.nodes[i].info.master())
                || (self.options.only_replicas && self.nodes[i].info.master())
            {
                continue;
            }
            match self.nodes[i].session.command(&args) {
                Ok(reply) => {
                    crate::stdio::stdout().write_all(&call_reply_line(
                        &self.nodes[i].info.address(),
                        &reply,
                        self.config,
                    ))?;
                }
                Err(_) => {
                    let _ = crate::stdio::stdout().write_all(
                        &[
                            (self.nodes[i].info.address()).to_vec(),
                            b": Failed!\n".to_vec(),
                        ]
                        .concat(),
                    );
                }
            }
        }
        Ok(true)
    }
    fn check_fix_danger(&self, kind: &str) -> io::Result<()> {
        if self.unreachable > 0 && !self.options.fix_with_unreachable_masters {
            let message = format!(
                "*** Fixing {kind} with {} unreachable masters is dangerous: redis-cli will assume that slots about masters that are not reachable are not covered, and will try to reassign them to the reachable nodes. This can cause data loss and is rarely what you want to do. If you really want to proceed use the --cluster-fix-with-unreachable-masters option.",
                self.unreachable
            );
            logln!(1, "{message}");
            return Err(io::Error::other(ReportedDiagnostic(fail(message))));
        }
        Ok(())
    }
    fn owners(&mut self, slot: u16) -> io::Result<Vec<(usize, i64)>> {
        let mut owners = vec![];
        for i in 0..self.nodes.len() {
            if !self.nodes[i].info.master() {
                continue;
            }
            let count = number(self.cmd(i, &["CLUSTER", "COUNTKEYSINSLOT", &slot.to_string()])?)?;
            if count > 0 || self.nodes[i].info.slots.contains(&slot) {
                owners.push((i, count));
            }
        }
        Ok(owners)
    }
    fn set_owner(&mut self, slot: u16, owner: usize, clear: bool) -> io::Result<()> {
        let s = slot.to_string();
        self.cmd(owner, &["MULTI"])?;
        self.cmd(owner, &["CLUSTER", "DELSLOTS", &s])?;
        self.cmd(owner, &["CLUSTER", "ADDSLOTS", &s])?;
        if clear {
            self.cmd(owner, &["CLUSTER", "SETSLOT", &s, "STABLE"])?;
        }
        self.cmd(owner, &["CLUSTER", "BUMPEPOCH"])?;
        let Reply::Array(results) = self.cmd(owner, &["EXEC"])? else {
            return Err(fail("Unexpected slot owner EXEC reply"));
        };
        if let Some(Reply::Error(error)) = results.get(1) {
            return Err(fail(
                [
                    b"Node ".to_vec(),
                    (self.nodes[owner].info.address()).to_vec(),
                    b" replied with error:\n".to_vec(),
                    text(error).into_bytes(),
                ]
                .concat(),
            ));
        }
        self.nodes[owner].info.slots.insert(slot);
        Ok(())
    }
    fn clear_slot(&mut self, node: usize, slot: u16) -> io::Result<()> {
        self.cmd(node, &["CLUSTER", "SETSLOT", &slot.to_string(), "STABLE"])?;
        self.nodes[node].info.migrating.remove(&slot);
        self.nodes[node].info.importing.remove(&slot);
        Ok(())
    }
    // Unlike shared owners(), source FixOpenSlot does not count keys on
    // configured owners. Keep multiple-owner discovery/counting independent.
    fn fix_open_owners(&mut self, slot: u16) -> io::Result<Vec<(usize, i64)>> {
        let mut owners = Vec::new();
        for i in 0..self.nodes.len() {
            if !self.nodes[i].info.master() {
                continue;
            }
            if !fix_open_needs_count(&self.nodes[i].info, slot) {
                owners.push((i, 0));
                continue;
            }
            let count = number(self.cmd(i, &["CLUSTER", "COUNTKEYSINSLOT", &slot.to_string()])?)?;
            if count > 0 {
                cluster_log_raw(
                    1,
                    &[
                        format!("*** Found keys about slot {slot} in non-owner node ").into_bytes(),
                        (self.nodes[i].info.address()).to_vec(),
                        b"!\n".to_vec(),
                    ]
                    .concat(),
                );
                owners.push((i, count));
            }
        }
        Ok(owners)
    }
    fn fix_open(&mut self, slot: u16) -> io::Result<()> {
        self.check_fix_danger("open slots")?;
        logln!(0, ">>> Fixing open slot {slot}");
        let owners = self.fix_open_owners(slot)?;
        let mut owner = if owners.len() == 1 {
            Some(owners[0].0)
        } else {
            None
        };
        let mut migrating = vec![];
        let mut importing = vec![];
        for i in 0..self.nodes.len() {
            if !self.nodes[i].info.master() {
                continue;
            }
            let (is_migrating, is_importing) = open_slot_membership(&self.nodes[i].info, slot);
            if is_migrating {
                migrating.push(i);
            } else if is_importing {
                importing.push(i);
            } else if Some(i) != owner
                && number(self.cmd(i, &["CLUSTER", "COUNTKEYSINSLOT", &slot.to_string()])?)? > 0
            {
                cluster_log_raw(
                    1,
                    &[
                        format!("*** Found keys about slot {slot} in node ").into_bytes(),
                        (self.nodes[i].info.address()).to_vec(),
                        b"!\n".to_vec(),
                    ]
                    .concat(),
                );
                importing.push(i);
            }
        }
        let migrating_str = migrating
            .iter()
            .map(|&i| self.nodes[i].info.address())
            .collect::<Vec<_>>()
            .join(&b',');
        let importing_str = importing
            .iter()
            .map(|&i| self.nodes[i].info.address())
            .collect::<Vec<_>>()
            .join(&b',');
        if !migrating_str.is_empty() {
            let _ = crate::stdio::stdout()
                .write_all(&[b"Set as migrating in: ".as_slice(), &migrating_str, b"\n"].concat());
        }
        if !importing_str.is_empty() {
            let _ = crate::stdio::stdout()
                .write_all(&[b"Set as importing in: ".as_slice(), &importing_str, b"\n"].concat());
        }
        if owner.is_none() {
            logln!(
                0,
                ">>> No single clear owner for the slot, selecting an owner by # of keys..."
            );
            let mut counts = vec![];
            for i in 0..self.nodes.len() {
                if self.nodes[i].info.master() {
                    counts.push((
                        i,
                        number(self.cmd(i, &["CLUSTER", "COUNTKEYSINSLOT", &slot.to_string()])?)?,
                    ));
                }
            }
            let Some(selected) = most_keys(&counts) else {
                return Err(fail("[ERR] Can't select a slot owner. Impossible to fix."));
            };
            cluster_log_raw(
                1,
                &[
                    b"*** Configuring ".to_vec(),
                    (self.nodes[selected].info.address()).to_vec(),
                    b" as the slot owner\n".to_vec(),
                ]
                .concat(),
            );
            self.clear_slot(selected, slot)?;
            self.set_owner(slot, selected, false)?;
            owner = Some(selected);
            migrating.retain(|i| *i != selected);
            importing.retain(|i| *i != selected);
        }
        let owner =
            owner.ok_or_else(|| fail("[ERR] Can't select a slot owner. Impossible to fix."))?;
        let id = self.nodes[owner].info.id.clone();
        let s = slot.to_string();
        if owners.len() > 1 {
            for &(i, _) in &owners {
                if i == owner {
                    continue;
                }
                let _ = self.cmd(i, &["CLUSTER", "DELSLOTS", &s]);
                self.nodes[i].info.slots.remove(&slot);
                self.command(i, &id_command(&["CLUSTER", "SETSLOT", &s, "NODE"], &id))?;
                self.command(
                    i,
                    &id_command(&["CLUSTER", "SETSLOT", &s, "IMPORTING"], &id),
                )?;
                importing.retain(|n| *n != i);
                importing.push(i);
                migrating.retain(|n| *n != i);
            }
        }
        if migrating.len() == 1 && importing.len() == 1 {
            let (src, dst) = (migrating[0], importing[0]);
            cluster_log_raw(
                0,
                &[
                    format!(">>> Case 1: Moving slot {slot} from ").into_bytes(),
                    (self.nodes[src].info.address()).to_vec(),
                    b" to ".to_vec(),
                    (self.nodes[dst].info.address()).to_vec(),
                    b"\n".to_vec(),
                ]
                .concat(),
            );
            self.move_slot(
                src,
                dst,
                slot,
                MoveSlotOptions {
                    quiet: false,
                    cold: false,
                    update: true,
                },
            )?;
            return Ok(());
        }
        if migrating.is_empty() && !importing.is_empty() {
            cluster_log_raw(
                0,
                &[
                    format!(">>> Case 2: Moving all the {slot} slot keys to its owner ")
                        .into_bytes(),
                    (self.nodes[owner].info.address()).to_vec(),
                    b"\n".to_vec(),
                ]
                .concat(),
            );
            for i in importing {
                if i == owner {
                    continue;
                }
                self.move_slot(
                    i,
                    owner,
                    slot,
                    MoveSlotOptions {
                        quiet: false,
                        cold: true,
                        update: false,
                    },
                )?;
                cluster_log_raw(
                    0,
                    &[
                        format!(">>> Setting {slot} as STABLE in ").into_bytes(),
                        (self.nodes[i].info.address()).to_vec(),
                        b"\n".to_vec(),
                    ]
                    .concat(),
                );
                self.clear_slot(i, slot)?;
            }
            for i in 0..self.nodes.len() {
                if i != owner && self.nodes[i].info.master() {
                    self.command(i, &id_command(&["CLUSTER", "SETSLOT", &s, "NODE"], &id))?;
                }
            }
            return Ok(());
        }
        if migrating.len() == 1 && importing.len() > 1 {
            let src = migrating[0];
            let target =
                first_slot_peer(&self.nodes[src].info.migrating_raw, slot).map(<[u8]>::to_vec);
            let mut dst = None;
            let mut can_fix = true;
            for &i in &importing {
                if number(self.cmd(i, &["CLUSTER", "COUNTKEYSINSLOT", &s])?)? > 0 {
                    can_fix = false;
                    break;
                }
                if target.as_deref() == Some(self.nodes[i].info.id.as_slice()) {
                    dst = Some(i);
                }
            }
            if can_fix {
                if let Some(dst) = dst {
                    cluster_log_raw(
                        0,
                        &[
                            format!(">>> Case 3: Moving slot {slot} from ").into_bytes(),
                            (self.nodes[src].info.address()).to_vec(),
                            b" to ".to_vec(),
                            (self.nodes[dst].info.address()).to_vec(),
                            b" and closing it on all the other importing nodes.\n".to_vec(),
                        ]
                        .concat(),
                    );
                    self.move_slot(
                        src,
                        dst,
                        slot,
                        MoveSlotOptions {
                            quiet: false,
                            cold: false,
                            update: false,
                        },
                    )?;
                    for i in importing {
                        if i != dst {
                            self.clear_slot(i, slot)?;
                        }
                    }
                } else {
                    logln!(
                        0,
                        ">>> Case 3: Closing slot {slot} on both migrating and importing nodes."
                    );
                    self.clear_slot(src, slot)?;
                    for i in importing {
                        self.clear_slot(i, slot)?;
                    }
                }
                return Ok(());
            }
        }
        if importing.is_empty() && migrating.len() == 1 {
            let src = migrating[0];
            let empty = if src == owner {
                true
            } else {
                matches!(self.cmd(src,&["CLUSTER","GETKEYSINSLOT",&s,"10"])?,Reply::Array(keys)if keys.is_empty())
            };
            if empty {
                cluster_log_raw(
                    0,
                    &[
                        format!(">>> Case 4: Closing slot {slot} on ").into_bytes(),
                        (self.nodes[src].info.address()).to_vec(),
                        b"\n".to_vec(),
                    ]
                    .concat(),
                );
                self.clear_slot(src, slot)?;
                return Ok(());
            }
        }
        Err(fail([b"[ERR] Sorry, redis-cli can't fix this slot yet (work in progress). Slot is set as migrating in ".as_slice(), &migrating_str, b", as importing in ", &importing_str, b", owner is ", &self.nodes[owner].info.address()].concat()))
    }
    fn fix_coverage(&mut self, covered: &BTreeSet<u16>) -> io::Result<bool> {
        self.check_fix_danger("slots coverage")?;
        logln!(0, ">>> Fixing slots coverage...");
        let mut groups: [Vec<(u16, Vec<usize>)>; 3] = Default::default();
        for slot in 0..16384u16 {
            if covered.contains(&slot) {
                continue;
            }
            let mut holders = vec![];
            for i in 0..self.nodes.len() {
                if !self.nodes[i].info.master() {
                    continue;
                }
                if let Reply::Array(keys) =
                    self.cmd(i, &["CLUSTER", "GETKEYSINSLOT", &slot.to_string(), "1"])?
                    && !keys.is_empty()
                {
                    holders.push(i);
                }
            }
            groups[holders.len().min(2)].push((slot, holders));
        }
        let mut fixed = 0;
        for (kind, group) in groups.into_iter().enumerate() {
            if group.is_empty() {
                continue;
            }
            let (desc, prompt) = match kind {
                0 => (
                    "no keys across the cluster",
                    "Fix these slots by covering with a random node?",
                ),
                1 => (
                    "keys in just one node",
                    "Fix these slots by covering with those nodes?",
                ),
                _ => (
                    "keys in multiple nodes",
                    "Fix these slots by moving keys into a single node?",
                ),
            };
            crate::cli_println!("The following uncovered slots have {desc}:");
            crate::cli_println!(
                "{}",
                slots_string(&group.iter().map(|(slot, _)| *slot).collect())
            );
            // Source intentionally ignores --cluster-yes for every coverage fix prompt.
            if !confirm(prompt, false)? {
                continue;
            }
            for (slot, holders) in group {
                let owner = if kind == 0 {
                    let masters: Vec<_> = (0..self.nodes.len())
                        .filter(|&i| self.nodes[i].info.master())
                        .collect();
                    if masters.is_empty() {
                        return Err(fail("No master available for uncovered slot"));
                    }
                    let seed = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos();
                    masters[(seed as usize) % masters.len()]
                } else if kind == 1 {
                    holders[0]
                } else {
                    let mut counts = vec![];
                    for &i in &holders {
                        counts.push((
                            i,
                            number(
                                self.cmd(i, &["CLUSTER", "COUNTKEYSINSLOT", &slot.to_string()])?,
                            )?,
                        ));
                    }
                    most_keys(&counts)
                        .ok_or_else(|| fail("No owner selected for uncovered slot"))?
                };
                if kind == 2 {
                    cluster_log_raw(
                        0,
                        &[
                            format!(">>> Covering slot {slot} moving keys to ").into_bytes(),
                            (self.nodes[owner].info.address()).to_vec(),
                            b"\n".to_vec(),
                        ]
                        .concat(),
                    );
                } else {
                    cluster_log_raw(
                        0,
                        &[
                            format!(">>> Covering slot {slot} with ").into_bytes(),
                            (self.nodes[owner].info.address()).to_vec(),
                            b"\n".to_vec(),
                        ]
                        .concat(),
                    );
                }
                self.set_owner(slot, owner, kind == 2)?;
                fixed += 1;
                if kind == 2 {
                    let id = self.nodes[owner].info.id.clone();
                    for src in holders {
                        if src == owner {
                            continue;
                        }
                        self.command(
                            src,
                            &id_command(&["CLUSTER", "SETSLOT", &slot.to_string(), "NODE"], &id),
                        )?;
                        self.command(
                            src,
                            &id_command(
                                &["CLUSTER", "SETSLOT", &slot.to_string(), "IMPORTING"],
                                &id,
                            ),
                        )?;
                        self.move_slot(
                            src,
                            owner,
                            slot,
                            MoveSlotOptions {
                                quiet: false,
                                cold: true,
                                update: false,
                            },
                        )?;
                        self.clear_slot(src, slot)?;
                    }
                }
            }
        }
        Ok(fixed > 0)
    }
    fn multiple_owners(&mut self, fix: bool) -> io::Result<bool> {
        logln!(0, ">>> Check for multiple slot owners...");
        let mut errors = 0;
        for slot in 0..16384u16 {
            let owners = self.owners(slot)?;
            if owners.len() < 2 {
                continue;
            }
            errors += 1;
            logln!(2, "[WARNING] Slot {slot} has {} owners:", owners.len());
            for &(i, _) in &owners {
                cluster_log_raw(
                    2,
                    &[
                        b"    ".to_vec(),
                        (self.nodes[i].info.address()).to_vec(),
                        b"\n".to_vec(),
                    ]
                    .concat(),
                );
            }
            if fix {
                logln!(0, ">>> Fixing multiple owners for slot {slot}...");
                let owner = most_keys(&owners).ok_or_else(|| fail("No slot owners"))?;
                cluster_log_raw(
                    0,
                    &[
                        format!(">>> Setting slot {slot} owner: ").into_bytes(),
                        (self.nodes[owner].info.address()).to_vec(),
                        b"\n".to_vec(),
                    ]
                    .concat(),
                );
                self.set_owner(slot, owner, false)?;
                let id = self.nodes[owner].info.id.clone();
                for i in 0..self.nodes.len() {
                    if i == owner || !self.nodes[i].info.master() {
                        continue;
                    }
                    let count =
                        number(self.cmd(i, &["CLUSTER", "COUNTKEYSINSLOT", &slot.to_string()])?)?;
                    let _ = self.cmd(i, &["CLUSTER", "DELSLOTS", &slot.to_string()]);
                    self.command(
                        i,
                        &id_command(&["CLUSTER", "SETSLOT", &slot.to_string(), "NODE"], &id),
                    )?;
                    self.nodes[i].info.slots.remove(&slot);
                    if count > 0 {
                        self.move_slot(
                            i,
                            owner,
                            slot,
                            MoveSlotOptions {
                                quiet: false,
                                cold: true,
                                update: false,
                            },
                        )?;
                    }
                }
                errors -= 1;
            }
        }
        if errors == 0 {
            logln!(3, "[OK] No multiple owners found.");
        }
        Ok(errors == 0)
    }
    fn import(&mut self) -> io::Result<bool> {
        let Some(from) = &self.options.from else {
            crate::cli_eprintln!(
                "[ERR] Option '--cluster-from' is required for subcommand 'import'."
            );
            return Ok(false);
        };
        let Some((host, port, _)) = address(from).filter(|(_, p, _)| *p != 0) else {
            crate::cli_eprintln!(
                "[ERR] Invalid --cluster-from host. You need to pass a valid address (ie. 120.0.0.1:7000)."
            );
            return Ok(false);
        };

        if !self.check(false, false)? {
            return Ok(false);
        }
        let mut source_config = self.config.clone();
        source_config.auth = self.options.from_pass.clone();
        source_config.user = self.options.from_user.clone();
        let mut source = connect_node_mode(
            &source_config,
            NodeInfo {
                host,
                port,
                ..NodeInfo::default()
            },
            true,
        )?;
        let info = payload(source_command(&mut source, &words(&["INFO"]), self.config)?)?;
        if info_field(&info, "cluster_enabled") != 0 {
            logln!(2, "[ERR] The source node should not be a cluster node.");
            return Ok(false);
        }
        let size = number(source_command(
            &mut source,
            &words(&["DBSIZE"]),
            self.config,
        )?)?;
        logln!(1, "*** Importing {size} keys from DB 0");
        let mut cursor = b"0".to_vec();
        loop {
            let reply = source_command(
                &mut source,
                &[
                    b"SCAN".to_vec(),
                    cursor,
                    b"COUNT".to_vec(),
                    b"1000".to_vec(),
                ],
                self.config,
            )?;
            let Reply::Array(mut page) = reply else {
                return Err(fail("Unexpected SCAN reply"));
            };
            if page.len() != 2 {
                return Err(fail("Invalid SCAN page"));
            }
            let keys = page.pop().ok_or_else(|| fail("Missing SCAN keys"))?;
            cursor = match page.pop() {
                Some(Reply::Integer(n)) => n.to_string().into_bytes(),
                Some(reply) => payload(reply)?,
                None => return Err(fail("Missing SCAN cursor")),
            };
            let Reply::Array(keys) = keys else {
                return Err(fail("Invalid SCAN keys"));
            };
            for key in keys {
                let key = payload(key)?;
                let slot = key_slot(&key);
                let target = self
                    .nodes
                    .iter()
                    .position(|n| n.info.master() && n.info.slots.contains(&slot))
                    .ok_or_else(|| fail(format!("No owner for slot {slot}")))?;
                let node = self.nodes[target].info.clone();
                crate::stdio::stdout().write_all(b"Migrating ")?;
                crate::stdio::stdout().write_all(c_string(&key))?;
                {
                    let _ = crate::stdio::stdout().write_all(
                        &[b" to ".to_vec(), (node.address()).to_vec(), b": ".to_vec()].concat(),
                    );
                };
                let mut cmd = vec![
                    b"MIGRATE".to_vec(),
                    c_string(&node.host).to_vec(),
                    node.port.to_string().into_bytes(),
                ];
                cmd.push(c_string(&key).to_vec());
                cmd.extend(words(&["0", &self.options.timeout.to_string()]));
                self.migration_auth(&mut cmd);
                if self.options.copy {
                    cmd.push(b"COPY".to_vec());
                }
                if self.options.replace {
                    cmd.push(b"REPLACE".to_vec());
                }
                if let Reply::Error(e) = source_command(&mut source, &cmd, self.config)? {
                    cluster_log_raw(
                        2,
                        &[
                            b"Source ".to_vec(),
                            (source.info.address()).to_vec(),
                            b" replied with error:\n".to_vec(),
                            text(&e).into_bytes(),
                            b"\n".to_vec(),
                        ]
                        .concat(),
                    );
                    return Ok(false);
                }
                logln!(3, "OK");
            }
            if cursor == b"0" {
                break;
            }
        }
        Ok(true)
    }
    fn backup(&mut self) -> io::Result<bool> {
        let healthy = self.check(false, false)?;
        let directory = c_string(&self.options.args[1]);
        let dir = crate::modes::path(directory);
        match std::fs::metadata(&dir) {
            Err(e) => {
                if e.kind() == io::ErrorKind::NotFound {
                    backup_log_path(
                        2,
                        b"[ERR] The specified backup directory '",
                        directory,
                        b"' does not exist.\n",
                    );
                } else {
                    backup_log_path(
                        2,
                        b"[ERR] Cannot stat backup directory ",
                        directory,
                        format!(": {}\n", error_text(&e)).as_bytes(),
                    );
                }
                logln!(3, "[ERR] Failed to back cluster!");
                return Ok(false);
            }
            Ok(meta) if !meta.is_dir() => {
                backup_log_path(
                    2,
                    b"[ERR] The specified backup path '",
                    directory,
                    b"' exists but is not a directory.\n",
                );
                logln!(3, "[ERR] Failed to back cluster!");
                return Ok(false);
            }
            _ => {}
        }
        let mut json = b"[\n".to_vec();
        for i in 0..self.nodes.len() {
            if i > 0 {
                json.extend_from_slice(b",\n");
            }
            json.extend(node_json(
                &self.nodes[i].info,
                if healthy { 0 } else { self.errors_count },
            ));
            if !self.nodes[i].info.master() {
                continue;
            }
            let node = &self.nodes[i].info;
            cluster_log_raw(
                0,
                &[
                    b">>> Node ".to_vec(),
                    (node.address()).to_vec(),
                    b" -> Saving RDB...\n".to_vec(),
                ]
                .concat(),
            );
            crate::stdio::stdout().flush()?;
            let filename = dir.join(crate::modes::path(&backup_node_filename(node)));
            let mut config = self.config.clone();
            #[cfg(unix)]
            {
                use std::os::unix::ffi::OsStrExt;
                config.rdb = Some(filename.as_os_str().as_bytes().to_vec());
            }
            #[cfg(not(unix))]
            {
                config.rdb = Some(filename.to_string_lossy().as_bytes().to_vec());
            }
            config.functions_rdb = false;
            if crate::modes::backup_rdb(&mut self.nodes[i].session, &config)? != 0 {
                return Ok(false);
            }
        }
        json.extend_from_slice(b"\n]");
        let path = backup_nodes_path(directory);
        backup_log_path(0, b"Saving cluster configuration to: ", &path, b"\n");
        if backup_save_nodes(&path, &json).is_err() {
            backup_log_path(2, b"Could not save nodes to: ", &path, b"\n");
            logln!(3, "[ERR] Failed to back cluster!");
            return Ok(false);
        }
        if !healthy {
            logln!(
                1,
                "*** Cluster seems to have some problems, please be aware of it if you're going to restore this backup."
            );
        }
        backup_log_path(3, b"[OK] Backup created into: ", directory, b"\n");
        Ok(true)
    }
}
fn call_reply_line(address: &[u8], reply: &Reply, config: &Config) -> Vec<u8> {
    let raw = crate::output::format_reply(
        reply,
        crate::output::OutputMode::Raw,
        &config.bulk_delimiter,
        &config.delimiter,
    );
    let raw = raw
        .strip_suffix(config.bulk_delimiter.as_slice())
        .unwrap_or(&raw);
    let mut line = [address, b": "].concat();
    line.extend_from_slice(c_string(raw));
    line.push(b'\n');
    line
}
fn reconnect_notice(attempt: usize) -> Vec<u8> {
    format!("\r\x1b[0KReconnecting... {attempt}\r").into_bytes()
}
fn source_command(source: &mut Node, args: &[Vec<u8>], config: &Config) -> io::Result<Reply> {
    source_command_inner(source, args, config, None)
}
fn source_command_inner(
    source: &mut Node,
    args: &[Vec<u8>],
    config: &Config,
    deadline: Option<Instant>,
) -> io::Result<Reply> {
    let mut attempts = 0;
    loop {
        if deadline.is_some_and(|until| Instant::now() >= until) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        match source.session.command(args) {
            Ok(Reply::Error(error)) => {
                return Err(fail(
                    [
                        b"Source ".to_vec(),
                        (source.info.address()).to_vec(),
                        b" replied with error:\n".to_vec(),
                        text(&error).into_bytes(),
                    ]
                    .concat(),
                ));
            }
            Ok(reply) => return Ok(reply),
            Err(error) if error.kind() == io::ErrorKind::InvalidData => return Err(error),
            Err(_) => {
                // The pinned reconnectingRedisCommand uses GLOBAL connection
                // host/port, not --cluster-from, and does not re-AUTH or SELECT.
                // Preserve that observable legacy behavior without stale C pointers.
                let mut destination = config.clone();
                destination.socket = None;
                destination.socket_bytes = None;
                loop {
                    if deadline.is_some_and(|until| Instant::now() >= until) {
                        return Err(io::ErrorKind::TimedOut.into());
                    }
                    attempts += 1;
                    crate::stdio::stdout().write_all(&reconnect_notice(attempts))?;
                    crate::stdio::stdout().flush()?;
                    let connected = Session::connect(&destination);
                    std::thread::sleep(Duration::from_secs(1));
                    if let Ok(session) = connected {
                        if let Some(until) = deadline {
                            session.set_read_timeout(Some(
                                until
                                    .saturating_duration_since(Instant::now())
                                    .max(Duration::from_millis(1)),
                            ))?;
                        }
                        source.session = session;
                        break;
                    }
                }
            }
        }
    }
}
fn most_keys(counts: &[(usize, i64)]) -> Option<usize> {
    let mut best = None;
    for &(i, count) in counts {
        if best.is_none_or(|(_, max)| count > max) {
            best = Some((i, count));
        }
    }
    best.map(|(i, _)| i)
}
fn migrate_keys_command(
    config: &Config,
    target: &NodeInfo,
    timeout: i32,
    replace: bool,
    keys: &[Vec<u8>],
) -> Vec<Vec<u8>> {
    let mut cmd = vec![
        b"MIGRATE".to_vec(),
        c_string(&target.host).to_vec(),
        target.port.to_string().into_bytes(),
        Vec::new(),
        b"0".to_vec(),
        timeout.to_string().into_bytes(),
    ];
    if replace {
        cmd.push(b"REPLACE".to_vec());
    }
    if let Some(auth) = &config.auth {
        if let Some(user) = &config.user {
            cmd.push(b"AUTH2".to_vec());
            cmd.push(c_string(user).to_vec());
        } else {
            cmd.push(b"AUTH".to_vec());
        }
        cmd.push(c_string(auth).to_vec());
    }
    cmd.push(b"KEYS".to_vec());
    cmd.extend_from_slice(keys);
    cmd
}
fn different_digest_keys(keys: &[Vec<u8>], a: Reply, b: Reply) -> io::Result<Vec<Vec<u8>>> {
    let (Reply::Array(a), Reply::Array(b)) = (a, b) else {
        return Err(fail("*** Value check failed!"));
    };
    if a.len() != keys.len() || b.len() != keys.len() {
        return Err(fail("*** Value check failed!"));
    }
    let mut different = vec![];
    for ((key, a), b) in keys.iter().zip(a).zip(b) {
        let a = payload(a)?;
        let b = payload(b)?;
        if a == b"0000000000000000000000000000000000000000"
            || b == b"0000000000000000000000000000000000000000"
        {
            continue;
        }
        if c_string(&a) != c_string(&b) {
            different.push(key.clone());
        }
    }
    Ok(different)
}

fn key_slot(key: &[u8]) -> u16 {
    let mut bytes = key;
    if let Some(open) = key.iter().position(|&c| c == b'{')
        && let Some(close) = key[open + 1..].iter().position(|&c| c == b'}')
        && close > 0
    {
        bytes = &key[open + 1..open + 1 + close];
    }
    let mut crc = 0u16;
    for &byte in bytes {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc & 16383
}
fn node_json(node: &NodeInfo, errors: usize) -> Vec<u8> {
    let slots = slots_string(&node.slots).replace('-', ",");
    let mut out = b"  {\n    \"name\": \"".to_vec();
    out.extend_from_slice(c_string(&node.id));
    out.extend_from_slice(
        [
            b"\",\n    \"host\": \"".to_vec(),
            (node.host).to_vec(),
            b"\",\n    \"port\": ".to_vec(),
            format!("{}", node.port).into_bytes(),
            b",\n    \"replicate\": ".to_vec(),
        ]
        .concat()
        .as_slice(),
    );
    if let Some(replica) = &node.replica {
        out.push(b'"');
        out.extend_from_slice(c_string(replica));
        out.push(b'"');
    } else {
        out.extend_from_slice(b"null");
    }
    out.extend_from_slice(
        format!(
            ",\n    \"slots\": [{}],\n    \"slots_count\": {},\n    \"flags\": \"",
            slots,
            node.slots.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&node_flag_bytes(node));
    out.extend_from_slice(format!("\",\n    \"current_epoch\": {}", node.epoch).as_bytes());
    if errors > 0 {
        out.extend_from_slice(format!(",\n    \"cluster_errors\": {errors}").as_bytes());
    }
    for (name, items) in [
        (b"migrating".as_slice(), &node.migrating_raw),
        (b"importing".as_slice(), &node.importing_raw),
    ] {
        if items.is_empty() {
            continue;
        }
        out.extend_from_slice(b",\n    \"");
        out.extend_from_slice(name);
        out.extend_from_slice(b"\": {");
        for (index, (slot, id)) in items.iter().enumerate() {
            if index > 0 {
                out.push(b',');
            }
            out.push(b'"');
            out.extend_from_slice(slot);
            out.extend_from_slice(b"\": \"");
            out.extend_from_slice(id);
            out.push(b'"');
        }
        out.push(b'}');
    }
    out.extend_from_slice(b"\n  }");
    out
}

/// Execute a cluster-manager command. All server effects occur through Rust RESP.
pub fn run(options: &ClusterOptions, config: &Config) -> io::Result<u8> {
    let mut options = options.clone();
    options.yes |= std::env::var_os("REDISCLI_CLUSTER_YES").is_some_and(|v| v == "1");
    if options.from_askpass {
        options.from_pass = crate::terminal::Editor::new()
            .read_password(b"Please input import source node password: ")?;
    }
    let Some(command) = options.command.as_deref() else {
        return Ok(0);
    };
    let Some((name, arity, _, _)) = COMMANDS
        .iter()
        .find(|(name, _, _, _)| name.as_bytes() == c_string(command))
    else {
        crate::cli_eprintln!("Unknown --cluster subcommand");
        return Ok(1);
    };
    if (*arity > 0 && options.args.len() != *arity as usize)
        || (*arity < 0 && options.args.len() < arity.unsigned_abs() as usize)
    {
        crate::cli_eprintln!("[ERR] Wrong number of arguments for specified --cluster sub command");
        return Ok(1);
    }
    if *name == "help" {
        crate::stdio::stdout().write_all(&manager_help())?;
        return Ok(1);
    }
    let mut manager = Manager {
        options: &options,
        config,
        nodes: vec![],
        unreachable: 0,
        errors_count: 0,
    };
    let outcome = (|| -> io::Result<bool> {
        match *name {
            "create" => manager.create(),
            "add-node" => manager.add_node(),
            "del-node" => manager.delete_node(),
            name => {
                let split = matches!(name, "info" | "check" | "fix" | "reshard" | "rebalance");
                let args = if split {
                    options.args.as_slice()
                } else {
                    &options.args[..1]
                };
                let Some((host, port, _)) = host_args(args) else {
                    crate::cli_eprint!("{INVALID_HOST}");
                    return Ok(false);
                };
                if let Some(error) = preflight(&options, name) {
                    crate::stdio::stderr().write_all(&error)?;
                    return Ok(false);
                }
                if name == "import"
                    && let Some((source, source_port, _)) =
                        options.from.as_deref().and_then(address)
                {
                    cluster_log_raw(
                        0,
                        &[
                            b">>> Importing data from ".as_slice(),
                            &source,
                            format!(":{source_port} to cluster ").as_bytes(),
                            &host,
                            format!(":{port}\n").as_bytes(),
                        ]
                        .concat(),
                    );
                }
                manager.load(host, port)?;
                match name {
                    "info" => {
                        manager.show_info()?;
                        Ok(true)
                    }
                    "check" | "fix" => {
                        manager.show_info()?;
                        manager.check(false, name == "fix")
                    }
                    "reshard" => manager.reshard(),
                    "rebalance" => manager.rebalance(),
                    "call" => manager.call(),
                    "set-timeout" => manager.set_timeout(),
                    "import" => manager.import(),
                    "backup" => manager.backup(),
                    _ => Ok(false),
                }
            }
        }
    })();
    match outcome {
        Ok(success) => Ok(u8::from(!success)),
        Err(e) => {
            if !e
                .get_ref()
                .is_some_and(|error| error.is::<ReportedDiagnostic>())
                && e.kind() != io::ErrorKind::ConnectionRefused
                && e.kind() != io::ErrorKind::AddrNotAvailable
            {
                cluster_log_raw_line(2, &diagnostic_bytes(&e));
            }
            Ok(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cluster_parser_consumes_command_and_contiguous_non_flags() {
        let args = words(&["--cluster", "create", "h:1", "h:2", "--cluster-yes"]);
        let mut options = ClusterOptions::default();
        assert_eq!(parse_option(&mut options, &args, 0).unwrap(), Some(4));
        assert!(options.enabled());
        assert_eq!(options.command.as_deref(), Some(b"create".as_slice()));
        assert_eq!(options.args, words(&["h:1", "h:2"]));
        assert_eq!(parse_option(&mut options, &args, 4).unwrap(), Some(5));
        assert!(options.yes);
    }
    #[test]
    fn weight_groups_and_exact_duplicate_diagnostic() {
        let args = words(&["--cluster-weight", "abc=1", "def=0.25", "--cluster-yes"]);
        let mut options = ClusterOptions::default();
        assert_eq!(parse_option(&mut options, &args, 0).unwrap(), Some(3));
        assert_eq!(options.weights, words(&["abc=1", "def=0.25"]));
        assert_eq!(parse_option(&mut options,&args,0).unwrap_err(),b"WARNING: you cannot use --cluster-weight more than once.\nYou can set more weights by adding them as a space-separated list, ie:\n--cluster-weight n1=w n2=w\n");
        let args = words(&["--cluster-weight", "not-a-weight"]);
        let mut options = ClusterOptions::default();
        assert_eq!(parse_option(&mut options, &args, 0).unwrap(), Some(1));
        assert!(options.weights.is_empty());
    }
    #[test]
    fn flags_missing_values_and_c_numeric_prefixes() {
        let mut options = ClusterOptions::default();
        for (flag, value) in [
            ("--cluster-timeout", "50tail"),
            ("--cluster-pipeline", "-2"),
            ("--cluster-threshold", "0.25tail"),
            ("--cluster-slots", "1tail"),
        ] {
            let args = words(&[flag, value]);
            assert_eq!(parse_option(&mut options, &args, 0).unwrap(), Some(2));
        }
        assert_eq!(options.timeout, 50);
        assert!(options.timeout_explicit);
        assert_eq!(options.pipeline, -2);
        assert_eq!(options.threshold, 0.25);
        assert_eq!(options.slots, 1);
        assert_eq!(
            parse_option(&mut options, &words(&["--cluster-from"]), 0).unwrap(),
            None
        );
    }
    // tests/unit/cluster/cli.tcl: "redis-cli --cluster check accepts bracketed IPv6 address".
    #[test]
    fn upstream_bracketed_ipv6_address() {
        assert_eq!(address(b"[::1]:7000"), Some(("::1".into(), 7000, 0)));
        assert_eq!(
            address(b"[::1]:7000@17000,hostname"),
            Some(("::1".into(), 7000, 17000))
        );
        assert_eq!(
            address(b"localhost:7000"),
            Some(("localhost".into(), 7000, 0))
        );
        assert_eq!(address(b"[::1:7000"), None);
    }
    #[test]
    fn node_slots_and_open_states_are_parsed_without_panics() {
        let input=b"id 127.0.0.1:7000@17000 myself,master - 0 0 3 connected 0-2 4 [5->-other] [6-<-source]\n";
        let parsed = parse_nodes(input).unwrap();
        assert_eq!(parsed.len(), 1);
        let n = &parsed[0];
        assert_eq!(n.slots, [0, 1, 2, 4].into_iter().collect());
        assert_eq!(slots_string(&n.slots), "[0-2],[4]");
        assert_eq!(
            n.migrating.get(&5).map(Vec::as_slice),
            Some(b"other".as_slice())
        );
        assert_eq!(
            n.importing.get(&6).map(Vec::as_slice),
            Some(b"source".as_slice())
        );
        for invalid in [
            b"bad".as_slice(),
            b"id h:1 master - 0 0 0 connected 16384\n",
            b"id h:1 master - 0 0 0 connected 2-1\n",
        ] {
            assert!(parse_nodes(invalid).is_err());
        }
    }
    // Exact fixture knowledge from tests/unit/cluster/cli.tcl write_keys_to_master0 and reshard tests.
    #[test]
    fn upstream_fixture_hash_slots() {
        assert_eq!(key_slot(b"{06S}key:0"), 0);
        assert_eq!(key_slot(b"{Qi}key:0"), 1);
        assert_eq!(key_slot(b"{5L5}key:0"), 2);
        assert_eq!(key_slot(b"key9184688"), 10923);
        assert_eq!(key_slot(b"foo"), 12182);
        assert_eq!(key_slot(b"{x}\0\xff"), key_slot(b"x"));
    }
    #[test]
    fn slot_range_compression_handles_empty_single_and_full_range() {
        assert_eq!(ranges(&BTreeSet::new()), vec![]);
        assert_eq!(
            ranges(&[0, 2, 3, 16383].into_iter().collect()),
            vec![(0, 0), (2, 3), (16383, 16383)]
        );
        assert_eq!(ranges(&(0..16384).collect()), vec![(0, 16383)]);
    }
    #[test]
    fn cluster_preflight_rejects_invalid_import_and_timeout_before_connect() {
        let mut options = ClusterOptions {
            args: words(&["127.0.0.1:1", "99"]),
            ..ClusterOptions::default()
        };
        assert_eq!(
            preflight(&options, "set-timeout"),
            Some(b"Setting a node timeout of less than 100 milliseconds is a bad idea.\n".to_vec())
        );
        assert_eq!(
            preflight(&options, "import"),
            Some(b"[ERR] Option '--cluster-from' is required for subcommand 'import'.\n".to_vec())
        );
        options.from = Some(b"bad".to_vec());
        assert_eq!(preflight(&options,"import"),Some(b"[ERR] Invalid --cluster-from host. You need to pass a valid address (ie. 120.0.0.1:7000).\n".to_vec()));
        options.from = Some(b"h:2".to_vec());
        assert_eq!(preflight(&options, "import"), None);
    }
    // Original tests/unit/cluster/cli.tcl rebalance tests have three auth cases.
    #[test]
    fn migrate_auth_options_require_password_and_preserve_binary_keys() {
        let target = NodeInfo {
            host: "127.0.0.1".into(),
            port: 7001,
            ..NodeInfo::default()
        };
        let mut config = Config {
            user: Some(b"testuser".to_vec()),
            ..Config::default()
        };
        let keys = vec![b"k\0\xff".to_vec()];
        assert_eq!(
            migrate_keys_command(&config, &target, 10000, false, &keys),
            vec![
                b"MIGRATE".to_vec(),
                b"127.0.0.1".to_vec(),
                b"7001".to_vec(),
                vec![],
                b"0".to_vec(),
                b"10000".to_vec(),
                b"KEYS".to_vec(),
                keys[0].clone()
            ]
        );
        config.auth = Some(b"pw\0suffix".to_vec());
        let cmd = migrate_keys_command(&config, &target, 10000, true, &keys);
        assert_eq!(&cmd[6..10], words(&["REPLACE", "AUTH2", "testuser", "pw"]));
        config.user = None;
        assert_eq!(
            &migrate_keys_command(&config, &target, 10000, false, &keys)[6..9],
            words(&["AUTH", "pw", "KEYS"])
        );
    }
    #[test]
    fn busykey_digest_comparison_ignores_missing_values_and_detects_binary_key() {
        let keys = vec![
            b"same".to_vec(),
            b"missing".to_vec(),
            b"different\0\xff".to_vec(),
        ];
        let a = Reply::Array(
            ["abc", "0000000000000000000000000000000000000000", "abc"]
                .map(|v| Reply::Bulk(v.as_bytes().to_vec()))
                .to_vec(),
        );
        let b = Reply::Array(
            ["abc", "xyz", "def"]
                .map(|v| Reply::Bulk(v.as_bytes().to_vec()))
                .to_vec(),
        );
        assert_eq!(
            different_digest_keys(&keys, a, b).unwrap(),
            vec![keys[2].clone()]
        );
        assert!(different_digest_keys(&keys, Reply::Array(vec![]), Reply::Array(vec![])).is_err());
    }
    #[test]
    fn anti_affinity_score_matches_same_master_and_sibling_costs() {
        let master = NodeInfo {
            id: "a".into(),
            host: "h1".into(),
            ..NodeInfo::default()
        };
        let replica = NodeInfo {
            id: "b".into(),
            host: "h1".into(),
            replica: Some("a".into()),
            ..NodeInfo::default()
        };
        assert_eq!(affinity_score(&[master.clone(), replica.clone()]).0, 10000);
        let mut other = replica.clone();
        other.host = "h2".into();
        assert_eq!(affinity_score(&[master.clone(), other.clone()]).0, 0);
        let mut sibling = other.clone();
        sibling.id = "c".into();
        assert_eq!(affinity_score(&[master, other, sibling]).0, 2);
        assert_eq!(most_keys(&[(0, 5), (1, 5)]), Some(0));
    }
    // Pinned redis-cli.c7103–7169: dictReplace uses raw SDS slot keys.
    #[test]
    fn union_warning_preserves_raw_slot_spelling_and_replacement() {
        assert_eq!(
            open_slots_warning(&[b"0002".to_vec(), b"0002".to_vec()]),
            b"[WARNING] The following slots are open: 0002.\n"
        );
    }
    // redis-cli.c7103–7169 gates the union warning/check failure on the raw
    // open_slots dictionary, not the independently parsed numeric repair set.
    #[test]
    fn raw_open_state_requests_check_failure_even_without_numeric_repair_slot() {
        let line = format!(
            "{} 127.0.0.1:7000 myself,master - 0 0 1 connected 0-16383 [2tail->-{}]\n",
            "a".repeat(40),
            "B".repeat(40)
        );
        let node = parse_nodes(line.as_bytes()).unwrap().remove(0);
        assert!(node.migrating.is_empty());
        let keys = node
            .migrating_raw
            .iter()
            .map(|(slot, _)| slot.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            open_slots_warning_if_present(&keys),
            Some(b"[WARNING] The following slots are open: 2tail.\n".to_vec())
        );
    }
    // Pinned redis-cli.c7159–7168: iterate raw dict entries, atoi each, no
    // second numeric dedup. Only defined in-range slot conversions are covered.
    #[test]
    fn repair_attempts_follow_raw_dictionary_order_and_keep_numeric_aliases() {
        assert_eq!(
            open_slot_repair_attempts(&[b"7".to_vec(), b"2".to_vec()]).unwrap(),
            vec![7, 2]
        );
        assert_eq!(
            open_slot_repair_attempts(&[b"0002".to_vec(), b"2".to_vec()]).unwrap(),
            vec![2, 2]
        );
        assert_eq!(
            open_slot_repair_attempts(&[b"2tail".to_vec()]).unwrap(),
            vec![2]
        );
    }
    // Source6770–6792,6942–6949 scans arrays from the front using atoi.
    #[test]
    fn repair_membership_and_peer_use_first_raw_numeric_match() {
        let pairs = vec![
            (b"0002".to_vec(), b"first".to_vec()),
            (b"2".to_vec(), b"last".to_vec()),
        ];
        assert_eq!(first_slot_peer(&pairs, 2), Some(b"first".as_slice()));
        assert_eq!(
            first_slot_peer(&vec![(b"2tail".to_vec(), b"prefix".to_vec())], 2),
            Some(b"prefix".as_slice())
        );
    }
    #[test]
    fn repair_membership_prefers_migrating_and_retains_snapshot_after_numeric_clear() {
        let mut node = ordered_metadata_node(false);
        node.importing_raw = vec![(b"2tail".to_vec(), b"importer".to_vec())];
        assert_eq!(open_slot_membership(&node, 2), (true, false));
        let snapshot = node.migrating_raw.clone();
        node.migrating.remove(&2);
        node.importing.remove(&2);
        assert_eq!(node.migrating_raw, snapshot);
        assert_eq!(open_slot_membership(&node, 2), (true, false));
        node.migrating_raw.clear();
        assert_eq!(open_slot_membership(&node, 2), (false, true));
    }
    #[test]
    fn repair_rejects_out_of_range_converted_slots_without_clamping() {
        for key in [b"-1".as_slice(), b"16384"] {
            assert!(open_slot_repair_attempts(&[key.to_vec()]).is_err());
        }
    }
    // Source6731–6758 only FixOpenSlot skips configured-owner COUNT.
    #[test]
    fn repair_owner_discovery_skips_count_for_configured_owner_only() {
        let mut node = ordered_metadata_node(false);
        assert!(!fix_open_needs_count(&node, 2));
        node.slots.remove(&2);
        assert!(fix_open_needs_count(&node, 2));
        node.flags.push("slave".into());
        assert!(!fix_open_needs_count(&node, 2));
    }
    // Pinned redis-cli.c5545–5590 and5429 pass lower-case state strings
    // into clusterManagerSetSlot5095. Direct STABLE commands are separate.
    #[test]
    fn move_slot_setslot_requests_preserve_source_state_bytes() {
        for (state, expected) in [
            (MoveSlotState::Importing, b"*5\r\n$7\r\nCLUSTER\r\n$7\r\nSETSLOT\r\n$1\r\n2\r\n$9\r\nimporting\r\n$4\r\npeer\r\n".as_slice()),
            (MoveSlotState::Migrating, b"*5\r\n$7\r\nCLUSTER\r\n$7\r\nSETSLOT\r\n$1\r\n2\r\n$9\r\nmigrating\r\n$4\r\npeer\r\n".as_slice()),
            (MoveSlotState::Node, b"*5\r\n$7\r\nCLUSTER\r\n$7\r\nSETSLOT\r\n$1\r\n2\r\n$4\r\nnode\r\n$4\r\npeer\r\n".as_slice()),
        ] {
            let args = move_slot_setslot_args("2", state, b"peer");
            let mut wire = Vec::new();
            crate::resp::write_command(&mut wire, &args).unwrap();
            assert_eq!(wire, expected);
        }
    }
    // redis-cli.c5595–5600 updates only cached slot bits when UPDATE is set.
    // The non-atomic caller map enables UPDATE only for Case1 and rebalance.
    #[test]
    fn move_slot_without_update_retains_original_cached_owner() {
        let options = MoveSlotOptions {
            quiet: false,
            cold: false,
            update: false,
        };
        let mut a = BTreeSet::from([2]);
        let mut b = BTreeSet::new();
        options.update_cached_slot(&mut a, 2, false);
        options.update_cached_slot(&mut b, 2, true);
        assert!(a.contains(&2));
        assert!(!b.contains(&2));
    }
    #[test]
    fn move_slot_with_update_changes_cached_owner_as_before() {
        let options = MoveSlotOptions {
            quiet: true,
            cold: false,
            update: true,
        };
        let mut a = BTreeSet::from([2]);
        let mut b = BTreeSet::new();
        options.update_cached_slot(&mut a, 2, false);
        options.update_cached_slot(&mut b, 2, true);
        assert!(!a.contains(&2));
        assert!(b.contains(&2));
    }
    fn raw_flag_node(flags: &[u8]) -> NodeInfo {
        let mut line = format!("{} 127.0.0.1:7000 ", "a".repeat(40)).into_bytes();
        line.extend_from_slice(flags);
        line.extend_from_slice(b" - 0 0 1 connected 0-16383\n");
        parse_nodes(&line).unwrap().remove(0)
    }
    // Source FlagString4754/NodeInfo4916 uses SDS bytes without UTF8 conversion.
    #[test]
    fn raw_flag_display_keeps_opaque_bytes() {
        let node = raw_flag_node(b"myself,master,opaque-\xff");
        let mut expected = format!(
            "M: {} 127.0.0.1:7000\n   slots:[0-16383] (16384 slots) ",
            "a".repeat(40)
        )
        .into_bytes();
        expected.extend_from_slice(b"master,opaque-\xff");
        assert_eq!(node_info_bytes(&node, 0, 0), expected);
    }
    #[test]
    fn raw_flag_json_keeps_opaque_bytes() {
        let node = raw_flag_node(b"myself,master,opaque-\xff");
        let expected = b"\"flags\": \"master,opaque-\xff\"";
        assert!(
            node_json(&node, 0)
                .windows(expected.len())
                .any(|w| w == expected)
        );
    }
    // Source5993 stops when remaining strlen is zero, retaining earlier empties.
    #[test]
    fn raw_flag_comma_rules_filter_only_exact_myself() {
        for (input, expected) in [
            (b"master,,".as_slice(), b"master,".as_slice()),
            (b",master,", b",master"),
            (
                b"myself,master,myself,notmyself,MYSELF",
                b"master,notmyself,MYSELF",
            ),
        ] {
            assert_eq!(node_flag_bytes(&raw_flag_node(input)), expected);
        }
    }
    #[test]
    fn raw_flag_empty_snapshot_and_constructed_fallback_are_distinct() {
        assert!(split_node_flags(b"").is_empty());
        let mut node = NodeInfo {
            flags: vec!["myself".into(), "master".into(), "custom".into()],
            ..NodeInfo::default()
        };
        assert_eq!(node_flag_bytes(&node), b"master,custom");
        node.flags_raw = Some(Vec::new());
        assert!(node_flag_bytes(&node).is_empty());
    }
    #[test]
    fn raw_flag_snapshot_survives_planned_replica_and_dirty_clear_until_reload() {
        let mut node = raw_flag_node(b"myself,master,opaque-\xff");
        node.replica = Some(vec![b'b'; 40]);
        node.dirty = true;
        let expected = format!(
            "  S: {} 127.0.0.1:7000\n     replicates {}",
            "a".repeat(40),
            "b".repeat(40)
        )
        .into_bytes();
        assert_eq!(node_info_bytes(&node, 2, 0), expected);
        let json_flags = b"\"flags\": \"master,opaque-\xff\"";
        assert!(
            node_json(&node, 0)
                .windows(json_flags.len())
                .any(|w| w == json_flags)
        );
        assert_eq!(node_flag_bytes(&node), b"master,opaque-\xff");
        node.dirty = false;
        assert_eq!(node_flag_bytes(&node), b"master,opaque-\xff");
        assert!(
            node_json(&node, 0)
                .windows(json_flags.len())
                .any(|w| w == json_flags)
        );
        node = raw_flag_node(b"myself,master,fresh");
        assert_eq!(node_flag_bytes(&node), b"master,fresh");
    }
    fn byte_id_node(id: &[u8], replica: Option<&[u8]>, peer: &[u8]) -> NodeInfo {
        let mut line = id.to_vec();
        line.extend_from_slice(b" 127.0.0.1:7000 ");
        line.extend_from_slice(if replica.is_some() {
            b"myself,slave"
        } else {
            b"myself,master"
        });
        line.push(b' ');
        line.extend_from_slice(replica.unwrap_or(b"-"));
        line.extend_from_slice(b" 0 0 1 connected 0-16383 [2->-");
        line.extend_from_slice(peer);
        line.extend_from_slice(b"]\n");
        parse_nodes(&line).unwrap().remove(0)
    }
    #[test]
    fn byte_id_parser_preserves_identity_replica_and_first_peer() {
        let mut id = vec![b'a'; 39];
        id.push(0xff);
        let node = byte_id_node(&id, Some(&id), &id);
        assert_eq!(node.id.as_slice(), id);
        assert_eq!(node.replica.as_deref(), Some(id.as_slice()));
        assert_eq!(
            node.migrating.get(&2).map(|id| id.as_slice()),
            Some(id.as_slice())
        );
        assert_eq!(first_slot_peer(&node.migrating_raw, 2), Some(id.as_slice()));
    }
    #[test]
    fn byte_id_distinct_invalid_utf8_identities_do_not_collapse() {
        let mut a = vec![b'a'; 39];
        a.push(0xff);
        let mut b = vec![b'a'; 39];
        b.push(0xfe);
        assert_ne!(byte_id_node(&a, None, &a).id, byte_id_node(&b, None, &b).id);
    }
    #[test]
    fn byte_id_utf8_whitespace_does_not_change_literal_space_field_boundaries() {
        let id = b"node\xc2\xa0id";
        let node = byte_id_node(id, Some(b"master\xc2\xa0id"), b"peer\xc2\xa0id");
        assert_eq!(node.id, id);
        assert_eq!(
            node.replica.as_deref(),
            Some(b"master\xc2\xa0id".as_slice())
        );
        assert_eq!(
            first_slot_peer(&node.migrating_raw, 2),
            Some(b"peer\xc2\xa0id".as_slice())
        );
    }
    #[test]
    fn byte_id_query_lowercase_preserves_nonascii_and_c_string_boundary() {
        assert_eq!(lower_id_query(b"AB\xff"), b"ab\xff");
        assert_eq!(lower_id_query(b"AB\0ignored"), b"ab");
    }
    #[test]
    fn byte_id_display_json_and_filename_preserve_raw_name() {
        let mut id = vec![b'a'; 39];
        id.push(0xff);
        let node = byte_id_node(&id, None, &id);
        assert!(
            node_info_bytes(&node, 0, 0)
                .windows(id.len())
                .any(|part| part == id)
        );
        let mut expected = b"\"name\": \"".to_vec();
        expected.extend_from_slice(&id);
        expected.push(b'"');
        assert!(
            node_json(&node, 0)
                .windows(expected.len())
                .any(|part| part == expected)
        );
        let mut filename = b"redis-node-127.0.0.1-7000-".to_vec();
        filename.extend_from_slice(&id);
        filename.extend_from_slice(b".rdb");
        assert_eq!(backup_node_filename(&node), filename);
    }
    // Source4472/4496 lowercase only the query;7928 is independently strcasecmp.
    #[test]
    fn byte_id_comparisons_remain_call_specific_and_prefix_is_first_match() {
        assert!(id_matches_lowered_query(b"ab\xff", b"AB\xff"));
        assert!(!id_matches_lowered_query(b"AB\xff", b"AB\xff"));
        assert_ne!(b"AB\xff", b"ab\xff"); // exact peer/summary/affinity identity
        assert!(replica_matches_delete_query(b"AB\xff", b"ab\xff"));
        let ids = [b"ab\xffone".as_slice(), b"ab\xfftwo".as_slice()];
        assert_eq!(
            ids.iter()
                .position(|id| id_has_lowered_prefix(id, b"AB\xff")),
            Some(0)
        );
    }
    #[test]
    fn byte_id_serialized_requests_keep_original_query_and_peer_bytes() {
        let query = b"B\xff\0ignored";
        let mut wire = Vec::new();
        crate::resp::write_command(&mut wire, &id_command(&["CLUSTER", "FORGET"], query)).unwrap();
        assert_eq!(
            wire,
            b"*3\r\n$7\r\nCLUSTER\r\n$6\r\nFORGET\r\n$2\r\nB\xff\r\n"
        );
        wire.clear();
        crate::resp::write_command(&mut wire, &id_command(&["CLUSTER", "REPLICATE"], b"b\xff"))
            .unwrap();
        assert_eq!(
            wire,
            b"*3\r\n$7\r\nCLUSTER\r\n$9\r\nREPLICATE\r\n$2\r\nb\xff\r\n"
        );
        wire.clear();
        crate::resp::write_command(
            &mut wire,
            &move_slot_setslot_args("2", MoveSlotState::Migrating, b"b\xff"),
        )
        .unwrap();
        assert_eq!(wire, b"*5\r\n$7\r\nCLUSTER\r\n$7\r\nSETSLOT\r\n$1\r\n2\r\n$9\r\nmigrating\r\n$2\r\nb\xff\r\n");
        assert_eq!(
            id_message(b"prefix ", query, b" suffix\n"),
            b"prefix B\xff suffix\n"
        );
    }
    #[test]
    fn byte_id_replica_display_json_and_affinity_use_exact_raw_reference() {
        let master = b"a\xff";
        let node = byte_id_node(b"c\xff", Some(master), b"b\xff");
        assert!(node_info_bytes(&node, 0, 0).ends_with(b"replicates a\xff"));
        let expected = b"\"replicate\": \"a\xff\"";
        assert!(
            node_json(&node, 0)
                .windows(expected.len())
                .any(|part| part == expected)
        );
        let a = byte_id_node(b"a\xff", None, b"unused");
        let b = byte_id_node(b"a\xfe", None, b"unused");
        let replica = byte_id_node(b"r", Some(b"a\xff"), b"unused");
        assert_eq!(affinity_score(&[a, b, replica]).0, 10000);
    }
    // Source5933–5956 cuts the peer at its first ], ignoring suffix bytes.
    #[test]
    fn byte_id_bracket_peer_stops_at_first_close_with_crlf_or_suffix() {
        for marker in [b"->-".as_slice(), b"-<-"] {
            for suffix in [b"]\r\n".as_slice(), b"]ignored\r\n"] {
                let mut line =
                    b"id 127.0.0.1:7000 myself,master - 0 0 1 connected 0-16383 [2".to_vec();
                line.extend_from_slice(marker);
                line.extend_from_slice(b"peer\xff");
                line.extend_from_slice(suffix);
                let node = parse_nodes(&line).unwrap().remove(0);
                let pairs = if marker == b"->-" {
                    &node.migrating_raw
                } else {
                    &node.importing_raw
                };
                assert_eq!(pairs, &vec![(b"2".to_vec(), b"peer\xff".to_vec())]);
                assert!(node.slots.contains(&16383));
            }
        }
    }
    #[test]
    fn byte_id_crlf_retains_ordinary_final_slot_range() {
        let node = parse_nodes(b"id 127.0.0.1:7000 myself,master - 0 0 1 connected 0-16383\r\n")
            .unwrap()
            .remove(0);
        assert_eq!(node.slots.len(), 16384);
    }
    #[test]
    fn byte_host_parser_and_connection_config_preserve_raw_endpoint() {
        let (host, port, _) = address(b"h-\xff:1").unwrap();
        assert_eq!(host.as_slice(), b"h-\xff");
        let node = NodeInfo {
            host,
            port,
            ..NodeInfo::default()
        };
        assert_eq!(
            node_connection_config(&Config::default(), &node).host_bytes,
            b"h-\xff"
        );
    }
    #[test]
    fn byte_host_connection_diagnostic_preserves_raw_bytes() {
        let (host, port, _) = address(b"h-\xff:1").unwrap();
        let node = NodeInfo {
            host,
            port,
            ..NodeInfo::default()
        };
        assert_eq!(
            node_connection_message(&node, "Name or service not known", false),
            b"Could not connect to Redis at h-\xff:1: Name or service not known\n"
        );
    }
    #[test]
    fn byte_host_node_output_json_filename_and_migrate_preserve_bytes() {
        let line = b"id h-\xff:1 myself,master - 0 0 1 connected 0-16383\n".to_vec();
        let node = parse_nodes(&line).unwrap().remove(0);
        assert!(
            node_info_bytes(&node, 0, 0)
                .windows(4)
                .any(|w| w == b"h-\xff:")
        );
        let expected = b"\"host\": \"h-\xff\"";
        assert!(
            node_json(&node, 0)
                .windows(expected.len())
                .any(|w| w == expected)
        );
        assert_eq!(backup_node_filename(&node), b"redis-node-h-\xff-1-id.rdb");
        assert_eq!(
            migrate_keys_command(&Config::default(), &node, 1, false, &[])[1],
            b"h-\xff"
        );
    }
    #[test]
    fn byte_host_unprinted_error_keeps_bytes_and_reply_handling() {
        let error =
            fail(b"Node h-\xff:1 replied with error:\nERR Please use SETSLOT only with masters.");
        assert_eq!(error.kind(), io::ErrorKind::Other);
        assert!(error.get_ref().unwrap().is::<ByteDiagnostic>());
        assert!(!error.get_ref().unwrap().is::<ReportedDiagnostic>());
        assert_eq!(
            diagnostic_bytes(&error),
            b"Node h-\xff:1 replied with error:\nERR Please use SETSLOT only with masters."
        );
        assert!(error_contains(
            &error,
            b"ERR Please use SETSLOT only with masters."
        ));
        assert_eq!(
            reply_error(&error),
            b"ERR Please use SETSLOT only with masters."
        );
    }
    #[test]
    fn byte_host_address_c_boundaries_and_existing_ascii_shapes() {
        assert_eq!(
            address(b"[::1]:7000@17000"),
            Some((b"::1".to_vec(), 7000, 17000))
        );
        assert_eq!(
            address(b"h-\xff:7tail@9tail,hostname"),
            Some((b"h-\xff".to_vec(), 7, 9))
        );
        assert_eq!(
            host_args(&[b"h-\xff\0ignored".to_vec(), b"7tail".to_vec()]),
            Some((b"h-\xff".to_vec(), 7, 0))
        );
        assert_eq!(address(b"h:7\0ignored:8"), Some((b"h".to_vec(), 7, 0)));
    }
    #[cfg(unix)]
    #[test]
    fn byte_host_meet_resolver_accepts_numeric_inputs_without_port_wrapping() {
        assert_eq!(
            resolve(b"127.0.0.1", -1, &Config::default()).unwrap(),
            b"127.0.0.1"
        );
        assert_eq!(resolve(b"::1", 70000, &Config::default()).unwrap(), b"::1");
    }
    // Pinned redis-cli.c4199 uses the last colon and never trims commas.
    // Source-first fullCLI baseline artifacts/cluster-host-grammar-reviewed-before.
    #[test]
    fn byte_host_address_comma_in_hostname_is_preserved() {
        assert_eq!(address(b"h,tail:1"), Some((b"h,tail".to_vec(), 1, 0)));
    }
    #[test]
    fn byte_host_address_comma_before_last_colon_is_preserved() {
        assert_eq!(address(b"h:1,tail:2"), Some((b"h:1,tail".to_vec(), 2, 0)));
    }
    fn ordered_metadata_node(importing: bool) -> NodeInfo {
        let marker = if importing { "-<-" } else { "->-" };
        let line = format!(
            "{} 127.0.0.1:7000 myself,master - 0 0 1 connected 0-16383 [0002{marker}{}] [0002{marker}{}]\n",
            "a".repeat(40),
            "B".repeat(40),
            "C".repeat(40)
        );
        parse_nodes(line.as_bytes()).unwrap().remove(0)
    }
    fn node_json_bytes_for_test(node: &NodeInfo, errors: usize) -> Vec<u8> {
        node_json(node, errors)
    }
    // Source4841–4865 preserves pair order, duplicate keys and slot spelling.
    #[test]
    fn node_json_keeps_ordered_snapshot_pairs_and_raw_slot_text() {
        for importing in [false, true] {
            let node = ordered_metadata_node(importing);
            let kind = if importing { "importing" } else { "migrating" };
            let expected = format!(
                "\"{kind}\": {{\"0002\": \"{}\",\"0002\": \"{}\"}}",
                "B".repeat(40),
                "C".repeat(40)
            )
            .into_bytes();
            let json = node_json_bytes_for_test(&node, 1);
            assert!(json.windows(expected.len()).any(|v| v == expected));
        }
    }
    // Source7114–7147 prints every raw slot key, including repeated keys.
    #[test]
    fn per_node_warning_keeps_ordered_snapshot_slot_spellings() {
        for importing in [false, true] {
            let node = ordered_metadata_node(importing);
            let kind = if importing { "importing" } else { "migrating" };
            assert_eq!(
                slot_state_warning(&node, importing),
                format!("[WARNING] Node 127.0.0.1:7000 has slots in {kind} state 0002,0002.\n")
                    .as_bytes()
            );
        }
    }

    #[test]
    fn ordered_snapshot_does_not_change_numeric_repair_map_semantics() {
        let node = ordered_metadata_node(false);
        assert_eq!(node.migrating.len(), 1);
        assert_eq!(node.migrating.get(&2), Some(&vec![b'C'; 40]));
        assert_eq!(
            node.migrating_raw,
            vec![
                (b"0002".to_vec(), b"B".repeat(40)),
                (b"0002".to_vec(), b"C".repeat(40))
            ]
        );
    }

    // Pinned redis-cli.c5985–6015 copies name/master ID as received and
    // assigns replicate only when an exact slave flag is present.
    #[test]
    fn parsed_ascii_ids_keep_case_and_replica_requires_slave_flag() {
        let id = "A".repeat(40);
        let master = "B".repeat(40);
        for (flags, master_id, expected) in [
            ("myself,master", master.as_str(), None),
            ("myself,slave", master.as_str(), Some(master.as_str())),
            ("myself,slave", "-", Some("-")),
        ] {
            let line = format!("{id} 127.0.0.1:7000 {flags} {master_id} 0 0 1 connected 0\n");
            let nodes = parse_nodes(line.as_bytes()).unwrap();
            assert_eq!(nodes[0].replica.as_deref(), expected.map(str::as_bytes));
            assert_eq!(nodes[0].id, id.as_bytes());
        }
    }
    // Source4472/4496 lowercases the query ONLY, then compares raw stored ID.
    #[test]
    fn named_lookup_lowercases_query_but_not_stored_ascii_id() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let config = Config {
            port: i32::from(listener.local_addr().unwrap().port()),
            connect_timeout: 0.02,
            ..Config::default()
        };
        let options = ClusterOptions::default();
        let session = Session::connect(&config).unwrap();
        let mut manager = Manager {
            options: &options,
            config: &config,
            nodes: vec![Node {
                info: NodeInfo {
                    id: vec![b'A'; 40],
                    ..NodeInfo::default()
                },
                session,
            }],
            unreachable: 0,
            errors_count: 0,
        };
        assert_eq!(manager.find_id("A".repeat(40).as_bytes()), None);
        assert_eq!(manager.find_id("a".repeat(40).as_bytes()), None);
        manager.nodes[0].info.id = vec![b'a'; 40];
        assert_eq!(manager.find_id("A".repeat(40).as_bytes()), Some(0));
        assert_eq!(manager.find_id("a".repeat(40).as_bytes()), Some(0));
    }

    fn json_for_epoch(value: &str) -> Vec<u8> {
        let line = format!(
            "{} 127.0.0.1:7000 myself,master - 0 0 {value} connected 0-16383\n",
            "a".repeat(40)
        );
        let nodes = parse_nodes(line.as_bytes()).unwrap();
        node_json(&nodes[0], 0)
    }
    // Pinned redis-cli.c6020 atoll -> uint64_t; JSON4832 prints %llu.
    // Inputs stay inside signed64's defined conversion range.
    #[test]
    fn node_json_negative_epoch_has_unsigned_source_representation() {
        assert!(
            json_for_epoch("-1").ends_with(b"\n    \"current_epoch\": 18446744073709551615\n  }")
        );
    }
    #[test]
    fn node_json_epoch_uses_signed_decimal_prefix() {
        assert!(json_for_epoch("7tail").ends_with(b"\n    \"current_epoch\": 7\n  }"));
    }
    #[test]
    fn node_json_normal_epoch_control() {
        assert!(json_for_epoch("23").ends_with(b"\n    \"current_epoch\": 23\n  }"));
    }

    #[cfg(unix)]
    struct BackupJsonFixture(std::path::PathBuf);
    #[cfg(unix)]
    impl BackupJsonFixture {
        fn new() -> Self {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "rcli-backup-json-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn path_bytes(&self) -> Vec<u8> {
            use std::os::unix::ffi::OsStrExt;
            // Native C oracle 48986331368 (both Macs): raw FF paths fail
            // EILSEQ. Keep generic physical file tests on valid non-ASCII UTF-8
            // there; Linux retains the original raw-byte filesystem coverage.
            #[cfg(target_os = "macos")]
            let leaf = &b"/nodes-\xc3\xa9.json"[..];
            #[cfg(not(target_os = "macos"))]
            let leaf = &b"/nodes-\xff.json"[..];
            [self.0.as_os_str().as_bytes(), leaf].concat()
        }
    }
    #[cfg(unix)]
    impl Drop for BackupJsonFixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    // Pinned redis-cli.c8752–8760: fopen("w+") failure is fatal to backup;
    // after successful open, fputs/fclose errors are deliberately ignored.
    #[cfg(unix)]
    #[test]
    fn backup_nodes_open_failure_keeps_raw_path_and_directory() {
        let fixture = BackupJsonFixture::new();
        let path = fixture.path_bytes();
        std::fs::create_dir(crate::modes::path(&path)).unwrap();
        assert!(backup_save_nodes(&path, b"[]").is_err());
        assert!(crate::modes::path(&path).is_dir());
        let body = backup_path_message(b"Could not save nodes to: ", b"dir-\xff/nodes.json", b"\n");
        let mut output = raw_log_bytes(2, &body, true);
        output.extend(raw_log_bytes(3, b"[ERR] Failed to back cluster!\n", true));
        assert_eq!(output, b"\x1b[31;1mCould not save nodes to: dir-\xff/nodes.json\n\x1b[0m\x1b[32;1m[ERR] Failed to back cluster!\n\x1b[0m");
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn backup_nodes_write_failure_after_open_does_not_fail_backup() {
        let fixture = BackupJsonFixture::new();
        let path = fixture.path_bytes();
        std::os::unix::fs::symlink("/dev/full", crate::modes::path(&path)).unwrap();
        assert!(backup_save_nodes(&path, b"[]").is_ok());
        assert_eq!(
            std::fs::read_link(crate::modes::path(&path)).unwrap(),
            std::path::Path::new("/dev/full")
        );
    }
    #[cfg(unix)]
    #[test]
    fn backup_nodes_creates_truncates_and_uses_fputs_c_string_bytes() {
        let fixture = BackupJsonFixture::new();
        let path = fixture.path_bytes();
        backup_save_nodes(&path, b"long previous contents").unwrap();
        backup_save_nodes(&path, b"[]\0not written by fputs").unwrap();
        assert_eq!(std::fs::read(crate::modes::path(&path)).unwrap(), b"[]");
    }

    // Native C oracle 48986331368, source d7444701: mkdir/fopen on raw FF
    // fail with errno 92 (EILSEQ) on both Darwin architectures. This is separate
    // from the unchanged pure raw-byte formatting assertions below.
    #[cfg(target_os = "macos")]
    #[test]
    fn backup_nodes_raw_ff_path_has_native_darwin_eilseq() {
        use std::os::unix::ffi::OsStrExt;
        let fixture = BackupJsonFixture::new();
        let path = [fixture.0.as_os_str().as_bytes(), b"/nodes-\xff.json"].concat();
        let directory_error = std::fs::create_dir(crate::modes::path(&path)).unwrap_err();
        assert_eq!(directory_error.raw_os_error(), Some(libc::EILSEQ));
        let file_error = backup_save_nodes(&path, b"[]").unwrap_err();
        assert_eq!(file_error.raw_os_error(), Some(libc::EILSEQ));
    }

    // Pinned redis-cli.c clusterManagerCommandBackup8693–8775 formats raw %s.
    #[test]
    fn backup_path_formatting_preserves_raw_c_string_bytes() {
        assert_eq!(
            backup_path_message(
                b"Saving cluster configuration to: ",
                b"backup-\xff\0ignored",
                b"/nodes.json\n"
            ),
            b"Saving cluster configuration to: backup-\xff/nodes.json\n"
        );
        assert_eq!(
            backup_path_message(
                b"[ERR] The specified backup directory '",
                b"backup-\xff",
                b"' does not exist.\n"
            ),
            b"[ERR] The specified backup directory 'backup-\xff' does not exist.\n"
        );
    }

    #[test]
    fn backup_raw_ansi_messages_keep_separate_failure_cleanup_color() {
        let body = backup_path_message(
            b"[ERR] The specified backup path '",
            b"dir-\xff",
            b"' exists but is not a directory.\n",
        );
        let mut output = raw_log_bytes(2, &body, true);
        output.extend(raw_log_bytes(3, b"[ERR] Failed to back cluster!\n", true));
        assert_eq!(output, b"\x1b[31;1m[ERR] The specified backup path 'dir-\xff' exists but is not a directory.\n\x1b[0m\x1b[32;1m[ERR] Failed to back cluster!\n\x1b[0m");
        assert_eq!(backup_nodes_path(b"dir-\xff"), b"dir-\xff/nodes.json");
        assert_eq!(backup_nodes_path(b"dir-\xff/"), b"dir-\xff/nodes.json");
        assert_eq!(backup_nodes_path(b"dir-\xff//"), b"dir-\xff//nodes.json");
    }

    #[test]
    fn manager_ansi_logs_color_each_call_even_when_redirected() {
        assert_eq!(
            log_bytes(0, ">>> Check slots coverage...\n", true),
            b"\x1b[29;1m>>> Check slots coverage...\n\x1b[0m"
        );
        assert_eq!(
            log_bytes(3, "[OK] All 16384 slots covered.\n", true),
            b"\x1b[32;1m[OK] All 16384 slots covered.\n\x1b[0m"
        );
        assert_eq!(log_bytes(2, "failure\n", false), b"failure\n");
        assert_eq!(
            reply_error(&fail("Node h:1 replied with error:\nERR no config file")),
            b"ERR no config file"
        );
    }
    #[test]
    fn manager_addresses_preserve_signed_atoi_ports_for_diagnostics() {
        assert_eq!(
            address(b"127.0.0.1:65536"),
            Some(("127.0.0.1".into(), 65536, 0))
        );
        assert_eq!(address(b"127.0.0.1:-1"), Some(("127.0.0.1".into(), -1, 0)));
    }
    #[test]
    fn cluster_info_io_failure_uses_not_configured_diagnostic() {
        assert_eq!(
            check_cluster_info(b"bad.invalid:1", Err(io::ErrorKind::UnexpectedEof.into()))
                .unwrap_err()
                .to_string(),
            "[ERR] Node bad.invalid:1 is not configured as a cluster node."
        );
        assert_eq!(
            check_cluster_info(b"h:1", Ok(Reply::Error(b"NOPERM denied".to_vec())))
                .unwrap_err()
                .to_string(),
            "[ERR] Node h:1 NOPERM denied"
        );
        assert!(
            check_cluster_info(
                b"h:1",
                Ok(Reply::Bulk(b"# Cluster\r\ncluster_enabled:1\r\n".to_vec()))
            )
            .is_ok()
        );
    }
    #[test]
    fn consistency_signature_ignores_open_slots_but_requires_claimed_ranges() {
        assert_eq!(
            config_signature(b"id h:1 myself,master - 0 0 0 connected\n"),
            None
        );
        assert_eq!(
            config_signature(b"id h:1 myself,master - 0 0 0 connected [1->-other]\n"),
            None
        );
        assert_eq!(
            config_signature(b"id h:1 myself,master - 0 0 0 connected 2 10 [1->-other]\n"),
            Some(b"id:10,2".to_vec())
        );
        assert_ne!(
            config_signature(b"id h:1 master - 0 0 0 connected 1 2\n"),
            config_signature(b"id h:1 master - 0 0 0 connected 1-2\n")
        );
    }
    #[test]
    fn disconnected_link_diagnostics_include_handshake_and_link_state() {
        assert_eq!(disconnected_links(b"a h:1@11 myself,master - 0 0 0 disconnected\nb h:2@12 handshake - 0 0 0 connected\nc h:3@13 master - 0 0 0 disconnected\n"),vec![b"h:2@12".to_vec(),b"h:3@13".to_vec()]);
    }
    #[test]
    fn confirmation_reads_four_bytes_and_accepts_yes_prefix_exactly() {
        let mut input = io::Cursor::new(b"yesmore\n");
        assert!(read_confirmation(&mut input).unwrap());
        assert_eq!(input.position(), 4);
        assert!(!read_confirmation(&mut io::Cursor::new(b"Yes\n")).unwrap());
        assert!(!read_confirmation(&mut io::Cursor::new(b"no\n")).unwrap());
    }
    #[test]
    fn interactive_input_truncates_source_sized_chunks_and_discards_last_byte() {
        assert_eq!(
            read_input_chunk(&mut io::Cursor::new(b"123456more\n"), 6).unwrap(),
            Some(b"12345".to_vec())
        );
        assert_eq!(
            read_input_chunk(&mut io::Cursor::new(b"id\r\n"), 255).unwrap(),
            Some(b"id\r".to_vec())
        );
        assert_eq!(
            read_input_chunk(&mut io::Cursor::new(b"abc"), 255).unwrap(),
            Some(b"ab".to_vec())
        );
        assert_eq!(
            read_input_chunk(&mut io::Cursor::new(b""), 255).unwrap(),
            None
        );
    }
    #[test]
    fn cluster_call_prints_binary_bytes_and_c_nul_termination() {
        assert_eq!(
            call_reply_line(
                b"h:1",
                &Reply::Bulk(vec![255, b'a', 0, b'b']),
                &Config::default()
            ),
            vec![b'h', b':', b'1', b':', b' ', 255, b'a', b'\n']
        );
        assert_eq!(
            call_reply_line(
                b"h:1",
                &Reply::Error(b"ERR bad".to_vec()),
                &Config::default()
            ),
            b"h:1: ERR bad\n\n"
        );
    }
    #[test]
    fn source_reconnect_notice_has_exact_clear_line_and_carriage_returns() {
        assert_eq!(reconnect_notice(2), b"\r\x1b[0KReconnecting... 2\r");
    }
    #[test]
    fn source_reconnect_uses_global_endpoint_without_reauthenticating() {
        use std::net::TcpListener;
        let source_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let global_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let source_port = source_listener.local_addr().unwrap().port();
        let global_port = global_listener.local_addr().unwrap().port();
        fn serve(listener: TcpListener, reply: bool) -> std::thread::JoinHandle<()> {
            std::thread::spawn(move || {
                listener.set_nonblocking(true).unwrap();
                let deadline = Instant::now() + Duration::from_secs(4);
                let (mut stream, _) = loop {
                    match listener.accept() {
                        Ok(pair) => break pair,
                        Err(e)
                            if e.kind() == io::ErrorKind::WouldBlock
                                && Instant::now() < deadline =>
                        {
                            std::thread::sleep(Duration::from_millis(10))
                        }
                        Err(e) => panic!("fixture accept: {e}"),
                    }
                };
                // Winsock accept inherits the listener's nonblocking mode.
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = io::BufReader::new(&mut stream);
                assert_eq!(
                    crate::resp::read_reply(&mut reader).unwrap(),
                    Reply::Array(vec![Reply::Bulk(b"PING".to_vec())])
                );
                if reply {
                    stream.write_all(b"+PONG\r\n").unwrap();
                }
            })
        }
        let first = serve(source_listener, false);
        let second = serve(global_listener, true);
        let source_config = Config {
            port: i32::from(source_port),
            ..Config::default()
        };
        let mut source = connect_node(
            &source_config,
            NodeInfo {
                host: "127.0.0.1".into(),
                port: i32::from(source_port),
                ..NodeInfo::default()
            },
        )
        .unwrap();
        source
            .session
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let global_config = Config {
            port: i32::from(global_port),
            auth: Some(b"ignored-after-reconnect".to_vec()),
            db: 3,
            connect_timeout: 1.0,
            ..Config::default()
        };
        assert_eq!(
            source_command_inner(
                &mut source,
                &words(&["PING"]),
                &global_config,
                Some(Instant::now() + Duration::from_secs(5))
            )
            .unwrap(),
            Reply::Simple(b"PONG".to_vec())
        );
        first.join().unwrap();
        second.join().unwrap();
    }
}
