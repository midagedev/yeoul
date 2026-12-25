import XCTest

/// Presses keys on the Korean keyboard of iOS and on the terminal's own row, for run.sh.
final class Keys: XCTestCase {
    func testKeys() {
        let app = XCUIApplication()
        app.launchEnvironment["RESULT"] = ProcessInfo.processInfo.environment["RESULT"]
        app.launch()
        XCTAssert(app.keyboards.keys["ㅎ"].waitForExistence(timeout: 15))
        // iOS explains its keyboard first.
        let explained = app.buttons.matching(NSPredicate(format: "label IN {'Continue', '계속'}")).firstMatch
        if explained.waitForExistence(timeout: 3) { explained.tap() }
        // < is Backspace, . Enter, ^ Control, and { the arrow to the left.
        for key in "ㄱㅏㅂㅅ.ㅎㅏㄴㅏ.ㅎㅏㄴ<.ㄱㅏㄴㅏ<<<ㄷㅏ.ㅎㅏㄴ  ㄱㅡㄹ.ㅇㅏㄴㄴㅕㅇㅎㅏㅅㅔㅇㅛ.ㄱㅏ^ㅊㄴㅏ{ㄷㅏ<<<." {
            switch key {
            case ".": app.keyboards.buttons.matching(NSPredicate(format: "label BEGINSWITH[c] 'Return'")).firstMatch.tap()
            case "<": app.keyboards.keys.matching(NSPredicate(format: "label IN {'삭제', 'delete', 'Delete'}")).firstMatch.tap()
            case " ": app.keyboards.keys.matching(NSPredicate(format: "label IN {' ', 'space', '스페이스'}")).firstMatch.tap()
            case "^": app.buttons["Control"].firstMatch.tap()
            case "{": app.buttons["ArrowLeft"].firstMatch.tap()
            default: app.keyboards.keys[String(key)].firstMatch.tap()
            }
        }
        Thread.sleep(forTimeInterval: 1)
        // A finger: a long press on 안녕하세요 selects it, the menu copies it, and then pastes it.
        let terminal = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'terminal'")).firstMatch
        let word = terminal.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 40, dy: 24 * 6.5))
        for names in [["Copy", "복사하기", "복사"], ["Paste", "붙여넣기"]] {
            word.press(forDuration: 0.8)
            let item = app.menuItems.matching(NSPredicate(format: "label IN %@", names)).firstMatch
            XCTAssert(item.waitForExistence(timeout: 5), names[0])
            if names[0] == "Copy" { picture() }
            item.tap()
        }
        Thread.sleep(forTimeInterval: 1)
    }

    private func picture() {
        guard let file = ProcessInfo.processInfo.environment["PICTURE"], !file.isEmpty else { return }
        try? XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(fileURLWithPath: file))
    }
}
