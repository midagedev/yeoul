// node check-abi.mjs FILE.wasm: whether a module has the interface of web/binding/ABI.md.
import { readFileSync } from 'node:fs'

const list = readFileSync(new URL('../binding/ABI.md', import.meta.url), 'utf8')
const wanted = [...list.matchAll(/^\| `(\w+)` \|/gm)].map((match) => match[1])
const module = new WebAssembly.Module(readFileSync(process.argv[2]))
const exports = WebAssembly.Module.exports(module).map((each) => each.name)
const imports = WebAssembly.Module.imports(module).map((each) => `${each.module}.${each.name}`)
const problems = [
  ...wanted.filter((name) => !exports.includes(name)).map((name) => `has no ${name}`),
  ...imports.filter((name) => name !== 'yeoul.panic').map((name) => `imports ${name}`),
]
const more = exports.filter((name) => !wanted.includes(name))
if (more.length) console.log(`also exports ${more.join(', ')}`)
for (const problem of problems) console.error(problem)
process.exit(problems.length ? 1 : 0)
