// Several terminals in one page, all of which get output, for `many.mjs`: this view, and xterm.js with and without WebGL.
import { Terminal } from '@xterm/xterm'
import { WebglAddon } from '@xterm/addon-webgl'
import { TerminalView, loadEngine } from '../view/src/index'
import * as streams from '../demo/streams'

const query = new URLSearchParams(location.search)
const side = query.get('side')!
const count = Number(query.get('count'))
const [COLS, ROWS] = [100, 30]
const options = { cols: COLS, rows: ROWS, scrollback: 5000, fontFamily: 'Menlo, monospace', fontSize: 12 }
const encoder = new TextEncoder()

// xterm.js tells of it only after some seconds, as the context could come back.
let lost = 0
addEventListener('webglcontextlost', () => lost++, { capture: true })
const module = side === 'ours' ? await loadEngine(new URL('yeoul.wasm', import.meta.url)) : null
const terminals = Array.from({ length: count }, () => {
  const host = document.createElement('div')
  host.style.cssText = 'position:relative;overflow:hidden'
  document.body.append(host)
  if (module) {
    const view = new TerminalView(module, options, {})
    host.append(view.element)
    return { write: (data: Uint8Array) => view.write(data), text: () => {
      view.selectAll()
      const text = view.selectedText()
      view.clearSelection()
      return text
    } }
  }
  const terminal = new Terminal(options)
  terminal.open(host)
  if (side === 'webgl') {
    terminal.loadAddon(new WebglAddon())
  }
  return { write: (data: Uint8Array) => terminal.write(data), text: () => {
    terminal.selectAll()
    const text = terminal.getSelection()
    terminal.clearSelection()
    return text
  } }
})

/** Every row of every terminal changes with each frame. Gives the times between frames, and those of the script in them. */
async function run(frames: number) {
  const steps = streams.screens(frames, COLS, ROWS).split(/(?=\x1b\[\?2026h)/).slice(0, -1).map((step) => encoder.encode(step))
  const between: number[] = []
  let last = 0
  for (const step of steps) {
    for (const terminal of terminals) terminal.write(step)
    const now = await new Promise<number>((done) => requestAnimationFrame(done))
    if (last) between.push(now - last)
    last = now
  }
  // What xterm.js was given is there only a little later.
  await new Promise((done) => setTimeout(done, 200))
  const [first, ...rest] = terminals.map((terminal) => terminal.text().trim())
  return { between, lost, same: first!.length > 1000 && rest.every((text) => text === first) }
}
Object.assign(window, { run })
