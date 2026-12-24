// A finger on a terminal in a page: up and down scrolls the page, and sideways is a drag with the mouse for the program.

/** `types`: a tap brings up the keyboard of a phone, and sideways does nothing. */
export function finger(host: HTMLElement, types: () => boolean): void {
  const inside = () => host.querySelector<HTMLElement>('.yeoul')
  host.style.touchAction = 'pan-y pinch-zoom'
  // The terminal would scroll itself.
  for (const name of ['touchstart', 'touchmove', 'touchend'] as const) host.addEventListener(name, (event) => event.stopPropagation(), { capture: true, passive: true })
  let from: { id: number; x: number; y: number; drags: boolean } | null = null
  const say = (type: string, x: number, y: number, buttons: number) =>
    (host.querySelector('canvas') ?? host).dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, button: 0, buttons }))
  host.addEventListener('pointerdown', (event) => {
    if (event.pointerType !== 'touch') return
    const root = inside()
    if (root) root.style.touchAction = 'pan-y pinch-zoom'
    // Without this a tap on a picture would bring up the keyboard.
    const field = host.querySelector('textarea')
    if (field) field.inputMode = types() ? '' : 'none'
    from = event.isPrimary ? { id: event.pointerId, x: event.clientX, y: event.clientY, drags: false } : null
  }, { capture: true }) // prettier-ignore
  host.addEventListener('pointermove', (event) => {
    if (event.pointerId !== from?.id || types()) return
    if (!from.drags) {
      if (Math.abs(event.clientX - from.x) < 6) return
      from.drags = true
      say('mousedown', from.x, from.y, 1)
    }
    say('mousemove', event.clientX, event.clientY, 1)
  })
  const end = (event: PointerEvent) => {
    if (event.pointerId !== from?.id) return
    if (from.drags) say('mouseup', event.clientX, event.clientY, 0)
    from = null
  }
  host.addEventListener('pointerup', end)
  host.addEventListener('pointercancel', end)
}
