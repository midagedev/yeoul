import XCTest

/// Presses the keys that `run.mjs` asks for on the keyboard of iOS, in Safari. The page tells `run.mjs` what arrived.
final class Keyboard: XCTestCase {
    struct Case: Decodable {
        let name: String
        let address: String
        let keys: [String]
    }
    private let server = URL(string: "http://127.0.0.1:8178/")!

    func testCases() throws {
        let cases = try JSONDecoder().decode([Case].self, from: Data(contentsOf: server.appending(path: "cases")))
        let safari = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari")
        safari.launch()
        for it in cases {
            XCUIDevice.shared.system.open(URL(string: it.address, relativeTo: server)!.absoluteURL)
            XCTAssert(safari.webViews.staticTexts["ready \(it.name)"].waitForExistence(timeout: 20), it.name)
            // The first tap may close a tip of Safari's.
            for _ in 0..<5 where !safari.keyboards.keys["ㅎ"].exists {
                safari.webViews.firstMatch.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.3)).tap()
                _ = safari.keyboards.keys["ㅎ"].waitForExistence(timeout: 2)
            }
            for key in it.keys {
                switch key {
                case "Enter": safari.keyboards.buttons["Return"].firstMatch.exists ? safari.keyboards.buttons["Return"].firstMatch.tap() : safari.keyboards.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Return'")).firstMatch.tap()
                case "Backspace": safari.keyboards.keys.matching(NSPredicate(format: "label IN {'삭제', 'delete', 'Delete'}")).firstMatch.tap()
                case " ": safari.keyboards.keys.matching(NSPredicate(format: "label IN {' ', 'space', '스페이스'}")).firstMatch.tap()
                default: safari.keyboards.keys[key].firstMatch.tap()
                }
            }
            Thread.sleep(forTimeInterval: 0.6)
            var picture = URLRequest(url: server.appending(path: "picture"))
            picture.httpMethod = "POST"
            picture.httpBody = XCUIScreen.main.screenshot().pngRepresentation
            picture.setValue(it.name.addingPercentEncoding(withAllowedCharacters: .alphanumerics), forHTTPHeaderField: "x-name")
            let done = expectation(description: it.name)
            URLSession.shared.dataTask(with: picture) { _, _, _ in done.fulfill() }.resume()
            wait(for: [done], timeout: 10)
        }
    }
}
