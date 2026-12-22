# The same source under rustc and Rattle

The library and `examples/screen.rs` compile unchanged with a stable `rustc` and with
[Rattle](https://github.com/anthropics/rattle). Rattle reads a `.rs` file in its Rust dialect, where overflow and a bad
index panic, as in a debug build of `rustc`.

```text
RATTLE_HOME=/opt/rattle bash tools/rattle-build.sh screen.rattle
RATTLE_HOME=/opt/rattle bash tools/rattle-build.sh screen.rattle-O3 -O3
```

The build is made with `--unproved`: no theorem covers it yet. It targets x86-64-v3 Linux.

## Comparing the two builds

```text
cargo run --release -p differential --bin inputs inputs 300
cargo build --release --example screen
bash tools/screen-states.sh inputs target/release/examples/screen > rustc.txt
bash tools/screen-states.sh inputs ./screen.rattle > rattle.txt
cmp rustc.txt rattle.txt
```

Each input runs at one size and with resizes, once as text and once with `--state`, which prints every event, every cell
with its hyperlink, both cursors of each screen, modes, margins, tab stops, the title, the cursor's style and scrollback. The result was the same, byte for byte, with Rattle at commit
`3237c1496bb7566637d2bacf51c67d8c984d4e56`, for its default build and for `-O3`.

That comparison matters because of how the dialect finds methods. A call takes the first method that fits by Rattle's
library, which can be another one than `rustc` takes, and no warning says so.

## What this means for the code

Rattle refused nothing that the library uses. These rules come from its description of the dialect
(`rattle/tests/dialect/README.md`) and keep it that way:

- **No dependencies.** Rattle's build takes crates one by one, not a `Cargo.toml`, so each dependency would have to
  compile in the dialect too.
- **No extension traits on library types.** A method that Rattle's library adds comes before one of our traits.
- **No order that depends on a `HashMap`.** Its seed is fixed there and random in `std`, so output would differ.
- **No `impl` for `str`, `[T]` or a `dyn` type, and no generic `?Sized` parameters.** They have no size and aren't types
  there; impls for them only partly work. The parser's one generic trait is only implemented for a struct.
- **No reliance on wrapping.** A release build of `rustc` wraps on overflow and Rattle aborts, so numbers in the input
  saturate at 65535, and sums of them are made as `usize`.
- **No `assert!` or `panic!` in the library.** Rattle keeps debug assertions, and their message goes to standard error, which
  in the browser's module becomes an import that the page doesn't have. `check-abi.mjs` fails on it.
- **Edition 2024**, which is the dialect's default.
- **Lints and tests are for `cargo` only.** Rattle ignores `allow` and the like. The test suites weren't built with it.

## WebAssembly

Rattle itself makes no WebAssembly. [rattle-wasm](https://github.com/mikamika06/rattle-wasm) is an unofficial backend by
someone else that reads the compiler's MIR. Nothing proves its output, nor what `wasm-opt` makes of it: the comparison
below is all there is. With its v0.1.0:

```text
export RATTLE_HOME=/opt/rattle RATTLE_WASM=rattle-wasm-v0.1.0-x86_64-linux
bash tools/wasm-build.sh screen.wasm
bash tools/wasm-optimise.sh screen.wasm screen.opt.wasm
bash tools/screen-states.sh inputs bash tools/wasm-screen.sh screen.opt.wasm > wasm.txt
cmp rustc.txt wasm.txt
```

The first script needs x86-64 Linux, the second one Binaryen's `wasm-opt` (132 here), the third one Node (24 here). For
300 inputs both modules gave the same bytes as `rustc`.

They are a lot slower than a native build, by about 8 to 10 times after `wasm-opt`. The backend compiles MIR as it is, as
Rattle's own `--baseline` does, without the passes that a native build has:

- Each `next` of an iterator, closure and comparison through a trait is a call, and iterators live in memory. `wasm-opt`
  inlines many of the calls.
- Each checked index first writes where it is in the source, 16 bytes, to the stack in memory, in case it panics.
  `wasm-opt` leaves these writes, a third of the time of a small loop over bytes.

So the loops that see every byte are plain ones over slices, with patterns in place of `contains` and closures. A native
build is slightly faster for it.
