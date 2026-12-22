// compare-modules.mjs A.wasm B.wasm FILE...: drives both modules through every function of the binding with the same calls and
// compares everything that they answer, lists and texts included.
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { basename } from 'node:path'
const [a, b, ...files] = process.argv.slice(2)
const mods = [a, b].map((f) => new WebAssembly.Module(readFileSync(f)))
const imports = { yeoul: { panic() { throw new Error('panic') } } }
function rng(seed) { return (n) => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return Math.floor((seed / 2 ** 32) * n) } }
let steps = 0, texts = 0, links = 0, titles = 0, replies = 0
function drive(module, data, seed, count) {
  const x = new WebAssembly.Instance(module, imports).exports
  const next = rng(seed), out = []
  const u8 = (at, n) => new Uint8Array(x.memory.buffer, at >>> 0, n >>> 0).slice()
  const u32 = (at, n) => new Uint32Array(x.memory.buffer, at >>> 0, n >>> 0).slice()
  const put = (h, bytes) => { const at = x.yeoul_input(h) >>> 0; new Uint8Array(x.memory.buffer, at, 65536).set(bytes) }
  const hash = createHash('md5')
  const add = (tag, v) => { hash.update(tag); hash.update(typeof v === 'number' ? String(v) : v); if (count) steps++ }
  const text = (tag, h, n) => { add(tag + 'n', n); if (n > 0) { const at = x.yeoul_text(h); add(tag, u8(at, n)); if (count) texts++ } return n }
  const row = (tag, at) => { if (!at) return add(tag, 0); const r = u32(at, 8); for (const [i, k] of [[0, 4], [2, 4], [4, 1]]) add(tag + i, k === 4 ? u32(r[i], r[i + 1]) : u8(r[i], r[i + 1])); add(tag, Uint32Array.of(r[1], r[3], r[5], r[6], r[7])) }
  let cols = 80, rows = 24
  const h = x.yeoul_new(cols, rows, 500)
  const name = new TextEncoder().encode('check \u{d55c}'); put(h, name); x.yeoul_set_name(h, name.length)
  put(h, Uint8Array.from({ length: 57 }, (_, i) => i * 4)); x.yeoul_set_colors(h)
  const frame = () => {
    add('look', x.yeoul_look(h, next(2))); add('info', u32(x.yeoul_info(h), 16)); add('palette', u32(x.yeoul_palette(h), 259))
    for (let i = 0; i <= rows; i++) row('row', x.yeoul_row(h, i))
    for (let i = 0; i < 6; i++) row('read', x.yeoul_read(h, next(rows + 40) - 40))
    add('first', x.yeoul_first_row(h, 0)); add('first1', x.yeoul_first_row(h, 1))
    text('copy', h, x.yeoul_copy(h, next(20) - 20, next(cols), next(rows + 2), next(cols + 3), next(2)))
    for (let i = 0; i < 4; i++) if (text('link', h, x.yeoul_link(h, next(rows), next(cols))) && count) links++
    if (text('title', h, x.yeoul_take_title(h)) >= 0 && count) titles++
    if (text('reply', h, x.yeoul_take_replies(h)) && count) replies++
    if (next(2)) x.yeoul_drawn(h)
  }
  for (let at = 0; at < data.length;) {
    const n = Math.min(data.length - at, 1 + next(next(3) ? 400 : 65536))
    put(h, data.subarray(at, at + n)); x.yeoul_feed(h, n); at += n
    if (next(8) === 0) { cols = 1 + next(140); rows = 1 + next(50); x.yeoul_resize(h, cols, rows) }
    if (next(6) === 0) x.yeoul_scroll_to(h, next(60))
    if (next(30) === 0) x.yeoul_set_scrollback(h, next(1000))
    if (next(60) === 0) x.yeoul_reset(h)
    frame()
  }
  x.yeoul_free(h)
  return hash.digest('hex')
}
let wrong = 0, runs = 0
for (const f of files) {
  const data = readFileSync(f).subarray(0, 300000)
  for (const seed of [1, 2, 3]) {
    const [p, q] = mods.map((m, i) => { try { return drive(m, data, seed, i === 0) } catch (e) { return `${i}: ${e.stack}` } })
    runs++
    if (p !== q || p.includes(':')) { wrong++; console.log('DIFFERENT', basename(f), seed, p, q) }
  }
}
console.log(`${runs} runs, ${wrong} different; ${steps} answers, ${texts} texts, ${links} links, ${titles} titles, ${replies} replies`)
process.exit(wrong ? 1 : 0)
