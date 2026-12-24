#if os(macOS)
import AppKit
import SwiftUI
import Yeoul

/// A window with a shell: `swift run YeoulExample`.
struct ExampleApp: App {
    @NSApplicationDelegateAdaptor(Delegate.self) var delegate

    var body: some Scene {
        WindowGroup("yeoul") {
            TerminalSurface { view in
                do {
                    let shell = try LocalProcess()
                    view.connect(shell)
                    view.onTitleChange = { [weak view] in view?.window?.title = $0 }
                    view.onLink = { if let url = URL(string: $0), ["http", "https"].contains(url.scheme) { NSWorkspace.shared.open(url) } }
                    shell.onExit = { [weak view] _ in view?.window?.close() }
                    DispatchQueue.main.async { view.window?.makeFirstResponder(view) }
                } catch {
                    view.write("\(error)\r\n")
                }
            }
            .frame(minWidth: 400, minHeight: 240)
        }
    }
}

final class Delegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        // Without a bundle it would be a program without windows.
        NSApp.setActivationPolicy(.regular)
        NSApp.activate()
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
}

ExampleApp.main()
#endif
