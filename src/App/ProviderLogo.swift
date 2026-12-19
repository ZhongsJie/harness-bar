import Core
import SwiftUI

struct ProviderLogo: View {
  let agent: Agent
  @Environment(\.colorScheme) private var scheme
  private static func load(_ name: String) -> NSImage? {
    let path = "Logos/" + name + ".png"
    if let root = Bundle.main.resourceURL,
      let image = NSImage(contentsOf: root.appending(path: path))
    {
      return image
    }
    #if SWIFT_PACKAGE
      return Bundle.module.resourceURL.flatMap { NSImage(contentsOf: $0.appending(path: path)) }
    #else
      return nil
    #endif
  }
  private static let codexLight = load("codex-light")
  private static let codexDark = load("codex-dark-color")
  private static let gemini = load("gemini")
  static func artwork(_ agent: Agent, dark: Bool) -> NSImage? {
    agent == .gemini ? gemini : dark ? codexDark : codexLight
  }
  var body: some View {
    if let icon = Self.artwork(agent, dark: scheme == .dark) {
      Image(nsImage: icon).renderingMode(.original).resizable().scaledToFit().frame(
        width: 42, height: 42
      ).accessibilityHidden(true)
    }
  }
}
