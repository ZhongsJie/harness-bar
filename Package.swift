// swift-tools-version: 5.9
import PackageDescription

let package = Package(
  name: "HarnessBar", platforms: [.macOS(.v14)],
  targets: [
    .target(name: "Core", path: "src/Core"),
    .executableTarget(
      name: "HarnessBar", dependencies: ["Core"], path: "src/App", resources: [.copy("Logos")]),
    .testTarget(name: "CoreTests", dependencies: ["Core", "HarnessBar"], path: "tests"),
  ])
