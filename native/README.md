# yeoul from C, and from what can call C

[`include/yeoul.h`](include/yeoul.h) is all of it, with comments. There are packages with a view for [Swift](../swift/README.md)
and [Flutter](../flutter/README.md).

```sh
cargo build --release    # target/release/libyeoul_native.{a,so,dylib}, or yeoul_native.dll
```

```c
yeoul_terminal *terminal = yeoul_new(80, 24, 10000);
yeoul_feed(terminal, bytes, length);

yeoul_text text;
yeoul_take_replies(terminal, &text);    /* Send it to the program: some wait for that. */

if (yeoul_look(terminal, 0)) {
    yeoul_row_t row;
    for (uint32_t at = 0; yeoul_row(terminal, at, &row); at++)
        if (row.changed) draw(at, &row);
    yeoul_drawn(terminal);
}
```

It also says what a key, a paste and the mouse send, so that a new view only has to draw and to pass on events.

`yeoul_pty_new` and its like start a shell on macOS and Linux.

- One terminal is for one thread at a time. What a function points to is valid until the next call with that terminal.
- This part has `unsafe` code, as C gives it pointers. The engine behind it has none.
- `tests/smoke.sh` runs a C program with the address and the undefined behaviour sanitizers of the C compiler.

The interface will still change; `yeoul_abi_version` tells of it.
