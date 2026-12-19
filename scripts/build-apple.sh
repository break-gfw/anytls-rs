#!/bin/sh
set -eu

if [ "$(uname)" != "Darwin" ]; then
    echo "This script is for macOS only."
    exit 1
fi

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
export CARGO_TARGET_DIR="$root/target"

echo "Setting up the Rust environment..."
rustup target add \
    aarch64-apple-darwin \
    x86_64-apple-darwin \
    aarch64-apple-ios \
    aarch64-apple-ios-sim \
    x86_64-apple-ios

if ! command -v cbindgen >/dev/null 2>&1; then
    cargo install cbindgen
fi

echo "Building Apple static libraries..."

build_staticlib() {
    target=$1
    echo "Building target $target"
    cargo rustc --release --target "$target" --lib --no-default-features --features "ffi" -- --crate-type staticlib

    release_dir="$CARGO_TARGET_DIR/$target/release"
    library=$(find "$release_dir" -name "libanytls.a" -type f -print -quit)
    if [ -z "$library" ]; then
        echo "Error: static library was not produced for $target" >&2
        find "$release_dir" -maxdepth 2 -type f -name '*.a' -print >&2 || true
        exit 1
    fi

    mkdir -p "$release_dir"
    canonical_library="$release_dir/libanytls.a"
    if [ "$library" != "$canonical_library" ]; then
        cp "$library" "$canonical_library"
    fi
    test -s "$canonical_library"
}

build_staticlib aarch64-apple-darwin
build_staticlib x86_64-apple-darwin

export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-undefined,dynamic_lookup"

build_staticlib aarch64-apple-ios
build_staticlib aarch64-apple-ios-sim
build_staticlib x86_64-apple-ios


echo "Generating the C header..."
mkdir -p target/include
rm -rf target/include/*
cbindgen --quiet --config "$root/cbindgen.toml" --crate anytls --output "$root/target/include/anytls.h" "$root"
cat > "$root/target/include/module.modulemap" <<'EOF'
framework module anytls {
    umbrella header "anytls.h"
    export *
    module * { export * }
}
EOF

echo "Creating universal libraries..."
lipo -create \
    target/aarch64-apple-ios-sim/release/libanytls.a \
    target/x86_64-apple-ios/release/libanytls.a \
    -output target/libanytls-ios-sim.a

lipo -create \
    target/aarch64-apple-darwin/release/libanytls.a \
    target/x86_64-apple-darwin/release/libanytls.a \
    -output target/libanytls-macos.a

echo "Creating XCFramework..."
rm -rf "$root/anytls.xcframework"
xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/release/libanytls.a \
    -headers target/include \
    -library target/libanytls-ios-sim.a \
    -headers target/include \
    -library target/libanytls-macos.a \
    -headers target/include \
    -output "$root/anytls.xcframework"

echo "Created $root/anytls.xcframework"
