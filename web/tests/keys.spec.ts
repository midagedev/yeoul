import { expect, test, type Page } from '@playwright/test'
import { encodeKey, encodeMouse, encodePaste, type Key } from '../view/src/keys'
import type { Modes } from '../view/src/engine'
import { difference } from '../view/src/input'

const MODES: Modes = {
  bracketedPaste: false, synchronizedOutput: false, alternateScreen: false, focusReporting: false, mouse: 'none',
  mouseEncoding: 'default', alternateScroll: true, applicationCursor: false, applicationKeypad: false,
  linefeedNewline: false, modifyOtherKeys: 0, kitty: 0,
} // prettier-ignore

/** `C-S-a` and the like. The rest are other properties of the event. */
function press(name: string, modes: Partial<Modes> = {}, more: Partial<Key> & { mac?: boolean; optionIsMeta?: boolean } = {}) {
  const [, held, key] = /^((?:[CASM]-)*)(.+)$/su.exec(name)!
  const code = /^[a-z]$/i.test(key!) ? `Key${key!.toUpperCase()}` : /^\d$/.test(key!) ? `Digit${key}` : key!
  const event: Key = {
    type: 'keydown', key: key!, code, keyCode: 1, repeat: false,
    ctrlKey: held!.includes('C'), altKey: held!.includes('A'), shiftKey: held!.includes('S'), metaKey: held!.includes('M'),
    ...more,
  } // prettier-ignore
  const encoded = encodeKey(event, { ...MODES, ...modes }, { mac: more.mac ?? false, optionIsMeta: more.optionIsMeta ?? false })
  return typeof encoded === 'string' ? encoded : encoded.send.replaceAll('\x1b', '^[')
}

test('keys as terminals have always sent them', () => {
  const table: [string, string][] = [
    ['a', 'text'], ['S-A', 'text'], ['한', 'text'], ['Enter', '\r'], ['A-Enter', '^[\r'], ['Tab', '\t'], ['S-Tab', '^[[Z'],
    ['Escape', '^['], ['Backspace', '\x7f'], ['C-Backspace', '\b'], ['A-Backspace', '^[\x7f'], ['ArrowUp', '^[[A'],
    ['S-ArrowUp', '^[[1;2A'], ['C-ArrowRight', '^[[1;5C'], ['A-ArrowLeft', '^[[1;5D'], ['Home', '^[[H'], ['C-End', '^[[1;5F'],
    ['Delete', '^[[3~'], ['S-Delete', '^[[3;2~'], ['PageUp', '^[[5~'], ['F1', '^[OP'], ['S-F1', '^[[1;2P'], ['F5', '^[[15~'],
    ['C-F12', '^[[24;5~'], ['C-a', '\x01'], ['C-[', '^['], ['C- ', '\0'], ['C-/', '\x1f'], ['A-b', '^[b'], ['C-A-b', '^[\x02'],
    ['Shift', 'none'], ['M-c', 'none'],
  ] // prettier-ignore
  for (const [name, expected] of table) expect(press(name), name).toBe(expected)
  expect(press('ArrowUp', { applicationCursor: true })).toBe('^[OA')
  expect(press('S-ArrowUp', { applicationCursor: true })).toBe('^[[1;2A')
  expect(press('Enter', { linefeedNewline: true })).toBe('\r\n')
})

test('shortcuts in a Korean or Russian layout', () => {
  expect(press('C-ㅊ', {}, { code: 'KeyC' })).toBe('\x03')
  expect(press('C-с', {}, { code: 'KeyC' })).toBe('\x03')
  expect(press('A-ㅠ', {}, { code: 'KeyB' })).toBe('^[b')
  expect(press('C-ㅊ', { kitty: 1 }, { code: 'KeyC' })).toBe('^[[99;5u')
})

test('AltGr and Option type characters', () => {
  const altGraph = { getModifierState: (name: string) => name === 'AltGraph' }
  expect(press('C-A-@', {}, { ...altGraph, code: 'KeyQ' })).toBe('text')
  expect(press('@', {}, { ...altGraph, code: 'KeyQ' })).toBe('text')
  // Windows without a word about AltGr.
  expect(press('C-A-€', {}, { code: 'KeyE' })).toBe('text')
  expect(press('A-å', {}, { mac: true, code: 'KeyA' })).toBe('text')
  expect(press('A-å', {}, { mac: true, optionIsMeta: true, code: 'KeyA' })).toBe('^[a')
  expect(press('A-ArrowLeft', {}, { mac: true })).toBe('^[b')
  expect(press('Dead', {}, { code: 'KeyE' })).toBe('text')
  expect(press('a', {}, { keyCode: 229 })).toBe('text')
})

test('modifyOtherKeys', () => {
  expect(press('C-i', { modifyOtherKeys: 1 })).toBe('\t')
  expect(press('S-Enter', { modifyOtherKeys: 1 })).toBe('^[[27;2;13~')
  expect(press('C-;', { modifyOtherKeys: 1 })).toBe('^[[27;5;59~')
  expect(press('C-i', { modifyOtherKeys: 2 })).toBe('^[[27;5;105~')
  expect(press('A', { modifyOtherKeys: 2 }, { shiftKey: true })).toBe('text')
  expect(press('S-Tab', { modifyOtherKeys: 2 })).toBe('^[[Z')
})

test('the keyboard protocol of kitty', () => {
  const table: [number, string, string][] = [
    [1, 'a', 'text'], [1, 'S-A', 'text'], [1, 'Escape', '^[[27u'], [1, 'Enter', '\r'], [1, 'S-Enter', '^[[13;2u'],
    [1, 'C-a', '^[[97;5u'], [1, 'C-S-A', '^[[97;6u'], [1, 'A-x', '^[[120;3u'], [1, 'Backspace', '\x7f'],
    [1, 'C-Backspace', '^[[127;5u'], [1, 'ArrowUp', '^[[A'], [1, 'C-ArrowUp', '^[[1;5A'], [1, 'F3', '^[[13~'], [1, 'Delete', '^[[3~'],
    [1, 'Shift', 'none'], [1, 'M-c', 'none'], [8, 'a', '^[[97u'], [8, 'S-A', '^[[97;2u'], [8, 'Enter', '^[[13u'],
    [24, 'a', '^[[97;;97u'], [24, 'S-A', '^[[97;2;65u'], [12, 'S-A', '^[[97:65;2u'], [8, 'M-c', '^[[99;9u'],
  ] // prettier-ignore
  for (const [kitty, name, expected] of table) expect(press(name, { kitty }), `${kitty} ${name}`).toBe(expected)
  expect(press('ArrowUp', { kitty: 1, applicationCursor: true })).toBe('^[OA')
  // Repeats and releases.
  expect(press('a', { kitty: 3 }, { type: 'keyup' })).toBe('^[[97;1:3u')
  expect(press('ArrowUp', { kitty: 3 }, { repeat: true })).toBe('^[[1;1:2A')
  expect(press('Enter', { kitty: 3 }, { type: 'keyup' })).toBe('none')
  expect(press('ArrowUp', { kitty: 1 }, { type: 'keyup' })).toBe('none')
  expect(press('Shift', { kitty: 8 }, { code: 'ShiftLeft', shiftKey: true })).toBe('^[[57441;2u')
  expect(press('1', { kitty: 1 }, { code: 'Numpad1' })).toBe('text')
  expect(press('ArrowUp', { kitty: 1 }, { code: 'Numpad8' })).toBe('^[[57419u')
})

test('pastes, the mouse and differences', () => {
  expect(encodePaste('a\nb\r\nc', false)).toBe('a\rb\rc')
  expect(encodePaste('a\x1b[201~rm\n', true)).toBe('\x1b[200~a[201~rm\r\x1b[201~')
  const none = { shiftKey: false, altKey: false, ctrlKey: false }
  expect(encodeMouse('down', 0, 4, 2, none, 'sgr')).toBe('\x1b[<0;5;3M')
  expect(encodeMouse('up', 0, 4, 2, none, 'sgr')).toBe('\x1b[<0;5;3m')
  expect(encodeMouse('move', 0, 4, 2, { ...none, ctrlKey: true }, 'sgr')).toBe('\x1b[<48;5;3M')
  expect(encodeMouse('up', 0, 0, 0, none, 'default')).toBe('\x1b[M#!!')
  expect(encodeMouse('down', 0, 200, 0, none, 'default')).toBe('')
  expect(difference('한', '하나')).toBe('\x7f하나')
  expect(difference('🙂', '🙂a')).toBe('a')
})

async function open(page: Page) {
  await page.goto('/?silent')
  await page.waitForFunction(() => window.demo)
  await page.evaluate(() => window.demo.view.focus())
}
const sent = (page: Page) => page.evaluate(() => window.demo.sent.splice(0).join(''))
/** Writes and waits until it is drawn. */
const write = (page: Page, text: string) =>
  page.evaluate(async (text) => {
    window.demo.view.write(text)
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
  }, text)
/** The middle of a cell. */
const cell = (page: Page, col: number, row: number) =>
  page.evaluate(([col, row]) => {
    const { view } = window.demo
    const box = view.screen.getBoundingClientRect()
    return { x: box.left + (col! + 0.5) * view.cell.width, y: box.top + (row! + 0.5) * view.cell.height }
  }, [col, row])

test('typing in a browser', async ({ page }) => {
  await open(page)
  await page.keyboard.type('ls -la "한글"')
  await page.keyboard.press('Enter')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Control+c')
  await page.keyboard.press('Backspace')
  expect(await sent(page)).toBe('ls -la "한글"\r\x1b[A\x03\x7f')
  await write(page, '\x1b[?1h\x1b[>1u')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Shift+Enter')
  await page.keyboard.type('x'.repeat(200))
  expect(await sent(page)).toBe(`\x1bOA\x1b[13;2u${'x'.repeat(200)}`)
})

test('selecting with a drag, two clicks and three, and copying', async ({ page }) => {
  await open(page)
  const cols = await page.evaluate(() => window.demo.view.cols)
  await write(page, `one two/three four\r\n${'long '.repeat(cols / 5)}wrapped 한글 end\r\nlast`)
  const text = () => page.evaluate(() => window.demo.view.selectedText())
  let at = await cell(page, 6, 0)
  await page.mouse.dblclick(at.x, at.y)
  expect(await text()).toBe('two/three')
  at = await cell(page, 3, 1)
  await page.mouse.click(at.x, at.y, { clickCount: 3 })
  expect(await text()).toBe(`${'long '.repeat(cols / 5)}wrapped 한글 end`)
  const [from, to] = [await cell(page, 4, 0), await cell(page, 3, 1)]
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(to.x, to.y, { steps: 4 })
  await page.mouse.up()
  expect(await text()).toBe('two/three four\nlong')
  const copied = await page.evaluate(() => {
    const event = new ClipboardEvent('copy', { clipboardData: new DataTransfer(), bubbles: true, cancelable: true })
    document.querySelector('.yeoul-input')!.dispatchEvent(event)
    return event.clipboardData?.getData('text/plain')
  })
  expect(copied).toBe('two/three four\nlong')
  await page.keyboard.type('x')
  expect(await text()).toBe('')
})

test('finding', async ({ page }) => {
  await open(page)
  await write(page, Array.from({ length: 200 }, (_, at) => `line ${at}`).join('\r\n'))
  const find = (text: string, options?: object) =>
    page.evaluate(([text, options]) => window.demo.view.find(text as string, options as object), [text, options] as const)
  const text = () => page.evaluate(() => window.demo.view.selectedText())
  expect(await find('LINE 19')).toBe(true)
  expect(await text()).toBe('line 19')
  // Ten of them have another digit, and the oldest is far above: the view goes there.
  for (let at = 0; at < 10; at++) expect(await find('line 19')).toBe(true)
  // Null, with the next frame no more, while the row is out of view.
  await expect
    .poll(() =>
      page.evaluate(() => {
        const { view } = window.demo
        const { row } = view.selected!.from
        return row >= 0 && row < view.rows ? view.lineOn(row)?.text : null
      }),
    )
    .toBe('line 19')
  expect(await find('line 19', { backwards: false })).toBe(true)
  expect(await find('LINE', { matchCase: true })).toBe(false)
  expect(await find('nothing')).toBe(false)
  expect(await text()).toBe('line 19')
})

declare const process: { platform: string }

test('pasting', async ({ page }) => {
  await open(page)
  // By way of the browser's own clipboard: Firefox ignores the data of an event that a script makes.
  await page.evaluate(() => {
    const area = document.createElement('textarea')
    area.id = 'source'
    area.value = 'a\nb'
    document.body.append(area)
    area.select()
  })
  await page.locator('#source').press('ControlOrMeta+c')
  const paste = async () => {
    await page.evaluate(() => window.demo.view.focus())
    await page.keyboard.press(process.platform === 'darwin' ? 'Meta+V' : 'Control+Shift+V')
    await page.waitForTimeout(100)
  }
  await paste()
  expect(await sent(page)).toBe('a\rb')
  await write(page, '\x1b[?2004h')
  await paste()
  expect(await sent(page)).toBe('\x1b[200~a\rb\x1b[201~')
})

// Browsers on Linux paste the selected text at a middle click, but not without a screen: this only sees whether they were
// kept from it. The clicks themselves were tried once on X11, in all three.
test('a middle click is for the program or for the browser, not for both', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(navigator, 'platform', { value: 'Linux x86_64' }))
  await page.goto('/?silent')
  await page.waitForFunction(() => window.demo)
  // The view is done with an event by the time it gets to the window: its listeners there are older.
  const kept = await page.evaluateHandle(() => {
    const names: string[] = []
    for (const name of ['mouseup', 'auxclick'])
      window.addEventListener(name, (event) => names.push(event.defaultPrevented ? `no ${name}` : name))
    return names
  })
  const click = async () => {
    await page.mouse.click(300, 200, { button: 'middle' })
    await expect.poll(() => kept.evaluate((names) => names.length)).toBe(2)
    return kept.evaluate((names) => names.splice(0))
  }
  expect(await click()).toEqual(['mouseup', 'auxclick'])
  await page.evaluate(() => window.demo.view.write('\x1b[?1000h'))
  expect(await click()).toEqual(['no mouseup', 'no auxclick'])
})

test('the text of a middle click in WebKit on Linux', async ({ page, browserName }) => {
  test.skip(browserName !== 'webkit', 'the others tell of the right text at once')
  await page.addInitScript(() => Object.defineProperty(navigator, 'platform', { value: 'Linux x86_64' }))
  await page.goto('/?silent')
  await page.waitForFunction(() => window.demo)
  await page.mouse.click(300, 200, { button: 'middle' })
  const sent = await page.evaluate(() => {
    const field = window.demo.view.element.querySelector('textarea')!
    window.demo.sent.length = 0
    const about = { bubbles: true, cancelable: true }
    const clipboardData = new DataTransfer()
    clipboardData.setData('text/plain', 'the clipboard')
    const paste = () => field.dispatchEvent(new ClipboardEvent('paste', { ...about, clipboardData }))
    if (paste()) field.dispatchEvent(new InputEvent('beforeinput', { ...about, inputType: 'insertFromPaste', data: 'selected' }))
    paste()
    return window.demo.sent
  })
  expect(sent).toEqual(['selected', 'the clipboard'])
})

test('what a program copies, and Ctrl+Shift+C', async ({ page }) => {
  // A Mac has Cmd+C, which the browser itself takes.
  await page.addInitScript(() => Object.defineProperty(navigator, 'platform', { value: 'Linux x86_64' }))
  await open(page)
  const copied = () => page.evaluate(() => window.demo.copied)
  // The last one of a write counts, also if it comes in parts of the module's input.
  const long = '한글 '.repeat(30000)
  const base64 = (text: string) => btoa(Array.from(new TextEncoder().encode(text), (byte) => String.fromCharCode(byte)).join(''))
  await write(page, `\x1b]52;c;${base64('one')}\x07\x1b]52;c;${base64(long)}\x07x`)
  expect(await copied()).toEqual([[long, 'program']])
  await write(page, '\x1b]52;c;?\x07\x1b]52;c;\x07')
  expect((await copied()).length).toBe(1)
  expect(await sent(page)).toBe('')
  await write(page, '\x1b[2J\x1b[Hselected')
  const at = await cell(page, 2, 0)
  await page.mouse.dblclick(at.x, at.y)
  await page.keyboard.press('Control+Shift+C')
  expect((await copied()).slice(1)).toEqual([['selected', 'key']])
})

test('the mouse and the focus, for a program that asks', async ({ page }) => {
  await open(page)
  await write(page, '\x1b[?1049h\x1b[?1002h\x1b[?1006h\x1b[?1004h')
  const [from, to] = [await cell(page, 2, 1), await cell(page, 5, 3)]
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(to.x, to.y)
  await page.mouse.up()
  await page.mouse.wheel(0, 100)
  await page.waitForTimeout(100)
  expect(await sent(page)).toBe(`\x1b[<0;3;2M\x1b[<32;6;4M\x1b[<0;6;4m${'\x1b[<65;6;4M'.repeat(3)}`)
  await page.locator('#size').focus()
  expect(await sent(page)).toBe('\x1b[O')
  await write(page, '\x1b[?1002l\x1b[?1004l')
  // The wheel is arrows on the alternate screen.
  await page.mouse.wheel(0, -100)
  await page.waitForTimeout(100)
  expect(await sent(page)).toBe('\x1b[A'.repeat(3))
})

test('links, also over the end of a row', async ({ page }) => {
  await open(page)
  await page.evaluate(() => (window.open = (url) => (window.demo.sent.push(`open ${url}`), null)))
  const cols = await page.evaluate(() => window.demo.view.cols)
  await write(page, `${' '.repeat(cols - 10)}https://example.org/long/path end\r\n\x1b]8;;https://example.com/\x07here\x1b]8;;\x07`)
  const click = async (col: number, row: number) => {
    const at = await cell(page, col, row)
    await page.mouse.move(at.x, at.y)
    const cursor = await page.locator('.yeoul').evaluate((root) => (root as HTMLElement).style.cursor)
    await page.mouse.click(at.x, at.y)
    return cursor
  }
  expect(await click(2, 1)).toBe('pointer')
  expect(await sent(page)).toBe('open https://example.org/long/path')
  expect(await click(22, 1)).toBe('text')
  expect(await sent(page)).toBe('')
  expect(await click(1, 2)).toBe('pointer')
  expect(await sent(page)).toBe('open https://example.com/')
  // A link that comes to a pointer that rests.
  await write(page, '\x1b[2J\x1b[3;1Hhttp://a.example/')
  await expect(page.locator('.yeoul')).toHaveCSS('cursor', 'pointer')
})

test('answers go to the program', async ({ page }) => {
  await open(page)
  await write(page, '\x1b[6n\x1b[>q\x1b]11;?\x07')
  expect(await sent(page)).toBe('\x1b[1;1R\x1bP>|yeoul\x1b\\\x1b]11;rgb:1010/1212/1414\x07')
})

// An app for a phone has its own field and its own gestures, and may not lose the focus or a drag to the view.
test('a view that isn\'t interactive draws, and leaves keys, pointer and focus to the page', async ({ page }) => {
  await page.goto('/?silent')
  await page.waitForFunction(() => window.demo)
  const made = await page.evaluate(async () => {
    const { view } = window.demo
    const host = document.createElement('div')
    host.style.cssText = 'position:fixed;inset:0;z-index:9'
    const field = document.createElement('input')
    document.body.append(host, field)
    const View = view.constructor as new (...args: unknown[]) => typeof view
    const log: string[] = []
    const quiet = new View(view.module, { cols: 40, rows: 10, interactive: false }, { data: (text: string) => log.push(text) })
    host.append(quiet.element)
    field.focus()
    quiet.write('\x1b[?1003;1006h' + 'line\r\n'.repeat(30))
    Object.assign(window, { quiet, log, field })
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
    return { fields: quiet.element.querySelectorAll('textarea').length, history: quiet.info.history }
  })
  expect(made).toEqual({ fields: 0, history: 21 })
  await page.keyboard.type('a')
  await page.mouse.move(60, 60)
  await page.mouse.down()
  await page.mouse.move(90, 90)
  await page.mouse.up()
  await page.mouse.wheel(0, -300)
  await page.keyboard.type('b')
  const after = await page.evaluate(() => {
    const { quiet, log, field } = window as unknown as { quiet: typeof window.demo.view; log: string[]; field: HTMLInputElement }
    const offset = quiet.info.offset
    quiet.scrollBy(-5)
    const result = { offset, moved: quiet.info.offset, log, typed: field.value, focused: quiet.element.contains(document.activeElement), selected: quiet.hasSelection }
    quiet.dispose()
    return result
  })
  expect(after).toEqual({ offset: 0, moved: 5, log: [], typed: 'a', focused: false, selected: false })
})

test('a page with a field of its own shows at the cursor what is being composed there', async ({ page }) => {
  await page.goto('/?silent')
  await page.waitForFunction(() => window.demo)
  const seen = await page.evaluate(async () => {
    const { view } = window.demo
    const host = document.createElement('div')
    host.style.cssText = 'position:fixed;inset:0;z-index:9'
    document.body.append(host)
    const View = view.constructor as new (...args: unknown[]) => typeof view
    const log: string[] = []
    const quiet = new View(view.module, { cols: 40, rows: 10, interactive: false }, { data: (text: string) => log.push(text) })
    host.append(quiet.element)
    const drawn = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
    const picture = async () => (await drawn(), quiet.screen.toDataURL())
    // Also where the program hides the cursor.
    quiet.write('\x1b[?25l> ')
    const before = await picture()
    quiet.compose('하')
    const composed = await picture()
    quiet.compose('', '하')
    const waits = await picture()
    quiet.write('하')
    const echoed = await picture()
    quiet.compose('ㄴ')
    quiet.compose('')
    const over = await picture()
    quiet.dispose()
    return { shows: composed !== before, stays: waits !== before, once: over === echoed, log }
  })
  expect(seen).toEqual({ shows: true, stays: true, once: true, log: [] })
})
