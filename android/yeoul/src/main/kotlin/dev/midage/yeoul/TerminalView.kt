package dev.midage.yeoul

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Typeface
import android.os.SystemClock
import android.text.Editable
import android.text.InputType
import android.util.AttributeSet
import android.util.TypedValue
import android.view.ActionMode
import android.view.GestureDetector
import android.view.InputDevice
import android.view.KeyEvent
import android.view.Menu
import android.view.MenuItem
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.widget.OverScroller
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** The radius of what an end of a selection is held by. */
private const val KNOB = 6f

/**
 * Shows a [Terminal], and gives it what is typed. As many columns and rows as fit are in it.
 *
 * A finger scrolls, a long press selects, a tap brings the keyboard. For Compose put it into an `AndroidView`.
 */
class TerminalView @JvmOverloads constructor(context: Context, attributes: AttributeSet? = null) : View(context, attributes) {
    /** What it shows. The view doesn't close it. */
    var terminal: Terminal? = null
        set(value) {
            if (field === value) return
            field?.onChange = null
            field = value
            selection = null
            info = null
            pictures.clear()
            if (value == null) return
            value.onChange = ::schedule
            value.setTheme(theme)
            fit()
            look(insist = true)
        }

    var theme = Theme()
        set(value) {
            field = value
            terminal?.setTheme(value)
        }

    /** In scaled pixels. */
    var textSize = 13f
        set(value) {
            field = value
            remake()
        }

    /** One with characters of the same width. */
    var typeface: Typeface = Typeface.MONOSPACE
        set(value) {
            field = value
            remake()
        }

    var lineHeight = 1.1f
        set(value) {
            field = value
            remake()
        }

    private var painter = fonts()
    private var info: Terminal.Info? = null
    private val row = Row()
    private val pictures = Pictures()

    init {
        isFocusable = true
        isFocusableInTouchMode = true
        contentDescription = "terminal"
    }

    private fun fonts() =
        RowPainter(typeface, TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, textSize, resources.displayMetrics), lineHeight)

    private fun remake() {
        painter = fonts()
        info = null
        fit()
        look(insist = true)
    }

    // Frames.

    private var scheduled = false

    /** When a program began to draw a frame that isn't complete yet. */
    private var waitsSince = 0L

    /** Has it look at the terminal with the next frame: once for all that comes until then. */
    private fun schedule() {
        if (scheduled) return
        scheduled = true
        postOnAnimation {
            scheduled = false
            look(insist = false)
        }
    }

    private fun look(insist: Boolean) {
        val terminal = terminal ?: return
        val now = SystemClock.uptimeMillis()
        val late = waitsSince != 0L && now - waitsSince > 1000
        if (!Native.look(terminal.handle, insist || late)) {
            if (waitsSince == 0L) waitsSince = now
            schedule()
            return
        }
        waitsSince = 0
        val before = info
        val info = terminal.info()
        this.info = info
        if (before == null || info.paletteChanged) Native.palette(terminal.handle, painter.palette)
        Native.drawn(terminal.handle)
        pictures.look(terminal)
        // The canvas is one of the GPU's, and records the whole view in any case.
        invalidate()
    }

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        fit()
        look(insist = true)
    }

    private fun fit() {
        // Programs ask how many pixels a cell has, and how many cells a picture takes follows from it.
        terminal?.let { Native.setPictures(it.handle, PICTURE_LIMIT, painter.width.roundToInt(), painter.height) }
        if (width == 0 || height == 0) return
        val cols = (width - paddingLeft - paddingRight) / painter.width
        val rows = (height - paddingTop - paddingBottom) / painter.height
        terminal?.resize(max(2, cols.toInt()), max(1, rows))
    }

    private val paint = Paint()

    override fun onDraw(canvas: Canvas) {
        val terminal = terminal ?: return
        val info = info ?: return
        canvas.drawColor(painter.opaque(painter.palette[257]))
        canvas.translate(paddingLeft.toFloat(), paddingTop.toFloat())
        pictures.draw(canvas, painter.width, painter.height, behind = true)
        for (at in 0 until info.rows) {
            if (!row.read(terminal, at, frame = true)) break
            canvas.save()
            canvas.translate(0f, (at * painter.height).toFloat())
            painter.draw(canvas, terminal, row)
            canvas.restore()
        }
        pictures.draw(canvas, painter.width, painter.height, behind = false)
        for (at in 0 until info.rows) {
            selected(at, info)?.let { painter.rect(canvas, it.first, it.last + 1, theme.selection or (0x8c shl 24)) }
            if (at == info.cursorRow && row.read(terminal, at, frame = true)) {
                if (draft.isNotEmpty()) painter.draft(canvas, draft, info.cursorCol) else if (info.cursorVisible) cursor(canvas, terminal, info)
            }
            canvas.translate(0f, painter.height.toFloat())
        }
        canvas.translate(0f, (-info.rows * painter.height).toFloat())
        paint.color = painter.opaque(painter.palette[258])
        paint.style = Paint.Style.FILL
        for (knob in knobs()) knob?.let { (x, y) -> canvas.drawCircle(x, y, KNOB * density, paint) }
    }

    private val density get() = resources.displayMetrics.density

    /** Where the knobs are, below the ends of what a finger selected. Null for one that isn't in view. */
    private fun knobs(): List<Pair<Float, Float>?> {
        val (from, to) = selection ?: return emptyList()
        val info = info ?: return emptyList()
        if (!finger) return emptyList()
        fun knob(row: Long, col: Int): Pair<Float, Float>? {
            val at = row - info.top
            return if (at < 0 || at >= info.rows) null else painter.x(col) to (at + 1) * painter.height + KNOB * density
        }
        return listOf(knob(from.row, from.col), knob(to.row, to.col + 1))
    }

    private fun cursor(canvas: Canvas, terminal: Terminal, info: Terminal.Info) {
        val col = info.cursorCol
        val end = col + if (col < row.cols && row.cells[col] and WIDE != 0) 2 else 1
        val (left, right) = painter.x(col) to painter.x(end)
        val height = painter.height.toFloat()
        paint.color = painter.opaque(painter.palette[258])
        paint.style = if (isFocused) Paint.Style.FILL else Paint.Style.STROKE
        paint.strokeWidth = resources.displayMetrics.density
        val thin = 2 * resources.displayMetrics.density
        when {
            !isFocused -> canvas.drawRect(left + 1, 1f, right - 1, height - 1, paint)
            info.cursorShape == 2 -> canvas.drawRect(left, height - thin, right, height, paint)
            info.cursorShape == 3 -> canvas.drawRect(left, 0f, left + thin, height, paint)
            else -> {
                canvas.drawRect(left, 0f, right, height, paint)
                painter.under(canvas, terminal, row, col, painter.palette[257])
            }
        }
    }

    // What goes to the program.

    private fun send(data: ByteArray?) {
        if (data != null && data.isNotEmpty()) terminal?.onData?.invoke(data)
    }

    /** For what a person typed: then the newest output is what they want to see. */
    private fun type(data: ByteArray) {
        if (data.isEmpty()) return
        select(null)
        if ((info?.offset ?: 0) > 0) terminal?.scrollTo(0)
        send(data)
    }

    /** Text as if it was pasted. */
    fun paste(text: String) {
        settle()
        terminal?.let { type(it.encodePaste(text)) }
    }

    // Text, from input methods. What they have in their field is the only source of it, as for the browser's view: `sent` is the part that the
    // program has, and what is different is sent, a DEL for each character that is gone.

    private val field = Editable.Factory.getInstance().newEditable("")
    private var sent = ""
    private var draft = ""

    override fun onCheckIsTextEditor() = true

    override fun onCreateInputConnection(attributes: EditorInfo): InputConnection {
        // Not a password: with that some keyboards compose no Korean.
        attributes.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        attributes.imeOptions = EditorInfo.IME_ACTION_NONE or EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        clearField()
        attributes.initialSelStart = 0
        attributes.initialSelEnd = 0
        return Connection()
    }

    private inner class Connection : BaseInputConnection(this, true) {
        override fun getEditable() = field

        private fun after(result: Boolean): Boolean {
            sync()
            return result
        }

        override fun commitText(text: CharSequence, position: Int) = after(super.commitText(text, position))
        override fun setComposingText(text: CharSequence, position: Int) = after(super.setComposingText(text, position))
        override fun setComposingRegion(start: Int, end: Int) = after(super.setComposingRegion(start, end))
        override fun finishComposingText() = after(super.finishComposingText())

        override fun deleteSurroundingText(before: Int, after: Int): Boolean {
            // What was there before the field was.
            val missing = before - field.length
            val result = after(super.deleteSurroundingText(before, after))
            if (missing > 0) type(ByteArray(missing) { 0x7f })
            return result
        }

        override fun performEditorAction(action: Int): Boolean {
            settle()
            clearField()
            terminal?.key("Enter", "Enter")?.let(::type)
            return true
        }
    }

    private fun sync() {
        val from = BaseInputConnection.getComposingSpanStart(field)
        val to = BaseInputConnection.getComposingSpanEnd(field)
        val composing = from in 0 until to
        val text = field.toString()
        val done = if (composing) text.removeRange(from, to) else text
        val data = difference(sent, done)
        sent = done
        draft = if (composing) text.substring(from, to) else ""
        if (data.isNotEmpty()) type(data.toByteArray())
        invalidate()
        // It would grow for ever.
        if (!composing && field.length > 256) restartInput()
    }

    private fun clearField() {
        field.clear()
        sent = ""
        draft = ""
    }

    private fun restartInput() {
        clearField()
        context.getSystemService(InputMethodManager::class.java)?.restartInput(this)
    }

    /** Sends what is being composed as it is: it was on the screen, so whoever typed it takes it for typed. */
    private fun settle() {
        if (draft.isEmpty()) return
        val text = draft
        restartInput()
        type(text.toByteArray())
        invalidate()
    }

    // Keys: of a keyboard with cables, and those that one on the screen sends as such.

    override fun onKeyDown(code: Int, event: KeyEvent): Boolean {
        val terminal = terminal ?: return super.onKeyDown(code, event)
        val modifiers = Keys.modifiers(event)
        if (modifiers and 15 == Keys.CTRL or Keys.SHIFT) {
            if (code == KeyEvent.KEYCODE_C && selection != null) return true.also { copy() }
            if (code == KeyEvent.KEYCODE_V) return true.also { pasteClipboard() }
        }
        val (key, place) = Keys.names(event) ?: return super.onKeyDown(code, event)
        val data = terminal.key(key, place, modifiers, if (event.repeatCount > 0) 1 else 0) ?: return super.onKeyDown(code, event)
        settle()
        if (data.isNotEmpty()) {
            type(data)
            // What the field has isn't what is before the cursor any more.
            if (field.isNotEmpty()) restartInput()
        } else if (key != "Dead") {
            type(key.toByteArray())
        }
        return true
    }

    override fun onKeyUp(code: Int, event: KeyEvent): Boolean {
        val (key, place) = Keys.names(event) ?: return super.onKeyUp(code, event)
        send(terminal?.key(key, place, Keys.modifiers(event), 2))
        return true
    }

    override fun onFocusChanged(focused: Boolean, direction: Int, from: Rect?) {
        super.onFocusChanged(focused, direction, from)
        if (!focused) settle()
        terminal?.let { send(Native.focus(it.handle, focused)) }
        invalidate()
    }

    fun showKeyboard() {
        requestFocus()
        context.getSystemService(InputMethodManager::class.java)?.showSoftInput(this, 0)
    }

    // Fingers and the mouse.

    /** A cell by the number of its row, so that it stays when output comes. */
    private data class Place(val row: Long, val col: Int) : Comparable<Place> {
        override fun compareTo(other: Place) = compareValuesBy(this, other, Place::row, Place::col)
    }

    private var selection: Pair<Place, Place>? = null
    private var anchor: Pair<Place, Place>? = null
    private var finger = false
    /** How far a finger on a knob is below the row that it means. */
    private var lift = 0f
    private var held = -1
    private var reported = -1 to -1
    private var rest = 0f
    private var flung = 0
    private val scroller = OverScroller(context)

    private fun cell(x: Float, y: Float): Pair<Int, Int> {
        val (rows, cols) = info?.let { it.rows to it.cols } ?: (1 to 1)
        val row = ((y - paddingTop) / painter.height).toInt().coerceIn(0, rows - 1)
        return row to ((x - paddingLeft) / painter.width).toInt().coerceIn(0, cols - 1)
    }

    private fun place(x: Float, y: Float) = cell(x, y).let { (row, col) -> Place((info?.top ?: 0) + row, col) }

    private fun report(kind: Int, button: Int, event: MotionEvent) {
        val at = cell(event.x, event.y)
        if (kind == 2 && at == reported) return
        reported = at
        terminal?.let { send(Native.mouse(it.handle, kind, button, at.first, at.second, 0)) }
    }

    private val gestures = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
        override fun onDown(event: MotionEvent): Boolean {
            scroller.forceFinished(true)
            return true
        }

        override fun onSingleTapUp(event: MotionEvent): Boolean {
            val terminal = terminal ?: return true
            val at = place(event.x, event.y)
            val link = terminal.linkAt((at.row - terminal.info().screen).toInt(), at.col)
            when {
                selection != null -> select(null)
                link != null -> terminal.onLink?.invoke(link)
                else -> {
                    settle()
                    if (info?.mouse == true) {
                        report(0, 0, event)
                        report(1, 0, event)
                    }
                    showKeyboard()
                }
            }
            return true
        }

        override fun onScroll(first: MotionEvent?, event: MotionEvent, x: Float, y: Float): Boolean {
            scrollBy(y, event.x, event.y)
            return true
        }

        override fun onFling(first: MotionEvent?, event: MotionEvent, x: Float, y: Float): Boolean {
            // Only for the scrollback: a program would still get the wheel long after the finger.
            if (info?.mouse == true || info?.alternateScreen == true) return true
            flung = 0
            scroller.fling(0, 0, 0, -y.toInt(), 0, 0, Int.MIN_VALUE, Int.MAX_VALUE)
            postInvalidateOnAnimation()
            return true
        }

        override fun onLongPress(event: MotionEvent) {
            val word = word(place(event.x, event.y))
            finger = true
            anchor = word
            select(word)
            parent?.requestDisallowInterceptTouchEvent(true)
            performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS)
        }
    })

    override fun computeScroll() {
        if (!scroller.computeScrollOffset()) return
        val by = scroller.currY - flung
        flung = scroller.currY
        scrollBy(by.toFloat(), 0f, 0f)
        postInvalidateOnAnimation()
    }

    /** Pixels, down if positive. */
    private fun scrollBy(pixels: Float, x: Float, y: Float) {
        rest += pixels / painter.height
        val rows = rest.toInt()
        val terminal = terminal ?: return
        if (rows == 0) return
        rest -= rows
        val (row, col) = cell(x, y)
        send(Native.wheel(terminal.handle, rows, row, col, 0))
        schedule()
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.isFromSource(InputDevice.SOURCE_MOUSE)) return onMouse(event)
        if (event.actionMasked == MotionEvent.ACTION_DOWN && pull(event)) return true
        val anchor = anchor
        if (anchor != null) {
            when (event.actionMasked) {
                MotionEvent.ACTION_MOVE -> extend(anchor, event)
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    this.anchor = null
                    offer()
                }
            }
            if (lift > 0) {
                if (this.anchor == null) lift = 0f
                return true
            }
        }
        gestures.onTouchEvent(event)
        return true
    }

    /** Takes hold of the knob under a finger, if one is there. */
    private fun pull(event: MotionEvent): Boolean {
        val (from, to) = selection ?: return false
        val far = knobs().map { if (it == null) Float.MAX_VALUE else hypot(it.first + paddingLeft - event.x, it.second + paddingTop - event.y) }
        val which = far.indices.minByOrNull { far[it] } ?: return false
        if (far[which] > 24 * density) return false
        val other = if (which == 0) to else from
        anchor = other to other
        lift = painter.height / 2f + KNOB * density
        actions?.finish()
        parent?.requestDisallowInterceptTouchEvent(true)
        return true
    }

    private fun extend(anchor: Pair<Place, Place>, event: MotionEvent) {
        val at = place(event.x, event.y - lift)
        select(minOf(anchor.first, at) to maxOf(anchor.second, at))
    }

    private fun onMouse(event: MotionEvent): Boolean {
        val shift = event.metaState and KeyEvent.META_SHIFT_ON != 0
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                settle()
                requestFocus()
                if (info?.mouse == true && !shift) {
                    held = when (event.buttonState) {
                        MotionEvent.BUTTON_SECONDARY -> 2
                        MotionEvent.BUTTON_TERTIARY -> 1
                        else -> 0
                    }
                    report(0, held, event)
                } else {
                    select(null)
                    finger = false
                    anchor = place(event.x, event.y).let { it to it }
                }
            }
            MotionEvent.ACTION_MOVE -> if (held >= 0) report(2, held, event) else anchor?.let { extend(it, event) }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (held >= 0) report(1, held, event)
                held = -1
                anchor = null
            }
        }
        return true
    }

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_SCROLL) {
            scrollBy(-event.getAxisValue(MotionEvent.AXIS_VSCROLL) * 3 * painter.height, event.x, event.y)
            return true
        }
        if (event.actionMasked == MotionEvent.ACTION_HOVER_MOVE && info?.mouse == true) report(2, 3, event)
        return super.onGenericMotionEvent(event)
    }

    // Selecting.

    private var actions: ActionMode? = null

    private fun select(new: Pair<Place, Place>?) {
        if (selection == new) return
        selection = new
        if (new == null) actions?.finish()
        invalidate()
    }

    private fun selected(at: Int, info: Terminal.Info): IntRange? {
        val (from, to) = selection ?: return null
        val row = info.top + at
        if (row < from.row || row > to.row) return null
        return (if (row == from.row) from.col else 0)..(if (row == to.row) to.col else info.cols - 1)
    }

    private fun word(at: Place): Pair<Place, Place> {
        val terminal = terminal ?: return at to at
        val screen = terminal.info().screen
        return terminal.wordAt((at.row - screen).toInt(), at.col)?.let { places(it, screen) } ?: (at to at)
    }

    private fun places(range: Terminal.Range, screen: Long) =
        Place(screen + range.fromLine, range.fromCol) to Place(screen + range.toLine, range.toCol)

    /**
     * Selects the next place of a text and moves the view there: an older one if `backwards`, and on from the other end after the last one.
     * While more is typed the place stays, if it still is one. False if there is none.
     */
    @JvmOverloads
    fun find(text: String, backwards: Boolean = true, matchCase: Boolean = false): Boolean {
        val terminal = terminal ?: return false
        val screen = terminal.info().screen
        val now = selection?.let { (from, to) -> Terminal.Range((from.row - screen).toInt(), from.col, (to.row - screen).toInt(), to.col) }
        val found = terminal.find(text, backwards, matchCase, now) ?: return false
        terminal.reveal(found.fromLine)
        select(places(found, screen))
        return true
    }

    val selectedText: String
        get() {
            val (from, to) = selection ?: return ""
            val terminal = terminal ?: return ""
            val screen = terminal.info().screen
            return terminal.textBetween((from.row - screen).toInt(), from.col, (to.row - screen).toInt(), to.col)
        }

    fun copy() {
        val text = selectedText
        if (text.isNotEmpty()) context.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("terminal", text))
        select(null)
    }

    fun pasteClipboard() {
        val clip = context.getSystemService(ClipboardManager::class.java)?.primaryClip ?: return
        if (clip.itemCount > 0) paste(clip.getItemAt(0).coerceToText(context).toString())
    }

    /** The bar with what can be done with the selection. */
    private fun offer() {
        actions?.finish()
        actions = startActionMode(object : ActionMode.Callback2() {
            override fun onCreateActionMode(mode: ActionMode, menu: Menu): Boolean {
                menu.add(0, android.R.id.copy, 0, android.R.string.copy)
                menu.add(0, android.R.id.paste, 1, android.R.string.paste)
                return true
            }

            override fun onPrepareActionMode(mode: ActionMode, menu: Menu) = false

            override fun onActionItemClicked(mode: ActionMode, item: MenuItem): Boolean {
                if (item.itemId == android.R.id.copy) copy() else pasteClipboard()
                return true
            }

            override fun onDestroyActionMode(mode: ActionMode) {
                actions = null
            }

            override fun onGetContentRect(mode: ActionMode, view: View, out: Rect) {
                val (from, to) = selection ?: return super.onGetContentRect(mode, view, out)
                val top = info?.top ?: 0
                val first = ((from.row - top) * painter.height).toInt().coerceIn(0, height)
                out.set(0, first, width, min(height, ((to.row - top + 1) * painter.height).toInt().coerceAtLeast(first)))
            }
        }, ActionMode.TYPE_FLOATING)
    }

    override fun onInitializeAccessibilityNodeInfo(node: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(node)
        node.text = terminal?.text
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        actions?.finish()
    }
}

/** What has to be sent to turn `from` into `to` at the end of a line. */
internal fun difference(from: String, to: String): String {
    val (old, now) = from.codePoints().toArray() to to.codePoints().toArray()
    var same = 0
    while (same < old.size && same < now.size && old[same] == now[same]) same++
    return "\u007f".repeat(old.size - same) + String(now, same, now.size - same).replace("\r\n", "\r").replace('\n', '\r')
}
