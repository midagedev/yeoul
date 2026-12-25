// swift-tools-version: 5.9
// The terminal for Swift: see swift/README.md. The engine is Rust. It comes from the release, or from `bash native/tools/xcframework.sh` if
// that was run here.
import Foundation
import PackageDescription

let built = "native/out/CYeoul.xcframework"
let engine: Target =
    FileManager.default.fileExists(atPath: "\(Context.packageDirectory)/\(built)")
    ? .binaryTarget(name: "CYeoul", path: built)
    : .binaryTarget(
        name: "CYeoul",
        url: "https://github.com/midagedev/yeoul/releases/download/0.3.0/CYeoul.xcframework.zip",
        checksum: "1cbb06c7386af8c0c176caf4e2722e367afc9252d1fb8ef3b9ef2ef254feb22b"
    )

let package = Package(
    name: "yeoul",
    platforms: [.macOS(.v14), .iOS(.v17)],
    products: [
        .library(name: "Yeoul", targets: ["Yeoul"]),
    ],
    targets: [
        engine,
        .target(name: "Yeoul", dependencies: ["CYeoul"], path: "swift/Sources/Yeoul"),
        .executableTarget(name: "YeoulExample", dependencies: ["Yeoul"], path: "swift/Example"),
        .testTarget(name: "YeoulTests", dependencies: ["Yeoul"], path: "swift/Tests/YeoulTests"),
    ]
)
