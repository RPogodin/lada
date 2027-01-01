#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
sdk=${VST3_SDK:-.research/vst3sdk}
if [ ! -f "$sdk/CMakeLists.txt" ]; then sdk=vendor-vst3; fi
mkdir -p target/roll-test
if [ ! -x target/roll-test/host ] || [ plugin/tests/host.mm -nt target/roll-test/host ] || [ plugin/tests/host-ui.h -nt target/roll-test/host ]; then
  clang++ -DRELEASE -std=c++17 -mmacosx-version-min=13.0 -O2 -fobjc-arc -I"$sdk" plugin/tests/host.mm \
    "$sdk/public.sdk/source/common/memorystream.cpp" -Ltarget/sdk/lib/Release -lsdk_hosting -lsdk_common -lbase -lpluginterfaces \
    -framework Cocoa -framework WebKit -o target/roll-test/host
fi
exec target/roll-test/host "${ROLL_BUNDLE:-$PWD/target/roll/Lada Roll.vst3}" "$PWD/target/roll-test" "${1:-headless}"
