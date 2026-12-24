// `yeoul/react`: the terminal as a component, for React 18 and later.

import { createElement, forwardRef, useEffect, useImperativeHandle, useRef, useState, type CSSProperties } from 'react'
import { mount, type Mounted, type TerminalProps as Props } from './mount'
import type { Terminal as Engine } from './terminal'

export type { Terminal as TerminalHandle, TerminalOptions } from './terminal'

export interface TerminalProps extends Props {
  id?: string
  className?: string
  /** The element needs a size. Without one of its own it is as large as its parent. */
  style?: CSSProperties
}

/** Its ref is the terminal, or null until the engine is there. */
export const Terminal = forwardRef<Engine | null, TerminalProps>(function Terminal({ id, className, style, ...props }, ref) {
  const parent = useRef<HTMLDivElement>(null)
  const mounted = useRef<Mounted | null>(null)
  const latest = useRef(props)
  const [terminal, setTerminal] = useState<Engine | null>(null)
  useImperativeHandle(ref, () => terminal as Engine, [terminal])
  // What the terminal gets of the props: `onReady` has to tell this component too.
  const given = (): Props => ({
    ...latest.current,
    onReady(now) {
      setTerminal(now)
      return latest.current.onReady?.(now)
    },
  })
  useEffect(() => {
    mounted.current = mount(parent.current!, given())
    return () => {
      mounted.current?.destroy()
      mounted.current = null
      setTerminal(null)
    }
  }, [])
  useEffect(() => {
    latest.current = props
    mounted.current?.update(given())
  })
  return createElement('div', { ref: parent, id, className, style: { width: '100%', height: '100%', ...style } })
})
