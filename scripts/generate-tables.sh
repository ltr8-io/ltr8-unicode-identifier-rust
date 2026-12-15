#!/usr/bin/env bash
#
# Writes src/tables.rs from the hub's ucd/, which scripts/fetch-references.sh fetched. CI runs it
# and fails where the file is not the one that is committed. The program is examples/generate.rs,
# and its output is the same on every host.
#
# usage: generate-tables.sh [OUTPUT]     (src/tables.rs by default)

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

UCD=".references/hubs/ltr8-unicode-identifier/ucd"
OUT="${1:-src/tables.rs}"

if [ ! -d "$UCD" ]; then
  echo "$UCD is not there: run scripts/fetch-references.sh" >&2
  exit 1
fi

cargo run --locked --quiet --example generate -- "$UCD" "$OUT"
