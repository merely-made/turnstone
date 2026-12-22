#!/bin/sh
set -eu
out=${1:?usage: build.sh NEW_FOLDER}
here=$(cd "$(dirname "$0")" && pwd)
target=${CARGO_TARGET_DIR:-$here/../target}
cargo build --manifest-path "$here/Cargo.toml" --release --lib --target wasm32-unknown-unknown
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" --out-name clip_page \
  "$target/wasm32-unknown-unknown/release/clip_page.wasm"
cp "$here/open.html" "$here/open.css" "$here/open.js" "$out/"
