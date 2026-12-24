package dev.midage.yeoul

import android.view.KeyCharacterMap
import android.view.KeyEvent

/** The names that the web has for keys. */
internal object Keys {
    const val SHIFT = 1
    const val ALT = 2
    const val CTRL = 4
    const val META = 8

    fun modifiers(event: KeyEvent) =
        (if (event.isShiftPressed) SHIFT else 0) or
            (if (event.isAltPressed) ALT else 0) or
            (if (event.isCtrlPressed) CTRL else 0) or
            (if (event.isMetaPressed) META else 0) or
            (if (event.isCapsLockOn) 32 else 0) or
            (if (event.isNumLockOn) 64 else 0)

    private val named = mapOf(
        KeyEvent.KEYCODE_ENTER to "Enter", KeyEvent.KEYCODE_DEL to "Backspace", KeyEvent.KEYCODE_TAB to "Tab",
        KeyEvent.KEYCODE_ESCAPE to "Escape", KeyEvent.KEYCODE_FORWARD_DEL to "Delete", KeyEvent.KEYCODE_INSERT to "Insert",
        KeyEvent.KEYCODE_MOVE_HOME to "Home", KeyEvent.KEYCODE_MOVE_END to "End", KeyEvent.KEYCODE_PAGE_UP to "PageUp",
        KeyEvent.KEYCODE_PAGE_DOWN to "PageDown", KeyEvent.KEYCODE_DPAD_UP to "ArrowUp", KeyEvent.KEYCODE_DPAD_DOWN to "ArrowDown",
        KeyEvent.KEYCODE_DPAD_LEFT to "ArrowLeft", KeyEvent.KEYCODE_DPAD_RIGHT to "ArrowRight",
    ) + (0..11).associate { KeyEvent.KEYCODE_F1 + it to "F${it + 1}" }
    private val held = mapOf(
        KeyEvent.KEYCODE_SHIFT_LEFT to ("Shift" to "ShiftLeft"), KeyEvent.KEYCODE_SHIFT_RIGHT to ("Shift" to "ShiftRight"),
        KeyEvent.KEYCODE_CTRL_LEFT to ("Control" to "ControlLeft"), KeyEvent.KEYCODE_CTRL_RIGHT to ("Control" to "ControlRight"),
        KeyEvent.KEYCODE_ALT_LEFT to ("Alt" to "AltLeft"), KeyEvent.KEYCODE_ALT_RIGHT to ("Alt" to "AltRight"),
        KeyEvent.KEYCODE_META_LEFT to ("Meta" to "MetaLeft"), KeyEvent.KEYCODE_META_RIGHT to ("Meta" to "MetaRight"),
    )
    private val marks = mapOf(
        KeyEvent.KEYCODE_SPACE to "Space", KeyEvent.KEYCODE_MINUS to "Minus", KeyEvent.KEYCODE_EQUALS to "Equal",
        KeyEvent.KEYCODE_LEFT_BRACKET to "BracketLeft", KeyEvent.KEYCODE_RIGHT_BRACKET to "BracketRight",
        KeyEvent.KEYCODE_BACKSLASH to "Backslash", KeyEvent.KEYCODE_SEMICOLON to "Semicolon", KeyEvent.KEYCODE_APOSTROPHE to "Quote",
        KeyEvent.KEYCODE_GRAVE to "Backquote", KeyEvent.KEYCODE_COMMA to "Comma", KeyEvent.KEYCODE_PERIOD to "Period",
        KeyEvent.KEYCODE_SLASH to "Slash",
    )

    /** What the key does, and where it is. Null for a key of the system, such as Back. */
    fun names(event: KeyEvent): Pair<String, String>? {
        val code = event.keyCode
        named[code]?.let { return it to it }
        held[code]?.let { return it }
        if (code == KeyEvent.KEYCODE_NUMPAD_ENTER) return "Enter" to "NumpadEnter"
        val place = when (code) {
            in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z -> "Key${'A' + (code - KeyEvent.KEYCODE_A)}"
            in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9 -> "Digit${code - KeyEvent.KEYCODE_0}"
            in KeyEvent.KEYCODE_NUMPAD_0..KeyEvent.KEYCODE_NUMPAD_9 -> "Numpad${code - KeyEvent.KEYCODE_NUMPAD_0}"
            else -> marks[code] ?: ""
        }
        val typed = event.getUnicodeChar(event.metaState and (KeyEvent.META_CTRL_MASK or KeyEvent.META_META_MASK).inv())
        if (typed and KeyCharacterMap.COMBINING_ACCENT != 0) return "Dead" to place
        if (typed != 0) return String(Character.toChars(typed)) to place
        // With Alt there may be no character.
        val plain = event.getUnicodeChar(event.metaState and (KeyEvent.META_SHIFT_MASK or KeyEvent.META_CAPS_LOCK_ON))
        return if (plain == 0) null else String(Character.toChars(plain and KeyCharacterMap.COMBINING_ACCENT_MASK)) to place
    }
}
