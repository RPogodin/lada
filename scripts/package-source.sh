#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/env.sh
mkdir -p dist target
base=$PWD
build=$(mktemp -d "$base/target/lada-source.XXXXXX")
mkdir -p "$build/Lada/.cargo"
cp -R Cargo.toml Cargo.lock build.rs .gitignore README.md CHANGELOG.md LICENSE src ui native tests scripts docs examples assets plugin "$build/Lada/"
sdk=${VST3_SDK:-"$PWD/.research/vst3sdk"}
if [ ! -f "$sdk/CMakeLists.txt" ]; then sdk="$PWD/vendor-vst3"; fi
if [ -f "$sdk/public.sdk/source/main/macmain.cpp" ]; then
    # Include the MIT SDK and host tools required by build-roll.sh, excluding
    # unrelated instrument examples, media, checkout metadata and VSTGUI.
    mkdir -p "$build/Lada/vendor-vst3"
    (cd "$sdk" && COPYFILE_DISABLE=1 tar -cf - --exclude=.git --exclude=.DS_Store \
      CMakeLists.txt LICENSE.txt README.md base cmake pluginterfaces public.sdk/LICENSE.txt \
      public.sdk/README.md public.sdk/source public.sdk/samples/vst-hosting public.sdk/samples/vst-utilities) \
      | (cd "$build/Lada/vendor-vst3" && tar -xf -)
fi
if [ -d vendor ] && [ -f .cargo/config.toml ]; then
    cp -R vendor "$build/Lada/"
    cp .cargo/config.toml "$build/Lada/.cargo/"
else
    (cd "$build/Lada" && cargo vendor --locked --offline --versioned-dirs vendor > "$build/config.toml")
    cp "$build/config.toml" "$build/Lada/.cargo/config.toml"
fi
(cd "$build/Lada" && cargo metadata --format-version 1 --offline --locked >/dev/null)
ditto -c -k --norsrc --keepParent "$build/Lada" "$build/Lada-source.zip"
mv "$build/Lada-source.zip" dist/Lada-source.zip
echo "Ready: $PWD/dist/Lada-source.zip"
