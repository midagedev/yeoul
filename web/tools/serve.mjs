// node serve.mjs [PORT]: web/out on the loopback interface, for the tests.
import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join, normalize, resolve } from 'node:path'

const out = resolve(import.meta.dirname, '../out')
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm' }
createServer(async (request, response) => {
  const path = normalize(new URL(request.url, 'http://localhost').pathname)
  try {
    const body = await readFile(join(out, path === '/' ? 'index.html' : path))
    response.writeHead(200, { 'content-type': types[extname(path || '.html')] ?? 'text/html' }).end(body)
  } catch {
    response.writeHead(404).end()
  }
}).listen(Number(process.argv[2] ?? 8123), '127.0.0.1')
