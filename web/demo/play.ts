// Typing Korean, with the cells that it takes written down at each key.
import { createTerminal } from 'yeoul'

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T
const stage = $('stage')
const small = innerWidth < 600
const terminal = await createTerminal($('terminal'), { fontSize: small ? 22 : 32, fontFamily: 'Menlo, "DejaVu Sans Mono", Consolas, monospace', cursorBlink: false, theme: { background: '#0b0d14' }, view: { label: '한글을 쳐 보는 터미널' } })
const { view } = terminal
const field = stage.querySelector('textarea')!

const wide = (char: string) => /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\uff00-\uff60]/.test(char)
const columns = (text: string) => [...text].reduce((sum, char) => sum + (wide(char) ? 2 : 1), 0)

// The program: a line that can be edited, as a shell has it.
let line: string[] = []
let at = 0
let got = ''
function prompt(): void {
  const back = columns(line.slice(at).join(''))
  terminal.write(`\r\x1b[K\x1b[38;2;255;138;85m$\x1b[0m ${line.join('')}${back ? `\x1b[${back}D` : ''}`)
}
function empty(): void {
  line = []
  at = 0
  terminal.write('\x1b[2J\x1b[H')
  prompt()
}
terminal.onData((data) => {
  follow(data)
  for (const [key] of data.matchAll(/\x1b(?:\[|O)[\d;]*[A-Za-z~]|[^]/gu)) {
    if (key === '\r') {
      if (view.info.frame.cursor.row >= view.rows - 3) empty()
      else {
        terminal.write('\r\n')
        line = []
        at = 0
      }
    } else if (key === '\x7f') at > 0 && line.splice(--at, 1)
    else if (/^\x1b.*D$/.test(key)) at = Math.max(0, at - 1)
    else if (/^\x1b.*C$/.test(key)) at = Math.min(line.length, at + 1)
    else if (key >= ' ' && columns(line.join('') + key) < view.cols - 5) line.splice(at++, 0, key)
  }
  prompt()
  got = data.replaceAll('\x7f', '⌫').replaceAll('\r', '⏎').replace(/\x1b(?:\[|O)([A-Za-z])/g, (_, key: string) => ({ C: '→', D: '←' })[key] ?? '')
})

// What the field has over that which was sent is still being composed.
let sent = ''
function follow(data: string): void {
  if (/[\x00-\x1f]/.test(data)) return void (sent = '')
  const all = [...sent]
  for (const char of data) char === '\x7f' ? all.pop() : all.push(char)
  sent = all.join('')
  if (!field.value.startsWith(sent)) sent = data
}
const draft = () => (field.value.startsWith(sent) ? field.value.slice(sent.length) : '')

let before = ''
/** After each event, when the terminal has drawn it. */
function show(): void {
  const text = draft()
  const { row, col } = view.info.frame.cursor
  const end = col + columns(text)
  const { width, height } = view.cell
  const canvas = view.screen.getBoundingClientRect()
  const box = stage.getBoundingClientRect()
  const ruler = $('ruler')
  ruler.style.cssText = `left:${canvas.left - box.left}px;top:${canvas.top - box.top + row * height}px;width:${view.cols * width}px;height:${height}px;--cell:${width}px`
  for (const [id, where] of [['from', col], ['to', end]] as const) {
    $(id).style.left = `${where * width}px`
    $(id).textContent = `${where + 1}`
  }
  $('from').hidden = !text
  $('draft').textContent = text || '–'
  $('start').textContent = text ? `${col + 1}칸` : '–'
  $('cursor').textContent = `${end + 1}칸`
  $('got').textContent = got || '–'
  if (text && text !== before) {
    const step = document.createElement('li')
    step.innerHTML = `<b></b><span>${col + 1}→${end + 1}</span>`
    step.firstElementChild!.textContent = text
    $('steps').append(step)
    while ($('steps').childElementCount > (small ? 8 : 13)) $('steps').firstElementChild!.remove()
  }
  before = text
}
let due = 0
const soon = () => {
  cancelAnimationFrame(due)
  due = requestAnimationFrame(() => (due = requestAnimationFrame(show)))
}
for (const name of ['input', 'compositionstart', 'compositionupdate', 'compositionend', 'keydown', 'blur']) field.addEventListener(name, soon)
new ResizeObserver(soon).observe(stage)

// Played by itself.
type Step = string | { done: string } | { key: 'ArrowLeft' | ' ' }
const letters = (...all: string[]): Step[] => [...all, { done: all.at(-1)! }]
const PLAYS: Record<string, { line?: string; steps: Step[] }> = {
  batchim: { steps: [...letters('ㄱ', '가', '갑', '값'), ...letters('ㅇ', '이'), { key: ' ' }, ...letters('ㄷ', '다', '달', '닭'), ...letters('ㅇ', '으', '을')] },
  move: { steps: ['ㅎ', '하', '한', { done: '하' }, ...letters('나')] },
  middle: { line: '터미널 입력', steps: [{ key: 'ArrowLeft' }, { key: 'ArrowLeft' }, ...letters('ㅎ', '하', '한'), ...letters('ㄱ', '그', '글'), { key: ' ' }] },
}
let playing = 0
function stop(): void {
  playing++
  for (const button of document.querySelectorAll('[data-play]')) button.setAttribute('aria-pressed', 'false')
}
function clean(): void {
  field.dispatchEvent(new CompositionEvent('compositionend'))
  // The view has to hear that the field is empty now, or it sends that with the next key.
  field.value = ''
  field.dispatchEvent(new InputEvent('input', { inputType: 'deleteContentBackward', bubbles: true }))
  view.reset()
  sent = got = before = ''
  $('steps').replaceChildren()
  empty()
  soon()
}
async function play(name: string): Promise<void> {
  const { line: first = '', steps } = PLAYS[name]!
  stop()
  const mine = playing
  document.querySelector(`[data-play=${name}]`)!.setAttribute('aria-pressed', 'true')
  // No keyboard over the page of a phone.
  field.inputMode = 'none'
  view.focus()
  clean()
  line = [...first]
  at = line.length
  prompt()
  const wait = (time: number) => new Promise((done) => setTimeout(done, time))
  const event = (inputType: string, data: string, isComposing: boolean) => field.dispatchEvent(new InputEvent('input', { inputType, data, isComposing, bubbles: true }))
  const press = (key: string, keyCode: number) => field.dispatchEvent(new KeyboardEvent('keydown', { key, code: key === ' ' ? 'Space' : key, keyCode, which: keyCode, bubbles: true, cancelable: true } as KeyboardEventInit))
  let base: string | null = null
  await wait(500)
  for (const step of steps) {
    if (mine !== playing) return
    if (typeof step === 'string') {
      press('Process', 229)
      if (base === null) {
        base = field.value
        field.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true }))
      }
      field.value = base + step
      event('insertCompositionText', step, true)
      await wait(520)
    } else if ('done' in step) {
      field.value = base! + step.done
      event('insertCompositionText', step.done, true)
      field.dispatchEvent(new CompositionEvent('compositionend', { data: step.done, bubbles: true }))
      base = null
    } else {
      press(step.key, step.key === ' ' ? 32 : 37)
      if (step.key === ' ') {
        field.value += ' '
        event('insertText', ' ', false)
      }
      await wait(420)
    }
  }
  if (mine === playing) stop()
}
for (const button of document.querySelectorAll<HTMLButtonElement>('[data-play]')) button.addEventListener('click', () => void play(button.dataset.play!))
$('clear').addEventListener('click', () => {
  stop()
  clean()
  view.focus()
})
/** Whoever types takes over. */
const take = (event: Event) => {
  if (!event.isTrusted || !document.querySelector('[data-play][aria-pressed=true]')) return
  stop()
  clean()
}
field.addEventListener('keydown', take, { capture: true })
stage.addEventListener('pointerdown', take, { capture: true })
stage.addEventListener('click', () => {
  if (field.inputMode !== 'none') return
  field.inputMode = ''
  // A phone shows its keyboard only for a new focus.
  field.blur()
  field.focus({ preventScroll: true })
})

prompt()
soon()
// An address such as hangul-play.html?play=middle answers a question by itself; ?play=none waits for whoever types.
const wanted = new URLSearchParams(location.search).get('play') ?? 'batchim'
if (wanted in PLAYS) void play(wanted)
document.documentElement.dataset.ready = ''
