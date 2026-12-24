# A shell in an Electron window

[Explained step by step](https://yeoul.midagedev.com/electron-terminal.html).

```sh
cd examples/electron && npm install && npm start
```

It uses `yeoul` from npm and has no bundler. `open` in `main.js` is the part to take: it sends the output of
[node-pty](https://github.com/microsoft/node-pty) in bytes, puts what comes within 4 ms into one message, and lets the program wait while the
page is 1 MiB behind. The page has neither Node nor more than the five calls of `preload.cjs`.

`pty.cjs` gives node-pty's helper the right to run, which 1.1.0 lacks on macOS: without it no shell starts.

On an Apple M4 Pro 53 MB of Korean and ASCII text came through whole (macOS 27, Electron 45). Windows and Linux haven't been tried.
