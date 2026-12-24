import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:yeoul/yeoul.dart';

void main() => runApp(const Example());

/// The user's shell in a window.
class Example extends StatefulWidget {
  const Example({super.key});

  @override
  State<Example> createState() => _ExampleState();
}

class _ExampleState extends State<Example> {
  final terminal = Terminal();
  final picture = GlobalKey();
  LocalProcess? process;

  @override
  void initState() {
    super.initState();
    start();
  }

  Future<void> start() async {
    // To try another program: YEOUL_RUN='vim' flutter run
    final run = Platform.environment['YEOUL_RUN'];
    try {
      final started = await LocalProcess.start(arguments: run == null ? const [] : ['/bin/sh', '-c', run]);
      process = started..connect(terminal);
      final status = await started.exitCode;
      terminal.writeText('\r\nended with $status\r\n');
    } on Object catch (error) {
      terminal.writeText('$error\r\n');
    }
    if (Platform.environment['YEOUL_SHOT'] case final path?) await shoot(path);
  }

  /// Leaves a picture of itself, and ends.
  Future<void> shoot(String path) async {
    await Future<void>.delayed(const Duration(milliseconds: 500));
    final boundary = picture.currentContext!.findRenderObject()! as RenderRepaintBoundary;
    final image = await boundary.toImage(pixelRatio: 2);
    final data = await image.toByteData(format: ui.ImageByteFormat.png);
    File(path).writeAsBytesSync(data!.buffer.asUint8List());
    exit(0);
  }

  @override
  void dispose() {
    process?.hangUp();
    terminal.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => WidgetsApp(
    color: const Color(0xff101214),
    debugShowCheckedModeBanner: false,
    builder: (context, _) => RepaintBoundary(key: picture, child: TerminalView(terminal, autofocus: true)),
  );
}
