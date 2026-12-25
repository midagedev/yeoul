# yeoul

A terminal for a page or a web view: a [Rust engine](https://github.com/midagedev/yeoul) in WebAssembly, and a view that draws on a
canvas. It has keyboard and mouse, input methods, selection, links, pictures and text for screen readers. No dependencies.

![A stream, colours, underlines, Korean, Japanese and emoji in the web view](https://raw.githubusercontent.com/midagedev/yeoul/media/web.webp)

**Take it if**

- people type Korean in it, in Tauri, Wails or Safari. Apple's web views replace a syllable while it grows and tell of no composition.
  [See what other terminals lose](https://yeoul.midagedev.com/korean.html).
  This view was made for that, and tried with macOS's own Korean input method in such a web view.
- there are many terminals on one page. Each has a 2D canvas that the browser draws on the GPU, and no WebGL context, of which Chrome
  keeps only 16. See [the measurement](#many-terminals).
- a lot of output comes: the engine is Rust, and keeps [10,000 rows of typical text in 0.8 MiB](https://github.com/midagedev/yeoul#how-it-compares).

**Take xterm.js if** you need its addons, `serialize` for one, its `buffer` and `parser`, or something that many apps have run for years.
yeoul is new, its interface will still change, and few use it so far. Input methods on Windows haven't been
tried, and that of iOS only in the simulator.

```sh
npm install yeoul
```

```ts
import { createTerminal } from 'yeoul'

const terminal = await createTerminal(document.getElementById('terminal')!, { fontFamily: 'Menlo, monospace', fontSize: 13 })
terminal.onData((text) => sendToProgram(text))
terminal.onResize(({ cols, rows }) => resizeProgram(cols, rows))
terminal.write('hello\r\n')
terminal.focus()
```

The element needs a size. The terminal fills it and follows it, unless `autoFit` is false. The engine is inside the JavaScript, so
there is no file to serve and nothing to set up in a bundler.

## React

```tsx
import { Terminal } from 'yeoul/react'

<Terminal
  options={{ fontSize: 13, theme }}
  onData={(text) => sendToProgram(text)}
  onReady={(terminal) => {
    const link = terminal.connect(host)
    return () => link.dispose()
  }}
/>
```

It is as large as its parent. `ref` gives the terminal, or null until the engine is there. The theme, the font, the cursor and the
scrollback follow `options`; the rest of them is for when the terminal is made. React 18 or later.

## Svelte

```svelte
<script>
  import { terminal } from 'yeoul/svelte'
</script>

<div style="height: 100%" use:terminal={{ options: { fontSize }, onData, onReady }}></div>
```

An action, with the same properties, for Svelte 4 and 5. It has been tried with 5.

## Electron, Tauri, Wails

There the program runs on the other side, and its output comes in messages. `connect` joins the two:

```ts
const link = terminal.connect({
  write: (text) => pty.write(text),
  resize: (cols, rows) => pty.resize(cols, rows),
  acknowledge: (bytes) => pty.acknowledge(bytes),
})
pty.onOutput((bytes) => link.output(bytes))
```

- Send bytes, not strings: a message can end in the middle of a character, and the terminal puts it together.
- Put what comes within a few milliseconds into one message. Each one costs more than what is in it.
- Stop reading from the program when too much hasn't been acknowledged, such as 1 MiB, and go on when it was. Otherwise `yes` fills
  the memory with messages.

Whole examples do all three: [for Electron](https://github.com/midagedev/yeoul/tree/main/examples/electron), [for Tauri](https://github.com/midagedev/yeoul/tree/main/examples/tauri).
Step by step: [Electron](https://yeoul.midagedev.com/electron-terminal.html), [Tauri](https://yeoul.midagedev.com/tauri-terminal.html).

A content security policy has to allow WebAssembly: `script-src 'self' 'wasm-unsafe-eval'`.

## Many terminals

Every row of every terminal changes with each frame, all are in view, 100 by 30 cells each, in Chromium on an M4 Pro:

| Terminals | | Frames/s | Main thread | Memory | Lost |
|--:|---|--:|--:|--:|--:|
| 4 | yeoul | 120 | 22 % | 102 MB | 0 |
| | xterm.js 6.0 with WebGL | 120 | 24 % | 172 MB | 0 |
| | xterm.js 6.0 | 120 | 52 % | 117 MB | 0 |
| 16 | yeoul | 120 | 59 % | 143 MB | 0 |
| | xterm.js 6.0 with WebGL | 120 | 56 % | 263 MB | 0 |
| | xterm.js 6.0 | 54 | 95 % | 288 MB | 0 |
| 24 | yeoul | 119 | 85 % | 268 MB | 0 |
| | xterm.js 6.0 with WebGL | 120 | 74 % | 302 MB | **8** |
| | xterm.js 6.0 | 35 | 97 % | 314 MB | 0 |

![24 terminals each: all of yeoul's are drawn, 8 of xterm.js with WebGL are white](https://raw.githubusercontent.com/midagedev/yeoul/media/many.webp)

Medians of three runs, on a Mac that did other work too. Memory is of all the browser's processes, over that with an empty page. "Lost" terminals show a broken picture: xterm.js can go back to its
elements there if the app asks for it. Up to 16 terminals the WebGL renderer is as fast as this view.
[`bench/many.mjs`](https://github.com/midagedev/yeoul/blob/main/web/bench/many.mjs) measures it.

## From xterm.js

| xterm.js | yeoul |
|---|---|
| `new Terminal(options)`, `open(element)` | `await createTerminal(element, options)` |
| the fit addon | built in |
| the web links addon | `registerLinks` |
| the search addon | `find(text)`, which selects the next place |
| `options.theme = ...` | `setTheme(...)`, `setFont(...)` |
| `write`, `onData`, `onResize`, `onTitleChange`, `onBell`, `onSelectionChange`, `getSelection`, `paste`, `focus`, `reset`, `dispose` | the same |
| `buffer`, `parser`, markers, decorations and other addons | none |

What a program sends is never trusted: `onCopy` tells of text that it wants on the clipboard (OSC 52), and `onLink` of a click on
one of its hyperlinks. Nothing is done with either unless you do it.

`terminal.view` is the view under it, which can do more. `yeoul/view` has only that, for a page that brings the module by itself
from `yeoul/yeoul.wasm`.

The interface will still change. MIT.
