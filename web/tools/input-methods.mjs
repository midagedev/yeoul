// Real input methods on X11: ibus with hangul and mozc, keys by xdotool, in Chromium and WebKit. No input method takes part
// in Playwright's Firefox. `.github/workflows/input-methods.yml` sets it up. SEEN is a case without one right answer.
import { createRequire } from 'node:module'
import { execFileSync as run } from 'node:child_process'
const require = createRequire(process.cwd() + '/')
const pw = require('@playwright/test')
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const quiet = { stdio: 'ignore' }
const keys = async (list) => {
  for (const key of list) {
    if (key === 'CLICK') run('xdotool', ['mousemove', '600', '420', 'click', '1'], quiet)
    else run('xdotool', ['key', key], quiet)
    await wait(90)
  }
}
const cases = {
  hangul: [
    ['한글 and Enter', [...'gksrmf', 'Return'], '한글\r'],
    ['a space', [...'gksrmf', 'space', 'r', 'k', 'Return'], '한글 가\r'],
    ['a syllable that splits', [...'gksk', 'Return'], '하나\r'],
    ['Backspace takes a letter', [...'gks', 'BackSpace', 'Return'], '하\r'],
    ['Backspace after the syllable is done', [...'rksk', 'BackSpace', 'BackSpace', 'BackSpace', 'Return'], null],
    ['Control-C while composing', [...'gks', 'ctrl+c'], '한\x03'],
    ['an arrow while composing', [...'gks', 'Left', 'Return'], '한\x1b[D\r'],
    ['Escape while composing', [...'gks', 'Escape'], '한\x1b'],
    // WebKit gives 한한 here, in a plain text field too.
    ['a click while composing', [...'gks', 'CLICK', 'Return'], '한\r'],
    ['a digit and a mark', [...'gks', '1', 'period', 'Return'], '한1.\r'],
    ['Shift: ㄲ', ['shift+r', 'k', 'Return'], '까\r'],
  ],
  'mozc-jp': [
    ['kana and Enter twice', [...'nihongo', 'Return', 'Return'], 'にほんご\r'],
    ['converted', [...'nihongo', 'space', 'Return', 'Return'], '日本語\r'],
    ['Escape takes it back', [...'ka', 'Escape', 'Escape', 'Return'], null],
    ['Backspace inside', [...'kaki', 'BackSpace', 'Return', 'Return'], 'か\r'],
    ['two words', [...'nihon', 'space', ...'go', 'Return', 'Return'], null],
  ],
}
for (const name of ['chromium', 'webkit']) for (const engine of Object.keys(cases)) {
  const browser = await pw[name].launch({ headless: false, args: name === 'chromium' ? ['--ozone-platform=x11'] : [] })
  const page = await browser.newPage({ viewport: null })
  for (const [title, list, expected] of cases[engine]) {
    await page.goto('http://127.0.0.1:8123/?silent')
    await page.waitForFunction(() => window.demo)
    await page.evaluate(() => {
      window.log = []
      for (const type of ['keydown', 'compositionstart', 'compositionupdate', 'compositionend', 'input'])
        window.addEventListener(type, (e) => window.log.push(type === 'keydown' ? `k:${e.key}/${e.keyCode}` : `${type.replace('composition', '')}:${e.inputType ?? ''}:${e.data}`), true)
      window.demo.view.focus()
    })
    run('xdotool', ['mousemove', '600', '420', 'click', '1'], quiet)
    await wait(250)
    try { run('ibus', ['engine', engine], quiet) } catch (e) { console.log('ibus engine', String(e).slice(0, 100)) }
    await wait(250)
    await keys(list)
    await wait(400)
    const { sent, log } = await page.evaluate(() => ({ sent: window.demo.sent.join(''), log: window.log.join(' ') }))
    const verdict = expected === null ? 'SEEN' : sent === expected ? 'OK' : 'DIFFERENT'
    console.log(verdict, name, engine, `[${title}]`, JSON.stringify(sent), expected === null || sent === expected ? '' : `expected ${JSON.stringify(expected)}`)
    if (verdict !== 'OK') console.log('   ', log.slice(0, 900))
  }
  await browser.close()
}
