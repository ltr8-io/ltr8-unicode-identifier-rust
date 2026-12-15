#!/usr/bin/env bash
#
# Runs the tests on the oldest dependencies that Cargo.toml admits: serde_json, which reads the suite
# for the tests; ltr8-unicode-units at 1.0.0, which counts a parser's lengths; and
# unicode-normalization at 0.1.26, the first that holds Unicode 18.0. Its own tinyvec is taken at
# 1.6.0, which the tests have run on. Cargo.lock holds the newest that builds on Rust 1.85.
#
# It puts Cargo.lock back as it was.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

LOCK="$(mktemp)"
cp Cargo.lock "$LOCK"
trap 'cp "$LOCK" Cargo.lock; rm -f "$LOCK"' EXIT

cargo update --quiet serde_json --precise 1.0.30
cargo update --quiet ltr8-unicode-units --precise 1.0.0
cargo update --quiet unicode-normalization --precise 0.1.26
cargo update --quiet tinyvec --precise 1.6.0
cargo tree --locked --edges normal

cargo test --locked
