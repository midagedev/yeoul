// The Korean keyboard of iOS, in Safari of a simulator: node tools/ios/run.mjs [RUNTIME]. It wants Xcode, `xcodegen`, and web/out built.
// The keys are pressed on the screen, so the events are those of the system. It makes a simulator, and deletes it.
// PICTURES=DIR keeps what the screen showed at the end of each case, ONLY=TEXT takes the cases with that in the name, and EVENTS=1
// prints what the browser told.
import { execFile, execFileSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { extname, join, normalize } from 'node:path'

const here = import.meta.dirname
const out = join(here, '../../out')
const pictures = process.env.PICTURES
const cases = [
  ['a syllable and Enter', 'yeoul', ['ㄱ', 'ㅏ', 'ㅂ', 'ㅅ', 'Enter'], '값\r', 'ㄱ가갑값'],
  ['one that splits', 'yeoul', ['ㅎ', 'ㅏ', 'ㄴ', 'ㅏ', 'Enter'], '하나\r', 'ㅎ하한나'],
  ['two that split', 'yeoul', ['ㅎ', 'ㅏ', 'ㄴ', 'ㅏ', 'ㄱ', 'ㅏ', 'Enter'], '하나가\r', 'ㅎ하한나낙가'],
  ['a space', 'yeoul', ['ㅎ', 'ㅏ', 'ㄴ', ' ', 'ㄱ', 'ㅡ', 'ㄹ', 'Enter'], '한 글\r', 'ㅎ하한ㄱ그글'],
  ['Backspace', 'yeoul', ['ㅎ', 'ㅏ', 'ㄴ', 'Backspace', 'Enter'], '하\r', 'ㅎ하한하'],
  ['Backspace to nothing, and past it', 'yeoul', ['ㄱ', 'ㅏ', 'ㄴ', 'ㅏ', 'Backspace', 'Backspace', 'Backspace', 'ㄷ', 'ㅏ', 'Enter'], '가\x7fㄱ다\r', 'ㄱ가간나간가ㄱㄷ다'],
  ['hello', 'yeoul', ['ㅇ', 'ㅏ', 'ㄴ', 'ㄴ', 'ㅕ', 'ㅇ', 'ㅎ', 'ㅏ', 'ㅅ', 'ㅔ', 'ㅇ', 'ㅛ', 'Enter'], '안녕하세요\r', 'ㅇ아안ㄴ녀녕ㅎ하핫세셍요'],
  ['hello, xterm.js', 'xterm', ['ㅇ', 'ㅏ', 'ㄴ', 'ㄴ', 'ㅕ', 'ㅇ', 'ㅎ', 'ㅏ', 'ㅅ', 'ㅔ', 'ㅇ', 'ㅛ', 'Enter'], null],
].filter(([name]) => name.includes(process.env.ONLY ?? ''))
// What the page shows as composed after each change, and what it sent.
const page = (name, engine) => `<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<link rel="stylesheet" href="/xterm.css"><style>body{background:#101214;color:#d8dbe2;font:14px system-ui}#t{height:300px}</style>
<div id="t"></div><p id="state">…</p><script type="module">
const sent = [], drafts = [], events = []
const tell = () => fetch('/result', { method: 'POST', body: JSON.stringify({ name: ${JSON.stringify(name)}, sent, drafts, events, caret: getComputedStyle(document.querySelector('#t textarea')).caretColor }) })
const t = document.querySelector('#t')
for (const type of ['keydown', 'input', 'compositionstart', 'compositionend']) t.addEventListener(type, (event) => (events.push([type, event.inputType ?? event.key + ' ' + event.keyCode, event.data, event.target.value]), tell()), true)
${engine === 'yeoul' ? `import { createTerminal } from '/npm/index.js'
const term = await createTerminal(t, { fontSize: 24 })
// The syllable that is held is the end of the field that wasn't sent.
let given = ''
t.addEventListener('input', () => { const held = t.querySelector('textarea').value.slice(given.length); if (held) drafts.push(held); tell() })
term.onData((data) => { sent.push(data); for (const it of data) given = it === '\\r' ? '' : it === '\\x7f' ? given.slice(0, -1) : given + it; term.write(data.replace('\\r', '\\r\\n').replaceAll('\\x7f', '\\b\\b  \\b\\b')); tell() })` : `import { Terminal } from '/ios-xterm.js'
const term = new Terminal({ fontSize: 24, cols: 20, rows: 8 })
term.open(t)
term.onData((data) => { sent.push(data); term.write(data.replace('\\r', '\\r\\n')); tell() })`}
document.querySelector('#state').textContent = ${JSON.stringify(`ready ${name}`)}
</script>`
const shown = (text) => JSON.stringify(text)?.replaceAll('\x7f', '\\x7f')
const results = new Map()
const types = { '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm' }
const server = createServer((request, response) => {
  const url = new URL(request.url, 'http://127.0.0.1')
  if (request.method === 'POST') {
    const parts = []
    request.on('data', (part) => parts.push(part)).on('end', () => {
      const body = Buffer.concat(parts)
      if (url.pathname === '/result') {
        const it = JSON.parse(body)
        // They may overtake each other.
        if (!(results.get(it.name)?.events.length > it.events.length) && !(results.get(it.name)?.sent.length > it.sent.length)) results.set(it.name, it)
      } else if (pictures) writeFileSync(join(pictures, `${decodeURIComponent(request.headers['x-name']).replace(/\W+/g, '-')}.png`), body)
      response.end()
    })
    return
  }
  if (url.pathname === '/cases') return response.end(JSON.stringify(cases.map(([name, , keys], at) => ({ name, address: `case?${at}`, keys }))))
  if (url.pathname === '/case') return response.writeHead(200, { 'content-type': 'text/html' }).end(page(...cases[Number(url.search.slice(1))]))
  try {
    const body = readFileSync(url.pathname === '/ios-xterm.js' ? join(here, '../../node_modules/@xterm/xterm/lib/xterm.mjs') : join(out, normalize(url.pathname)))
    response.writeHead(200, { 'content-type': types[extname(url.pathname)] ?? 'text/plain' }).end(body)
  } catch {
    response.writeHead(404).end()
  }
})
await new Promise((done) => server.listen(8178, '127.0.0.1', done))
if (pictures) mkdirSync(pictures, { recursive: true })

const work = mkdtempSync(join(tmpdir(), 'yeoul-ios-'))
const simctl = (...args) => execFileSync('xcrun', ['simctl', ...args], { encoding: 'utf8' }).trim()
const runtimes = JSON.parse(simctl('list', 'runtimes', '-j')).runtimes.filter((it) => it.isAvailable && it.platform === 'iOS')
const runtime = process.argv[2] ? runtimes.find((it) => it.version === process.argv[2]) : runtimes.at(-1)
const model = runtime.supportedDeviceTypes.filter((it) => /^iPhone \d+$/.test(it.name)).sort((a, b) => a.name.localeCompare(b.name)).at(-1)
const device = simctl('create', 'yeoul-keyboard', model.identifier, runtime.identifier)
let failed = false
try {
  console.log(`${model.name}, iOS ${runtime.version}`)
  // Korean first, then English, and its keyboard on the screen.
  simctl('boot', device)
  simctl('bootstatus', device)
  simctl('spawn', device, 'defaults', 'write', '-g', 'AppleLanguages', '-array', 'ko-KR', 'en-US')
  simctl('spawn', device, 'defaults', 'write', '-g', 'AppleKeyboards', '-array', 'ko_KR@sw=Korean;hw=Automatic', 'en_US@sw=QWERTY;hw=Automatic')
  simctl('shutdown', device)
  simctl('boot', device)
  simctl('bootstatus', device)
  cpSync(here, work, { recursive: true })
  execFileSync('xcodegen', ['-q'], { cwd: work })
  const log = await new Promise((done) => execFile('xcodebuild', ['test', '-collect-test-diagnostics', 'never', '-project', join(work, 'Keyboard.xcodeproj'), '-scheme', 'Keyboard', '-destination', `id=${device}`, '-derivedDataPath', join(work, 'build')], { maxBuffer: 1 << 28 }, (error, text) => done([error, text])))
  if (log[0]) {
    failed = true
    console.log(log[1].split('\n').filter((line) => /error:|TEST/.test(line)).slice(0, 12).join('\n'))
  }
  for (const [name, engine, , sent, drafts] of cases) {
    const it = results.get(name)
    const got = it?.sent.join('')
    const ok = sent === null || (got === sent && it.drafts.join('') === drafts && it.caret === 'rgba(0, 0, 0, 0)')
    failed ||= !ok
    console.log(sent === null ? 'SEEN' : ok ? 'OK' : 'DIFFERENT', engine, `[${name}]`, shown(got), it?.drafts.join(' ') ?? '', ok ? '' : `expected ${JSON.stringify(sent)} ${drafts} ${it?.caret}`)
    if (!ok || process.env.EVENTS) for (const event of it?.events ?? []) console.log('   ', event.join(' | '))
  }
} finally {
  try { simctl('shutdown', device) } catch {}
  simctl('delete', device)
  rmSync(work, { recursive: true })
  server.close()
}
process.exit(failed ? 1 : 0)
