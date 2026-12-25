#if os(iOS)
import CYeoul
import UIKit

/// A terminal to look at and to type in. As many columns and rows as fit are in it.
///
/// A finger scrolls, a tap brings the keyboard, a long press selects. Give what the program prints to `write`, and what `onData` gives to the
/// program. An app on iOS starts no programs, so that one is elsewhere: behind SSH, or a socket.
@MainActor
public final class TerminalView: UIView, @preconcurrency UITextInput, @preconcurrency UIEditMenuInteractionDelegate {
    public let terminal: Terminal

    /// What the program gets: keys, pastes, mouse reports and answers.
    public var onData: ((Data) -> Void)?
    public var onResize: ((_ cols: Int, _ rows: Int) -> Void)?
    public var onTitleChange: ((String) -> Void)?
    public var onBell: (() -> Void)?
    /// A program wants this on the clipboard. Nothing is done with it unless you do it.
    public var onCopyRequest: ((String) -> Void)?
    /// A tap on a hyperlink of the program. Nothing is done with it unless you do it.
    public var onLink: ((String) -> Void)?

    public var font: UIFont { didSet { remake() } }
    public var lineHeight: CGFloat = 1 { didSet { remake() } }
    public var theme: Theme {
        didSet {
            terminal.setTheme(theme)
            painter.theme = theme
            schedule()
        }
    }
    /// Option of a keyboard with keys is Alt for programs, and types no special characters.
    public var optionIsMeta = false
    /// A row over the keyboard with keys that the one of iOS doesn't have.
    public var showsKeyRow = true { didSet { reloadInputViews() } }

    private var painter: RowPainter
    private let pictures = Pictures()
    private var frameInfo: Terminal.Info

    public init(frame: CGRect = .zero, font: UIFont = .monospacedSystemFont(ofSize: 13, weight: .regular), theme: Theme = Theme(), scrollback: Int = 10_000) {
        terminal = Terminal(scrollback: scrollback)
        terminal.setTheme(theme)
        self.font = font
        self.theme = theme
        painter = RowPainter(font: font as CTFont, scale: 2, lineHeight: 1, theme: theme)
        terminal.look(insist: true)
        frameInfo = terminal.info()
        super.init(frame: frame)
        isOpaque = true
        contentMode = .redraw
        addGestures()
        remake()
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError("made in code") }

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

    private var scale: CGFloat { max(1, traitCollection.displayScale) }

    private func remake() {
        painter = RowPainter(font: font as CTFont, scale: scale, lineHeight: lineHeight, theme: theme)
        yeoul_set_pictures(terminal.handle, Pictures.limit, UInt32((cellSize.width * scale).rounded()), UInt32((cellSize.height * scale).rounded()))
        fit()
        setNeedsDisplay()
        schedule()
    }

    public override func layoutSubviews() {
        super.layoutSubviews()
        fit()
        placeHandles()
    }

    public override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil { remake() } else { fling?.invalidate() }
    }

    private func fit() {
        guard bounds.width > 0, bounds.height > 0 else { return }
        let cols = max(2, Int(bounds.width / painter.cell.width))
        let rows = max(1, Int(bounds.height / painter.cell.height))
        let now = terminal.info()
        guard cols != now.cols || rows != now.rows else { return }
        terminal.resize(cols: cols, rows: rows)
        setNeedsDisplay()
        look(insist: true)
        onResize?(cols, rows)
    }

    // MARK: Drawing

    private var scheduled = false
    /// When a program began to draw a frame that isn't complete yet.
    private var waitsSince: CFTimeInterval?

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
    }

    /// Takes a frame, and has UIKit draw the rows that changed.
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
            setNeedsDisplay()
        }
        var row = yeoul_row_t()
        for at in 0..<info.rows where yeoul_row(terminal.handle, UInt32(at), &row) != 0 && row.changed != 0 { invalidate(at) }
        pictures.look(terminal.handle, rows: info.rows).forEach(invalidate)
        if before.cursor != info.cursor || before.cursorVisible != info.cursorVisible || before.cursorShape != info.cursorShape {
            invalidate(before.cursor.row)
            invalidate(info.cursor.row)
        }
        if before.top != info.top && selection != nil {
            setNeedsDisplay()
            placeHandles()
        }
        terminal.drawn()
    }

    private func invalidate(_ row: Int) {
        guard row >= 0, row < frameInfo.rows else { return }
        setNeedsDisplay(CGRect(x: 0, y: CGFloat(row) * painter.cell.height, width: bounds.width, height: painter.cell.height))
    }

    public override func draw(_ dirty: CGRect) {
        guard let context = UIGraphicsGetCurrentContext(), !painter.palette.isEmpty else { return }
        context.setFillColor(painter.color(painter.palette[257]))
        context.fill(dirty)
        let shape = frameInfo.cursorShape == .standard ? .block : frameInfo.cursorShape
        let height = painter.cell.height
        var row = yeoul_row_t()
        for at in 0..<frameInfo.rows {
            let area = CGRect(x: 0, y: CGFloat(at) * height, width: bounds.width, height: height)
            guard dirty.intersects(area), yeoul_row(terminal.handle, UInt32(at), &row) != 0 else { continue }
            let here = frameInfo.cursorVisible && frameInfo.cursor.row == at && draft.isEmpty
            let selected = selection?.columns(in: frameInfo.top + UInt64(at), of: frameInfo.cols) ?? 0..<0
            context.saveGState()
            context.clip(to: area)
            painter.draw(row, of: terminal.handle, y: area.minY, selected: selected, block: here && isFirstResponder && shape == .block ? frameInfo.cursor.col : nil, in: context) { behind in
                pictures.draw(on: at, behind: behind, cell: painter.cell, in: context)
            }
            if here && !(isFirstResponder && shape == .block) { cursor(shape, area, in: context) }
            if !draft.isEmpty && frameInfo.cursor.row == at { painter.draft(draft, col: frameInfo.cursor.col, y: area.minY, in: context) }
            context.restoreGState()
        }
    }

    private func cursor(_ shape: Terminal.CursorShape, _ area: CGRect, in context: CGContext) {
        var rect = CGRect(x: CGFloat(frameInfo.cursor.col) * painter.cell.width, y: area.minY, width: painter.cell.width, height: area.height)
        let color = painter.color(painter.palette[258])
        guard isFirstResponder else {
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

    public override var canBecomeFirstResponder: Bool { true }

    private func focusChanged(_ focused: Bool) {
        send(terminal.focus(focused))
        invalidate(frameInfo.cursor.row)
    }

    public override func becomeFirstResponder() -> Bool {
        let before = isFirstResponder
        guard super.becomeFirstResponder() else { return false }
        if !before { focusChanged(true) }
        return true
    }

    public override func resignFirstResponder() -> Bool {
        let before = isFirstResponder
        settle()
        guard super.resignFirstResponder() else { return false }
        repeating?.invalidate()
        if before { focusChanged(false) }
        return true
    }

    // MARK: Text
    //
    // What the keyboard has in its field is the only source of it, as for the other views: `sent` is the part that the program has, and what
    // is different is sent, a DEL for each character that is gone.
    //
    // The Korean keyboard of iOS marks nothing. It selects the last syllable, often with the character before it, deletes that and types both
    // anew. So the last syllable is held until the next key, and a field that got shorter isn't believed at once.

    private var field = "" as NSString
    private var marked: NSRange?
    /// What is selected in the field, or where its cursor is.
    private var chosen = NSRange(location: 0, length: 0)
    private var sent = ""
    /// What is on the screen at the cursor, and not with the program yet.
    private(set) var draft = ""
    private var taken: Timer?
    private var take: (() -> Void)?

    private func believe() {
        taken?.invalidate()
        let now = take
        take = nil
        now?()
    }

    private func changed() {
        taken?.invalidate()
        take = nil
        let text = field as String
        if let marked {
            return give(field.replacingCharacters(in: marked, with: ""), field.substring(with: marked))
        }
        let last = text.unicodeScalars.last.map { (0x3131...0x318e).contains($0.value) || (0xac00...0xd7a3).contains($0.value) } ?? false
        let (done, held) = last ? (String(text.dropLast()), String(text.suffix(1))) : (text, "")
        guard done.count < sent.count + (held.isEmpty ? draft.count : 0) else { return give(done, held) }
        take = { [weak self] in self?.give(done, held) }
        let timer = Timer(timeInterval: 0.04, repeats: false) { [weak self] _ in MainActor.assumeIsolated { self?.believe() } }
        RunLoop.main.add(timer, forMode: .common)
        taken = timer
    }

    private func give(_ done: String, _ held: String) {
        let data = TerminalView.difference(sent, done)
        sent = done
        draft = held
        type(Data(data.utf8))
        invalidate(frameInfo.cursor.row)
        // It would grow for ever. After a space there is nothing to compose, and two of them would become a full stop.
        if held.isEmpty && (done.hasSuffix(" ") || done.count > 64) { clearField() }
    }

    /// What has to be sent to turn `from` into `to` at the end of a line.
    static func difference(_ from: String, _ to: String) -> String {
        let same = zip(from, to).prefix { $0 == $1 }.count
        return String(repeating: "\u{7f}", count: from.count - same) + to.dropFirst(same)
    }

    private func clearField() {
        taken?.invalidate()
        take = nil
        let had = field.length > 0
        if had { inputDelegate?.textWillChange(self) }
        (field, marked, chosen, sent, draft) = ("", nil, NSRange(location: 0, length: 0), "", "")
        if had { inputDelegate?.textDidChange(self) }
    }

    /// Sends what is being composed as it is: it was on the screen, so whoever typed it takes it for typed.
    private func settle() {
        believe()
        let text = draft
        clearField()
        type(Data(text.utf8))
        invalidate(frameInfo.cursor.row)
    }

    /// A key of the terminal's own: what is composed goes first.
    private func press(_ key: String, _ code: String, _ modifiers: Terminal.Modifiers = []) {
        settle()
        if case .sends(let data) = terminal.key(key, code: code, modifiers: modifiers, optionIsMeta: optionIsMeta) { type(data) }
    }

    public var hasText: Bool { true }

    public func insertText(_ text: String) {
        if text == "\n" { return press("Enter", "Enter", keyRow.takeModifiers()) }
        if text == "\t" { return press("Tab", "Tab", keyRow.takeModifiers()) }
        let modifiers = keyRow.takeModifiers()
        if !modifiers.isEmpty, let letter = text.last { return press(String(letter), Keys.code(of: letter), modifiers) }
        replace(at: marked ?? chosen, text)
        marked = nil
        changed()
    }

    public func deleteBackward() {
        var range = marked ?? chosen
        if range.length == 0 {
            guard range.location > 0 else {
                believe()
                return press("Backspace", "Backspace")
            }
            range = field.rangeOfComposedCharacterSequence(at: range.location - 1)
        }
        replace(at: range, "")
        marked = nil
        changed()
    }

    private func replace(at range: NSRange, _ text: String) {
        field = field.replacingCharacters(in: range, with: text) as NSString
        chosen = NSRange(location: range.location + text.utf16.count, length: 0)
    }

    public func setMarkedText(_ text: String?, selectedRange: NSRange) {
        let text = text ?? ""
        let at = marked ?? chosen
        replace(at: at, text)
        marked = text.isEmpty ? nil : NSRange(location: at.location, length: text.utf16.count)
        if NSMaxRange(selectedRange) <= text.utf16.count { chosen = NSRange(location: at.location + selectedRange.location, length: selectedRange.length) }
        changed()
    }

    public func unmarkText() {
        guard marked != nil else { return }
        marked = nil
        changed()
    }

    // What UIKit asks about the field.

    private final class Position: UITextPosition {
        let at: Int
        init(_ at: Int) { self.at = at }
    }
    private final class Span: UITextRange {
        let range: NSRange
        init(_ range: NSRange) { self.range = range }
        override var start: UITextPosition { Position(range.location) }
        override var end: UITextPosition { Position(range.location + range.length) }
        override var isEmpty: Bool { range.length == 0 }
    }
    private func index(_ position: UITextPosition) -> Int { min(max((position as? Position)?.at ?? 0, 0), field.length) }
    private func range(_ span: UITextRange) -> NSRange {
        let (from, to) = (index(span.start), index(span.end))
        return NSRange(location: min(from, to), length: abs(to - from))
    }

    public weak var inputDelegate: UITextInputDelegate?
    public lazy var tokenizer: UITextInputTokenizer = UITextInputStringTokenizer(textInput: self)
    public var markedTextStyle: [NSAttributedString.Key: Any]?
    public var markedTextRange: UITextRange? { marked.map(Span.init) }
    public var selectedTextRange: UITextRange? {
        get { Span(chosen) }
        set { chosen = newValue.map(range) ?? NSRange(location: field.length, length: 0) }
    }
    public var beginningOfDocument: UITextPosition { Position(0) }
    public var endOfDocument: UITextPosition { Position(field.length) }
    public func text(in range: UITextRange) -> String? { field.substring(with: self.range(range)) }
    public func replace(_ range: UITextRange, withText text: String) {
        replace(at: self.range(range), text)
        marked = nil
        changed()
    }
    public func textRange(from: UITextPosition, to: UITextPosition) -> UITextRange? {
        let (from, to) = (index(from), index(to))
        return Span(NSRange(location: min(from, to), length: abs(to - from)))
    }
    public func position(from: UITextPosition, offset: Int) -> UITextPosition? {
        let at = ((from as? Position)?.at ?? 0) + offset
        return (0...field.length).contains(at) ? Position(at) : nil
    }
    public func position(from: UITextPosition, in direction: UITextLayoutDirection, offset: Int) -> UITextPosition? {
        position(from: from, offset: direction == .left || direction == .up ? -offset : offset)
    }
    public func compare(_ a: UITextPosition, to b: UITextPosition) -> ComparisonResult {
        let (a, b) = (index(a), index(b))
        return a < b ? .orderedAscending : a > b ? .orderedDescending : .orderedSame
    }
    public func offset(from: UITextPosition, to: UITextPosition) -> Int { index(to) - index(from) }
    public func position(within range: UITextRange, farthestIn direction: UITextLayoutDirection) -> UITextPosition? {
        direction == .left || direction == .up ? range.start : range.end
    }
    public func characterRange(byExtending position: UITextPosition, in direction: UITextLayoutDirection) -> UITextRange? {
        let at = index(position)
        return direction == .left || direction == .up ? Span(NSRange(location: 0, length: at)) : Span(NSRange(location: at, length: field.length - at))
    }
    public func baseWritingDirection(for position: UITextPosition, in direction: UITextStorageDirection) -> NSWritingDirection { .leftToRight }
    public func setBaseWritingDirection(_ direction: NSWritingDirection, for range: UITextRange) {}
    public func firstRect(for range: UITextRange) -> CGRect { caretRect(for: range.start) }
    public func caretRect(for position: UITextPosition) -> CGRect {
        let at = frameInfo.cursor
        return CGRect(x: CGFloat(at.col) * painter.cell.width, y: CGFloat(at.row) * painter.cell.height, width: painter.cell.width, height: painter.cell.height)
    }
    public func selectionRects(for range: UITextRange) -> [UITextSelectionRect] { [] }
    public func closestPosition(to point: CGPoint) -> UITextPosition? { endOfDocument }
    public func closestPosition(to point: CGPoint, within range: UITextRange) -> UITextPosition? { range.end }
    public func characterRange(at point: CGPoint) -> UITextRange? { nil }

    // The settings of the keyboard.
    public var autocorrectionType = UITextAutocorrectionType.no
    public var autocapitalizationType = UITextAutocapitalizationType.none
    public var spellCheckingType = UITextSpellCheckingType.no
    public var smartQuotesType = UITextSmartQuotesType.no
    public var smartDashesType = UITextSmartDashesType.no
    public var smartInsertDeleteType = UITextSmartInsertDeleteType.no
    public var inlinePredictionType = UITextInlinePredictionType.no
    public var keyboardAppearance = UIKeyboardAppearance.dark
    public var keyboardType = UIKeyboardType.default

    private var floatsFrom: CGPoint = .zero
    /// A long press on the space bar moves the cursor.
    public func beginFloatingCursor(at point: CGPoint) {
        settle()
        floatsFrom = point
    }
    public func updateFloatingCursor(at point: CGPoint) {
        let cols = Int((point.x - floatsFrom.x) / painter.cell.width)
        guard cols != 0 else { return }
        floatsFrom.x += CGFloat(cols) * painter.cell.width
        for _ in 0..<min(abs(cols), 200) { press(cols < 0 ? "ArrowLeft" : "ArrowRight", cols < 0 ? "ArrowLeft" : "ArrowRight") }
    }
    public func endFloatingCursor() {}

    private lazy var keyRow = KeyRow { [weak self] key, modifiers in self?.press(key, key.count == 1 ? Keys.code(of: Character(key)) : key, modifiers) } types: { [weak self] in self?.insertText($0) } settle: { [weak self] in self?.settle() }
    public override var inputAccessoryView: UIView? {
        guard showsKeyRow else { return nil }
        keyRow.overrideUserInterfaceStyle = keyboardAppearance == .light ? .light : keyboardAppearance == .dark ? .dark : .unspecified
        return keyRow
    }

    // MARK: A keyboard with keys

    /// UIKit doesn't repeat a key that is held.
    private var repeating: Timer?

    private func encode(_ key: UIKey, _ event: Terminal.KeyEvent) -> Terminal.KeyAnswer {
        let (name, code) = Keys.names(key)
        return terminal.key(name, code: code, modifiers: Keys.modifiers(key.modifierFlags), event: event, optionIsMeta: optionIsMeta)
    }

    public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        var others = presses
        for press in presses {
            guard let key = press.key, marked == nil else { continue }
            repeating?.invalidate()
            // It takes the last vowel of a syllable away, which iOS does.
            if key.keyCode == .keyboardDeleteOrBackspace && !draft.isEmpty && key.modifierFlags.isEmpty { continue }
            guard case .sends(let data) = encode(key, .down) else { continue }
            others.remove(press)
            settle()
            type(data)
            let timer = Timer(fire: Date(timeIntervalSinceNow: 0.4), interval: 0.04, repeats: true) { [weak self] timer in
                MainActor.assumeIsolated {
                    guard let self, self.window != nil, case .sends(let data) = self.encode(key, .again) else { return timer.invalidate() }
                    self.type(data)
                }
            }
            RunLoop.main.add(timer, forMode: .common)
            repeating = timer
        }
        if !others.isEmpty { super.pressesBegan(others, with: event) }
    }

    public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        repeating?.invalidate()
        for press in presses { if let key = press.key, case .sends(let data) = encode(key, .up) { send(data) } }
        super.pressesEnded(presses, with: event)
    }

    public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        repeating?.invalidate()
        super.pressesCancelled(presses, with: event)
    }

    // MARK: Fingers

    private(set) var selection: Selection?
    private var anchor: (from: Place, to: Place)?
    private var wheel: CGFloat = 0
    private var fling: CADisplayLink?
    private var speed: CGFloat = 0
    private lazy var menu = UIEditMenuInteraction(delegate: self)
    private let handles = [Handle(), Handle()]

    private func addGestures() {
        let pan = UIPanGestureRecognizer(target: self, action: #selector(panned))
        pan.allowedScrollTypesMask = .all
        pan.maximumNumberOfTouches = 1
        addGestureRecognizer(pan)
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
        addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(pressed)))
        addInteraction(menu)
        for handle in handles {
            handle.isHidden = true
            handle.addGestureRecognizer(UIPanGestureRecognizer(target: self, action: #selector(pulled)))
            addSubview(handle)
        }
    }

    private func cell(_ point: CGPoint) -> (row: Int, col: Int) {
        let (row, col) = (Int((point.y / painter.cell.height).rounded(.down)), Int((point.x / painter.cell.width).rounded(.down)))
        return (min(max(row, 0), frameInfo.rows - 1), min(max(col, 0), frameInfo.cols - 1))
    }

    private func place(_ point: CGPoint) -> Place {
        let at = cell(point)
        return Place(row: frameInfo.top + UInt64(at.row), col: at.col)
    }

    @objc private func tapped(_ gesture: UITapGestureRecognizer) { tap(at: gesture.location(in: self)) }

    func tap(at point: CGPoint) {
        fling?.invalidate()
        if selection != nil { return select(nil) }
        let at = place(point)
        if let link = terminal.link(line: terminal.line(of: at), col: at.col), let onLink { return onLink(link) }
        settle()
        if !frameInfo.modes.isDisjoint(with: .mouse) {
            let at = cell(point)
            send(terminal.mouse(.down, button: 0, row: at.row, col: at.col))
            send(terminal.mouse(.up, button: 0, row: at.row, col: at.col))
        }
        _ = becomeFirstResponder()
    }

    @objc private func panned(_ gesture: UIPanGestureRecognizer) {
        let point = gesture.location(in: self)
        switch gesture.state {
        case .began: fling?.invalidate()
        case .changed:
            scroll(points: -gesture.translation(in: self).y, at: point)
            gesture.setTranslation(.zero, in: self)
        case .ended:
            // Only for the scrollback: a program would still get the wheel long after the finger.
            speed = -gesture.velocity(in: self).y
            guard abs(speed) > 100, frameInfo.modes.isDisjoint(with: [.mouse, .alternateScreen]) else { return }
            let link = CADisplayLink(target: self, selector: #selector(flung))
            link.add(to: .main, forMode: .common)
            fling = link
        default: break
        }
    }

    @objc private func flung(_ link: CADisplayLink) {
        let time = link.targetTimestamp - link.timestamp
        scroll(points: speed * time, at: .zero)
        speed *= pow(0.998, time * 1000)
        let info = terminal.info()
        if abs(speed) < 20 || info.offset == (speed > 0 ? 0 : info.history) { link.invalidate() }
    }

    /// Down if positive.
    func scroll(points: CGFloat, at point: CGPoint) {
        wheel += points / painter.cell.height
        let rows = Int(wheel)
        guard rows != 0 else { return }
        wheel -= CGFloat(rows)
        let at = cell(point)
        if let data = terminal.wheel(rows: rows, row: at.row, col: at.col) { send(data) }
        schedule()
    }

    /// Down if positive.
    public func scroll(by rows: Int) {
        terminal.scroll(to: max(0, terminal.info().offset - rows))
        schedule()
    }

    @objc private func pressed(_ gesture: UILongPressGestureRecognizer) {
        let point = gesture.location(in: self)
        switch gesture.state {
        case .began:
            UISelectionFeedbackGenerator().selectionChanged()
            select(around: point)
        case .changed: extend(to: point)
        case .ended:
            anchor = nil
            offer()
        default: anchor = nil
        }
    }

    func select(around point: CGPoint) {
        let word = terminal.around(place(point), words: true)
        anchor = word
        select(Selection(from: word.from, to: word.to))
    }

    func extend(to point: CGPoint) {
        guard let anchor else { return }
        // The view follows a finger at its edge.
        if point.y < painter.cell.height / 2 || point.y > bounds.height - painter.cell.height / 2 {
            scroll(by: point.y < bounds.midY ? -1 : 1)
            look(insist: true)
        }
        let at = place(point)
        select(Selection(from: min(anchor.from, at), to: max(anchor.to, at)))
    }

    /// Moves one end of the selection. The two may change places.
    @objc private func pulled(_ gesture: UIPanGestureRecognizer) {
        guard let selection else { return }
        switch gesture.state {
        case .began:
            let other = gesture.view === handles[0] ? selection.to : selection.from
            anchor = (other, other)
        case .changed:
            let point = gesture.location(in: self)
            // The knob hangs below its row.
            extend(to: CGPoint(x: point.x, y: point.y - painter.cell.height))
        default:
            anchor = nil
            offer()
        }
    }

    // MARK: Selecting

    private func select(_ new: Selection?) {
        guard selection != new else { return }
        selection = new
        if new == nil { menu.dismissMenu() }
        placeHandles()
        setNeedsDisplay()
    }

    private func placeHandles() {
        for (handle, end) in zip(handles, [selection?.from, selection?.to]) {
            handle.tintColor = UIColor(cgColor: painter.color(theme.cursor))
            guard let end, end.row >= frameInfo.top, end.row < frameInfo.top + UInt64(frameInfo.rows) else {
                handle.isHidden = true
                continue
            }
            handle.isHidden = false
            let col = handle === handles[0] ? end.col : end.col + 1
            handle.center = CGPoint(x: CGFloat(col) * painter.cell.width, y: CGFloat(end.row - frameInfo.top + 1) * painter.cell.height + 6)
        }
    }

    public var selectedText: String { selection.map(terminal.text(of:)) ?? "" }

    /// Selects the next place of a text and moves the view there: an older one if `backwards`, and on from the other end after the last one.
    /// While more is typed the place stays, if it still is one. False if there is none.
    @discardableResult public func find(_ text: String, backwards: Bool = true, matchCase: Bool = false) -> Bool {
        guard let found = terminal.next(text, backwards: backwards, matchCase: matchCase, after: selection) else { return false }
        look(insist: true)
        select(found)
        return true
    }

    private func offer() {
        guard let selection else { return }
        let row = selection.from.row > frameInfo.top ? CGFloat(selection.from.row - frameInfo.top) : 0
        menu.presentEditMenu(with: UIEditMenuConfiguration(identifier: nil, sourcePoint: CGPoint(x: bounds.midX, y: row * painter.cell.height)))
    }

    public func editMenuInteraction(_ interaction: UIEditMenuInteraction, targetRectFor configuration: UIEditMenuConfiguration) -> CGRect {
        CGRect(x: 0, y: configuration.sourcePoint.y, width: bounds.width, height: painter.cell.height)
    }

    public override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        switch action {
        case #selector(copy(_:)): return selection != nil
        case #selector(paste(_:)): return UIPasteboard.general.hasStrings
        case #selector(selectAll(_:)): return true
        default: return false
        }
    }

    public override func copy(_ sender: Any?) {
        let text = selectedText
        guard !text.isEmpty else { return }
        UIPasteboard.general.string = text
        select(nil)
    }

    public override func paste(_ sender: Any?) {
        if let text = UIPasteboard.general.string { paste(text: text) }
    }

    /// Text as if it was pasted.
    public func paste(text: String) {
        settle()
        type(terminal.paste(text))
    }

    public override func selectAll(_ sender: Any?) {
        select(terminal.everything)
        offer()
    }

    // MARK: Accessibility

    public override var isAccessibilityElement: Bool { get { true } set {} }
    public override var accessibilityLabel: String? { get { "terminal" } set {} }
    public override var accessibilityValue: String? { get { terminal.text() } set {} }
}

/// What an end of the selection is held by: a knob, and room for a finger around it.
private final class Handle: UIView {
    init() {
        super.init(frame: CGRect(x: 0, y: 0, width: 44, height: 44))
        backgroundColor = .clear
    }
    required init?(coder: NSCoder) { nil }
    override func draw(_ rect: CGRect) {
        tintColor.setFill()
        UIBezierPath(ovalIn: bounds.insetBy(dx: 16, dy: 16)).fill()
    }
    override func tintColorDidChange() { setNeedsDisplay() }
}

/// Keys that the keyboard of iOS doesn't have.
private final class KeyRow: UIInputView {
    private var control = false { didSet { controlKey.isSelected = control } }
    private let controlKey = UIButton(configuration: .gray())
    private let press: (String, Terminal.Modifiers) -> Void

    init(press: @escaping (String, Terminal.Modifiers) -> Void, types: @escaping (String) -> Void, settle: @escaping () -> Void) {
        self.press = press
        super.init(frame: CGRect(x: 0, y: 0, width: 320, height: 44), inputViewStyle: .keyboard)
        allowsSelfSizing = true
        backgroundColor = .secondarySystemBackground
        let row = UIStackView()
        row.distribution = .fillEqually
        row.spacing = 5
        row.translatesAutoresizingMaskIntoConstraints = false
        addSubview(row)
        NSLayoutConstraint.activate([
            row.leadingAnchor.constraint(equalTo: safeAreaLayoutGuide.leadingAnchor, constant: 4),
            row.trailingAnchor.constraint(equalTo: safeAreaLayoutGuide.trailingAnchor, constant: -4),
            row.topAnchor.constraint(equalTo: topAnchor, constant: 4), row.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -4),
            row.heightAnchor.constraint(equalToConstant: 36),
        ])
        func add(_ button: UIButton, _ title: String, _ label: String, _ action: @escaping () -> Void) {
            var look = UIButton.Configuration.gray()
            look.contentInsets = .zero
            look.baseForegroundColor = .label
            look.attributedTitle = AttributedString(title, attributes: AttributeContainer([.font: UIFont.systemFont(ofSize: 14)]))
            button.configuration = look
            button.accessibilityLabel = label
            button.addAction(UIAction { _ in action() }, for: .touchUpInside)
            row.addArrangedSubview(button)
        }
        for (title, key) in [("esc", "Escape"), ("tab", "Tab")] { add(UIButton(), title, key) { [weak self] in self?.send(key) } }
        add(controlKey, "ctrl", "Control") { [weak self] in
            // Else the keyboard would compose the next letter with the last one.
            settle()
            self?.control.toggle()
        }
        controlKey.configurationUpdateHandler = { button in
            button.configuration?.baseBackgroundColor = button.isSelected ? .tintColor : nil
            button.configuration?.baseForegroundColor = button.isSelected ? .white : .label
        }
        for (title, key) in [("←", "ArrowLeft"), ("↓", "ArrowDown"), ("↑", "ArrowUp"), ("→", "ArrowRight")] {
            add(UIButton(), title, key) { [weak self] in self?.send(key) }
        }
        for sign in ["|", "~", "/", "-"] { add(UIButton(), sign, sign) { types(sign) } }
    }
    required init?(coder: NSCoder) { nil }

    private func send(_ key: String) { press(key, takeModifiers()) }

    /// Control counts for one key.
    func takeModifiers() -> Terminal.Modifiers {
        defer { control = false }
        return control ? .control : []
    }
}

/// The names that the web has for keys.
enum Keys {
    static func modifiers(_ flags: UIKeyModifierFlags) -> Terminal.Modifiers {
        var all: Terminal.Modifiers = []
        if flags.contains(.shift) { all.insert(.shift) }
        if flags.contains(.alternate) { all.insert(.option) }
        if flags.contains(.control) { all.insert(.control) }
        if flags.contains(.command) { all.insert(.command) }
        if flags.contains(.alphaShift) { all.insert(.capsLock) }
        return all
    }

    static func names(_ key: UIKey) -> (key: String, code: String) {
        let usage = key.keyCode.rawValue
        if let name = special[usage] { return (name.key, name.code) }
        let code = codes[usage] ?? ""
        let flags = key.modifierFlags
        // Control makes a control character, so not that.
        guard !flags.isDisjoint(with: [.control, .command]) else { return (key.characters.isEmpty ? "Dead" : key.characters, code) }
        let plain = key.charactersIgnoringModifiers
        return (flags.contains(.shift) ? plain.uppercased() : plain, code)
    }

    private static let special: [Int: (key: String, code: String)] = {
        var all: [Int: (key: String, code: String)] = [88: ("Enter", "NumpadEnter"), 83: ("NumLock", "NumLock")]
        let same = [
            40: "Enter", 41: "Escape", 42: "Backspace", 43: "Tab", 57: "CapsLock", 73: "Insert", 74: "Home", 75: "PageUp", 76: "Delete", 77: "End",
            78: "PageDown", 79: "ArrowRight", 80: "ArrowLeft", 81: "ArrowDown", 82: "ArrowUp",
        ]
        for (usage, name) in same { all[usage] = (name, name) }
        for at in 0..<12 {
            all[58 + at] = ("F\(at + 1)", "F\(at + 1)")
            all[104 + at] = ("F\(at + 13)", "F\(at + 13)")
        }
        for (at, name) in ["Control", "Shift", "Alt", "Meta"].enumerated() {
            all[224 + at] = (name, "\(name)Left")
            all[228 + at] = (name, "\(name)Right")
        }
        return all
    }()

    private static let codes: [Int: String] = {
        var all = [
            44: "Space", 45: "Minus", 46: "Equal", 47: "BracketLeft", 48: "BracketRight", 49: "Backslash", 51: "Semicolon", 52: "Quote", 53: "Backquote",
            54: "Comma", 55: "Period", 56: "Slash", 84: "NumpadDivide", 85: "NumpadMultiply", 86: "NumpadSubtract", 87: "NumpadAdd", 99: "NumpadDecimal",
        ]
        for (at, letter) in "ABCDEFGHIJKLMNOPQRSTUVWXYZ".enumerated() { all[4 + at] = "Key\(letter)" }
        for (at, digit) in "1234567890".enumerated() {
            all[30 + at] = "Digit\(digit)"
            all[89 + at] = "Numpad\(digit)"
        }
        return all
    }()

    /// Where a letter is on a keyboard, also a Korean one: Ctrl and ㅊ is Ctrl+C.
    static func code(of letter: Character) -> String {
        let jamo = "ㅂㅈㄷㄱㅅㅛㅕㅑㅐㅔㅁㄴㅇㄹㅎㅗㅓㅏㅣㅋㅌㅊㅍㅠㅜㅡ", keys = Array("QWERTYUIOPASDFGHJKLZXCVBNM")
        let plain: [Character: Character] = ["ㅃ": "ㅂ", "ㅉ": "ㅈ", "ㄸ": "ㄷ", "ㄲ": "ㄱ", "ㅆ": "ㅅ", "ㅒ": "ㅐ", "ㅖ": "ㅔ"]
        if let at = jamo.firstIndex(of: plain[letter] ?? letter) { return "Key\(keys[jamo.distance(from: jamo.startIndex, to: at)])" }
        if letter.isASCII && letter.isLetter { return "Key\(letter.uppercased())" }
        if letter.isASCII && letter.isNumber { return "Digit\(letter)" }
        return ["[": "BracketLeft", "]": "BracketRight", "\\": "Backslash", "/": "Slash", " ": "Space", "-": "Minus", "|": "Backslash", "~": "Backquote"][letter] ?? ""
    }
}
#endif
