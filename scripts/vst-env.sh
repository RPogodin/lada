# Shared by the roll, track host and MIDI instruments. Source from the project root.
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

lada_vst_sdk(){
  local arch="$1" tree="$2"
  local lib="$tree/lib/Release"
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
}
