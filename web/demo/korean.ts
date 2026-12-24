// The events of Safari for Korean, played to xterm.js and to this view.
import { Terminal } from '@xterm/xterm'
import { createTerminal } from 'yeoul'
import { version } from '../package/package.json'
import { EVENTS, fire } from './safari'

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

async function play(host: HTMLElement) {
  const field = host.querySelector('textarea')!
  field.focus()
  const before = field.value
  for (const event of EVENTS) {
    fire(field, before, event)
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
