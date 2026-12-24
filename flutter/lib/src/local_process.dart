import 'dart:async';
import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';
import 'dart:typed_data';

import 'package:ffi/ffi.dart';

import 'bindings.dart' as native;
import 'terminal.dart';

/// A program on a terminal of this machine, a shell for one. On macOS and Linux.
class LocalProcess {
  LocalProcess._(this._pty);

  /// Starts it. Without [arguments] it is the user's shell. [environment] is added to this app's.
  static Future<LocalProcess> start({
    List<String> arguments = const [],
    Map<String, String> environment = const {},
    String? directory,
    int cols = 80,
    int rows = 24,
  }) async {
    if (!Platform.isMacOS && !Platform.isLinux) throw UnsupportedError('programs can only be started on macOS and Linux');
    final pty = using((arena) {
      Pointer<Pointer<Utf8>> list(List<String> texts) {
        final all = arena<Pointer<Utf8>>(texts.length + 1);
        for (final (at, text) in texts.indexed) {
          all[at] = text.toNativeUtf8(allocator: arena);
        }
        all[texts.length] = nullptr;
        return all;
      }

      final error = arena<Int32>();
      final folder = directory == null ? nullptr : directory.toNativeUtf8(allocator: arena);
      final settings = list([for (final MapEntry(:key, :value) in environment.entries) '$key=$value']);
      final pty = native.ptyNew(list(arguments), settings, folder, cols, rows, error);
      if (pty == nullptr) {
        throw ProcessException(arguments.firstOrNull ?? 'the shell', arguments.skip(1).toList(), "it can't be started", error.value);
      }
      return pty;
    });
    final process = LocalProcess._(pty);
    await process._listen();
    return process;
  }

  Pointer<native.NativePty>? _pty;
  final _status = Completer<int>();
  void Function(Uint8List)? _onOutput;
  final _early = <Uint8List>[];

  /// Its status after its last output, or 128 and the number of the signal that ended it.
  Future<int> get exitCode => _status.future;

  /// What it prints. What came before there was a listener comes first.
  set onOutput(void Function(Uint8List data) listener) {
    _onOutput = listener;
    _early
      ..forEach(listener)
      ..clear();
  }

  /// Shows it in a terminal, and gives it what is typed there.
  void connect(Terminal terminal) {
    terminal
      ..onData = write
      ..onResize = resize;
    final info = terminal.info();
    resize(info.cols, info.rows);
    onOutput = terminal.write;
  }

  Future<void> _listen() async {
    final port = ReceivePort();
    late final SendPort more;
    final ready = Completer<void>();
    port.listen((message) {
      switch (message) {
        case final SendPort back:
          more = back;
          ready.complete();
        case final TransferableTypedData data:
          final bytes = data.materialize().asUint8List();
          if (_onOutput case final listener?) {
            listener(bytes);
          } else {
            _early.add(bytes);
          }
          more.send(null);
        case final int status:
          port.close();
          final pty = _pty!;
          _pty = null;
          native.ptyFree(pty);
          _status.complete(status);
      }
    });
    await Isolate.spawn(_read, (port.sendPort, _pty!.address), debugName: 'yeoul output');
    await ready.future;
  }

  static Future<void> _read((SendPort, int) start) async {
    final (out, address) = start;
    final pty = Pointer<native.NativePty>.fromAddress(address);
    final back = ReceivePort();
    out.send(back.sendPort);
    final answers = StreamIterator(back);
    const size = 1 << 17;
    final buffer = malloc<Uint8>(size);
    // So many pieces can wait for the app. Then the program waits, and memory stays small.
    for (var waiting = 0; ; waiting++) {
      if (waiting >= 8) {
        await answers.moveNext();
        waiting--;
      }
      final count = native.ptyRead(pty, buffer, size);
      if (count == 0) break;
      out.send(TransferableTypedData.fromList([buffer.asTypedList(count)]));
    }
    malloc.free(buffer);
    final status = native.ptyWait(pty);
    out.send(status);
    await answers.cancel();
  }

  /// Gives it input. Returns at once, also if the program doesn't read.
  void write(Uint8List data) {
    final pty = _pty;
    if (pty == null || data.isEmpty) return;
    using((arena) {
      final bytes = arena<Uint8>(data.length)..asTypedList(data.length).setAll(0, data);
      native.ptyWrite(pty, bytes, data.length);
    });
  }

  void resize(int cols, int rows) {
    if (_pty case final pty?) native.ptyResize(pty, cols, rows);
  }

  /// Tells it that its terminal is gone, as when a window closes. Do that when nobody shows it any more.
  void hangUp() {
    if (_pty case final pty?) native.ptyHangUp(pty);
  }
}
