#!/usr/bin/env bash
# The size that the tables add to a program, and what the linker keeps of them: each example is
# built in release mode and stripped, and the sizes of its sections are summed, so that the padding
# of a segment to a page (16 KiB in a Mach-O) is not counted. `size_none` asks nothing of the
# library, and the difference of each other from it is what the library costs that program.
# Needs `size -m` of macOS; on Linux, `size -A` sums the same sections.
set -euo pipefail
cd "$(dirname "$0")/.."
sections() {
    if [ "$(uname)" = Darwin ]; then
        size -m "$1" | awk '/^\t*Section / { sum += $NF } END { print sum }'
    else
        size -A "$1" | awk '$1 ~ /^\./ && $2 ~ /^[0-9]+$/ { sum += $2 } END { print sum }'
    fi
}
base=0
for name in none xid category dependency parser all; do
    cargo build --release --locked --quiet --example "size_$name" 2>/dev/null
    path="target/release/examples/size_$name"
    strip -x "$path" 2>/dev/null || true
    total="$(sections "$path")"
    [ "$name" = none ] && base="$total"
    printf '%-16s %10d bytes of sections, %+9d over size_none\n' "size_$name" "$total" "$((total - base))"
done
