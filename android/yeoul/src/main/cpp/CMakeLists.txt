cmake_minimum_required(VERSION 3.22)
project(yeoul C)

set(targets_arm64-v8a aarch64-linux-android)
set(targets_armeabi-v7a armv7-linux-androideabi)
set(targets_x86_64 x86_64-linux-android)
set(native ${CMAKE_CURRENT_SOURCE_DIR}/../../../../../native)

add_library(yeoul SHARED jni.c)
target_include_directories(yeoul PRIVATE ${native}/include)
target_compile_options(yeoul PRIVATE -Wall -Wextra -Werror -Wno-unused-parameter)
target_link_libraries(yeoul PRIVATE ${native}/target/${targets_${ANDROID_ABI}}/release/libyeoul_native.a)
# Only the functions for Kotlin are seen from outside.
target_link_options(yeoul PRIVATE -Wl,--exclude-libs,ALL -Wl,--gc-sections -Wl,-z,max-page-size=16384)
