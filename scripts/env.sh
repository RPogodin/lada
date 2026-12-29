# Source from the repository root. Also works with a normal Rust installation.
if [ -x "$PWD/.toolchain/cargo/bin/cargo" ]; then
    export CARGO_HOME="$PWD/.toolchain/cargo"
    export RUSTUP_HOME="$PWD/.toolchain/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
export MACOSX_DEPLOYMENT_TARGET=13.0

# Read the package version without re-resolving dependencies. The same value
# appears in the CLI, macOS bundles, plug-in factory and VST3 module metadata.
lada_version() {
    cargo metadata --format-version 1 --offline --locked --no-deps | python3 -I -c '
import json, re, sys
version = next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "edo")
if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
    raise SystemExit("Expected a numeric major.minor.patch for macOS")
print(version)'
}

# Keep build-machine paths out of Rust diagnostics in distributable bundles.
# Respect explicit flags, including flags containing spaces in a checkout path.
lada_release_paths() {
    if [ -z "${CARGO_ENCODED_RUSTFLAGS:-}" ] && [ -z "${RUSTFLAGS:-}" ]; then
        CARGO_ENCODED_RUSTFLAGS=$(printf '%s\037%s' \
            "--remap-path-prefix=$HOME=/builder" "--remap-path-prefix=$PWD=.")
        export CARGO_ENCODED_RUSTFLAGS
    fi
}
