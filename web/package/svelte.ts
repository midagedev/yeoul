// `yeoul/svelte`: the terminal as an action, for Svelte 4 and 5: `<div use:terminal={{ onData }}></div>`. It needs nothing of
// Svelte, so it also works wherever else something is called with an element, and again when it goes.

import { mount, type TerminalProps } from './mount'

export type { Terminal, TerminalOptions } from './terminal'
export type { TerminalProps } from './mount'

export function terminal(node: HTMLElement, props: TerminalProps = {}): { update(props?: TerminalProps): void; destroy(): void } {
  const mounted = mount(node, props)
  return { update: (next = {}) => mounted.update(next), destroy: () => mounted.destroy() }
}
