package dev.midage.yeoul

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import kotlin.math.max

/** The most bytes of pictures that a terminal keeps. */
internal const val PICTURE_LIMIT = 64 shl 20

/** A picture whose header says more pixels isn't decoded. */
private const val MOST_PIXELS = 40_000_000

/** Longer sides are halved until they are no longer than this, which is more than most screens have. */
private const val LONGEST = 2048

/** How many numbers describe a place: `yeoul_place` in the header. */
private const val PLACE = 19

/** The pictures that programs show. The engine knows where they are and has their bytes; those in view are decoded here. */
internal class Pictures {
    private var places = IntArray(0)

    /** Null for one that can't be decoded. Its place stays empty. */
    private val decoded = HashMap<Int, Bitmap?>()
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val part = RectF()
    private val all = RectF()

    /** Looks where they are now. */
    fun look(terminal: Terminal) {
        places = Native.pictures(terminal.handle) ?: IntArray(0)
        if (places.isEmpty() && decoded.isEmpty()) return
        val used = (places.indices step PLACE).mapTo(HashSet()) { places[it] }
        // What isn't used any more is left to the collector: the screen may still be drawn from it.
        decoded.keys.retainAll(used)
        for (at in places.indices step PLACE) {
            val number = places[at]
            if (number !in decoded) decoded[number] = decode(terminal, number, places[at + 1], places[at + 2], places[at + 3])
        }
    }

    /** Draws those behind the text, or those before it. */
    fun draw(canvas: Canvas, width: Float, height: Int, behind: Boolean) {
        for (at in places.indices step PLACE) {
            val bitmap = decoded[places[at]] ?: continue
            val (sourceWidth, sourceHeight) = places[at + 16] to places[at + 17]
            if ((places[at + 18] < 0) != behind || sourceWidth <= 0 || sourceHeight <= 0) continue
            fun float(index: Int) = Float.fromBits(places[at + index])
            val left = (places[at + 7] + float(10)) * width
            val top = (places[at + 6] + float(11)) * height
            part.set(left, top, left + float(12) * width, top + float(13) * height)
            // All of the picture, so large that the part to show is in its place, and the rest is cut off.
            val (across, down) = part.width() / sourceWidth to part.height() / sourceHeight
            all.left = part.left - places[at + 14] * across
            all.top = part.top - places[at + 15] * down
            all.right = all.left + places[at + 2] * across
            all.bottom = all.top + places[at + 3] * down
            canvas.save()
            canvas.clipRect(part)
            canvas.drawBitmap(bitmap, null, all, paint)
            canvas.restore()
        }
    }

    /** Forgets all, as with another terminal, which has numbers of its own. */
    fun clear() {
        places = IntArray(0)
        decoded.clear()
    }

    private fun decode(terminal: Terminal, number: Int, format: Int, width: Int, height: Int): Bitmap? {
        if (width <= 0 || height <= 0 || width.toLong() * height > MOST_PIXELS) return null
        val data = Native.picture(terminal.handle, number) ?: return null
        if (format <= 1) return pixels(data, if (format == 0) 3 else 4, width, height)
        val options = BitmapFactory.Options()
        options.inJustDecodeBounds = true
        BitmapFactory.decodeByteArray(data, 0, data.size, options)
        // It has to be of the size that the engine read, which is what the limit was for.
        if (options.outWidth != width || options.outHeight != height) return null
        options.inJustDecodeBounds = false
        options.inSampleSize = 1
        while (max(width, height) / options.inSampleSize > LONGEST) options.inSampleSize *= 2
        return BitmapFactory.decodeByteArray(data, 0, data.size, options)
    }

    private fun pixels(data: ByteArray, size: Int, width: Int, height: Int): Bitmap? {
        if (data.size < width.toLong() * height * size) return null
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val line = IntArray(width)
        var from = 0
        for (y in 0 until height) {
            for (x in 0 until width) {
                fun part(index: Int) = data[from + index].toInt() and 0xff
                val alpha = if (size == 3) 255 else part(3)
                line[x] = (alpha shl 24) or (part(0) shl 16) or (part(1) shl 8) or part(2)
                from += size
            }
            bitmap.setPixels(line, 0, width, 0, y, width, 1)
        }
        return bitmap
    }
}
