#if os(macOS)
import AppKit
import XCTest
@testable import Yeoul

@MainActor
final class ViewTests: XCTestCase {
    private var sent = ""

    private func make(_ width: CGFloat = 400, _ height: CGFloat = 200) -> TerminalView {
        let view = TerminalView(frame: NSRect(x: 0, y: 0, width: width, height: height))
        sent = ""
        view.onData = { self.sent += String(decoding: $0, as: UTF8.self) }
        return view
    }

    private func picture(_ view: TerminalView) -> NSBitmapImageRep {
        view.look(insist: true)
        // Two pixels for a point, whatever the screen of this machine has: that is what a view without a window is made for.
        let (width, height) = (Int(view.bounds.width * 2), Int(view.bounds.height * 2))
        let screen = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
            colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        screen.size = view.bounds.size
        view.cacheDisplay(in: view.bounds, to: screen)
        // The numbers of a screen's own colours are others.
        let picture = screen.converting(to: .sRGB, renderingIntent: .default)!
        if let folder = ProcessInfo.processInfo.environment["YEOUL_SHOTS"] {
            try? picture.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: "\(folder)/\(name.filter(\.isLetter)).png"))
        }
        return picture
    }

    /// How many pixels in a rectangle of cells have about this colour.
    private func count(_ picture: NSBitmapImageRep, _ view: TerminalView, rows: Range<Int>, cols: Range<Int>, _ rgb: UInt32) -> Int {
        let info = view.terminal.info()
        let scale = CGFloat(picture.pixelsWide) / view.bounds.width
        let cell = CGSize(width: view.cellSize.width * scale, height: view.cellSize.height * scale)
        XCTAssertLessThanOrEqual(rows.upperBound, info.rows)
        var found = 0
        for y in Int(CGFloat(rows.lowerBound) * cell.height)..<Int(CGFloat(rows.upperBound) * cell.height) {
            for x in Int(CGFloat(cols.lowerBound) * cell.width)..<Int(CGFloat(cols.upperBound) * cell.width) {
                guard let color = picture.colorAt(x: x, y: y) else { continue }
                let parts = [color.redComponent, color.greenComponent, color.blueComponent]
                if zip(parts, [16, 8, 0]).allSatisfy({ abs($0 * 255 - CGFloat((rgb >> $1) & 0xff)) < 40 }) { found += 1 }
            }
        }
        // As on a screen with four pixels for each point.
        return Int(CGFloat(found) * 4 / (scale * scale))
    }

    func testItFitsAndDraws() {
        let view = make()
        let info = view.terminal.info()
        XCTAssertEqual(info.cols, Int(400 / view.cellSize.width))
        XCTAssertEqual(info.rows, Int(200 / view.cellSize.height))
        view.write("\u{1b}[?25l\u{1b}[48;2;200;0;0m  \u{1b}[0m \u{1b}[38;2;0;220;0m여울 abc █\u{1b}[0m\r\n👨‍👩‍👧 e\u{301} \u{1b}[4:3;58;2;255;160;0mcurly\u{1b}[0m \u{1b}[7mback\u{1b}[0m \u{1b}[1mbold\u{1b}[0m \u{1b}[3mitalic\u{1b}[0m")
        let picture = picture(view)
        XCTAssertGreaterThan(count(picture, view, rows: 0..<1, cols: 0..<2, 0xc80000), 100)
        XCTAssertEqual(count(picture, view, rows: 0..<1, cols: 2..<20, 0xc80000), 0)
        for cols in [3..<5, 5..<7, 8..<9, 12..<13] { XCTAssertGreaterThan(count(picture, view, rows: 0..<1, cols: cols, 0x00dc00), 5, "\(cols)") }
        XCTAssertGreaterThan(count(picture, view, rows: 1..<2, cols: 9..<14, 0xffa000), 5)
        // Letters after a cluster are still in their cells: dark on the light part, and none in the gap behind it.
        XCTAssertGreaterThan(count(picture, view, rows: 1..<2, cols: 15..<19, view.theme.background), 50)
        XCTAssertEqual(count(picture, view, rows: 1..<2, cols: 19..<20, view.theme.foreground), 0)
        XCTAssertGreaterThan(count(picture, view, rows: 1..<2, cols: 9..<14, view.theme.foreground), 50)
    }

    /// For the picture in the README: see docs/scene/README.md.
    func testTheSceneFillsTheView() throws {
        let scene = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../docs/scene/scene.ansi")
        let view = make()
        view.font = .monospacedSystemFont(ofSize: 14, weight: .regular)
        view.setFrameSize(NSSize(width: ceil(view.cellSize.width * 80), height: view.cellSize.height * 24))
        view.write(try Data(contentsOf: scene))
        _ = picture(view)
        XCTAssertEqual(view.terminal.info().cols, 80)
        XCTAssertEqual(view.terminal.info().rows, 24)
    }

    func testBlocksFillTheirCells() {
        let view = make()
        view.write("\u{1b}[?25l\u{1b}[38;2;0;220;0;48;2;200;0;0m▀▀\r\n▀▀")
        let picture = picture(view)
        let (upper, lower) = (count(picture, view, rows: 0..<2, cols: 0..<2, 0x00dc00), count(picture, view, rows: 0..<2, cols: 0..<2, 0xc80000))
        let scale = CGFloat(picture.pixelsWide) / view.bounds.width
        let area = Int(view.cellSize.width * scale * 2) * Int(view.cellSize.height * scale * 2)
        XCTAssertEqual(upper + lower, Int(CGFloat(area) * 4 / (scale * scale)))
        XCTAssertLessThanOrEqual(abs(upper - lower) * 20, area)
    }

    func testAChangeIsDrawnLikeEverything() {
        let view = make()
        view.write("one\r\ntwo\r\nthree")
        _ = picture(view)
        view.write("\u{1b}[2;1Hzwei\u{1b}[5;5H")
        let part = picture(view)
        view.needsDisplay = true
        XCTAssertEqual(part.tiffRepresentation, picture(view).tiffRepresentation)
    }

    func testPictures() {
        let view = make()
        // Two pixels, blue and green, over 2 columns and 2 rows, and a cell of text beside them.
        view.write("\u{1b}[?25l\u{1b}[2;2H\u{1b}_Ga=T,f=24,s=2,v=1,c=2,r=2,C=1;AAD/AP8A\u{1b}\\\u{1b}[2;5H█")
        var drawn = picture(view)
        let cell = Int(view.cellSize.width * 2) * Int(view.cellSize.height * 2)
        for (cols, rgb) in [(1..<3, UInt32(0x0000ff)), (1..<3, 0x00ff00)] { XCTAssertGreaterThan(count(drawn, view, rows: 1..<3, cols: cols, rgb), cell / 2) }
        XCTAssertEqual(count(drawn, view, rows: 0..<1, cols: 0..<10, 0x0000ff) + count(drawn, view, rows: 3..<5, cols: 0..<10, 0x0000ff), 0)
        XCTAssertGreaterThan(count(drawn, view, rows: 1..<2, cols: 4..<5, view.theme.foreground), cell / 2)
        // It is gone again, though no text changed.
        view.write("\u{1b}_Ga=d\u{1b}\\")
        drawn = picture(view)
        XCTAssertEqual(count(drawn, view, rows: 0..<5, cols: 0..<10, 0x0000ff), 0)
        // Behind text, and with characters as places, which nobody should see where the picture is transparent.
        view.write("\u{1b}[H\u{1b}[2J\u{1b}_Ga=T,z=-1,f=24,s=1,v=1,c=2,r=1,C=1;AAD/\u{1b}\\█")
        drawn = picture(view)
        XCTAssertGreaterThan(count(drawn, view, rows: 0..<1, cols: 0..<1, view.theme.foreground), cell * 9 / 10)
        XCTAssertGreaterThan(count(drawn, view, rows: 0..<1, cols: 1..<2, 0x0000ff), cell * 9 / 10)
        view.write("\u{1b}c\u{1b}[?25l\u{1b}_Ga=T,U=1,q=2,i=1,f=32,s=1,v=1,c=2,r=1;AAAAAA==\u{1b}\\\u{1b}[31m\u{10eeee}\u{305}\u{305}\u{10eeee}\u{1b}[m")
        XCTAssertEqual(count(picture(view), view, rows: 0..<1, cols: 0..<4, view.theme.background), 4 * cell)
    }

    func testAPictureFile() {
        let view = make()
        let context = CGContext(data: nil, width: 40, height: 20, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
        // Its upper half is red, its lower half green.
        context.setFillColor(CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1))
        context.fill(CGRect(x: 0, y: 10, width: 40, height: 10))
        context.setFillColor(CGColor(srgbRed: 0, green: 1, blue: 0, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: 40, height: 10))
        let png = NSBitmapImageRep(cgImage: context.makeImage()!).representation(using: .png, properties: [:])!
        view.write("\u{1b}[?25l\u{1b}_Ga=T,f=100,c=4,r=2;\(png.base64EncodedString())\u{1b}\\")
        let drawn = picture(view)
        let cell = Int(view.cellSize.width * 2) * Int(view.cellSize.height * 2)
        XCTAssertGreaterThan(count(drawn, view, rows: 0..<1, cols: 0..<4, 0xff0000), cell * 7 / 2)
        XCTAssertGreaterThan(count(drawn, view, rows: 1..<2, cols: 0..<4, 0x00ff00), cell * 7 / 2)
        // A program that asks is told that pictures work.
        sent = ""
        view.write("\u{1b}_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\u{1b}\\")
        XCTAssertEqual(sent, "\u{1b}_Gi=31;OK\u{1b}\\")
    }

    func testKoreanIsSentOnce() {
        let view = make()
        // As the input methods of a Mac do: a syllable is marked while it grows, and inserted when the next one starts.
        for part in ["ㅎ", "하", "한"] { view.setMarkedText(part, selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0)) }
        XCTAssertEqual(sent, "")
        XCTAssertTrue(view.hasMarkedText())
        let drawn = picture(view)
        XCTAssertGreaterThan(count(drawn, view, rows: 0..<1, cols: 0..<2, view.theme.foreground), 20)
        view.insertText("한", replacementRange: NSRange(location: NSNotFound, length: 0))
        view.setMarkedText("글", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        XCTAssertEqual(sent, "한")
        // A click, a paste or another window in the middle of it loses nothing.
        view.paste(text: "!")
        XCTAssertEqual(sent, "한글!")
        XCTAssertFalse(view.hasMarkedText())
    }

    private func key(_ characters: String, _ code: UInt16, _ flags: NSEvent.ModifierFlags = [], plain: String? = nil) -> NSEvent {
        NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: characters, charactersIgnoringModifiers: plain ?? characters, isARepeat: false, keyCode: code)!
    }

    func testKeysOfAppKit() {
        let view = make()
        view.keyDown(with: key("\r", 36))
        view.keyDown(with: key("\u{f700}", 126))
        view.keyDown(with: key("\u{3}", 8, .control, plain: "c"))
        view.keyDown(with: key("\u{3}", 8, .control, plain: "ㅊ"))
        view.keyDown(with: key("\u{19}", 48, .shift))
        XCTAssertEqual(sent, "\r\u{1b}[A\u{3}\u{3}\u{1b}[Z")
        // Return in the middle of a syllable: the input method inserts it, and gives the key back.
        sent = ""
        view.setMarkedText("글", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        view.pressed = key("\r", 36)
        view.insertText("글", replacementRange: NSRange(location: NSNotFound, length: 0))
        view.doCommand(by: #selector(NSResponder.insertNewline(_:)))
        XCTAssertEqual(sent, "글\r")
        XCTAssertEqual(Keys.names(key("å", 0, .option, plain: "a")).key, "å")
        XCTAssertEqual(Keys.names(key("", 14, .option, plain: "e")).key, "Dead")
    }

    func testSelecting() {
        let view = make()
        view.write("hello world\r\n둘째 줄")
        view.look(insist: true)
        func mouse(_ type: NSEvent.EventType, _ row: Int, _ col: Int, clicks: Int = 1) -> NSEvent {
            // Outside a window the view's own flip is all there is between the two.
            let point = view.convert(NSPoint(x: (CGFloat(col) + 0.5) * view.cellSize.width, y: (CGFloat(row) + 0.5) * view.cellSize.height), to: nil)
            return NSEvent.mouseEvent(with: type, location: point, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, eventNumber: 0, clickCount: clicks, pressure: 1)!
        }
        view.mouseDown(with: mouse(.leftMouseDown, 0, 6))
        view.mouseDragged(with: mouse(.leftMouseDragged, 1, 3))
        XCTAssertEqual(view.selectedText, "world\n둘째")
        view.mouseDown(with: mouse(.leftMouseDown, 0, 8, clicks: 2))
        XCTAssertEqual(view.selectedText, "world")
        view.mouseDown(with: mouse(.leftMouseDown, 1, 0, clicks: 3))
        XCTAssertEqual(view.selectedText, "둘째 줄")
        // The selection stays with its text when more comes.
        view.write(String(repeating: "\r\nmore", count: 30))
        view.look(insist: true)
        XCTAssertEqual(view.selectedText, "둘째 줄")
    }

    func testFinding() {
        let view = make()
        view.write((0..<100).map { "line \($0)" }.joined(separator: "\r\n"))
        view.look(insist: true)
        XCTAssertTrue(view.find("LINE 9"))
        XCTAssertEqual(view.selectedText, "line 9")
        XCTAssertEqual(view.terminal.info().offset, 0)
        // The oldest one that begins so, which is far above.
        for _ in 0..<10 { XCTAssertTrue(view.find("line 9")) }
        XCTAssertGreaterThan(view.terminal.info().offset, 50)
        let drawn = picture(view)
        let rows = (0..<view.terminal.info().rows).filter { count(drawn, view, rows: $0..<($0 + 1), cols: 0..<6, view.theme.selection) > 50 }
        XCTAssertEqual(rows.count, 1)
        XCTAssertTrue(view.find("line 9", backwards: false))
        XCTAssertFalse(view.find("LINE", matchCase: true))
        XCTAssertFalse(view.find("nothing"))
        XCTAssertEqual(view.selectedText, "line 9")
    }

    func testAShell() throws {
        let view = make()
        let done = expectation(description: "it ended")
        let shell = try LocalProcess(["/bin/sh", "-c", "stty size; read line; echo \"got $line\"; tty >/dev/null && echo a tty; printf '\\033[c'; read -rn 1 x; echo answered; exit 3"])
        view.connect(shell)
        shell.onExit = { status in
            XCTAssertEqual(status, 3)
            done.fulfill()
        }
        shell.write(Data("여울\n".utf8))
        wait(for: [done], timeout: 10)
        let info = view.terminal.info()
        let text = view.terminal.text()
        XCTAssertTrue(text.contains("\(info.rows) \(info.cols)"), text)
        for part in ["got 여울", "a tty", "answered"] { XCTAssertTrue(text.contains(part), text) }
        XCTAssertThrowsError(try LocalProcess(["/no/such/program"]))
    }

    /// Prints how long drawing takes, with `YEOUL_BENCH=1`.
    func testSpeed() throws {
        try XCTSkipIf(ProcessInfo.processInfo.environment["YEOUL_BENCH"] == nil, "only on request")
        let view = make(1000, 700)
        let info = view.terminal.info()
        let picture = view.bitmapImageRepForCachingDisplay(in: view.bounds)!
        var (draw, look) = ([Double](), [Double]())
        for step in 0..<200 {
            var frame = "\u{1b}[H"
            for row in 0..<info.rows {
                let text = String("row \(row &* 7919 &+ step &* 104729) 한글과 ascii text 여울 \(step)".prefix(info.cols - 20))
                frame += "\u{1b}[38;5;\(16 + (row + step) % 216)m\(text)\(String(repeating: "·", count: 12))" + (row + 1 < info.rows ? "\r\n" : "")
            }
            var start = CACurrentMediaTime()
            view.terminal.feed(frame)
            view.look(insist: true)
            look.append(CACurrentMediaTime() - start)
            start = CACurrentMediaTime()
            view.cacheDisplay(in: view.bounds, to: picture)
            draw.append(CACurrentMediaTime() - start)
        }
        let middle = { (list: [Double]) in list.sorted()[list.count / 2] * 1000 }
        print(String(format: "%d x %d, every cell changes: feed and look %.2f ms, draw %.2f ms", info.cols, info.rows, middle(look), middle(draw)))
    }
}
#endif
