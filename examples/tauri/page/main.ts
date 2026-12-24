import { Channel, invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { createTerminal } from 'yeoul'

const terminal = await createTerminal(document.getElementById('terminal')!, {
  fontFamily: 'Menlo, Consolas, "DejaVu Sans Mono", monospace',
  fontSize: 13,
  scrollback: 10_000,
})

const output = new Channel<ArrayBuffer>()
const id = await invoke<number>('open', { cols: terminal.cols, rows: terminal.rows, output })
const link = terminal.connect({
  write: (text) => void invoke('write', { id, text }),
  resize: (cols, rows) => void invoke('resize', { id, cols, rows }),
  acknowledge: (bytes) => void invoke('acknowledge', { id, bytes }),
})
output.onmessage = (bytes) => {
  // Nothing in it: the program ended.
  if (bytes.byteLength) link.output(bytes)
  else void getCurrentWindow().close()
}
terminal.onTitleChange((title) => (document.title = title))
terminal.focus()
