# A shell in a Tauri window

[Explained step by step](https://yeoul.midagedev.com/tauri-terminal.html).

```sh
web/tools/build-wasm.sh web/out/yeoul.wasm        # from the root of the repository
(cd web && npm ci && node tools/pack.mjs)
cd examples/tauri && npm install && npm start
```

`src-tauri/src/pty.rs` is the part to take: it sends the output in bytes, puts what comes within 4 ms into one message, and reads
nothing more while the page is 1 MiB behind. `page/main.ts` is all of the page.

On an Apple M4 Pro that was busy with other work, a program that wrote 99 MB of coloured lines was done after 0.9 s, with the
answer to a question behind them (one run, macOS 27). A question by itself was answered in 0.8 ms, at the median of 100. That is until
the terminal has the output, not until it is on the glass. Windows and Linux haven't been tried.
