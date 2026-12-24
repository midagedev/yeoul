import 'package:flutter/services.dart';

/// Bits of the modifiers.
const shift = 1, alt = 2, control = 4, meta = 8, capsLock = 32, numLock = 64;

int modifiersNow() {
  final keyboard = HardwareKeyboard.instance;
  final locks = keyboard.lockModesEnabled;
  return (keyboard.isShiftPressed ? shift : 0) |
      (keyboard.isAltPressed ? alt : 0) |
      (keyboard.isControlPressed ? control : 0) |
      (keyboard.isMetaPressed ? meta : 0) |
      (locks.contains(KeyboardLockMode.capsLock) ? capsLock : 0) |
      (locks.contains(KeyboardLockMode.numLock) ? numLock : 0);
}

const _names = {
  40: 'Enter', 41: 'Escape', 42: 'Backspace', 43: 'Tab', 57: 'CapsLock', 70: 'PrintScreen', 71: 'ScrollLock', 72: 'Pause', 73: 'Insert', //
  74: 'Home', 75: 'PageUp', 76: 'Delete', 77: 'End', 78: 'PageDown', 79: 'ArrowRight', 80: 'ArrowLeft', 81: 'ArrowDown', 82: 'ArrowUp', //
  83: 'NumLock', 101: 'ContextMenu',
};
const _marks = {
  44: 'Space', 45: 'Minus', 46: 'Equal', 47: 'BracketLeft', 48: 'BracketRight', 49: 'Backslash', 51: 'Semicolon', 52: 'Quote', //
  53: 'Backquote', 54: 'Comma', 55: 'Period', 56: 'Slash', 84: 'NumpadDivide', 85: 'NumpadMultiply', 86: 'NumpadSubtract', //
  87: 'NumpadAdd', 99: 'NumpadDecimal', 103: 'NumpadEqual',
};
const _held = ['Control', 'Shift', 'Alt', 'Meta'];

/// The names that the web has for a key: what it does, and where it is.
(String, String) names(KeyEvent event, int modifiers) {
  final usage = event.physicalKey.usbHidUsage;
  if (usage >> 16 != 7) return ('Unidentified', '');
  final at = usage & 0xffff;
  if (_names[at] case final name?) return (name, name);
  if (at >= 58 && at <= 69) return ('F${at - 57}', 'F${at - 57}');
  if (at >= 104 && at <= 115) return ('F${at - 91}', 'F${at - 91}');
  if (at == 88) return ('Enter', 'NumpadEnter');
  if (at >= 0xe0 && at <= 0xe7) {
    final name = _held[at & 3];
    return (name, '$name${at < 0xe4 ? 'Left' : 'Right'}');
  }
  final code = switch (at) {
    >= 4 && <= 29 => 'Key${String.fromCharCode(0x41 + at - 4)}',
    >= 30 && <= 39 => 'Digit${(at - 29) % 10}',
    >= 89 && <= 98 => 'Numpad${(at - 88) % 10}',
    _ => _marks[at] ?? '',
  };
  final typed = event.character;
  // With Control it can be the control character, and when a key goes up there is none.
  if (typed != null && typed.isNotEmpty && typed.codeUnitAt(0) >= 0x20 && typed.codeUnitAt(0) != 0x7f) return (typed, code);
  final id = event.logicalKey.keyId;
  if (id >= 0x20 && id < 0x110000) {
    final char = String.fromCharCode(id);
    return (modifiers & shift != 0 ? char.toUpperCase() : char, code);
  }
  return (typed == null ? 'Dead' : 'Unidentified', code);
}
