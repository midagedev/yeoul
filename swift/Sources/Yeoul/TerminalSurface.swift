import SwiftUI

#if os(macOS)
public typealias PlatformFont = NSFont
#elseif os(iOS)
public typealias PlatformFont = UIFont
#endif

/// The terminal for SwiftUI. `make` gets the view once, to connect it to a program.
public struct TerminalSurface {
    private let font: PlatformFont
    private let theme: Theme
    private let make: (TerminalView) -> Void

    public init(font: PlatformFont = .monospacedSystemFont(ofSize: 13, weight: .regular), theme: Theme = Theme(), make: @escaping (TerminalView) -> Void) {
        self.font = font
        self.theme = theme
        self.make = make
    }

    @MainActor private func made() -> TerminalView {
        let view = TerminalView(font: font, theme: theme)
        make(view)
        return view
    }

    @MainActor private func update(_ view: TerminalView) {
        if view.font != font { view.font = font }
        if view.theme != theme { view.theme = theme }
    }
}

#if os(macOS)
extension TerminalSurface: NSViewRepresentable {
    public func makeNSView(context: Context) -> TerminalView { made() }
    public func updateNSView(_ view: TerminalView, context: Context) { update(view) }
}
#elseif os(iOS)
extension TerminalSurface: UIViewRepresentable {
    public func makeUIView(context: Context) -> TerminalView { made() }
    public func updateUIView(_ view: TerminalView, context: Context) { update(view) }
}
#endif
