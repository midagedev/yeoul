// node build.mjs: puts the demo, the benchmark and the npm package into web/out. The module has to be there already, see build-wasm.sh. If
// yeoul-rustc.wasm is there too, the demo takes yeoul.wasm for Rattle's and offers both.
import { build } from 'esbuild'
import { createHash } from 'node:crypto'
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { compile } from 'svelte/compiler'
import { guides } from './guides.mjs'

const web = resolve(import.meta.dirname, '..')
const out = resolve(web, 'out')
mkdirSync(out, { recursive: true })
if (!existsSync(`${out}/yeoul.wasm`)) throw new Error('run web/tools/build-wasm.sh web/out/yeoul.wasm first')
const common = { bundle: true, format: 'esm', target: 'es2022', minify: true, logLevel: 'warning' }
const define = { TWO_COMPILERS: String(existsSync(`${out}/yeoul-rustc.wasm`)) }
await build({ ...common, define, entryPoints: [`${web}/demo/main.ts`], outfile: `${out}/main.js` })
// By itself, for its size.
await build({ ...common, entryPoints: [`${web}/view/src/index.ts`], outfile: `${out}/view.js` })
cpSync(`${web}/demo/index.html`, `${out}/index.html`)
// The site's first page. Where it is published it is index.html, and the demo is demo.html.
await build({ ...common, entryPoints: [`${web}/demo/site.ts`], outfile: `${out}/site.js` })
// In its own folder, as an old kind of script.
await build({ ...common, format: 'iife', entryPoints: [`${web}/demo/tea.worker.ts`], outfile: `${out}/tea.worker.js` })
for (const name of ['site', 'ko']) {
  const html = readFileSync(`${web}/demo/${name}.html`, 'utf8').replace('/* site.css */', () => readFileSync(`${web}/demo/site.css`, 'utf8'))
  // The questions, for search engines too, from the page's own text. And what this is.
  const plain = (text) => text.replace(/<[^>]*>/g, '').trim()
  const asks = [...html.matchAll(/<h3>([^<]*\?)<\/h3><p>(.*?)<\/p>/g)]
  if (asks.length < 6) throw new Error(`${name}.html has no questions`)
  const lang = html.match(/<html lang="(\w+)"/)[1]
  const url = html.match(/rel="canonical" href="([^"]*)"/)[1]
  const description = html.match(/name="description" content="([^"]*)"/)[1]
  const source = 'https://github.com/midagedev/yeoul'
  const data = [
    { '@type': 'WebSite', '@id': 'https://yeoul.midagedev.com/#site', url: 'https://yeoul.midagedev.com/', name: 'yeoul', alternateName: '여울' },
    {
      '@type': 'SoftwareSourceCode', name: 'yeoul', alternateName: '여울', url, description, codeRepository: source, license: 'https://opensource.org/license/mit',
      programmingLanguage: ['Rust', 'TypeScript', 'Swift', 'Dart', 'Kotlin', 'Go'], author: { '@type': 'Person', name: 'midagedev', url: 'https://github.com/midagedev' },
      sameAs: [source, 'https://www.npmjs.com/package/yeoul', 'https://crates.io/crates/yeoul', 'https://pub.dev/packages/yeoul'],
    },
    {
      '@type': 'FAQPage', '@id': `${url}#questions`, inLanguage: lang,
      mainEntity: asks.map(([, ask, answer]) => ({ '@type': 'Question', name: ask, acceptedAnswer: { '@type': 'Answer', text: plain(answer) } })),
    },
  ] // prettier-ignore
  const json = JSON.stringify({ '@context': 'https://schema.org', '@graph': data }).replaceAll('<', '\\u003c')
  writeFileSync(`${out}/${name}.html`, html.replace('<!-- structured data -->', () => `<script type="application/ld+json">${json}</script>`))
}
cpSync(`${web}/demo/robots.txt`, `${out}/robots.txt`)
// A public key, by which https://www.indexnow.org knows that who tells of a change has the site.
cpSync(`${web}/demo/indexnow.txt`, `${out}/indexnow.txt`)
guides(web, out)
// The npm package, and a page for its tests.
await import('./pack.mjs')
cpSync(`${web}/demo/package.html`, `${out}/package.html`)
await build({
  ...common,
  entryPoints: [`${web}/demo/frameworks.ts`],
  outfile: `${out}/frameworks.js`,
  // As an app would have it: from the package that was just made.
  alias: { 'yeoul/react': `${out}/npm/react.js`, 'yeoul/svelte': `${out}/npm/svelte.js` },
  define: { 'process.env.NODE_ENV': '"development"' },
  conditions: ['browser'],
  plugins: [
    {
      name: 'svelte',
      setup: ({ onLoad }) =>
        onLoad({ filter: /\.svelte$/ }, ({ path }) => ({
          contents: compile(readFileSync(path, 'utf8'), { filename: path, generate: 'client' }).js.code,
        })),
    },
  ],
})
for (const name of ['korean', 'play']) await build({ ...common, entryPoints: [`${web}/demo/${name}.ts`], outfile: `${out}/${name}.js`, alias: { yeoul: `${out}/npm/index.js` } })
cpSync(`${web}/node_modules/@xterm/xterm/css/xterm.css`, `${out}/xterm.css`)
cpSync(`${web}/demo/frameworks.html`, `${out}/frameworks.html`)
for (const file of readdirSync(`${web}/../docs`)) if (/^card.*\.png$/.test(file)) cpSync(`${web}/../docs/${file}`, `${out}/${file}`)
for (const name of ['icon.svg', 'icon.png']) cpSync(`${web}/demo/${name}`, `${out}/${name}`)
if (existsSync(`${web}/bench/compare.ts`)) {
  await build({ ...common, entryPoints: [`${web}/bench/compare.ts`], outfile: `${out}/compare.js` })
  await build({ ...common, entryPoints: [`${web}/bench/many.ts`], outfile: `${out}/many.js` })
  // By itself too.
  await build({ ...common, entryPoints: [`${web}/node_modules/@xterm/xterm/lib/xterm.mjs`], outfile: `${out}/xterm.js` })
  cpSync(`${web}/bench/compare.html`, `${out}/compare.html`)
  cpSync(`${web}/bench/many.html`, `${out}/many.html`)
  cpSync(`${web}/node_modules/@xterm/xterm/css/xterm.css`, `${out}/xterm.css`)
}
// A browser keeps a script for a while, and would run the one from before in a page that is new. So the address has what is in it.
for (const file of readdirSync(out).filter((name) => name.endsWith('.html'))) {
  const html = readFileSync(`${out}/${file}`, 'utf8')
  const marked = html.replace(/(<script type="module" src=")([\w.-]+\.js)(")/g, (all, before, name, after) =>
    existsSync(`${out}/${name}`) ? `${before}${name}?${createHash('sha256').update(readFileSync(`${out}/${name}`)).digest('hex').slice(0, 10)}${after}` : all)
  if (marked !== html) writeFileSync(`${out}/${file}`, marked)
}
