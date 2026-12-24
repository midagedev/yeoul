// What Safari 26.2 fired for 안녕하세요 and Enter with macOS's own Korean input method, as recorded in xterm.js's issue 6284.

/** Each event, and what is in the field then. After an `input` comes the `keydown` of the key that made it. */
export const EVENTS: [type: 'insertText' | 'insertReplacementText' | 'key', data: string, field?: string][] = [
  ['insertText', 'ㅇ', 'ㅇ'], ['key', 'ㅇ'], ['insertReplacementText', '아', '아'], ['key', 'ㅏ'], ['insertReplacementText', '안', '안'], ['key', 'ㄴ'],
  ['insertReplacementText', '안', '안'], ['insertText', 'ㄴ', '안ㄴ'], ['key', 'ㄴ'], ['insertReplacementText', '녀', '안녀'], ['key', 'ㅕ'],
  ['insertReplacementText', '녕', '안녕'], ['key', 'ㅇ'], ['insertReplacementText', '녕', '안녕'], ['insertText', 'ㅎ', '안녕ㅎ'], ['key', 'ㅎ'],
  ['insertReplacementText', '하', '안녕하'], ['key', 'ㅏ'], ['insertReplacementText', '핫', '안녕핫'], ['key', 'ㅅ'],
  ['insertReplacementText', '하', '안녕하'], ['insertText', '세', '안녕하세'], ['key', 'ㅔ'], ['insertReplacementText', '셍', '안녕하셍'], ['key', 'ㅇ'],
  ['insertReplacementText', '세', '안녕하세'], ['insertText', '요', '안녕하세요'], ['key', 'ㅛ'], ['insertReplacementText', '요', '안녕하세요'], ['key', 'Enter'],
] // prettier-ignore

/** One of them, to a terminal whose field had `before` in it. */
export function fire(field: HTMLTextAreaElement, before: string, [type, data, value]: (typeof EVENTS)[number]): void {
  if (type === 'key') {
    const code = data === 'Enter' ? 13 : 229
    const event = { key: data, code: data === 'Enter' ? 'Enter' : '', keyCode: code, which: code, bubbles: true, cancelable: true }
    field.dispatchEvent(new KeyboardEvent('keydown', event))
    field.dispatchEvent(new KeyboardEvent('keyup', event))
  } else {
    field.value = before + value
    field.dispatchEvent(new InputEvent('input', { inputType: type, data, bubbles: true, composed: true }))
  }
}
