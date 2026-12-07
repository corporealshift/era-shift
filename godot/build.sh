#!/bin/sh
# Build the Rust extension and copy it where the Godot project expects it.
set -e
cd "$(dirname "$0")/.."
cargo build --release -p era-shift-godot
cp target/release/libera_shift_godot.so godot/bin/
echo "Built. Run with:  godot --path godot            (add -- --demo for the demo town)"
