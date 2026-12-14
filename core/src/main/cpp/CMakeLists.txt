cmake_minimum_required(VERSION 3.22.1)
project(sonora_audio CXX)

# Bit-perfect outputs that Android's own audio path can't give: an exclusive
# AAudio stream to the phone's DAC, and a USB Audio Class driver of the app's own.
add_library(sonora_audio SHARED aaudio_out.cpp usb_iso.cpp)
target_compile_features(sonora_audio PRIVATE cxx_std_17)
target_compile_options(sonora_audio PRIVATE -Wall -Wextra -O2 -fvisibility=hidden)
target_link_libraries(sonora_audio aaudio log dl)
# 16 KB pages (Android 15 devices): the library must load on them too.
target_link_options(sonora_audio PRIVATE "-Wl,-z,max-page-size=16384")

# JNI shim loading the shared Rust sonora_core engine dynamically at runtime.
add_library(sonora_core_jni SHARED sonora_core_jni.cpp)
target_compile_features(sonora_core_jni PRIVATE cxx_std_17)
target_compile_options(sonora_core_jni PRIVATE -Wall -Wextra -O2 -fvisibility=hidden)
target_link_libraries(sonora_core_jni log dl)
target_link_options(sonora_core_jni PRIVATE "-Wl,-z,max-page-size=16384")
