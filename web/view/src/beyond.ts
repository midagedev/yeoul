// Rows above and below the screen, for a page that has room for more of them while one reads in the scrollback. The terminal keeps
// its size, so its program hears nothing of that. They lie outside the element and take no room there.

import type { Engine } from './engine'
import { Painter, type Overlay } from './paint'

class Edge {
  readonly canvas = document.createElement('canvas')
  readonly #painter: Painter
  #font = ''

  constructor(like: Painter, inMemory: boolean) {
    this.canvas.className = 'yeoul-beyond'
    this.canvas.setAttribute('aria-hidden', 'true')
    this.canvas.style.cssText = 'position:absolute;display:none'
    this.#painter = new Painter(this.canvas.getContext('2d', { alpha: false, willReadFrequently: inMemory })!, like.metrics, like.colors)
  }

  /** `first` is the line of its first row as `Engine.read` counts them. */
  draw(like: Painter, engine: Engine, first: number, rows: number, cols: number, place: { x: number; y: number }, ratio: number, over: (line: number, cols: number) => Overlay): void {
    const { canvas } = this
    canvas.style.display = rows > 0 ? 'block' : 'none'
    if (rows <= 0) return
    const { cellWidth, cellHeight, fonts } = like.metrics
    const [width, height] = [cols * cellWidth, rows * cellHeight]
    Object.assign(this.#painter, { metrics: like.metrics, colors: like.colors, palette: like.palette, least: like.least, boldIsBright: like.boldIsBright })
    if (canvas.width !== width || canvas.height !== height || this.#font !== fonts.join()) {
      canvas.width = width
      canvas.height = height
      this.#font = fonts.join()
      this.#painter.forget()
    }
    Object.assign(canvas.style, { width: `${width / ratio}px`, height: `${height / ratio}px`, left: `${place.x}px`, top: `${place.y}px` })
    for (let at = 0; at < rows; at++) {
      const row = engine.read(first + at)
      if (row) this.#painter.row(at, row, over(first + at, row.cells.length))
    }
  }
}

export class Beyond {
  readonly above: number
  readonly below: number
  readonly #edges: [Edge, Edge]

  /** `inMemory` is `Settings.canvasInMemory`: text of the GPU isn't quite that of the processor, and these rows join those of the screen. */
  constructor(root: HTMLElement, like: Painter, above: number, below: number, inMemory: boolean) {
    this.above = above
    this.below = below
    this.#edges = [new Edge(like, inMemory), new Edge(like, inMemory)]
    root.append(...this.#edges.map((edge) => edge.canvas))
  }

  /** How many there are: none below the last row, and none above the first. */
  rows({ rows, history, offset }: { rows: number; history: number; offset: number }): [number, number] {
    return offset ? [Math.min(this.above, history - offset), Math.min(this.below, offset, rows)] : [0, 0]
  }

  draw(like: Painter, engine: Engine, info: { cols: number; rows: number; history: number; offset: number }, { x, y }: { x: number; y: number }, ratio: number, over: (line: number, cols: number) => Overlay): void {
    const [above, below] = this.rows(info)
    const high = like.metrics.cellHeight / ratio
    this.#edges[0].draw(like, engine, -info.offset - above, above, info.cols, { x, y: y - above * high }, ratio, over)
    this.#edges[1].draw(like, engine, info.rows - info.offset, below, info.cols, { x, y: y + info.rows * high }, ratio, over)
  }

  remove(): void {
    for (const { canvas } of this.#edges) canvas.remove()
  }
}
