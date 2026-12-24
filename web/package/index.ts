// `yeoul`: the terminal with its engine in it, so that there is no file that a bundler, a scheme or `file:` could fail to serve.

import bytes from '../out/yeoul.wasm'
import type { EngineModule } from '../view/src/index'
import { Terminal, type TerminalOptions } from './terminal'

export type { Disposable, Event, Host, TerminalOptions } from './terminal'
export type { LinkEvent, LinkProvider, Settings, Theme } from '../view/src/index'
export type { Terminal } from './terminal'

let module: Promise<EngineModule> | undefined

/** The engine, compiled once for all terminals. A page can call it early. */
export function loadModule(): Promise<EngineModule> {
  // As a promise that failed would stay, the next call tries again.
  return (module ??= WebAssembly.compile(bytes as BufferSource).catch((error: unknown) => {
    module = undefined
    throw error
  }))
}

/** A terminal in `parent`, which has to have a size, or in none yet: then `open` puts it there. */
export async function createTerminal(parent: HTMLElement | null, options?: TerminalOptions): Promise<Terminal> {
  const terminal = new Terminal(await loadModule(), options)
  if (parent) terminal.open(parent)
  return terminal
}
