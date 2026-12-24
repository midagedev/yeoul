// The events of Safari for Korean, played to xterm.js and to this view.
import { Terminal } from '@xterm/xterm'
import { createTerminal } from 'yeoul'
import { version } from '../package/package.json'

/** What a program with a line of its own has after these keys. */
function line(sent: string): string {
  const all: string[] = []
  for (const char of sent) char === '\x7f' ? all.pop() : all.push(char === '\r' ? '⏎' : char)
  return all.join('')
}

const element = (id: string) => document.getElementById(id)!
const options = { fontSize: 15, fontFamily: 'Menlo, monospace' }
const got = { xterm: '', yeoul: '' }
function receive(side: keyof typeof got, data: string, write: (text: string) => void) {
  got[side] += data
  element(`${side}-got`).textContent = line(got[side])
  // As a shell answers.
  write(data.replaceAll('\x7f', '\b \b').replaceAll('\r', '\r\n$ '))
}

const theirs = new Terminal({ ...options, cols: innerWidth < 500 ? 24 : 30, rows: 4, theme: { background: '#101214', foreground: '#d8dbe2' } })
theirs.open(element('xterm'))
theirs.onData((data) => receive('xterm', data, (text) => theirs.write(text)))
theirs.write('$ ')
const ours = await createTerminal(element('yeoul'), options)
ours.onData((data) => receive('yeoul', data, (text) => ours.write(text)))
ours.write('$ ')
element('version').textContent = version

/** Each event, and what is in the field then. After an `input` comes the `keydown` of the key that made it. */
const EVENTS: [type: 'insertText' | 'insertReplacementText' | 'key', data: string, field?: string][] = [
  ['insertText', 'ㅇ', 'ㅇ'], ['key', 'ㅇ'], ['insertReplacementText', '아', '아'], ['key', 'ㅏ'], ['insertReplacementText', '안', '안'], ['key', 'ㄴ'],
  ['insertReplacementText', '안', '안'], ['insertText', 'ㄴ', '안ㄴ'], ['key', 'ㄴ'], ['insertReplacementText', '녀', '안녀'], ['key', 'ㅕ'],
  ['insertReplacementText', '녕', '안녕'], ['key', 'ㅇ'], ['insertReplacementText', '녕', '안녕'], ['insertText', 'ㅎ', '안녕ㅎ'], ['key', 'ㅎ'],
  ['insertReplacementText', '하', '안녕하'], ['key', 'ㅏ'], ['insertReplacementText', '핫', '안녕핫'], ['key', 'ㅅ'],
  ['insertReplacementText', '하', '안녕하'], ['insertText', '세', '안녕하세'], ['key', 'ㅔ'], ['insertReplacementText', '셍', '안녕하셍'], ['key', 'ㅇ'],
  ['insertReplacementText', '세', '안녕하세'], ['insertText', '요', '안녕하세요'], ['key', 'ㅛ'], ['insertReplacementText', '요', '안녕하세요'], ['key', 'Enter'],
] // prettier-ignore

async function play(host: HTMLElement) {
  const field = host.querySelector('textarea')!
  field.focus()
  const before = field.value
  for (const [type, data, value] of EVENTS) {
    if (type === 'key') {
      const code = data === 'Enter' ? 13 : 229
      const event = { key: data, code: data === 'Enter' ? 'Enter' : '', keyCode: code, which: code, bubbles: true, cancelable: true }
      field.dispatchEvent(new KeyboardEvent('keydown', event))
      field.dispatchEvent(new KeyboardEvent('keyup', event))
    } else {
      field.value = before + value
      field.dispatchEvent(new InputEvent('input', { inputType: type, data, bubbles: true, composed: true }))
    }
    await new Promise((done) => setTimeout(done, 60))
  }
}

element('play').addEventListener('click', async () => {
  const button = element('play') as HTMLButtonElement
  button.disabled = true
  got.xterm = got.yeoul = ''
  await play(element('xterm'))
  await play(element('yeoul'))
  button.disabled = false
  button.focus()
})
