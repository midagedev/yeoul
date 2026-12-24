// For the tests of the package's wrappers: `window.react()` and `window.svelte()` show a terminal in #app and give a log.
import { StrictMode, createElement, createRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { mount } from 'svelte'
import { Terminal, type TerminalHandle } from 'yeoul/react'
import Component from './Terminal.svelte'

const app = document.getElementById('app')!

function react(): string[] {
  const log: string[] = []
  const ref = createRef<TerminalHandle>()
  function App() {
    const [fontSize, setSize] = useState(13)
    const [shown, setShown] = useState(true)
    Object.assign(window, { larger: () => setSize(26), hide: () => setShown(false), handle: () => ref.current })
    if (!shown) return null
    return createElement(Terminal, {
      ref,
      className: 'mine',
      options: { fontSize },
      onData: (text) => log.push(`data ${fontSize} ${text}`),
      onReady: (it) => {
        log.push('ready')
        Object.assign(window, { it })
        return () => log.push('left')
      },
    })
  }
  createRoot(app).render(createElement(StrictMode, null, createElement(App)))
  return log
}

function svelte(): string[] {
  const log: string[] = []
  mount(Component, { target: app, props: { log } })
  return log
}

Object.assign(window, { react, svelte })
