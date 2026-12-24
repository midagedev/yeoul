// node build.mjs: puts the demo, the benchmark and the npm package into web/out. The module has to be there already, see build-wasm.sh. If
// yeoul-rustc.wasm is there too, the demo takes yeoul.wasm for Rattle's and offers both.
import { build } from 'esbuild'
import { cpSync, existsSync, mkdirSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { compile } from 'svelte/compiler'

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
cpSync(`${web}/demo/site.html`, `${out}/site.html`)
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
await build({ ...common, entryPoints: [`${web}/demo/korean.ts`], outfile: `${out}/korean.js`, alias: { yeoul: `${out}/npm/index.js` } })
cpSync(`${web}/demo/korean.html`, `${out}/korean.html`)
cpSync(`${web}/node_modules/@xterm/xterm/css/xterm.css`, `${out}/xterm.css`)
cpSync(`${web}/demo/frameworks.html`, `${out}/frameworks.html`)
cpSync(`${web}/../docs/card.png`, `${out}/card.png`)
if (existsSync(`${web}/bench/compare.ts`)) {
  await build({ ...common, entryPoints: [`${web}/bench/compare.ts`], outfile: `${out}/compare.js` })
  await build({ ...common, entryPoints: [`${web}/bench/many.ts`], outfile: `${out}/many.js` })
  // By itself too.
  await build({ ...common, entryPoints: [`${web}/node_modules/@xterm/xterm/lib/xterm.mjs`], outfile: `${out}/xterm.js` })
  cpSync(`${web}/bench/compare.html`, `${out}/compare.html`)
  cpSync(`${web}/bench/many.html`, `${out}/many.html`)
  cpSync(`${web}/node_modules/@xterm/xterm/css/xterm.css`, `${out}/xterm.css`)
}
