# Contributing to qrgen

Thanks for helping improve qrgen!

## Setup

Install Rust 1.88 or newer via [rustup](https://rustup.rs), then:

```bash
git clone https://github.com/IvanowGG/qrgen.git
cd qrgen
cargo test
```

## Before opening a pull request

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

- New payload types go into `src/payload.rs` with unit tests for their exact text format.
- Every new output path needs an integration test that decodes the result with `rqrr`
  (see `tests/cli.rs`): a QR code that does not scan is a bug.
- Add an entry under `## [Unreleased]` in `CHANGELOG.md` and use [Conventional Commits](https://www.conventionalcommits.org/).

## Reporting bugs

Please include `qrgen --version`, the command, the generated file and the scanner app that failed to read it.
