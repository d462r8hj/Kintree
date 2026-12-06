#!/usr/bin/env bash
# Builds the web version (WebAssembly) into dist/.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
if ! command -v wasm-bindgen >/dev/null 2>&1; then
  cargo install wasm-bindgen-cli --version 0.2.130 --locked
fi
cargo build --release --lib --target wasm32-unknown-unknown
mkdir -p dist
wasm-bindgen target/wasm32-unknown-unknown/release/kintree.wasm --out-dir dist --target web --no-typescript
cp web/index.html web/manifest.json web/icon.svg dist/
echo "Web build ready in dist/"
