// Lines as a program wrote them, from the rows that the terminal made of them.

import { cellText, type Engine } from './engine'

/** Longer lines are cut, as each character of them can be looked at while the pointer moves. */
const MOST_ROWS = 64

/** A line. Rows count from the top of the screen, so those of the scrollback are negative. */
export interface Line {
  text: string
  /** The first of its rows. */
  row: number
  /** How many there are. */
  rows: number
  /** For each code unit of the text the cell that it is in, as `row * cols + column` from the first row. */
  cells: number[]
  cols: number
}

export function readLine(engine: Engine, row: number, cols: number): Line | null {
  let first = row
  while (first > row - MOST_ROWS && engine.read(first - 1)?.wrapped) first--
  let text = ''
  const cells: number[] = []
  let rows = 0
  for (;;) {
    const data = engine.read(first + rows)
    if (!data) break
    const width = data.cells.length - (data.pushed ? 1 : 0)
    for (let col = 0; col < width; col++) {
      const part = cellText(data, col)
      for (let unit = 0; unit < part.length; unit++) cells.push(rows * cols + col)
      text += part
    }
    rows++
    if (!data.wrapped || rows >= 2 * MOST_ROWS) break
  }
  if (rows === 0) return null
  const length = text.trimEnd().length
  cells.length = length
  return { text: text.slice(0, length), row: first, rows, cells, cols }
}
