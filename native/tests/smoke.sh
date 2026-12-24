#!/bin/bash
# The C interface as a C program sees it, with the sanitizers of the C compiler.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --release --locked --lib
mkdir -p out
[ "$(uname)" = Darwin ] || more="-lpthread -ldl -lm"
# shellcheck disable=SC2086
cc -std=c11 -Wall -Wextra -Werror -g -fsanitize=address,undefined -Iinclude tests/smoke.c target/release/libyeoul_native.a ${more:-} -o out/smoke
out/smoke
