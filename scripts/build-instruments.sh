#!/bin/bash
# Build the two standalone MIDI instruments. Neither embeds the Lada Roll host.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/env.sh
lada_release_paths
source scripts/vst-env.sh
root=${INSTRUMENT_BUILD:-"$PWD/target/instruments"}
mkdir -p "$root"
version=$(lada_version)
host=$(uname -m)
archs=(x86_64 arm64)
if [ "${NATIVE_ONLY:-0}" = 1 ]; then archs=("$host"); fi

for arch in "${archs[@]}"; do
  sys=$arch
  if [ "$arch" = arm64 ]; then sys=aarch64; fi
  tree=target/sdk
  if [ "$arch" != "$host" ]; then tree=target/sdk-$arch; fi
  lada_vst_sdk "$arch" "$tree"
  if [ "${SKIP_RUST:-0}" != 1 ]; then
    cargo build --locked --lib --bin lada-vst-mcp --features plugin --profile plugin --target "$sys-apple-darwin"
  fi
  cp "target/$sys-apple-darwin/plugin/lada-vst-mcp" "$root/bridge-$arch"
  xcrun strip -S "$root/bridge-$arch"
  rustlib="target/$sys-apple-darwin/plugin/libedo.a"
  for synth in Wave Rift; do
    rift=0
    if [ "$synth" = Rift ]; then rift=1; fi
    flags=("-ffile-prefix-map=$sdk=vst3sdk" "-ffile-prefix-map=$PWD=." -DRELEASE -std=c++17 -arch "$arch" \
      -mmacosx-version-min=13.0 -O2 -fvisibility=hidden -I"$sdk")
    clang++ "${flags[@]}" "-DLADA_VERSION=\"$version\"" "-DLADA_RIFT=$rift" -fobjc-arc \
      -Wall -Wextra -Wno-unused-parameter -c plugin/Synth.mm -o "$root/$synth-$arch.o"
    clang++ "${flags[@]}" -bundle -Wl,-dead_strip -Wl,-exported_symbols_list,"$sdk/public.sdk/source/main/macexport.exp" \
      "$root/$synth-$arch.o" "$sdk/public.sdk/source/main/macmain.cpp" \
      "$sdk/public.sdk/source/vst/vstsinglecomponenteffect.cpp" \
      -L"$tree/lib/Release" -lsdk -lsdk_common -lbase -lpluginterfaces "$rustlib" \
      -framework Cocoa -framework WebKit -framework UniformTypeIdentifiers -framework CoreMIDI \
      -framework AudioToolbox -framework AudioUnit -framework CoreAudioKit -framework Security \
      -o "$root/$synth-$arch"
    xcrun strip -S "$root/$synth-$arch"
  done
done
tool="$PWD/target/sdk/bin/Release/moduleinfotool"
if [ ! -x "$tool" ]; then cmake --build target/sdk --target moduleinfotool -j3; fi
for synth in Wave Rift; do
  lower=$(printf %s "$synth" | tr '[:upper:]' '[:lower:]')
  app="$root/Lada $synth.vst3"
  c="$app/Contents"
  mkdir -p "$c/MacOS" "$c/Resources" "$c/Helpers"
  sed -e "s/@LADA_VERSION@/$version/g" -e "s/Lada Roll/Lada $synth/g" \
      -e "s/music.lada.roll.vst3/music.lada.$lower.vst3/g" plugin/Info.plist > "$c/Info.plist"
  plutil -lint "$c/Info.plist"
  cp "$sdk/LICENSE.txt" "$c/Resources/Steinberg-MIT.txt"
  cp LICENSE "$c/Resources/"
  python3 -I scripts/instrument-ui.py "$lower" "$c/Resources/instrument.html"
  executable="$c/MacOS/Lada $synth"
  bridge="$c/Helpers/lada-vst-mcp"
  if [ "${NATIVE_ONLY:-0}" = 1 ]; then
    cp "$root/$synth-$host" "$executable"
    cp "$root/bridge-$host" "$bridge"
  else
    lipo -create "$root/$synth-x86_64" "$root/$synth-arm64" -output "$executable"
    lipo -create "$root/bridge-x86_64" "$root/bridge-arm64" -output "$bridge"
  fi
  codesign --force --sign - --timestamp=none "$bridge"
  codesign --verify --strict "$bridge"
  test "$("$bridge" --version)" = "Lada VST3 MCP $version"
  codesign --force --sign - --timestamp=none "$app"
  "$tool" -create -version "$version" -path "$app" -output "$c/Resources/moduleinfo.json"
  codesign --force --sign - --timestamp=none "$app"
  codesign --verify --deep --strict "$app"
  "$tool" -validate -path "$app"
  file "$executable"
done
