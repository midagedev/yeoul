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
        url: "https://github.com/midagedev/yeoul/releases/download/0.2.2/CYeoul.xcframework.zip",
        checksum: "241cb1c9e3d6604c385471163c0973bf16f474f309f7dbd03cf3a3f1de031247"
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
