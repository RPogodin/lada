#!/bin/bash
# Install the pinned CC0 multisamples used by both macOS bundles.
set -euo pipefail
cd "$(dirname "$0")/../assets/acoustic"
url=https://github.com/RPogodin/lada/releases/download/v1.2.0/bank.pcm
if [[ ! -e bank.pcm && ! -L bank.pcm ]]; then
    tmp=$(mktemp ./bank.pcm.XXXXXXXX)
    trap 'rm -f "$tmp"' EXIT
    curl --proto '=https' --proto-redir '=https' --fail --location --retry 3 "$url" -o "$tmp"
    expected=$(awk '$2 == "bank.pcm" {print $1}' SHA256SUMS)
    printf '%s  %s\n' "$expected" "$tmp" | shasum -a 256 -c -
    chmod 644 "$tmp"
    mv -n "$tmp" bank.pcm
fi
shasum -a 256 -c SHA256SUMS
