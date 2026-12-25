import CoreText
import CYeoul
import Foundation
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// Draws rows. A cell is where the grid says it is, whatever the advance of the font that has the character.
final class RowPainter {
    static let placeholder: UInt32 = 0x10eeee
    let cell: CGSize
    private let ascent, scale: CGFloat
    /// Pixels of a light line.
    private let light: UInt32
    private let fonts: [CTFont]
    var theme: Theme
    /// 259 colours of the frame.
    var palette: [UInt32] = []

    private struct Glyph {
        let font: Int
        let glyph: CGGlyph
    }
    /// Fonts for characters that the chosen one doesn't have.
    private var others: [CTFont] = []
    private var glyphs: [UInt32: Glyph] = [:]
    private var colors: [UInt32: CGColor] = [:]
    /// What waits to be drawn by one call.
    private var batch: [CGGlyph] = []
    private var places: [CGPoint] = []
    private var batchFont = 0
    private var batchColor: UInt32 = 0

    init(font base: CTFont, scale: CGFloat, lineHeight: CGFloat, theme: Theme) {
        self.theme = theme
        self.scale = scale
        let size = CTFontGetSize(base)
        light = UInt32(max(1, (size * scale / 14).rounded()))
        fonts = (0..<4).map { style in
            var traits: CTFontSymbolicTraits = []
            if style & 1 != 0 { traits.insert(.traitBold) }
            if style & 2 != 0 { traits.insert(.traitItalic) }
            return traits.isEmpty ? base : CTFontCreateCopyWithSymbolicTraits(base, size, nil, traits, traits) ?? base
        }
        var (letter, glyph, advance) = (UniChar(0x4d), CGGlyph(), CGSize())
        CTFontGetGlyphsForCharacters(base, &letter, &glyph, 1)
        CTFontGetAdvancesForGlyphs(base, .horizontal, &glyph, &advance, 1)
        let natural = CTFontGetAscent(base) + CTFontGetDescent(base) + CTFontGetLeading(base)
        // Whole pixels, so that neighbours touch.
        let whole = { (length: CGFloat) in max(1, (length * scale).rounded()) / scale }
        cell = CGSize(width: whole(advance.width), height: whole(natural * lineHeight))
        ascent = whole((cell.height - natural) / 2 + CTFontGetAscent(base) + CTFontGetLeading(base) / 2)
    }

    func color(_ rgb: UInt32) -> CGColor {
        if let known = colors[rgb] { return known }
        let part = { (shift: UInt32) in CGFloat((rgb >> shift) & 0xff) / 255 }
        let color = CGColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
        // A picture made of colours could have millions.
        if colors.count > 4096 { colors.removeAll() }
        colors[rgb] = color
        return color
    }

    private func resolve(_ value: UInt32, _ otherwise: UInt32) -> UInt32 {
        switch value >> 24 {
        case 0: return otherwise
        case 1: return palette[Int(value & 0xff)]
        default: return value & 0xffffff
        }
    }

    private func mix(_ a: UInt32, _ b: UInt32) -> UInt32 {
        ((a >> 1) & 0x7f7f7f) + ((b >> 1) & 0x7f7f7f)
    }

    private func font(_ at: Int) -> CTFont { at < 4 ? fonts[at] : others[at - 4] }

    private func glyph(_ character: UInt32, _ style: Int) -> Glyph? {
        let key = character | UInt32(style) << 24
        if let known = glyphs[key] { return known }
        guard let scalar = Unicode.Scalar(character) else { return nil }
        let text = String(Character(scalar))
        var units = Array(text.utf16)
        var found = [CGGlyph](repeating: 0, count: units.count)
        var at = style
        if !CTFontGetGlyphsForCharacters(fonts[style], &units, &found, units.count) {
            let other = CTFontCreateForString(fonts[style], text as CFString, CFRange(location: 0, length: units.count))
            guard CTFontGetGlyphsForCharacters(other, &units, &found, units.count) else { return nil }
            if let same = others.firstIndex(where: { CFEqual($0, other) }) {
                at = same + 4
            } else {
                others.append(other)
                at = others.count + 3
            }
        }
        let glyph = Glyph(font: at, glyph: found[0])
        glyphs[key] = glyph
        return glyph
    }

    private func flush(_ context: CGContext) {
        guard !batch.isEmpty else { return }
        context.setFillColor(color(batchColor))
        // A line of text leaves its end here, from which the places would count.
        context.textMatrix = .identity
        CTFontDrawGlyphs(font(batchFont), batch, places, batch.count, context)
        batch.removeAll(keepingCapacity: true)
        places.removeAll(keepingCapacity: true)
    }

    /// Draws a row at `y`, from the top, in a flipped context. `pictures` draws those behind the text, and then those before it.
    func draw(_ row: yeoul_row_t, of terminal: OpaquePointer, y: CGFloat, selected: Range<Int>, block cursor: Int?, in context: CGContext, pictures: (_ behind: Bool) -> Void) {
        let (cells, runs) = (UnsafeBufferPointer(start: row.cells, count: row.cell_count), UnsafeBufferPointer(start: row.runs, count: row.run_count))
        let (foreground, background) = (palette[256], palette[257])
        context.saveGState()
        context.translateBy(x: 0, y: y)
        context.setFillColor(color(background))
        context.fill(CGRect(x: 0, y: 0, width: CGFloat(cells.count) * cell.width, height: cell.height))
        pictures(true)

        func colors(of run: yeoul_run) -> (UInt32, UInt32) {
            var front = run.foreground
            // Bold text in one of the first eight colours has always been bright.
            if run.attributes & YEOUL_BOLD != 0 && front >> 24 == 1 && front & 0xff < 8 { front += 8 }
            var (ink, back) = (resolve(front, foreground), resolve(run.background, background))
            if run.attributes & YEOUL_INVERSE != 0 { swap(&ink, &back) }
            if run.attributes & YEOUL_DIM != 0 { ink = mix(ink, back) }
            return (ink, back)
        }
        func fill(_ from: Int, _ to: Int, _ rgb: UInt32) {
            context.setFillColor(color(rgb))
            context.fill(CGRect(x: CGFloat(from) * cell.width, y: 0, width: CGFloat(to - from) * cell.width, height: cell.height))
        }

        var start = 0
        for run in runs {
            let end = min(Int(run.end), cells.count)
            let (_, back) = colors(of: run)
            if back != background { fill(start, end, back) }
            start = end
        }
        if !selected.isEmpty { fill(selected.lowerBound, min(selected.upperBound, cells.count), theme.selection) }
        var under = 0..<0
        if let cursor, cursor < cells.count {
            under = cursor..<min(cells.count, cursor + (cells[cursor] & YEOUL_WIDE != 0 ? 2 : 1))
            fill(under.lowerBound, under.upperBound, palette[258])
        }

        // Letters go up, unlike the rows.
        context.translateBy(x: 0, y: ascent)
        context.scaleBy(x: 1, y: -1)
        start = 0
        for run in runs {
            let end = min(Int(run.end), cells.count)
            let (ink, _) = colors(of: run)
            let style = (run.attributes & YEOUL_BOLD != 0 ? 1 : 0) | (run.attributes & YEOUL_ITALIC != 0 ? 2 : 0)
            if run.attributes & YEOUL_HIDDEN == 0 {
                for col in start..<end {
                    let value = cells[col]
                    let character = value & YEOUL_CHARACTER
                    // Kitty's: the engine has a part of a picture for such a cell.
                    if character == RowPainter.placeholder && value & YEOUL_CLUSTER == 0 { continue }
                    if value & YEOUL_CONTINUATION != 0 || (character == 0x20 && value & YEOUL_CLUSTER == 0) { continue }
                    let rgb = under.contains(col) ? background : ink
                    let x = CGFloat(col) * cell.width
                    if value & YEOUL_CLUSTER != 0 {
                        flush(context)
                        let at = Int(character)
                        let bytes = UnsafeBufferPointer(start: row.clusters + at + 1, count: Int(row.clusters[at]))
                        let text = String(decoding: bytes, as: UTF8.self)
                        if text.unicodeScalars.first?.value == RowPainter.placeholder { continue }
                        line(text, style, rgb, x, in: context)
                    } else if character >= 0x2500, box(character, of: terminal, rgb, x, in: context) {
                        continue
                    } else if let glyph = glyph(character, style) {
                        if glyph.font != batchFont || rgb != batchColor { flush(context) }
                        (batchFont, batchColor) = (glyph.font, rgb)
                        batch.append(glyph.glyph)
                        places.append(CGPoint(x: x, y: 0))
                    }
                }
            }
            start = end
        }
        flush(context)

        start = 0
        for run in runs {
            let end = min(Int(run.end), cells.count)
            decorate(run, start, end, colors(of: run).0, in: context)
            start = end
        }
        context.restoreGState()
        context.saveGState()
        context.translateBy(x: 0, y: y)
        pictures(false)
        context.restoreGState()
    }

    /// Draws a character that has to meet its neighbours. False if the font has to do it.
    private func box(_ character: UInt32, of terminal: OpaquePointer, _ rgb: UInt32, _ x: CGFloat, in context: CGContext) -> Bool {
        guard character < 0x2900 || (0xe0b0...0xe0b3).contains(character) || (0x1fb00...0x1fb3b).contains(character) else { return false }
        var parts: UnsafePointer<yeoul_box_part>?
        let count = yeoul_box(terminal, character, UInt32((cell.width * scale).rounded()), UInt32((cell.height * scale).rounded()), light, &parts)
        guard let parts else { return false }
        for part in UnsafeBufferPointer(start: parts, count: count) {
            context.setFillColor(part.alpha == 255 ? color(rgb) : color(rgb).copy(alpha: CGFloat(part.alpha) / 255)!)
            let (left, right) = (CGFloat(part.left) / scale, CGFloat(part.right) / scale)
            let (top, bottom) = (CGFloat(part.top) / scale, CGFloat(part.bottom) / scale)
            context.fill(CGRect(x: x + left, y: ascent - bottom, width: right - left, height: bottom - top))
        }
        return true
    }

    private func line(_ text: String, _ style: Int, _ rgb: UInt32, _ x: CGFloat, in context: CGContext) {
        let attributes: [NSAttributedString.Key: Any] = [.font: fonts[style], NSAttributedString.Key(kCTForegroundColorAttributeName as String): color(rgb)]
        context.textPosition = CGPoint(x: x, y: 0)
        CTLineDraw(CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attributes)), context)
    }

    private func decorate(_ run: yeoul_run, _ start: Int, _ end: Int, _ ink: UInt32, in context: CGContext) {
        let all = YEOUL_UNDERLINE | YEOUL_DOUBLE_UNDERLINE | YEOUL_CURLY_UNDERLINE | YEOUL_DOTTED_UNDERLINE | YEOUL_DASHED_UNDERLINE
        guard run.attributes & (all | YEOUL_STRIKETHROUGH | YEOUL_OVERLINE) != 0 else { return }
        let (left, right) = (CGFloat(start) * cell.width, CGFloat(end) * cell.width)
        let thick = max(1, CTFontGetUnderlineThickness(fonts[0]).rounded())
        func stroke(_ y: CGFloat, _ rgb: UInt32, dash: [CGFloat] = []) {
            context.setStrokeColor(color(rgb))
            context.setLineWidth(thick)
            context.setLineDash(phase: 0, lengths: dash)
            context.strokeLineSegments(between: [CGPoint(x: left, y: y), CGPoint(x: right, y: y)])
        }
        if run.attributes & YEOUL_STRIKETHROUGH != 0 { stroke(CTFontGetXHeight(fonts[0]) / 2, ink) }
        if run.attributes & YEOUL_OVERLINE != 0 { stroke(ascent - thick / 2, ink) }
        guard run.attributes & all != 0 else { return }
        let rgb = resolve(run.underline, ink)
        // Inside the row, whatever the font would like.
        let y = max(-2 * thick, ascent - cell.height + thick * 1.5)
        if run.attributes & YEOUL_CURLY_UNDERLINE != 0 {
            context.setStrokeColor(color(rgb))
            context.setLineWidth(thick)
            context.setLineDash(phase: 0, lengths: [])
            context.move(to: CGPoint(x: left, y: y))
            for col in start..<end {
                let x = CGFloat(col) * cell.width
                let quarter = cell.width / 4
                context.addQuadCurve(to: CGPoint(x: x + 2 * quarter, y: y), control: CGPoint(x: x + quarter, y: y + 2 * thick))
                context.addQuadCurve(to: CGPoint(x: x + 4 * quarter, y: y), control: CGPoint(x: x + 3 * quarter, y: y - 2 * thick))
            }
            context.strokePath()
        } else {
            let dash = run.attributes & YEOUL_DOTTED_UNDERLINE != 0 ? thick : run.attributes & YEOUL_DASHED_UNDERLINE != 0 ? thick * 3 : 0
            stroke(y, rgb, dash: dash > 0 ? [dash, dash] : [])
            if run.attributes & YEOUL_DOUBLE_UNDERLINE != 0 { stroke(y + 2 * thick, rgb) }
        }
    }

    /// What an input method is composing, over the cells from `col` on.
    func draft(_ text: String, col: Int, y: CGFloat, in context: CGContext) {
        let width = CGFloat(RowPainter.width(text)) * cell.width
        let x = CGFloat(col) * cell.width
        context.saveGState()
        context.translateBy(x: 0, y: y)
        context.setFillColor(color(palette[257]))
        context.fill(CGRect(x: x, y: 0, width: width, height: cell.height))
        context.setFillColor(color(palette[256]))
        context.fill(CGRect(x: x, y: cell.height - 1, width: width, height: 1))
        context.translateBy(x: 0, y: ascent)
        context.scaleBy(x: 1, y: -1)
        var at = x
        for character in text {
            line(String(character), 0, palette[256], at, in: context)
            at += CGFloat(RowPainter.width(String(character))) * cell.width
        }
        context.restoreGState()
    }

    /// Columns of a text, as the engine counts them.
    static func width(_ text: String) -> Int {
        let terminal = Terminal(cols: 200, rows: 2, scrollback: 0)
        terminal.feed(text)
        var out = yeoul_information()
        yeoul_info(terminal.handle, &out)
        return Int(out.live_cursor_col)
    }
}
