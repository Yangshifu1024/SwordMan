#!/bin/bash
set -euo pipefail

cargo +stable build --release --locked --bin swordman --target wasm32-unknown-unknown
out=target/web
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --remove-name-section --out-dir "$out" \
  target/wasm32-unknown-unknown/release/swordman.wasm
cp packaging/web/{index.html,OFL.txt} assets/icon.png "$out/"
cd "$out"
zip -q -X - index.html icon.png OFL.txt swordman.js swordman_bg.wasm > ../SwordMan-web.zip
unzip -tq ../SwordMan-web.zip
