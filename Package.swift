// swift-tools-version: 5.9
// The terminal for Swift: see swift/README.md. The engine is Rust; `bash native/tools/xcframework.sh` makes it.
import PackageDescription

let package = Package(
    name: "yeoul",
    platforms: [.macOS(.v14), .iOS(.v17)],
    products: [
        .library(name: "Yeoul", targets: ["Yeoul"]),
    ],
    targets: [
        .binaryTarget(name: "CYeoul", path: "native/out/CYeoul.xcframework"),
        .target(name: "Yeoul", dependencies: ["CYeoul"], path: "swift/Sources/Yeoul"),
        .executableTarget(name: "YeoulExample", dependencies: ["Yeoul"], path: "swift/Example"),
        .testTarget(name: "YeoulTests", dependencies: ["Yeoul"], path: "swift/Tests/YeoulTests"),
    ]
)
