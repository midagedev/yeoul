import 'dart:convert';
import 'dart:ffi';

import 'package:ffi/ffi.dart';
import 'package:flutter/foundation.dart';

import 'bindings.dart' as native;

/// Colours as 0xRRGGBB.
@immutable
class TerminalTheme {
  const TerminalTheme({
    this.foreground = 0xd8dbe2,
    this.background = 0x101214,
    this.cursor = 0xe8eaf0,
    this.selection = 0x35507a,
    this.palette = const [
      0x22262b, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xc8ccd4, //
      0x5c6370, 0xf07f88, 0xabd68c, 0xf4d08c, 0x7dc1ff, 0xd68eee, 0x6ccad6, 0xffffff,
    ],
  });

  final int foreground, background, cursor, selection;

  /// The 16 ANSI colours.
  final List<int> palette;

  @override
  bool operator ==(Object other) =>
      other is TerminalTheme &&
      foreground == other.foreground &&
      background == other.background &&
      cursor == other.cursor &&
      selection == other.selection &&
      listEquals(palette, other.palette);

  @override
  int get hashCode => Object.hash(foreground, background, cursor, selection, Object.hashAll(palette));
}

enum CursorShape { standard, block, underline, bar }

enum MouseEvent { down, up, move }

/// From one cell to another, both included. The lines count as for [Terminal.textBetween].
typedef TerminalRange = ({int fromLine, int fromCol, int toLine, int toCol});

/// What to do with a key.
sealed class KeyAnswer {
  const KeyAnswer();
}

/// The platform turns it into text, so that dead keys and input methods work.
class KeyTypes extends KeyAnswer {
  const KeyTypes();
}

class KeySends extends KeyAnswer {
  const KeySends(this.data);
  final Uint8List data;
}

@immutable
class TerminalInfo {
  TerminalInfo._(native.NativeInfo from)
    : cols = from.cols,
      rows = from.rows,
      history = from.history,
      offset = from.offset,
      modes = from.modes,
      cursorRow = from.cursorRow,
      cursorCol = from.cursorCol,
      cursorVisible = from.cursorVisible != 0,
      cursorShape = CursorShape.values[from.cursorShape],
      screen = from.firstRow + from.history,
      top = from.firstRow + from.history - from.frameOffset,
      paletteChanged = from.paletteChanged != 0;

  /// [history] is how many rows are in the scrollback, and [offset] how far the view is up in it.
  final int cols, rows, history, offset, modes;

  /// Of the last frame. The row counts from the top of the view, and can be below it.
  final int cursorRow, cursorCol;
  final bool cursorVisible;
  final CursorShape cursorShape;

  /// The numbers of the first row of the screen, and of the first one in view. A row keeps its number.
  final int screen, top;
  final bool paletteChanged;

  bool get alternateScreen => modes & 1 << 2 != 0;

  /// The program wants to hear of the mouse.
  bool get mouse => modes & 7 << 4 != 0;
}

/// A terminal: gets the bytes that a program prints, and knows what the screen looks like.
///
/// Its listeners are told when there may be something new to draw.
class Terminal extends ChangeNotifier implements Finalizable {
  Terminal({int cols = 80, int rows = 24, int scrollback = 10000}) : _handle = native.create(cols, rows, scrollback) {
    if (native.abiVersion() != 1) throw StateError('the library is not of this version of yeoul');
    _finalizer.attach(this, _handle.cast(), detach: this, externalSize: 1 << 20);
  }

  static final _finalizer = NativeFinalizer(Native.addressOf<NativeFunction<Void Function(Pointer<native.NativeTerminal>)>>(native.free).cast());

  // One of each is enough, as calls don't overlap.
  static final Pointer<native.NativeText> _text = malloc();
  static final Pointer<native.NativeInfo> _info = malloc();
  static const _room = 1 << 16;
  static final Pointer<Uint8> _input = malloc(_room);
  static final Uint8List _inputList = _input.asTypedList(_room);

  Pointer<native.NativeTerminal> _handle;

  /// For the view. Not after [dispose].
  Pointer<native.NativeTerminal> get handle {
    if (_handle == nullptr) throw StateError('the terminal was disposed');
    return _handle;
  }

  /// What the program gets: keys, pastes, mouse reports and answers.
  void Function(Uint8List data)? onData;
  void Function(int cols, int rows)? onResize;
  void Function(String title)? onTitleChange;
  VoidCallback? onBell;

  /// A program wants this on the clipboard. Nothing is done with it unless you do it.
  void Function(String text)? onCopyRequest;

  /// A click on a hyperlink of the program, with Ctrl, or Command on a Mac. Nothing is done with it unless you do it.
  void Function(String target)? onLink;

  /// Takes in what the program printed. A piece can end anywhere, also in the middle of a character.
  void write(Uint8List data) {
    for (var at = 0; at < data.length; at += _room) {
      final length = data.length - at < _room ? data.length - at : _room;
      _inputList.setRange(0, length, data, at);
      native.feed(handle, _input, length);
    }
    native.takeReplies(handle, _text);
    if (_text.ref.length > 0) onData?.call(_bytes());
    if (native.takeTitle(handle, _text) != 0) onTitleChange?.call(_string());
    if (native.takeCopy(handle, _text) != 0) onCopyRequest?.call(_string());
    notifyListeners();
  }

  void writeText(String text) => write(utf8.encode(text));

  TerminalInfo info() {
    native.info(handle, _info);
    if (_info.ref.bells > 0) onBell?.call();
    return TerminalInfo._(_info.ref);
  }

  void resize(int cols, int rows) {
    final now = info();
    if (now.cols == cols && now.rows == rows) return;
    native.resize(handle, cols, rows);
    onResize?.call(cols, rows);
    notifyListeners();
  }

  void reset() {
    native.reset(handle);
    notifyListeners();
  }

  void setScrollback(int rows) => native.setScrollback(handle, rows);

  /// The name that programs are told if they ask.
  void setName(String name) => using((arena) => native.setName(handle, name.toNativeUtf8(allocator: arena)));

  /// The colours that it is drawn with. Programs ask for them, and change them.
  void setTheme(TerminalTheme theme) {
    if (theme.palette.length != 16) throw ArgumentError('a palette has 16 colours');
    using((arena) {
      final rgb = arena<Uint32>(19);
      rgb.asTypedList(19).setAll(0, [...theme.palette, theme.foreground, theme.background, theme.cursor]);
      native.setColors(handle, rgb);
    });
    notifyListeners();
  }

  /// Moves the view up into the scrollback, by so many rows from the bottom.
  void scrollTo(int offset) {
    native.scrollTo(handle, offset < 0 ? 0 : offset);
    notifyListeners();
  }

  /// The text of the screen as it is now, without spaces at the ends of the lines.
  String get text {
    final now = info();
    return textBetween(0, 0, now.rows - 1, now.cols - 1);
  }

  /// The text from one cell to another, both included. Lines from 0 on are those of the screen, -1 is the newest of the
  /// scrollback. Rows that the terminal wrapped are one line.
  String textBetween(int fromLine, int fromCol, int toLine, int toCol, {bool block = false}) {
    native.copy(handle, fromLine, fromCol, toLine, toCol, block ? 1 : 0, _text);
    return _string();
  }

  /// The target of the hyperlink at a cell. A program chose it: look at it before you open it.
  String? linkAt(int line, int col) {
    native.link(handle, line, col, _text);
    return _text.ref.length == 0 ? null : _string();
  }

  static final Pointer<native.NativeRange> _range = malloc();
  static TerminalRange? _found(int answer) {
    final range = _range.ref;
    return answer == 0 ? null : (fromLine: range.fromLine, fromCol: range.fromCol, toLine: range.toLine, toCol: range.toCol);
  }

  /// What a double click on a cell selects: a word as shells and paths have them. It can go on in the next row.
  TerminalRange? wordAt(int line, int col) => _found(native.word(handle, line, col, _range));

  /// All rows of the line that a row belongs to.
  TerminalRange? lineAt(int line) => _found(native.line(handle, line, _range));

  /// Looks for a text in the screen and the scrollback, and on from the other end after the last place. If [now] is one of the places the
  /// answer is the next one, and else the nearest.
  TerminalRange? find(String text, {bool backwards = true, bool matchCase = false, TerminalRange? now}) => using((arena) {
    final data = utf8.encode(text);
    final bytes = arena<Uint8>(data.length + 1)..asTypedList(data.length).setAll(0, data);
    var from = nullptr.cast<native.NativeRange>();
    if (now != null) {
      from = arena<native.NativeRange>();
      from.ref
        ..fromLine = now.fromLine
        ..fromCol = now.fromCol
        ..toLine = now.toLine
        ..toCol = now.toCol;
    }
    return _found(native.find(handle, bytes, data.length, (matchCase ? 1 : 0) | (backwards ? 2 : 0), from, _range));
  });

  /// Moves the view so that a line is in it, if it isn't.
  void reveal(int line) {
    native.reveal(handle, line);
    notifyListeners();
  }

  /// What a key sends, with the names that the web has for keys: `a` and `KeyA`, `ArrowUp` and `ArrowUp`. Null is nothing.
  KeyAnswer? key(String key, String code, {int modifiers = 0, int event = 0, bool mac = false, bool optionIsMeta = false}) => using((arena) {
    final keyboard = (mac ? 1 : 0) | (optionIsMeta ? 2 : 0);
    final (name, place) = (key.toNativeUtf8(allocator: arena), code.toNativeUtf8(allocator: arena));
    return switch (native.key(handle, name, place, modifiers, event, keyboard, _text)) {
      1 => const KeyTypes(),
      2 => KeySends(_bytes()),
      _ => null,
    };
  });

  /// What a paste of this text sends.
  Uint8List encodePaste(String text) => using((arena) {
    final data = utf8.encode(text);
    final bytes = arena<Uint8>(data.length + 1)..asTypedList(data.length).setAll(0, data);
    native.paste(handle, bytes, data.length, _text);
    return _bytes();
  });

  /// What the mouse sends: nothing if the program didn't ask. Button 3 is none.
  Uint8List mouse(MouseEvent event, int button, int row, int col, {int modifiers = 0}) {
    native.mouse(handle, event.index, button, col, row, modifiers, _text);
    return _bytes();
  }

  /// The wheel, by so many rows, down if positive. Null if it moved the view, else what the program gets.
  Uint8List? wheel(int rows, int row, int col, {int modifiers = 0}) {
    final taken = native.wheel(handle, rows, col, row, modifiers, _text);
    if (taken != 0) return _bytes();
    notifyListeners();
    return null;
  }

  Uint8List focus(bool focused) {
    native.focus(handle, focused ? 1 : 0, _text);
    return _bytes();
  }

  // A copy, as the terminal's next call can move it.
  Uint8List _bytes() => _text.ref.length == 0 ? Uint8List(0) : Uint8List.fromList(_text.ref.bytes.asTypedList(_text.ref.length));
  String _string() => _text.ref.length == 0 ? '' : utf8.decode(_text.ref.bytes.asTypedList(_text.ref.length), allowMalformed: true);

  @override
  void dispose() {
    if (_handle != nullptr) {
      _finalizer.detach(this);
      native.free(_handle);
      _handle = nullptr;
    }
    super.dispose();
  }
}
