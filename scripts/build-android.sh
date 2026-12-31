#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
export CARGO_TARGET_DIR="$root/target"

echo "Setting up the Rust environment..."
rustup target add \
    armv7-linux-androideabi \
    aarch64-linux-android \
    i686-linux-android \
    x86_64-linux-android

if ! command -v cbindgen >/dev/null 2>&1; then
    cargo install cbindgen
fi

if ! command -v cross >/dev/null 2>&1; then
    cargo install cross --git https://github.com/cross-rs/cross.git --rev 1d07d3f
fi

build_target() {
    rust_target=$1
    jni_abi=$2
    echo "Building $rust_target..."
    cross build --release --target "$rust_target" --lib \
        --no-default-features --features "ffi"

    library="$CARGO_TARGET_DIR/$rust_target/release/libanytls.so"
    if [ ! -s "$library" ]; then
        echo "Error: shared library was not produced for $rust_target" >&2
        exit 1
    fi

    mkdir -p "$root/dist/jniLibs/$jni_abi"
    cp "$library" "$root/dist/jniLibs/$jni_abi/libanytls.so"
}

rm -rf "$root/dist"
build_target armv7-linux-androideabi armeabi-v7a
build_target aarch64-linux-android arm64-v8a
build_target i686-linux-android x86
build_target x86_64-linux-android x86_64

echo "Generating the C header..."
mkdir -p "$root/dist/include"
cbindgen --quiet --config "$root/cbindgen.toml" \
    --crate anytls --output "$root/dist/include/anytls.h" "$root"

echo "Created Android JNI libraries under $root/dist"
