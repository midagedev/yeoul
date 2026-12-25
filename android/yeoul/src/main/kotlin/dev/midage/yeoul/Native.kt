package dev.midage.yeoul

/** `cpp/jni.c`. */
internal object Native {
    init {
        System.loadLibrary("yeoul")
    }

    @JvmStatic external fun create(cols: Int, rows: Int, scrollback: Int): Long
    @JvmStatic external fun free(t: Long)
    @JvmStatic external fun reset(t: Long)
    @JvmStatic external fun resize(t: Long, cols: Int, rows: Int)
    @JvmStatic external fun scrollTo(t: Long, offset: Int)
    @JvmStatic external fun look(t: Long, insist: Boolean): Boolean
    @JvmStatic external fun drawn(t: Long)
    @JvmStatic external fun setColors(t: Long, rgb: IntArray)
    @JvmStatic external fun feed(t: Long, data: ByteArray, from: Int, length: Int)
    @JvmStatic external fun takeReplies(t: Long): ByteArray?
    @JvmStatic external fun takeTitle(t: Long): ByteArray?
    @JvmStatic external fun takeCopy(t: Long): ByteArray?
    @JvmStatic external fun info(t: Long, out: IntArray): Long
    @JvmStatic external fun palette(t: Long, out: IntArray)
    @JvmStatic external fun measure(t: Long, line: Int, frame: Boolean, out: IntArray): Boolean
    @JvmStatic external fun row(t: Long, line: Int, frame: Boolean, cells: IntArray, runs: IntArray, clusters: ByteArray)
    @JvmStatic external fun box(t: Long, character: Int, width: Int, height: Int, line: Int): IntArray?
    @JvmStatic external fun setPictures(t: Long, limit: Int, cellWidth: Int, cellHeight: Int)
    @JvmStatic external fun pictures(t: Long): IntArray?
    @JvmStatic external fun picture(t: Long, number: Int): ByteArray?
    @JvmStatic external fun copy(t: Long, fromLine: Int, fromCol: Int, toLine: Int, toCol: Int, block: Boolean): ByteArray
    @JvmStatic external fun link(t: Long, line: Int, col: Int): ByteArray?
    @JvmStatic external fun word(t: Long, line: Int, col: Int): IntArray?
    @JvmStatic external fun line(t: Long, line: Int): IntArray?
    @JvmStatic external fun find(t: Long, text: ByteArray, flags: Int, now: IntArray?): IntArray?
    @JvmStatic external fun reveal(t: Long, line: Int)
    @JvmStatic external fun key(t: Long, key: ByteArray, code: ByteArray, modifiers: Int, event: Int): ByteArray?
    @JvmStatic external fun paste(t: Long, data: ByteArray): ByteArray
    @JvmStatic external fun mouse(t: Long, event: Int, button: Int, row: Int, col: Int, modifiers: Int): ByteArray
    @JvmStatic external fun wheel(t: Long, rows: Int, row: Int, col: Int, modifiers: Int): ByteArray?
    @JvmStatic external fun focus(t: Long, focused: Boolean): ByteArray
}
