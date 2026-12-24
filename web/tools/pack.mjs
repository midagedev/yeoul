// node pack.mjs: the npm package in web/out/npm, for `npm pack` or `npm publish` there. The module has to be there already, see
// build-wasm.sh.
import { build } from 'esbuild'
import { execFileSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

const web = resolve(import.meta.dirname, '..')
const wasm = `${web}/out/yeoul.wasm`
const out = `${web}/out/npm`
if (!existsSync(wasm)) throw new Error('run web/tools/build-wasm.sh web/out/yeoul.wasm first')
rmSync(out, { recursive: true, force: true })
mkdirSync(out, { recursive: true })
await build({
  entryPoints: { index: `${web}/package/index.ts`, view: `${web}/view/src/index.ts` },
  outdir: out,
  bundle: true,
  splitting: true,
  format: 'esm',
  target: 'es2022',
  minify: true,
  loader: { '.wasm': 'binary' },
  logLevel: 'warning',
})
execFileSync(process.execPath, [`${web}/node_modules/typescript/bin/tsc`, '-p', `${web}/package`], { stdio: 'inherit' })
// With their endings, which Node's way to look for a module insists on.
for (const file of readdirSync(`${out}/types`, { recursive: true })) {
  if (!file.endsWith('.d.ts')) continue
  const path = join(out, 'types', file)
  writeFileSync(path, readFileSync(path, 'utf8').replace(/(from '|import\(")(\.\.?\/[\w./-]+?)(\.js)?(['"])/g, '$1$2.js$4'))
}
for (const file of ['package.json', 'README.md']) cpSync(`${web}/package/${file}`, `${out}/${file}`)
for (const file of ['LICENSE', 'LICENSE-UNICODE']) cpSync(`${web}/../${file}`, `${out}/${file}`)
cpSync(wasm, `${out}/yeoul.wasm`)
