#!/usr/bin/env bash
# The size that the tables add to a program, and what the linker keeps of them: each example is
# built in release mode, stripped, and its size in bytes is printed. `size_none` asks nothing of
# the library, and the difference of each other from it is what the library costs that program.
set -euo pipefail
cd "$(dirname "$0")/.."
for name in none xid category dependency parser all; do
    cargo build --release --locked --quiet --example "size_$name" 2>/dev/null
    path="target/release/examples/size_$name"
    strip -x "$path" 2>/dev/null || true
    printf '%-14s %10d bytes\n' "size_$name" "$(wc -c < "$path" | tr -d ' ')"
done
