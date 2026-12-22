// fuzz-modules.mjs A.wasm B.wasm SEED CASES FILE...: made-up and damaged input. Says when an answer differs or a module stops.
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
const [a, b, seed0, cases, ...files] = process.argv.slice(2)
const mods = [a, b].map((f) => new WebAssembly.Module(readFileSync(f)))
const pool = files.map((f) => readFileSync(f))
const rng = (seed) => (n) => { seed = (seed + 0x6d2b79f5) >>> 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) % n }
const NUM = [0, 1, 2, 3, 5, 8, 24, 80, 255, 256, 999, 1000, 2000, 65535, 65536, 2147483647, 4294967295, 4294967296, 18446744073709551615n, 99999999999999999999999n]
const TEXT = ['a', 'hello', '\u{d55c}\u{ae00}', '\u{1f600}', 'e\u0301', '\u{1f468}\u200d\u{1f469}\u200d\u{1f467}', '\u{1f1f0}\u{1f1f7}', '\t', '\r\n', '\b', '\n', ' ', '\u200b', '\ufe0f', '\u0e33', '\u{10ffff}']
function make(next) {
  const parts = [], n = 20 + next(300)
  const num = () => (next(4) ? String(next(130)) : String(NUM[next(NUM.length)]))
  for (let i = 0; i < n; i++) switch (next(9)) {
    case 0: case 1: parts.push(TEXT[next(TEXT.length)].repeat(1 + next(next(6) ? 4 : 200))); break
    case 2: case 3: case 4: { const p = Array.from({ length: next(6) }, num).join(next(8) ? ';' : ':'); parts.push('\x1b[' + ['', '', '', '?', '>', '=', '<'][next(7)] + p + ['', '', '', '$', ' ', '!', '"', "'", '*', '#'][next(10)] + String.fromCharCode(64 + next(63))); break }
    case 5: parts.push('\x1b' + ['', '(', ')', '#', ' ', '%'][next(6)] + String.fromCharCode(48 + next(79))); break
    case 6: parts.push('\x1b]' + num() + ';' + [`rgb:ff/${next(99)}/00`, '?', `id=${next(4)};http://x/${next(9)}`, 'title', '1;?'][next(5)] + (next(3) ? '\x07' : '\x1b\\')); break
    case 7: parts.push('\x1b[?' + [6, 7, 25, 47, 69, 1047, 1048, 1049, 2004, 2026, 2027, 3, 5, 45, 1007][next(15)] + 'hl'[next(2)]); break
    case 8: parts.push(['\x1bP$q', '\x1bP+q544e', '\x1b_', '\x1b^', '\x1b\\', '\x18', '\x9b'][next(7)]); break
  }
  return Buffer.from(parts.join(''))
}
function damage(next) {
  const it = pool[next(pool.length)], at = next(Math.max(1, it.length - 3000)), out = Buffer.from(it.subarray(at, at + 200 + next(3000)))
  for (let i = next(30); i > 0; i--) out[next(out.length)] = next(256)
  return out
}
function drive(module, data, next) {
  let said = ''
  const x = new WebAssembly.Instance(module, { yeoul: { panic(at, n) { said = new TextDecoder().decode(new Uint8Array(x.memory.buffer, at, n)); throw new Error(said) } } }).exports
  const hash = createHash('md5'), u32 = (at, n) => new Uint32Array(x.memory.buffer, at >>> 0, n >>> 0)
  const text = (n) => { hash.update(String(n)); if (n > 0) { const at = x.yeoul_text(h) >>> 0; hash.update(new Uint8Array(x.memory.buffer, at, n)) } }
  const row = (at) => { if (!at) return hash.update('0'); const r = u32(at, 8).slice(); hash.update(u32(r[0], r[1])); hash.update(u32(r[2], r[3])); hash.update(new Uint8Array(x.memory.buffer, r[4], r[5])); hash.update(Uint32Array.of(r[6], r[7])) }
  const size = () => (next(12) ? [1 + next(90), 1 + next(30)] : [[0, 0], [1, 1], [2000, 3], [3, 1000], [4294967295, 1], [2, 2]][next(6)])
  let rows
  const h = x.yeoul_new(...size(), [0, 3, 50, 1000000][next(4)])
  for (let at = 0; at < data.length;) {
    const n = Math.min(data.length - at, 1 + next(600)), to = x.yeoul_input(h) >>> 0
    new Uint8Array(x.memory.buffer, to, n).set(data.subarray(at, at + n)); x.yeoul_feed(h, n); at += n
    if (!next(5)) x.yeoul_resize(h, ...size())
    if (!next(5)) x.yeoul_scroll_to(h, next(4) ? next(60) : 4294967295)
    if (!next(9)) x.yeoul_set_scrollback(h, next(2) ? next(20) : 4294967295)
    if (!next(25)) x.yeoul_reset(h)
    hash.update(String(x.yeoul_look(h, next(2)))); const info = u32(x.yeoul_info(h), 16).slice(); hash.update(info); rows = info[1]
    for (let i = 0; i <= Math.min(rows, 60); i++) row(x.yeoul_row(h, i))
    row(x.yeoul_read(h, next(80) - 40)); row(x.yeoul_read(h, -2147483648)); row(x.yeoul_read(h, 2147483647))
    text(x.yeoul_copy(h, next(60) - 40, next(100), next(40), next(3) ? next(100) : 4294967295, next(2)))
    text(x.yeoul_link(h, next(30), next(100))); text(x.yeoul_take_title(h)); text(x.yeoul_take_replies(h)); x.yeoul_drawn(h)
  }
  x.yeoul_free(h)
  return hash.digest('hex')
}
const stops = new Map(); let different = 0
for (let i = 0; i < Number(cases); i++) {
  const seed = (Number(seed0) * 1000003 + i) >>> 0, next = rng(seed), data = next(3) ? make(next) : damage(next), s2 = next(1 << 30)
  const got = mods.map((m) => { try { return drive(m, data, rng(s2)) } catch (e) { return 'STOP ' + e.message.slice(0, 200) } })
  if (got[0] !== got[1]) { different++; const k = got.map((g) => (g.startsWith('STOP') ? g : 'ok')).join(' / '); if (!stops.has(k)) stops.set(k, []); stops.get(k).push(seed) }
  else if (got[0].startsWith('STOP')) { const k = 'both ' + got[0]; if (!stops.has(k)) stops.set(k, []); stops.get(k).push(seed) }
}
console.log(`seed ${seed0}: ${cases} cases, ${different} different`); for (const [k, l] of stops) console.log('  ', l.length, k, 'e.g.', l[0])
process.exit(stops.size ? 1 : 0)
