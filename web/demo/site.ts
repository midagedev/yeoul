// The first page of the site. Its stream is a program in a terminal: it draws with characters, and learns of the mouse as any program does.

import { TerminalView, loadEngine } from '../view/src/index'
import { matcher, printer } from './glyphs'
import { peaks, type Touch } from './peaks'
import { stage } from './stage'
import { finger } from './finger'
import { korean, tea, wall } from './live'

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T
/** Until the button is pressed. */
let moves = true
/** For who wants less motion the camera stays calm. */
const fly = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 1
const host = $('stream')

const font = 'Menlo, "DejaVu Sans Mono", Consolas, monospace'
const module = await loadEngine(new URL('yeoul.wasm', import.meta.url))
const report = $('report')
let shows = stage(fly, () => {
  shows = null
  for (const button of chosen) button.hidden = true
  fit()
})
const names = Object.keys(shows?.worlds ?? {})
let scene = names[0] ?? ''
let since = 0
/** The scene that comes, and when it was asked for. */
let coming: { name: string; at: number } | null = null
/** Without WebGL: the same peaks as a flat picture. */
let flat = peaks(2, 1)
let touches: Touch[] = []
let seconds = 6
let grabbed: { col: number; row: number; turn: number; tilt: number } | null = null
let idle = 0
const view = new TerminalView(
  module,
  { fontFamily: font, fontSize: 10, scrollback: 0, theme: { background: '#08090c' }, label: 'A small world of mountains and water, drawn with characters in a terminal' },
  {
    data(text) {
      // What a program gets for the mouse: ESC [ < button ; column ; row, and M, or m for a button that is let go.
      for (const [, button, col, row, end] of text.matchAll(/\x1b\[<(\d+);(\d+);(\d+)([Mm])/g)) {
        report.textContent = `ESC [ < ${button} ; ${col} ; ${row} ${end}`
        const here = { col: Number(col), row: Number(row) }
        if (!shows) {
          const last = touches.at(-1)
          if (!last || seconds - last.at > 0.15) touches = [...touches.slice(-7), { ...here, at: seconds }]
          continue
        }
        const world = shows.worlds[scene]!
        if (end === 'm') grabbed = null
        else if (Number(button) === 0) {
          grabbed = { ...here, turn: world.turn, tilt: world.tilt }
          world.touch(here.col / view.cols, here.row / view.rows)
        } else if (grabbed) {
          world.turn = grabbed.turn + ((here.col - grabbed.col) / view.cols) * 5
          world.tilt = Math.max(world.lean[0], Math.min(world.lean[1], grabbed.tilt + ((here.row - grabbed.row) / view.rows) * 1.6))
          idle = since = seconds
        } else if (Math.random() < 0.25) world.touch(here.col / view.cols, here.row / view.rows)
      }
    },
  },
)
host.append(view.element)
finger(host, () => false)
// The wheel is the page's.
host.addEventListener('wheel', (event) => event.stopPropagation(), { capture: true })

const table = matcher(font)
let print = printer(2, 1, table)
function fit(): void {
  // On a phone about 100 columns, as a cell is a whole number of pixels: with fewer it is no picture.
  const wide = host.clientWidth
  view.setFont({ fontSize: Math.min(24, Math.max(wide / 88, Math.min(9, wide / 62.5))) })
  view.fit()
  print = printer(view.cols, view.rows, table)
  if (!shows) flat = peaks(view.cols, view.rows)
  shows?.size(view.cols, view.rows, host.clientWidth / host.clientHeight)
  view.write('\x1b[?25l\x1b[?7l\x1b[?1003h\x1b[?1006h\x1b[2J')
  draw()
}
let seen = true
/** That it runs here and now: what the terminal's size is, and how many pictures it got in the last second. */
const live = $('live')
let pictures = 0
function tell(): void {
  const rate = moves && seen && pictures ? ` · ${pictures} ${live.dataset.rate}` : ''
  live.lastElementChild!.textContent = `${view.cols}×${view.rows} ${live.dataset.cells}${rate}`
  live.hidden = false
  pictures = 0
}
function draw(): void {
  pictures++
  if (!shows) return view.write(flat(seconds, touches))
  let scatter = 0
  if (coming) {
    const age = (seconds - coming.at) / 0.9
    if (age >= 0.5 && scene !== coming.name) {
      scene = coming.name
      since = seconds
    }
    scatter = Math.max(0, 1 - Math.abs(age - 0.5) * 2)
    if (age >= 1) coming = null
  }
  view.write(print(shows.paint(scene, seconds), scatter))
}
new ResizeObserver(fit).observe(host)
fit()
tell()
setInterval(tell, 1000)

const chosen = [...document.querySelectorAll<HTMLButtonElement>('[data-scene]')]
function show(name: string): void {
  if (name === scene && !coming) return
  coming = { name, at: seconds }
  for (const button of chosen) button.setAttribute('aria-pressed', String(button.dataset.scene === name))
  if (!moves) {
    scene = name
    coming = null
    draw()
  }
}
for (const button of chosen) {
  button.hidden = !shows
  button.onclick = () => show(button.dataset.scene!)
}

new IntersectionObserver((all) => (seen = all.at(-1)!.isIntersecting)).observe(host)
/** What a picture takes, in milliseconds, and the scene that was drawn last. */
let cost = 0, last = '' // prettier-ignore
/** The first pictures take long on any phone, as nothing is compiled well yet. They say nothing about the machine. */
let early = 12
let before = performance.now(), drawn = 0 // prettier-ignore
function next(now: number): void {
  requestAnimationFrame(next)
  const passed = Math.min(0.1, (now - before) / 1000)
  before = now
  // Paused, it still follows a drag, and ends a change of scene.
  if (!seen || document.hidden || (!moves && !grabbed && !coming)) return
  seconds += passed
  const world = shows?.worlds[scene]
  if (world && !grabbed && seconds - idle > 1.5) world.turn += passed * world.spin
  if (shows && !grabbed && !coming && seconds - since > 14) show(names[(names.indexOf(scene) + 1) % names.length]!)
  // Where that is slow, some of the time is left for the reader.
  if (now - drawn < Math.max(30, Math.min(cost * 4, 60))) return
  drawn = now
  const start = performance.now()
  draw()
  const took = performance.now() - start
  // The first picture of a scene also compiles its shader.
  if (last === scene) cost += (took - cost) * 0.2
  else last = scene
  if (cost > 12) drawn = performance.now()
  if (early && !--early) cost = 0
  if (!shows || early || cost < 45) return
  // Fewer pixels, once. It never stops for being slow.
  if (shows.coarse) return
  shows.coarse = true
  cost = 0
  fit()
}
requestAnimationFrame(next)

const motion = $<HTMLButtonElement>('motion')
function move(on: boolean): void {
  moves = on
  motion.toggleAttribute('data-on', on)
  // As text, not as an emoji.
  motion.textContent = on ? '❚❚' : `▶\ufe0e ${motion.dataset.play}`
  motion.setAttribute('aria-label', (on ? motion.dataset.pause : motion.dataset.play)!)
}
motion.onclick = () => move(!moves)
move(moves)

tea(module)
wall(module, () => moves)
korean()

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
  const says = button.textContent
  button.onclick = async () => {
    await navigator.clipboard.writeText($(button.dataset.copy!).textContent!.trim())
    button.textContent = document.documentElement.lang === 'ko' ? '복사됨' : 'Copied'
    setTimeout(() => (button.textContent = says), 1500)
  }
}
