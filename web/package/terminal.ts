// The view with the names that xterm.js has, for an app that has a terminal in a web view: Electron, Tauri, Wails. What they
// share is that the program runs elsewhere, and that its output comes in messages. `connect` is for that.

import { TerminalView, type EngineModule, type Handlers, type LinkEvent, type LinkProvider, type Settings, type Theme } from '../view/src/index'

export interface Disposable {
  dispose(): void
}

export type Event<T> = (listener: (value: T) => void) => Disposable

export interface TerminalOptions {
  cols?: number
  rows?: number
  /** Rows above the screen that are kept. */
  scrollback?: number
  /** A CSS font family, and its size in CSS pixels. */
  fontFamily?: string
  fontSize?: number
  lineHeight?: number
  theme?: Theme
  cursorStyle?: 'block' | 'underline' | 'bar'
  cursorBlink?: boolean
  drawBoldTextInBrightColors?: boolean
  minimumContrastRatio?: number
  macOptionIsMeta?: boolean
  screenReaderMode?: boolean
  /** The terminal takes the size of its element, also when that changes. True if nothing is said. */
  autoFit?: boolean
  /** What only the view knows. */
  view?: Partial<Settings>
}

/** The side where the program runs. */
export interface Host {
  /** What the program gets: keys, pastes, mouse reports and answers. */
  write(data: string): void
  /** Now, if the terminal is open, and each time the size changes. */
  resize?(cols: number, rows: number): void
  /**
   * So many bytes of output are done, since the last time. A host that has sent more than it was told of should stop to read from
   * the program, or a fast one fills the memory with messages. It is told after each 64 KiB and when there is nothing more.
   */
  acknowledge?(bytes: number): void
}

const ACKNOWLEDGE = 65536

/** The handlers of one event. */
class Emitter<T> {
  readonly #listeners = new Set<{ run: (value: T) => void }>()

  readonly event: Event<T> = (run) => {
    // An object of its own for each, as the same function may be there twice.
    const listener = { run }
    this.#listeners.add(listener)
    return { dispose: () => void this.#listeners.delete(listener) }
  }

  fire(value: T): void {
    for (const { run } of [...this.#listeners]) run(value)
  }

  clear(): void {
    this.#listeners.clear()
  }
}

/** The options that the view calls something else, or that it has too. */
function settings(options: TerminalOptions): Partial<Settings> {
  const all: Partial<Settings> = {
    cols: options.cols,
    rows: options.rows,
    scrollback: options.scrollback,
    fontFamily: options.fontFamily,
    fontSize: options.fontSize,
    lineHeight: options.lineHeight,
    theme: options.theme,
    cursorShape: options.cursorStyle,
    cursorBlink: options.cursorBlink,
    boldIsBright: options.drawBoldTextInBrightColors,
    contrast: options.minimumContrastRatio,
    optionIsMeta: options.macOptionIsMeta,
    screenReader: options.screenReaderMode,
    ...options.view,
  }
  // The view takes a setting that is undefined for one.
  return Object.fromEntries(Object.entries(all).filter(([, value]) => value !== undefined))
}

export class Terminal {
  /** All that this class has no name for. */
  readonly view: TerminalView
  readonly #autoFit: boolean
  readonly #data = new Emitter<string>()
  readonly #resize = new Emitter<{ cols: number; rows: number }>()
  readonly #title = new Emitter<string>()
  readonly #bell = new Emitter<void>()
  readonly #selection = new Emitter<void>()
  readonly #copy = new Emitter<{ text: string; by: 'program' | 'key' }>()
  readonly #link = new Emitter<{ uri: string; event: LinkEvent }>()
  readonly #failure = new Emitter<unknown>()
  #key: ((event: KeyboardEvent) => boolean) | null = null
  #observer: ResizeObserver | null = null

  constructor(module: EngineModule, options: TerminalOptions = {}) {
    this.#autoFit = options.autoFit ?? true
    const handlers: Handlers = {
      data: (text) => this.#data.fire(text),
      resize: (cols, rows) => this.#resize.fire({ cols, rows }),
      title: (title) => this.#title.fire(title),
      bell: () => this.#bell.fire(),
      selection: () => this.#selection.fire(),
      copy: (text, by) => {
        // The person asked for this one. What a program wants on the clipboard is for the app to decide.
        if (by === 'key') void navigator.clipboard?.writeText(text).catch(() => {})
        this.#copy.fire({ text, by })
      },
      hyperlink: (uri, event) => this.#link.fire({ uri, event }),
      key: (event) => this.#key?.(event) ?? true,
      failure: (error) => this.#failure.fire(error),
    }
    this.view = new TerminalView(module, settings(options), handlers)
  }

  readonly onData = this.#data.event
  readonly onResize = this.#resize.event
  readonly onTitleChange = this.#title.event
  readonly onBell = this.#bell.event
  readonly onSelectionChange = this.#selection.event
  /** `key`: the selection, which is on the clipboard then. `program`: by OSC 52, and nothing was done with it. */
  readonly onCopy = this.#copy.event
  /** A hyperlink of the program (OSC 8) was clicked. Nothing about its target was checked, and nothing was opened. */
  readonly onLink = this.#link.event
  /** The engine failed. The terminal goes on with an empty screen. */
  readonly onFailure = this.#failure.event

  get cols(): number {
    return this.view.cols
  }

  get rows(): number {
    return this.view.rows
  }

  get element(): HTMLElement {
    return this.view.element
  }

  open(parent: HTMLElement): void {
    parent.append(this.view.element)
    this.#observer?.disconnect()
    this.#observer = null
    if (!this.#autoFit) return
    this.#observer = new ResizeObserver(() => this.view.fit())
    this.#observer.observe(parent)
    this.view.fit()
  }

  /** Output of the program. `done` runs when the terminal has it, which is before this returns. */
  write(data: Uint8Array | string, done?: () => void): void {
    this.view.write(data)
    done?.()
  }

  writeln(data: string): void {
    this.view.write(`${data}\r\n`)
  }

  /** Keys, answers and the size go to `host`. The host's side calls `output` with what the program printed. */
  connect(host: Host): Disposable & { output(data: Uint8Array | ArrayBuffer | number[]): void } {
    let open = true
    let done = 0
    let timer: ReturnType<typeof setTimeout> | undefined
    const tell = () => {
      clearTimeout(timer)
      timer = undefined
      const bytes = done
      done = 0
      if (open && bytes) host.acknowledge?.(bytes)
    }
    const events = [this.onData((text) => host.write(text)), this.onResize(({ cols, rows }) => host.resize?.(cols, rows))]
    host.resize?.(this.cols, this.rows)
    return {
      output: (data) => {
        if (!open) return
        const bytes = data instanceof Uint8Array ? data : new Uint8Array(data)
        this.view.write(bytes)
        done += bytes.length
        if (done >= ACKNOWLEDGE) tell()
        else timer ??= setTimeout(tell)
      },
      dispose: () => {
        open = false
        clearTimeout(timer)
        for (const event of events) event.dispose()
      },
    }
  }

  fit(): void {
    this.view.fit()
  }

  resize(cols: number, rows: number): void {
    this.view.resize(cols, rows)
  }

  focus(): void {
    this.view.focus()
  }

  blur(): void {
    this.view.blur()
  }

  paste(text: string): void {
    this.view.paste(text)
  }

  reset(): void {
    this.view.reset()
  }

  setTheme(theme: Theme): void {
    this.view.setTheme(theme)
  }

  setFont(font: { fontFamily?: string; fontSize?: number; lineHeight?: number }): void {
    this.view.setFont(font)
    if (this.#observer) this.view.fit()
  }

  hasSelection(): boolean {
    return this.view.hasSelection
  }

  getSelection(): string {
    return this.view.selectedText()
  }

  clearSelection(): void {
    this.view.clearSelection()
  }

  selectAll(): void {
    this.view.selectAll()
  }

  /**
   * Selects the next place of a text and moves there: an older one, unless `backwards` is false. False if there is none. Call it again
   * with the same text for the next one.
   */
  find(text: string, options?: { backwards?: boolean; matchCase?: boolean }): boolean {
    return this.view.find(text, options)
  }

  /** Down, or up if there is a minus. */
  scrollLines(rows: number): void {
    this.view.scrollBy(rows)
  }

  scrollToBottom(): void {
    this.view.scrollToBottom()
  }

  /** False leaves the key to the page. */
  attachCustomKeyEventHandler(handler: (event: KeyboardEvent) => boolean): void {
    this.#key = handler
  }

  /** Finds links in the output, for a click on them. */
  registerLinks(provider: LinkProvider): Disposable {
    return { dispose: this.view.addLinks(provider) }
  }

  dispose(): void {
    this.#observer?.disconnect()
    this.#observer = null
    this.view.dispose()
    const all = [this.#data, this.#resize, this.#title, this.#bell, this.#selection, this.#copy, this.#link, this.#failure]
    for (const emitter of all) emitter.clear()
  }
}
