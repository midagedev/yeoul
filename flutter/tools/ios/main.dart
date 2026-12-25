// A terminal alone, that tells run.sh what is typed into it. RESULT is a file of the Mac, which an app in the simulator can write to.
import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:yeoul/yeoul.dart';

void main() {
  final terminal = Terminal();
  terminal.onData = (data) {
    final text = utf8.decode(data);
    File(const String.fromEnvironment('RESULT')).writeAsStringSync(text, mode: FileMode.append);
    terminal.writeText(text.replaceAll('\r', '\r\n').replaceAll('\x7f', '\b\b  \b\b'));
  };
  runApp(
    Directionality(
      textDirection: TextDirection.ltr,
      child: Padding(padding: const EdgeInsets.fromLTRB(8, 80, 8, 400), child: TerminalView(terminal, autofocus: true)),
    ),
  );
}
