#!/usr/bin/env bash
#
# Fetches what the build and the tests read, into the gitignored .references/ directory:
#
#   - the hub's conformance/ and ucd/, at one commit: the cases of the parser of identifiers, the
#     tools that plant a wrong answer in a copy of them, and the Unicode data files that
#     src/tables.rs is generated from. The commit is HUB_PIN, a full SHA and never a branch or a
#     tag: the answers this library is held to, and the data it carries, change with a deliberate
#     commit here and with nothing else.
#   - NormalizationTest.txt of Unicode 18.0.0, which the hub does not hold, from unicode.org, held to
#     the digest below. The tests read it to hold the crate's normalization to Unicode's own.
#
# Idempotent: re-running fetches only what changed. Pass --force to fetch from scratch.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REF_DIR="$REPO_ROOT/.references"

HUB_REPO="https://github.com/ltr8-io/ltr8-unicode-identifier"
HUB_PIN="864acfee7000d74fb7e0da5bef4d2b6eaf4d5702"

NORMALIZATION_TEST_URL="https://www.unicode.org/Public/18.0.0/ucd/NormalizationTest.txt"
NORMALIZATION_TEST_SHA256="25a50d816764b04abfb4a646d3eb2b2a803284c3873d9a06757b94fe4513dde3"

if [ "${1:-}" = "--force" ]; then
  echo "==> --force: removing $REF_DIR"
  rm -rf "$REF_DIR"
fi

# fetch_pinned <dir> <url> <commit> <path>...
# Shallow-fetches exactly one commit into a checkout at <dir> that holds the paths given alone:
# what else the repository holds is its own instructions and tools, and a copy of them inside this
# tree would be read as this repository's.
fetch_pinned() {
  local dir="$1" url="$2" ref="$3"
  shift 3
  local path="$REF_DIR/$dir"
  mkdir -p "$(dirname "$path")"

  if [ ! -d "$path/.git" ]; then
    echo "==> cloning $dir"
    rm -rf "$path"
    git init --quiet "$path"
    git -C "$path" remote add origin "$url"
    git -C "$path" sparse-checkout set --no-cone "$@"
  fi

  local head
  head="$(git -C "$path" rev-parse --verify --quiet HEAD || true)"
  if [ -n "$head" ] && [ "$head" = "$(git -C "$path" rev-parse --verify --quiet "$ref^{commit}" || true)" ]; then
    echo "==> $dir already at $ref"
    return
  fi

  echo "==> fetching $dir @ $ref"
  git -C "$path" fetch --depth 1 --quiet origin "$ref"
  git -C "$path" checkout --quiet --detach FETCH_HEAD
  echo "    $dir -> $(git -C "$path" rev-parse --short HEAD)"
}

# fetch_file <path> <url> <sha256>
# Downloads to a file, never into a pipe, and keeps it only where its digest is the one stated.
fetch_file() {
  local path="$REF_DIR/$1" url="$2" digest="$3"
  if [ -f "$path" ] && [ "$(shasum -a 256 "$path" | cut -d' ' -f1)" = "$digest" ]; then
    echo "==> $1 already fetched"
    return
  fi
  echo "==> fetching $1"
  mkdir -p "$(dirname "$path")"
  curl --fail --silent --show-error --location --retry 3 --retry-all-errors --max-time 300 --output "$path.part" "$url"
  if [ "$(shasum -a 256 "$path.part" | cut -d' ' -f1)" != "$digest" ]; then
    rm -f "$path.part"
    echo "$1 is not the file whose digest is $digest" >&2
    exit 1
  fi
  mv "$path.part" "$path"
}

fetch_pinned hubs/ltr8-unicode-identifier "$HUB_REPO" "$HUB_PIN" /conformance/ /ucd/ /docs/differences.md
fetch_file unicode/18.0.0/NormalizationTest.txt "$NORMALIZATION_TEST_URL" "$NORMALIZATION_TEST_SHA256"

echo
echo "References ready in .references/"
