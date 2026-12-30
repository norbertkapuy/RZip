# Source from the repository root. rustc applies the last matching prefix.
export MACOSX_DEPLOYMENT_TARGET=12.0
if [[ -n "${RUSTFLAGS:-}${CARGO_ENCODED_RUSTFLAGS:-}" ]]; then
    echo "Use a clean Rust flags environment for release builds." >&2
    exit 1
fi
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/builder"
export CARGO_ENCODED_RUSTFLAGS+=$'\x1f'"--remap-path-prefix=$PWD=/rzip"
export CARGO_ENCODED_RUSTFLAGS+=$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
