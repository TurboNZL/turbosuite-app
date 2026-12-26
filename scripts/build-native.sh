#!/bin/sh
# Builds the core for Android into the app: scripts/build-native.sh arm64-v8a x86_64   (needs ANDROID_NDK_HOME and the Rust targets)
set -e
cd "$(dirname "$0")/../native"
bin=$(ls -d "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin | head -1)
for abi in "${@:-arm64-v8a}"; do
  case $abi in arm64-v8a) t=aarch64-linux-android ;; x86_64) t=x86_64-linux-android ;; *) echo "unknown: $abi"; exit 1 ;; esac
  rustup target add "$t"
  up=$(echo "$t" | tr 'a-z-' 'A-Z_')
  # 16 KB pages: newer phones refuse a library without them
  env "CARGO_TARGET_${up}_LINKER=$bin/${t}29-clang" "CARGO_TARGET_${up}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384" cargo build --locked --release -p turbosuite-phone --target "$t"
  mkdir -p "../apps/android/app/src/main/jniLibs/$abi"
  cp "target/$t/release/libturbosuite.so" "../apps/android/app/src/main/jniLibs/$abi/"
done
