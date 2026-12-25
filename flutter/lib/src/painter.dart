import 'dart:convert';
import 'dart:ffi';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:ffi/ffi.dart';
import 'package:flutter/painting.dart';

import 'bindings.dart' as native;
import 'terminal.dart';

const _wide = 1 << 21, _continuation = 1 << 22, _cluster = 1 << 23, _character = 0x1fffff;

/// Kitty's: the engine has a part of a picture for a cell with this character.
const _placeholder = 0x10eeee;
const _bold = 1, _dim = 2, _italic = 4, _underline = 8, _inverse = 16, _strike = 32, _hidden = 64;
const _double = 128, _curly = 256, _dotted = 512, _dashed = 1024, _overline = 4096;
const _underlines = _underline | _double | _curly | _dotted | _dashed;

ui.Color opaque(int rgb) => ui.Color(0xff000000 | rgb);

/// Draws rows. A row is kept as a picture until it changes, so that a frame costs what changed in it.
///
/// A cell is where the grid says it is, whatever the advance of the font that has the character. Runs of ASCII are drawn at once, with
/// the spacing that makes them fill their cells, and all other characters one by one.
class RowPainter {
  RowPainter(this.style, this.ratio) {
    final line = _layout('M' * 20, 0, const ui.Color(0xffffffff), 0);
    final advance = line.maxIntrinsicWidth / 20;
    // Whole pixels, so that neighbours touch.
    double whole(double length) => (length * ratio).roundToDouble().clamp(1, double.infinity) / ratio;
    cell = ui.Size(whole(advance), whole(line.height));
    _spacing = cell.width - advance;
    _baseline = line.alphabeticBaseline;
    _light = ((style.fontSize ?? 13) * ratio / 14).round().clamp(1, 512);
    line.dispose();
  }

  final TextStyle style;

  /// Pixels of the screen for each of these.
  final double ratio;
  late final int _light;
  late final ui.Size cell;
  late final double _spacing, _baseline;
  final palette = Uint32List(259);
  final _single = <(int, int, int), ui.Paragraph>{};
  final _pictures = <ui.Picture>[];

  /// The one whose rows are drawn just now.
  late native.Handle _terminal;
  static final Pointer<native.NativeRow> _row = malloc();
  static final Pointer<Pointer<native.NativeBoxPart>> _parts = malloc();

  ui.Paragraph _layout(String text, int attributes, ui.Color color, double spacing) {
    final builder = ui.ParagraphBuilder(
      ui.ParagraphStyle(textDirection: ui.TextDirection.ltr, maxLines: 1),
    )
      ..pushStyle(
        style
            .merge(
              TextStyle(
                color: color,
                letterSpacing: spacing,
                fontWeight: attributes & _bold != 0 ? FontWeight.bold : null,
                fontStyle: attributes & _italic != 0 ? FontStyle.italic : null,
                fontFeatures: const [ui.FontFeature.disable('liga'), ui.FontFeature.disable('calt')],
              ),
            )
            .getTextStyle(),
      )
      ..addText(text);
    return builder.build()..layout(const ui.ParagraphConstraints(width: double.infinity));
  }

  /// The number of rows kept.
  int get length => _pictures.length;

  /// Draws again the rows that changed, or all of them.
  void update(Terminal terminal, int rows, {required bool all}) {
    while (_pictures.length > rows) {
      _pictures.removeLast().dispose();
    }
    _terminal = terminal.handle;
    for (var at = 0; at < rows; at++) {
      if (native.row(terminal.handle, at, _row) == 0) break;
      final missing = at >= _pictures.length;
      if (!missing && !all && _row.ref.changed == 0) continue;
      final recorder = ui.PictureRecorder();
      _draw(ui.Canvas(recorder), _row.ref);
      final picture = recorder.endRecording();
      if (missing) {
        _pictures.add(picture);
      } else {
        _pictures[at].dispose();
        _pictures[at] = picture;
      }
    }
  }

  void paint(ui.Canvas canvas, int at) => canvas.drawPicture(_pictures[at]);

  int _resolve(int value, int otherwise) => switch (value >> 24) {
    0 => otherwise,
    1 => palette[value & 0xff],
    _ => value & 0xffffff,
  };

  (int, int) _colors(int front, int back, int attributes) {
    // Bold text in one of the first eight colours has always been bright.
    final bright = attributes & _bold != 0 && front >> 24 == 1 && front & 0xff < 8;
    var ink = _resolve(bright ? front + 8 : front, palette[256]);
    var paper = _resolve(back, palette[257]);
    if (attributes & _inverse != 0) (ink, paper) = (paper, ink);
    if (attributes & _dim != 0) ink = ((ink >> 1) & 0x7f7f7f) + ((paper >> 1) & 0x7f7f7f);
    return (ink, paper);
  }

  void _draw(ui.Canvas canvas, native.NativeRow row) {
    final cells = row.cells.asTypedList(row.cellCount);
    final runs = row.runs.asTypedList(row.runCount * 5);
    final paint = ui.Paint();
    var start = 0;
    for (var at = 0; at < runs.length; at += 5) {
      final end = runs[at];
      final (_, paper) = _colors(runs[at + 1], runs[at + 2], runs[at + 4]);
      if (paper != palette[257]) {
        canvas.drawRect(ui.Rect.fromLTWH(start * cell.width, 0, (end - start) * cell.width, cell.height), paint..color = opaque(paper));
      }
      start = end;
    }
    start = 0;
    for (var at = 0; at < runs.length; at += 5) {
      final (end, attributes) = (runs[at], runs[at + 4]);
      final (ink, _) = _colors(runs[at + 1], runs[at + 2], attributes);
      if (attributes & _hidden == 0) _text(canvas, row, cells, start, end, ink, attributes);
      _decorate(canvas, start, end, attributes, ink, _resolve(runs[at + 3], ink));
      start = end;
    }
  }

  void _text(ui.Canvas canvas, native.NativeRow row, Uint32List cells, int start, int end, int ink, int attributes) {
    final kind = attributes & (_bold | _italic);
    final color = opaque(ink);
    for (var col = start; col < end;) {
      final value = cells[col];
      if (value == 0x20 || value & _continuation != 0) {
        col++;
        continue;
      }
      if (value > 0x20 && value < 0x7f) {
        final first = col;
        final text = StringBuffer();
        // Up to a second space, as text in columns has long gaps.
        while (col < end && cells[col] >= 0x20 && cells[col] < 0x7f && !(cells[col] == 0x20 && (col + 1 == end || cells[col + 1] == 0x20))) {
          text.writeCharCode(cells[col++]);
        }
        final line = _layout(text.toString(), kind, color, _spacing);
        canvas.drawParagraph(line, ui.Offset(first * cell.width, _baseline - line.alphabeticBaseline));
        line.dispose();
        continue;
      }
      if (value & _cluster != 0) {
        final place = row.clusters + (value & _character);
        final text = utf8.decode((place + 1).asTypedList(place.value));
        if (text.runes.first != _placeholder) {
          final line = _layout(text, kind, color, 0);
          _place(canvas, line, col, value & _wide != 0 ? 2 : 1);
          line.dispose();
        }
      } else if (value & _character != _placeholder && !_box(canvas, value & _character, col, ink)) {
        _place(canvas, _one(value & _character, kind, ink), col, value & _wide != 0 ? 2 : 1);
      }
      col++;
    }
  }

  /// Draws a character that has to meet its neighbours. False if the font has to do it.
  bool _box(ui.Canvas canvas, int character, int col, int ink) {
    if (character < 0x2500 || (character >= 0x2900 && character < 0xe0b0)) return false;
    final (width, height) = ((cell.width * ratio).round(), (cell.height * ratio).round());
    final count = native.box(_terminal, character, width, height, _light, _parts);
    if (_parts.value == nullptr) return false;
    final x = col * cell.width;
    final paint = ui.Paint()..isAntiAlias = false;
    for (var at = 0; at < count; at++) {
      final part = _parts.value[at];
      paint.color = ui.Color(part.alpha << 24 | ink);
      canvas.drawRect(ui.Rect.fromLTRB(x + part.left / ratio, part.top / ratio, x + part.right / ratio, part.bottom / ratio), paint);
    }
    return true;
  }

  ui.Paragraph _one(int character, int kind, int ink) {
    final key = (character, kind, ink);
    final known = _single.remove(key);
    if (known != null) return _single[key] = known;
    // The oldest go first, as a map keeps its order.
    if (_single.length >= 4096) _single.remove(_single.keys.first)!.dispose();
    return _single[key] = _layout(String.fromCharCode(character), kind, opaque(ink), 0);
  }

  /// In the middle of its columns: another font's advance is a different one.
  void _place(ui.Canvas canvas, ui.Paragraph line, int col, int columns) {
    final room = columns * cell.width;
    final width = line.maxIntrinsicWidth;
    final x = col * cell.width;
    final y = _baseline - line.alphabeticBaseline;
    if (width > room * 1.05) {
      canvas
        ..save()
        ..translate(x, 0)
        ..scale(room / width, 1)
        ..drawParagraph(line, ui.Offset(0, y))
        ..restore();
    } else {
      canvas.drawParagraph(line, ui.Offset(x + (room - width) / 2, y));
    }
  }

  void _decorate(ui.Canvas canvas, int start, int end, int attributes, int ink, int under) {
    if (attributes & (_underlines | _strike | _overline) == 0) return;
    final thick = (cell.height / 16).roundToDouble().clamp(1.0, 8.0);
    final (left, right) = (start * cell.width, end * cell.width);
    final paint = ui.Paint()
      ..style = ui.PaintingStyle.stroke
      ..strokeWidth = thick
      ..color = opaque(ink);
    void line(double y) => canvas.drawLine(ui.Offset(left, y), ui.Offset(right, y), paint);
    if (attributes & _strike != 0) line(_baseline - cell.height * 0.22);
    if (attributes & _overline != 0) line(thick / 2);
    if (attributes & _underlines == 0) return;
    paint.color = opaque(under);
    final y = (_baseline + 2 * thick).clamp(0.0, cell.height - thick * 1.5);
    if (attributes & _curly != 0) {
      final path = ui.Path()..moveTo(left, y);
      for (var x = left; x < right - 0.01; x += cell.width) {
        path
          ..quadraticBezierTo(x + cell.width / 4, y - 2 * thick, x + cell.width / 2, y)
          ..quadraticBezierTo(x + cell.width * 3 / 4, y + 2 * thick, x + cell.width, y);
      }
      canvas
        ..save()
        ..clipRect(ui.Rect.fromLTRB(left, 0, right, cell.height))
        ..drawPath(path, paint)
        ..restore();
    } else if (attributes & (_dotted | _dashed) != 0) {
      final step = attributes & _dotted != 0 ? thick : 3 * thick;
      for (var x = left; x < right; x += 2 * step) {
        canvas.drawLine(ui.Offset(x, y), ui.Offset((x + step).clamp(left, right), y), paint);
      }
    } else {
      line(y);
      if (attributes & _double != 0) line(y - 2 * thick);
    }
  }

  /// The character under a cursor, in another colour.
  void under(ui.Canvas canvas, Terminal terminal, int at, int col, int ink) {
    if (native.row(terminal.handle, at, _row) == 0 || col >= _row.ref.cellCount) return;
    _terminal = terminal.handle;
    final row = _row.ref;
    final runs = row.runs.asTypedList(row.runCount * 5);
    var run = 0;
    while (run + 5 < runs.length && runs[run] <= col) {
      run += 5;
    }
    _text(canvas, row, row.cells.asTypedList(row.cellCount), col, col + 1, ink, runs[run + 4]);
  }

  /// How many columns the character at a place has.
  int columns(Terminal terminal, int at, int col) {
    if (native.row(terminal.handle, at, _row) == 0 || col >= _row.ref.cellCount) return 1;
    return _row.ref.cells[col] & _wide != 0 ? 2 : 1;
  }

  /// What an input method is composing, over the cells from `x` on.
  void draft(ui.Canvas canvas, String text, double x) {
    final line = _layout(text, 0, opaque(palette[256]), 0);
    final width = line.maxIntrinsicWidth;
    canvas
      ..drawRect(ui.Rect.fromLTWH(x, 0, width, cell.height), ui.Paint()..color = opaque(palette[257]))
      ..drawRect(ui.Rect.fromLTWH(x, cell.height - 1, width, 1), ui.Paint()..color = opaque(palette[256]))
      ..drawParagraph(line, ui.Offset(x, _baseline - line.alphabeticBaseline));
    line.dispose();
  }

  void dispose() {
    for (final picture in _pictures) {
      picture.dispose();
    }
    for (final line in _single.values) {
      line.dispose();
    }
    _pictures.clear();
    _single.clear();
  }
}

/// The columns of the word at a place, or the place alone.
(int, int) wordAt(Terminal terminal, int line, int col) => using((arena) {
  final row = arena<native.NativeRow>();
  if (native.read(terminal.handle, line, row) == 0) return (col, col);
  final cells = row.ref.cells.asTypedList(row.ref.cellCount);
  final letter = RegExp(r'[\p{L}\p{N}]', unicode: true);
  bool inWord(int at) {
    if (cells[at] & (_continuation | _cluster) != 0) return true;
    final char = String.fromCharCode(cells[at] & _character);
    return cells[at] < 0x80 ? !' \t"\'`()[]{}<>|;,'.contains(char) : letter.hasMatch(char);
  }

  if (col >= cells.length || !inWord(col)) return (col, col);
  var (from, to) = (col, col);
  while (from > 0 && inWord(from - 1)) {
    from--;
  }
  while (to + 1 < cells.length && inWord(to + 1)) {
    to++;
  }
  return (from, to);
});
