import SwiftUI
import Yeoul

/// A terminal alone, whose program gives back what is typed. RESULT is a file of the Mac, which an app in the simulator can write to.
@main struct KeyboardApp: App {
    var body: some Scene {
        WindowGroup {
            TerminalSurface(font: .monospacedSystemFont(ofSize: 20, weight: .regular)) { view in
                let result = ProcessInfo.processInfo.environment["RESULT"].flatMap { FileHandle(forWritingAtPath: $0) }
                view.write("\u{1b}[32m여울\u{1b}[0m on iOS\r\n")
                view.onData = { [weak view] data in
                    result?.seekToEndOfFile()
                    result?.write(data)
                    let text = String(decoding: data, as: UTF8.self)
                    view?.write(text.replacingOccurrences(of: "\r", with: "\r\n").replacingOccurrences(of: "\u{7f}", with: "\u{8}\u{8}  \u{8}\u{8}"))
                }
                DispatchQueue.main.async { _ = view.becomeFirstResponder() }
            }
            .background(Color(red: 16 / 255, green: 18 / 255, blue: 20 / 255))
        }
    }
}
