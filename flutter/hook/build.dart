// Gives the engine to the app: built with cargo in a clone of the repository, and else the one of the release. What pub clones for a git
// dependency counts as the latter, so that apps need no Rust.
import 'dart:io';

import 'package:code_assets/code_assets.dart';
import 'package:crypto/crypto.dart';
import 'package:hooks/hooks.dart';
import 'package:yeoul/src/libraries.dart';

void main(List<String> arguments) async {
  await build(arguments, (input, output) async {
    if (!input.config.buildCodeAssets) return;
    final code = input.config.code;
    final (os, architecture) = (code.targetOS, code.targetArchitecture);
    final simulator = os == OS.iOS && code.iOS.targetSdk == IOSSdk.iPhoneSimulator;
    final target = targets['$os${simulator ? '-simulator' : ''}-$architecture'];
    if (target == null) throw UnsupportedError('yeoul has no library for $os on $architecture');
    final name = os.dylibFileName('yeoul_native');
    final native = Directory.fromUri(input.packageRoot.resolve('../native/'));
    final Uri file;
    final ofPub = RegExp(r'/git/yeoul-[0-9a-f]{40}/').hasMatch(input.packageRoot.path);
    if (!ofPub && File.fromUri(native.uri.resolve('Cargo.toml')).existsSync()) {
      file = await _cargo(native, target, name, input.outputDirectoryShared, code);
      final sources = [native.uri.resolve('src/'), native.uri.resolve('../src/'), native.uri.resolve('../web/binding/src/')];
      for (final folder in sources) {
        final list = Directory.fromUri(folder).listSync(recursive: true).whereType<File>();
        output.dependencies.addAll(list.map((file) => file.uri));
      }
      output.dependencies.addAll([native.uri.resolve('Cargo.toml'), native.uri.resolve('Cargo.lock')]);
    } else {
      file = await _download(target, name, input.outputDirectoryShared);
    }
    output.assets.code.add(CodeAsset(package: 'yeoul', name: 'src/bindings.dart', linkMode: DynamicLoadingBundled(), file: file));
  });
}

/// The names of Rust's targets.
const targets = {
  'macos-arm64': 'aarch64-apple-darwin',
  'macos-x64': 'x86_64-apple-darwin',
  'ios-arm64': 'aarch64-apple-ios',
  'ios-simulator-arm64': 'aarch64-apple-ios-sim',
  'ios-simulator-x64': 'x86_64-apple-ios',
  'android-arm64': 'aarch64-linux-android',
  'android-arm': 'armv7-linux-androideabi',
  'android-x64': 'x86_64-linux-android',
  'linux-x64': 'x86_64-unknown-linux-gnu',
  'linux-arm64': 'aarch64-unknown-linux-gnu',
  'windows-x64': 'x86_64-pc-windows-msvc',
};

Future<Uri> _cargo(Directory native, String target, String name, Uri out, CodeConfig code) async {
  // A hook only gets a few of the variables, and rustup finds itself by the home folder.
  final home = Platform.environment['HOME'] ?? Platform.environment['USERPROFILE'];
  final local = home == null ? null : File('$home/.cargo/bin/cargo${Platform.isWindows ? '.exe' : ''}');
  final cargo = local != null && local.existsSync() ? local.path : 'cargo';
  final environment = {
    if (code.targetOS == OS.macOS) 'MACOSX_DEPLOYMENT_TARGET': '${code.macOS.deploymentVersion.major}.${code.macOS.deploymentVersion.minor}',
    if (code.targetOS == OS.iOS) 'IPHONEOS_DEPLOYMENT_TARGET': '${code.iOS.deploymentVersion.major}.${code.iOS.deploymentVersion.minor}',
    // The compiler that Flutter has found is the linker, as cargo knows none for Android.
    if (code.targetOS == OS.android)
      'CARGO_TARGET_${target.toUpperCase().replaceAll('-', '_')}_LINKER': _androidLinker(code, target),
  };
  final result = await Process.run(cargo, [
    ...['rustc', '--release', '--locked', '--lib', '--crate-type', 'cdylib', '--target', target],
    ...['--target-dir', Directory.fromUri(out.resolve('cargo/')).path],
  ], workingDirectory: native.path, environment: environment);
  if (result.exitCode != 0) throw Exception('cargo: ${result.stderr}');
  return out.resolve('cargo/$target/release/$name');
}

String _androidLinker(CodeConfig code, String target) {
  final compiler = code.cCompiler?.compiler;
  if (compiler == null) throw UnsupportedError("Android's NDK isn't installed");
  final triple = target == 'armv7-linux-androideabi' ? 'armv7a-linux-androideabi' : target;
  final suffix = Platform.isWindows ? '.cmd' : '';
  return compiler.resolve('$triple${code.android.targetNdkApi}-clang$suffix').toFilePath();
}

Future<Uri> _download(String target, String name, Uri out) async {
  final expected = libraries[target];
  if (expected == null) throw UnsupportedError('this version of yeoul has no library for $target');
  final file = File.fromUri(out.resolve('$release/$target/$name'));
  bool isRight() => file.existsSync() && sha256.convert(file.readAsBytesSync()).toString() == expected;
  if (isRight()) return file.uri;
  final client = HttpClient();
  try {
    final address = Uri.parse('https://github.com/midagedev/yeoul/releases/download/$release/$target-$name');
    final response = await (await client.getUrl(address)).close();
    if (response.statusCode != 200) throw HttpException('status ${response.statusCode}', uri: address);
    file.parent.createSync(recursive: true);
    await response.pipe(file.openWrite());
  } finally {
    client.close();
  }
  if (isRight()) return file.uri;
  file.deleteSync();
  throw Exception("the library from the release isn't the one that this version was made with");
}
