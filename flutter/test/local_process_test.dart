@TestOn('mac-os || linux')
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:yeoul/yeoul.dart';

void main() {
  test('a program in a terminal', () async {
    final terminal = Terminal(cols: 60, rows: 10);
    const script = 'read line; stty size; echo "got \$line"; printf "\\033[c"; read -r x; echo "\$NAME"; exit 3';
    final process = await LocalProcess.start(arguments: ['/bin/bash', '-c', script], environment: {'NAME': 'done'}, cols: 5, rows: 5);
    process
      ..connect(terminal)
      ..write(utf8.encode('여울\n'));
    // The answer to the program's question has no end of a line.
    await Future<void>.delayed(const Duration(milliseconds: 300));
    process.write(utf8.encode('\n'));
    expect(await process.exitCode, 3);
    for (final part in ['10 60', 'got 여울', 'done']) {
      expect(terminal.text, contains(part));
    }
    process.hangUp();
    terminal.dispose();
  });

  test('a lot of output, and hanging up', () async {
    final process = await LocalProcess.start(arguments: ['/bin/sh', '-c', 'head -c 30000000 /dev/zero']);
    var bytes = 0;
    process.onOutput = (data) => bytes += data.length;
    expect(await process.exitCode, 0);
    expect(bytes, 30000000);
    final sleeps = await LocalProcess.start(arguments: ['sleep', '100']);
    sleeps.hangUp();
    expect(await sleeps.exitCode, 129);
    await expectLater(LocalProcess.start(arguments: ['/no/such/program']), throwsA(isA<ProcessException>()));
  });
}
