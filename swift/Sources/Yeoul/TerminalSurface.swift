#if os(macOS)
import SwiftUI

/// The terminal for SwiftUI. `make` gets the view once, to connect it to a program.
public struct TerminalSurface: NSViewRepresentable {
    private let font: NSFont
    private let theme: Theme
    private let make: (TerminalView) -> Void

    public init(font: NSFont = .monospacedSystemFont(ofSize: 13, weight: .regular), theme: Theme = Theme(), make: @escaping (TerminalView) -> Void) {
        self.font = font
        self.theme = theme
        self.make = make
    }

    public func makeNSView(context: Context) -> TerminalView {
        let view = TerminalView(font: font, theme: theme)
        make(view)
        return view
    }

    public func updateNSView(_ view: TerminalView, context: Context) {
        if view.font != font { view.font = font }
        if view.theme != theme { view.theme = theme }
    }
}
#endif
