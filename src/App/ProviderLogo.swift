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

struct TokenIcon: View {
  static let side: CGFloat = 22
  let agent: Agent?
  let report: Report?
  let client: Client?
  @Environment(\.colorScheme) private var scheme

  // macOS app icons include transparent padding and a shadow outside the artwork.
  static func trimmed(_ icon: NSImage) -> CGImage? {
    let n = 128
    var rect = NSRect(x: 0, y: 0, width: n, height: n)
    guard let source = icon.cgImage(forProposedRect: &rect, context: nil, hints: nil),
      let context = CGContext(
        data: nil, width: n, height: n, bitsPerComponent: 8,
        bytesPerRow: n * 4, space: CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
          | CGBitmapInfo.byteOrder32Big.rawValue),
      let pixels = context.data?.assumingMemoryBound(to: UInt8.self)
    else { return nil }
    context.draw(source, in: CGRect(x: 0, y: 0, width: n, height: n))
    var left = n
    var top = n
    var right = -1
    var bottom = -1
    for y in 0..<n {
      for x in 0..<n where pixels[(y * n + x) * 4 + 3] >= 128 {
        left = min(left, x)
        right = max(right, x)
        top = min(top, y)
        bottom = max(bottom, y)
      }
    }
    guard right >= left else { return nil }
    return context.makeImage()?.cropping(
      to: CGRect(x: left, y: top, width: right - left + 1, height: bottom - top + 1))
  }

  private static let icons: [Client: CGImage] = Dictionary(
    uniqueKeysWithValues:
      Client.allCases.compactMap { client -> (Client, CGImage)? in
        guard client != .claude, let name = client.app else { return nil }
        let path = "/Applications/" + name + ".app"
        guard FileManager.default.fileExists(atPath: path),
          let icon = trimmed(NSWorkspace.shared.icon(forFile: path))
        else { return nil }
        return (client, icon)
      })

  var body: some View {
    let side = Self.side
    Group {
      if let agent {
        ProviderLogo(brand: .subscription(agent, report: report), size: side)
      } else if client == .claude || client == .agy {
        ProviderLogo(brand: client == .claude ? .claude : .antigravity, size: side)
      } else if let client, let image = Self.icons[client] {
        Image(decorative: image, scale: 1).resizable().scaledToFill()
      } else {
        Text(String(client?.rawValue.prefix(1) ?? "")).font(.system(size: 12, weight: .semibold))
      }
    }
    .frame(width: side, height: side)
    .background(scheme == .dark ? Color(white: 0.14) : .white)
    .clipShape(RoundedRectangle(cornerRadius: side * 0.32, style: .continuous))
    .accessibilityHidden(true)
  }
}
