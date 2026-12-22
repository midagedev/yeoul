// The same work for this view and for xterm.js, in a page. `compare.mjs` drives it.
//
// Both have the same size, font and scrollback. xterm.js draws with elements, as it does without an add-on.

import { Terminal } from '@xterm/xterm'
import { Engine, TerminalView, loadEngine } from '../view/src/index'
import * as streams from '../demo/streams'

const COLS = 120
const ROWS = 40
const query = new URLSearchParams(location.search)
const font = { fontFamily: '"DejaVu Sans Mono", monospace', fontSize: 13 }
const host = document.getElementById('host')!

interface Side {
  /** `done` runs when the terminal has taken the data in. */
  write(data: Uint8Array, done: () => void): void
  scroll(rows: number): void
  focus(): void
  /** The next time that it draws. */
  drawn(): Promise<void>
  onData(listener: (data: string) => void): void
  /** Text of the last row that has any, to see that the work was done. */
  last(): string
  /** The same terminal without a page: takes the data in and draws nothing. Resolves with the milliseconds. */
  parse(pieces: Uint8Array[]): Promise<number>
  /** Milliseconds in the engine for what a frame needs of it. xterm.js has no such step. */
  frame(): number | null
  /** Bytes that the browser's count of its heap leaves out: the module's memory, and the pixels of the canvas. */
  uncounted(): { module: number; canvas: number }
}

async function ours(): Promise<Side> {
  const module = await loadEngine(new URL(query.get('wasm') ?? 'yeoul.wasm', import.meta.url))
  let painted: (() => void)[] = []
  let listener = (_: string) => {}
  // Without a choice it is as the view has it.
  const canvas = query.has('canvas') ? { canvasInMemory: query.get('canvas') === 'memory' } : {}
  const view = new TerminalView(module, { ...font, cols: COLS, rows: ROWS, scrollback: 10000, ...canvas }, {
    paint: () => painted.splice(0).forEach((done) => done()),
    data: (data) => listener(data),
  })
  host.append(view.element)
  return {
    write: (data, done) => (view.write(data), done()),
    scroll: (rows) => view.scrollBy(rows),
    focus: () => view.focus(),
    drawn: () => new Promise((done) => painted.push(done)),
    onData: (next) => (listener = next),
    last: () => (view.selectAll(), view.selectedText().trimEnd().split('\n').at(-1) ?? ''),
    async parse(pieces) {
      const engine = new Engine(module, COLS, ROWS, 10000)
      const start = performance.now()
      for (const piece of pieces) engine.feed(piece, () => {})
      return performance.now() - start
    },
    frame() {
      const engine = new Engine(module, COLS, ROWS, 10000)
      const steps = streams.screens(200, COLS, ROWS).split(/(?=\x1b\[\?2026h)/).map((step) => encoder.encode(step))
      let time = 0
      for (const step of steps) {
        engine.feed(step, () => {})
        const start = performance.now()
        engine.look(true)
        engine.info()
        for (let at = 0; at < ROWS; at++) engine.row(at)
        engine.drawn()
        time += performance.now() - start
      }
      return time / steps.length
    },
    uncounted: () => ({ module: view.engine.memory, canvas: view.screen.width * view.screen.height * 4 }),
  }
}

async function theirs(): Promise<Side> {
  const terminal = new Terminal({ ...font, cols: COLS, rows: ROWS, scrollback: 10000, allowProposedApi: true })
  terminal.open(host)
  let painted: (() => void)[] = []
  terminal.onRender(() => painted.splice(0).forEach((done) => done()))
  return {
    write: (data, done) => terminal.write(data, done),
    scroll: (rows) => terminal.scrollLines(rows),
    focus: () => terminal.focus(),
    drawn: () => new Promise((done) => painted.push(done)),
    onData: (next) => void terminal.onData(next),
    last() {
      const buffer = terminal.buffer.active
      for (let at = buffer.length - 1; at >= 0; at--) {
        const text = buffer.getLine(at)!.translateToString(true)
        if (text) return text
      }
      return ''
    },
    async parse(pieces) {
      // Never opened, so nothing is drawn.
      const terminal = new Terminal({ cols: COLS, rows: ROWS, scrollback: 10000 })
      const start = performance.now()
      await new Promise<void>((done) => {
        pieces.forEach((piece, at) => terminal.write(piece, at === pieces.length - 1 ? done : undefined))
      })
      const time = performance.now() - start
      terminal.dispose()
      return time
    },
    frame: () => null,
    uncounted: () => ({ module: 0, canvas: 0 }),
  }
}

const encoder = new TextEncoder()
const side = await (query.get('side') === 'xterm' ? theirs() : ours())

/** After the browser has presented the frame that is due. */
const presented = () =>
  new Promise<void>((done) =>
    requestAnimationFrame(() => {
      const channel = new MessageChannel()
      channel.port1.onmessage = () => done()
      channel.port2.postMessage(0)
    }),
  )

const STREAMS = {
  plain: () => streams.plain(60000),
  log: () => streams.log(40000),
  korean: () => streams.korean(30000),
  screens: () => streams.screens(600, COLS, ROWS),
}

/** Milliseconds from the first piece until all of it is on the page. Pieces come as from a socket: one task for each. */
async function throughput(name: keyof typeof STREAMS) {
  const data = encoder.encode(STREAMS[name]() + 'the end')
  const pieces: Uint8Array[] = []
  for (let at = 0; at < data.length; at += 32768) pieces.push(data.subarray(at, at + 32768))
  await presented()
  let taken = 0
  const channel = new MessageChannel()
  const start = performance.now()
  await new Promise<void>((done) => {
    let next = 0
    channel.port1.onmessage = () => {
      side.write(pieces[next++]!, () => ++taken === pieces.length && done())
      if (next < pieces.length) channel.port2.postMessage(0)
    }
    channel.port2.postMessage(0)
  })
  await presented()
  await presented()
  const time = performance.now() - start
  // An open channel would keep the data, and it would count as the terminal's memory.
  channel.port1.onmessage = null
  channel.port1.close()
  if (side.last() !== 'the end') throw new Error(`the last row is ${side.last()}`)
  return { bytes: data.length, time }
}

/** Parsing alone, in megabytes per second, after one round to warm up. */
async function parse(name: keyof typeof STREAMS) {
  const data = encoder.encode(STREAMS[name]())
  const pieces: Uint8Array[] = []
  for (let at = 0; at < data.length; at += 32768) pieces.push(data.subarray(at, at + 32768))
  await side.parse(pieces)
  return data.length / 1e3 / (await side.parse(pieces))
}

/**
 * Milliseconds of script to draw a frame in which every row changes: from the first callback of the frame to one that was
 * asked for after the terminal's. What the browser does with it later isn't in it.
 */
async function draw(frames: number) {
  const steps = streams.screens(frames, COLS, ROWS).split(/(?=\x1b\[\?2026h)/)
  const times: number[] = []
  // Asks again at the start of each frame, so it is always the first one of the next, however late the terminal asks.
  let start = 0
  let running = true
  const first = () => {
    start = performance.now()
    if (running) requestAnimationFrame(first)
  }
  requestAnimationFrame(first)
  for (const step of steps) {
    await new Promise<void>((done) => side.write(encoder.encode(step), done))
    times.push(await new Promise<number>((done) => requestAnimationFrame(() => done(performance.now() - start))))
  }
  running = false
  return times
}

/** Keys come from outside. The program echoes at once. Each time is from the key's event to the end of its frame. */
const delays: number[] = []
function echo() {
  let pressed = 0
  addEventListener('keydown', (event) => (pressed = event.timeStamp), { capture: true })
  side.onData((data) => {
    const start = pressed
    void side.drawn().then(() => {
      const channel = new MessageChannel()
      channel.port1.onmessage = () => delays.push(performance.now() - start)
      channel.port2.postMessage(0)
    })
    side.write(encoder.encode(data), () => {})
  })
  side.focus()
}

/** Frame times while the view moves by `rows` with each frame. */
async function scroll(rows: number, frames: number) {
  const times: number[] = []
  let last = performance.now()
  for (let at = 0; at < frames; at++) {
    side.scroll(rows)
    await presented()
    const now = performance.now()
    times.push(now - last)
    last = now
  }
  return times
}

async function fill(name: keyof typeof STREAMS) {
  await throughput(name)
}

const bench = { parse, draw, frame: side.frame, uncounted: side.uncounted, throughput, echo, delays, scroll, fill }
declare global {
  interface Window {
    bench: typeof bench
  }
}
window.bench = bench
