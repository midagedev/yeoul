// xterm.js 6.0.0, once after term.open(...): sends what changed in the field when Safari or iOS replaces a syllable.
export function fixKorean(term) {
  const field = term.textarea
  const hangul = /[\u3131-\u318e\uac00-\ud7a3]$/
  let before = field.value
  term.element.addEventListener('input', (event) => {
    const [old, now] = [[...before], [...field.value]]
    // With composition events, as in Chrome, xterm.js does it right.
    if (!event.isComposing && hangul.test(event.data ?? before)) {
      event.stopPropagation()
      let same = 0
      while (same < old.length && old[same] === now[same]) same++
      const data = '\x7f'.repeat(old.length - same) + now.slice(same).join('')
      if (data) term.input(data)
    }
    before = field.value
  }, true)
  term.attachCustomKeyEventHandler((event) => {
    // Enter empties the field.
    setTimeout(() => (before = field.value))
    return !hangul.test(event.key)
  })
}
