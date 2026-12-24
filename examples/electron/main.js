// A window with a shell. The part to take is `open`: output as bytes, in few messages, and no more of it than the page keeps up with.
import { homedir } from 'node:os'
import { fileURLToPath } from 'node:url'
import { app, BrowserWindow, ipcMain } from 'electron'
import { spawn } from 'node-pty'

/** Milliseconds to wait for more output, so that it goes in one message. */
const TOGETHER = 4
/** Bytes that the page may be behind before the program has to wait. */
const BEHIND = 1 << 20

const here = (file) => fileURLToPath(new URL(file, import.meta.url))

/** The shell of each page. */
const shells = new Map()

function open(page, cols, rows) {
  const windows = process.platform === 'win32'
  const file = windows ? 'powershell.exe' : (process.env.SHELL ?? '/bin/sh')
  const env = { ...process.env, TERM: 'xterm-256color', COLORTERM: 'truecolor' }
  // Without an encoding the output is bytes: a piece of it can end in the middle of a character.
  const pty = spawn(file, windows ? [] : ['-l'], { cols, rows, cwd: homedir(), env, encoding: null })
  const shell = { pty, behind: 0, paused: false }
  let pieces = []
  let timer
  const flush = () => {
    clearTimeout(timer)
    timer = undefined
    if (pieces.length > 0 && !page.isDestroyed()) page.send('output', Buffer.concat(pieces))
    pieces = []
  }
  pty.onData((data) => {
    const piece = Buffer.from(data)
    pieces.push(piece)
    shell.behind += piece.length
    if (shell.behind > BEHIND && !shell.paused) {
      shell.paused = true
      pty.pause()
    }
    timer ??= setTimeout(flush, TOGETHER)
  })
  pty.onExit(() => {
    flush()
    shells.delete(page.id)
    if (!page.isDestroyed()) page.send('exit')
  })
  page.once('destroyed', () => {
    if (shells.delete(page.id)) pty.kill()
  })
  shells.set(page.id, shell)
}

ipcMain.handle('open', (event, cols, rows) => open(event.sender, cols, rows))
ipcMain.on('write', (event, text) => shells.get(event.sender.id)?.pty.write(text))
ipcMain.on('resize', (event, cols, rows) => shells.get(event.sender.id)?.pty.resize(cols, rows))
ipcMain.on('acknowledge', (event, bytes) => {
  const shell = shells.get(event.sender.id)
  if (!shell) return
  shell.behind -= bytes
  if (shell.paused && shell.behind < BEHIND / 2) {
    shell.paused = false
    shell.pty.resume()
  }
})

function createWindow() {
  const window = new BrowserWindow({
    width: 900,
    height: 600,
    backgroundColor: '#101214',
    webPreferences: { preload: here('preload.cjs') },
  })
  // The page has a shell, so it goes nowhere else.
  window.webContents.on('will-navigate', (event) => event.preventDefault())
  window.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))
  void window.loadFile(here('index.html'))
}

// Not with `await`: Electron is only ready when this file is through.
void app.whenReady().then(createWindow)
app.on('activate', () => BrowserWindow.getAllWindows().length === 0 && createWindow())
app.on('window-all-closed', () => process.platform !== 'darwin' && app.quit())
