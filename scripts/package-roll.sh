#!/bin/bash
# Package the VST3, a state-bearing piano-roll exercise and a blank generator.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/env.sh
export LADA_LANG=en
mkdir -p target dist
build=$(mktemp -d "$PWD/target/lada-roll-package.XXXXXX")
out="$build/LadaRoll"
mkdir -p "$out"
if [ "${REUSE_ROLL:-0}" != 1 ]; then scripts/build-roll.sh; fi
bundle="${ROLL_BUILD:-$PWD/target/roll}/Lada Roll.vst3"
lipo "$bundle/Contents/MacOS/Lada Roll" -verify_arch x86_64 arm64
codesign --verify --strict "$bundle"
if [ ! -x target/sdk/bin/Release/validator ]; then
    export PATH="$PWD/.toolchain/vst-build/bin:$PATH"
    cmake --build target/sdk --target validator -j3
fi
target/sdk/bin/Release/validator "$bundle" > "$build/validator.log"
tail -3 "$build/validator.log"
LADA_ROLL_FIXTURES=1 ROLL_BUNDLE="$bundle" scripts/test-roll-host.sh headless
python3 plugin/tests/fl_project.py "$build/fixtures"
ditto "$bundle" "$out/Lada Roll.vst3"
cp "$build/fixtures/Lada Roll.fst" "$out/"
cp "$build/fixtures/reference.flp" "$out/Lada 24 EDO.flp"
cp "$build/fixtures/reference.lada" "$out/Lada 24 EDO.lada"
cp LICENSE CHANGELOG.md docs/NOTICE.txt docs/tunings.md docs/edo-counts.csv "$out/"
sed 's|(../plugin/BUILD.md)|(https://github.com/RPogodin/lada/blob/main/plugin/BUILD.md)|g' docs/FL-STUDIO.md > "$out/FL-STUDIO.md"
mkdir -p "$out/ru"
cp docs/ru/FL-STUDIO.md docs/ru/tunings.md "$out/ru/"
if [ -f docs/ROLL-QA.md ]; then cp docs/ROLL-QA.md "$out/"; fi
mkdir -p "$out/figures"
for img in roll routing; do
    if [ -f "docs/figures/$img.png" ]; then cp "docs/figures/$img.png" "$out/figures/"; fi
done
codesign --verify --strict "$out/Lada Roll.vst3"
(cd "$out" && find . -type f ! -name SHA256SUMS -print | LC_ALL=C sort | while read -r name; do
    shasum -a 256 "$name"
done > SHA256SUMS && shasum -a 256 -c SHA256SUMS)
ditto -c -k --norsrc --keepParent "$out" "$build/LadaRoll-macOS.zip"
for item in LadaRoll LadaRoll-macOS.zip; do
    if [ -e "dist/$item" ]; then mv "dist/$item" "$build/old-$item"; fi
    mv "$build/$item" "dist/$item"
done
echo "Ready: $PWD/dist/LadaRoll-macOS.zip"
