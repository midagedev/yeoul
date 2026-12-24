// The same Korean keys in xterm.js and in this view, with the cells that each syllable takes written down at each key.
import { Terminal } from '@xterm/xterm'
import { createTerminal } from 'yeoul'
import { version } from '../package/package.json'
import { EVENTS, fire } from './safari'
import { fixKorean } from './xterm-korean.js'

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T
const small = innerWidth < 600
const look = { fontSize: small ? 22 : 32, fontFamily: 'Menlo, "DejaVu Sans Mono", Consolas, monospace', cursorBlink: false }
const colors = { background: '#0b0d14', foreground: '#d8dbe2', cursor: '#d8dbe2' }

const wide = (char: string) => /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\uff00-\uff60]/.test(char)
const columns = (text: string) => [...text].reduce((sum, char) => sum + (wide(char) ? 2 : 1), 0)

interface Seen {
  row: number
  col: number
  /** The syllable that is being composed, as the terminal shows it over its cells. */
  draft: string
  cols: number
  rows: number
  screen: DOMRect
}
interface Side {
  host: HTMLElement
  field: HTMLTextAreaElement
  /** xterm.js has its cursor below what is composed. */
  hides: boolean
  write(text: string): void
  reset(): void
  seen(): Seen
}

/** A terminal with a program: a line that can be edited, as a shell has it. It is the same program for both. */
class Pane {
  line: string[] = []
  #at = 0
  #got = ''
  #sent = ''
  #before = ''
  #due = 0
  playing = false
  readonly side: Side

  constructor(side: Side) {
    this.side = side
    for (const name of ['input', 'compositionstart', 'compositionupdate', 'compositionend', 'keydown', 'blur']) side.field.addEventListener(name, () => this.soon())
    new ResizeObserver(() => this.soon()).observe(side.host)
    this.#prompt()
    this.soon()
  }

  #prompt(): void {
    const back = columns(this.line.slice(this.#at).join(''))
    this.side.write(`\r\x1b[K\x1b[38;2;255;138;85m$\x1b[0m ${this.line.join('')}${back ? `\x1b[${back}D` : ''}`)
  }

  #start(line = ''): void {
    this.line = [...line]
    this.#at = this.line.length
    this.#got = ''
  }

  receive(data: string): void {
    this.#follow(data)
    const { cols, rows, row } = this.side.seen()
    for (const [key] of data.matchAll(/\x1b(?:\[|O)[\d;]*[A-Za-z~]|[^]/gu)) {
      if (key === '\r') {
        const line = this.line.join('')
        this.side.write(row + 2 < rows ? `\r\n\x1b[2m→ ${line}\x1b[0m\r\n` : '\x1b[2J\x1b[H')
        this.#start()
        this.#got = line
      } else if (key === '\x7f') this.#at > 0 && this.line.splice(--this.#at, 1)
      else if (/^\x1b.*D$/.test(key)) this.#at = Math.max(0, this.#at - 1)
      else if (/^\x1b.*C$/.test(key)) this.#at = Math.min(this.line.length, this.#at + 1)
      else if (key >= ' ' && columns(this.line.join('') + key) < cols - 5) this.line.splice(this.#at++, 0, key)
      if (key !== '\r') this.#got = this.line.join('')
    }
    this.#prompt()
    this.soon()
  }

  // What the field has over that which was sent is still being composed.
  #follow(data: string): void {
    if (/[\x00-\x1f]/.test(data)) return void (this.#sent = '')
    const all = [...this.#sent]
    for (const char of data) char === '\x7f' ? all.pop() : all.push(char)
    this.#sent = all.join('')
    if (!this.side.field.value.startsWith(this.#sent)) this.#sent = data
  }
  held(): string {
    const { value } = this.side.field
    return value.startsWith(this.#sent) ? value.slice(this.#sent.length) : ''
  }

  clean(line = ''): void {
    const { field } = this.side
    field.dispatchEvent(new CompositionEvent('compositionend'))
    // The view has to hear that the field is empty now, or it sends that with the next key.
    field.value = ''
    field.dispatchEvent(new InputEvent('input', { inputType: 'deleteContentBackward', bubbles: true }))
    this.side.reset()
    this.#sent = this.#before = ''
    this.#list.replaceChildren()
    this.#start(line)
    this.#prompt()
    this.soon()
  }

  get #list(): HTMLElement {
    return this.side.host.querySelector('.steps')!
  }

  /** The last syllable: where it starts, and where the cursor is. */
  #last(): { text: string; from: number; to: number; hidden: boolean } {
    const { col, draft } = this.side.seen()
    if (draft) return { text: draft, from: col, to: col + columns(draft), hidden: this.side.hides }
    const text = this.line[this.#at - 1] ?? ''
    return { text, from: col - columns(text), to: col, hidden: false }
  }

  note(): void {
    const { text, from, to, hidden } = this.#last()
    if (!text) return
    const step = document.createElement('li')
    step.innerHTML = `<b></b><span>${from + 1}→${hidden ? '–' : to + 1}</span>`
    step.firstElementChild!.textContent = text
    this.#list.append(step)
    while (this.#list.childElementCount > 12) this.#list.firstElementChild!.remove()
  }

  /** After each event, when the terminal has drawn it. */
  soon(): void {
    clearTimeout(this.#due)
    this.#due = window.setTimeout(() => requestAnimationFrame(() => this.#show()), 24)
  }
  #show(): void {
    const { host } = this.side
    const { row, cols, rows, screen, draft } = this.side.seen()
    const { text, from, to, hidden } = this.#last()
    const box = host.querySelector('.stage')!.getBoundingClientRect()
    const [width, height] = [screen.width / cols, screen.height / rows]
    const ruler = host.querySelector<HTMLElement>('.ruler')!
    ruler.style.cssText = `left:${screen.left - box.left}px;top:${screen.top - box.top + row * height}px;width:${screen.width}px;height:${height}px;--cell:${width}px`
    const [start, cursor] = [...ruler.querySelectorAll('i')] as [HTMLElement, HTMLElement]
    start.hidden = !draft
    cursor.hidden = hidden
    start.style.left = `${from * width}px`
    cursor.style.left = `${to * width}px`
    start.textContent = `${from + 1}`
    cursor.textContent = `${to + 1}`
    host.querySelector('output')!.textContent = this.#got || '–'
    if (!this.playing && draft && draft !== this.#before) this.note()
    this.#before = draft && text
  }
}

const theirHost = $('xterm-pane')
const theirs = new Terminal({ ...look, theme: colors, cols: 10, rows: 3, scrollback: 0 })
theirs.open(theirHost.querySelector('.terminal')!)
const query = new URLSearchParams(location.search)
const fixed = query.has('fix')
if (fixed) fixKorean(theirs)
$('fix').setAttribute('aria-pressed', String(fixed))
$('fixed').hidden = !fixed
// By a new page, as what was added to xterm.js stays.
$('fix').addEventListener('click', () => {
  if (fixed) query.delete('fix')
  else query.set('fix', '')
  location.search = query.toString()
})
const ourHost = $('yeoul-pane')
const ours = await createTerminal(ourHost.querySelector('.terminal')!, { ...look, theme: colors, scrollback: 0, view: { label: '여울: 한글을 쳐 보는 터미널' } })
// As many cells as the other, without its addon for that.
const same = () => theirs.resize(ours.cols, Math.max(3, ours.rows))
same()
ours.onResize(same)
$('version').textContent = version

const panes: readonly [Pane, Pane] = [
  new Pane({
    host: theirHost,
    field: theirs.textarea!,
    hides: true,
    write: (text) => theirs.write(text),
    reset: () => theirs.reset(),
    seen: () => {
      const { cursorX, cursorY } = theirs.buffer.active
      const composed = theirHost.querySelector('.composition-view.active')?.textContent ?? ''
      return { row: cursorY, col: cursorX, draft: composed, cols: theirs.cols, rows: theirs.rows, screen: theirHost.querySelector('.xterm-screen')!.getBoundingClientRect() }
    },
  }),
  new Pane({
    host: ourHost,
    field: ourHost.querySelector('textarea')!,
    hides: false,
    write: (text) => ours.write(text),
    reset: () => ours.view.reset(),
    seen: () => {
      const { row, col } = ours.view.info.frame.cursor
      const { left, top } = ours.view.screen.getBoundingClientRect()
      const { width, height } = ours.view.cell
      return { row, col, draft: panes[1]?.held() ?? '', cols: ours.cols, rows: ours.rows, screen: new DOMRect(left, top, width * ours.cols, height * ours.rows) }
    },
  }),
]
theirs.onData((data) => panes[0].receive(data))
ours.onData((data) => panes[1].receive(data))

// Played by itself, to both at once.
type Step = string | { done: string } | { key: 'ArrowLeft' | ' ' }
const letters = (...all: string[]): Step[] => [...all, { done: all.at(-1)! }]
const PLAYS: Record<string, { line?: string; steps: Step[] }> = {
  safari: { steps: [] },
  batchim: { steps: [...letters('ㄱ', '가', '갑', '값'), ...letters('ㅇ', '이'), { key: ' ' }, ...letters('ㄷ', '다', '달', '닭')] },
  move: { steps: ['ㅎ', '하', '한', { done: '하' }, ...letters('나')] },
  middle: { line: '터미널 입력', steps: [{ key: 'ArrowLeft' }, { key: 'ArrowLeft' }, ...letters('ㅎ', '하', '한'), ...letters('ㄱ', '그', '글'), { key: ' ' }] },
}
let turn = 0
function stop(): void {
  turn++
  for (const pane of panes) pane.playing = false
  for (const button of document.querySelectorAll('[data-play]')) button.setAttribute('aria-pressed', 'false')
}
const wait = (time: number) => new Promise((done) => setTimeout(done, time))

/** As Chromium tells of a composition. */
function compose({ field }: Side, base: string, step: Step, starts: boolean): void {
  const event = (inputType: string, data: string, isComposing: boolean) => field.dispatchEvent(new InputEvent('input', { inputType, data, isComposing, bubbles: true, composed: true }))
  const press = (type: string, key: string, keyCode: number) =>
    field.dispatchEvent(new KeyboardEvent(type, { key, code: key === ' ' ? 'Space' : key, keyCode, which: keyCode, charCode: type === 'keypress' ? keyCode : 0, bubbles: true, cancelable: true } as KeyboardEventInit))
  if (typeof step === 'string' || 'done' in step) {
    const text = typeof step === 'string' ? step : step.done
    if (typeof step === 'string') press('keydown', 'Process', 229)
    if (starts) field.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true }))
    field.dispatchEvent(new CompositionEvent('compositionupdate', { data: text, bubbles: true }))
    field.value = base + text
    event('insertCompositionText', text, true)
    if (typeof step !== 'string') field.dispatchEvent(new CompositionEvent('compositionend', { data: text, bubbles: true }))
  } else {
    const code = step.key === ' ' ? 32 : 37
    const goes = press('keydown', step.key, code)
    if (step.key === ' ' && goes && press('keypress', ' ', code)) {
      field.value += ' '
      event('insertText', ' ', false)
    }
    press('keyup', step.key, code)
  }
}

async function play(name: string): Promise<void> {
  const { line, steps } = PLAYS[name]!
  stop()
  const mine = turn
  document.querySelector(`[data-play=${name}]`)!.setAttribute('aria-pressed', 'true')
  ;(document.activeElement as HTMLElement | null)?.closest('.pane') && (document.activeElement as HTMLElement).blur()
  for (const pane of panes) {
    pane.clean(line)
    pane.playing = true
  }
  await wait(600)
  if (name === 'safari') {
    for (const event of EVENTS) {
      if (mine !== turn) return
      for (const { side } of panes) fire(side.field, '', event)
      // The key comes after what it did.
      if (event[0] !== 'key') await wait(12)
      else if (event[1] !== 'Enter') {
        await wait(120)
        for (const pane of panes) pane.note()
        await wait(400)
      }
    }
  }
  let bases: string[] | null = null
  for (const step of steps) {
    if (mine !== turn) return
    const composes = typeof step === 'string'
    const starts = composes && bases === null
    if (starts) bases = panes.map(({ side }) => side.field.value)
    panes.forEach(({ side }, at) => compose(side, bases?.[at] ?? '', step, starts))
    if (composes) {
      await wait(120)
      for (const pane of panes) pane.note()
      await wait(420)
    } else if ('done' in step) {
      bases = null
      // xterm.js reads the field a moment after the end.
      await wait(30)
    } else await wait(420)
  }
  await wait(200)
  if (mine === turn) stop()
}
for (const button of document.querySelectorAll<HTMLButtonElement>('[data-play]')) button.addEventListener('click', () => void play(button.dataset.play!))
const clear = () => {
  stop()
  for (const pane of panes) pane.clean()
}
$('clear').addEventListener('click', clear)
/** Whoever types takes over. */
const take = (event: Event) => event.isTrusted && document.querySelector('[data-play][aria-pressed=true]') && clear()
for (const { side } of panes) for (const name of ['keydown', 'pointerdown']) side.host.addEventListener(name, take, { capture: true })

// An address such as hangul-play.html?play=middle answers a question by itself; ?play=none waits for whoever types.
const wanted = query.get('play') ?? 'safari'
if (wanted in PLAYS) void play(wanted)
document.documentElement.dataset.ready = ''
