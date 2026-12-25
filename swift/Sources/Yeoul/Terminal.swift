import CYeoul
import Foundation

/// A terminal without a view: gets the bytes that a program prints, and knows what the screen looks like.
///
/// One thread at a time uses it.
public final class Terminal {
    let handle: OpaquePointer

    public init(cols: Int = 80, rows: Int = 24, scrollback: Int = 10_000) {
        handle = yeoul_new(UInt32(clamping: cols), UInt32(clamping: rows), UInt32(clamping: scrollback))
    }

    deinit { yeoul_free(handle) }

    // MARK: What a program prints, and what it gets

    /// Takes in what the program printed. A piece can end anywhere, also in the middle of a character.
    public func feed(_ bytes: UnsafeRawBufferPointer) {
        yeoul_feed(handle, bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count)
    }

    public func feed(_ data: Data) { data.withUnsafeBytes { feed($0) } }

    public func feed(_ text: String) {
        var text = text
        text.withUTF8 { feed(UnsafeRawBufferPointer($0)) }
    }

    /// What the program has to get now. Some wait for it, so take it after each `feed`.
    public func takeReplies() -> Data {
        var out = yeoul_text()
        yeoul_take_replies(handle, &out)
        return Terminal.data(out)
    }

    /// The new title, if there is one.
    public func takeTitle() -> String? {
        var out = yeoul_text()
        return yeoul_take_title(handle, &out) == 0 ? nil : Terminal.string(out)
    }

    /// The text that the program wants on the clipboard, if there is any. Whether it may is up to you.
    public func takeCopy() -> String? {
        var out = yeoul_text()
        return yeoul_take_copy(handle, &out) == 0 ? nil : Terminal.string(out)
    }

    // MARK: Settings

    public func resize(cols: Int, rows: Int) { yeoul_resize(handle, UInt32(clamping: cols), UInt32(clamping: rows)) }
    public func reset() { yeoul_reset(handle) }
    public func setScrollback(_ rows: Int) { yeoul_set_scrollback(handle, UInt32(clamping: rows)) }
    /// The name that programs are told if they ask.
    public func setName(_ name: String) { yeoul_set_name(handle, name) }

    /// The colours that it is drawn with. Programs ask for them, and change them.
    public func setTheme(_ theme: Theme) {
        yeoul_set_colors(handle, theme.palette + [theme.foreground, theme.background, theme.cursor])
    }

    /// Moves the view up into the scrollback, by so many rows from the bottom.
    public func scroll(to offset: Int) { yeoul_scroll_to(handle, UInt32(clamping: offset)) }

    // MARK: Looking at it

    /// Takes a new frame. False, and the last one stays, if a program is in the middle of drawing one.
    @discardableResult public func look(insist: Bool = false) -> Bool { yeoul_look(handle, insist ? 1 : 0) != 0 }
    /// The frame is drawn: `Row.changed` counts from now on.
    public func drawn() { yeoul_drawn(handle) }

    public struct Modes: OptionSet, Sendable {
        public let rawValue: UInt32
        public init(rawValue: UInt32) { self.rawValue = rawValue }
        public static let bracketedPaste = Modes(rawValue: 1 << 0)
        public static let alternateScreen = Modes(rawValue: 1 << 2)
        public static let focusReporting = Modes(rawValue: 1 << 3)
        /// The program wants to hear of the mouse.
        public static let mouse = Modes(rawValue: 7 << 4)
    }

    public enum CursorShape: UInt32, Sendable { case standard, block, underline, bar }

    public struct Info: Sendable {
        public let cols, rows, history, offset: Int
        public let modes: Modes
        /// Of the last frame. The row counts from the top of the view, and can be below it.
        public let cursor: (row: Int, col: Int)
        public let cursorVisible: Bool
        public let cursorShape: CursorShape
        /// How often the bell rang since the last call.
        public let bells: Int
        /// The number of the first row in view. A row keeps its number for as long as there is one.
        public let top: UInt64
        let paletteChanged: Bool
        /// The number of the first row of the screen.
        let screen: UInt64
    }

    public func info() -> Info {
        var out = yeoul_information()
        yeoul_info(handle, &out)
        let screen = out.first_row + UInt64(out.history)
        return Info(
            cols: Int(out.cols), rows: Int(out.rows), history: Int(out.history), offset: Int(out.offset),
            modes: Modes(rawValue: out.modes), cursor: (Int(out.cursor_row), Int(out.cursor_col)),
            cursorVisible: out.cursor_visible != 0, cursorShape: CursorShape(rawValue: out.cursor_shape) ?? .standard,
            bells: Int(out.bells), top: screen - UInt64(out.frame_offset), paletteChanged: out.palette_changed != 0,
            screen: screen)
    }

    /// The text of the screen as it is now, without spaces at the ends of the lines.
    public func text() -> String {
        let info = info()
        return text(from: (0, 0), to: (info.rows - 1, info.cols - 1))
    }

    /// The text from one cell to another, both included. Lines from 0 on are those of the screen, -1 is the newest of the
    /// scrollback. Rows that the terminal wrapped are one line.
    public func text(from: (line: Int, col: Int), to: (line: Int, col: Int), block: Bool = false) -> String {
        var out = yeoul_text()
        yeoul_copy(handle, Int32(clamping: from.line), UInt32(clamping: from.col), Int32(clamping: to.line), UInt32(clamping: to.col), block ? 1 : 0, &out)
        return Terminal.string(out)
    }

    /// The target of the hyperlink at a cell. A program chose it: look at it before you open it.
    public func link(line: Int, col: Int) -> String? {
        var out = yeoul_text()
        yeoul_link(handle, Int32(clamping: line), UInt32(clamping: col), &out)
        return out.length == 0 ? nil : Terminal.string(out)
    }

    /// From one cell to another, both included. The lines count as for `text`.
    public struct Range: Equatable, Sendable {
        public var from, to: (line: Int, col: Int)
        public init(from: (line: Int, col: Int), to: (line: Int, col: Int)) { (self.from, self.to) = (from, to) }
        public static func == (a: Range, b: Range) -> Bool { a.from == b.from && a.to == b.to }

        init(_ c: yeoul_range) { self.init(from: (Int(c.from_line), Int(c.from_col)), to: (Int(c.to_line), Int(c.to_col))) }
        var c: yeoul_range {
            yeoul_range(from_line: Int32(clamping: from.line), from_col: UInt32(clamping: from.col), to_line: Int32(clamping: to.line), to_col: UInt32(clamping: to.col))
        }
    }

    /// What a double click on a cell selects: a word as shells and paths have them. It can go on in the next row.
    public func word(line: Int, col: Int) -> Range? {
        var out = yeoul_range()
        return yeoul_word(handle, Int32(clamping: line), UInt32(clamping: col), &out) == 0 ? nil : Range(out)
    }

    /// All rows of the line that a row belongs to.
    public func line(_ line: Int) -> Range? {
        var out = yeoul_range()
        return yeoul_line(handle, Int32(clamping: line), &out) == 0 ? nil : Range(out)
    }

    /// Looks for a text in the screen and the scrollback, and on from the other end after the last place. If `now` is one of the places the
    /// answer is the next one, and else the nearest.
    public func find(_ text: String, backwards: Bool = true, matchCase: Bool = false, now: Range? = nil) -> Range? {
        var (text, out) = (text, yeoul_range())
        let flags = (backwards ? YEOUL_BACKWARDS : 0) | (matchCase ? YEOUL_MATCH_CASE : 0)
        let found = text.withUTF8 { bytes in
            guard var now = now?.c else { return yeoul_find(handle, bytes.baseAddress, bytes.count, flags, nil, &out) }
            return yeoul_find(handle, bytes.baseAddress, bytes.count, flags, &now, &out)
        }
        return found == 0 ? nil : Range(out)
    }

    /// Moves the view so that a line is in it, if it isn't.
    public func reveal(line: Int) { yeoul_reveal(handle, Int32(clamping: line)) }

    // MARK: What a person does

    public struct Modifiers: OptionSet, Sendable {
        public let rawValue: UInt32
        public init(rawValue: UInt32) { self.rawValue = rawValue }
        public static let shift = Modifiers(rawValue: YEOUL_SHIFT)
        public static let option = Modifiers(rawValue: YEOUL_ALT)
        public static let control = Modifiers(rawValue: YEOUL_CTRL)
        public static let command = Modifiers(rawValue: YEOUL_META)
        public static let capsLock = Modifiers(rawValue: YEOUL_CAPS_LOCK)
    }

    public enum KeyEvent: UInt32, Sendable { case down, again, up }
    public enum KeyAnswer: Equatable, Sendable {
        case nothing
        /// The platform turns it into text, so that dead keys and input methods work.
        case types
        case sends(Data)
    }

    /// What a key sends, with the names that the web has for keys: "a" and "KeyA", "ArrowUp" and "ArrowUp".
    public func key(_ key: String, code: String, modifiers: Modifiers = [], event: KeyEvent = .down, optionIsMeta: Bool = false) -> KeyAnswer {
        var out = yeoul_text()
        let keyboard = YEOUL_MAC | (optionIsMeta ? YEOUL_OPTION_IS_META : 0)
        switch yeoul_key(handle, key, code, modifiers.rawValue, event.rawValue, keyboard, &out) {
        case 1: return .types
        case 2: return .sends(Terminal.data(out))
        default: return .nothing
        }
    }

    public func paste(_ text: String) -> Data {
        var (text, out) = (text, yeoul_text())
        text.withUTF8 { yeoul_paste(handle, $0.baseAddress, $0.count, &out) }
        return Terminal.data(out)
    }

    public enum MouseEvent: UInt32, Sendable { case down, up, move }

    /// What the mouse sends: nothing if the program didn't ask. Button 3 is none.
    public func mouse(_ event: MouseEvent, button: Int, row: Int, col: Int, modifiers: Modifiers = []) -> Data {
        var out = yeoul_text()
        yeoul_mouse(handle, event.rawValue, UInt32(clamping: button), UInt32(clamping: col), UInt32(clamping: row), modifiers.rawValue, &out)
        return Terminal.data(out)
    }

    /// The wheel, by so many rows, down if positive. Nil if it moved the view, else what the program gets.
    public func wheel(rows: Int, row: Int, col: Int, modifiers: Modifiers = []) -> Data? {
        var out = yeoul_text()
        let taken = yeoul_wheel(handle, Int32(clamping: rows), UInt32(clamping: col), UInt32(clamping: row), modifiers.rawValue, &out)
        return taken == 0 ? nil : Terminal.data(out)
    }

    public func focus(_ focused: Bool) -> Data {
        var out = yeoul_text()
        yeoul_focus(handle, focused ? 1 : 0, &out)
        return Terminal.data(out)
    }

    private static func data(_ text: yeoul_text) -> Data {
        text.length == 0 ? Data() : Data(bytes: text.bytes, count: text.length)
    }

    private static func string(_ text: yeoul_text) -> String {
        String(decoding: UnsafeBufferPointer(start: text.bytes, count: text.length), as: UTF8.self)
    }
}

/// Colours as 0xRRGGBB.
public struct Theme: Equatable, Sendable {
    public var foreground: UInt32 = 0xd8dbe2
    public var background: UInt32 = 0x101214
    public var cursor: UInt32 = 0xe8eaf0
    public var selection: UInt32 = 0x35507a
    /// The 16 ANSI colours.
    public var palette: [UInt32] = [
        0x22262b, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xc8ccd4,
        0x5c6370, 0xf07f88, 0xabd68c, 0xf4d08c, 0x7dc1ff, 0xd68eee, 0x6ccad6, 0xffffff,
    ] {
        didSet { precondition(palette.count == 16, "a palette has 16 colours") }
    }
    public init() {}
}
