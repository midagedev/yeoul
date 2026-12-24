# The same source under rustc and Rattle

The library and `examples/screen.rs` compile unchanged with a stable `rustc` and with
[Rattle](https://github.com/anthropics/rattle). Rattle reads a `.rs` file in its Rust dialect, where overflow and a bad
index panic, as in a debug build of `rustc`.

```text
RATTLE_HOME=/opt/rattle bash tools/rattle-build.sh screen.rattle
RATTLE_HOME=/opt/rattle bash tools/rattle-build.sh screen.rattle-O3 -O3
```

`RATTLE_HOME` is the unpacked archive of [this release](https://github.com/midagedev/rattle-wasm-llvm/releases/tag/rattle-3237c1496),
which CI uses too.

The build is made with `--unproved`: it checks no proof. What is proved about parts of the source, and under which
assumptions, is in [proofs.md](proofs.md). It targets x86-64-v3 Linux.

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

## What is fast in both

Rattle's build for Apple silicon keeps checks and branches that `rustc` removes, and makes no SIMD. These forms, in the loops
that every byte goes through, brought it nearer and cost `rustc` nothing:

- **A loop walks the rest of a slice** (`while let [a, more @ ..] = rest`) and has no index, so there is no bound to check.
- **`matches!` and not `==`** for an enum without fields. The derived `==` loads the constant from memory.
- **A product of constants has a name of its own** (`const SPACES`). In an expression its overflow check stays.
- **The frequent case comes before the `match`**, which becomes one compare after another.
- **A field that is changed in a loop is held in a local**, and `self.grid_mut()` and the like are called once.
- **Text goes to the end of a `Vec` with `utf8::append`.** Rattle's copy takes what is left over from 8 bytes one by one.
- **Scrolling moves no row.** The screen is a ring with a number for its top row. A `VecDeque` that is full does the same with
  `rotate_left(1)`, but Rattle's copies a row onto itself. A part of the screen, such as all but a status line, scrolls with
  `remove` and `insert`, which move the fewer rows; `rotate_left` on a slice took twice as long there, and `swap` too.
- **A line that would leave the screen in the same call of `feed` never gets there.** If as many whole lines of ASCII follow as the
  screen has rows, it goes to the scrollback at once (`pass_lines`). That takes a call with more than a screen of full lines,
  such as 5 KB for 120 by 40. With anything but ASCII, looking ahead took longer than it saved.
- **A few bytes come one by one, and nothing isn't copied.** A call that copies takes Rattle about 100 instructions, even for none.
- **A small function that runs for each word is `#[inline(always)]`.** Rattle goes by the size and not by `#[inline]`, and a
  call that it leaves costs about 25 instructions.
- **What nearly all input does is a call of its own**, such as SGR 0 and CR LF, found by its bytes before anything is parsed.
- **An index into an array and its end are one check**, with `get_mut` and an `else` that leaves.
- **Cells are filled four at a time** with `as_chunks_mut`. `fill` does it one by one. Text goes over text eight cells at a time, with
  patterns on both slices, as their contracts say what is in the cells after it.
- **What is rare has a function of its own** (`close_block`, `push_spread`), so that the frequent way has a small frame.

Measure before using one of them somewhere else: a digit test by `wrapping_sub` and two characters at a time gave nothing, or
made `rustc`'s build slower.

## WebAssembly

Rattle itself makes no WebAssembly. The browser's module goes from the compiler's MIR to LLVM IR for wasm64, through LLVM's
`-O3`, and then through Binaryen, which makes it a 32-bit module. The tool that does this is ours, unofficial, and in
[a repository of its own](https://github.com/midagedev/rattle-wasm-llvm). Its lowering began in someone's port of Rattle to macOS.
`web/tools/build-rattle.sh` runs it, and `.github/workflows/wasm.yml` shows all that it needs.

Nothing proves the output. The workflow compares the module with `rustc`'s on every push: the whole state after each of 300 random
inputs and the benchmark's, and 3,000 random programs of calls. They have not differed.

Next to `rustc`'s module, in Node 24 on an Apple M4 Pro, it takes 1.22 times as long (the geometric mean of nine inputs), and is
376 KB instead of 179, or 120 KB instead of 64 with gzip.

rattle-wasm is another unofficial backend, by mikamika06, and needs no LLVM. Its repository is gone, and
[a copy](https://github.com/midagedev/rattle-wasm) is left. `tools/wasm-build.sh` uses it for a module that shows the screen, and with its v0.1.0 300 inputs gave the same bytes as `rustc`.
It compiles MIR as it is, without the passes that a native build has, so that module was 8 to 10 times slower than a native
build. That is where the plain loops over slices in the parser come from: a native build is slightly faster for them too.
