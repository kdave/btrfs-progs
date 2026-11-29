# btrfs-rs (experimental)

Experimental Rust implementation of btrfs-progs.

The long term goal is a function-parity Rust version of btrfs-progs, not just
read-only tools. The near term goal is to evaluate the approach with
`inspect-internal dump-super` and `inspect-internal dump-tree`.

For evaluation only. Not part of the default build and not installed.

## Layout

- `src/disk/`: on-disk format definitions (no I/O).

## Building

```
cd rust
cargo build
cargo test
```
