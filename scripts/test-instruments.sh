#!/bin/bash
# Integration checks through the public plug-in ABI in a disposable host.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/vst-env.sh
out="$PWD/target/synth-test"
mkdir -p "$out"
if [ ! -x "$out/host" ] || [ plugin/tests/synth.mm -nt "$out/host" ] || [ plugin/tests/synth-link.h -nt "$out/host" ] || [ plugin/tests/synth-starter.h -nt "$out/host" ] || [ plugin/tests/host-ui.h -nt "$out/host" ]; then
  clang++ -DRELEASE -std=c++17 -mmacosx-version-min=13.0 -O2 -fobjc-arc -I"$sdk" plugin/tests/synth.mm \
    "$sdk/public.sdk/source/common/memorystream.cpp" -Ltarget/sdk/lib/Release -lsdk_hosting -lsdk_common -lbase -lpluginterfaces \
    -framework Cocoa -framework WebKit -o "$out/host"
fi
exec "$out/host" "${INSTRUMENT_BUILD:-$PWD/target/instruments}" "$out" "${1:-headless}"
