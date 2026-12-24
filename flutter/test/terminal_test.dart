import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:yeoul/yeoul.dart';

void main() {
  test('the screen, answers and events', () {
    final terminal = Terminal(cols: 20, rows: 3);
    final sent = StringBuffer();
    var (title, copied, bells) = ('', '', 0);
    terminal
      ..onData = ((data) => sent.write(utf8.decode(data)))
      ..onTitleChange = ((text) => title = text)
      ..onCopyRequest = ((text) => copied = text)
      ..onBell = (() => bells++);
    // A piece that ends in the middle of a character.
    final bytes = utf8.encode('\x1b[1m여울\x1b[0m hi\x1b[6n');
    terminal
      ..write(bytes.sublist(0, 6))
      ..write(bytes.sublist(6));
    expect(terminal.text, '여울 hi\n\n');
    expect(sent.toString(), '\x1b[1;8R');
    terminal.writeText('\x1b]2;제목\x07\x1b]52;c;aGk=\x07\x07');
    terminal.info();
    expect((title, copied, bells), ('제목', 'hi', 1));
    terminal.dispose();
    expect(() => terminal.text, throwsStateError);
  });

  test('more than fits in one call, the scrollback and links', () {
    final terminal = Terminal(cols: 10, rows: 2, scrollback: 50000);
    terminal.writeText([for (var at = 0; at < 20000; at++) 'line $at'].join('\r\n'));
    expect(terminal.info().history, 19998);
    expect(terminal.textBetween(-19998, 0, -19997, 9), 'line 0\nline 1');
    terminal.writeText('\r\n\x1b]8;;https://example.org\x1b\\here\x1b]8;;\x1b\\');
    expect(terminal.linkAt(1, 1), 'https://example.org');
    expect(terminal.linkAt(1, 6), null);
    terminal.dispose();
  });

  test('keys, pastes and the mouse', () {
    final terminal = Terminal();
    String? sent(String key, String code, [int modifiers = 0]) => switch (terminal.key(key, code, modifiers: modifiers)) {
      KeySends(:final data) => utf8.decode(data),
      _ => null,
    };
    expect(sent('ArrowUp', 'ArrowUp'), '\x1b[A');
    expect(sent('ㅊ', 'KeyC', 4), '\x03');
    expect(terminal.key('a', 'KeyA'), isA<KeyTypes>());
    expect(terminal.key('c', 'KeyC', modifiers: 8), null);
    expect(terminal.mouse(MouseEvent.down, 0, 1, 2), isEmpty);
    terminal.writeText('\x1b[?2004h\x1b[?1000h\x1b[?1006h');
    expect(utf8.decode(terminal.encodePaste('a\nb\x1b[201~')), '\x1b[200~a\rb[201~\x1b[201~');
    expect(utf8.decode(terminal.mouse(MouseEvent.down, 0, 1, 2)), '\x1b[<0;3;2M');
    terminal.dispose();
  });
}
