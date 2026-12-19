// swift-tools-version: 5.9
import PackageDescription

let package = Package(
  name: "HarnessBar", defaultLocalization: "en", platforms: [.macOS(.v14)],
  targets: [
    .target(name: "Core", path: "src/Core"),
    .executableTarget(
      name: "HarnessBar", dependencies: ["Core"], path: "src/App",
      resources: [.copy("Logos"), .process("en.lproj"), .process("zh-Hans.lproj")]),
    .testTarget(name: "CoreTests", dependencies: ["Core", "HarnessBar"], path: "tests"),
  ])
