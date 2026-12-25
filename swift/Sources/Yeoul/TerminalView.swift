#if os(macOS)
import AppKit
import CYeoul

/// A terminal to look at and to type in. As many columns and rows as fit are in it.
///
/// Give what the program prints to `write`, and what `onData` gives to the program. `connect` does both for a `LocalProcess`.
@MainActor
public final class TerminalView: NSView, @preconcurrency NSTextInputClient, NSUserInterfaceValidations {
    public let terminal: Terminal

    /// What the program gets: keys, pastes, mouse reports and answers.
    public var onData: ((Data) -> Void)?
    public var onResize: ((_ cols: Int, _ rows: Int) -> Void)?
    public var onTitleChange: ((String) -> Void)?
    public var onBell: (() -> Void)?
    /// A program wants this on the clipboard. Nothing is done with it unless you do it.
    public var onCopyRequest: ((String) -> Void)?
    /// A click with Command on a hyperlink of the program. Nothing is done with it unless you do it.
    public var onLink: ((String) -> Void)?

    public var font: NSFont { didSet { remake() } }
    public var lineHeight: CGFloat = 1 { didSet { remake() } }
    public var theme: Theme {
        didSet {
            terminal.setTheme(theme)
            painter.theme = theme
            schedule()
        }
    }
    /// Option is Alt for programs, and types no special characters.
    public var optionIsMeta = false

    private var painter: RowPainter
    private let pictures = Pictures()
    private var frameInfo: Terminal.Info
    private var process: LocalProcess?

    public init(frame: NSRect = .zero, font: NSFont = .monospacedSystemFont(ofSize: 13, weight: .regular), theme: Theme = Theme(), scrollback: Int = 10_000) {
        terminal = Terminal(scrollback: scrollback)
        terminal.setTheme(theme)
        self.font = font
        self.theme = theme
        painter = RowPainter(font: font, scale: 2, lineHeight: 1, theme: theme)
        terminal.look(insist: true)
        frameInfo = terminal.info()
        super.init(frame: frame)
        wantsLayer = true
        layerContentsRedrawPolicy = .onSetNeedsDisplay
        remake()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("made in code") }

    deinit { frameTimer?.invalidate() }

    // MARK: The program

    public func write(_ data: Data) {
        terminal.feed(data)
        let replies = terminal.takeReplies()
        if !replies.isEmpty { onData?(replies) }
        if let title = terminal.takeTitle() { onTitleChange?(title) }
        if let text = terminal.takeCopy() { onCopyRequest?(text) }
        schedule()
    }

    public func write(_ text: String) { write(Data(text.utf8)) }

    /// Shows this process, and gives it what is typed.
    public func connect(_ process: LocalProcess) {
        self.process = process
        process.onOutput = { [weak self] in self?.write($0) }
        onData = { [weak process] in process?.write($0) }
        onResize = { [weak process] in process?.resize(cols: $0, rows: $1) }
        process.resize(cols: frameInfo.cols, rows: frameInfo.rows)
    }

    private func send(_ data: Data) {
        guard !data.isEmpty else { return }
        onData?(data)
    }

    /// For what a person typed: then the newest output is what they want to see.
    private func type(_ data: Data) {
        guard !data.isEmpty else { return }
        select(nil)
        if terminal.info().offset > 0 {
            terminal.scroll(to: 0)
            schedule()
        }
        send(data)
    }

    // MARK: Size

    /// In points.
    public var cellSize: CGSize { painter.cell }

    public override var isFlipped: Bool { true }
    public override var isOpaque: Bool { true }

    private func remake() {
        painter = RowPainter(font: font, scale: window?.backingScaleFactor ?? 2, lineHeight: lineHeight, theme: theme)
        let scale = window?.backingScaleFactor ?? 2
        yeoul_set_pictures(terminal.handle, Pictures.limit, UInt32((cellSize.width * scale).rounded()), UInt32((cellSize.height * scale).rounded()))
        fit()
        needsDisplay = true
        schedule()
    }

    public override func setFrameSize(_ size: NSSize) {
        super.setFrameSize(size)
        fit()
    }

    public override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        remake()
    }

    private func fit() {
        guard bounds.width > 0, bounds.height > 0 else { return }
        let cols = max(2, Int(bounds.width / painter.cell.width))
        let rows = max(1, Int(bounds.height / painter.cell.height))
        let now = terminal.info()
        guard cols != now.cols || rows != now.rows else { return }
        terminal.resize(cols: cols, rows: rows)
        needsDisplay = true
        look(insist: true)
        onResize?(cols, rows)
    }

    // MARK: Drawing

    private var scheduled = false
    /// When a program began to draw a frame that isn't complete yet.
    private var waitsSince: CFTimeInterval?
    private var frameTimer: Timer?

    /// Has it look at the terminal soon: once for all that comes until then.
    private func schedule(after delay: TimeInterval = 1.0 / 120) {
        guard !scheduled else { return }
        scheduled = true
        let timer = Timer(timeInterval: delay, repeats: false) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.scheduled = false
                self?.look(insist: false)
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        frameTimer = timer
    }

    /// Takes a frame, and has AppKit draw the rows that changed.
    func look(insist: Bool) {
        let late = waitsSince.map { CACurrentMediaTime() - $0 > 1 } ?? false
        guard terminal.look(insist: insist || late) else {
            if waitsSince == nil { waitsSince = CACurrentMediaTime() }
            schedule(after: 1.0 / 60)
            return
        }
        waitsSince = nil
        let (before, info) = (frameInfo, terminal.info())
        frameInfo = info
        if info.bells > 0 { onBell?() }
        if info.paletteChanged || painter.palette.isEmpty {
            painter.palette = Array(UnsafeBufferPointer(start: yeoul_palette(terminal.handle), count: 259))
            needsDisplay = true
        }
        var row = yeoul_row_t()
        for at in 0..<info.rows where yeoul_row(terminal.handle, UInt32(at), &row) != 0 && row.changed != 0 { invalidate(at) }
        pictures.look(terminal.handle, rows: info.rows).forEach(invalidate)
        if before.cursor != info.cursor || before.cursorVisible != info.cursorVisible || before.cursorShape != info.cursorShape {
            invalidate(before.cursor.row)
            invalidate(info.cursor.row)
            inputContext?.invalidateCharacterCoordinates()
        }
        if before.top != info.top && selection != nil { needsDisplay = true }
        terminal.drawn()
    }

    private func invalidate(_ row: Int) {
        guard row >= 0, row < frameInfo.rows else { return }
        setNeedsDisplay(NSRect(x: 0, y: CGFloat(row) * painter.cell.height, width: bounds.width, height: painter.cell.height))
    }

    public override func draw(_ dirty: NSRect) {
        guard let context = NSGraphicsContext.current?.cgContext, !painter.palette.isEmpty else { return }
        context.setFillColor(painter.color(painter.palette[257]))
        context.fill(dirty)
        var rects: UnsafePointer<NSRect>?
        var count = 0
        getRectsBeingDrawn(&rects, count: &count)
        let areas = Array(UnsafeBufferPointer(start: rects, count: count))
        let focused = window?.firstResponder === self && window?.isKeyWindow == true
        let shape = frameInfo.cursorShape == .standard ? .block : frameInfo.cursorShape
        let height = painter.cell.height
        var row = yeoul_row_t()
        for at in 0..<frameInfo.rows {
            let area = NSRect(x: 0, y: CGFloat(at) * height, width: bounds.width, height: height)
            // A row that the engine doesn't say has changed is only drawn if something else was over it.
            guard areas.contains(where: { $0.intersects(area) }), yeoul_row(terminal.handle, UInt32(at), &row) != 0 else { continue }
            let here = frameInfo.cursorVisible && frameInfo.cursor.row == at && marked.isEmpty
            context.saveGState()
            context.clip(to: area)
            painter.draw(row, of: terminal.handle, y: area.minY, selected: selected(in: at), block: here && focused && shape == .block ? frameInfo.cursor.col : nil, in: context) { behind in
                pictures.draw(on: at, behind: behind, cell: painter.cell, in: context)
            }
            context.restoreGState()
            if here && !(focused && shape == .block) { cursor(shape, focused, area, in: context) }
            if !marked.isEmpty && frameInfo.cursor.row == at { painter.draft(marked, col: frameInfo.cursor.col, y: area.minY, in: context) }
        }
    }

    private func cursor(_ shape: Terminal.CursorShape, _ focused: Bool, _ area: NSRect, in context: CGContext) {
        var rect = CGRect(x: CGFloat(frameInfo.cursor.col) * painter.cell.width, y: area.minY, width: painter.cell.width, height: area.height)
        let color = painter.color(painter.palette[258])
        guard focused else {
            context.setStrokeColor(color)
            context.setLineWidth(1)
            context.stroke(rect.insetBy(dx: 0.5, dy: 0.5))
            return
        }
        if shape == .bar { rect.size.width = 2 } else { rect = CGRect(x: rect.minX, y: rect.maxY - 2, width: rect.width, height: 2) }
        context.setFillColor(color)
        context.fill(rect)
    }

    // MARK: Focus

    public override var acceptsFirstResponder: Bool { true }

    private func focusChanged(_ focused: Bool) {
        send(terminal.focus(focused))
        invalidate(frameInfo.cursor.row)
    }

    public override func becomeFirstResponder() -> Bool {
        focusChanged(true)
        return true
    }

    public override func resignFirstResponder() -> Bool {
        unmarkText()
        focusChanged(false)
        return true
    }

    public override func viewWillMove(toWindow window: NSWindow?) {
        super.viewWillMove(toWindow: window)
        let center = NotificationCenter.default
        for name in [NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification] {
            if let old = self.window { center.removeObserver(self, name: name, object: old) }
            if let window { center.addObserver(self, selector: #selector(keyChanged), name: name, object: window) }
        }
    }

    @objc private func keyChanged(_ notification: Notification) {
        if window?.firstResponder === self { focusChanged(notification.name == NSWindow.didBecomeKeyNotification) }
    }

    // MARK: Keys

    /// The key that AppKit is asked about now.
    var pressed: NSEvent?

    public override func keyDown(with event: NSEvent) {
        NSCursor.setHiddenUntilMouseMoves(true)
        let modifiers = event.modifierFlags.intersection([.shift, .control, .option, .command])
        if modifiers == .shift, let page = [116: -1, 121: 1][event.keyCode], !frameInfo.modes.contains(.alternateScreen) {
            scroll(by: page * max(1, frameInfo.rows - 1))
            return
        }
        // An input method that is composing gets every key first. What it doesn't want comes back to `doCommand`.
        if marked.isEmpty, case .sends(let data) = encode(event) { return type(data) }
        pressed = event
        interpretKeyEvents([event])
        pressed = nil
    }

    public override func keyUp(with event: NSEvent) {
        if case .sends(let data) = encode(event) { send(data) }
    }

    private func encode(_ event: NSEvent) -> Terminal.KeyAnswer {
        let (key, code) = Keys.names(event)
        return terminal.key(key, code: code, modifiers: Keys.modifiers(event.modifierFlags), event: event.type == .keyUp ? .up : event.isARepeat ? .again : .down, optionIsMeta: optionIsMeta)
    }

    public override func doCommand(by selector: Selector) {
        // Not what AppKit would do with the key, but what a terminal sends for it.
        guard let pressed, case .sends(let data) = encode(pressed) else { return }
        type(data)
    }

    // MARK: Text from input methods

    /// What is being composed. It isn't in the terminal yet.
    private var marked = ""

    private func text(_ string: Any) -> String { (string as? NSAttributedString)?.string ?? string as? String ?? "" }

    public func insertText(_ string: Any, replacementRange: NSRange) {
        marked = ""
        invalidate(frameInfo.cursor.row)
        // Function keys have characters of their own, which mean nothing to a program.
        let typed = text(string).unicodeScalars.filter { !(0xf700...0xf8ff).contains($0.value) }
        type(Data(String(String.UnicodeScalarView(typed)).replacingOccurrences(of: "\n", with: "\r").utf8))
    }

    public func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
        marked = text(string)
        invalidate(frameInfo.cursor.row)
    }

    public func unmarkText() {
        guard !marked.isEmpty else { return }
        let text = marked
        marked = ""
        inputContext?.discardMarkedText()
        // It was on the screen, so whoever typed it takes it for typed.
        type(Data(text.utf8))
        invalidate(frameInfo.cursor.row)
    }

    public func hasMarkedText() -> Bool { !marked.isEmpty }
    public func markedRange() -> NSRange { marked.isEmpty ? NSRange(location: NSNotFound, length: 0) : NSRange(location: 0, length: marked.utf16.count) }
    public func selectedRange() -> NSRange { NSRange(location: marked.utf16.count, length: 0) }
    public func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }
    public func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?) -> NSAttributedString? { nil }
    public func characterIndex(for point: NSPoint) -> Int { NSNotFound }

    public func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect {
        let (at, cell) = (frameInfo.cursor, painter.cell)
        let rect = NSRect(x: CGFloat(at.col) * cell.width, y: CGFloat(at.row) * cell.height, width: cell.width, height: cell.height)
        return window?.convertToScreen(convert(rect, to: nil)) ?? rect
    }

    // MARK: The mouse

    /// A cell by the number of its row, so that it stays when output comes.
    private struct Place: Comparable {
        var row: UInt64
        var col: Int
        static func < (a: Place, b: Place) -> Bool { (a.row, a.col) < (b.row, b.col) }
    }
    private struct Selection {
        var from, to: Place
        var block = false
    }
    private var selection: Selection?
    private var anchor: (from: Place, to: Place, lines: Bool, words: Bool)?
    private var held: Int?
    private var reported = (row: -1, col: -1)
    private var wheel: CGFloat = 0

    private func cell(_ event: NSEvent) -> (row: Int, col: Int) {
        let point = convert(event.locationInWindow, from: nil)
        let (row, col) = (Int((point.y / painter.cell.height).rounded(.down)), Int((point.x / painter.cell.width).rounded(.down)))
        return (min(max(row, 0), frameInfo.rows - 1), min(max(col, 0), frameInfo.cols - 1))
    }

    private func place(_ event: NSEvent) -> Place {
        let at = cell(event)
        return Place(row: frameInfo.top + UInt64(at.row), col: at.col)
    }

    /// Whether the program gets the mouse. Shift and Option take it back.
    private func reports(_ event: NSEvent) -> Bool {
        terminal.info().modes.isDisjoint(with: .mouse) == false && event.modifierFlags.isDisjoint(with: [.shift, .option])
    }

    private func report(_ kind: Terminal.MouseEvent, _ button: Int, _ event: NSEvent) {
        let at = cell(event)
        if kind == .move && at == reported { return }
        reported = at
        send(terminal.mouse(kind, button: button, row: at.row, col: at.col, modifiers: Keys.modifiers(event.modifierFlags)))
    }

    private func down(_ button: Int, _ event: NSEvent) -> Bool {
        window?.makeFirstResponder(self)
        guard reports(event) else { return false }
        held = button
        report(.down, button, event)
        return true
    }

    private func up(_ event: NSEvent) -> Bool {
        guard let button = held else { return false }
        held = nil
        report(.up, button, event)
        return true
    }

    public override func mouseDown(with event: NSEvent) {
        unmarkText()
        if down(0, event) { return }
        let at = place(event)
        let line = Int(Int64(at.row) - Int64(terminal.info().screen))
        if event.modifierFlags.contains(.command), let link = terminal.link(line: line, col: at.col) {
            onLink?(link)
            return
        }
        if event.modifierFlags.contains(.shift), let selection {
            anchor = at < selection.from ? (selection.to, selection.to, false, false) : (selection.from, selection.from, false, false)
            return mouseDragged(with: event)
        }
        let (lines, words) = (event.clickCount >= 3, event.clickCount == 2)
        let around = around(at, lines: lines, words: words)
        anchor = (around.from, around.to, lines, words)
        select(lines || words ? Selection(from: around.from, to: around.to) : nil)
    }

    public override func mouseDragged(with event: NSEvent) {
        if let held { return report(.move, held, event) }
        guard let anchor else { return }
        if follow(event) { look(insist: true) }
        let now = around(place(event), lines: anchor.lines, words: anchor.words)
        select(Selection(from: min(anchor.from, now.from), to: max(anchor.to, now.to), block: event.modifierFlags.contains(.option)))
    }

    /// While something is selected, the view follows a pointer above or below it.
    private func follow(_ event: NSEvent) -> Bool {
        let y = convert(event.locationInWindow, from: nil).y
        guard y < 0 || y > CGFloat(frameInfo.rows) * painter.cell.height else { return false }
        scroll(by: y < 0 ? -1 : 1)
        return true
    }

    public override func mouseUp(with event: NSEvent) {
        if up(event) { return }
        anchor = nil
    }

    public override func rightMouseDown(with event: NSEvent) { if !down(2, event) { super.rightMouseDown(with: event) } }
    public override func rightMouseUp(with event: NSEvent) { if !up(event) { super.rightMouseUp(with: event) } }
    public override func rightMouseDragged(with event: NSEvent) { if let held { report(.move, held, event) } }
    public override func otherMouseDown(with event: NSEvent) { if event.buttonNumber == 2 { _ = down(1, event) } }
    public override func otherMouseUp(with event: NSEvent) { _ = up(event) }
    public override func otherMouseDragged(with event: NSEvent) { if let held { report(.move, held, event) } }
    public override func mouseMoved(with event: NSEvent) { if reports(event) { report(.move, 3, event) } }

    public override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .activeInKeyWindow, .inVisibleRect], owner: self))
    }

    public override func resetCursorRects() { addCursorRect(bounds, cursor: .iBeam) }

    public override func scrollWheel(with event: NSEvent) {
        wheel -= event.hasPreciseScrollingDeltas ? event.scrollingDeltaY / painter.cell.height : event.scrollingDeltaY * 3
        let rows = Int(wheel)
        guard rows != 0 else { return }
        wheel -= CGFloat(rows)
        let at = cell(event)
        if let data = terminal.wheel(rows: rows, row: at.row, col: at.col, modifiers: Keys.modifiers(event.modifierFlags)) { send(data) }
        schedule()
    }

    /// Down if positive.
    public func scroll(by rows: Int) {
        terminal.scroll(to: max(0, terminal.info().offset - rows))
        schedule()
    }

    // MARK: Selecting

    private func select(_ new: Selection?) {
        guard selection != nil || new != nil else { return }
        selection = new
        needsDisplay = true
    }

    private func selected(in row: Int) -> Range<Int> {
        guard let selection else { return 0..<0 }
        let row = frameInfo.top + UInt64(row)
        guard row >= selection.from.row, row <= selection.to.row else { return 0..<0 }
        if selection.block {
            let cols = [selection.from.col, selection.to.col]
            return cols.min()!..<cols.max()! + 1
        }
        let from = row == selection.from.row ? selection.from.col : 0
        let to = row == selection.to.row ? selection.to.col + 1 : frameInfo.cols
        return from..<max(from, to)
    }

    private func around(_ at: Place, lines: Bool, words: Bool) -> (from: Place, to: Place) {
        let screen = Int64(terminal.info().screen)
        let line = Int(Int64(at.row) - screen)
        guard lines || words, let range = lines ? terminal.line(line) : terminal.word(line: line, col: at.col) else { return (at, at) }
        let place = { (at: (line: Int, col: Int)) in Place(row: UInt64(screen + Int64(at.line)), col: at.col) }
        return (place(range.from), place(range.to))
    }

    /// Selects the next place of a text and moves the view there: an older one if `backwards`, and on from the other end after the last one.
    /// While more is typed the place stays, if it still is one. False if there is none.
    @discardableResult public func find(_ text: String, backwards: Bool = true, matchCase: Bool = false) -> Bool {
        let screen = Int64(terminal.info().screen)
        let line = { (row: UInt64) in Int(Int64(row) - screen) }
        let now = selection.map { Terminal.Range(from: (line($0.from.row), $0.from.col), to: (line($0.to.row), $0.to.col)) }
        guard let found = terminal.find(text, backwards: backwards, matchCase: matchCase, now: now) else { return false }
        terminal.reveal(line: found.from.line)
        let place = { (at: (line: Int, col: Int)) in Place(row: UInt64(screen + Int64(at.line)), col: at.col) }
        select(Selection(from: place(found.from), to: place(found.to)))
        look(insist: true)
        return true
    }

    public var selectedText: String {
        guard let selection else { return "" }
        let screen = Int64(terminal.info().screen)
        let line = { (row: UInt64) in Int(Int64(row) - screen) }
        let cols = [selection.from.col, selection.to.col]
        let (left, right) = selection.block ? (cols.min()!, cols.max()!) : (selection.from.col, selection.to.col)
        return terminal.text(from: (line(selection.from.row), left), to: (line(selection.to.row), right), block: selection.block)
    }

    @objc public func copy(_ sender: Any?) {
        let text = selectedText
        guard !text.isEmpty else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    @objc public func paste(_ sender: Any?) {
        guard let text = NSPasteboard.general.string(forType: .string) else { return }
        paste(text: text)
    }

    /// Text as if it was pasted.
    public func paste(text: String) {
        unmarkText()
        type(terminal.paste(text))
    }

    public override func selectAll(_ sender: Any?) {
        let info = terminal.info()
        select(Selection(from: Place(row: info.screen - UInt64(info.history), col: 0), to: Place(row: info.screen + UInt64(info.rows - 1), col: info.cols - 1)))
    }

    public func validateUserInterfaceItem(_ item: NSValidatedUserInterfaceItem) -> Bool {
        switch item.action {
        case #selector(copy(_:)): return selection != nil
        case #selector(paste(_:)): return NSPasteboard.general.canReadObject(forClasses: [NSString.self])
        default: return true
        }
    }

    // MARK: Accessibility

    public override func isAccessibilityElement() -> Bool { true }
    public override func accessibilityRole() -> NSAccessibility.Role? { .textArea }
    public override func accessibilityValue() -> Any? { terminal.text() }
    public override func accessibilitySelectedText() -> String? { selectedText }
}

/// The names that the web has for keys.
enum Keys {
    static func modifiers(_ flags: NSEvent.ModifierFlags) -> Terminal.Modifiers {
        var all: Terminal.Modifiers = []
        if flags.contains(.shift) { all.insert(.shift) }
        if flags.contains(.option) { all.insert(.option) }
        if flags.contains(.control) { all.insert(.control) }
        if flags.contains(.command) { all.insert(.command) }
        if flags.contains(.capsLock) { all.insert(.capsLock) }
        return all
    }

    static func names(_ event: NSEvent) -> (key: String, code: String) {
        if let (key, code) = special[event.keyCode] { return (key, code) }
        let code = codes[event.keyCode] ?? ""
        let flags = event.modifierFlags
        // With Option it is the character that Option makes, as in a browser; Control makes a control character, so not that.
        let typed = flags.contains(.option) && !flags.contains(.control) ? event.characters : event.charactersIgnoringModifiers
        // A dead key, which waits for the next one.
        guard let typed, !typed.isEmpty else { return ("Dead", code) }
        return (typed, code)
    }

    private static let special: [UInt16: (String, String)] = {
        var all: [UInt16: (String, String)] = [76: ("Enter", "NumpadEnter"), 71: ("Clear", "NumLock")]
        let same: [UInt16: String] = [
            36: "Enter", 48: "Tab", 51: "Backspace", 53: "Escape", 114: "Insert", 117: "Delete", 115: "Home", 119: "End", 116: "PageUp",
            121: "PageDown", 123: "ArrowLeft", 124: "ArrowRight", 125: "ArrowDown", 126: "ArrowUp", 122: "F1", 120: "F2", 99: "F3",
            118: "F4", 96: "F5", 97: "F6", 98: "F7", 100: "F8", 101: "F9", 109: "F10", 103: "F11", 111: "F12", 105: "F13", 107: "F14",
            113: "F15", 106: "F16", 64: "F17", 79: "F18", 80: "F19", 90: "F20",
        ]
        for (code, name) in same { all[code] = (name, name) }
        return all
    }()

    private static let codes: [UInt16: String] = {
        var all: [UInt16: String] = [
            24: "Equal", 27: "Minus", 30: "BracketRight", 33: "BracketLeft", 39: "Quote", 41: "Semicolon", 42: "Backslash", 43: "Comma",
            44: "Slash", 47: "Period", 49: "Space", 50: "Backquote", 65: "NumpadDecimal", 67: "NumpadMultiply", 69: "NumpadAdd",
            75: "NumpadDivide", 78: "NumpadSubtract", 81: "NumpadEqual",
        ]
        let letters: [UInt16] = [0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16, 6]
        for (letter, code) in zip("ABCDEFGHIJKLMNOPQRSTUVWXYZ", letters) { all[code] = "Key\(letter)" }
        for (digit, code) in [29, 18, 19, 20, 21, 23, 22, 26, 28, 25].enumerated() { all[UInt16(code)] = "Digit\(digit)" }
        for (digit, code) in [82, 83, 84, 85, 86, 87, 88, 89, 91, 92].enumerated() { all[UInt16(code)] = "Numpad\(digit)" }
        return all
    }()
}
#endif
