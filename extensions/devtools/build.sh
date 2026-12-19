#!/usr/bin/env bash
# Rebuild the DevTools decoder wasm from fluxen's Rust codec (ADR 0080).
# The built acc_decoder.wasm is committed so the extension loads unpacked without a build.
set -euo pipefail
cd "$(dirname "$0")/decoder"
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/acc_decoder.wasm ../acc_decoder.wasm
echo "built $(cd .. && pwd)/acc_decoder.wasm"
