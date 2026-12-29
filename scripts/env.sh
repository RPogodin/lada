# Source from the repository root. Also works with a normal Rust installation.
if [ -x "$PWD/.toolchain/cargo/bin/cargo" ]; then
    export CARGO_HOME="$PWD/.toolchain/cargo"
    export RUSTUP_HOME="$PWD/.toolchain/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
fi
export MACOSX_DEPLOYMENT_TARGET=13.0
