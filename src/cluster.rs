//! Rust implementation of the pinned Redis CLI cluster manager.
use crate::args::Config;
use crate::input::c_string;
use crate::resp::Reply;
use crate::session::{Session, error_text};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, Write};
use std::net::ToSocketAddrs;
use std::time::{Duration, Instant};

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
fn fail(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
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
#[derive(Clone, Debug, Default)]
struct NodeInfo {
    id: String,
    host: String,
    port: u16,
    bus: u16,
    flags: Vec<String>,
    replica: Option<String>,
    slots: BTreeSet<u16>,
    migrating: BTreeMap<u16, String>,
    importing: BTreeMap<u16, String>,
    epoch: i64,
}
impl NodeInfo {
    fn master(&self) -> bool {
        self.replica.is_none() && !self.flags.iter().any(|f| f == "slave")
    }
    fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}
struct Node {
    info: NodeInfo,
    session: Session,
}
fn address(value: &[u8]) -> Option<(String, u16, u16)> {
    let value = text(value);
    let value = value.split(',').next()?;
    let (addr, bus) = value
        .rsplit_once('@')
        .map_or((value, 0), |(a, b)| (a, atoi(b.as_bytes()) as u16));
    let (host, port) = if let Some(rest) = addr.strip_prefix('[') {
        rest.split_once("]:")?
    } else {
        addr.rsplit_once(':')?
    };
    Some((host.to_owned(), atoi(port.as_bytes()) as u16, bus))
}
fn host_args(args: &[Vec<u8>]) -> Option<(String, u16, u16)> {
    if args.len() == 1 {
        address(&args[0]).filter(|(_, p, _)| *p != 0)
    } else {
        Some((text(args.first()?), atoi(args.get(1)?) as u16, 0)).filter(|(_, p, _)| *p != 0)
    }
}
fn parse_nodes(value: &[u8]) -> io::Result<Vec<NodeInfo>> {
    let input = String::from_utf8_lossy(value);
    let mut nodes = vec![];
    for line in input.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() < 8 {
            return Err(fail("invalid CLUSTER NODES reply"));
        }
        let (host, port, bus) =
            address(p[1].as_bytes()).ok_or_else(|| fail("invalid CLUSTER NODES reply"))?;
        let mut node = NodeInfo {
            id: p[0].to_lowercase(),
            host,
            port,
            bus,
            flags: p[2].split(',').map(str::to_owned).collect(),
            replica: (p[3] != "-").then(|| p[3].to_lowercase()),
            epoch: p[6].parse().unwrap_or_default(),
            ..NodeInfo::default()
        };
        for token in &p[8..] {
            if let Some(raw) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                if let Some((s, id)) = raw.split_once("->-") {
                    if let Ok(s) = s.parse::<u16>() {
                        node.migrating.insert(s, id.to_owned());
                    }
                } else if let Some((s, id)) = raw.split_once("-<-")
                    && let Ok(s) = s.parse::<u16>()
                {
                    node.importing.insert(s, id.to_owned());
                }
            } else {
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
fn connect_node(config: &Config, info: NodeInfo) -> io::Result<Node> {
    let mut config = config.clone();
    config.host = info.host.clone();
    config.host_bytes = info.host.as_bytes().to_vec();
    config.port = info.port;
    config.socket = None;
    config.socket_bytes = None;
    let mut session = match Session::connect(&config) {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "Could not connect to Redis at {}: {}",
                info.address(),
                error_text(&e)
            );
            return Err(e);
        }
    };
    if let Some(auth) = &config.auth {
        let mut cmd = words(&["AUTH"]);
        if let Some(user) = &config.user {
            cmd.push(c_string(user).to_vec());
        }
        cmd.push(c_string(auth).to_vec());
        if let Reply::Error(e) = session.command(&cmd)? {
            return Err(fail(format!(
                "Node {} replied with error:\n{}",
                info.address(),
                text(&e)
            )));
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
}
impl<'a> Manager<'a> {
    fn command(&mut self, node: usize, args: &[Vec<u8>]) -> io::Result<Reply> {
        let reply = self.nodes[node].session.command(args)?;
        match reply {
            Reply::Error(e) => Err(fail(format!(
                "Node {} replied with error:\n{}",
                self.nodes[node].info.address(),
                text(&e)
            ))),
            _ => Ok(reply),
        }
    }
    fn cmd(&mut self, node: usize, args: &[&str]) -> io::Result<Reply> {
        self.command(node, &words(args))
    }
    fn open(&mut self, host: String, port: u16) -> io::Result<usize> {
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
        let data = payload(self.cmd(index, &["INFO"])?)?;
        if !data.windows(17).any(|w| w == b"cluster_enabled:1") {
            return Err(fail(format!(
                "[ERR] Node {} is not configured as a cluster node.",
                self.nodes[index].info.address()
            )));
        }
        Ok(())
    }
    fn ensure_empty(&mut self, index: usize) -> io::Result<()> {
        let info = payload(self.cmd(index, &["INFO"])?)?;
        let ci = payload(self.cmd(index, &["CLUSTER", "INFO"])?)?;
        if info.windows(4).any(|w| w == b"db0:") || info_field(&ci, "cluster_known_nodes") != 1 {
            return Err(fail(format!(
                "[ERR] Node {} is not empty. Either the node already knows other nodes (check with CLUSTER NODES) or contains some key in database 0.",
                self.nodes[index].info.address()
            )));
        }
        Ok(())
    }
    fn load(&mut self, host: String, port: u16) -> io::Result<()> {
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
        Ok(())
    }
    fn node_info(&self, i: usize, indent: usize) -> String {
        let n = &self.nodes[i].info;
        let spaces = " ".repeat(indent);
        let flags = n
            .flags
            .iter()
            .filter(|f| f.as_str() != "myself")
            .cloned()
            .collect::<Vec<_>>()
            .join(",");
        let mut out = format!(
            "{spaces}{}: {} {}\n{spaces}   slots:{} ({} slots) {}",
            if n.master() { "M" } else { "S" },
            n.id,
            n.address(),
            slots_string(&n.slots),
            n.slots.len(),
            flags
        );
        if let Some(replica) = &n.replica {
            out.push_str(&format!("\n{spaces}   replicates {replica}"));
        } else {
            let count = self
                .nodes
                .iter()
                .filter(|x| x.info.replica.as_deref() == Some(&n.id))
                .count();
            if count > 0 {
                out.push_str(&format!("\n{spaces}   {count} additional replica(s)"));
            }
        }
        out
    }
    fn show_nodes(&self) {
        for i in 0..self.nodes.len() {
            println!("{}", self.node_info(i, 0));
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
                .filter(|x| x.info.replica.as_deref() == Some(&n.id))
                .count();
            println!(
                "{} ({}...) -> {} keys | {} slots | {} slaves.",
                n.address(),
                n.id.get(..8).unwrap_or(&n.id),
                size,
                n.slots.len(),
                replicas
            );
            masters += 1;
            keys += size;
        }
        println!(
            "[OK] {keys} keys in {masters} masters.\n{:.2} keys per slot on average.",
            keys as f32 / 16384.0
        );
        Ok(())
    }
    fn consistent(&mut self) -> io::Result<bool> {
        let mut signature = None;
        for i in 0..self.nodes.len() {
            let data = payload(self.cmd(i, &["CLUSTER", "NODES"])?)?;
            let nodes = parse_nodes(&data)?;
            let sig: BTreeMap<_, _> = nodes
                .into_iter()
                .filter(|n| !n.slots.is_empty())
                .map(|n| (n.id, n.slots))
                .collect();
            if signature.as_ref().is_some_and(|s| s != &sig) {
                return Ok(false);
            }
            signature = Some(sig);
        }
        Ok(true)
    }
    fn wait_join(&mut self) -> io::Result<()> {
        println!("Waiting for the cluster to join");
        while !self.consistent()? {
            print!(".");
            io::stdout().flush()?;
            std::thread::sleep(Duration::from_secs(1));
        }
        println!();
        Ok(())
    }
    fn check(&mut self, quiet: bool, fix: bool) -> io::Result<bool> {
        println!(
            ">>> Performing Cluster Check (using node {})",
            self.nodes[0].info.address()
        );
        if !quiet {
            self.show_nodes();
        }
        let mut success = self.consistent()?;
        if success {
            println!("[OK] All nodes agree about slots configuration.");
        } else {
            println!("[ERR] Nodes don't agree about configuration!");
        }
        println!(">>> Check for open slots...");
        let mut open = BTreeSet::new();
        for node in &self.nodes {
            for (kind, slots) in [
                ("migrating", &node.info.migrating),
                ("importing", &node.info.importing),
            ] {
                if slots.is_empty() {
                    continue;
                }
                let ids = slots
                    .keys()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                println!(
                    "[WARNING] Node {} has slots in {kind} state {ids}.",
                    node.info.address()
                );
                open.extend(slots.keys().copied());
            }
        }
        if !open.is_empty() {
            success = false;
            println!(
                "[WARNING] The following slots are open: {}.",
                open.iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            );
            if fix {
                for slot in open {
                    self.fix_open(slot)?;
                }
                success = true;
            }
        }
        println!(">>> Check slots coverage...");
        let covered: BTreeSet<_> = self
            .nodes
            .iter()
            .filter(|n| n.info.master())
            .flat_map(|n| n.info.slots.iter().copied())
            .collect();
        if covered.len() == 16384 {
            println!("[OK] All 16384 slots covered.");
        } else {
            println!("[ERR] Not all 16384 slots are covered by nodes.\n");
            success = false;
            if fix {
                self.fix_coverage(&covered)?;
                success = true;
            }
        }
        if self.options.search_multiple_owners {
            success &= self.multiple_owners(fix)?;
        }
        Ok(success)
    }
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

fn confirm(prompt: &str, yes: bool) -> io::Result<bool> {
    if yes {
        return Ok(true);
    }
    print!("{prompt} (type 'yes' to accept): ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim_end() == "yes")
}
fn resolve(host: &str, port: u16, config: &Config) -> io::Result<String> {
    let addresses: Vec<_> = (host, port).to_socket_addrs()?.collect();
    addresses
        .iter()
        .find(|a| (!config.ipv4 || a.is_ipv4()) && (!config.ipv6 || a.is_ipv6()))
        .or_else(|| addresses.first())
        .map(|a| a.ip().to_string())
        .ok_or_else(|| fail(format!("Invalid IP address or hostname specified: {host}")))
}
impl Manager<'_> {
    fn meet(&mut self, index: usize, reference: usize) -> io::Result<()> {
        let n = self.nodes[reference].info.clone();
        let ip = resolve(&n.host, n.port, self.config)?;
        let mut cmd = words(&["CLUSTER", "MEET", &ip, &n.port.to_string()]);
        if n.bus != 0 && u32::from(n.bus) != u32::from(n.port) + 10000 {
            cmd.push(n.bus.to_string().into_bytes());
        }
        self.command(index, &cmd)?;
        Ok(())
    }
    fn create(&mut self) -> io::Result<bool> {
        for addr in &self.options.args {
            let Some((host, port, _)) = address(addr) else {
                eprintln!("Invalid address format: {}", text(addr));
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
            println!(
                "*** ERROR: Invalid configuration for cluster creation.\n*** Redis Cluster requires at least 3 master nodes.\n*** This is not possible with {count} nodes and {replicas} replicas per node.\n*** At least {} nodes are required.",
                3i64 * (i64::from(replicas) + 1)
            );
            return Ok(false);
        }
        println!(">>> Performing hash slots allocation on {count} nodes...");
        // Interleave hosts in first-seen order before selecting masters.
        let mut hosts: Vec<String> = vec![];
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
            println!("Master[{m}] -> Slots {first} - {last}");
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
            println!("Adding extra replicas...");
            for (p, replica) in unused.into_iter().enumerate() {
                assignments.push((replica, order[p % masters]));
            }
        }
        for &(replica, master) in &assignments {
            let id = self.nodes[master].info.id.clone();
            self.nodes[replica].info.replica = Some(id);
            println!(
                "Adding replica {} to {}",
                self.nodes[replica].info.address(),
                self.nodes[master].info.address()
            );
        }
        if !assignments.is_empty() {
            println!(">>> Trying to optimize slaves allocation for anti-affinity");
            if assignments
                .iter()
                .any(|&(r, m)| self.nodes[r].info.host == self.nodes[m].info.host)
            {
                println!("[WARNING] Some slaves are in the same host as their master");
            } else {
                println!("[OK] Perfect anti-affinity obtained!");
            }
        }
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
        println!(
            ">>> Nodes configuration updated\n>>> Assign a different config epoch to each node"
        );
        for i in 0..count {
            self.cmd(i, &["CLUSTER", "SET-CONFIG-EPOCH", &(i + 1).to_string()])?;
        }
        println!(">>> Sending CLUSTER MEET messages to join the cluster");
        for i in 1..count {
            self.meet(i, 0)?;
        }
        std::thread::sleep(Duration::from_secs(1));
        self.wait_join()?;
        for (replica, master) in assignments {
            let id = self.nodes[master].info.id.clone();
            self.cmd(replica, &["CLUSTER", "REPLICATE", &id])?;
        }
        let host = self.nodes[0].info.host.clone();
        let port = self.nodes[0].info.port;
        self.load(host, port)?;
        self.check(false, false)?;
        Ok(true)
    }
    fn add_node(&mut self) -> io::Result<bool> {
        let Some((host, port, _)) = address(&self.options.args[0]) else {
            eprint!("{INVALID_HOST}");
            return Ok(false);
        };
        let Some((refhost, refport, _)) = address(&self.options.args[1]) else {
            eprint!("{INVALID_HOST}");
            return Ok(false);
        };
        println!(">>> Adding node {host}:{port} to cluster {refhost}:{refport}");
        self.load(refhost, refport)?;
        if !self.check(false, false)? {
            return Ok(false);
        }
        let master = if self.options.slave {
            if let Some(id) = &self.options.master_id {
                let Some(i) = self.find_id(id) else {
                    println!("[ERR] No such master ID {}", text(id));
                    return Ok(false);
                };
                Some(i)
            } else {
                let i = self
                    .least_replicas(None)
                    .ok_or_else(|| fail("No master available"))?;
                println!(
                    "Automatically selected master {}",
                    self.nodes[i].info.address()
                );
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
            println!(">>> Getting functions from cluster");
            let dump = self.nodes[0]
                .session
                .command(&words(&["FUNCTION", "DUMP"]))?;
            match dump {
                Reply::Error(e) => println!(
                    ">>> Failed retrieving Functions from the cluster, skip this step as Redis version do not support function command (error = '{}')",
                    text(&e)
                ),
                Reply::Bulk(data) => {
                    println!(
                        ">>> Send FUNCTION LIST to {} to verify there is no functions in it",
                        self.nodes[new].info.address()
                    );
                    if let Reply::Array(list) = self.cmd(new, &["FUNCTION", "LIST"])?
                        && !list.is_empty()
                    {
                        print!(
                            ">>> New node already contains functions and can not be added to the cluster. Use FUNCTION FLUSH and try again.\r\n"
                        );
                        return Ok(false);
                    }
                    println!(
                        ">>> Send FUNCTION RESTORE to {}",
                        self.nodes[new].info.address()
                    );
                    self.command(new, &[b"FUNCTION".to_vec(), b"RESTORE".to_vec(), data])?;
                }
                _ => return Err(fail("unexpected FUNCTION DUMP reply")),
            }
        }
        println!(
            ">>> Send CLUSTER MEET to node {} to make it join the cluster.",
            self.nodes[new].info.address()
        );
        self.meet(new, 0)?;
        if let Some(master) = master {
            std::thread::sleep(Duration::from_secs(1));
            self.wait_join()?;
            println!(
                ">>> Configure node as replica of {}.",
                self.nodes[master].info.address()
            );
            let id = self.nodes[master].info.id.clone();
            self.cmd(new, &["CLUSTER", "REPLICATE", &id])?;
        }
        println!("[OK] New node added correctly.");
        Ok(true)
    }
    fn find_id(&self, id: &[u8]) -> Option<usize> {
        let id = text(id);
        self.nodes
            .iter()
            .position(|n| n.info.id.eq_ignore_ascii_case(&id))
    }
    fn least_replicas(&self, exclude: Option<usize>) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(i, n)| Some(*i) != exclude && n.info.master())
            .min_by_key(|(_, n)| {
                self.nodes
                    .iter()
                    .filter(|r| r.info.replica.as_deref() == Some(&n.info.id))
                    .count()
            })
            .map(|(i, _)| i)
    }
    fn delete_node(&mut self) -> io::Result<bool> {
        let Some((host, port, _)) = address(&self.options.args[0]) else {
            eprint!("{INVALID_HOST}");
            return Ok(false);
        };
        let id = text(&self.options.args[1]);
        println!(">>> Removing node {id} from cluster {host}:{port}");
        self.load(host, port)?;
        let Some(deleted) = self.find_id(id.as_bytes()) else {
            println!("[ERR] No such node ID {id}");
            return Ok(false);
        };
        if !self.nodes[deleted].info.slots.is_empty() {
            println!(
                "[ERR] Node {} is not empty! Reshard data away and try again.",
                self.nodes[deleted].info.address()
            );
            return Ok(false);
        }
        println!(">>> Sending CLUSTER FORGET messages to the cluster...");
        for i in 0..self.nodes.len() {
            if i == deleted {
                continue;
            }
            if self.nodes[i].info.replica.as_deref() == Some(&id) {
                let master = self
                    .least_replicas(Some(deleted))
                    .ok_or_else(|| fail("No replacement master"))?;
                println!(
                    ">>> {} as replica of {}",
                    self.nodes[i].info.address(),
                    self.nodes[master].info.address()
                );
                let mid = self.nodes[master].info.id.clone();
                self.cmd(i, &["CLUSTER", "REPLICATE", &mid])?;
            }
            self.cmd(i, &["CLUSTER", "FORGET", &id])?;
        }
        println!(">>> Sending CLUSTER RESET SOFT to the deleted node.");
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
            print!("Waiting for migration task {} to complete", text(&id));
            io::stdout().flush()?;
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
                print!(".");
                io::stdout().flush()?;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        if !quiet {
            println!();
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
        quiet: bool,
        cold: bool,
    ) -> io::Result<()> {
        let source = self.nodes[src].info.clone();
        let target = self.nodes[dst].info.clone();
        let s = slot.to_string();
        if !quiet {
            print!(
                "Moving slot {slot} from {} to {}: ",
                source.address(),
                target.address()
            );
            io::stdout().flush()?;
        }
        if !cold {
            self.cmd(dst, &["CLUSTER", "SETSLOT", &s, "IMPORTING", &source.id])?;
            self.cmd(src, &["CLUSTER", "SETSLOT", &s, "MIGRATING", &target.id])?;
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
            let mut cmd = words(&[
                "MIGRATE",
                &target.host,
                &target.port.to_string(),
                "",
                "0",
                &self.options.timeout.to_string(),
            ]);
            self.migration_auth(&mut cmd);
            if self.options.replace {
                cmd.push(b"REPLACE".to_vec());
            }
            cmd.push(b"KEYS".to_vec());
            let count = keys.len();
            for key in keys {
                cmd.push(payload(key)?);
            }
            self.command(src, &cmd)?;
            if !quiet {
                print!("{}", ".".repeat(count));
                io::stdout().flush()?;
            }
        }
        if !cold {
            self.cmd(dst, &["CLUSTER", "SETSLOT", &s, "NODE", &target.id])?;
            self.cmd(src, &["CLUSTER", "SETSLOT", &s, "NODE", &target.id])?;
            for i in 0..self.nodes.len() {
                if i != src && i != dst && self.nodes[i].info.master() {
                    self.cmd(i, &["CLUSTER", "SETSLOT", &s, "NODE", &target.id])?;
                }
            }
        }
        self.nodes[src].info.slots.remove(&slot);
        self.nodes[dst].info.slots.insert(slot);
        if !quiet {
            println!();
        }
        Ok(())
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
    fn input(prompt: &str) -> io::Result<Vec<u8>> {
        print!("{prompt}");
        io::stdout().flush()?;
        let mut line = vec![];
        io::stdin().lock().read_until(b'\n', &mut line)?;
        while matches!(line.last(), Some(b'\r' | b'\n')) {
            line.pop();
        }
        if line.is_empty() {
            return Err(fail("No input supplied"));
        }
        Ok(line)
    }
    fn reshard(&mut self) -> io::Result<bool> {
        if !self.check(false, false)? {
            eprintln!("*** Please fix your cluster problems before resharding");
            return Ok(false);
        }
        let mut count = self.options.slots;
        while count <= 0 || count > 16384 {
            count = atoi(&Self::input(
                "How many slots do you want to move (from 1 to 16384)? ",
            )?);
        }
        let to = if let Some(v) = &self.options.to {
            v.clone()
        } else {
            Self::input("What is the receiving node ID? ")?
        };
        let Some(dst) = self.find_id(&to).filter(|&i| self.nodes[i].info.master()) else {
            println!(
                "*** The specified node ({}) is not known or not a master, please retry.",
                text(&to)
            );
            return Ok(false);
        };
        let from = if let Some(v) = &self.options.from {
            v.clone()
        } else {
            println!(
                "Please enter all the source node IDs.\n  Type 'all' to use all the nodes as source nodes for the hash slots.\n  Type 'done' once you entered all the source nodes IDs."
            );
            let mut ids = vec![];
            loop {
                let id = Self::input(&format!("Source node #{}: ", ids.len() + 1))?;
                if id == b"all" {
                    ids = vec![id];
                    break;
                }
                if id == b"done" {
                    break;
                }
                ids.push(id);
            }
            ids.join(&b',')
        };
        let mut sources = vec![];
        for id in from.split(|&c| c == b',') {
            if id == b"all" {
                sources = (0..self.nodes.len())
                    .filter(|&i| i != dst && self.nodes[i].info.master())
                    .collect();
                break;
            }
            if id.is_empty() {
                continue;
            }
            let Some(src) = self.find_id(id).filter(|&i| self.nodes[i].info.master()) else {
                println!(
                    "*** The specified node ({}) is not known or not a master, please retry.",
                    text(id)
                );
                return Ok(false);
            };
            if src == dst {
                println!("*** It is not possible to use the target node as source node.");
                continue;
            }
            if !sources.contains(&src) {
                sources.push(src);
            }
        }
        if sources.is_empty() {
            eprintln!("*** No source nodes given, operation aborted.");
            return Ok(false);
        }
        println!("\nReady to move {count} slots.\n  Source nodes:");
        for &src in &sources {
            println!("{}", self.node_info(src, 4));
        }
        println!(
            "  Destination node:\n{}\n  Resharding plan:",
            self.node_info(dst, 4)
        );
        let table = self.reshard_table(&sources, count as usize);
        for &(src, slot) in &table {
            println!("    Moving slot {slot} from {}", self.nodes[src].info.id);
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
                println!(
                    "Moving {} slots from {} to {}",
                    slots.len(),
                    self.nodes[src].info.address(),
                    self.nodes[dst].info.address()
                );
                self.atomic_move(src, dst, &slots, false)?;
            }
        } else {
            for (src, slot) in table {
                self.move_slot(src, dst, slot, false, false)?;
            }
        }
        Ok(true)
    }
}
fn confirm_reshard() -> io::Result<bool> {
    print!("Do you want to proceed with the proposed reshard plan (yes/no)? ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim_end() == "yes")
}
impl Manager<'_> {
    fn rebalance(&mut self) -> io::Result<bool> {
        let mut weights = vec![1.0f32; self.nodes.len()];
        for raw in &self.options.weights {
            let Some(eq) = raw.iter().position(|&c| c == b'=') else {
                println!("*** invalid input {}", text(raw));
                return Ok(false);
            };
            let prefix = text(&raw[..eq]).to_lowercase();
            let Some(i) = self
                .nodes
                .iter()
                .position(|n| n.info.id.starts_with(&prefix))
            else {
                println!("*** No such master node {prefix}");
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
            println!("*** Please fix your cluster problems before rebalancing");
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
            println!(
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
        println!(
            ">>> Rebalancing across {} nodes. Total weight = {:.2}",
            involved.len(),
            total
        );
        if self.config.verbose {
            for &i in &sorted {
                println!(
                    "{} balance is {} slots",
                    self.nodes[i].info.address(),
                    balance[i]
                );
            }
        }
        let atomic = !self.options.simulate && self.asm_enabled()?;
        let (mut lo, mut hi) = (0, sorted.len().saturating_sub(1));
        while lo < hi {
            let (dst, src) = (sorted[lo], sorted[hi]);
            let count = balance[dst].unsigned_abs().min(balance[src].unsigned_abs()) as usize;
            if count > 0 {
                println!(
                    "Moving {count} slots from {} to {}",
                    self.nodes[src].info.address(),
                    self.nodes[dst].info.address()
                );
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
                    print!("{}", "#".repeat(count));
                } else if atomic {
                    self.atomic_move(src, dst, &slots, true)?;
                    print!("{}", "#".repeat(count));
                } else {
                    for slot in slots {
                        self.move_slot(src, dst, slot, true, false)?;
                        print!("#");
                        io::stdout().flush()?;
                    }
                }
                println!();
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
            eprintln!("Setting a node timeout of less than 100 milliseconds is a bad idea.");
            return Ok(false);
        }
        println!(">>> Reconfiguring node timeout in every cluster node...");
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
                    println!("*** New timeout set for {}", self.nodes[i].info.address());
                    ok += 1;
                }
                Err(e) => {
                    println!(
                        "ERR setting node-timeout for {}: {e}",
                        self.nodes[i].info.address()
                    );
                    errors += 1;
                }
            }
        }
        println!(">>> New node timeout set. {ok} OK, {errors} ERR.");
        Ok(true)
    }
    fn call(&mut self) -> io::Result<bool> {
        let args: Vec<_> = self.options.args[1..]
            .iter()
            .map(|v| c_string(v).to_vec())
            .collect();
        print!(">>> Calling");
        for arg in &args {
            print!(" {}", text(arg));
        }
        println!();
        for i in 0..self.nodes.len() {
            if (self.options.only_masters && !self.nodes[i].info.master())
                || (self.options.only_replicas && self.nodes[i].info.master())
            {
                continue;
            }
            match self.nodes[i].session.command(&args) {
                Ok(reply) => {
                    let raw = crate::output::format_reply(
                        &reply,
                        crate::output::OutputMode::Raw,
                        &self.config.bulk_delimiter,
                        &self.config.delimiter,
                    );
                    let raw = raw
                        .strip_suffix(self.config.bulk_delimiter.as_slice())
                        .unwrap_or(&raw);
                    println!("{}: {}", self.nodes[i].info.address(), text(raw));
                }
                Err(_) => println!("{}: Failed!", self.nodes[i].info.address()),
            }
        }
        Ok(true)
    }
    fn check_fix_danger(&self, kind: &str) -> io::Result<()> {
        if self.unreachable > 0 && !self.options.fix_with_unreachable_masters {
            return Err(fail(format!(
                "*** Fixing {kind} with {} unreachable masters is dangerous: redis-cli will assume that slots about masters that are not reachable are not covered, and will try to reassign them to the reachable nodes. This can cause data loss and is rarely what you want to do. If you really want to proceed use the --cluster-fix-with-unreachable-masters option.",
                self.unreachable
            )));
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
    fn assign_owner(&mut self, slot: u16, owner: usize) -> io::Result<()> {
        let id = self.nodes[owner].info.id.clone();
        let s = slot.to_string();
        let _ = self.cmd(owner, &["CLUSTER", "DELSLOTS", &s]);
        self.cmd(owner, &["CLUSTER", "ADDSLOTS", &s])?;
        self.cmd(owner, &["CLUSTER", "SETSLOT", &s, "STABLE"])?;
        self.cmd(owner, &["CLUSTER", "BUMPEPOCH"])?;
        for i in 0..self.nodes.len() {
            if !self.nodes[i].info.master() {
                continue;
            }
            if i != owner {
                self.cmd(i, &["CLUSTER", "SETSLOT", &s, "NODE", &id])?;
            }
            self.nodes[i].info.slots.remove(&slot);
        }
        self.nodes[owner].info.slots.insert(slot);
        Ok(())
    }
    fn fix_open(&mut self, slot: u16) -> io::Result<()> {
        self.check_fix_danger("open slots")?;
        println!(">>> Fixing open slot {slot}");
        let owners = self.owners(slot)?;
        let migrating: Vec<_> = (0..self.nodes.len())
            .filter(|&i| self.nodes[i].info.migrating.contains_key(&slot))
            .collect();
        let importing: Vec<_> = (0..self.nodes.len())
            .filter(|&i| self.nodes[i].info.importing.contains_key(&slot))
            .collect();
        if migrating.len() == 1 && importing.len() == 1 {
            println!(
                ">>> Case 1: Moving slot {slot} from {} to {}",
                self.nodes[migrating[0]].info.address(),
                self.nodes[importing[0]].info.address()
            );
            self.move_slot(migrating[0], importing[0], slot, false, false)?;
            return Ok(());
        }
        let Some(&(owner, _)) = owners.iter().max_by_key(|(_, count)| *count) else {
            return Err(fail(format!("[ERR] No owner found for slot {slot}")));
        };
        for &(i, count) in &owners {
            if i != owner && count > 0 {
                self.move_slot(i, owner, slot, false, true)?;
            }
        }
        for i in migrating.into_iter().chain(importing) {
            self.cmd(i, &["CLUSTER", "SETSLOT", &slot.to_string(), "STABLE"])?;
        }
        self.assign_owner(slot, owner)
    }
    fn fix_coverage(&mut self, covered: &BTreeSet<u16>) -> io::Result<()> {
        self.check_fix_danger("slots coverage")?;
        println!(">>> Fixing slots coverage...");
        let mut repairs = vec![];
        for slot in 0..16384u16 {
            if covered.contains(&slot) {
                continue;
            }
            let owners = self.owners(slot)?;
            let owner = owners
                .iter()
                .max_by_key(|(_, n)| *n)
                .map(|(i, _)| *i)
                .or_else(|| self.nodes.iter().position(|n| n.info.master()))
                .ok_or_else(|| fail("No master available for uncovered slot"))?;
            repairs.push((slot, owner, owners));
        }
        // Upstream explicitly requires manual confirmation even with --cluster-yes.
        if !confirm("Fix these slots by covering with a random node?", false)? {
            return Err(fail("Slots coverage repair aborted"));
        }
        for (slot, owner, owners) in repairs {
            for (src, count) in owners {
                if src != owner && count > 0 {
                    self.move_slot(src, owner, slot, false, true)?;
                }
            }
            self.assign_owner(slot, owner)?;
        }
        Ok(())
    }
    fn multiple_owners(&mut self, fix: bool) -> io::Result<bool> {
        println!(">>> Check for multiple slot owners...");
        let mut errors = 0;
        for slot in 0..16384u16 {
            let owners = self.owners(slot)?;
            if owners.len() < 2 {
                continue;
            }
            errors += 1;
            println!("[WARNING] Slot {slot} has {} owners:", owners.len());
            for &(i, _) in &owners {
                println!("    {}", self.nodes[i].info.address());
            }
            if fix {
                println!(">>> Fixing multiple owners for slot {slot}...");
                let &(owner, _) = owners
                    .iter()
                    .max_by_key(|(_, n)| *n)
                    .ok_or_else(|| fail("No slot owners"))?;
                for &(src, count) in &owners {
                    if src != owner && count > 0 {
                        self.move_slot(src, owner, slot, false, true)?;
                    }
                }
                self.assign_owner(slot, owner)?;
                errors -= 1;
            }
        }
        if errors == 0 {
            println!("[OK] No multiple owners found.");
        }
        Ok(errors == 0)
    }
    fn import(&mut self) -> io::Result<bool> {
        let Some(from) = &self.options.from else {
            eprintln!("[ERR] Option '--cluster-from' is required for subcommand 'import'.");
            return Ok(false);
        };
        let Some((host, port, _)) = address(from).filter(|(_, p, _)| *p != 0) else {
            eprintln!(
                "[ERR] Invalid --cluster-from host. You need to pass a valid address (ie. 120.0.0.1:7000)."
            );
            return Ok(false);
        };
        println!(
            ">>> Importing data from {host}:{port} to cluster {}",
            self.nodes[0].info.address()
        );
        if !self.check(false, false)? {
            return Ok(false);
        }
        let mut source_config = self.config.clone();
        source_config.auth = self.options.from_pass.clone();
        source_config.user = self.options.from_user.clone();
        let mut source = connect_node(
            &source_config,
            NodeInfo {
                host,
                port,
                ..NodeInfo::default()
            },
        )?;
        let info = payload(source.session.command(&words(&["INFO"]))?)?;
        if info_field(&info, "cluster_enabled") != 0 {
            println!("[ERR] The source node should not be a cluster node.");
            return Ok(false);
        }
        let size = number(source.session.command(&words(&["DBSIZE"]))?)?;
        println!("*** Importing {size} keys from DB 0");
        let mut cursor = b"0".to_vec();
        loop {
            let reply = source.session.command(&[
                b"SCAN".to_vec(),
                cursor,
                b"COUNT".to_vec(),
                b"1000".to_vec(),
            ])?;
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
                print!("Migrating {} to {}: ", text(&key), node.address());
                let mut cmd = words(&["MIGRATE", &node.host, &node.port.to_string()]);
                cmd.push(c_string(&key).to_vec());
                cmd.extend(words(&["0", &self.options.timeout.to_string()]));
                self.migration_auth(&mut cmd);
                if self.options.copy {
                    cmd.push(b"COPY".to_vec());
                }
                if self.options.replace {
                    cmd.push(b"REPLACE".to_vec());
                }
                if let Reply::Error(e) = source.session.command(&cmd)? {
                    println!(
                        "Source {} replied with error:\n{}",
                        source.info.address(),
                        text(&e)
                    );
                    return Ok(false);
                }
                println!("OK");
            }
            if cursor == b"0" {
                break;
            }
        }
        Ok(true)
    }
    fn backup(&mut self) -> io::Result<bool> {
        let healthy = self.check(false, false)?;
        let dir = crate::modes::path(&self.options.args[1]);
        let display = text(&self.options.args[1]);
        match std::fs::metadata(&dir) {
            Err(e) => {
                if e.kind() == io::ErrorKind::NotFound {
                    println!("[ERR] The specified backup directory '{display}' does not exist.");
                } else {
                    println!(
                        "[ERR] Cannot stat backup directory {display}: {}",
                        error_text(&e)
                    );
                }
                println!("[ERR] Failed to back cluster!");
                return Ok(false);
            }
            Ok(meta) if !meta.is_dir() => {
                println!(
                    "[ERR] The specified backup path '{display}' exists but is not a directory.\n[ERR] Failed to back cluster!"
                );
                return Ok(false);
            }
            _ => {}
        }
        let mut json = String::from("[\n");
        for i in 0..self.nodes.len() {
            if i > 0 {
                json.push_str(",\n");
            }
            json.push_str(&node_json(&self.nodes[i].info, if healthy { 0 } else { 1 }));
            if !self.nodes[i].info.master() {
                continue;
            }
            let node = &self.nodes[i].info;
            println!(">>> Node {} -> Saving RDB...", node.address());
            io::stdout().flush()?;
            let filename = dir.join(format!(
                "redis-node-{}-{}-{}.rdb",
                node.host, node.port, node.id
            ));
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
            if crate::modes::download_rdb(&mut self.nodes[i].session, &config)? != 0 {
                return Ok(false);
            }
        }
        json.push_str("\n]");
        let path = dir.join("nodes.json");
        println!("Saving cluster configuration to: {}", path.display());
        std::fs::write(path, json)?;
        if !healthy {
            println!(
                "*** Cluster seems to have some problems, please be aware of it if you're going to restore this backup."
            );
        }
        println!("[OK] Backup created into: {display}");
        Ok(true)
    }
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
fn node_json(node: &NodeInfo, errors: usize) -> String {
    let replica = node
        .replica
        .as_ref()
        .map_or("null".to_owned(), |id| format!("\"{id}\""));
    let slots = slots_string(&node.slots).replace('-', ",");
    let flags = node
        .flags
        .iter()
        .filter(|f| f.as_str() != "myself")
        .cloned()
        .collect::<Vec<_>>()
        .join(",");
    let mut out = format!(
        "  {{\n    \"name\": \"{}\",\n    \"host\": \"{}\",\n    \"port\": {},\n    \"replicate\": {},\n    \"slots\": [{}],\n    \"slots_count\": {},\n    \"flags\": \"{}\",\n    \"current_epoch\": {}",
        node.id,
        node.host,
        node.port,
        replica,
        slots,
        node.slots.len(),
        flags,
        node.epoch
    );
    if errors > 0 {
        out.push_str(&format!(",\n    \"cluster_errors\": {errors}"));
    }
    for (name, items) in [
        ("migrating", &node.migrating),
        ("importing", &node.importing),
    ] {
        if !items.is_empty() {
            out.push_str(&format!(
                ",\n    \"{name}\": {{{}}}",
                items
                    .iter()
                    .map(|(slot, id)| format!("\"{slot}\": \"{id}\""))
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
    }
    out.push_str("\n  }");
    out
}

/// Execute a cluster-manager command. All server effects occur through Rust RESP.
pub fn run(options: &ClusterOptions, config: &Config) -> io::Result<u8> {
    let Some(command) = options.command.as_deref() else {
        return Ok(0);
    };
    let Some((name, arity, _, _)) = COMMANDS
        .iter()
        .find(|(name, _, _, _)| name.as_bytes() == c_string(command))
    else {
        eprintln!("Unknown --cluster subcommand");
        return Ok(1);
    };
    if (*arity > 0 && options.args.len() != *arity as usize)
        || (*arity < 0 && options.args.len() < arity.unsigned_abs() as usize)
    {
        eprintln!("[ERR] Wrong number of arguments for specified --cluster sub command");
        return Ok(1);
    }
    if *name == "help" {
        io::stdout().write_all(&manager_help())?;
        return Ok(1);
    }
    let mut options = options.clone();
    options.yes |= std::env::var_os("REDISCLI_CLUSTER_YES").is_some_and(|v| v == "1");
    if options.from_askpass {
        eprint!("Please input import source node password: ");
        io::stderr().flush()?;
        let mut password = vec![];
        io::stdin().lock().read_until(b'\n', &mut password)?;
        while matches!(password.last(), Some(b'\r' | b'\n')) {
            password.pop();
        }
        options.from_pass = Some(password);
    }
    let mut manager = Manager {
        options: &options,
        config,
        nodes: vec![],
        unreachable: 0,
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
                    eprint!("{INVALID_HOST}");
                    return Ok(false);
                };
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
            if e.kind() != io::ErrorKind::ConnectionRefused
                && e.kind() != io::ErrorKind::AddrNotAvailable
            {
                println!("{}", error_text(&e));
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
        assert_eq!(n.migrating.get(&5).map(String::as_str), Some("other"));
        assert_eq!(n.importing.get(&6).map(String::as_str), Some("source"));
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
}
