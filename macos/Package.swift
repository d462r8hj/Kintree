// swift-tools-version: 6.0
// Native macOS front end (SwiftUI). Built by macos/build.sh after the Rust core has been
// compiled to target/core-mac/libkintree_core.a (universal: Apple Silicon + Intel).
import PackageDescription

let coreLibDir = Context.packageDirectory + "/../target/core-mac"

let package = Package(
    name: "Kintree",
    platforms: [.macOS("15.0")],
    targets: [
        .target(name: "CKintree", path: "Sources/CKintree"),
        .executableTarget(
            name: "Kintree",
            dependencies: ["CKintree"],
            path: "Sources/Kintree",
            swiftSettings: [.swiftLanguageMode(.v5)],
            linkerSettings: [
                .unsafeFlags(["-L", coreLibDir]),
                .linkedLibrary("kintree_core"),
            ]
        ),
    ]
)
