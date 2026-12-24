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
        url: "https://github.com/midagedev/yeoul/releases/download/0.2.0/CYeoul.xcframework.zip",
        checksum: "5e03a0df3ac67e51cdbc440d148799c635692ebd5fc633dc0b123eb62a07059b"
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
