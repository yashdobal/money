#!/usr/bin/env bash
# The engine for the Android app: rust/mobile built for phones (libmoney.so for each processor type) into the folder
# given, laid out as Android wants it (<folder>/arm64-v8a/libmoney.so, …). The Android build runs this (android/app/
# build.gradle.kts, buildEngine). Needs the Android NDK (ANDROID_NDK_HOME), cargo-ndk, and the Rust targets:
#   rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android && cargo install cargo-ndk
# MONEY_ABIS picks the processor types (default: phones, older phones, and the emulator).
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=${1:?the folder to put the libraries in}
for abi in ${MONEY_ABIS:-arm64-v8a armeabi-v7a x86_64}; do
  case $abi in
    arm64-v8a) t=aarch64-linux-android ;;
    armeabi-v7a) t=armv7-linux-androideabi ;;
    x86_64) t=x86_64-linux-android ;;
    *) echo "unknown processor type $abi" >&2; exit 1 ;;
  esac
  cargo ndk --platform 26 -t "$abi" build -p money-mobile --profile mobile
  mkdir -p "$OUT/$abi"
  cp "target/$t/mobile/libmoney.so" "$OUT/$abi/libmoney.so"
done
echo "engine built into $OUT: $(du -sh "$OUT" | cut -f1)"
