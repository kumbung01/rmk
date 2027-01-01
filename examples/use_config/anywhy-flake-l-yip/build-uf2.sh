#!/usr/bin/env bash
# Builds dongle.uf2, keyboard-left.uf2 and keyboard-right.uf2 into the directory given as the first argument.
set -euo pipefail
out=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "$0")"
cargo build --release
for pair in dongle:dongle left:keyboard-left right:keyboard-right; do
  name=${pair#*:}
  rust-objcopy -O ihex "target/thumbv7em-none-eabihf/release/${pair%%:*}" "$out/$name.hex"
  cargo hex-to-uf2 --input-path "$out/$name.hex" --output-path "$out/$name.uf2" --family nrf52840
done
cp keyboard.toml "$out/"
