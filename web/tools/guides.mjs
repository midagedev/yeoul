// The guides of web/demo/guides as pages, and what search engines ask for: the sitemap, and the page for addresses that there aren't. Each
// guide starts with a comment that has its title and the rest in JSON.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'

const site = 'https://yeoul.midagedev.com/'
const source = 'https://github.com/midagedev/yeoul'
const escape = (text) => text.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;')
const words = {
  en: { home: './', install: 'Install', demo: 'Demo', more: 'More guides', first: 'yeoul: a terminal for your app', copied: 'Copied', licence: 'MIT licence.' },
  ko: { home: 'ko.html', install: '설치', demo: '데모', more: '다른 안내', first: '여울: 앱에 넣는 터미널', copied: '복사됨', licence: 'MIT 라이선스.' },
}

export function guides(web, out) {
  const css = ['site', 'guide'].map((name) => readFileSync(`${web}/demo/${name}.css`, 'utf8')).join('')
  const all = readdirSync(`${web}/demo/guides`).filter((file) => file.endsWith('.html')).sort().map((file) => {
    const [, about, body] = readFileSync(`${web}/demo/guides/${file}`, 'utf8').match(/^<!--(\{.*?\})-->\n(.*)$/s)
    return { ...JSON.parse(about), body, name: file.slice(0, -5) }
  }) // prettier-ignore
  const fix = readFileSync(`${web}/demo/xterm-korean.js`, 'utf8').trim().replace('export ', '')
  for (const it of all) {
    const say = words[it.lang]
    const url = `${site}${it.name}.html`
    const other = all.find(({ name }) => name === it.other)
    const pair = other ? [it, other].sort((a, b) => a.lang.localeCompare(b.lang)) : []
    const image = `${site}${it.card}.png`
    const data = {
      '@context': 'https://schema.org',
      '@graph': [
        {
          '@type': 'TechArticle', '@id': `${url}#article`, headline: it.title, description: it.description, url, mainEntityOfPage: url, image, inLanguage: it.lang,
          datePublished: it.date, dateModified: it.changed, author: { '@type': 'Person', name: 'midagedev', url: 'https://github.com/midagedev' },
          about: { '@type': 'SoftwareSourceCode', name: 'yeoul', alternateName: '여울', codeRepository: source },
        },
        {
          '@type': 'BreadcrumbList',
          itemListElement: [
            { '@type': 'ListItem', position: 1, name: 'yeoul', item: new URL(say.home, site).href },
            { '@type': 'ListItem', position: 2, name: it.short, item: url },
          ],
        },
      ],
    } // prettier-ignore
    const head = `<!doctype html>
<html lang="${it.lang}">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>${escape(it.title)}</title>
<meta name="description" content="${escape(it.description)}">
<link rel="canonical" href="${url}">
${pair.map(({ lang, name }) => `<link rel="alternate" hreflang="${lang}" href="${site}${name}.html">\n`).join('')}<meta property="og:title" content="${escape(it.shown)}">
<meta property="og:description" content="${escape(it.description)}">
<meta property="og:type" content="article">
<meta property="og:url" content="${url}">
<meta property="og:site_name" content="yeoul">
<meta property="og:locale" content="${it.lang === 'ko' ? 'ko_KR' : 'en_US'}">
<meta property="og:image" content="${image}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="${escape(it.alt)}">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="icon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="icon.png">
<meta name="theme-color" content="#08090c">
${it.script ? '<link rel="stylesheet" href="xterm.css">\n' : ''}<style>${css}</style>
<script type="application/ld+json">${JSON.stringify(data).replaceAll('<', '\\u003c')}</script>
<header><a href="${say.home}">yeoul</a><a href="${say.home}#install">${say.install}</a>${other ? `<a href="${other.name}.html" lang="${other.lang}" hreflang="${other.lang}">${other.lang === 'ko' ? '한국어' : 'English'}</a>` : ''}<a href="${source}">GitHub</a></header>
<main><article>
`
    const rest = all.filter(({ name, other }) => name !== it.name && !(name === it.other && other === it.name))
    const list = rest.map(({ name, title, lang }) => `<li><a href="${name}.html"${lang === it.lang ? '' : ` lang="${lang}" hreflang="${lang}"`}>${escape(title)}</a></li>`)
    const foot = `
<nav class="more"><h2>${say.more}</h2><ul><li><a href="${say.home}">${say.first}</a></li>${list.join('')}</ul></nav>
</article></main>
<footer><span>yeoul · 여울. ${say.licence}</span><a href="${source}">GitHub</a><a href="demo.html">${say.demo}</a></footer>
<script type="module">for (const button of document.querySelectorAll('[data-copy]')) button.dataset.says = button.textContent, button.addEventListener('click', async () => {
  await navigator.clipboard.writeText(document.getElementById(button.dataset.copy).textContent)
  button.textContent = '${say.copied}'
  setTimeout(() => (button.textContent = button.dataset.says), 1500)
})</script>
${it.script ? `<script type="module" src="${it.script}"></script>\n` : ''}</html>
`
    const body = it.body.replace('<!-- xterm-korean.js -->', () => fix.replaceAll('&', '&amp;').replaceAll('<', '&lt;')).replace(/<table class="numbers">.*?<\/table>/gs, (table) => `<div class="scroll">${table}</div>`)
    writeFileSync(`${out}/${it.name}.html`, head + body.trim() + foot)
  }

  const home = [{ lang: 'en', address: '' }, { lang: 'ko', address: 'ko.html' }]
  const entry = (address, group, changed) =>
    `  <url><loc>${site}${address}</loc>${changed ? `<lastmod>${changed}</lastmod>` : ''}${group.map((it) => `<xhtml:link rel="alternate" hreflang="${it.lang}" href="${site}${it.address}"/>`).join('')}</url>\n`
  const entries = home.map((it) => entry(it.address, home))
  for (const it of all) {
    const group = all.filter(({ name }) => it.other && (name === it.name || name === it.other)).map(({ lang, name }) => ({ lang, address: `${name}.html` }))
    entries.push(entry(`${it.name}.html`, group, it.changed))
  }
  entries.push(entry('demo.html', []))
  const spaces = 'xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml"'
  writeFileSync(`${out}/sitemap.xml`, `<?xml version="1.0" encoding="UTF-8"?>\n<urlset ${spaces}>\n${entries.join('')}</urlset>\n`)

  // It is shown at any address, so its links start at the root.
  writeFileSync(`${out}/404.html`, `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<meta name="robots" content="noindex">
<title>There is no such page: yeoul</title>
<link rel="icon" href="/icon.svg" type="image/svg+xml">
<style>${css}</style>
<header><a href="/">yeoul</a><a href="/ko.html" lang="ko" hreflang="ko">한국어</a><a href="${source}">GitHub</a></header>
<main><article><h1>There is no such page</h1><p lang="ko">없는 페이지입니다.</p>
<nav class="more"><ul><li><a href="/">${words.en.first}</a></li>${all.map(({ name, title, lang }) => `<li><a href="/${name}.html" lang="${lang}">${escape(title)}</a></li>`).join('')}</ul></nav></article></main>
</html>
`)
}
