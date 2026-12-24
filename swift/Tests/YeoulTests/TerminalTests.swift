import XCTest
@testable import Yeoul

final class TerminalTests: XCTestCase {
    func testScreenAndAnswers() {
        let terminal = Terminal(cols: 20, rows: 3)
        // A piece that ends in the middle of a character.
        let bytes = Data("\u{1b}[1m여울\u{1b}[0m hi\u{1b}[6n".utf8)
        terminal.feed(bytes.prefix(6))
        terminal.feed(bytes.dropFirst(6))
        XCTAssertEqual(terminal.text(), "여울 hi\n\n")
        XCTAssertEqual(terminal.takeReplies(), Data("\u{1b}[1;8R".utf8))
        XCTAssertEqual(terminal.takeReplies(), Data())
        terminal.feed("\u{1b}]2;제목\u{7}\u{1b}]52;c;aGk=\u{7}\u{7}")
        XCTAssertEqual(terminal.takeTitle(), "제목")
        XCTAssertNil(terminal.takeTitle())
        XCTAssertEqual(terminal.takeCopy(), "hi")
        XCTAssertEqual(terminal.info().bells, 1)
    }

    func testScrollbackAndLinks() {
        let terminal = Terminal(cols: 10, rows: 2, scrollback: 5)
        terminal.feed((1...6).map { "line \($0)" }.joined(separator: "\r\n"))
        XCTAssertEqual(terminal.info().history, 4)
        XCTAssertNil(terminal.wheel(rows: -3, row: 0, col: 0))
        terminal.look()
        XCTAssertEqual(terminal.info().offset, 3)
        XCTAssertEqual(terminal.info().top, 1)
        XCTAssertEqual(terminal.text(from: (-4, 0), to: (-3, 9)), "line 1\nline 2")
        terminal.feed("\r\n\u{1b}]8;;https://example.org\u{1b}\\here\u{1b}]8;;\u{1b}\\")
        XCTAssertEqual(terminal.link(line: 1, col: 1), "https://example.org")
        XCTAssertNil(terminal.link(line: 1, col: 5))
    }

    func testKeysPastesAndMouse() {
        let terminal = Terminal()
        func sent(_ key: String, _ code: String, _ modifiers: Terminal.Modifiers = []) -> String? {
            if case .sends(let data) = terminal.key(key, code: code, modifiers: modifiers) { return String(decoding: data, as: UTF8.self) }
            return nil
        }
        XCTAssertEqual(sent("ArrowUp", "ArrowUp"), "\u{1b}[A")
        XCTAssertEqual(sent("ㅊ", "KeyC", .control), "\u{3}")
        XCTAssertEqual(terminal.key("a", code: "KeyA"), .types)
        XCTAssertEqual(terminal.key("c", code: "KeyC", modifiers: .command), .nothing)
        XCTAssertEqual(terminal.mouse(.down, button: 0, row: 1, col: 2), Data())
        terminal.feed("\u{1b}[?1h\u{1b}[?2004h\u{1b}[?1000h\u{1b}[?1006h\u{1b}[?1004h")
        XCTAssertEqual(sent("ArrowUp", "ArrowUp"), "\u{1b}OA")
        // A paste can't end its own brackets.
        XCTAssertEqual(String(decoding: terminal.paste("a\nb\u{1b}[201~"), as: UTF8.self), "\u{1b}[200~a\rb[201~\u{1b}[201~")
        XCTAssertEqual(terminal.mouse(.down, button: 0, row: 1, col: 2), Data("\u{1b}[<0;3;2M".utf8))
        XCTAssertEqual(terminal.mouse(.move, button: 0, row: 1, col: 2), Data())
        XCTAssertEqual(terminal.wheel(rows: 2, row: 0, col: 0), Data("\u{1b}[<65;1;1M\u{1b}[<65;1;1M".utf8))
        XCTAssertEqual(terminal.focus(true), Data("\u{1b}[I".utf8))
    }
}
