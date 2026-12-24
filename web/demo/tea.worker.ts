// A program of Go in a worker: its standard input and output are messages. To end it, end the worker.
declare const Go: new () => { env: Record<string, string>; argv: string[]; importObject: WebAssembly.Imports; run(it: WebAssembly.Instance): Promise<void> }
declare function importScripts(...urls: string[]): void
type Done = (error: Error | null, count?: number) => void

const post = (it: unknown, move: Transferable[] = []) => (postMessage as (it: unknown, move: Transferable[]) => void)(it, move)
let typed = new Uint8Array()
let waiting: (() => void) | null = null
const fail = (...all: unknown[]) => (all.at(-1) as Done)(Object.assign(new Error('not here'), { code: 'ENOSYS' }))

/** As the driver of a terminal does that isn't in raw mode, which is what Bubble Tea takes this for: a line feed also returns. */
function print(bytes: Uint8Array): number {
  let feeds = 0
  for (const byte of bytes) if (byte === 10) feeds++
  const out = new Uint8Array(bytes.length + feeds)
  let at = 0
  for (const byte of bytes) {
    if (byte === 10) out[at++] = 13
    out[at++] = byte
  }
  post(out, [out.buffer])
  return bytes.length
}
const known: Record<string, unknown> = {
  constants: { O_WRONLY: -1, O_RDWR: -1, O_CREAT: -1, O_TRUNC: -1, O_APPEND: -1, O_EXCL: -1, O_DIRECTORY: -1 },
  writeSync: (_: number, bytes: Uint8Array) => print(bytes),
  write: (_: number, bytes: Uint8Array, offset: number, length: number, __: null, done: Done) => done(null, print(bytes.subarray(offset, offset + length))),
  fsync: (_: number, done: Done) => done(null),
  read(_: number, into: Uint8Array, offset: number, length: number, __: null, done: Done) {
    const take = () => {
      const count = Math.min(length, typed.length)
      into.set(typed.subarray(0, count), offset)
      typed = typed.slice(count)
      waiting = null
      done(null, count)
    }
    if (typed.length) take()
    else waiting = take
  },
}
;(globalThis as unknown as { fs: unknown }).fs = new Proxy(known, { get: (all, name: string) => all[name] ?? fail })

onmessage = async ({ data }: MessageEvent) => {
  if (typeof data === 'string') {
    const more = new TextEncoder().encode(data)
    const all = new Uint8Array(typed.length + more.length)
    all.set(typed)
    all.set(more, typed.length)
    typed = all
    waiting?.()
    return
  }
  try {
    importScripts(new URL('wasm_exec.js', data.url).href)
    const go = new Go()
    go.env = { TERM: 'xterm-256color', COLORTERM: 'truecolor', TTY_FORCE: '1', COLUMNS: String(data.cols), LINES: String(data.rows), HOME: '/' }
    // Not instantiateStreaming, for servers that don't know the type.
    const { instance } = await WebAssembly.instantiate(await (await fetch(data.url)).arrayBuffer(), go.importObject)
    post('started')
    await go.run(instance)
    post('ended')
  } catch (error) {
    post(`failed: ${error}`)
  }
}
