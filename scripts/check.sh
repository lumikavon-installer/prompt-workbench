#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo clippy --locked --workspace --exclude prompt-workbench --all-targets -- -D warnings
cargo test --locked --workspace --exclude prompt-workbench
npm --prefix ui ci
npm --prefix ui test
npm --prefix ui run build
# Native desktop toolchain/WebKit dependencies required. No environment bypass.
cargo check --locked -p prompt-workbench
