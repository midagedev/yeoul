// What the wrappers for frameworks share: a terminal that comes, changes and goes with an element of theirs.

import { createTerminal } from './index'
import type { Terminal, TerminalOptions } from './terminal'
import type { LinkEvent } from '../view/src/index'

export interface TerminalProps {
  /**
   * The theme, the font, the cursor and the scrollback can change later. The rest is only for when the terminal is made.
   */
  options?: TerminalOptions
  onData?(text: string): void
  onResize?(size: { cols: number; rows: number }): void
  onTitleChange?(title: string): void
  onBell?(): void
  onSelectionChange?(): void
  /** See `Terminal.onCopy`: `program` wants this on the clipboard, and nothing was done with it. */
  onCopy?(copy: { text: string; by: 'program' | 'key' }): void
  /** A hyperlink of the program was clicked. Nothing was opened. */
  onLink?(link: { uri: string; event: LinkEvent }): void
  /** The engine failed, or couldn't be loaded, such as for a content security policy. */
  onFailure?(error: unknown): void
  /** The terminal is there. The place to connect it to a program. What this returns runs before the terminal goes. */
  onReady?(terminal: Terminal): void | (() => void)
}

export interface Mounted {
  update(props: TerminalProps): void
  destroy(): void
}

function change(terminal: Terminal, old: TerminalOptions, now: TerminalOptions): void {
  // Compared by what is in it, as a new object may come with each render.
  if (now.theme && JSON.stringify(now.theme) !== JSON.stringify(old.theme)) terminal.setTheme(now.theme)
  const { fontFamily = old.fontFamily, fontSize = old.fontSize, lineHeight = old.lineHeight } = now
  if (fontFamily !== old.fontFamily || fontSize !== old.fontSize || lineHeight !== old.lineHeight) {
    terminal.setFont({ ...(fontFamily && { fontFamily }), ...(fontSize && { fontSize }), ...(lineHeight && { lineHeight }) })
  }
  const { cursorStyle = old.cursorStyle, cursorBlink = old.cursorBlink } = now
  if (cursorStyle !== old.cursorStyle || cursorBlink !== old.cursorBlink) {
    terminal.view.setCursor({ ...(cursorStyle && { cursorShape: cursorStyle }), ...(cursorBlink !== undefined && { cursorBlink }) })
  }
  if (now.scrollback !== undefined && now.scrollback !== old.scrollback) terminal.view.setScrollback(now.scrollback)
}

export function mount(parent: HTMLElement, props: TerminalProps): Mounted {
  let terminal: Terminal | undefined
  let leave: void | (() => void)
  let gone = false
  const made = props.options ?? {}
  createTerminal(null, made).then(
    (ready) => {
      // A framework may take the element away again before the engine is there. React does so on purpose while one develops.
      if (gone) return ready.dispose()
      terminal = ready
      ready.onData((text) => props.onData?.(text))
      ready.onResize((size) => props.onResize?.(size))
      ready.onTitleChange((title) => props.onTitleChange?.(title))
      ready.onBell(() => props.onBell?.())
      ready.onSelectionChange(() => props.onSelectionChange?.())
      ready.onCopy((copy) => props.onCopy?.(copy))
      ready.onLink((link) => props.onLink?.(link))
      ready.onFailure((error) => props.onFailure?.(error))
      change(ready, made, props.options ?? {})
      ready.open(parent)
      leave = props.onReady?.(ready)
    },
    (error: unknown) => {
      if (gone) return
      if (props.onFailure) props.onFailure(error)
      else reportError(error)
    },
  )
  return {
    update(next) {
      const old = props
      props = next
      if (terminal) change(terminal, old.options ?? {}, next.options ?? {})
    },
    destroy() {
      if (gone) return
      gone = true
      leave?.()
      terminal?.dispose()
    },
  }
}
