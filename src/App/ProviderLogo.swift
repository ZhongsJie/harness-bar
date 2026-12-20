import Core
import SwiftUI

struct ProviderLogo: View {
  enum Brand: String, CaseIterable {
    case openai, claude, antigravity, gemini

    static func subscription(_ agent: Agent, report: Report?) -> Brand {
      if agent == .codex { return .openai }
      return report?.geminiCLI == false ? .antigravity : .gemini
    }
  }

  let brand: Brand
  var size: CGFloat = 28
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
  static let artwork = Dictionary(
    uniqueKeysWithValues: Brand.allCases.compactMap { brand in
      load(brand.rawValue).map { (brand, $0) }
    })

  var body: some View {
    let dark = scheme == .dark
    let shape = RoundedRectangle(cornerRadius: size * 0.32, style: .continuous)
    if let icon = Self.artwork[brand] {
      let template = brand == .openai || brand == .claude
      let scale: CGFloat =
        switch brand {
        case .openai: 0.76
        case .claude: 1.08
        case .antigravity: 0.91
        case .gemini: 1
        }
      Image(nsImage: icon)
        .renderingMode(template ? .template : .original)
        .resizable().scaledToFit()
        .foregroundStyle(
          brand == .claude ? Color(red: 0.9, green: 0.46, blue: 0.29) : Color.primary.opacity(0.78)
        )
        .frame(width: size * scale, height: size * scale)
        .frame(width: size, height: size)
        .background(dark ? Color(white: 0.14) : .white, in: shape)
        .clipShape(shape)
        .accessibilityHidden(true)
    }
  }
}
