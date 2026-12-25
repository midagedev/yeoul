import 'dart:ffi';
import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:ffi/ffi.dart';

import 'bindings.dart' as native;
import 'terminal.dart';

/// The most bytes of pictures that a terminal keeps.
const pictureLimit = 64 << 20;

/// A picture whose header says more pixels isn't decoded.
const _mostPixels = 40000000;

/// Longer sides are made this small, which saves memory and is more than most windows have.
const _longest = 4096;

class _Decoded {
  /// Null while it is decoded, and for one that can't be. Its place stays empty.
  ui.Image? image;
  bool gone = false;
}

class _Place {
  _Place(native.NativePlace from)
    : picture = from.picture,
      behind = from.z < 0,
      width = from.width,
      height = from.height,
      cells = ui.Rect.fromLTWH(from.col + from.x, from.row + from.y, from.across, from.down),
      source = ui.Rect.fromLTWH(from.sourceX.toDouble(), from.sourceY.toDouble(), from.sourceWidth.toDouble(), from.sourceHeight.toDouble());

  final int picture, width, height;

  /// Behind the text.
  final bool behind;
  final ui.Rect cells, source;
}

/// The pictures that programs show. The engine knows where they are and has their bytes; those in view are decoded here, which takes a
/// while, so one can come some frames after its place.
class Pictures {
  /// [came] is called when one can be drawn that couldn't before.
  Pictures(this.came);

  final void Function() came;
  final _decoded = <int, _Decoded>{};
  var _places = <_Place>[];
  static final Pointer<Pointer<native.NativePlace>> _out = malloc();
  static final Pointer<native.NativeText> _text = malloc();

  /// Looks where they are now.
  void look(Terminal terminal) {
    final count = native.pictures(terminal.handle, _out);
    if (count == 0 && _decoded.isEmpty && _places.isEmpty) return;
    // Copies, as the next call can move them.
    final found = [for (var at = 0; at < count; at++) ((_out.value + at).ref.format, _Place((_out.value + at).ref))];
    _places = [for (final (_, place) in found) place];
    final used = {for (final place in _places) place.picture};
    _decoded.removeWhere((number, it) {
      if (used.contains(number)) return false;
      _drop(it);
      return true;
    });
    for (final (format, place) in found) {
      if (_decoded.containsKey(place.picture)) continue;
      final it = _decoded[place.picture] = _Decoded();
      if (place.width * place.height > _mostPixels || native.picture(terminal.handle, place.picture, _text) == 0 || _text.ref.length == 0) continue;
      _decode(it, format, place.width, place.height, Uint8List.fromList(_text.ref.bytes.asTypedList(_text.ref.length)));
    }
  }

  Future<void> _decode(_Decoded it, int format, int width, int height, Uint8List data) async {
    ui.ImmutableBuffer? buffer;
    ui.ImageDescriptor? descriptor;
    ui.Codec? codec;
    try {
      if (format <= 1) {
        buffer = await ui.ImmutableBuffer.fromUint8List(_pixels(format, width * height, data));
        descriptor = ui.ImageDescriptor.raw(buffer, width: width, height: height, pixelFormat: ui.PixelFormat.rgba8888);
      } else {
        buffer = await ui.ImmutableBuffer.fromUint8List(data);
        descriptor = await ui.ImageDescriptor.encoded(buffer);
        // It has to be of the size that the engine read, which is what the limit was for.
        if (descriptor.width != width || descriptor.height != height) return;
      }
      final scale = math.min(1.0, _longest / math.max(width, height));
      codec = scale < 1
          ? await descriptor.instantiateCodec(targetWidth: math.max(1, (width * scale).round()), targetHeight: math.max(1, (height * scale).round()))
          : await descriptor.instantiateCodec();
      final image = (await codec.getNextFrame()).image;
      if (it.gone) return image.dispose();
      it.image = image;
      came();
    } on Object {
      // It isn't what it says it is.
    } finally {
      codec?.dispose();
      descriptor?.dispose();
      buffer?.dispose();
    }
  }

  /// As the platform wants them: 4 bytes each, with the colour multiplied by the alpha.
  static Uint8List _pixels(int format, int count, Uint8List data) {
    final size = format == 0 ? 3 : 4;
    if (data.length < count * size) throw const FormatException('too few pixels');
    final out = Uint8List(count * 4);
    for (var at = 0, from = 0, to = 0; at < count; at++, from += size, to += 4) {
      final alpha = size == 3 ? 255 : data[from + 3];
      for (var part = 0; part < 3; part++) {
        out[to + part] = alpha == 255 ? data[from + part] : (data[from + part] * alpha + 127) ~/ 255;
      }
      out[to + 3] = alpha;
    }
    return out;
  }

  /// Draws those behind the text, or those before it.
  void paint(ui.Canvas canvas, ui.Size cell, {required bool behind}) {
    for (final place in _places) {
      final image = _decoded[place.picture]?.image;
      if (place.behind != behind || image == null) continue;
      // The picture may have been made smaller.
      final (across, down) = (image.width / place.width, image.height / place.height);
      final (from, to) = (place.source, place.cells);
      canvas.drawImageRect(
        image,
        ui.Rect.fromLTRB(from.left * across, from.top * down, from.right * across, from.bottom * down),
        ui.Rect.fromLTRB(to.left * cell.width, to.top * cell.height, to.right * cell.width, to.bottom * cell.height),
        ui.Paint()..filterQuality = ui.FilterQuality.medium,
      );
    }
  }

  static void _drop(_Decoded it) {
    it.gone = true;
    it.image?.dispose();
    it.image = null;
  }

  /// Forgets all, as with another terminal, which has numbers of its own.
  void clear() {
    _decoded.values.forEach(_drop);
    _decoded.clear();
    _places = [];
  }
}
