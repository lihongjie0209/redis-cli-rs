# redis-cli-rs

Rust implementation targeting exact observable compatibility with the pinned Redis CLI reference. **Work in progress; full compatibility has not been achieved.**

The binary is named `redis-cli`; use its explicit path to avoid confusing it with the official reference. Implementation does not invoke the official CLI.

```sh
cargo build
cargo test
```

See docs/contracts.md for agent boundaries and docs/compatibility.md for acceptance rules. This repository is local, unpublished, and has no release license selected yet.
