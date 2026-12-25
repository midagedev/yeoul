package dev.midage.yeoul

import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class TerminalTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    /** The view isn't in a window, so what it asks to be drawn is drawn by hand. */
    private fun onMain(block: () -> Unit) {
        var failure: Throwable? = null
        instrumentation.runOnMainSync {
            try {
                block()
            } catch (thrown: Throwable) {
                failure = thrown
            }
        }
        failure?.let { throw it }
    }

    private val sent = StringBuilder()
    private fun take() = sent.toString().also { sent.clear() }

    private fun view(): Pair<TerminalView, Terminal> {
        val terminal = Terminal()
        terminal.onData = { sent.append(String(it)) }
        val view = TerminalView(instrumentation.targetContext)
        view.terminal = terminal
        view.measure(View.MeasureSpec.makeMeasureSpec(1000, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(600, View.MeasureSpec.EXACTLY))
        view.layout(0, 0, 1000, 600)
        return view to terminal
    }

    private fun picture(view: TerminalView): Bitmap {
        view.theme = view.theme
        // A new size takes a new frame at once.
        view.layout(0, 0, 1000, 599)
        view.layout(0, 0, 1000, 600)
        return Bitmap.createBitmap(1000, 600, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }
    }

    private fun count(picture: Bitmap, view: TerminalView, row: Int, cols: IntRange, rgb: Int): Int {
        val painter = RowPainter(android.graphics.Typeface.MONOSPACE, view.textSize * instrumentation.targetContext.resources.displayMetrics.scaledDensity, 1.1f)
        var found = 0
        for (y in row * painter.height until (row + 1) * painter.height) {
            for (x in painter.x(cols.first).toInt() until painter.x(cols.last + 1).toInt()) {
                val color = picture.getPixel(x, y)
                if (listOf(16, 8, 0).all { kotlin.math.abs((color shr it and 0xff) - (rgb shr it and 0xff)) < 40 }) found++
            }
        }
        return found
    }

    @Test
    fun screenAndEvents() {
        val terminal = Terminal(20, 3)
        var title = ""
        var copied = ""
        terminal.onData = { sent.append(String(it)) }
        terminal.onTitleChange = { title = it }
        terminal.onCopyRequest = { copied = it }
        // A piece that ends in the middle of a character.
        val bytes = "\u001b[1m여울\u001b[0m hi\u001b[6n".toByteArray()
        terminal.write(bytes, 0, 6)
        terminal.write(bytes, 6)
        assertEquals("여울 hi\n\n", terminal.text)
        assertEquals("\u001b[1;8R", take())
        terminal.write("\u001b]2;제목\u0007\u001b]52;c;aGk=\u0007")
        assertEquals("제목" to "hi", title to copied)
        assertEquals("\u001b[A", String(terminal.key("ArrowUp", "ArrowUp")!!))
        assertEquals("\u0003", String(terminal.key("ㅊ", "KeyC", Keys.CTRL)!!))
        assertArrayEquals(ByteArray(0), terminal.key("😀", ""))
        assertNull(terminal.key("Shift", "ShiftLeft"))
        terminal.close()
        terminal.close()
        assertThrows(IllegalStateException::class.java) { terminal.text }
    }

    @Test
    fun itFitsAndDraws() = onMain {
        val (view, terminal) = view()
        assertTrue(terminal.info().cols > 20)
        // So that lines are thicker than a pixel, on a screen of any density.
        view.textSize = 48 / instrumentation.targetContext.resources.displayMetrics.scaledDensity
        terminal.write("\u001b[?25l\u001b[48;2;200;0;0m  \u001b[0m \u001b[38;2;0;220;0m여울 abc █\u001b[0m\r\ne\u0301 \u001b[4:3;58;2;255;160;0mcurly\u001b[0m \u001b[7mback")
        val picture = picture(view)
        save(picture, "screen")
        assertTrue(count(picture, view, 0, 0..1, 0xc80000) > 100)
        assertEquals(0, count(picture, view, 0, 3..12, 0xc80000))
        for (cols in listOf(3..4, 5..6, 8..8, 12..12)) assertTrue("$cols", count(picture, view, 0, cols, 0x00dc00) > 5)
        assertTrue(count(picture, view, 1, 2..6, 0xffa000) > 5)
        assertTrue(count(picture, view, 1, 8..11, 0xd8dbe2) > 100)
        terminal.close()
    }

    /** Gradle takes it from there, for people to look at. */
    private fun save(picture: Bitmap, name: String) {
        val folder = InstrumentationRegistry.getArguments().getString("additionalTestOutputDir") ?: return
        java.io.File(folder, "$name.png").outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun blocksFillTheirCells() = onMain {
        val (view, terminal) = view()
        terminal.write("\u001b[?25l\u001b[38;2;0;220;0;48;2;200;0;0m" + "▀▀▀▀▀\r\n".repeat(3))
        val picture = picture(view)
        val seen = (0 until 3 * RowPainter(view.typeface, view.textSize * instrumentation.targetContext.resources.displayMetrics.scaledDensity, 1.1f).height)
            .map { picture.getPixel(12, it) and 0xffffff }
        assertEquals(listOf(0x00dc00, 0xc80000, 0x00dc00, 0xc80000, 0x00dc00, 0xc80000), seen.filterIndexed { at, color -> at == 0 || seen[at - 1] != color })
        terminal.close()
    }

    @Test
    fun pictures() = onMain {
        val (view, terminal) = view()
        fun after(output: String): Bitmap {
            terminal.write(output)
            return picture(view)
        }
        // Two pixels, blue and green, over 2 columns and 2 rows, and a cell of text beside them.
        var picture = after("\u001b[?25l\u001b[2;2H\u001b_Ga=T,f=24,s=2,v=1,c=2,r=2,C=1;AAD/AP8A\u001b\\\u001b[2;5H█")
        save(picture, "pictures")
        val cell = count(picture, view, 1, 4..4, 0xd8dbe2)
        assertTrue(cell > 100)
        for (rgb in listOf(0x0000ff, 0x00ff00)) {
            assertTrue((1..2).sumOf { count(picture, view, it, 1..2, rgb) } > cell)
            assertEquals(0, listOf(0, 3).sumOf { count(picture, view, it, 0..9, rgb) })
        }
        picture = after("\u001b_Ga=d\u001b\\")
        assertEquals(0, (0..3).sumOf { count(picture, view, it, 0..9, 0x0000ff) })
        // Behind text.
        picture = after("\u001b[H\u001b[2J\u001b_Ga=T,z=-1,f=24,s=1,v=1,c=2,r=1,C=1;AAD/\u001b\\█")
        assertTrue(count(picture, view, 0, 0..0, 0xd8dbe2) > cell * 0.8)
        assertTrue(count(picture, view, 0, 1..1, 0x0000ff) > cell * 0.8)
        // With characters as places, which nobody should see where the picture is transparent.
        val placeholder = String(Character.toChars(0x10eeee))
        picture = after("\u001bc\u001b[?25l\u001b_Ga=T,U=1,q=2,i=1,f=32,s=1,v=1,c=2,r=1;AAAAAA==\u001b\\\u001b[31m$placeholder\u0305\u0305$placeholder\u001b[m")
        assertEquals(count(picture, view, 1, 0..3, 0x101214), count(picture, view, 0, 0..3, 0x101214))
        // A file.
        val png = java.io.ByteArrayOutputStream()
        Bitmap.createBitmap(40, 20, Bitmap.Config.ARGB_8888).apply { eraseColor(0xffff0000.toInt()) }.compress(Bitmap.CompressFormat.PNG, 100, png)
        val text = android.util.Base64.encodeToString(png.toByteArray(), android.util.Base64.NO_WRAP)
        picture = after("\u001bc\u001b[?25l\u001b_Ga=T,f=100,c=2,r=1;$text\u001b\\")
        assertTrue(count(picture, view, 0, 0..1, 0xff0000) > cell * 1.6)
        take()
        terminal.write("\u001b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\u001b\\")
        assertEquals("\u001b_Gi=31;OK\u001b\\", take())
        terminal.close()
    }

    @Test
    fun finding() = onMain {
        val (view, terminal) = view()
        terminal.write((0..99).joinToString("\r\n") { "line $it" })
        picture(view)
        assertTrue(view.find("LINE 9"))
        assertEquals("line 9" to 0, view.selectedText to terminal.info().offset)
        // The oldest one that begins so, which is far above.
        repeat(10) { assertTrue(view.find("line 9")) }
        assertTrue(terminal.info().offset > 50)
        assertTrue(!view.find("LINE", matchCase = true) && !view.find("nothing"))
        assertEquals("line 9", view.selectedText)
        assertEquals(Terminal.Range(0, 0, 0, 3), Terminal(20, 2).run { write("한글 a"); wordAt(0, 1).also { close() } })
        terminal.close()
    }

    @Test
    fun theScene() = onMain {
        val terminal = Terminal()
        val view = TerminalView(instrumentation.targetContext)
        view.lineHeight = 1f
        view.textSize = 28 / instrumentation.targetContext.resources.displayMetrics.scaledDensity
        view.terminal = terminal
        val painter = RowPainter(view.typeface, 28f, 1f)
        val (width, height) = painter.x(80).toInt() + 1 to painter.height * 24
        view.layout(0, 0, width, height)
        assertEquals(80 to 24, terminal.info().let { it.cols to it.rows })
        terminal.write(instrumentation.context.assets.open("scene.ansi").readBytes())
        view.layout(0, 0, width, height - 1)
        view.layout(0, 0, width, height)
        save(Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }, "scene")
        terminal.close()
    }

    @Test
    fun koreanIsSentOnce() = onMain {
        val (view, terminal) = view()
        val input: InputConnection = view.onCreateInputConnection(EditorInfo())
        take()
        for (part in listOf("ㅎ", "하", "한")) input.setComposingText(part, 1)
        assertEquals("", take())
        assertTrue(count(picture(view), view, 0, 0..1, 0xd8dbe2) > 20)
        // The next syllable, as keyboards do it.
        input.commitText("한", 1)
        input.setComposingText("그", 1)
        input.setComposingText("글", 1)
        assertEquals("한", take())
        input.finishComposingText()
        assertEquals("글", take())
        // A word that is composed again and replaced: it is taken back, and typed anew.
        input.setComposingRegion(0, 2)
        input.setComposingText("한국", 1)
        input.finishComposingText()
        assertEquals("\u007f\u007f한국", take())
        input.deleteSurroundingText(1, 0)
        assertEquals("\u007f", take())
        // More than the field has: that was typed before.
        input.deleteSurroundingText(3, 0)
        assertEquals("\u007f\u007f\u007f", take())
        // A paste in the middle of a syllable loses nothing.
        input.setComposingText("가", 1)
        view.paste("!")
        assertEquals("가!", take())
        terminal.close()
    }

    @Test
    fun keys() = onMain {
        val (view, terminal) = view()
        take()
        fun press(code: Int, meta: Int = 0) {
            val now = SystemClock.uptimeMillis()
            for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) view.dispatchKeyEvent(KeyEvent(now, now, action, code, 0, meta))
        }
        press(KeyEvent.KEYCODE_ENTER)
        press(KeyEvent.KEYCODE_DEL)
        press(KeyEvent.KEYCODE_DPAD_UP)
        press(KeyEvent.KEYCODE_C, KeyEvent.META_CTRL_ON or KeyEvent.META_CTRL_LEFT_ON)
        press(KeyEvent.KEYCODE_A)
        press(KeyEvent.KEYCODE_B, KeyEvent.META_SHIFT_ON or KeyEvent.META_SHIFT_LEFT_ON)
        press(KeyEvent.KEYCODE_TAB, KeyEvent.META_SHIFT_ON or KeyEvent.META_SHIFT_LEFT_ON)
        assertEquals("\r\u007f\u001b[A\u0003aB\u001b[Z", take())
        terminal.close()
    }

    @Test
    fun aFingerScrolls() = onMain {
        val (view, terminal) = view()
        terminal.write((1..200).joinToString("\r\n") { "line $it" })
        picture(view)
        val start = SystemClock.uptimeMillis()
        fun touch(action: Int, y: Float, at: Long) = MotionEvent.obtain(start, start + at, action, 100f, y, 0).also { view.dispatchTouchEvent(it) }.recycle()
        touch(MotionEvent.ACTION_DOWN, 100f, 0)
        for (step in 1..10) touch(MotionEvent.ACTION_MOVE, 100f + step * 40, step * 100L)
        touch(MotionEvent.ACTION_CANCEL, 500f, 2000)
        assertTrue(terminal.info().offset > 3)
        terminal.close()
    }

    @Test
    fun aFingerSelects() = onMain {
        val (view, terminal) = view()
        terminal.write("\r\n\r\nhello world and more")
        assertTrue(view.find("world"))
        // As if by a long press, which takes time.
        TerminalView::class.java.getDeclaredField("finger").apply { isAccessible = true }.setBoolean(view, true)
        picture(view)
        val (width, height) = view.width.toFloat() / terminal.info().cols to view.height.toFloat() / terminal.info().rows
        fun drag(from: Int, to: Int) {
            val start = SystemClock.uptimeMillis()
            for ((action, col) in listOf(MotionEvent.ACTION_DOWN to from, MotionEvent.ACTION_MOVE to to, MotionEvent.ACTION_UP to to)) {
                MotionEvent.obtain(start, SystemClock.uptimeMillis(), action, (col + 0.4f) * width, 3.3f * height, 0).also { view.dispatchTouchEvent(it) }.recycle()
            }
        }
        // The knobs are below the row: the one at the end, and then the one at the start.
        drag(11, 14)
        assertEquals("world and", view.selectedText)
        drag(6, 0)
        assertEquals("hello world and", view.selectedText)
        save(picture(view), "knobs")
        terminal.close()
    }
}
