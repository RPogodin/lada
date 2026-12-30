#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/env.sh
lada_release_paths
# Use stable English filenames on every build machine.
export LADA_LANG=en
mkdir -p dist target
build=$(mktemp -d "$PWD/target/lada-bundle.XXXXXX")
app="$build/Lada.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" "$build/Lada.iconset"
cargo build --locked --release --target x86_64-apple-darwin --target aarch64-apple-darwin
lipo -create target/x86_64-apple-darwin/release/edo target/aarch64-apple-darwin/release/edo -output "$contents/MacOS/edo"
lipo "$contents/MacOS/edo" -verify_arch x86_64 arm64
version=$(lada_version)
sed "s/@LADA_VERSION@/$version/g" native/Info.plist > "$contents/Info.plist"
plutil -lint "$contents/Info.plist"
if [ "${REBUILD_ICON:-0}" = "1" ] || [ ! -f native/Lada.icns ]; then
    clang -fobjc-arc -framework Cocoa native/icon.m -o "$build/draw-icon"
    "$build/draw-icon" "$build/Lada.iconset"
    iconutil -c icns "$build/Lada.iconset" -o native/Lada.icns
fi
sdk=${VST3_SDK:-"$PWD/.research/vst3sdk"}
if [ -f "$sdk/public.sdk/source/main/macmain.cpp" ]; then
    mkdir -p "$contents/Frameworks"
    TRACK_HOST_ONLY=1 ROLL_BUILD="$PWD/target/tracks" VST3_SDK="$sdk" scripts/build-roll.sh
    cp target/tracks/LadaTracks.dylib "$contents/Frameworks/"
    lipo "$contents/Frameworks/LadaTracks.dylib" -verify_arch x86_64 arm64
    cp "$sdk/LICENSE.txt" "$contents/Resources/Steinberg-MIT.txt"
fi
cp native/Lada.icns LICENSE "$contents/Resources/"
cp README.md CHANGELOG.md "$contents/Resources/"
cp -R docs "$contents/Resources/"
mkdir -p "$contents/Resources/scripts"
cp scripts/sound-duplex.py "$contents/Resources/scripts/"
mkdir -p "$contents/Resources/assets/acoustic"
cp assets/acoustic/{bank.pcm,CC0.txt,sources.json,catalog.json,SHA256SUMS} "$contents/Resources/assets/acoustic/"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"
"$contents/MacOS/edo" --version
"$contents/MacOS/edo" guide > "$build/Lada-guide.html"
if [ "${LADA_ONLY_APP:-0}" = 1 ]; then
    ditto -c -k --norsrc --keepParent "$app" "$build/Lada-macOS.zip"
    for item in Lada.app Lada-macOS.zip Lada-guide.html; do
        if [ -e "dist/$item" ]; then mv "dist/$item" "$build/previous-$item"; fi
        mv "$build/$item" "dist/$item"
    done
    codesign --verify --strict dist/Lada.app
    echo "Ready: $PWD/dist/Lada.app"
    exit 0
fi
"$contents/MacOS/edo" --workspace "$build/demo" examples "$build/Lada Examples"
"$contents/MacOS/edo" --workspace "$build/demo" export "$build/Lada-19EDO.wav"
"$contents/MacOS/edo" --workspace "$build/demo" render "$build/Lada Examples/Warm Current · quartet.lada" "$build/Lada-Acoustic.wav"
"$contents/MacOS/edo" --workspace "$build/demo" render "$build/Lada Examples/While the Window Glows.lada" "$build/Lada-31EDO.wav"
"$contents/MacOS/edo" --workspace "$build/demo" render "$build/Lada Examples/While the Window Glows.lada" "$build/Lada-31EDO-master.wav" --lufs -14 --peak -1 --limit-db 0 > "$build/Lada-31EDO-levels.json"
ditto -c -k --norsrc --keepParent "$build/Lada Examples" "$build/Lada-examples.zip"
ditto -c -k --norsrc --keepParent "$app" "$build/Lada-macOS.zip"
if [ -e dist/Lada.app ]; then mv dist/Lada.app "$build/previous.app"; fi
mv "$app" dist/Lada.app
mv "$build/Lada-macOS.zip" dist/Lada-macOS.zip
mv "$build/Lada-examples.zip" dist/Lada-examples.zip
mv "$build/Lada-guide.html" dist/Lada-guide.html
mv "$build/Lada-19EDO.wav" dist/Lada-19EDO.wav
mv "$build/Lada-Acoustic.wav" dist/Lada-Acoustic.wav
mv "$build/Lada-31EDO.wav" dist/Lada-31EDO.wav
mv "$build/Lada-31EDO-master.wav" dist/Lada-31EDO-master.wav
mv "$build/Lada-31EDO-levels.json" dist/Lada-31EDO-levels.json
cp "$build/Lada Examples/While the Window Glows.lada" dist/Lada-31EDO.lada
cp docs/START.md dist/Lada-Start.md
cp docs/TEST_REPORT.md dist/Lada-QA.md
codesign --verify --strict dist/Lada.app
python3 -I -c 'from pathlib import Path
import json
p = Path("dist").resolve()
entry = {"command": str(p/"Lada.app/Contents/MacOS/edo"), "args": ["mcp"]}
for name,args in [
    ("lada.mcp.json", ["mcp"]),
    ("lada-review.mcp.json", ["mcp", "--review-only"]),
    ("lada-wave.mcp.json", ["mcp", "--wave"]),
    ("lada-wave-review.mcp.json", ["mcp", "--wave", "--review-only"]),
]:
    entry["args"]=args
    key = "lada-wave" if "--wave" in args else "lada"
    (p/name).write_text(json.dumps({"mcpServers": {key: entry}},ensure_ascii=False,indent=2)+"\n",encoding="utf-8")'
echo "Ready: $PWD/dist/Lada.app"
