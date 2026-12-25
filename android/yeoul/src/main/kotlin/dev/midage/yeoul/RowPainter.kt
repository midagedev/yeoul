package dev.midage.yeoul

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

internal const val WIDE = 1 shl 21
internal const val CONTINUATION = 1 shl 22
internal const val CLUSTER = 1 shl 23
internal const val CHARACTER = 0x1fffff

/** Kitty's: the engine has a part of a picture for a cell with this character. */
private const val PLACEHOLDER = 0x10eeee
private const val BOLD = 1
private const val DIM = 2
private const val ITALIC = 4
private const val UNDERLINE = 8
private const val INVERSE = 16
private const val STRIKE = 32
private const val HIDDEN = 64
private const val DOUBLE = 128
private const val CURLY = 256
private const val DOTTED = 512
private const val DASHED = 1024
private const val OVERLINE = 4096
private const val UNDERLINES = UNDERLINE or DOUBLE or CURLY or DOTTED or DASHED

/** A row as the engine describes it. */
internal class Row {
    var cells = IntArray(0)
    var runs = IntArray(0)
    var clusters = ByteArray(0)
    var cols = 0
    var runCount = 0
    private val sizes = IntArray(4)

    /** False if there is no such row, or if it is `onlyChanged` and didn't change. */
    fun read(terminal: Terminal, line: Int, frame: Boolean, onlyChanged: Boolean = false): Boolean {
        if (!Native.measure(terminal.handle, line, frame, sizes)) return false
        if (onlyChanged && sizes[3] == 0) return false
        cols = sizes[0]
        runCount = sizes[1]
        if (cells.size < cols) cells = IntArray(cols)
        if (runs.size < runCount * 5) runs = IntArray(runCount * 5 + 20)
        if (clusters.size < sizes[2]) clusters = ByteArray(sizes[2] * 2)
        Native.row(terminal.handle, line, frame, cells, runs, clusters)
        return true
    }

    /** The first one of the cell. */
    fun character(col: Int) = if (cells[col] and CLUSTER != 0) text(col).codePointAt(0) else cells[col] and CHARACTER

    fun text(col: Int): String {
        val at = cells[col] and CHARACTER
        return if (cells[col] and CLUSTER != 0) String(clusters, at + 1, clusters[at].toInt()) else String(Character.toChars(at))
    }
}

/** Draws rows. A cell is where the grid says it is, whatever the advance of the font that has the character. */
internal class RowPainter(typeface: Typeface, size: Float, lineHeight: Float) {
    private val fonts = (0..3).map { style ->
        Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply {
            this.typeface = Typeface.create(typeface, style)
            textSize = size
            fontFeatureSettings = "'liga' 0, 'calt' 0"
        }
    }
    private val fill = Paint()
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }

    /** That of the font, so that a run is drawn by one call. */
    val width = fonts[0].measureText("M".repeat(20)) / 20
    val height: Int
    private val baseline: Float
    val palette = IntArray(259)
    private val letters = CharArray(1024)
    private val light = max(1, (size / 14).roundToInt())

    /** The parts of lines and blocks, by the character and the width of its cell. */
    private val boxes = HashMap<Int, IntArray?>()
    private val path = Path()

    init {
        val metrics = fonts[0].fontMetrics
        height = max(1, ceil((metrics.descent - metrics.ascent) * lineHeight).toInt())
        baseline = ((height - (metrics.descent - metrics.ascent)) / 2 - metrics.ascent).roundToInt().toFloat()
    }

    fun opaque(rgb: Int) = rgb or (0xff shl 24)

    /** On a pixel, so that neighbours touch. */
    fun x(col: Int) = (col * width).roundToInt().toFloat()

    private fun resolve(value: Int, otherwise: Int) = when (value ushr 24) {
        0 -> otherwise
        1 -> palette[value and 0xff]
        else -> value and 0xffffff
    }

    private fun paper(runs: IntArray, at: Int) =
        if (runs[at + 4] and INVERSE != 0) front(runs, at) else resolve(runs[at + 2], palette[257])

    private fun front(runs: IntArray, at: Int): Int {
        val value = runs[at + 1]
        // Bold text in one of the first eight colours has always been bright.
        val bright = runs[at + 4] and BOLD != 0 && value ushr 24 == 1 && value and 0xff < 8
        return resolve(if (bright) value + 8 else value, palette[256])
    }

    private fun ink(runs: IntArray, at: Int): Int {
        val ink = if (runs[at + 4] and INVERSE != 0) resolve(runs[at + 2], palette[257]) else front(runs, at)
        if (runs[at + 4] and DIM == 0) return ink
        return ((ink shr 1) and 0x7f7f7f) + ((paper(runs, at) shr 1) and 0x7f7f7f)
    }

    fun rect(canvas: Canvas, from: Int, to: Int, color: Int) {
        fill.color = color
        canvas.drawRect(x(from), 0f, x(to), height.toFloat(), fill)
    }

    fun draw(canvas: Canvas, terminal: Terminal, row: Row) {
        val runs = row.runs
        var start = 0
        for (at in 0 until row.runCount * 5 step 5) {
            val paper = paper(runs, at)
            if (paper != palette[257]) rect(canvas, start, runs[at], opaque(paper))
            start = runs[at]
        }
        start = 0
        for (at in 0 until row.runCount * 5 step 5) {
            val ink = ink(runs, at)
            if (runs[at + 4] and HIDDEN == 0) text(canvas, terminal, row, start, runs[at], ink, runs[at + 4])
            decorate(canvas, start, runs[at], runs[at + 4], ink, resolve(runs[at + 3], ink))
            start = runs[at]
        }
    }

    private fun text(canvas: Canvas, terminal: Terminal, row: Row, start: Int, end: Int, ink: Int, attributes: Int) {
        val paint = fonts[(attributes and BOLD) or (if (attributes and ITALIC != 0) 2 else 0)]
        paint.color = opaque(ink)
        val cells = row.cells
        var col = start
        while (col < end) {
            val value = cells[col]
            if (value == 0x20 || value and CONTINUATION != 0) {
                col++
            } else if (value in 0x21..0x7e) {
                val first = col
                while (col < end && cells[col] in 0x20..0x7e && col - first < letters.size) {
                    letters[col - first] = cells[col].toChar()
                    col++
                }
                canvas.drawText(letters, 0, col - first, first * width, baseline, paint)
            } else if (row.character(col) == PLACEHOLDER) {
                col++
            } else if (value and CLUSTER != 0 || !box(canvas, terminal, value and CHARACTER, col, ink)) {
                place(canvas, row.text(col), col, if (value and WIDE != 0) 2 else 1, paint)
                col++
            } else {
                col++
            }
        }
    }

    /** Draws a character that has to meet its neighbours. False if the font has to do it. */
    private fun box(canvas: Canvas, terminal: Terminal, character: Int, col: Int, ink: Int): Boolean {
        if (character < 0x2500 || character in 0x2900..0xe0af) return false
        val left = x(col)
        val wide = (x(col + 1) - left).toInt()
        // No cell is wider than 512 pixels there.
        val parts = boxes.getOrPut(character shl 10 or (wide and 1023)) { Native.box(terminal.handle, character, wide, height, light) } ?: return false
        for (at in parts.indices step 5) {
            fill.color = (parts[at + 4] shl 24) or ink
            canvas.drawRect(left + parts[at], parts[at + 1].toFloat(), left + parts[at + 2], parts[at + 3].toFloat(), fill)
        }
        return true
    }

    /** In the middle of its columns: another font's advance is a different one. */
    private fun place(canvas: Canvas, text: String, col: Int, columns: Int, paint: Paint) {
        val room = columns * width
        val wide = paint.measureText(text)
        if (wide > room * 1.05f) {
            canvas.save()
            canvas.translate(col * width, 0f)
            canvas.scale(room / wide, 1f)
            canvas.drawText(text, 0f, baseline, paint)
            canvas.restore()
        } else {
            canvas.drawText(text, col * width + (room - wide) / 2, baseline, paint)
        }
    }

    /** The character under a cursor, in another colour. */
    fun under(canvas: Canvas, terminal: Terminal, row: Row, col: Int, ink: Int) {
        if (col >= row.cols) return
        var at = 0
        while (at + 5 < row.runCount * 5 && row.runs[at] <= col) at += 5
        text(canvas, terminal, row, col, col + 1, ink, row.runs[at + 4])
    }

    private fun decorate(canvas: Canvas, start: Int, end: Int, attributes: Int, ink: Int, under: Int) {
        if (attributes and (UNDERLINES or STRIKE or OVERLINE) == 0) return
        val thick = max(1f, (height / 16f).roundToInt().toFloat())
        val (left, right) = x(start) to x(end)
        stroke.strokeWidth = thick
        stroke.color = opaque(ink)
        fun line(y: Float) = canvas.drawLine(left, y, right, y, stroke)
        if (attributes and STRIKE != 0) line(baseline - height * 0.22f)
        if (attributes and OVERLINE != 0) line(thick / 2)
        if (attributes and UNDERLINES == 0) return
        stroke.color = opaque(under)
        val y = min(baseline + 2 * thick, height - thick * 1.5f)
        if (attributes and CURLY != 0) {
            path.rewind()
            path.moveTo(left, y)
            for (col in start until end) {
                val x = col * width
                path.quadTo(x + width / 4, y - 2 * thick, x + width / 2, y)
                path.quadTo(x + width * 3 / 4, y + 2 * thick, x + width, y)
            }
            canvas.drawPath(path, stroke)
        } else if (attributes and (DOTTED or DASHED) != 0) {
            val step = if (attributes and DOTTED != 0) thick else 3 * thick
            var x = left
            while (x < right) {
                canvas.drawLine(x, y, min(x + step, right), y, stroke)
                x += 2 * step
            }
        } else {
            line(y)
            if (attributes and DOUBLE != 0) line(y - 2 * thick)
        }
    }

    /** What an input method is composing, over the cells from `col` on. */
    fun draft(canvas: Canvas, text: String, col: Int) {
        val paint = fonts[0]
        val (left, wide) = x(col) to paint.measureText(text)
        fill.color = opaque(palette[257])
        canvas.drawRect(left, 0f, left + wide, height.toFloat(), fill)
        paint.color = opaque(palette[256])
        canvas.drawText(text, left, baseline, paint)
        fill.color = opaque(palette[256])
        canvas.drawRect(left, height - 3f, left + wide, height.toFloat(), fill)
    }
}
