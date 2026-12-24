// What runs further down on the site: Bubble Tea, and many terminals at once.

import { TerminalView, type loadEngine } from '../view/src/index'
import { finger } from './finger'
import * as streams from './streams'

type Engine = Awaited<ReturnType<typeof loadEngine>>
const font = 'Menlo, "DejaVu Sans Mono", Consolas, monospace'
const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T
const whenNear = (host: HTMLElement, start: () => void) => {
  const watch = new IntersectionObserver(([entry]) => entry!.isIntersecting && (watch.disconnect(), start()), { rootMargin: '500px' })
  watch.observe(host)
}

/** Keys and clicks that show at once what a program does. */
const OPENING: Record<string, (cols: number, rows: number) => string[]> = {
  clickable: (cols, rows) =>
    [[0.12, 0.3], [0.52, 0.2], [0.3, 0.55], [0.66, 0.6]].map(([x, y]) => {
      // Not over what the program says in its second row: a window is 8 rows high, and opens around the click.
      const at = `${Math.floor(cols * x!)};${Math.max(7, Math.floor(rows * y!))}`
      return `\x1b[<0;${at}M\x1b[<0;${at}m`
    }), // prettier-ignore
  chat: () => ['안녕하세요', '\r', 'Type here, 한글도 됩니다', '\r'],
}

export function tea(module: Engine): void {
  const host = element('tea')
  const chosen = [...document.querySelectorAll<HTMLButtonElement>('[data-tea]')]
  let worker: Worker | null = null
  let name = ''
  whenNear(host, () => {
    const view = new TerminalView(
      module,
      { fontFamily: font, fontSize: 14, scrollback: 0, theme: { background: '#0b0d14' }, label: 'A program made with Bubble Tea', screenReader: true },
      { data: (text) => worker?.postMessage(text), resize: () => name && again() },
    )
    host.append(view.element)
    // One is for typing.
    const types = () => name === 'chat'
    finger(host, types)
    const size = () => {
      view.setFont({ fontSize: host.clientWidth < 600 ? 10 : 14 })
      view.fit()
    }
    let timer = 0
    // It learns of its size only when it starts.
    const again = () => {
      clearTimeout(timer)
      timer = window.setTimeout(() => start(name), 250)
    }
    const start = (which: string) => {
      worker?.terminate()
      name = which
      for (const button of chosen) button.setAttribute('aria-pressed', String(button.dataset.tea === which))
      view.reset()
      view.write('\x1b[2m  Loading a program of 1.8 MB\x1b[0m')
      const mine = (worker = new Worker(new URL('tea.worker.js', import.meta.url)))
      mine.onmessage = ({ data }: MessageEvent<Uint8Array | string>) => {
        if (mine !== worker) return
        if (data === 'started') {
          view.write('\x1b[2J\x1b[H')
          const steps = OPENING[which]?.(view.cols, view.rows) ?? []
          steps.forEach((step, at) => setTimeout(() => mine === worker && mine.postMessage(step), 500 + at * 260))
        } else if (data === 'ended') view.write('\x1b[0m\r\n  It has ended. Choose one again.')
        else if (typeof data === 'string') view.write(`\r\n  ${data}`)
        else view.write(data)
      }
      mine.postMessage({ url: new URL(`tea/${which}.wasm`, import.meta.url).href, cols: view.cols, rows: view.rows })
    }
    size()
    new ResizeObserver(size).observe(host)
    for (const button of chosen) button.onclick = () => (start(button.dataset.tea!), (types() || matchMedia('(hover: hover)').matches) && view.focus())
    start('clickable')
  })
}

export function wall(module: Engine, moves: () => boolean): void {
  const host = element('wall')
  whenNear(host, () => {
    const count = 24
    const all: { view: TerminalView; parts: string[]; at: number; every: number; due: number }[] = []
    let bytes = 0
    for (let i = 0; i < count; i++) {
      const box = document.createElement('div')
      host.append(box)
      const view = new TerminalView(module, { fontFamily: font, fontSize: 7, scrollback: 200, theme: { background: '#0b0c10' }, label: `Terminal ${i + 1}`, interactive: false }, {})
      box.append(view.element)
      view.fit()
      const kind = i % 4
      const text =
        kind === 0 ? streams.log(700, i + 1) : kind === 1 ? streams.screens(120, view.cols, view.rows, i + 1) : kind === 2 ? streams.korean(500, i + 1) : `${streams.sampler()}${streams.log(400, i + 9)}`
      const parts = kind === 1 ? text.split(/(?=\x1b\[\?2026h)/) : text.match(/(?:.*\r\n){1,2}/g)!
      all.push({ view, parts, at: 0, every: kind === 1 ? 70 : 30 + (i % 5) * 16, due: 0 })
      for (let row = 0; row < 14; row++) step(all[i]!)
    }
    function step(one: (typeof all)[number]): void {
      const part = one.parts[one.at++ % one.parts.length]!
      bytes += part.length
      one.view.write(part)
    }
    const says = element('rate')
    let seen = false, frames = 0, since = performance.now() // prettier-ignore
    new IntersectionObserver(([entry]) => {
      seen = entry!.isIntersecting
      frames = 0
      since = performance.now()
    }).observe(host)
    const next = (now: number) => {
      requestAnimationFrame(next)
      if (!seen || !moves()) return
      frames++
      for (const one of all) if (now >= one.due) (one.due = now + one.every), step(one)
      if (now - since > 1000) {
        says.textContent = `${Math.round((frames * 1000) / (now - since))}`
        frames = 0
        since = now
      }
    }
    requestAnimationFrame(next)
  })
}

/** The comparison is a page of its own, whose script also has xterm.js. */
export function korean(): void {
  whenNear(element('xterm'), () => {
    const style = document.createElement('link')
    style.rel = 'stylesheet'
    style.href = 'xterm.css'
    document.head.append(style)
    void import(/* a file beside this one */ new URL('korean.js', import.meta.url).href)
  })
}
