// node cards.mjs [PORT]: the pictures that a link to the site or the repository shows, into docs, and the icon for a phone. First build.mjs,
// and serve.mjs with that port. docs/social.png is for GitHub, by hand: Settings, Social preview.
import { chromium } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const at = `http://127.0.0.1:${process.argv[2] ?? 8123}`
const web = resolve(import.meta.dirname, '..')
const browser = await chromium.launch({ args: process.platform === 'darwin' ? ['--use-angle=metal', '--enable-gpu'] : [] })
const open = async (width, height, path) => {
  const page = await browser.newPage({ viewport: { width, height } })
  await page.goto(at + path)
  return page
}
async function card(name, path, title, says, height, width) {
  const page = await open(width, height, path)
  await page.addStyleTag({
    content: `.scenes,header,.over p.small,.over #live,.over .line{display:none!important}.hero{min-height:0!important;height:${height}px!important}
.over h1{font-size:76px!important}.over{width:480px!important;bottom:56px!important}.over p{font-size:22px!important;line-height:1.45!important}
.name{font-size:34px;font-weight:700;color:#ff8a55;margin-bottom:18px}`,
  })
  await page.evaluate(([title, says]) => {
    const head = document.querySelector('.over h1')
    head.insertAdjacentHTML('beforebegin', '<div class="name"></div>')
    head.previousElementSibling.textContent = title
    head.parentElement.querySelector('h1 ~ p').textContent = says
  }, [title, says]) // prettier-ignore
  await page.waitForTimeout(3000)
  await page.screenshot({ path: `${web}/../docs/${name}.png` })
}
const english = 'One engine in Rust, with views for the web, Swift, Flutter, Android and Go'
async function korean() {
  const page = await open(1200, 630, '/robots.txt')
  await page.setContent(`<style>body{margin:0;box-sizing:border-box;height:630px;padding:60px 70px;background:#08090c;color:#f3f0ea;font-family:"Avenir Next","Apple SD Gothic Neo",sans-serif}
b{font-size:34px}h1{font-size:64px;line-height:1.1;letter-spacing:-.02em;margin:14px 0 44px}div{display:flex;gap:28px}p{flex:1;margin:0;font-size:26px;font-weight:600}
code{display:block;margin-top:14px;padding:44px 34px;border-radius:14px;background:#101216;border:1px solid #ffffff22;color:#fff;font:700 62px "Apple SD Gothic Neo",monospace}p:first-child code{color:#ff8a55}</style>
<b>yeoul 여울</b><h1>Korean input in web terminals:<br>what Safari and Tauri lose</h1><div><p>xterm.js gets, in Safari<code>ㅇㄴㅎ세요</code></p><p>yeoul gets, in Safari<code>안녕하세요</code></p></div>`)
  await page.screenshot({ path: `${web}/../docs/card-korean.png` })
}
async function words(name, title, tags) {
  const page = await open(1200, 630, '/robots.txt')
  await page.setContent(`<style>body{margin:0;box-sizing:border-box;height:630px;padding:64px 76px;background:radial-gradient(900px 500px at 100% 100%,#ff8a5526,#08090c00),#08090c;color:#f3f0ea;font-family:"Avenir Next","Apple SD Gothic Neo",sans-serif;display:flex;flex-direction:column}
b{font-size:34px;color:#ff8a55}h1{font-size:82px;line-height:1.1;letter-spacing:-.025em;margin:auto 0;word-break:keep-all}p{margin:0;font:26px Menlo,monospace;color:#a8acb5;white-space:pre}</style><b>yeoul 여울</b><h1>${title}</h1><p>${tags}</p>`)
  await page.screenshot({ path: `${web}/../docs/${name}.png` })
}
async function icon() {
  const page = await open(180, 180, '/robots.txt')
  // A phone rounds the corners itself.
  await page.setContent(`<style>body{margin:0}svg{display:block}</style>${readFileSync(`${web}/demo/icon.svg`, 'utf8').replace(' rx="14"', '')}`)
  await page.screenshot({ path: `${web}/demo/icon.png` })
}
await Promise.all([
  card('card', '/site.html', 'yeoul 여울', english, 630, 1200),
  card('social', '/site.html', 'yeoul 여울', english, 640, 1280),
  card('card-ko', '/ko.html', '여울 yeoul', '웹, Swift, Flutter, Android, Go 앱에 넣습니다', 630, 1200),
  korean(),
  words('card-hangul', 'Safari와 Tauri 터미널에서<br>한글이 깨지는 이유', 'ㅇㄴㅎ세요 → 안녕하세요'),
  words('card-play', 'Safari에서<br>같은 한글 키를 치면', 'xterm.js  ㅇㄴㅎ세요<br><br><span style="color:#ff8a55">yeoul     안녕하세요</span>'),
  words('card-hangul-ios', '시험은 다 통과했는데,<br>iOS 자판을 누르니', '값 → ㅂㅅ'),
  words('card-korean-ios', 'All tests passed. Then we<br>pressed the keys of iOS', '값 → ㅂㅅ'),
  words('card-xterm', 'An xterm.js alternative,<br>and when to stay', 'Korean input · many terminals · moving'),
  words('card-tauri', 'How to add a terminal<br>to a Tauri app', 'portable-pty · Channel · yeoul'),
  words('card-electron', 'How to add a terminal<br>to an Electron app', 'node-pty · preload · yeoul'),
  words('card-swiftui', 'A terminal view for<br>SwiftUI and AppKit', 'Swift package · macOS 14 · no web view'),
  icon(),
])
await browser.close()
