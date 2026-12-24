# yeoul

A terminal for a page or a web view: a [Rust engine](https://github.com/midagedev/yeoul) in WebAssembly, and a view that draws on a
canvas. It has keyboard and mouse, input methods, selection, links, pictures and text for screen readers. No dependencies.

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

[A whole example for Tauri](https://github.com/midagedev/yeoul/tree/main/examples/tauri) does all three.

A content security policy has to allow WebAssembly: `script-src 'self' 'wasm-unsafe-eval'`.

## From xterm.js

| xterm.js | yeoul |
|---|---|
| `new Terminal(options)`, `open(element)` | `await createTerminal(element, options)` |
| the fit addon | built in |
| the web links addon | `registerLinks` |
| `options.theme = ...` | `setTheme(...)`, `setFont(...)` |
| `write`, `onData`, `onResize`, `onTitleChange`, `onBell`, `onSelectionChange`, `getSelection`, `paste`, `focus`, `reset`, `dispose` | the same |
| `buffer`, `parser`, markers, decorations and other addons | none |

What a program sends is never trusted: `onCopy` tells of text that it wants on the clipboard (OSC 52), and `onLink` of a click on
one of its hyperlinks. Nothing is done with either unless you do it.

`terminal.view` is the view under it, which can do more. `yeoul/view` has only that, for a page that brings the module by itself
from `yeoul/yeoul.wasm`.

The interface will still change. MIT.
