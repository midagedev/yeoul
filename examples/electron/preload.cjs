const { contextBridge, ipcRenderer } = require('electron')

contextBridge.exposeInMainWorld('shell', {
  open: (cols, rows) => ipcRenderer.invoke('open', cols, rows),
  write: (text) => ipcRenderer.send('write', text),
  resize: (cols, rows) => ipcRenderer.send('resize', cols, rows),
  acknowledge: (bytes) => ipcRenderer.send('acknowledge', bytes),
  onOutput: (listener) => ipcRenderer.on('output', (_, bytes) => listener(bytes)),
  onExit: (listener) => ipcRenderer.on('exit', () => listener()),
})
