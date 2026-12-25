import 'dart:async';
import 'dart:convert';
import 'dart:ffi' show Uint32Pointer;
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'bindings.dart' as native;
import 'keys.dart' as keys;
import 'painter.dart';
import 'pictures.dart';
import 'terminal.dart';

/// Shows a [Terminal], and gives it what is typed. As many columns and rows as fit are in it.
class TerminalView extends StatefulWidget {
  const TerminalView(
    this.terminal, {
    super.key,
    this.theme = const TerminalTheme(),
    this.fontFamily,
    this.fontSize = 13,
    this.lineHeight = 1.2,
    this.focusNode,
    this.autofocus = false,
    this.optionIsMeta = false,
  });

  final Terminal terminal;
  final TerminalTheme theme;

  /// One with characters of the same width. Without it, the platform's own.
  final String? fontFamily;
  final double fontSize, lineHeight;
  final FocusNode? focusNode;
  final bool autofocus;

  /// On a Mac: Option is Alt for programs, and types no special characters.
  final bool optionIsMeta;

  @override
  State<TerminalView> createState() => TerminalViewState();
}

/// A cell by the number of its row, so that it stays when output comes.
typedef _Place = ({int row, int col});

bool _before(_Place a, _Place b) => a.row < b.row || (a.row == b.row && a.col < b.col);

class TerminalViewState extends State<TerminalView> with TextInputClient {
  final _repaint = ValueNotifier(0);
  RowPainter? _painter;
  late final _pictures = Pictures(() {
    if (mounted) _repaint.value++;
  });
  late TerminalInfo _info;
  FocusNode? _ownNode;
  FocusNode get _node => widget.focusNode ?? (_ownNode ??= FocusNode(debugLabel: 'terminal'));
  Terminal get _terminal => widget.terminal;
  bool get _mac => defaultTargetPlatform == TargetPlatform.macOS || defaultTargetPlatform == TargetPlatform.iOS;

  @override
  void initState() {
    super.initState();
    _start();
    _node.addListener(_focusChanged);
  }

  void _start() {
    _terminal
      ..setTheme(widget.theme)
      ..addListener(_schedule);
    native.look(_terminal.handle, 1);
    _info = _terminal.info();
  }

  @override
  void didUpdateWidget(TerminalView old) {
    super.didUpdateWidget(old);
    if (old.focusNode != widget.focusNode) {
      (old.focusNode ?? _ownNode)?.removeListener(_focusChanged);
      _node.addListener(_focusChanged);
    }
    if (old.terminal != _terminal) {
      old.terminal.removeListener(_schedule);
      _selection = null;
      _menuAt = null;
      _pictures.clear();
      _start();
      _tellSize();
      _all = true;
    } else if (old.theme != widget.theme) {
      _terminal.setTheme(widget.theme);
    }
    if (old.fontFamily != widget.fontFamily || old.fontSize != widget.fontSize || old.lineHeight != widget.lineHeight) _dropPainter();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final ratio = MediaQuery.devicePixelRatioOf(context);
    if (ratio != _ratio) {
      _ratio = ratio;
      _dropPainter();
    }
  }

  double _ratio = 0;

  void _dropPainter() {
    _painter?.dispose();
    _painter = null;
  }

  @override
  void dispose() {
    _press?.cancel();
    _taken?.cancel();
    _terminal.removeListener(_schedule);
    _node.removeListener(_focusChanged);
    _input?.close();
    _ownNode?.dispose();
    _painter?.dispose();
    _pictures.clear();
    _repaint.dispose();
    super.dispose();
  }

  /// Programs ask how many pixels a cell has, and how many cells a picture takes follows from it.
  void _tellSize() {
    final painter = _painter;
    if (painter == null) return;
    final cell = painter.cell * _ratio;
    native.setPictures(_terminal.handle, pictureLimit, cell.width.round(), cell.height.round());
  }

  RowPainter _fonts() {
    if (_painter case final known?) return known;
    final made = _painter = _newPainter();
    _tellSize();
    return made;
  }

  RowPainter _newPainter() => RowPainter(
    TextStyle(
      fontFamily:
          widget.fontFamily ??
          (_mac
              ? 'Menlo'
              : defaultTargetPlatform == TargetPlatform.windows
              ? 'Consolas'
              : 'monospace'),
      fontFamilyFallback: const ['Menlo', 'Consolas', 'DejaVu Sans Mono', 'Noto Sans Mono CJK KR', 'Apple SD Gothic Neo', 'Malgun Gothic', 'monospace'],
      fontSize: widget.fontSize,
      height: widget.lineHeight,
      leadingDistribution: TextLeadingDistribution.even,
    ),
    _ratio,
  );

  // Frames.

  bool _scheduled = false;
  bool _all = true;

  /// When a program began to draw a frame that isn't complete yet.
  Duration? _waits;

  /// Has it look at the terminal with the next frame: once for all that comes until then.
  void _schedule() {
    if (_scheduled || !mounted) return;
    _scheduled = true;
    SchedulerBinding.instance.scheduleFrameCallback((time) {
      _scheduled = false;
      if (mounted) _look(time);
    });
  }

  void _look(Duration time, {bool insist = false}) {
    final painter = _painter;
    if (painter == null) return;
    final late = _waits != null && time - _waits! > const Duration(seconds: 1);
    if (native.look(_terminal.handle, insist || late ? 1 : 0) == 0) {
      _waits ??= time;
      _schedule();
      return;
    }
    _waits = null;
    _info = _terminal.info();
    if (_info.paletteChanged || painter.length == 0) {
      painter.palette.setAll(0, native.palette(_terminal.handle).asTypedList(259));
      _all = true;
    }
    painter.update(_terminal, _info.rows, all: _all);
    native.drawn(_terminal.handle);
    _pictures.look(_terminal);
    _all = false;
    _repaint.value++;
    _placeInput();
  }

  void _fit(Size size) {
    final painter = _fonts();
    final cols = math.max(2, size.width ~/ painter.cell.width);
    final rows = math.max(1, size.height ~/ painter.cell.height);
    if (cols != _info.cols || rows != _info.rows || painter.length == 0) {
      _terminal.resize(cols, rows);
      _look(Duration.zero, insist: true);
    }
  }

  @override
  Widget build(BuildContext context) => Focus(
    focusNode: _node,
    autofocus: widget.autofocus,
    onKeyEvent: _onKey,
    child: Stack(
      alignment: Alignment.topLeft,
      fit: StackFit.passthrough,
      children: [
        _surface(),
        if (_menuAt case final top?)
          Positioned(
            top: top,
            left: 0,
            right: 0,
            child: Center(heightFactor: 1, child: _menu()),
          ),
      ],
    ),
  );

  Widget _surface() => MouseRegion(
    cursor: SystemMouseCursors.text,
    child: Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: _down,
      onPointerMove: _move,
      onPointerHover: _hover,
      onPointerUp: _up,
      onPointerCancel: (_) {
        _press?.cancel();
        _drag = null;
      },
      onPointerSignal: (event) {
        if (event is! PointerScrollEvent) return;
        // One of all that are under the pointer.
        GestureBinding.instance.pointerSignalResolver.register(event, (_) => _wheelBy(event.scrollDelta.dy, event.localPosition));
      },
      onPointerPanZoomUpdate: (event) => _wheelBy(-event.panDelta.dy, event.localPosition),
      child: LayoutBuilder(
        builder: (context, box) {
          final size = box.constrain(const Size(640, 400));
          _fit(size);
          return Semantics(
            textField: true,
            multiline: true,
            label: 'terminal',
            child: RepaintBoundary(
              child: CustomPaint(size: size, painter: _ViewPainter(this, _repaint)),
            ),
          );
        },
      ),
    ),
  );

  void _paint(Canvas canvas, Size size) {
    final painter = _painter;
    if (painter == null || painter.length == 0) return;
    final cell = painter.cell;
    canvas
      ..clipRect(Offset.zero & size)
      ..drawRect(Offset.zero & size, Paint()..color = opaque(painter.palette[257]));
    _pictures.paint(canvas, cell, behind: true);
    for (var at = 0; at < painter.length; at++) {
      canvas.save();
      canvas.translate(0, at * cell.height);
      painter.paint(canvas, at);
      canvas.restore();
    }
    _pictures.paint(canvas, cell, behind: false);
    final shape = _info.cursorShape == CursorShape.standard ? CursorShape.block : _info.cursorShape;
    for (var at = 0; at < painter.length; at++) {
      canvas.save();
      canvas.translate(0, at * cell.height);
      final selected = _selected(at);
      if (selected != null) {
        // Over the letters but see-through, so that a new selection draws no row again.
        final rect = Rect.fromLTRB(selected.$1 * cell.width, 0, selected.$2 * cell.width, cell.height);
        canvas.drawRect(rect, Paint()..color = opaque(widget.theme.selection).withValues(alpha: 0.55));
      }
      if (_info.cursorRow == at) {
        final x = _info.cursorCol * cell.width;
        if (_draft.isNotEmpty) {
          painter.draft(canvas, _draft, x);
        } else if (_info.cursorVisible) {
          _cursor(canvas, painter, shape, at, x);
        }
      }
      canvas.restore();
    }
    final knob = Paint()..color = opaque(painter.palette[258]);
    for (final at in _knobs()) {
      if (at != null) canvas.drawCircle(at, 6, knob);
    }
  }

  void _cursor(Canvas canvas, RowPainter painter, CursorShape shape, int at, double x) {
    final cell = painter.cell;
    final width = painter.columns(_terminal, at, _info.cursorCol) * cell.width;
    final paint = Paint()..color = opaque(painter.palette[258]);
    if (!_node.hasFocus) {
      canvas.drawRect(Rect.fromLTWH(x, 0, width, cell.height).deflate(0.5), paint..style = PaintingStyle.stroke);
    } else if (shape == CursorShape.block) {
      canvas.drawRect(Rect.fromLTWH(x, 0, width, cell.height), paint);
      painter.under(canvas, _terminal, at, _info.cursorCol, painter.palette[257]);
    } else if (shape == CursorShape.bar) {
      canvas.drawRect(Rect.fromLTWH(x, 0, 2, cell.height), paint);
    } else {
      canvas.drawRect(Rect.fromLTWH(x, cell.height - 2, width, 2), paint);
    }
  }

  // What goes to the program.

  void _send(Uint8List data) {
    if (data.isNotEmpty) _terminal.onData?.call(data);
  }

  /// For what a person typed: then the newest output is what they want to see.
  void _type(Uint8List data) {
    if (data.isEmpty) return;
    _select(null);
    if (_info.offset > 0) _terminal.scrollTo(0);
    _send(data);
  }

  /// Text as if it was pasted.
  void paste(String text) {
    _settle();
    _type(_terminal.encodePaste(text));
  }

  // Keys.

  /// The key that the platform has now, and may give back in `performSelector` or `performAction`.
  Uint8List? _pending;

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    final modifiers = keys.modifiersNow();
    final held = modifiers & 15;
    if (event is! KeyUpEvent && _own(event, held)) return KeyEventResult.handled;
    final (name, code) = keys.names(event, modifiers);
    final kind = event is KeyUpEvent ? 2 : (event is KeyRepeatEvent ? 1 : 0);
    final answer = _terminal.key(name, code, modifiers: modifiers, event: kind, mac: _mac, optionIsMeta: widget.optionIsMeta);
    if (kind != 2 && _draft.isNotEmpty) {
      // An input method that is composing gets every key first.
      _pending = answer is KeySends ? answer.data : null;
      return KeyEventResult.skipRemainingHandlers;
    }
    _pending = null;
    switch (answer) {
      case KeySends(:final data):
        if (kind == 2) {
          _send(data);
        } else {
          _type(data);
          _clearField();
        }
        return KeyEventResult.handled;
      case KeyTypes():
        // Not for shortcuts, but for the platform, which makes text of it.
        return KeyEventResult.skipRemainingHandlers;
      case null:
        return KeyEventResult.ignored;
    }
  }

  void _pasteClipboard() {
    Clipboard.getData(Clipboard.kTextPlain).then((data) {
      if (mounted && data?.text != null) paste(data!.text!);
    });
  }

  /// Keys for the terminal itself.
  bool _own(KeyEvent event, int held) {
    final key = event.physicalKey;
    final page = key == PhysicalKeyboardKey.pageUp ? 1 : (key == PhysicalKeyboardKey.pageDown ? -1 : 0);
    if (page != 0 && held == keys.shift && !_info.alternateScreen) {
      _terminal.scrollTo(_info.offset + page * math.max(1, _info.rows - 1));
      return true;
    }
    if (held != (_mac ? keys.meta : keys.control | keys.shift)) return false;
    if (key == PhysicalKeyboardKey.keyC && _selection != null) {
      Clipboard.setData(ClipboardData(text: selectedText));
      return true;
    }
    if (key == PhysicalKeyboardKey.keyV) {
      _pasteClipboard();
      return true;
    }
    if (key == PhysicalKeyboardKey.keyA && _mac) {
      selectAll();
      return true;
    }
    return false;
  }

  // Text, from the platform's input methods. What they have in their field is the only source of it, as for the browser's view:
  // `_sent` is the part that the program has, and what is different is sent, a DEL for each character that is gone.

  /// Something to delete, as keyboards on a screen tell of a deletion only if there was something.
  static const _base = '  ';
  TextInputConnection? _input;
  String _sent = _base;
  String _draft = '';
  TextEditingValue _field = const TextEditingValue(text: _base, selection: TextSelection.collapsed(offset: 2));

  void _focusChanged() {
    final focused = _node.hasFocus;
    if (focused) {
      _open();
    } else {
      _settle();
      _input?.close();
      _input = null;
    }
    _send(_terminal.focus(focused));
    _repaint.value++;
  }

  void _open() {
    if (_input?.attached ?? false) {
      _input!.show();
      return;
    }
    _input = TextInput.attach(
      this,
      TextInputConfiguration(
        viewId: View.of(context).viewId,
        inputType: TextInputType.multiline,
        inputAction: TextInputAction.newline,
        autocorrect: false,
        enableSuggestions: false,
        enableIMEPersonalizedLearning: false,
        smartDashesType: SmartDashesType.disabled,
        smartQuotesType: SmartQuotesType.disabled,
        keyboardAppearance: Brightness.dark,
      ),
    )..show();
    _clearField();
    _placeInput();
  }

  void _clearField() {
    _taken?.cancel();
    _take = null;
    _sent = _base;
    _draft = '';
    _field = const TextEditingValue(text: _base, selection: TextSelection.collapsed(offset: 2));
    if (_input?.attached ?? false) _input!.setEditingState(_field);
  }

  /// Where the platform shows the candidates.
  void _placeInput() {
    final (input, painter) = (_input, _painter);
    final box = context.findRenderObject();
    if (input == null || !input.attached || painter == null || box is! RenderBox || !box.hasSize) return;
    final cell = painter.cell;
    final at = Offset(_info.cursorCol * cell.width, math.min(_info.cursorRow, _info.rows - 1) * cell.height);
    input
      ..setEditableSizeAndTransform(box.size, box.getTransformTo(null))
      ..setCaretRect(at & cell)
      ..setComposingRect(at & cell);
  }

  /// Sends what is being composed as it is: it was on the screen, so whoever typed it takes it for typed.
  void _settle() {
    _believe();
    if (_draft.isEmpty) return;
    final text = _draft;
    _clearField();
    _type(utf8.encode(text));
    _repaint.value++;
  }

  @override
  void updateEditingValue(TextEditingValue value) {
    _field = value;
    if (_ios) return _ofIos(value.text);
    final composing = value.composing.isValid && !value.composing.isCollapsed ? value.composing : TextRange.empty;
    final draft = composing.isValid ? composing.textInside(value.text) : '';
    final done = composing.isValid ? composing.textBefore(value.text) + composing.textAfter(value.text) : value.text;
    final sent = _sent;
    _sent = done;
    _draft = draft;
    final data = difference(sent, done);
    if (data.isNotEmpty) _type(utf8.encode(data));
    // It would grow for ever, and a deletion needs something to delete.
    if (draft.isEmpty && (done.length > 64 || done.length < _base.length)) _clearField();
    _repaint.value++;
  }

  bool get _ios => defaultTargetPlatform == TargetPlatform.iOS;
  static final _syllable = RegExp(r'[\u3131-\u318e\uac00-\ud7a3]$');

  /// What was taken from the field waits here for what comes in its place.
  Timer? _taken;
  void Function()? _take;
  void _believe() {
    _taken?.cancel();
    final take = _take;
    _take = null;
    take?.call();
  }

  /// The Korean keyboard of iOS composes nothing: it takes the last syllable away, often with the character before it, and types both
  /// anew. So the last syllable is held until the next key, and a field that got shorter isn't believed at once.
  void _ofIos(String text) {
    _taken?.cancel();
    _take = null;
    final enter = text.endsWith('\n');
    if (enter) text = text.substring(0, text.length - 1);
    final held = !enter && _syllable.hasMatch(text) ? text.substring(text.length - 1) : '';
    final done = text.substring(0, text.length - held.length);
    if (!enter && done.length < _sent.length + (held.isEmpty ? _draft.length : 0)) {
      _take = () => _give(done, held);
      _taken = Timer(const Duration(milliseconds: 40), _believe);
      return;
    }
    _give(done, held);
    if (!enter) return;
    _pending = null;
    _clearField();
    _type(_enter());
  }

  void _give(String done, String held) {
    final data = difference(_sent, done);
    _sent = done;
    _draft = held;
    if (data.isNotEmpty) _type(utf8.encode(data));
    if (held.isEmpty && (done.length > 64 || done.length < _base.length)) _clearField();
    _repaint.value++;
  }

  @override
  void performAction(TextInputAction action) {
    // iOS types the end of the line as well, after this.
    if (_ios) return;
    final pending = _pending;
    _pending = null;
    _settle();
    _clearField();
    _type(pending ?? _enter());
  }

  Uint8List _enter() => switch (_terminal.key('Enter', 'Enter', mac: _mac)) {
    KeySends(:final data) => data,
    _ => Uint8List(0),
  };

  /// On a Mac: a key that the input method didn't want.
  @override
  void performSelector(String selector) {
    final pending = _pending;
    _pending = null;
    if (pending != null) _type(pending);
  }

  @override
  TextEditingValue get currentTextEditingValue => _field;
  @override
  AutofillScope? get currentAutofillScope => null;
  @override
  void connectionClosed() => _input = null;
  @override
  void performPrivateCommand(String action, Map<String, dynamic> data) {}
  @override
  void showAutocorrectionPromptRect(int start, int end) {}
  @override
  void updateFloatingCursor(RawFloatingCursorPoint point) {}

  // The pointer.

  ({_Place from, _Place to, _Place anchorFrom, _Place anchorTo, bool block})? _selection;
  ({_Place from, _Place to, int clicks})? _drag;
  int? _button;
  _Place? _reported;
  double _wheel = 0;
  int _clicks = 0;

  // A finger: a long press selects, and knobs at both ends change it.
  bool _finger = false;
  Timer? _press;
  Offset _pressedAt = Offset.zero;
  double? _menuAt;

  /// How far a finger on a knob is below the row that it means.
  Offset _lift = Offset.zero;
  Duration _clickedAt = Duration.zero;
  Offset _clickedPlace = Offset.zero;

  ({int row, int col}) _cell(Offset at) {
    final cell = _fonts().cell;
    return (row: (at.dy / cell.height).floor().clamp(0, _info.rows - 1), col: (at.dx / cell.width).floor().clamp(0, _info.cols - 1));
  }

  _Place _place(Offset at) {
    final cell = _cell(at);
    return (row: _info.top + cell.row, col: cell.col);
  }

  /// Whether the program gets the mouse. Shift takes it back, and Option on a Mac.
  bool _reports(PointerEvent event) {
    final modifiers = keys.modifiersNow();
    return _info.mouse && event.kind != PointerDeviceKind.touch && modifiers & keys.shift == 0 && !(_mac && modifiers & keys.alt != 0);
  }

  /// Where the knobs are, below the ends of the selection. Null for one that isn't in view.
  List<Offset?> _knobs() {
    final selection = _selection;
    if (!_finger || selection == null) return const [null, null];
    final cell = _fonts().cell;
    Offset? knob(int row, int col) {
      final at = row - _info.top;
      return at < 0 || at >= _info.rows ? null : Offset(col * cell.width, (at + 1) * cell.height + 6);
    }

    return [knob(selection.from.row, selection.from.col), knob(selection.to.row, selection.to.col + 1)];
  }

  /// Takes hold of the knob under a finger, if one is there.
  bool _pull(Offset at) {
    final knobs = _knobs();
    final far = [for (final knob in knobs) knob == null ? double.infinity : (knob - at).distance];
    final which = far[0] < far[1] ? 0 : 1;
    if (far[which] > 24) return false;
    final other = which == 0 ? _selection!.to : _selection!.from;
    _drag = (from: other, to: other, clicks: 1);
    _lift = Offset(0, _fonts().cell.height / 2 + 6);
    _offer(false);
    return true;
  }

  void _offer(bool show) {
    final selection = _selection;
    double? top;
    if (show && selection != null) {
      final height = _fonts().cell.height;
      final above = (selection.from.row - _info.top) * height - 48;
      final below = (selection.to.row - _info.top + 1) * height + 18;
      top = above >= 0 ? above : math.max(0, math.min(below, _info.rows * height - 44));
    }
    if (top != _menuAt && mounted) setState(() => _menuAt = top);
  }

  Widget _menu() {
    final words = Localizations.of<WidgetsLocalizations>(context, WidgetsLocalizations) ?? const DefaultWidgetsLocalizations();
    final color = opaque(widget.theme.foreground);
    Widget item(String label, VoidCallback act) => Semantics(
      button: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: act,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
          child: Text(
            label,
            style: TextStyle(color: color, fontSize: 14, height: 1.2, decoration: TextDecoration.none),
          ),
        ),
      ),
    );
    return Directionality(
      textDirection: words.textDirection,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: Color.alphaBlend(color.withValues(alpha: 0.18), opaque(widget.theme.background)),
          borderRadius: BorderRadius.circular(8),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            item(words.copyButtonLabel, () {
              Clipboard.setData(ClipboardData(text: selectedText));
              _select(null);
            }),
            item(words.pasteButtonLabel, _pasteClipboard),
            item(words.selectAllButtonLabel, () {
              selectAll();
              _offer(true);
            }),
          ],
        ),
      ),
    );
  }

  void _report(MouseEvent kind, int button, PointerEvent event) {
    final cell = _cell(event.localPosition);
    if (kind == MouseEvent.move && cell == _reported) return;
    _reported = cell;
    _send(_terminal.mouse(kind, button, cell.row, cell.col, modifiers: keys.modifiersNow()));
  }

  void _down(PointerDownEvent event) {
    _settle();
    final finger = event.kind == PointerDeviceKind.touch;
    _press?.cancel();
    _lift = Offset.zero;
    if (finger && _pull(event.localPosition)) return;
    _finger = finger;
    _offer(false);
    if (_node.hasFocus) {
      _open();
    } else {
      _node.requestFocus();
    }
    if (_reports(event)) {
      _button = switch (event.buttons) {
        kSecondaryMouseButton => 2,
        kMiddleMouseButton => 1,
        _ => 0,
      };
      _report(MouseEvent.down, _button!, event);
      return;
    }
    if (event.buttons != kPrimaryButton) return;
    final near = event.timeStamp - _clickedAt < kDoubleTapTimeout && (event.localPosition - _clickedPlace).distance < 6;
    _clicks = near ? _clicks % 3 + 1 : 1;
    _clickedAt = event.timeStamp;
    _clickedPlace = event.localPosition;
    final place = _place(event.localPosition);
    final modifiers = keys.modifiersNow();
    if (modifiers & (_mac ? keys.meta : keys.control) != 0) {
      final link = _terminal.linkAt(place.row - _info.screen, place.col);
      if (link != null) _terminal.onLink?.call(link);
      return;
    }
    // A finger scrolls, unless it was there twice.
    if (finger && _clicks == 1) {
      _select(null);
      _pressedAt = event.localPosition;
      _press = Timer(kLongPressTimeout, () {
        if (!mounted) return;
        HapticFeedback.selectionClick();
        // The keyboard may have come, and have moved the rows.
        final (from, to) = _around(_place(_pressedAt), 2);
        _drag = (from: from, to: to, clicks: 1);
        _select((from: from, to: to, anchorFrom: from, anchorTo: to, block: false));
      });
      return;
    }
    final (from, to) = _around(place, _clicks);
    _drag = (from: from, to: to, clicks: _clicks);
    _select(_clicks > 1 ? (from: from, to: to, anchorFrom: from, anchorTo: to, block: false) : null);
  }

  void _move(PointerMoveEvent event) {
    if (_button case final button?) return _report(MouseEvent.move, button, event);
    if ((event.localPosition - _pressedAt).distance > kTouchSlop) _press?.cancel();
    final drag = _drag;
    if (drag == null) {
      if (event.kind == PointerDeviceKind.touch) _wheelBy(-event.localDelta.dy, event.localPosition);
      return;
    }
    // While something is selected, the view follows a pointer above or below it.
    final at = event.localPosition - _lift;
    final y = at.dy;
    if (y < 0 || y > _info.rows * _fonts().cell.height) _terminal.scrollTo(_info.offset + (y < 0 ? 1 : -1));
    final (from, to) = _around(_place(at), drag.clicks);
    _select((
      from: _before(from, drag.from) ? from : drag.from,
      to: _before(drag.to, to) ? to : drag.to,
      anchorFrom: drag.from,
      anchorTo: drag.to,
      block: drag.clicks == 1 && keys.modifiersNow() & keys.alt != 0,
    ));
  }

  void _hover(PointerHoverEvent event) {
    if (_reports(event)) _report(MouseEvent.move, 3, event);
  }

  void _up(PointerUpEvent event) {
    if (_button case final button?) _report(MouseEvent.up, button, event);
    _button = null;
    _press?.cancel();
    if (_drag != null && _finger) _offer(true);
    _drag = null;
  }

  void _wheelBy(double pixels, Offset at) {
    _wheel += pixels / _fonts().cell.height;
    final rows = _wheel.truncate();
    if (rows == 0) return;
    _wheel -= rows;
    _offer(false);
    final cell = _cell(at);
    final data = _terminal.wheel(rows, cell.row, cell.col, modifiers: keys.modifiersNow());
    if (data != null) _send(data);
  }

  // Selecting.

  (_Place, _Place) _around(_Place at, int clicks) {
    if (clicks < 2) return (at, at);
    // More can have come since the last frame.
    final screen = _terminal.info().screen;
    final range = clicks == 3 ? _terminal.lineAt(at.row - screen) : _terminal.wordAt(at.row - screen, at.col);
    if (range == null) return (at, at);
    return ((row: screen + range.fromLine, col: range.fromCol), (row: screen + range.toLine, col: range.toCol));
  }

  /// Selects the next place of a text and moves the view there: an older one if [backwards], and on from the other end after the last one.
  /// While more is typed the place stays, if it still is one. False if there is none.
  bool find(String text, {bool backwards = true, bool matchCase = false}) {
    final screen = _terminal.info().screen;
    final at = _selection;
    final now = at == null ? null : (fromLine: at.from.row - screen, fromCol: at.from.col, toLine: at.to.row - screen, toCol: at.to.col);
    final found = _terminal.find(text, backwards: backwards, matchCase: matchCase, now: now);
    if (found == null) return false;
    _terminal.reveal(found.fromLine);
    final (from, to) = ((row: screen + found.fromLine, col: found.fromCol), (row: screen + found.toLine, col: found.toCol));
    _select((from: from, to: to, anchorFrom: from, anchorTo: to, block: false));
    return true;
  }

  void _select(({_Place from, _Place to, _Place anchorFrom, _Place anchorTo, bool block})? selection) {
    if (_selection == selection) return;
    _selection = selection;
    if (selection == null) _offer(false);
    _repaint.value++;
  }

  /// The columns of a row in view that are selected, from the first one to the one after the last.
  (int, int)? _selected(int at) {
    final selection = _selection;
    final row = _info.top + at;
    if (selection == null || row < selection.from.row || row > selection.to.row) return null;
    final (:from, :to, :block, anchorFrom: _, anchorTo: _) = selection;
    if (block) return (math.min(from.col, to.col), math.max(from.col, to.col) + 1);
    return (row == from.row ? from.col : 0, row == to.row ? to.col + 1 : _info.cols);
  }

  void selectAll() {
    final first = (row: _info.screen - _info.history, col: 0);
    final last = (row: _info.screen + _info.rows - 1, col: _info.cols - 1);
    _select((from: first, to: last, anchorFrom: first, anchorTo: last, block: false));
  }

  String get selectedText {
    final selection = _selection;
    if (selection == null) return '';
    final screen = _terminal.info().screen;
    final (:from, :to, :block, anchorFrom: _, anchorTo: _) = selection;
    final (left, right) = block ? (math.min(from.col, to.col), math.max(from.col, to.col)) : (from.col, to.col);
    return _terminal.textBetween(from.row - screen, left, to.row - screen, right, block: block);
  }
}

class _ViewPainter extends CustomPainter {
  _ViewPainter(this.state, Listenable repaint) : super(repaint: repaint);
  final TerminalViewState state;

  @override
  void paint(Canvas canvas, Size size) => state._paint(canvas, size);

  @override
  bool shouldRepaint(_ViewPainter old) => true;
}

/// What has to be sent to turn `from` into `to` at the end of a line.
@visibleForTesting
String difference(String from, String to) {
  final (old, now) = (from.characters.toList(), to.characters.toList());
  var same = 0;
  while (same < old.length && same < now.length && old[same] == now[same]) {
    same++;
  }
  return '\x7f' * (old.length - same) + now.skip(same).join().replaceAll(RegExp(r'\r?\n'), '\r');
}
