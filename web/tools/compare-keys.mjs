// node compare-keys.mjs: whether native/src/keys.rs sends the same as view/src/keys.ts, for each key with each modifier and mode.
import { build } from 'esbuild'
import { spawnSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { resolve } from 'node:path'

const web = resolve(import.meta.dirname, '..')
mkdirSync(`${web}/out`, { recursive: true })
await build({ entryPoints: [`${web}/view/src/keys.ts`], outfile: `${web}/out/keys.mjs`, format: 'esm', bundle: true, logLevel: 'warning' })
const { encodeKey, encodeMouse } = await import(`${web}/out/keys.mjs`)

/** What the key does, and where it is. */
const KEYS = [
  ...'abcdefghijklmnopqrstuvwxyz'.split('').flatMap((key) => [[key, `Key${key.toUpperCase()}`], [key.toUpperCase(), `Key${key.toUpperCase()}`]]),
  ...[...'0123456789'].flatMap((key, at) => [[key, `Digit${key}`], [')!@#$%^&*('[at], `Digit${key}`], [key, `Numpad${key}`]]),
  ['`', 'Backquote'], ['~', 'Backquote'], ['-', 'Minus'], ['_', 'Minus'], ['=', 'Equal'], ['+', 'Equal'], ['[', 'BracketLeft'],
  ['{', 'BracketLeft'], [']', 'BracketRight'], ['}', 'BracketRight'], ['\\', 'Backslash'], ['|', 'Backslash'], [';', 'Semicolon'],
  [':', 'Semicolon'], ["'", 'Quote'], ['"', 'Quote'], [',', 'Comma'], ['<', 'Comma'], ['.', 'Period'], ['>', 'Period'], ['/', 'Slash'],
  ['?', 'Slash'], [' ', 'Space'], ['ㅊ', 'KeyC'], ['ㅃ', 'KeyQ'], ['с', 'KeyC'], ['한', 'KeyG'], ['한', ''], ['é', 'Digit2'], ['É', 'Digit2'],
  ['ß', 'Minus'], ['å', 'KeyA'], ['Å', 'KeyA'], ['€', 'KeyE'], ['@', 'KeyQ'], ['ñ', 'Semicolon'], ['ㅂ', 'Unknown'], ['😀', 'KeyA'], ['ab', 'KeyA'],
  ...['Enter', 'Tab', 'Escape', 'Backspace', 'Insert', 'Delete', 'Home', 'End', 'PageUp', 'PageDown', 'ArrowUp', 'ArrowDown', 'ArrowLeft',
    'ArrowRight', 'CapsLock', 'ScrollLock', 'NumLock', 'PrintScreen', 'Pause', 'ContextMenu', 'Dead', 'Process', 'Unidentified', 'Clear',
    'AudioVolumeUp', ''].map((key) => [key, key]),
  ...Array.from({ length: 26 }, (_, at) => [`F${at}`, `F${at}`]),
  ...['.', ',', '/', '*', '-', '+', '=', 'Enter', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End',
    'Insert', 'Delete', 'Clear'].map((key) => [key, `Numpad${key}`]),
  ...['Shift', 'Control', 'Alt', 'Meta'].flatMap((key) => [[key, `${key}Left`], [key, `${key}Right`]]), ['AltGraph', 'AltRight'], ['Shift', ''],
] // prettier-ignore
const MODES = { bracketedPaste: false, linefeedNewline: false, applicationCursor: false, modifyOtherKeys: 0, kitty: 0 }
const lines = []
const expected = []
const codes = (text) => Array.from(text, (char) => char.codePointAt(0)).join(' ')
const add = (line, answer) => {
  lines.push(line.join('\t'))
  expected.push(typeof answer === 'string' ? answer : `send ${codes(answer.send)}`)
}
for (const [key, code] of KEYS) {
  for (let modifiers = 0; modifiers < 128; modifiers++) {
    for (let bits = 0; bits < 16; bits++) {
      // The flags of kitty's protocol switch modifyOtherKeys off, so not every pair.
      for (const [other, kitty] of [[0, 0], [1, 0], [2, 0], [1, 1], ...[2, 3, 4, 5, 8, 9, 11, 15, 16, 24, 31].map((flags) => [0, flags])]) {
        const kind = (modifiers + bits + kitty) % 3
        const event = {
          key, code, keyCode: 0, type: kind === 2 ? 'keyup' : 'keydown', repeat: kind === 1,
          shiftKey: !!(modifiers & 1), altKey: !!(modifiers & 2), ctrlKey: !!(modifiers & 4), metaKey: !!(modifiers & 8),
          getModifierState: (name) => !!(modifiers & { AltGraph: 16, CapsLock: 32, NumLock: 64 }[name]),
        } // prettier-ignore
        const modes = { ...MODES, applicationCursor: !!(bits & 1), linefeedNewline: !!(bits & 2), modifyOtherKeys: other, kitty }
        add(['key', key, code, modifiers, kind, bits, other, kitty], encodeKey(event, modes, { mac: !!(bits & 4), optionIsMeta: !!(bits & 8) }))
      }
    }
  }
}
for (const [kind, name] of ['down', 'up', 'move'].entries())
  for (const button of [0, 1, 2, 3, 64, 65, 66, 67])
    for (let modifiers = 0; modifiers < 8; modifiers++)
      for (const [col, row] of [[0, 0], [94, 94], [95, 3], [3, 95], [2014, 1], [2015, 1]])
        for (const [encoding, called] of ['default', 'utf8', 'sgr'].entries()) {
          const pointer = { shiftKey: !!(modifiers & 1), altKey: !!(modifiers & 2), ctrlKey: !!(modifiers & 4) }
          add(['mouse', kind, button, col, row, modifiers, encoding], { send: encodeMouse(name, button, col, row, pointer, called) })
        }

const native = resolve(web, '../native/Cargo.toml')
const run = spawnSync('cargo', ['run', '-q', '--release', '--locked', '--manifest-path', native, '--example', 'keys'], {
  input: `${lines.join('\n')}\n`, encoding: 'utf8', maxBuffer: 1 << 30, stdio: ['pipe', 'pipe', 'inherit'],
}) // prettier-ignore
if (run.status !== 0) throw new Error(`the native side ended with ${run.status}`)
const got = run.stdout.trimEnd().split('\n')
const wrong = expected.flatMap((answer, at) => (got[at] === answer ? [] : [`${JSON.stringify(lines[at])}: ${got[at]}, and ${answer} in the view`]))
console.log(`${expected.length} events, ${wrong.length} different`)
if (wrong.length || got.length !== expected.length) {
  console.log(wrong.slice(0, 20).join('\n'))
  process.exit(1)
}
