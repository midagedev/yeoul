// The hidden text field that text comes from, and how it gets to the program once.
//
// Input methods and browsers disagree about nearly everything here: whether `keydown` comes before or after
// `compositionend`, whether an `input` follows it, what `data` holds, whether there are composition events at all, and
// whether a character that is already in the field is replaced later on. What they agree on is what is in the field. So
// the field is the only source of text:
//
// - `#sent` is the part of the field's value that the program has.
// - `#flush` sends what is different: a DEL for each character that is gone, and the characters that are new.
//
// Text is sent once because after `#flush` both are the same, whichever events come after it and however often. While
// something is being composed, the difference isn't sent but shown at the cursor.
//
// The Korean input methods of Apple's web views tell about no composition. They type a letter, and replace it while the
// syllable grows. So the last letter of the field counts as being composed when it came that way, see `#grows`.
//
// The keys that type nothing (Enter, arrows, Ctrl with a letter) go another way, see `keys.ts`. One of them in the middle
// of a composition sends the composition first, as it is.

export interface InputHandlers {
  /** Text or a key for the program. */
  send(data: string): void
  /** What is being composed, to show at the cursor. `sent` is a composition that the program was just given. */
  draft(text: string, sent: string): void
  /** Gives the bytes of a key, or 'text' if the browser should type it, or 'none'. */
  key(event: KeyboardEvent): { send: string } | 'text' | 'none'
}

/** So long a value is cleared at the next key. It is kept that long because iOS rewrites the last word of it. */
const LONG = 64

const DEL = '\x7f'

/** A letter by itself, with which a Korean syllable starts, and that or a whole syllable. */
const LETTER = /^[\u3131-\u318e]$/
const SYLLABLE = /^[\u3131-\u318e\uac00-\ud7a3]$/
/** iOS types two at once where a vowel takes the last consonant with it: 하나 in place of 한. */
const ONE_OR_TWO = /^[\u3131-\u318e\uac00-\ud7a3]{1,2}$/

/** What has to be sent to turn `from` into `to` at the end of a line. */
export function difference(from: string, to: string): string {
  const [old, now] = [Array.from(from), Array.from(to)]
  let same = 0
  while (same < old.length && same < now.length && old[same] === now[same]) same++
  return DEL.repeat(old.length - same) + now.slice(same).join('').replace(/\r?\n/g, '\r')
}

/** Keys that the input method has to itself, as they change what is composed or choose among candidates. */
const KEEPS = /^(Arrow|Page|Home$|End$|Backspace$|Delete$|Tab$|Escape$| $)/

export class TextInput {
  readonly field: HTMLTextAreaElement
  readonly #on: InputHandlers
  #sent = ''
  #composing = false
  /** The last syllable of the field isn't sent, as it may still grow. */
  #held = false
  /** The last event took something away, which iOS does before it types the syllable that grew. */
  #took = false
  readonly #stop: () => void

  constructor(field: HTMLTextAreaElement, on: InputHandlers) {
    this.field = field
    this.#on = on
    const listeners: [string, (event: never) => void][] = [
      ['keydown', (event: KeyboardEvent) => this.#key(event)],
      ['keyup', (event: KeyboardEvent) => this.#keyUp(event)],
      ['input', (event: InputEvent) => this.#input(event)],
      ['compositionstart', () => this.#start()],
      ['compositionend', () => this.#end()],
      ['blur', () => this.#blur()],
    ]
    for (const [name, listener] of listeners) field.addEventListener(name, listener as EventListener)
    this.#stop = () => {
      for (const [name, listener] of listeners) field.removeEventListener(name, listener as EventListener)
    }
  }

  get composing(): boolean {
    return this.#composing || this.#held
  }

  /** Sends a syllable that is held, as something other than typing comes. */
  settle(): void {
    if (this.#held) this.#flush()
  }

  dispose(): void {
    this.#stop()
  }

  /** Forgets what is in the field. Not while something is composed, as that would end it. */
  clear(): void {
    if (this.composing) return
    if (this.field.value !== '') this.field.value = ''
    this.#sent = ''
  }

  #flush(composed = this.#held): void {
    this.#held = false
    const value = this.field.value
    const data = difference(this.#sent, value)
    this.#sent = value
    // First this, as what is sent may come back from the program at once, which ends the wait for it.
    this.#on.draft('', composed ? data.replaceAll(DEL, '') : '')
    if (data) this.#on.send(data)
  }

  #start(): void {
    // Text that no `input` told about would be taken for a part of the composition.
    if (!this.#composing) this.#flush()
    this.#composing = true
  }

  #input(event: InputEvent): void {
    const grows = this.#grows(event)
    this.#took = event.inputType === 'deleteContentBackward'
    if (this.#composing) this.#on.draft(difference(this.#sent, this.field.value).replaceAll(DEL, ''), '')
    else if (grows) this.#hold()
    else this.#flush()
  }

  /** Whether this put a Korean syllable at the end of the field that the next key may change. */
  #grows({ inputType, data }: InputEvent): boolean {
    if (!data || !this.field.value.endsWith(data)) return false
    // After one that grew, a whole syllable has taken its last letter, and grows as well.
    if (inputType === 'insertText') return LETTER.test(data) || (this.#took && ONE_OR_TWO.test(data)) || (this.#held && SYLLABLE.test(data))
    return inputType === 'insertReplacementText' && SYLLABLE.test(data)
  }

  /** Sends all but the last syllable, and shows that at the cursor. */
  #hold(): void {
    const [before, last] = [this.field.value.slice(0, -1), this.field.value.slice(-1)]
    const data = difference(this.#sent, before)
    this.#sent = before
    this.#held = true
    this.#on.draft(last, data.replaceAll(DEL, ''))
    if (data) this.#on.send(data)
  }

  #end(): void {
    this.#composing = false
    this.#flush(true)
  }

  #blur(): void {
    // The browser ends a composition when the field loses the focus, but not each one tells before this.
    this.#composing = false
    // The field keeps its value: a late `compositionend` then finds nothing new.
    this.#flush()
  }

  #key(event: KeyboardEvent): void {
    // An input method that has the key says so with the code 229, and it may well be done with composing by now.
    if (event.keyCode === 229) return
    if (this.#composing && KEEPS.test(event.key)) return
    // iOS takes the last letter of a syllable that is held away by itself, and tells of what is left.
    if (this.#held && event.key === 'Backspace' && !event.metaKey && !event.ctrlKey && !event.altKey) return
    // A shortcut may be about the selection, which sending removes, or paste something.
    if (event.metaKey || event.ctrlKey) this.settle()
    const encoded = this.#on.key(event)
    if (encoded === 'none') return
    if (encoded === 'text') {
      if (!this.#composing && this.field.value.length > LONG) {
        this.#flush()
        this.clear()
      }
      return
    }
    event.preventDefault()
    event.stopPropagation()
    this.#flush()
    this.clear()
    this.#on.send(encoded.send)
  }

  #keyUp(event: KeyboardEvent): void {
    if (event.keyCode === 229 || this.#composing) return
    const encoded = this.#on.key(event)
    if (typeof encoded === 'object') this.#on.send(encoded.send)
  }
}
