# Contributing to anchorwatch

Thank you for contributing to `anchorwatch`. Read [README.md](README.md) and [docs/README.md](docs/README.md) before making changes so every pull request preserves the determinism, boundary, and gate guarantees of the repository.

## Toolchain

Install Rust `1.100.0` (pinned in [rust-toolchain.toml](rust-toolchain.toml)), plus `wasm32-unknown-unknown`, `wasm-pack`, `mdbook`, and `cargo-deny` when working on the WASM Workbench or operator handbook.

## Local gate

Every pull request must pass the full local gate with zero warnings:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
cargo check --locked -p anchorwatch-core --target wasm32-unknown-unknown --lib
cargo test --locked --manifest-path playground/Cargo.toml
cargo deny check advisories bans licenses sources
python3 scripts/media/render_assets.py --check
sh scripts/release.sh --check
```

## Engineering invariants

- Keep `anchorwatch-core` deterministic, sorted, and free of ambient wall-clock timestamps (`SystemTime::now()`).
- Preserve the engine's Never List: never edit concept bodies, stamp verification events, invent review dates, choose supersession targets, or delete files.
- Keep `Cargo.lock` free of git dependencies (`unknown-git = "deny"` in `deny.toml`).
- Avoid em dashes and en dashes across tracked docs, code comments, and SVG assets.

## Security disclosures

Do not open public issues for suspected vulnerabilities. Follow [SECURITY.md](SECURITY.md).
