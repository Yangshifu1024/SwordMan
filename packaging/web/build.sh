#!/bin/bash
set -euo pipefail

# Optimize only the client for size. Keep the normal release profile for
# Bevy and physics, including their hot rendering and simulation loops.
cargo +stable rustc -p client --release --locked --bin swordman --target wasm32-unknown-unknown -- -C opt-level=s
cargo +stable rustc -p client --release --locked --lib --target wasm32-unknown-unknown -- -C opt-level=s
stage=$(mktemp -d target/web-stage.XXXXXXXX)
trap 'rm -rf "$stage"' EXIT
for module in swordman online; do
  wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section \
    --out-dir "$stage" "target/wasm32-unknown-unknown/release/$module.wasm"
done
python3 packaging/web/package.py "$stage"
