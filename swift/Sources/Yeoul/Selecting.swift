import CYeoul

/// A cell by the number of its row, so that it stays when output comes.
struct Place: Comparable {
    var row: UInt64
    var col: Int
    static func < (a: Place, b: Place) -> Bool { (a.row, a.col) < (b.row, b.col) }
}

/// What is selected, both ends included.
struct Selection: Equatable {
    var from, to: Place
    var block = false

    /// The columns of a row that are in it.
    func columns(in row: UInt64, of cols: Int) -> Swift.Range<Int> {
        guard row >= from.row, row <= to.row else { return 0..<0 }
        if block { return min(from.col, to.col)..<max(from.col, to.col) + 1 }
        let start = row == from.row ? from.col : 0
        return start..<max(start, row == to.row ? to.col + 1 : cols)
    }
}

/// What both views do with it.
extension Terminal {
    private func range(_ selection: Selection) -> Range {
        let screen = Int64(info().screen)
        let line = { (row: UInt64) in Int(Int64(row) - screen) }
        return Range(from: (line(selection.from.row), selection.from.col), to: (line(selection.to.row), selection.to.col))
    }

    private func selection(_ range: Range) -> Selection {
        let screen = Int64(info().screen)
        let place = { (at: (line: Int, col: Int)) in Place(row: UInt64(screen + Int64(at.line)), col: at.col) }
        return Selection(from: place(range.from), to: place(range.to))
    }

    func line(of place: Place) -> Int { Int(Int64(place.row) - Int64(info().screen)) }

    /// The cell alone, or the word or the line that it is in.
    func around(_ at: Place, lines: Bool = false, words: Bool = false) -> (from: Place, to: Place) {
        let line = line(of: at)
        guard lines || words, let range = lines ? self.line(line) : word(line: line, col: at.col) else { return (at, at) }
        let all = selection(range)
        return (all.from, all.to)
    }

    func text(of selection: Selection) -> String {
        let range = range(selection)
        let (left, right) = selection.block ? (min(range.from.col, range.to.col), max(range.from.col, range.to.col)) : (range.from.col, range.to.col)
        return text(from: (range.from.line, left), to: (range.to.line, right), block: selection.block)
    }

    /// The next place of a text, which is in view then.
    func next(_ text: String, backwards: Bool, matchCase: Bool, after now: Selection?) -> Selection? {
        guard let found = find(text, backwards: backwards, matchCase: matchCase, now: now.map(range)) else { return nil }
        reveal(line: found.from.line)
        return selection(found)
    }

    var everything: Selection {
        let info = info()
        return Selection(from: Place(row: info.screen - UInt64(info.history), col: 0), to: Place(row: info.screen + UInt64(info.rows - 1), col: info.cols - 1))
    }
}
