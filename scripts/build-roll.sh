#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/env.sh
lada_release_paths
sdk=${VST3_SDK:-"$PWD/.research/vst3sdk"}
if [ ! -f "$sdk/CMakeLists.txt" ] && [ -f "$PWD/vendor-vst3/CMakeLists.txt" ]; then
  sdk="$PWD/vendor-vst3"
fi
tools="$PWD/.toolchain/vst-build/bin"
export PATH="$tools:$PATH"
export SDKROOT="$(xcrun --sdk macosx --show-sdk-path)"
if ! xcodebuild -version >/dev/null 2>&1; then
  export XCODE_VERSION=${XCODE_VERSION:-$(clang --version | awk 'NR==1 {print $4}')}
fi
if [ ! -f "$sdk/public.sdk/source/main/macmain.cpp" ]; then
  echo 'Missing SDK, see plugin/BUILD.md' >&2
  exit 2
fi
root="${ROLL_BUILD:-$PWD/target/roll}"
app="$root/Lada Roll.vst3"
c="$app/Contents"
mkdir -p "$c/MacOS" "$c/Resources"
version=$(lada_version)
sed "s/@LADA_VERSION@/$version/g" plugin/Info.plist > "$c/Info.plist"
plutil -lint "$c/Info.plist"
mkdir -p "$c/Resources/assets/acoustic"
cp assets/acoustic/{bank.pcm,CC0.txt,sources.json} "$c/Resources/assets/acoustic/"
cp "$sdk/LICENSE.txt" "$c/Resources/Steinberg-MIT.txt"
cp LICENSE docs/NOTICE.txt "$c/Resources/"
build_arch(){
  local arch="$1" sys="$2" tree="$3"
  local lib="$tree/lib/Release"
  local rustlib="target/$sys-apple-darwin/plugin/libedo.a"
  if [ ! -f "$lib/libsdk.a" ] || [ "${SDK_RECONFIGURE:-0}" = 1 ]; then
    cmake -S "$sdk" -B "$tree" -G Ninja -DCMAKE_BUILD_TYPE=Release \
      -DCMAKE_CXX_COMPILER=/usr/bin/clang++ -DCMAKE_C_COMPILER=/usr/bin/clang \
      -DCMAKE_OSX_ARCHITECTURES="$arch" -DXCODE_VERSION="${XCODE_VERSION:-16}" \
      -DSMTG_ENABLE_VSTGUI_SUPPORT=OFF -DSMTG_ENABLE_VST3_HOSTING_EXAMPLES=ON \
      -DSMTG_ENABLE_VST3_PLUGIN_EXAMPLES=OFF -DSMTG_CREATE_PLUGIN_LINK=OFF
  fi
  if [ ! -f "$lib/libsdk_hosting.a" ] || [ ! -f "$lib/libsdk.a" ] || [ "${SDK_RECONFIGURE:-0}" = 1 ]; then
    cmake --build "$tree" --target sdk sdk_hosting -j3
  fi
  if [ "${TRACK_HOST_ONLY:-0}" != 1 ] && [ "${SKIP_RUST:-0}" != 1 ]; then
    cargo build --locked --lib --features plugin --profile plugin --target "$sys-apple-darwin"
  fi
  flags=("-ffile-prefix-map=$sdk=vst3sdk" "-ffile-prefix-map=$PWD=." -DRELEASE -std=c++17 -arch "$arch" -mmacosx-version-min=13.0 -O2 -fvisibility=hidden -I"$sdk")
  clang++ "${flags[@]}" -fobjc-arc -Wall -Wextra -Wno-unused-parameter -c plugin/TrackHost.mm -o "$root/tracks-$arch.o"
  clang++ "${flags[@]}" -fobjc-arc -Wall -Wextra -Wno-unused-parameter -c plugin/VSTInstrument.mm -o "$root/vsti-$arch.o"
  clang++ "${flags[@]}" -fobjc-arc -c "$sdk/public.sdk/source/vst/hosting/module_mac.mm" -o "$root/loader-$arch.o"
  if [ "${TRACK_HOST_ONLY:-0}" = 1 ]; then
    clang++ "${flags[@]}" -dynamiclib -Wl,-dead_strip -Wl,-install_name,@rpath/LadaTracks.dylib \
      "$root/tracks-$arch.o" "$root/vsti-$arch.o" "$root/loader-$arch.o" \
      "$sdk/public.sdk/source/common/memorystream.cpp" -L"$lib" -lsdk_hosting -lsdk -lsdk_common -lbase -lpluginterfaces \
      -framework Cocoa -framework AudioToolbox -framework AudioUnit -framework CoreAudioKit -framework Security \
      -o "$root/tracks-$arch"
    xcrun strip -S "$root/tracks-$arch"
    return
  fi
  clang++ "${flags[@]}" "-DLADA_VERSION=\"$version\"" -fobjc-arc -Wall -Wextra -Wno-unused-parameter -c plugin/Roll.mm -o "$root/host-$arch.o"
  clang++ "${flags[@]}" -bundle -Wl,-dead_strip -Wl,-exported_symbols_list,"$sdk/public.sdk/source/main/macexport.exp" \
    "$root/host-$arch.o" "$root/tracks-$arch.o" "$sdk/public.sdk/source/main/macmain.cpp" \
    "$sdk/public.sdk/source/vst/vstsinglecomponenteffect.cpp" \
    "$root/vsti-$arch.o" "$root/loader-$arch.o" "$sdk/public.sdk/source/common/memorystream.cpp" \
    -L"$lib" -lsdk -lsdk_hosting -lsdk_common -lbase -lpluginterfaces "$rustlib" \
    -framework Cocoa -framework WebKit -framework UniformTypeIdentifiers -framework CoreMIDI \
    -framework AudioToolbox -framework AudioUnit -framework CoreAudioKit -framework Security \
    -o "$root/roll-$arch"
  # Rust's prebuilt std archive may add absolute N_OSO debug paths via ld.
  # Remove these before assembling or signing the bundle. Keep VST3 exports.
  xcrun strip -S "$root/roll-$arch"
}
if [ "${NATIVE_ONLY:-0}" = 1 ]; then
  cpu=$(uname -m)
  sys=$cpu
  if [ "$cpu" = arm64 ]; then sys=aarch64; fi
  build_arch "$cpu" "$sys" target/sdk
  if [ "${TRACK_HOST_ONLY:-0}" = 1 ]; then
    cp "$root/tracks-$cpu" "$root/LadaTracks.dylib"
  else
    cp "$root/roll-$cpu" "$c/MacOS/Lada Roll"
  fi
else
  host=$(uname -m)
  for cpu in x86_64 arm64; do
    tree=target/sdk
    if [ "$cpu" != "$host" ]; then tree=target/sdk-$cpu; fi
    sys=$cpu
    if [ "$cpu" = arm64 ]; then sys=aarch64; fi
    build_arch "$cpu" "$sys" "$tree"
  done
  if [ "${TRACK_HOST_ONLY:-0}" = 1 ]; then
    lipo -create "$root/tracks-x86_64" "$root/tracks-arm64" -output "$root/LadaTracks.dylib"
  else
    lipo -create "$root/roll-x86_64" "$root/roll-arm64" -output "$c/MacOS/Lada Roll"
  fi
fi
if [ "${TRACK_HOST_ONLY:-0}" = 1 ]; then
  codesign --force --sign - --timestamp=none "$root/LadaTracks.dylib"
  codesign --verify --strict "$root/LadaTracks.dylib"
  exit 0
fi
# Use the host SDK tools only, including during cross builds.
tool="$PWD/target/sdk/bin/Release/moduleinfotool"
if [ ! -x "$tool" ]; then cmake --build target/sdk --target moduleinfotool -j3; fi
codesign --force --sign - --timestamp=none "$app"
"$tool" -create -version "$version" -path "$app" -output "$c/Resources/moduleinfo.json"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict "$app"
"$tool" -validate -path "$app"
file "$c/MacOS/Lada Roll"
