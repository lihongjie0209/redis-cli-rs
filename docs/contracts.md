# Initial implementation contracts

Protocol/render agent owns src/resp.rs and src/output.rs only. Export:
```rust
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
 Simple(Vec<u8>), Error(Vec<u8>), Integer(i64), Bulk(Vec<u8>), Nil,
 Array(Vec<Reply>), Map(Vec<(Reply, Reply)>), Set(Vec<Reply>),
 Double(Vec<u8>), Boolean(bool), BigNumber(Vec<u8>),
 Verbatim(Vec<u8>, Vec<u8>), Push(Vec<Reply>),
}
pub fn read_reply<R: std::io::BufRead>(reader: &mut R) -> std::io::Result<Reply>;
pub fn write_command<W: std::io::Write>(writer: &mut W, args: &[Vec<u8>]) -> std::io::Result<()>;
// output.rs
pub enum OutputMode { Standard, Raw, Csv, Json, QuotedJson }
pub fn format_reply(reply: &crate::resp::Reply, mode: OutputMode, delimiter: &[u8], bulk_delimiter: &[u8]) -> Vec<u8>;
```
Parent adds module declarations after integration. Formatting function includes final delimiters as upstream does. Coordinate corrections via report.

Input agent owns src/args.rs, src/input.rs only. Export:
```rust
pub struct Config { pub host: String, pub port: u16, pub socket: Option<String>, pub user: Option<Vec<u8>>, pub auth: Option<Vec<u8>>, pub db: i64, pub resp3: bool, pub output: Option<String>, pub delimiter: Vec<u8>, pub bulk_delimiter: Vec<u8>, pub stdin_last: bool, pub stdin_tag: Option<Vec<u8>>, pub quoted_input: bool, pub repeat: i64, pub interval: f64, pub cluster: bool, pub exit_on_error: bool, pub no_auth_warning: bool, pub command: Vec<Vec<u8>> }
pub enum Action { Run(Config), Help, Version }
pub fn parse(args: Vec<std::ffi::OsString>) -> Result<Action, Vec<u8>>; // argv excluding executable
pub fn split_args(line: &[u8]) -> Result<Vec<Vec<u8>>, Vec<u8>>; // input.rs
```
Config::parse reads REDISCLI_AUTH, handles -u URI, and reports exact upstream diagnostics. Help/version rendering is parent responsibility. Do not introduce synthetic unsupported messages as accepted compatibility; record missing options. Consider exposing additional fields if parent approves.

Test agent owns tests/, tools/, docs/coverage.md, tasks/testing-report.md. Python stdlib subprocess/socket/pty harness permitted. Build upstream in .reference/ isolated source copy, binaries in artifacts/reference/. Pin full SHA and build flags. Candidate path supplied via --candidate. Byte-compare stdout, stderr, exit status with explicit deadlines. Controlled fake RESP fixtures cover all reply types independent of server nondeterminism. Real isolated server covers commands and state. Retain per-case artifacts. Enumerate all upstream options/modes, including unimplemented, in coverage ledger; no misleading coverage percentage.
