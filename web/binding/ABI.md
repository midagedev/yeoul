# The interface of the module

`web/view/src/engine.ts` is the only caller. It works with any module that has these exports and needs no more than the one
import below, whichever compiler made it. `node web/tools/check-abi.mjs FILE.wasm` compares a file with this list.

- All arguments and results are `i32`. The caller reads addresses as unsigned.
- `h` is the terminal: what `yeoul_new` gave. A page makes one instance of the module for each terminal.
- Text and lists are in the module's memory, little-endian. An address is good until the next call of any function.
- Memory isn't shared. There are no threads, and nothing needs a page that is isolated from others.
- There is no start function to call. If the module needs one, it has to be its own `start` section.

## Exports

| Name | Arguments | Result |
|---|---|---|
| `memory` | | the memory |
| `yeoul_new` | cols, rows, scrollback | `h` |
| `yeoul_free` | h | |
| `yeoul_input` | h | address of 65536 bytes that the caller writes |
| `yeoul_feed` | h, length | |
| `yeoul_set_name` | h, length | |
| `yeoul_set_colors` | h | |
| `yeoul_set_scrollback` | h, rows | |
| `yeoul_set_pictures` | h, bytes, width, height | |
| `yeoul_resize` | h, cols, rows | |
| `yeoul_reset` | h | |
| `yeoul_scroll_to` | h, offset | |
| `yeoul_look` | h, insist | 1 if there is a new frame |
| `yeoul_drawn` | h | |
| `yeoul_info` | h | address of 16 numbers |
| `yeoul_first_row` | h, high | the low or the high 32 bits |
| `yeoul_palette` | h | address of 259 numbers |
| `yeoul_row` | h, row | address of 8 numbers, or 0 |
| `yeoul_read` | h, line | the same |
| `yeoul_pictures` | h, rows above, rows below | address of a count and 19 numbers for each |
| `yeoul_copy` | h, line, col, line, col, block | length |
| `yeoul_link` | h, line, col | length |
| `yeoul_word` | h, line, col | address of 4 numbers, or 0 |
| `yeoul_line` | h, line | the same |
| `yeoul_find` | h, length, flags, line, col, line, col | the same |
| `yeoul_take_title` | h | length, or -1 |
| `yeoul_take_copy` | h | length, 0 if there is nothing |
| `yeoul_take_replies` | h | length |
| `yeoul_text` | h | address of the text of the last call that gave a length |

What the numbers mean is in `src/abi.rs` and `src/host.rs`.

## Imports

Optional: `yeoul.panic(address, length)`, with the message as UTF-8. It doesn't return. The build with `rustc` doesn't import
it and stops with `unreachable`. After either the view takes a new instance.

## For another compiler

`src/host.rs` has all the work, in safe Rust like that of the engine. `src/abi.rs` has what is particular to a module: the
attributes `#[unsafe(no_mangle)]` and `extern "C"`, and two `unsafe` blocks for the pointer. Both files have no dependency but
the engine.
