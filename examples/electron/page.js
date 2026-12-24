// With a bundler this is `from 'yeoul'`.
import { createTerminal } from './node_modules/yeoul/index.js'

const terminal = await createTerminal(document.getElementById('terminal'), {
  fontFamily: 'Menlo, Consolas, "DejaVu Sans Mono", monospace',
  fontSize: 13,
  scrollback: 10_000,
})
const { shell } = window
const link = terminal.connect({
  write: (text) => shell.write(text),
  resize: (cols, rows) => shell.resize(cols, rows),
  acknowledge: (bytes) => shell.acknowledge(bytes),
})
shell.onOutput((bytes) => link.output(bytes))
shell.onExit(() => window.close())
await shell.open(terminal.cols, terminal.rows)
terminal.onTitleChange((title) => (document.title = title))
terminal.focus()
