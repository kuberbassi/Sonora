#!/usr/bin/env bash
set -euo pipefail

NDK_ROOT="${ANDROID_NDK_HOME:-${ANDROID_HOME:-}/ndk/27.2.12479018}"
NDK_BIN="$NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/bin"
if [ ! -d "$NDK_BIN" ]; then
  echo "Android NDK toolchain not found at $NDK_BIN" >&2
  exit 1
fi

build_abi() {
  local abi="$1"
  local triple="$2"
  local cc_prefix="$3"
  local env_triple="$4"
  local cc="$NDK_BIN/${cc_prefix}26-clang"
  local ar="$NDK_BIN/llvm-ar"
  local env_key="${triple//-/_}"

  echo "Building sonora-core ($abi -> $triple)..."
  export "CC_${env_key}=$cc"
  export "AR_${env_key}=$ar"
  export "CARGO_TARGET_${env_triple}_LINKER=$cc"
  export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"

  cargo build -p sonora-core --release --target "$triple"
  mkdir -p "core/src/main/jniLibs/$abi"
  cp "target/$triple/release/libsonora_core.so" "core/src/main/jniLibs/$abi/libsonora_core.so"
}

build_abi "arm64-v8a" "aarch64-linux-android" "aarch64-linux-android" "AARCH64_LINUX_ANDROID"
build_abi "armeabi-v7a" "armv7-linux-androideabi" "armv7a-linux-androideabi" "ARMV7_LINUX_ANDROIDEABI"
build_abi "x86_64" "x86_64-linux-android" "x86_64-linux-android" "X86_64_LINUX_ANDROID"
