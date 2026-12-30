#!/bin/bash
# Normal run uses no network if the dependencies have already been built.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -x .tools/cargo/bin/cargo ]; then source scripts/env.sh; fi
if [ "${1:-}" = --full ]; then
    export JAVA_HOME="$(/usr/libexec/java_home)"
    export THREEZIP_7ZZ="${THREEZIP_7ZZ:-$PWD/.tools/rar/ref7z/7zz}"
    export THREEZIP_JUNRAR="${THREEZIP_JUNRAR:-$PWD/.tools/rar/fixtures}"
    if [ -z "${THREEZIP_CAB_CORPUS:-}" ]; then
        cab=( "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/ms-cabinet-0.1.5/tests/fixtures )
        export THREEZIP_CAB_CORPUS="${cab[0]}"
    fi
    for tool in 7zz zip bsdtar xar xz zstd gzip bzip2; do command -v "$tool"; done
    [ -x "$THREEZIP_7ZZ" ] && [ -d "$THREEZIP_CAB_CORPUS" ] && [ -d "$THREEZIP_JUNRAR" ] && [ -f .tools/zip/interop/zip4j-2.12.0.jar ] || {
       echo "Hiányos tesztkörnyezet. Lásd a README-t." >&2; exit 1;
    }
    python3 - <<'PY'
import os,hashlib,json,pathlib
for row in json.load(open("reports/rar/fixtures.json"))["archives"]:
    path = pathlib.Path(os.environ["THREEZIP_JUNRAR"])/row["file"]
    if hashlib.sha256(path.read_bytes()).hexdigest()!=row["sha256"]:
        raise SystemExit(f"Eltérő RAR minta: {path.name}")
PY
    set -- --include-ignored --test-threads=2
elif [ "$#" != 0 ]; then
    echo 'Használat: scripts/test.sh [--full]' >&2; exit 1
fi
rustc -Vv
cargo -V
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets --no-deps -- -D warnings
cargo test --release --workspace --locked -- "$@"
