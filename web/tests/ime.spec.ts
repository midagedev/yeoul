// Text from input methods has to reach the program once, whatever the browser tells about it and in whichever order.
//
// The first part has Chromium compose, through the same door as an input method (CDP's Input.imeSetComposition). The
// second one plays events as WebKit, Firefox and iOS are known to send them. No input method of a system takes part in
// either.
import { expect, test, type CDPSession, type Page } from '@playwright/test'

async function open(page: Page, query = 'silent') {
  await page.goto(`/?${query}`)
  await page.waitForFunction(() => window.demo)
  await page.evaluate(() => window.demo.view.focus())
}
const sent = (page: Page) => page.evaluate(() => window.demo.sent.join(''))

test.describe('composing in Chromium', () => {
  test.skip(({ browserName }) => browserName !== 'chromium', 'only Chromium can be told to compose')

  let cdp: CDPSession
  test.beforeEach(async ({ page }) => {
    await open(page)
    cdp = await page.context().newCDPSession(page)
  })
  /** A key that the input method takes. */
  const taken = async (code: string) => {
    await cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', windowsVirtualKeyCode: 229, code, key: 'Process' })
  }
  const compose = async (text: string, code = 'KeyA') => {
    await taken(code)
    const end = text.length
    await cdp.send('Input.imeSetComposition', { text, selectionStart: end, selectionEnd: end })
    await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', code })
  }
  const commit = (text: string) => cdp.send('Input.insertText', { text })

  test('Korean: a syllable at a time, and one that splits before a vowel', async ({ page }) => {
    // 한 with ㅏ after it becomes 하나.
    for (const text of ['ㅎ', '하', '한']) await compose(text)
    expect(await sent(page)).toBe('')
    await taken('KeyK')
    await commit('하')
    await cdp.send('Input.imeSetComposition', { text: '나', selectionStart: 1, selectionEnd: 1 })
    expect(await sent(page)).toBe('하')
    await compose('난')
    await commit('난')
    expect(await sent(page)).toBe('하난')
  })

  test('Korean: Backspace takes the syllable apart, down to nothing', async ({ page }) => {
    for (const text of ['ㄱ', '가', '각', '가', 'ㄱ', '']) await compose(text)
    expect(await sent(page)).toBe('')
    // And the next one goes to the program.
    await page.keyboard.press('Backspace')
    expect(await sent(page)).toBe('\x7f')
  })

  test('Korean: a space, and Enter as macOS and Windows send it', async ({ page }) => {
    await compose('한')
    await commit('한')
    await page.keyboard.press('Space')
    await compose('글')
    // The input method takes the key, commits, and lets the browser send the key again.
    await taken('Enter')
    await commit('글')
    await page.keyboard.press('Enter')
    expect(await sent(page)).toBe('한 글\r')
  })

  for (const [key, bytes] of [['Enter', '\r'], ['Control+c', '\x03'], ['Control+a', '\x01'], ['Control+u', '\x15']] as const) {
    test(`${key} that reaches the page in the middle of a syllable`, async ({ page }) => {
      await compose('가')
      await compose('한')
      await page.keyboard.press(key)
      expect(await sent(page)).toBe(`한${bytes}`)
      // The input method ends the composition after that.
      await commit('한')
      expect(await sent(page)).toBe(`한${bytes}`)
      await page.keyboard.type('x')
      expect(await sent(page)).toBe(`한${bytes}x`)
    })
  }

  test('an arrow in the middle of a syllable stays with the input method', async ({ page }) => {
    await compose('한')
    await page.keyboard.press('ArrowLeft')
    expect(await sent(page)).toBe('')
    await commit('한')
    await page.keyboard.press('ArrowLeft')
    expect(await sent(page)).toBe('한\x1b[D')
  })

  test('leaving the terminal in the middle of a syllable', async ({ page }) => {
    await compose('한')
    await page.locator('#size').focus()
    await page.waitForTimeout(100)
    expect(await sent(page)).toBe('한')
    await page.evaluate(() => window.demo.view.focus())
    await page.keyboard.type('x')
    expect(await sent(page)).toBe('한x')
  })

  test('a click in the terminal in the middle of a syllable', async ({ page }) => {
    await compose('한')
    await page.mouse.click(400, 300)
    await page.waitForTimeout(50)
    await compose('한')
    await commit('한')
    expect(await sent(page)).toBe('한')
  })

  test('output and a new size in the middle of a syllable', async ({ page }) => {
    await compose('하')
    await page.evaluate(() => window.demo.view.write('some output\r\n'))
    await page.setViewportSize({ width: 800, height: 500 })
    await compose('한')
    await commit('한')
    expect(await sent(page)).toBe('한')
  })

  test('Japanese: conversion replaces all of the reading', async ({ page }) => {
    for (const text of ['k', 'か', 'かn', 'かん', 'かんj', 'かんじ', '漢字', '感じ', '漢字']) await compose(text)
    await taken('Enter')
    await commit('漢字')
    expect(await sent(page)).toBe('漢字')
  })

  test('Chinese: pinyin, and Escape', async ({ page }) => {
    for (const text of ['n', 'ni', "ni'h", "ni'hao"]) await compose(text)
    await commit('你好')
    await compose('zh')
    await compose('')
    expect(await sent(page)).toBe('你好')
  })

  test('a dead key, and an accent chosen from the menu of macOS', async ({ page }) => {
    await compose('´')
    await commit('é')
    expect(await sent(page)).toBe('é')
    await page.keyboard.type('e')
    // The menu replaces the character that is there already.
    await cdp.send('Input.imeSetComposition', { text: 'è', selectionStart: 1, selectionEnd: 1, replacementStart: 1, replacementEnd: 2 })
    await commit('è')
    expect(await sent(page)).toBe('ée\x7fè')
  })

  test('the syllable is shown at the cursor until it is there', async ({ page }, info) => {
    await page.goto('/')
    await page.waitForFunction(() => window.demo)
    await page.waitForTimeout(200)
    const place = () => page.locator('.yeoul-input').evaluate((field: HTMLElement) => [field.offsetLeft, field.offsetTop])
    await page.keyboard.type('ab')
    await compose('한')
    await page.waitForTimeout(80)
    const [left, top] = await place()
    const shot = await page.screenshot({ path: `out/shots/compose-${info.project.name}.png` })
    expect(shot.length).toBeGreaterThan(0)
    // Two characters of a prompt and the two that were typed are before it.
    const cell = await page.evaluate(() => window.demo.view.cell)
    expect(left).toBeCloseTo(12 + 4 * cell.width, 0)
    await commit('한')
    await page.waitForTimeout(80)
    expect(await place()).toEqual([Math.round(12 + 6 * cell.width), top])
  })
})

/** One event, and what is in the field when it comes. The events have what the browsers put into them. */
type Step =
  | ['start']
  | ['update', string]
  | ['end', string]
  | ['input', type: string, data: string | null, value: string, composing?: boolean]
  | ['key', key: string, code: number, composing?: boolean]

async function play(page: Page, steps: Step[]) {
  await page.evaluate((steps) => {
    const field = document.querySelector<HTMLTextAreaElement>('.yeoul-input')!
    // The field may have text from before, which an input method doesn't touch.
    const kept = field.value
    for (const step of steps) {
      const bubbles = true
      if (step[0] === 'start') field.dispatchEvent(new CompositionEvent('compositionstart', { bubbles, data: '' }))
      else if (step[0] === 'update') field.dispatchEvent(new CompositionEvent('compositionupdate', { bubbles, data: step[1] }))
      else if (step[0] === 'end') field.dispatchEvent(new CompositionEvent('compositionend', { bubbles, data: step[1] }))
      else if (step[0] === 'input') {
        const [, inputType, data, value, isComposing = false] = step
        field.value = (field.value === '' ? '' : kept) + value
        field.dispatchEvent(new InputEvent('input', { bubbles, inputType, data, isComposing }))
      } else {
        const [, key, keyCode, isComposing = false] = step
        field.dispatchEvent(new KeyboardEvent('keydown', { bubbles, cancelable: true, key, keyCode, which: keyCode, isComposing } as KeyboardEventInit))
      }
    }
  }, steps)
}

const composed = 'insertCompositionText'

/** What each step list has to send. */
const SEQUENCES: Record<string, [Step[], string]> = {
  // The field changes first and `compositionend` comes last. The key is told after both.
  'Safari, 하 then 나 and Enter': [
    [
      ['start'], ['update', 'ㅎ'], ['input', composed, 'ㅎ', 'ㅎ', true], ['key', 'ㅎ', 229, true],
      ['update', '하'], ['input', composed, '하', '하', true], ['key', 'ㅏ', 229, true],
      ['update', '한'], ['input', composed, '한', '한', true], ['key', 'ㄴ', 229, true],
      ['input', 'deleteCompositionText', null, '', true], ['input', 'insertFromComposition', '하', '하', true], ['end', '하'],
      ['start'], ['update', '나'], ['input', composed, '나', '하나', true], ['key', 'ㅏ', 229, true],
      ['input', 'deleteCompositionText', null, '하', true], ['input', 'insertFromComposition', '나', '하나', true], ['end', '나'],
      ['key', 'Enter', 13],
    ],
    '하나\r',
  ],
  // Enter that only chooses is told with the code of an input method after the end.
  'Safari, Japanese with Enter': [
    [
      ['start'], ['update', 'か'], ['input', composed, 'か', 'か', true], ['key', 'k', 229, true],
      ['update', '蚊'], ['input', composed, '蚊', '蚊', true], ['key', ' ', 229, true],
      ['input', 'deleteCompositionText', null, '', true], ['input', 'insertFromComposition', '蚊', '蚊', true], ['end', '蚊'],
      ['key', 'Enter', 229],
    ],
    '蚊',
  ],
  // Another `input` comes after `compositionend`.
  'Firefox, 한 and a space': [
    [
      ['key', 'Process', 229], ['start'], ['update', 'ㅎ'], ['input', composed, 'ㅎ', 'ㅎ', true],
      ['key', 'Process', 229, true], ['update', '한'], ['input', composed, '한', '한', true],
      ['key', 'Process', 229, true], ['end', '한'], ['input', composed, '한', '한'],
      ['key', ' ', 32], ['input', 'insertText', ' ', '한 '],
    ],
    '한 ',
  ],
  'Chromium, the end after the last input': [
    [
      ['key', 'Process', 229], ['start'], ['update', '한'], ['input', composed, '한', '한', true],
      ['key', 'Process', 229, true], ['update', '하'], ['input', composed, '하', '하', true], ['end', '하'],
      ['start'], ['update', '나'], ['input', composed, '나', '하나', true], ['end', '나'],
    ],
    '하나',
  ],
  // The Korean keyboard of iOS composes nothing. It types, and then replaces what it typed.
  'iOS, 한 without composition events': [
    [
      ['key', 'ㅎ', 0], ['input', 'insertText', 'ㅎ', 'ㅎ'],
      ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '하', '하'],
      ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '한', '한'],
      ['key', 'Enter', 13],
    ],
    '한\r',
  ],
  // Recorded in Safari of iOS 26.2 with its Korean keyboard. Where a syllable gives its last consonant away, two come at once.
  'iOS, 하나가값이 and Enter, as recorded': [
    [
      ['key', 'ㅎ', 0], ['input', 'insertText', 'ㅎ', 'ㅎ'],
      ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '하', '하'],
      ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '한', '한'],
      ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '하나', '하나'],
      ['input', 'deleteContentBackward', null, '하'], ['input', 'insertText', '낙', '하낙'],
      ['input', 'deleteContentBackward', null, '하'], ['input', 'insertText', '나가', '하나가'],
      ['input', 'deleteContentBackward', null, '하나'], ['input', 'insertText', '갑', '하나갑'],
      ['input', 'deleteContentBackward', null, '하나'], ['input', 'insertText', '값', '하나값'],
      ['input', 'insertText', 'ㅇ', '하나값ㅇ'],
      ['input', 'deleteContentBackward', null, '하나값'], ['input', 'insertText', '이', '하나값이'],
      ['key', 'Enter', 13],
    ],
    // Without a DEL: each syllable is sent when it is done.
    '하나값이\r',
  ],
  // Its Backspace takes a letter, and may give the one before it its consonant back.
  'iOS, 가나 and Backspace three times, 다 and Enter, as recorded': [
    [
      ['key', 'ㄱ', 0], ['input', 'insertText', 'ㄱ', 'ㄱ'],
      ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '가', '가'],
      ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '간', '간'],
      ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '가나', '가나'],
      ['key', 'Backspace', 8], ['input', 'deleteContentBackward', null, '가'], ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '간', '간'],
      ['key', 'Backspace', 8], ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', '가', '가'],
      ['key', 'Backspace', 8], ['input', 'deleteContentBackward', null, ''], ['input', 'insertText', 'ㄱ', 'ㄱ'],
      ['key', 'ㄷ', 0], ['input', 'insertText', 'ㄷ', 'ㄱㄷ'],
      ['input', 'deleteContentBackward', null, 'ㄱ'], ['input', 'insertText', '다', 'ㄱ다'],
      ['key', 'Enter', 13],
    ],
    '가\x7fㄱ다\r',
  ],
  // So does that of macOS in a web view, as recorded there. The field changes before the key is told, and a syllable is
  // typed once more when it is done.
  'a web view of macOS, 한글, Backspace, a space and Enter': [
    [
      ['input', 'insertText', 'ㅎ', 'ㅎ'], ['key', 'ㅎ', 229],
      ['input', 'insertReplacementText', '하', '하'], ['key', 'ㅏ', 229],
      ['input', 'insertReplacementText', '한', '한'], ['key', 'ㄴ', 229],
      ['input', 'insertReplacementText', '한', '한'], ['input', 'insertText', 'ㄱ', '한ㄱ'], ['key', 'ㄱ', 229],
      ['input', 'insertReplacementText', '그', '한그'], ['key', 'ㅡ', 229],
      ['input', 'insertReplacementText', '글', '한글'], ['key', 'ㄹ', 229],
      ['input', 'insertReplacementText', '그', '한그'], ['key', 'Backspace', 229],
      ['input', 'insertReplacementText', '그', '한그'], ['key', ' ', 32], ['input', 'insertText', ' ', '한그 '],
      ['input', 'insertText', 'ㅇ', '한그 ㅇ'], ['key', 'ㅇ', 229],
      ['input', 'insertReplacementText', '이', '한그 이'], ['key', 'ㅣ', 229],
      ['input', 'insertReplacementText', '이', '한그 이'], ['key', 'Enter', 13],
    ],
    '한그 이\r',
  ],
  // The last letter of a syllable moves to the next one, which then comes whole. As recorded in Safari 26.2, in xterm.js's issue 6284.
  'a web view of macOS, 하세요, where a letter moves on': [
    [
      ['input', 'insertText', 'ㅎ', 'ㅎ'], ['key', 'ㅎ', 229],
      ['input', 'insertReplacementText', '하', '하'], ['key', 'ㅏ', 229],
      ['input', 'insertReplacementText', '핫', '핫'], ['key', 'ㅅ', 229],
      ['input', 'insertReplacementText', '하', '하'], ['input', 'insertText', '세', '하세'], ['key', 'ㅔ', 229],
      ['input', 'insertReplacementText', '셍', '하셍'], ['key', 'ㅇ', 229],
      ['input', 'insertReplacementText', '세', '하세'], ['input', 'insertText', '요', '하세요'], ['key', 'ㅛ', 229],
      ['input', 'insertReplacementText', '요', '하세요'], ['key', 'Enter', 13],
    ],
    '하세요\r',
  ],
  'a syllable that grows stays with the terminal': [
    [['input', 'insertText', 'ㅎ', 'ㅎ'], ['key', 'ㅎ', 229], ['input', 'insertReplacementText', '하', '하'], ['key', 'ㅏ', 229]],
    '',
  ],
  // As ibus may do it. Nothing says that it will change, so it isn't held.
  'a whole syllable at once': [[['input', 'insertText', '한', '한']], '한'],
  'a start without an end, and a key': [
    [['start'], ['update', '한'], ['input', composed, '한', '한', true], ['key', 'c', 67, true], ['input', composed, '한', '한', true]],
    '',
  ],
  'an end that comes twice': [
    [['start'], ['input', composed, '한', '한', true], ['end', '한'], ['end', '한'], ['input', composed, '한', '한']],
    '한',
  ],
  'a composition that is taken back': [
    [['start'], ['input', composed, 'ㅎ', 'ㅎ', true], ['update', ''], ['input', composed, '', '', true], ['end', '']],
    '',
  ],
  'a word that the keyboard corrects': [
    [['input', 'insertText', 'teh', 'teh'], ['input', 'insertReplacementText', null, 'the'], ['input', 'insertText', ' ', 'the ']],
    'teh\x7f\x7fhe ',
  ],
}

for (const [name, [steps, expected]] of Object.entries(SEQUENCES)) {
  test(`events: ${name}`, async ({ page }) => {
    await open(page)
    await play(page, steps)
    expect(await sent(page)).toBe(expected)
  })
}

test('a syllable is sent once if the field loses the focus before the end', async ({ page }) => {
  await open(page)
  await play(page, [['start'], ['input', composed, '한', '한', true]])
  await page.locator('#size').focus()
  await play(page, [['end', '한']])
  expect(await sent(page)).toBe('한')
})

test('a syllable that grows without a composition is sent when the field loses the focus', async ({ page }) => {
  await open(page)
  await play(page, [['input', 'insertText', 'ㅎ', 'ㅎ'], ['input', 'insertReplacementText', '한', '한']])
  expect(await sent(page)).toBe('')
  await page.locator('#size').focus()
  expect(await sent(page)).toBe('한')
})

test('a syllable that grows without a composition comes before what is pasted, a shortcut and a click', async ({ page }) => {
  await open(page)
  const type = () => play(page, [['input', 'insertText', 'ㅎ', 'ㅎ'], ['input', 'insertReplacementText', '한', '한']])
  await type()
  await page.evaluate(() => window.demo.view.paste('x'))
  expect(await sent(page)).toBe('한x')
  await page.keyboard.press('Enter')
  await type()
  await page.keyboard.press('Control+c')
  expect(await sent(page)).toBe('한x\r한\x03')
  await type()
  await page.mouse.click(400, 300)
  expect(await sent(page)).toBe('한x\r한\x03한')
})

test('Korean: a syllable that the program echoes at once is never on the screen twice', async ({ page }) => {
  await page.goto('/package.html')
  await page.waitForFunction(() => window.yeoul)
  const same = await page.evaluate(async () => {
    const host = document.getElementById('terminal')!
    /** What is on the screen in the frame after ㄴ is typed behind 안, with an echo at once, or with one that came before the ㄴ. */
    const look = async (atOnce: boolean) => {
      const terminal = await window.yeoul.createTerminal(host, { cursorBlink: false } as never)
      terminal.write('$ ')
      const field = host.querySelector('textarea')!
      field.focus()
      const type = (inputType: string, data: string, value: string) => {
        field.value = value
        field.dispatchEvent(new InputEvent('input', { inputType, data, bubbles: true }))
      }
      const frame = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
      if (atOnce) {
        terminal.onData((data) => terminal.write(data))
        for (const [how, data] of [['insertText', 'ㅇ'], ['insertReplacementText', '아'], ['insertReplacementText', '안']] as const) type(how, data, data)
        type('insertText', 'ㄴ', '안ㄴ')
      } else {
        terminal.write('안')
        type('insertText', 'ㄴ', 'ㄴ')
      }
      await frame()
      const picture = [...host.querySelectorAll('canvas')].map((it) => it.toDataURL()).join()
      terminal.dispose()
      host.replaceChildren()
      return picture
    }
    return (await look(true)) === (await look(false))
  })
  expect(same).toBe(true)
})
