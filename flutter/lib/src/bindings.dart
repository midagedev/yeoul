// native/include/yeoul.h, which has the comments.
@DefaultAsset('package:yeoul/src/bindings.dart')
library;

import 'dart:ffi';

import 'package:ffi/ffi.dart';

final class NativeTerminal extends Opaque {}

final class NativeText extends Struct {
  external Pointer<Uint8> bytes;
  @Size()
  external int length;
}

final class NativeInfo extends Struct {
  @Uint32()
  external int cols, rows, history, offset, modes;
  @Uint32()
  external int cursorRow, cursorCol, cursorVisible, cursorShape, cursorBlinks;
  @Uint32()
  external int frameOffset, alternate, paletteChanged, liveCursorRow, liveCursorCol, bells;
  @Uint64()
  external int firstRow;
}

final class NativeRow extends Struct {
  external Pointer<Uint32> cells;
  @Size()
  external int cellCount;
  external Pointer<Uint32> runs;
  @Size()
  external int runCount;
  external Pointer<Uint8> clusters;
  @Size()
  external int clusterLength;
  @Uint32()
  external int wrapped, changed;
}

final class NativeBoxPart extends Struct {
  @Uint16()
  external int left, top, right, bottom;
  @Uint32()
  external int alpha;
}

final class NativeRange extends Struct {
  @Int32()
  external int fromLine;
  @Uint32()
  external int fromCol;
  @Int32()
  external int toLine;
  @Uint32()
  external int toCol;
}

final class NativePlace extends Struct {
  @Uint32()
  external int picture, format, width, height, reserved, length;
  @Int32()
  external int row;
  @Uint32()
  external int col, rows, cols;
  @Float()
  external double x, y, across, down;
  @Uint32()
  external int sourceX, sourceY, sourceWidth, sourceHeight;
  @Int32()
  external int z;
}

typedef Handle = Pointer<NativeTerminal>;
typedef _T = Handle;

@Native<Uint32 Function()>(symbol: 'yeoul_abi_version', isLeaf: true)
external int abiVersion();
@Native<_T Function(Uint32, Uint32, Uint32)>(symbol: 'yeoul_new', isLeaf: true)
external _T create(int cols, int rows, int scrollback);
@Native<Void Function(_T)>(symbol: 'yeoul_free', isLeaf: true)
external void free(_T terminal);
@Native<Void Function(_T)>(symbol: 'yeoul_reset', isLeaf: true)
external void reset(_T terminal);
@Native<Void Function(_T, Uint32, Uint32)>(symbol: 'yeoul_resize', isLeaf: true)
external void resize(_T terminal, int cols, int rows);
@Native<Void Function(_T, Uint32)>(symbol: 'yeoul_set_scrollback', isLeaf: true)
external void setScrollback(_T terminal, int rows);
@Native<Void Function(_T, Pointer<Utf8>)>(symbol: 'yeoul_set_name', isLeaf: true)
external void setName(_T terminal, Pointer<Utf8> name);
@Native<Void Function(_T, Pointer<Uint32>)>(symbol: 'yeoul_set_colors', isLeaf: true)
external void setColors(_T terminal, Pointer<Uint32> rgb);
@Native<Void Function(_T, Pointer<Uint8>, Size)>(symbol: 'yeoul_feed', isLeaf: true)
external void feed(_T terminal, Pointer<Uint8> bytes, int length);
@Native<Void Function(_T, Pointer<NativeText>)>(symbol: 'yeoul_take_replies', isLeaf: true)
external void takeReplies(_T terminal, Pointer<NativeText> out);
@Native<Uint32 Function(_T, Pointer<NativeText>)>(symbol: 'yeoul_take_title', isLeaf: true)
external int takeTitle(_T terminal, Pointer<NativeText> out);
@Native<Uint32 Function(_T, Pointer<NativeText>)>(symbol: 'yeoul_take_copy', isLeaf: true)
external int takeCopy(_T terminal, Pointer<NativeText> out);
@Native<Void Function(_T, Uint32)>(symbol: 'yeoul_scroll_to', isLeaf: true)
external void scrollTo(_T terminal, int offset);
@Native<Uint32 Function(_T, Uint32)>(symbol: 'yeoul_look', isLeaf: true)
external int look(_T terminal, int insist);
@Native<Size Function(_T, Uint32, Uint32, Uint32, Uint32, Pointer<Pointer<NativeBoxPart>>)>(symbol: 'yeoul_box', isLeaf: true)
external int box(_T terminal, int character, int width, int height, int line, Pointer<Pointer<NativeBoxPart>> out);
@Native<Void Function(_T)>(symbol: 'yeoul_drawn', isLeaf: true)
external void drawn(_T terminal);
@Native<Void Function(_T, Pointer<NativeInfo>)>(symbol: 'yeoul_info', isLeaf: true)
external void info(_T terminal, Pointer<NativeInfo> out);
@Native<Pointer<Uint32> Function(_T)>(symbol: 'yeoul_palette', isLeaf: true)
external Pointer<Uint32> palette(_T terminal);
@Native<Uint32 Function(_T, Uint32, Pointer<NativeRow>)>(symbol: 'yeoul_row', isLeaf: true)
external int row(_T terminal, int at, Pointer<NativeRow> out);
@Native<Uint32 Function(_T, Int32, Pointer<NativeRow>)>(symbol: 'yeoul_read', isLeaf: true)
external int read(_T terminal, int line, Pointer<NativeRow> out);
@Native<Void Function(_T, Int32, Uint32, Int32, Uint32, Uint32, Pointer<NativeText>)>(symbol: 'yeoul_copy', isLeaf: true)
external void copy(_T terminal, int fromLine, int fromCol, int toLine, int toCol, int block, Pointer<NativeText> out);
@Native<Void Function(_T, Int32, Uint32, Pointer<NativeText>)>(symbol: 'yeoul_link', isLeaf: true)
external void link(_T terminal, int line, int col, Pointer<NativeText> out);
@Native<Uint32 Function(_T, Pointer<Utf8>, Pointer<Utf8>, Uint32, Uint32, Uint32, Pointer<NativeText>)>(symbol: 'yeoul_key', isLeaf: true)
external int key(_T terminal, Pointer<Utf8> key, Pointer<Utf8> code, int modifiers, int event, int keyboard, Pointer<NativeText> out);
@Native<Void Function(_T, Pointer<Uint8>, Size, Pointer<NativeText>)>(symbol: 'yeoul_paste', isLeaf: true)
external void paste(_T terminal, Pointer<Uint8> bytes, int length, Pointer<NativeText> out);
@Native<Void Function(_T, Uint32, Uint32, Uint32, Uint32, Uint32, Pointer<NativeText>)>(symbol: 'yeoul_mouse', isLeaf: true)
external void mouse(_T terminal, int event, int button, int col, int row, int modifiers, Pointer<NativeText> out);
@Native<Uint32 Function(_T, Int32, Uint32, Uint32, Uint32, Pointer<NativeText>)>(symbol: 'yeoul_wheel', isLeaf: true)
external int wheel(_T terminal, int rows, int col, int row, int modifiers, Pointer<NativeText> out);
@Native<Void Function(_T, Uint32, Pointer<NativeText>)>(symbol: 'yeoul_focus', isLeaf: true)
external void focus(_T terminal, int focused, Pointer<NativeText> out);

@Native<Uint32 Function(_T, Int32, Uint32, Pointer<NativeRange>)>(symbol: 'yeoul_word', isLeaf: true)
external int word(_T terminal, int line, int col, Pointer<NativeRange> out);
@Native<Uint32 Function(_T, Int32, Pointer<NativeRange>)>(symbol: 'yeoul_line', isLeaf: true)
external int line(_T terminal, int line, Pointer<NativeRange> out);
@Native<Uint32 Function(_T, Pointer<Uint8>, Size, Uint32, Pointer<NativeRange>, Pointer<NativeRange>)>(symbol: 'yeoul_find', isLeaf: true)
external int find(_T terminal, Pointer<Uint8> text, int length, int flags, Pointer<NativeRange> now, Pointer<NativeRange> out);
@Native<Void Function(_T, Int32)>(symbol: 'yeoul_reveal', isLeaf: true)
external void reveal(_T terminal, int line);
@Native<Void Function(_T, Uint32, Uint32, Uint32)>(symbol: 'yeoul_set_pictures', isLeaf: true)
external void setPictures(_T terminal, int limit, int cellWidth, int cellHeight);
@Native<Uint32 Function(_T, Pointer<Pointer<NativePlace>>)>(symbol: 'yeoul_pictures', isLeaf: true)
external int pictures(_T terminal, Pointer<Pointer<NativePlace>> out);
@Native<Uint32 Function(_T, Uint32, Pointer<NativeText>)>(symbol: 'yeoul_picture', isLeaf: true)
external int picture(_T terminal, int number, Pointer<NativeText> out);

final class NativePty extends Opaque {}

@Native<Pointer<NativePty> Function(Pointer<Pointer<Utf8>>, Pointer<Pointer<Utf8>>, Pointer<Utf8>, Uint32, Uint32, Pointer<Int32>)>(symbol: 'yeoul_pty_new')
external Pointer<NativePty> ptyNew(
  Pointer<Pointer<Utf8>> arguments,
  Pointer<Pointer<Utf8>> environment,
  Pointer<Utf8> folder,
  int cols,
  int rows,
  Pointer<Int32> error,
);
// Not a leaf: it waits, and nothing could be collected then.
@Native<Size Function(Pointer<NativePty>, Pointer<Uint8>, Size)>(symbol: 'yeoul_pty_read')
external int ptyRead(Pointer<NativePty> pty, Pointer<Uint8> bytes, int length);
@Native<Void Function(Pointer<NativePty>, Pointer<Uint8>, Size)>(symbol: 'yeoul_pty_write')
external void ptyWrite(Pointer<NativePty> pty, Pointer<Uint8> bytes, int length);
@Native<Void Function(Pointer<NativePty>, Uint32, Uint32)>(symbol: 'yeoul_pty_resize')
external void ptyResize(Pointer<NativePty> pty, int cols, int rows);
@Native<Void Function(Pointer<NativePty>)>(symbol: 'yeoul_pty_hang_up')
external void ptyHangUp(Pointer<NativePty> pty);
@Native<Int32 Function(Pointer<NativePty>)>(symbol: 'yeoul_pty_wait')
external int ptyWait(Pointer<NativePty> pty);
@Native<Void Function(Pointer<NativePty>)>(symbol: 'yeoul_pty_free')
external void ptyFree(Pointer<NativePty> pty);
