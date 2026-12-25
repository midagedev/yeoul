import XCTest

/// Presses keys on the Korean keyboard of iOS, for run.sh.
final class Keys: XCTestCase {
    func testKeys() {
        let app = XCUIApplication(bundleIdentifier: "dev.yeoul.yeoulExample")
        app.launch()
        XCTAssert(app.keyboards.keys["ㅎ"].waitForExistence(timeout: 15))
        // < is Backspace, and . Enter.
        for key in "ㄱㅏㅂㅅ.ㅎㅏㄴㅏ.ㅎㅏㄴ<.ㄱㅏㄴㅏ<<<ㄷㅏ.ㅎㅏㄴ ㄱㅡㄹ.ㅇㅏㄴㄴㅕㅇㅎㅏㅅㅔㅇㅛ." {
            switch key {
            case ".": app.keyboards.buttons.matching(NSPredicate(format: "label BEGINSWITH[c] 'Return'")).firstMatch.tap()
            case "<": app.keyboards.keys.matching(NSPredicate(format: "label IN {'삭제', 'delete', 'Delete'}")).firstMatch.tap()
            case " ": app.keyboards.keys.matching(NSPredicate(format: "label IN {' ', 'space', '스페이스'}")).firstMatch.tap()
            default: app.keyboards.keys[String(key)].firstMatch.tap()
            }
        }
        Thread.sleep(forTimeInterval: 1)
    }
}
