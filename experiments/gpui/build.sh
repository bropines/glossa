#!/usr/bin/env bash
# Build the standalone lab without changing the app workspace or Cargo cache.
set -euo pipefail
cd "$(dirname "$0")"
repo=$(realpath ../..)
wrapper="$repo/scripts/wsl-cargo.sh"
target=${CARGO_TARGET_DIR:-"$HOME/.cache/glossa-target"}
out="$repo/dist/gpui"
mkdir -p "$out"
case ${1:-linux} in
    linux)
        "$wrapper" build --manifest-path "$PWD/Cargo.toml" --locked --release
        cp "$target/release/glossa-gpui" "$out/"
        ;;
    windows)
        # GPUI compiles HLSL only on Windows hosts. Use the same entry
        # points via WSL interop, patching a private copy for this build.
        version=0.3.14
        "$wrapper" info "gpui-pre-windows@$version"
        registry=${CARGO_HOME:-"$HOME/.cargo"}/registry/src
        source=("$registry"/index.crates.io-*/gpui-pre-windows-"$version")
        stage=$(mktemp -d "$out/build.XXXXXXXX")
        trap 'rm -rf -- "$stage"' EXIT
        cp -r src Cargo.{toml,lock} build.rs lab.{manifest,rc} "$stage/"
        mkdir "$stage/windows"
        cp -r "${source[0]}/src" "${source[0]}/Cargo.toml" "$stage/windows/"
        x86_64-w64-mingw32-gcc -O2 shaders.c -o "$stage/windows/src/shaders.exe" -ld3dcompiler_47
        (cd "$stage/windows/src" && ./shaders.exe > ../shaders_bytes.rs)
        cat > "$stage/windows/build.rs" <<'RUST'
fn main() {
    println!("cargo:rerun-if-changed=shaders_bytes.rs");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::copy("shaders_bytes.rs", out.join("shaders_bytes.rs")).unwrap();
}
RUST
        # The local package has no registry checksum. Keep all other
        # resolution pinned to the checked-in lockfile.
        printf '\n[patch.crates-io]\ngpui-pre-windows = { path = "windows" }\n' >> "$stage/Cargo.toml"
        sed -i '/^name = "gpui-pre-windows"$/,/^$/ { /^source = /d; /^checksum = /d; }' "$stage/Cargo.lock"
        "$wrapper" build --manifest-path "$stage/Cargo.toml" --locked --release --target x86_64-pc-windows-gnu
        cp "$target/x86_64-pc-windows-gnu/release/glossa-gpui.exe" "$out/"
        ;;
    *) echo "Usage: bash experiments/gpui/build.sh [linux|windows]" >&2; exit 2 ;;
esac
