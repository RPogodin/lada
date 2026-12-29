# Source from the repository root. Also works with a normal Rust installation.
if [ -x "$PWD/.toolchain/cargo/bin/cargo" ]; then
    export CARGO_HOME="$PWD/.toolchain/cargo"
    export RUSTUP_HOME="$PWD/.toolchain/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
export MACOSX_DEPLOYMENT_TARGET=13.0

# Keep build-machine paths out of Rust diagnostics in distributable bundles.
# Respect explicit flags, including flags containing spaces in a checkout path.
lada_release_paths() {
    if [ -z "${CARGO_ENCODED_RUSTFLAGS:-}" ] && [ -z "${RUSTFLAGS:-}" ]; then
        CARGO_ENCODED_RUSTFLAGS=$(printf '%s\037%s' \
            "--remap-path-prefix=$HOME=/builder" "--remap-path-prefix=$PWD=.")
        export CARGO_ENCODED_RUSTFLAGS
    fi
}
