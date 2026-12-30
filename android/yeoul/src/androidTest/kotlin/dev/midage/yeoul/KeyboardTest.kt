package dev.midage.yeoul

import android.accessibilityservice.AccessibilityServiceInfo
import android.app.Activity
import android.app.UiAutomation
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Rect
import android.os.Bundle
import android.os.SystemClock
import android.text.InputType
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.LinearLayout
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** A terminal, and a field of Android's own below it. */
class KeyboardActivity : Activity() {
    lateinit var view: TerminalView
    lateinit var field: EditText
    val terminal = Terminal()
    val sent = StringBuffer()

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        actionBar?.hide()
        terminal.onData = { sent.append(String(it)); terminal.write(String(it).replace("\r", "\r\n").replace("\u007f", "\b \b").toByteArray()) }
        view = TerminalView(this).also { it.terminal = terminal }
        field = EditText(this).apply { inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or InputType.TYPE_TEXT_FLAG_MULTI_LINE }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, 60, 0, 0)
            addView(view, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
            addView(field, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
        })
    }

    fun type(into: View) {
        into.requestFocus()
        getSystemService(InputMethodManager::class.java).showSoftInput(into, 0)
    }
}

/**
 * Presses the keys of the Korean keyboard on the screen, in the terminal and in Android's own field, which says what is right.
 * `keyboard.yml` sets the keyboard up and asks for it with `-e keyboard true`.
 */
@RunWith(AndroidJUnit4::class)
class KeyboardTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val arguments = InstrumentationRegistry.getArguments()
    private val automation: UiAutomation = instrumentation.uiAutomation
    private val folder = File(arguments.getString("additionalTestOutputDir") ?: instrumentation.targetContext.cacheDir.path).also { it.mkdirs() }

    private fun nodes(): List<AccessibilityNodeInfo> {
        val found = mutableListOf<AccessibilityNodeInfo>()
        fun walk(node: AccessibilityNodeInfo?) {
            node ?: return
            found += node
            for (at in 0 until node.childCount) walk(node.getChild(at))
        }
        automation.windows.filter { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }.forEach { walk(it.root) }
        return found
    }

    private fun keep(name: String) {
        automation.takeScreenshot()?.let { picture -> File(folder, "$name.png").outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) } }
        File(folder, "$name.txt").writeText(nodes().joinToString("\n") {
            val at = Rect().also(it::getBoundsInScreen)
            "${it.className} text=${it.text} description=${it.contentDescription} id=${it.viewIdResourceName} $at"
        })
    }

    private fun tap(x: Float, y: Float) {
        val start = SystemClock.uptimeMillis()
        for ((action, late) in listOf(MotionEvent.ACTION_DOWN to 0L, MotionEvent.ACTION_UP to 40L)) {
            val event = MotionEvent.obtain(start, start + late, action, x, y, 0)
            event.source = InputDevice.SOURCE_TOUCHSCREEN
            automation.injectInputEvent(event, true)
            event.recycle()
            SystemClock.sleep(40)
        }
    }

    /** Where Gboard has its keys. `.` is Enter here, and `<` Backspace. */
    private val places = mapOf('.' to "ime_action", '<' to "del", ' ' to "space", ',' to "bottom_symbol_1") +
        listOf("ㅂㅈㄷㄱㅅㅛㅕㅑㅐㅔ", "ㅁㄴㅇㄹㅎㅗㅓㅏㅣ", " ㅋㅌㅊㅍㅠㅜㅡ").flatMapIndexed { row, keys -> keys.mapIndexed { at, key -> key to "${row}_$at" } }.filter { it.first != ' ' }

    private fun keyboard(): Map<Char, Rect> {
        val found = nodes().associateBy { it.viewIdResourceName?.substringAfter("id/key_pos_", "") }
        return places.mapValues { (key, place) ->
            val node = found[place]
            if (node == null) keep("missing")
            assertNotNull("There is no key $key", node)
            Rect().also(node!!::getBoundsInScreen)
        }
    }

    private fun press(at: Rect, wait: Long = 150) {
        tap(at.exactCenterX(), at.exactCenterY())
        SystemClock.sleep(wait)
    }

    /** What a shell would have in its line. */
    private fun line(sent: String) = StringBuilder().apply {
        for (c in sent.substringBeforeLast('\r')) if (c == '\u007f') { if (isNotEmpty()) setLength(length - 1) } else append(c)
    }.toString()

    @Test
    fun korean() {
        assumeTrue(arguments.getString("keyboard") == "true")
        automation.serviceInfo = automation.serviceInfo.apply { flags = flags or AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS }
        val intent = Intent(instrumentation.targetContext, KeyboardActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val activity = instrumentation.startActivitySync(intent) as KeyboardActivity
        val cases = listOf(
            "ㄱㅏㅂㅅ", "ㅎㅏㄴㅏ", "ㅎㅏㄴ<", "ㄱㅏㄴㅏ<<<ㄷㅏ", "ㅎㅏㄴ  ㄱㅡㄹ", "ㅇㅏㄴㄴㅕㅇㅎㅏㅅㅔㅇㅛ", "ㅎㅏㄴ<<<<", "ㄷㅏㄹㄱㅇㅣ", "ㄱㅏ,ㄴㅏ", "ㅇㅗㅏㄴㅈㅓㄴ",
            // A space that is taken back: the keyboard may take up the word again.
            "ㅎㅏㄴㄱㅡㄹ <<ㅡㄹ", "ㅎㅏㄴㄱㅡㄹ <<<<ㄱㅡㄹ", "ㄱㅏ ㄴㅏ <<<ㄷㅏ", "ㄱㅏㅂㅅㅇㅣ<<ㅅㅣ",
        )
        fun show(view: View): Map<Char, Rect> {
            instrumentation.runOnMainSync { activity.type(view) }
            SystemClock.sleep(3000)
            return keyboard()
        }
        // Now and then the emulator loses a touch, so the field has to say the same twice.
        val field = activity.field
        val right = show(field).let { keys ->
            cases.map { case ->
                val seen = mutableListOf<String>()
                while (seen.size < 6 && seen.groupBy { it }.none { it.value.size == 2 }) {
                    instrumentation.runOnMainSync { field.setText(""); activity.getSystemService(InputMethodManager::class.java).restartInput(field) }
                    SystemClock.sleep(400)
                    for (key in case) press(keys.getValue(key))
                    SystemClock.sleep(300)
                    seen += field.text.toString()
                }
                seen.groupBy { it }.maxBy { it.value.size }.key
            }
        }
        val report = StringBuilder()
        var wrong = 0
        val keys = show(activity.view)
        for (wait in listOf(150L, 20L)) for ((at, case) in cases.withIndex()) {
            activity.sent.setLength(0)
            for (key in case) press(keys.getValue(key), wait)
            if (wait == 150L && case.length > 11) keep("composing-$at")
            press(keys.getValue('.'), 500)
            val sent = activity.sent.toString()
            val same = line(sent) == right[at] && sent.endsWith("\r") && sent.count { it == '\r' } == 1
            if (!same) wrong++
            report.append("${if (same) "same " else "OTHER"} $wait ms $case: field '${right[at]}' terminal '${line(sent)}' sent ${sent.replace("\r", "⏎").replace("\u007f", "⌫")}\n")
        }
        // One of the words that the keyboard offers.
        activity.sent.setLength(0)
        for (key in "ㅎㅏㄴㄱㅜ") press(keys.getValue(key))
        SystemClock.sleep(700)
        keep("offered")
        val offered = nodes().firstOrNull { val text = it.contentDescription?.toString() ?: ""; text.length > 1 && text.all { c -> c in '가'..'힣' } && Rect().also(it::getBoundsInScreen).let { r -> r.bottom <= keys.getValue('ㄱ').top && r.width() > 40 } && text.startsWith("한") && text != "한구" }
        if (offered != null) {
            val word = offered.contentDescription.toString()
            press(Rect().also(offered::getBoundsInScreen), 500)
            press(keys.getValue('.'), 500)
            val sent = activity.sent.toString()
            val same = line(sent).trimEnd() == word
            if (!same) wrong++
            report.append("${if (same) "same " else "OTHER"} offered '$word' terminal '${line(sent)}' sent ${sent.replace("\r", "⏎").replace("\u007f", "⌫")}\n")
        } else report.append("nothing was offered\n")
        keep("after")
        File(folder, "report.txt").writeText(report.toString())
        println(report)
        assertEquals(report.toString(), 0, wrong)
    }
}
