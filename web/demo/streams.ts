// Output as programs make it, but made here: nothing was recorded. The same call always gives the same bytes.

const ESC = '\x1b'

/** Numbers from 0 to 1 that look random. */
export function numbers(seed: number): () => number {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const WORDS = 'build cache table index parse token queue frame block merge check route layer value state scope shard batch'.split(' ')
const KOREAN = '화면에 나오는 글자가 두 칸을 정확히 차지하는지 봅니다 한글과 라틴 문자가 섞인 줄도 어긋나지 않아야 합니다'.split(' ')
const pick = <T>(list: T[], next: () => number) => list[Math.floor(next() * list.length)]!

/** A build's log: short coloured lines. */
export function log(lines: number, seed = 1): string {
  const next = numbers(seed)
  let out = ''
  for (let at = 0; at < lines; at++) {
    const level = pick(['32mINFO ', '33mWARN ', '36mDEBUG', '31mERROR'], next)
    const text = Array.from({ length: 4 + Math.floor(next() * 8) }, () => pick(WORDS, next)).join(' ')
    out += `${ESC}[2m${String(at).padStart(6, '0')}${ESC}[0m ${ESC}[${level}${ESC}[0m ${ESC}[1m${pick(WORDS, next)}${ESC}[0m: ${text}\r\n`
  }
  return out
}

/** Lines that are only text. */
export function plain(lines: number, seed = 2): string {
  const next = numbers(seed)
  let out = ''
  for (let at = 0; at < lines; at++) out += `${Array.from({ length: 12 }, () => pick(WORDS, next)).join(' ')}\r\n`
  return out
}

export function korean(lines: number, seed = 3): string {
  const next = numbers(seed)
  let out = ''
  for (let at = 0; at < lines; at++) {
    const text = Array.from({ length: 9 }, () => pick(next() < 0.75 ? KOREAN : WORDS, next)).join(' ')
    out += `${at % 5 ? '' : `${ESC}[34m`}${text}${ESC}[0m\r\n`
  }
  return out
}

/** A program on the whole screen: a frame, a list and a bar, drawn anew with every step, as one update each. */
export function screens(steps: number, cols: number, rows: number, seed = 4): string {
  const next = numbers(seed)
  let out = `${ESC}[?1049h${ESC}[?25l`
  const inner = cols - 2
  for (let step = 0; step < steps; step++) {
    out += `${ESC}[?2026h${ESC}[H${ESC}[36m╭${'─'.repeat(inner)}╮`
    for (let row = 0; row < rows - 3; row++) {
      const text = `${row === step % (rows - 3) ? '▶' : ' '} ${pick(WORDS, next)} ${pick(KOREAN, next)} ${Math.floor(next() * 1e6)}`
      const width = Array.from(text).reduce((sum, char) => sum + (char >= '가' && char <= '힣' ? 2 : 1), 0)
      const color = 16 + Math.floor(next() * 216)
      out += `\r\n${ESC}[36m│${ESC}[38;5;${color}m${text}${' '.repeat(Math.max(0, inner - width))}${ESC}[36m│`
    }
    const done = Math.floor((inner * (step % 50)) / 50)
    out += `\r\n${ESC}[36m╰${'─'.repeat(inner)}╯\r\n${ESC}[0;7m${'█'.repeat(done)}${' '.repeat(cols - done)}${ESC}[0m${ESC}[?2026l`
  }
  return `${out}${ESC}[?25h${ESC}[?1049l`
}

/** The first thing on the demo's screen. */
export function welcome(): string {
  const lines = [
    `${ESC}[1myeoul${ESC}[0m  a terminal engine: bytes in, screen out. The water above is text too.`,
    '',
    `${ESC}[2mEnglish${ESC}[0m  The shallows of a stream, where the water runs fast.`,
    `${ESC}[2m한국어${ESC}[0m   여울은 물이 얕아 빠르게 흐르는 곳입니다.`,
    `${ESC}[2m日本語${ESC}[0m   ヨウルは、川の浅くて流れの速いところです。`,
    '',
    'Type here, also with an input method.',
  ]
  return `${lines.join('\r\n')}\r\n\r\n`
}

/** Everything that a terminal has to draw, on one screen. */
export function sampler(): string {
  const styles = [
    [0, 'plain'], [1, 'bold'], [2, 'dim'], [3, 'italic'], [4, 'underline'], ['4:3', 'curly'], [21, 'double'],
    ['4:4', 'dotted'], ['4:5', 'dashed'], [7, 'inverse'], [9, 'strike'], [53, 'overline'],
  ] // prettier-ignore
  let out = styles.map(([code, name]) => `${ESC}[${code}m${name}${ESC}[0m`).join(' ')
  out += '\r\n\r\n'
  for (let color = 0; color < 16; color++) out += `${ESC}[48;5;${color}m  ${ESC}[0m`
  out += ' '
  for (let color = 232; color < 256; color++) out += `${ESC}[48;5;${color}m ${ESC}[0m`
  out += '\r\n'
  for (let at = 0; at < 76; at++) {
    out += `${ESC}[48;2;${255 - Math.floor((at * 255) / 76)};${Math.floor(((at * 510) / 76) % 255)};${Math.floor((at * 255) / 76)}m `
  }
  out += `${ESC}[0m\r\n\r\n`
  const boxes = [
    '┌─┬─┐ ┏━┳━┓ ╔═╦═╗ ╭─┬─╮ ╒═╤═╕ ╓─╥─╖ ┍━┯━┑ ┎─┰─┒ ╱╲ ▁▂▃▄▅▆▇█',
    '│ │ │ ┃ ┃ ┃ ║ ║ ║ │ │ │ │ │ │ ║ ║ ║ │ │ │ ┃ ┃ ┃ ╲╱ █▉▊▋▌▍▎▏',
    '├─┼─┤ ┣━╋━┫ ╠═╬═╣ ├─┼─┤ ╞═╪═╡ ╟─╫─╢ ┝━┿━┥ ┠─╂─┨ ╳╳ ░░▒▒▓▓██',
    '└─┴─┘ ┗━┻━┛ ╚═╩═╝ ╰─┴─╯ ╘═╧═╛ ╙─╨─╜ ┕━┷━┙ ┖─┸─┚ ▙▟ ⠋⠙⠹⠸⠼⠴⠦⠧',
  ]
  out += `${boxes.join('\r\n')}\r\n\r\n`
  const cjk = ['한글과 라틴 abc 가 섞인 줄|', 'ひらがなカタカナ漢字 abc 12|', '中文字符与拉丁字母 abc 1234|', '----------------------------|']
  out += `${cjk.join('\r\n')}\r\n`
  out += `e\u0301 a\u0308 n\u0303  🙂 👩🏽‍💻 🇰🇷 ✔ ✗ → ⇒ ● ○ ★ ｶﾀｶﾅ   ${ESC}]8;;https://example.com/${ESC}\\a link${ESC}]8;;${ESC}\\  https://example.org/path\r\n`
  return out
}
