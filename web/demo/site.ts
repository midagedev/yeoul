// The first page of the site. Its stream is a program in a terminal: it draws with characters, and learns of the mouse as any program does.

import { TerminalView, loadEngine } from '../view/src/index'
import { water, type Touch } from './water'

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T
const still = matchMedia('(prefers-reduced-motion: reduce)').matches
const host = $('stream')

const module = await loadEngine(new URL('yeoul.wasm', import.meta.url))
let touches: Touch[] = []
let seconds = 0
const view = new TerminalView(
  module,
  { fontFamily: 'Menlo, "DejaVu Sans Mono", Consolas, monospace', fontSize: 11, scrollback: 0, theme: { background: '#091118' }, label: 'A stream drawn in a terminal' },
  {
    data(text) {
      // What a program gets for the mouse: ESC [ < button ; column ; row M.
      for (const [, button, col, row] of text.matchAll(/\x1b\[<(\d+);(\d+);(\d+)M/g)) {
        const last = touches.at(-1)
        const here = { col: Number(col), row: Number(row), at: seconds }
        if (Number(button) >= 32 && last && Math.hypot(last.col - here.col, (last.row - here.row) * 2) < 9) continue
        touches = [...touches.slice(-7), here]
        report.textContent = `ESC [ < ${button} ; ${col} ; ${row} M`
      }
    },
  },
)
const report = $('report')
host.append(view.element)
// The wheel is the page's.
host.addEventListener('wheel', (event) => event.stopPropagation(), { capture: true })

let frame = water(2, 1)
function fit(): void {
  // About as many columns on a phone as fit the name, and pixels large enough to see on a wide screen.
  view.setFont({ fontSize: Math.max(6, Math.min(15, host.clientWidth / 88)) })
  view.fit()
  frame = water(view.cols, view.rows)
  view.write(`\x1b[?25l\x1b[?7l\x1b[?1003h\x1b[?1006h\x1b[2J`)
  draw()
}
function draw(): void {
  touches = touches.filter((touch) => seconds - touch.at < 2.5)
  view.write(`\x1b[?2026h\x1b[H${frame(seconds, touches)}\x1b[?2026l`)
}
new ResizeObserver(fit).observe(host)
fit()

let seen = true
new IntersectionObserver(([entry]) => (seen = entry!.isIntersecting)).observe(host)
let before = performance.now(), drawn = 0 // prettier-ignore
function next(now: number): void {
  requestAnimationFrame(next)
  const passed = Math.min(0.1, (now - before) / 1000)
  before = now
  if (!seen || document.hidden) return
  seconds += passed
  if (now - drawn < 30) return
  drawn = now
  draw()
}
if (!still) requestAnimationFrame(next)

// The platforms.
const tabs = [...document.querySelectorAll<HTMLButtonElement>('[role=tab]')]
function choose(tab: HTMLButtonElement, focus = false): void {
  for (const one of tabs) {
    const on = one === tab
    one.setAttribute('aria-selected', String(on))
    one.tabIndex = on ? 0 : -1
    $(one.getAttribute('aria-controls')!).hidden = !on
  }
  if (focus) tab.focus()
}
for (const [at, tab] of tabs.entries()) {
  tab.onclick = () => choose(tab)
  tab.onkeydown = (event) => {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0
    if (step) choose(tabs[(at + step + tabs.length) % tabs.length]!, true)
  }
}
for (const button of document.querySelectorAll<HTMLButtonElement>('[data-copy]')) {
  button.onclick = async () => {
    await navigator.clipboard.writeText($(button.dataset.copy!).textContent!.trim())
    button.textContent = 'Copied'
    setTimeout(() => (button.textContent = 'Copy'), 1500)
  }
}
