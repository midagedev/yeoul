package dev.midage.yeoul

/** Colours as 0xRRGGBB. */
data class Theme(
    val foreground: Int = 0xd8dbe2,
    val background: Int = 0x101214,
    val cursor: Int = 0xe8eaf0,
    val selection: Int = 0x35507a,
    /** The 16 ANSI colours. */
    val palette: List<Int> = listOf(
        0x22262b, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xc8ccd4,
        0x5c6370, 0xf07f88, 0xabd68c, 0xf4d08c, 0x7dc1ff, 0xd68eee, 0x6ccad6, 0xffffff,
    ),
) {
    init {
        require(palette.size == 16) { "a palette has 16 colours" }
    }
}

/**
 * A terminal: gets the bytes that a program prints, and knows what the screen looks like.
 *
 * One thread uses it, the main one if a [TerminalView] shows it. [close] it at the end.
 */
class Terminal(cols: Int = 80, rows: Int = 24, scrollback: Int = 10_000) : AutoCloseable {
    private var pointer = Native.create(cols, rows, scrollback)
    internal val handle: Long
        get() = pointer.also { check(it != 0L) { "the terminal was closed" } }

    /** What the program gets: keys, pastes, mouse reports and answers. */
    var onData: ((ByteArray) -> Unit)? = null
    var onResize: ((cols: Int, rows: Int) -> Unit)? = null
    var onTitleChange: ((String) -> Unit)? = null
    var onBell: (() -> Unit)? = null

    /** A program wants this on the clipboard. Nothing is done with it unless you do it. */
    var onCopyRequest: ((String) -> Unit)? = null

    /** A tap on a hyperlink of the program. Nothing is done with it unless you do it. */
    var onLink: ((String) -> Unit)? = null

    /** For the view: there may be something new to draw. */
    internal var onChange: (() -> Unit)? = null

    class Info internal constructor(numbers: IntArray, firstRow: Long) {
        val cols = numbers[0]
        val rows = numbers[1]

        /** Rows in the scrollback, and how far the view is up in it. */
        val history = numbers[2]
        val offset = numbers[3]
        internal val modes = numbers[4]

        /** Of the last frame. The row counts from the top of the view, and can be below it. */
        val cursorRow = numbers[5]
        val cursorCol = numbers[6]
        val cursorVisible = numbers[7] != 0
        internal val cursorShape = numbers[8]
        internal val paletteChanged = numbers[12] != 0
        internal val bells = numbers[15]

        /** The numbers of the first row of the screen, and of the first one in view. A row keeps its number. */
        val screen = firstRow + history
        val top = screen - numbers[10]
        val alternateScreen get() = modes and (1 shl 2) != 0

        /** The program wants to hear of the mouse. */
        val mouse get() = modes and (7 shl 4) != 0
    }

    private val numbers = IntArray(16)

    fun info(): Info {
        val firstRow = Native.info(handle, numbers)
        return Info(numbers, firstRow).also { if (it.bells > 0) onBell?.invoke() }
    }

    /** Takes in what the program printed. A piece can end anywhere, also in the middle of a character. */
    fun write(data: ByteArray, from: Int = 0, length: Int = data.size - from) {
        Native.feed(handle, data, from, length)
        Native.takeReplies(handle)?.let { onData?.invoke(it) }
        Native.takeTitle(handle)?.let { onTitleChange?.invoke(String(it)) }
        Native.takeCopy(handle)?.let { onCopyRequest?.invoke(String(it)) }
        onChange?.invoke()
    }

    fun write(text: String) = write(text.toByteArray())

    fun resize(cols: Int, rows: Int) {
        val now = info()
        if (now.cols == cols && now.rows == rows) return
        Native.resize(handle, cols, rows)
        onResize?.invoke(cols, rows)
        onChange?.invoke()
    }

    fun reset() {
        Native.reset(handle)
        onChange?.invoke()
    }

    /** The colours that it is drawn with. Programs ask for them, and change them. */
    fun setTheme(theme: Theme) {
        Native.setColors(handle, (theme.palette + theme.foreground + theme.background + theme.cursor).toIntArray())
        onChange?.invoke()
    }

    /** Moves the view up into the scrollback, by so many rows from the bottom. */
    fun scrollTo(offset: Int) {
        Native.scrollTo(handle, maxOf(0, offset))
        onChange?.invoke()
    }

    /** The text of the screen as it is now, without spaces at the ends of the lines. */
    val text: String
        get() = info().let { textBetween(0, 0, it.rows - 1, it.cols - 1) }

    /**
     * The text from one cell to another, both included. Lines from 0 on are those of the screen, -1 is the newest of the scrollback. Rows
     * that the terminal wrapped are one line.
     */
    fun textBetween(fromLine: Int, fromCol: Int, toLine: Int, toCol: Int, block: Boolean = false) =
        String(Native.copy(handle, fromLine, fromCol, toLine, toCol, block))

    /** The target of the hyperlink at a cell. A program chose it: look at it before you open it. */
    fun linkAt(line: Int, col: Int) = Native.link(handle, line, col)?.let { String(it) }

    /** From one cell to another, both included. The lines count as for [textBetween]. */
    data class Range(val fromLine: Int, val fromCol: Int, val toLine: Int, val toCol: Int)

    private fun range(found: IntArray?) = found?.let { Range(it[0], it[1], it[2], it[3]) }

    /** What a double click on a cell selects: a word as shells and paths have them. It can go on in the next row. */
    fun wordAt(line: Int, col: Int) = range(Native.word(handle, line, col))

    /** All rows of the line that a row belongs to. */
    fun lineAt(line: Int) = range(Native.line(handle, line))

    /**
     * Looks for a text in the screen and the scrollback, and on from the other end after the last place. If `now` is one of the places the
     * answer is the next one, and else the nearest.
     */
    fun find(text: String, backwards: Boolean = true, matchCase: Boolean = false, now: Range? = null): Range? {
        val flags = (if (matchCase) 1 else 0) or (if (backwards) 2 else 0)
        return range(Native.find(handle, text.toByteArray(), flags, now?.let { intArrayOf(it.fromLine, it.fromCol, it.toLine, it.toCol) }))
    }

    /** Moves the view so that a line is in it, if it isn't. */
    fun reveal(line: Int) {
        Native.reveal(handle, line)
        onChange?.invoke()
    }

    /**
     * What a key sends, with the names that the web has for keys: `a` and `KeyA`, `ArrowUp` and `ArrowUp`. Null is nothing, and an empty
     * list that it types text, which comes from the platform.
     */
    fun key(key: String, code: String, modifiers: Int = 0, event: Int = 0) =
        Native.key(handle, key.toByteArray(), code.toByteArray(), modifiers, event)

    /** What a paste of this text sends. */
    fun encodePaste(text: String) = Native.paste(handle, text.toByteArray())

    override fun close() {
        onChange = null
        if (pointer != 0L) Native.free(pointer)
        pointer = 0
    }
}
