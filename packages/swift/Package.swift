// swift-tools-version: 6.2

import PackageDescription

// The engines, as the C ABI's library. On an Apple platform it is a static
// library in an XCFramework, which `.github/scripts/swift.sh engine` builds
// here and a release names by its address and its checksum. On Linux it is
// the shared library cargo builds, beside the module map and the header that
// `swift.sh engine` copies there; a release names a static library there too,
// in an artifact bundle, which SwiftPM takes from 6.2 on.
#if os(Linux)
    let library = Target.systemLibrary(name: "CLunarlight", path: "CLunarlight")
#else
    let library = Target.binaryTarget(name: "CLunarlight", path: "CLunarlight.xcframework")
#endif

/// The module of a component, `Lunarlight<Name>`, in the directory named
/// after it, over the core and the modules of the components it needs. An
/// application links the modules it names, and what of the engine they call.
func component(_ name: String, in directory: String, over needs: [String] = []) -> Target {
    .target(
        name: "Lunarlight\(name)",
        dependencies: ["CLunarlight", "Lunarlight"] + needs.map { .byName(name: "Lunarlight\($0)") },
        path: directory,
        exclude: ["README.md"]
    )
}

let components: [Target] = [
    component("Cassette", in: "cassette", over: ["Redact", "Secret"]),
    component("CloudEvents", in: "cloudevents"),
    component("Doctor", in: "doctor", over: ["Secret"]),
    component("Egress", in: "egress", over: ["Secret"]),
    component("HLS", in: "hls", over: ["Secret"]),
    component("HTTP", in: "http"),
    component("Locale", in: "locale"),
    component("MessageFormat", in: "messageformat"),
    component("OpenID", in: "openid", over: ["Secret"]),
    component("Problem", in: "problem"),
    component("Redact", in: "redact", over: ["Secret"]),
    component("Schedule", in: "schedule"),
    component("Secret", in: "secret"),
    component("Statement", in: "statement"),
    component("Trace", in: "trace", over: ["Redact", "Secret"]),
    component("Webhook", in: "webhook", over: ["OpenID", "Secret"]),
]

/// The tests: the vectors every language answers, and what they do not say.
let tests = Target.testTarget(
    name: "LunarlightTests",
    dependencies: ["CLunarlight", "Lunarlight"] + components.map { .byName(name: $0.name) },
    path: "tests"
)

let package = Package(
    name: "lunarlight",
    platforms: [.iOS(.v16), .macOS(.v13)],
    products: (["Lunarlight"] + components.map(\.name)).map { .library(name: $0, targets: [$0]) },
    targets: [
        library,
        .target(
            name: "Lunarlight",
            dependencies: ["CLunarlight"],
            path: "Lunarlight",
            linkerSettings: [.linkedLibrary("lunarlight_c", .when(platforms: [.linux]))]
        ),
    ] + components + [tests]
)
