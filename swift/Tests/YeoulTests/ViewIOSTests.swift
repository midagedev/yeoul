#if os(iOS)
import UIKit
import XCTest
@testable import Yeoul

@MainActor
final class ViewIOSTests: XCTestCase {
    private var sent = ""

    private func make() -> TerminalView {
        let view = TerminalView(frame: CGRect(x: 0, y: 0, width: 390, height: 300))
        view.layoutIfNeeded()
        view.onData = { self.sent += String(decoding: $0, as: UTF8.self) }
        sent = ""
        return view
    }

    private func take() -> String {
        defer { sent = "" }
        return sent
    }

    /// How many pixels in a rectangle of cells have about this colour.
    private func count(_ view: TerminalView, rows: Range<Int>, cols: Range<Int>, _ rgb: UInt32) -> Int {
        view.look(insist: true)
        let cell = view.cellSize
        let area = CGRect(x: CGFloat(cols.lowerBound) * cell.width, y: CGFloat(rows.lowerBound) * cell.height, width: CGFloat(cols.count) * cell.width, height: CGFloat(rows.count) * cell.height)
        let (width, height) = (Int(area.width * 2), Int(area.height * 2))
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        let context = CGContext(data: &bytes, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
        context.translateBy(x: 0, y: CGFloat(height))
        context.scaleBy(x: 2, y: -2)
        context.translateBy(x: -area.minX, y: -area.minY)
        UIGraphicsPushContext(context)
        view.draw(view.bounds)
        UIGraphicsPopContext()
        return stride(from: 0, to: bytes.count, by: 4).filter { at in
            [16, 8, 0].enumerated().allSatisfy { abs(Int(bytes[at + $0]) - Int((rgb >> $1) & 0xff)) < 40 }
        }.count
    }

    func testItFitsAndDraws() {
        let view = make()
        let info = view.terminal.info()
        XCTAssertEqual(info.cols, Int(390 / view.cellSize.width))
        XCTAssertEqual(info.rows, Int(300 / view.cellSize.height))
        view.write("\u{1b}[?25l\u{1b}[48;2;200;0;0m  \u{1b}[0m \u{1b}[38;2;0;220;0m여울 abc █\u{1b}[0m\r\n\u{1b}_Ga=T,f=24,s=1,v=1,c=2,r=2;AAD/\u{1b}\\")
        let cell = Int(view.cellSize.width * 2) * Int(view.cellSize.height * 2)
        XCTAssertGreaterThan(count(view, rows: 0..<1, cols: 0..<2, 0xc80000), cell)
        XCTAssertGreaterThan(count(view, rows: 0..<1, cols: 3..<7, 0x00dc00), 50)
        XCTAssertGreaterThan(count(view, rows: 0..<1, cols: 12..<13, 0x00dc00), cell / 2)
        XCTAssertGreaterThan(count(view, rows: 1..<3, cols: 0..<2, 0x0000ff), 3 * cell)
        XCTAssertEqual(count(view, rows: 3..<5, cols: 0..<5, 0x0000ff), 0)
    }

    /// The calls are those that the keyboard of iOS 26.2 and 18.6 makes, recorded with swift/Tools/ios, where the keys are pressed.
    func testKoreanIsSentOnce() {
        let view = make()
        func again(_ text: String, taking: Int = 1) {
            view.selectedTextRange = view.textRange(from: view.position(from: view.endOfDocument, offset: -taking)!, to: view.endOfDocument)
            view.deleteBackward()
            for letter in text { view.insertText(String(letter)) }
        }
        view.insertText("ㅎ")
        again("하")
        again("한")
        XCTAssertEqual(take(), "")
        XCTAssertEqual(view.draft, "한")
        XCTAssertGreaterThan(count(view, rows: 0..<1, cols: 0..<2, view.theme.foreground), 20)
        view.selectedTextRange = view.textRange(from: view.beginningOfDocument, to: view.endOfDocument)
        view.deleteBackward()
        view.insertText("하나")
        XCTAssertEqual([take(), view.draft], ["하", "나"])
        // Backspace, with the syllable before taken along: nothing of that is sent.
        again("하난", taking: 2)
        again("하나", taking: 2)
        XCTAssertEqual([take(), view.draft], ["", "나"])
        view.insertText("\n")
        XCTAssertEqual([take(), view.draft], ["나\r", ""])
        // Something else in the middle of a syllable loses nothing.
        view.insertText("가")
        view.paste(text: "!")
        XCTAssertEqual(take(), "가!")
        view.insertText("한")
        view.insertText(" ")
        view.insertText("글")
        view.tap(at: CGPoint(x: 5, y: 5))
        XCTAssertEqual(take(), "한 글")
        // Past what the field has: that was typed before.
        view.deleteBackward()
        XCTAssertEqual(take(), "\u{7f}")
        // A deletion is believed when nothing comes in its place.
        view.insertText("ab")
        view.deleteBackward()
        XCTAssertEqual(take(), "ab")
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.1))
        XCTAssertEqual(take(), "\u{7f}")
    }

    func testMarkedText() {
        let view = make()
        view.setMarkedText("に", selectedRange: NSRange(location: 1, length: 0))
        view.setMarkedText("日本", selectedRange: NSRange(location: 2, length: 0))
        XCTAssertEqual([take(), view.draft], ["", "日本"])
        XCTAssertEqual(view.text(in: view.markedTextRange!), "日本")
        view.insertText("日本")
        XCTAssertEqual([take(), view.draft], ["日本", ""])
        view.setMarkedText("ご", selectedRange: NSRange(location: 1, length: 0))
        view.unmarkText()
        XCTAssertEqual(take(), "ご")
    }

    func testCodesOfLetters() {
        XCTAssertEqual(["ㅊ", "c", "C", "ㅃ", "ㅡ", "[", "3"].map { Keys.code(of: $0) }, ["KeyC", "KeyC", "KeyC", "KeyQ", "KeyM", "BracketLeft", "Digit3"])
    }

    func testSelectingScrollingAndFinding() {
        let view = make()
        view.write((0..<100).map { "line \($0) 한글/여울.txt" }.joined(separator: "\r\n"))
        view.look(insist: true)
        let point = { (row: Int, col: Int) in CGPoint(x: (CGFloat(col) + 0.5) * view.cellSize.width, y: (CGFloat(row) + 0.5) * view.cellSize.height) }
        view.select(around: point(3, 10))
        XCTAssertEqual(view.selectedText, "한글/여울.txt")
        view.extend(to: point(3, 1))
        XCTAssertTrue(view.selectedText.hasPrefix("ine "))
        XCTAssertGreaterThan(count(view, rows: 3..<4, cols: 1..<8, view.theme.selection), 100)
        view.tap(at: point(0, 0))
        XCTAssertEqual(view.selectedText, "")
        view.scroll(points: -200, at: .zero)
        XCTAssertGreaterThan(view.terminal.info().offset, 5)
        XCTAssertTrue(view.find("LINE 7 "))
        XCTAssertEqual(view.selectedText, "line 7")
        XCTAssertFalse(view.find("nothing"))
        XCTAssertEqual(take(), "")
    }
}
#endif
