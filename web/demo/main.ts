// The page around the view. Without `tools/shell.py` behind it, it plays streams that it makes itself, and shows what is
// typed as a terminal line in a simple shell would.

import { TerminalView, loadEngine, type Theme } from '../view/src/index'
import * as streams from './streams'
import { water } from './water'

const LIGHT: Theme = {
  background: '#fbfaf7', foreground: '#22252a', cursor: '#2d5b8a', cursorAccent: '#fbfaf7', selectionBackground: '#cfe0f1',
  black: '#22252a', red: '#a8322a', green: '#4a6a1c', yellow: '#80600a', blue: '#2b5f9e', magenta: '#7a4488',
  cyan: '#1c6c6c', white: '#777b78', brightBlack: '#5b605e', brightRed: '#c0392b', brightGreen: '#55781f',
  brightYellow: '#8f6b0c', brightBlue: '#336fb8', brightMagenta: '#8c4f9b', brightCyan: '#207c7c', brightWhite: '#3a3d3b',
} // prettier-ignore

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T
const state = $<HTMLOutputElement>('state')
const query = new URLSearchParams(location.search)

// The published page has two builds of the engine: `yeoul.wasm` is Rattle's, see `.github/workflows/wasm.yml`.
declare const TWO_COMPILERS: boolean
const compiler = $<HTMLSelectElement>('compiler')
$('compilers').hidden = !TWO_COMPILERS
compiler.value = query.get('compiler') === 'rustc' ? 'rustc' : 'rattle'
compiler.onchange = () => {
  query.set('compiler', compiler.value)
  location.search = query.toString()
}
const file = TWO_COMPILERS && compiler.value === 'rustc' ? 'yeoul-rustc.wasm' : 'yeoul.wasm'
const module = await loadEngine(new URL(file, import.meta.url))
let socket: WebSocket | null = null
/** Everything that a program would have got. Tests read it. */
const sent: string[] = []
/** What went to the clipboard, and why. */
const copied: [string, string][] = []
let line = ''

/** Echoes, and starts a new line at Enter. */
function echo(text: string): void {
  if (query.has('silent')) return
  flowing = false
  for (const char of text) {
    if (char === '\r') {
      view.write(`\r\n${line ? `you wrote: ${line}\r\n` : ''}$ `)
      line = ''
    } else if (char === '\x7f') {
      const last = Array.from(line).at(-1)
      if (!last) continue
      line = line.slice(0, -last.length)
      view.write(last > '\u1100' ? '\b\b  \b\b' : '\b \b')
    } else if (char >= ' ') {
      line += char
      view.write(char)
    }
  }
}

const view = new TerminalView(
  module,
  {
    fontFamily: query.get('font') ?? 'Menlo, "DejaVu Sans Mono", Consolas, monospace',
    fontSize: Number(query.get('size') ?? 13),
    scrollback: Number(query.get('scrollback') ?? 10000),
  },
  {
    data(text) {
      sent.push(text)
      if (socket) socket.send(new TextEncoder().encode(text))
      else echo(text)
    },
    resize(cols, rows) {
      if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ cols, rows }))
      show()
    },
    copy(text, by) {
      copied.push([text, by])
      if (document.hasFocus()) void navigator.clipboard?.writeText(text).catch(() => {})
    },
    title: (title) => (document.title = title || 'yeoul'),
    hyperlink: (uri) => /^https?:/.test(uri) && window.open(uri, '_blank', 'noopener'),
  },
)
view.addLinks((text) =>
  Array.from(text.matchAll(/https?:\/\/[^\s"'<>]+/g), (match) => ({
    start: match.index,
    end: match.index + match[0].length,
    activate: () => window.open(match[0], '_blank', 'noopener'),
  })),
)
const show = () => (state.value = `${view.cols} × ${view.rows}`)

$('host').append(view.element)
new ResizeObserver(() => view.fit()).observe($('host'))
view.fit()
show()
view.focus()

for (const button of document.querySelectorAll<HTMLButtonElement>('[data-stream]')) {
  button.onclick = () => {
    flowing = false
    const name = button.dataset.stream
    if (name === 'sampler') view.write(`\r\n${streams.sampler()}`)
    if (name === 'log') view.write(streams.log(2000))
    if (name === 'korean') view.write(streams.korean(200))
    if (name === 'screens') play(streams.screens(200, view.cols, view.rows))
    view.focus()
  }
}
/** The stream at the top of the first screen, which flows until something else happens. */
let flowing = false
function flow(): void {
  const rows = Math.min(18, Math.floor(view.rows / 2.4)), cols = view.cols // prettier-ignore
  const frame = water(cols, rows)
  view.write(`${frame(0)}\r\n\r\n${streams.welcome()}$ `)
  if (query.has('still') || matchMedia('(prefers-reduced-motion: reduce)').matches) return
  flowing = true
  const start = performance.now()
  let last = 0
  const next = (now: number) => {
    // As a new size moves the rows, the picture then stays as it is.
    if (!flowing || view.cols !== cols) return
    if (now - last >= 30) {
      last = now
      view.write(`\x1b[?2026h\x1b7\x1b[H${frame((now - start) / 1000)}\x1b8\x1b[?2026l`)
    }
    requestAnimationFrame(next)
  }
  requestAnimationFrame(next)
}
function play(stream: string): void {
  const steps = stream.split(/(?=\x1b\[\?2026h)/)
  const next = () => {
    const step = steps.shift()
    if (step === undefined) return
    view.write(step)
    requestAnimationFrame(next)
  }
  next()
}
$<HTMLInputElement>('size').onchange = (event) => {
  view.setFont({ fontSize: Number((event.target as HTMLInputElement).value) })
  view.fit()
}
const cursor = () =>
  view.setCursor({
    cursorShape: $<HTMLSelectElement>('cursor').value as 'block',
    cursorBlink: $<HTMLInputElement>('blink').checked,
  })
$('cursor').onchange = cursor
$('blink').onchange = cursor
$('light').onchange = (event) => view.setTheme((event.target as HTMLInputElement).checked ? LIGHT : {})
$('reader').onchange = (event) => view.setScreenReader((event.target as HTMLInputElement).checked)

const token = query.get('pty')
if (token) {
  socket = new WebSocket(`ws://${location.host}/pty?token=${encodeURIComponent(token)}`)
  socket.binaryType = 'arraybuffer'
  socket.onopen = () => socket!.send(JSON.stringify({ cols: view.cols, rows: view.rows }))
  socket.onmessage = (event) => view.write(new Uint8Array(event.data as ArrayBuffer))
  socket.onclose = () => view.write('\r\n[the shell is gone]\r\n')
} else if (!query.has('silent')) {
  flow()
}

declare global {
  interface Window {
    demo: { view: TerminalView; sent: string[]; copied: typeof copied; streams: typeof streams; water: typeof water }
  }
}
window.demo = { view, sent, copied, streams, water }
