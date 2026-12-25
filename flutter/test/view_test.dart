import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:yeoul/src/view.dart' show TerminalViewState, difference;
import 'package:yeoul/yeoul.dart';

void main() {
  late Terminal terminal;
  late StringBuffer sent;
  late String font;

  setUpAll(() async {
    // The font of tests is squares. With a real one, if there is any, the pictures show something.
    font = 'FlutterTest';
    for (final path in ['/System/Library/Fonts/Menlo.ttc', '/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf']) {
      if (!File(path).existsSync()) continue;
      font = 'Mono';
      await (FontLoader(font)..addFont(File(path).readAsBytes().then((bytes) => ByteData.sublistView(bytes)))).load();
      break;
    }
  });

  setUp(() {
    terminal = Terminal();
    sent = StringBuffer();
    terminal.onData = (data) => sent.write(utf8.decode(data));
  });
  tearDown(() => terminal.dispose());

  String take() {
    final text = sent.toString();
    sent.clear();
    return text;
  }

  Future<TerminalViewState> show(WidgetTester tester, {Size size = const Size(480, 240)}) async {
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: Center(
          child: SizedBox.fromSize(
            size: size,
            child: RepaintBoundary(
              key: const ValueKey('shot'),
              child: TerminalView(terminal, autofocus: true, fontFamily: font),
            ),
          ),
        ),
      ),
    );
    await tester.pump();
    take();
    return tester.state(find.byType(TerminalView));
  }

  Future<ByteData> picture(WidgetTester tester, String name) async => (await tester.runAsync(() async {
    final boundary = tester.renderObject<RenderRepaintBoundary>(find.byKey(const ValueKey('shot')));
    final image = await boundary.toImage(pixelRatio: 2);
    if (Platform.environment['YEOUL_SHOTS'] case final folder?) {
      final png = await image.toByteData(format: ui.ImageByteFormat.png);
      File('$folder/flutter-$name.png').writeAsBytesSync(png!.buffer.asUint8List());
    }
    return image.toByteData();
  }))!;

  /// How many pixels in a rectangle of cells have about this colour.
  int count(ByteData picture, int row, int from, int to, int rgb) {
    final info = terminal.info();
    final (wide, high) = (960 ~/ (480 ~/ (480 / info.cols)), 480 / info.rows);
    var found = 0;
    final cell = 480 / info.cols * 2;
    for (var y = (row * high).ceil(); y < ((row + 1) * high).floor(); y++) {
      for (var x = (from * cell).ceil(); x < (to * cell).floor(); x++) {
        final at = (y * 960 + x) * 4;
        final near = [16, 8, 0].indexed.every((it) => (picture.getUint8(at + it.$1) - ((rgb >> it.$2) & 0xff)).abs() < 40);
        if (near) found++;
      }
    }
    expect(wide, greaterThan(0));
    return found;
  }

  testWidgets('pictures', (tester) async {
    await show(tester);
    Future<ByteData> after(String output) async {
      terminal.writeText(output);
      await tester.pump();
      // They are decoded apart from the test's own time.
      await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 100)));
      await tester.pump();
      return picture(tester, 'pictures');
    }

    int all(ByteData shot, int from, int to, int rgb) => [for (var row = 0; row < 6; row++) count(shot, row, from, to, rgb)].reduce((a, b) => a + b);
    // Two pixels, blue and green, over 2 columns and 2 rows, and a cell of text beside them.
    var shot = await after('\x1b[?25l\x1b[2;2H\x1b_Ga=T,f=24,s=2,v=1,c=2,r=2,C=1;AAD/AP8A\x1b\\\x1b[2;5H█');
    final cell = count(shot, 1, 4, 5, const TerminalTheme().foreground);
    expect(cell, greaterThan(100));
    for (final rgb in [0x0000ff, 0x00ff00]) {
      expect(count(shot, 1, 1, 3, rgb) + count(shot, 2, 1, 3, rgb), greaterThan(cell));
      expect(count(shot, 0, 0, 10, rgb) + count(shot, 4, 0, 10, rgb), 0);
    }
    shot = await after('\x1b_Ga=d\x1b\\');
    expect(all(shot, 0, 10, 0x0000ff), 0);
    // Behind text.
    shot = await after('\x1b[H\x1b[2J\x1b_Ga=T,z=-1,f=24,s=1,v=1,c=2,r=1,C=1;AAD/\x1b\\█');
    expect(count(shot, 0, 0, 1, const TerminalTheme().foreground), greaterThan(cell * 0.8));
    expect(count(shot, 0, 1, 2, 0x0000ff), greaterThan(cell * 0.8));
    // With characters as places, which nobody should see where the picture is transparent.
    shot = await after('\x1bc\x1b[?25l\x1b_Ga=T,U=1,q=2,i=1,f=32,s=1,v=1,c=2,r=1;AAAAAA==\x1b\\\x1b[38;2;255;0;0m\u{10eeee}\u0305\u0305\u{10eeee}\x1b[m');
    expect(count(shot, 0, 0, 4, const TerminalTheme().background), count(shot, 1, 0, 4, const TerminalTheme().background));
    // A file: PNG of one red pixel.
    const png = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC';
    shot = await after('\x1bc\x1b[?25l\x1b_Ga=T,f=100,c=2,r=1;$png\x1b\\');
    expect(count(shot, 0, 0, 2, 0xff0000), greaterThan(cell * 1.6));
    take();
    terminal.writeText('\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\');
    expect(take(), '\x1b_Gi=31;OK\x1b\\');
  });

  testWidgets('finding', (tester) async {
    final state = await show(tester);
    terminal.writeText([for (var at = 0; at < 100; at++) 'line $at'].join('\r\n'));
    await tester.pump();
    expect(state.find('LINE 9'), isTrue);
    expect((state.selectedText, terminal.info().offset), ('line 9', 0));
    // The oldest one that begins so, which is far above.
    for (var at = 0; at < 10; at++) {
      expect(state.find('line 9'), isTrue);
    }
    await tester.pump();
    expect(terminal.info().offset, greaterThan(50));
    expect(state.find('LINE', matchCase: true), isFalse);
    expect(state.find('nothing'), isFalse);
    expect(state.selectedText, 'line 9');
  });

  testWidgets('blocks fill their cells', (tester) async {
    await show(tester);
    terminal.writeText('\x1b[?25l\x1b[38;2;0;220;0;48;2;200;0;0m${('▀' * 10 + '\r\n') * 3}');
    await tester.pump();
    final data = await picture(tester, 'blocks');
    // Down a column: each colour in turn, and nothing between them.
    final seen = <int>[];
    for (var y = 0; y < 90; y++) {
      final at = (y * 960 + 21) * 4;
      final color = data.getUint8(at) << 16 | data.getUint8(at + 1) << 8 | data.getUint8(at + 2);
      if (seen.isEmpty || seen.last != color) seen.add(color);
    }
    expect(seen, [0x00dc00, 0xc80000, 0x00dc00, 0xc80000, 0x00dc00, 0xc80000]);
  });

  testWidgets('it fits, draws, and tells the program its size', (tester) async {
    (int, int)? size;
    terminal.onResize = (cols, rows) => size = (cols, rows);
    await show(tester);
    final info = terminal.info();
    expect(size, (info.cols, info.rows));
    expect(info.cols, inInclusiveRange(30, 70));
    terminal.writeText(
      '\x1b[?25l\x1b[48;2;200;0;0m  \x1b[0m \x1b[38;2;0;220;0m여울 abc █\x1b[0m\r\n'
      'e\u0301 \x1b[4:3;58;2;255;160;0mcurly\x1b[0m \x1b[7mback\x1b[0m \x1b[1mbold\x1b[0m \x1b[3mitalic\x1b[0m \x1b[4:2mtwo\x1b[0m \x1b[9mgone\x1b[0m',
    );
    await tester.pump();
    final shot = await picture(tester, 'draws');
    expect(count(shot, 0, 0, 2, 0xc80000), greaterThan(100));
    expect(count(shot, 0, 3, 5, 0xc80000), 0);
    for (final (from, to) in [(3, 5), (5, 7), (8, 9), (12, 13)]) {
      expect(count(shot, 0, from, to, 0x00dc00), greaterThan(5), reason: '$from');
    }
    expect(count(shot, 1, 2, 7, 0xffa000), greaterThan(5));
    expect(count(shot, 1, 8, 12, 0xd8dbe2), greaterThan(100));
  });

  testWidgets('a change is drawn like everything', (tester) async {
    await show(tester);
    terminal.writeText('one\r\ntwo\r\nthree');
    await tester.pump();
    terminal.writeText('\x1b[2;1Hzwei\x1b[5;5H');
    await tester.pump();
    final part = await picture(tester, 'part');
    final node = Focus.of(tester.element(find.byType(MouseRegion).last));
    expect(node.hasFocus, true);
    // Another terminal with the same text, all of it drawn at once.
    final other = Terminal()..writeText('one\r\nzwei\r\nthree\x1b[5;5H');
    final before = terminal;
    terminal = other;
    await show(tester);
    await tester.pump();
    final all = await picture(tester, 'all');
    expect(listEquals(part.buffer.asUint8List(), all.buffer.asUint8List()), true);
    before.dispose();
  });

  testWidgets('Korean is sent once', (tester) async {
    final state = await show(tester);
    void field(String text, [int? from]) => tester.testTextInput.updateEditingValue(
      TextEditingValue(
        text: '  $text',
        selection: TextSelection.collapsed(offset: text.length + 2),
        composing: from == null ? TextRange.empty : TextRange(start: from + 2, end: text.length + 2),
      ),
    );
    for (final part in ['ㅎ', '하', '한']) {
      field(part, 0);
    }
    expect(take(), '');
    await tester.pump();
    final shot = await picture(tester, 'korean');
    expect(count(shot, 0, 0, 2, 0xd8dbe2), greaterThan(20));
    // The next syllable: the first is done while the second is composed.
    field('한');
    field('한ㄱ', 1);
    field('한글', 1);
    expect(take(), '한');
    field('한글');
    expect(take(), '글');
    // Android replaces a word that was typed before.
    field('한국');
    expect(take(), '\x7f국');
    // A keyboard on a screen deletes.
    tester.testTextInput.updateEditingValue(const TextEditingValue(text: ' ', selection: TextSelection.collapsed(offset: 1)));
    expect(take(), '\x7f\x7f\x7f');
    // A paste or a click in the middle of a syllable loses nothing.
    field('가', 0);
    state.paste('!');
    expect(take(), '가!');
  });

  // What Flutter tells on iOS 26.2 when the keys of its Korean keyboard are pressed: see tool/ios.
  testWidgets('Korean on iOS, as recorded', (tester) async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    try {
      await show(tester);
      Future<void> field(String values) async {
        for (final text in values.split('|')) {
          tester.testTextInput.updateEditingValue(
            TextEditingValue(
              text: text,
              selection: TextSelection.collapsed(offset: text.length),
            ),
          );
          await tester.pump(const Duration(milliseconds: 2));
        }
        await tester.pump(const Duration(milliseconds: 100));
      }

      // Each syllable is sent once, when it is done.
      for (final key in ['  ㄱ', ' |  |  가', ' |  |  갑', ' |  |  값']) {
        await field(key);
        expect(take(), '');
      }
      await tester.testTextInput.receiveAction(TextInputAction.newline);
      await field('  값\n');
      expect(take(), '값\r');
      await field('  ㅎ| |  |  하| |  |  한| |  |  하나');
      expect(take(), '하');
      // Backspace gives the syllable before it its consonant back.
      await field('  |  가| |  |  간');
      expect(take(), '\x7f');
      await field(' |  |  가| |  |  ㄱ');
      expect(take(), '');
      await field('  ㄱㄷ|  |  ㄱ|  ㄱ다|  ㄱ다\n');
      expect(take(), 'ㄱ다\r');
      await field('  ㅇ| |  |  아| |  |  안|  안ㄴ|  |  안|  안녀|  |  안|  안녕|  안녕ㅎ|  안|  안녕|  안녕하');
      expect(take(), '안녕');
      // One that leaves nothing in its place, with nothing in the field after it.
      await field('  안녕');
      await field('  안');
      expect(take(), '\x7f\x7f');
    } finally {
      debugDefaultTargetPlatformOverride = null;
    }
  });

  testWidgets('keys', (tester) async {
    await show(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowUp);
    await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyC);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    expect(take(), '\r\x1b[A\x7f\x03\x1b[Z');
    // What types is left to the platform, and comes from the field.
    expect(await tester.sendKeyEvent(LogicalKeyboardKey.keyA), false);
    expect(take(), '');
    // Enter in the middle of a syllable, which the platform gives back when the syllable is done.
    tester.testTextInput.updateEditingValue(
      const TextEditingValue(text: '  글', selection: TextSelection.collapsed(offset: 3), composing: TextRange(start: 2, end: 3)),
    );
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    expect(take(), '');
    tester.testTextInput.updateEditingValue(const TextEditingValue(text: '  글', selection: TextSelection.collapsed(offset: 3)));
    await tester.testTextInput.receiveAction(TextInputAction.newline);
    expect(take(), '글\r');
  });

  testWidgets('selecting, the wheel and the scrollback', (tester) async {
    final state = await show(tester);
    terminal.writeText('hello world\r\n둘째 줄');
    await tester.pump();
    final info = terminal.info();
    final box = tester.getRect(find.byType(TerminalView));
    Offset at(int row, int col) => box.topLeft + Offset((col + 0.5) * (480 / info.cols), (row + 0.5) * (240 / info.rows));
    final drag = await tester.startGesture(at(0, 6), kind: PointerDeviceKind.mouse);
    await drag.moveTo(at(1, 3));
    await drag.up();
    expect(state.selectedText, 'world\n둘째');
    await tester.pump(const Duration(seconds: 1));
    for (var click = 0; click < 2; click++) {
      await tester.tapAt(at(0, 8), kind: PointerDeviceKind.mouse);
    }
    expect(state.selectedText, 'world');
    // It stays with its text when more comes.
    terminal.writeText('\r\nmore' * 30);
    await tester.pump();
    expect(state.selectedText, 'world');
    final mouse = TestPointer(1, PointerDeviceKind.mouse)..hover(at(2, 2));
    await tester.sendEventToBinding(mouse.scroll(const Offset(0, -2000)));
    await tester.pump();
    expect(terminal.info().offset, terminal.info().history);
    // For a program that has asked, the wheel and clicks are its.
    terminal.writeText('\x1b[?1000h\x1b[?1006h');
    await tester.pump();
    take();
    await tester.tapAt(at(2, 3), kind: PointerDeviceKind.mouse);
    expect(take(), '\x1b[<0;4;3M\x1b[<0;4;3m');
  });

  testWidgets('selecting with a finger', (tester) async {
    final state = await show(tester);
    terminal.writeText('\r\n\r\n\r\nhello world and more');
    await tester.pump();
    final info = terminal.info();
    final box = tester.getRect(find.byType(TerminalView));
    Offset at(int row, int col) => box.topLeft + Offset((col + 0.5) * (480 / info.cols), (row + 0.5) * (240 / info.rows));
    var finger = await tester.startGesture(at(3, 7));
    await tester.pump(const Duration(seconds: 1));
    expect(state.selectedText, 'world');
    await finger.up();
    await tester.pump();
    expect(find.text('Copy'), findsOneWidget);
    // The knob at the end, which is below its row, and then the one at the start.
    finger = await tester.startGesture(at(4, 11));
    await tester.pump();
    expect(find.text('Copy'), findsNothing);
    await finger.moveTo(at(4, 14));
    await finger.up();
    await tester.pump();
    expect(state.selectedText, 'world and');
    finger = await tester.startGesture(at(4, 6));
    await finger.moveTo(at(4, 0));
    await finger.up();
    await tester.pump();
    expect(state.selectedText, 'hello world and');
    String? copied;
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') copied = (call.arguments as Map)['text'] as String;
      return null;
    });
    await tester.tap(find.text('Copy'));
    await tester.pump();
    expect([copied, state.selectedText], ['hello world and', '']);
    expect(find.text('Copy'), findsNothing);
    // One that moves scrolls, however long it takes.
    terminal.writeText('\r\nmore' * 60);
    await tester.pump();
    finger = await tester.startGesture(at(1, 1));
    await finger.moveBy(const Offset(0, 90));
    await tester.pump(const Duration(seconds: 1));
    await finger.up();
    expect(state.selectedText, '');
    expect(terminal.info().offset, greaterThan(1));
  });

  test('differences', () {
    expect(difference('ab', 'ab'), '');
    expect(difference('ab한', 'ab하나'), '\x7f하나');
    expect(difference('', 'a\nb'), 'a\rb');
  });

  testWidgets('speed', (tester) async {
    await show(tester, size: const Size(800, 600));
    final info = terminal.info();
    final times = <int>[];
    for (var step = 0; step < 200; step++) {
      final frame = StringBuffer('\x1b[H');
      for (var row = 0; row < info.rows; row++) {
        final text = 'row ${row * 7919 + step * 104729} 한글과 ascii text 여울 $step';
        frame.write('\x1b[38;5;${16 + (row + step) % 216}m$text${row + 1 < info.rows ? '\r\n' : ''}');
      }
      final data = utf8.encode(frame.toString());
      final watch = Stopwatch()..start();
      terminal.write(data);
      await tester.pump();
      times.add(watch.elapsedMicroseconds);
    }
    times.sort();
    // ignore: avoid_print
    print('${info.cols} x ${info.rows}, every row changes: ${times[100] / 1000} ms a frame in a debug build, without the raster thread');
  }, skip: Platform.environment['YEOUL_BENCH'] == null);
}
