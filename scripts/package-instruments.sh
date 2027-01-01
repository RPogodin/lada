#!/bin/bash
# Keep the two instruments usable without Lada.app or Lada Roll.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/env.sh
export LADA_LANG=en
dest="${LADA_DIST_DIR:-$PWD/dist}"
export INSTRUMENT_BUILD="${INSTRUMENT_BUILD:-$PWD/target/instruments}"
mkdir -p target "$dest"
work=$(mktemp -d "$PWD/target/lada-instruments.XXXXXX")
out="$work/Lada Instruments"
mkdir -p "$out/ru" "$out/figures"
if [ "${REUSE_INSTRUMENTS:-0}" != 1 ]; then scripts/build-instruments.sh; fi
validator="$PWD/target/sdk/bin/Release/validator"
if [ ! -x "$validator" ]; then
    export PATH="$PWD/.toolchain/vst-build/bin:$PATH"
    cmake --build target/sdk --target validator -j3
fi
version=$(lada_version)
for name in Rift Wave; do
    bundle="$out/Lada $name.vst3"
    ditto --norsrc "$INSTRUMENT_BUILD/Lada $name.vst3" "$bundle"
    bridge="$bundle/Contents/Helpers/lada-vst-mcp"
    for file in "$bundle/Contents/MacOS/Lada $name" "$bridge"; do
        lipo "$file" -verify_arch x86_64 arm64
    done
    codesign --verify --deep --strict "$bundle"
    test "$("$bridge" --version)" = "Lada VST3 MCP $version"
    "$validator" "$bundle" > "$work/validator-$name.log"
    tail -3 "$work/validator-$name.log"
done
LADA_INSTRUMENT_FIXTURES=1 INSTRUMENT_BUILD="$out" scripts/test-instruments.sh headless
python3 -B plugin/tests/instrument_projects.py "$out/Start"
INSTRUMENT_BUILD="$out" python3 -B plugin/tests/check_starter.py "$out/Start"
cp LICENSE CHANGELOG.md docs/INSTRUMENTS.md "$out/"
cp docs/ru/INSTRUMENTS.md "$out/ru/"
cp docs/figures/{rift-vst3,wave-vst3}{,-ru}.png "$out/figures/"
(
    cd "$out"
    find . -type f ! -name SHA256SUMS -print | LC_ALL=C sort | while read -r name; do
        shasum -a 256 "$name"
    done > SHA256SUMS
    shasum -a 256 -c SHA256SUMS
)
archive=Lada-Instruments-macOS.zip
ditto -c -k --norsrc --keepParent "$out" "$work/$archive"
for item in "Lada Instruments" "$archive"; do
    if [ -e "$dest/$item" ]; then mv "$dest/$item" "$work/old-$item"; fi
    mv "$work/$item" "$dest/$item"
done
echo "Ready: $dest/$archive"
