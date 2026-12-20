import SwiftUI

@main
struct Installer {
  @MainActor static func main() throws {
    let ink = Color(red: 0.12, green: 0.15, blue: 0.26)
    let view = ZStack {
      Color(white: 0.985)
      RadialGradient(
        colors: [.purple.opacity(0.16), .clear], center: .topLeading, startRadius: 0, endRadius: 380
      )
      RadialGradient(
        colors: [.cyan.opacity(0.19), .clear], center: .bottomTrailing, startRadius: 0,
        endRadius: 390)
      HStack(spacing: 11) {
        Monogram().scaleEffect(0.045).frame(width: 24, height: 26)
        Text("Harness Bar").font(.system(size: 26, weight: .semibold, design: .rounded))
      }.position(x: 330, y: 60)
      ForEach([165, 495], id: \.self) { x in
        RoundedRectangle(cornerRadius: 34, style: .continuous)
          .fill(.white.opacity(0.62))
          .overlay(
            RoundedRectangle(cornerRadius: 34, style: .continuous).stroke(.white, lineWidth: 1.5)
          )
          .frame(width: 184, height: 180)
          .shadow(color: ink.opacity(0.06), radius: 14, y: 6)
          .position(x: CGFloat(x), y: 200)
      }
      Image(systemName: "arrow.right").font(.system(size: 42, weight: .light))
        .foregroundStyle(
          LinearGradient(
            colors: [.indigo, .blue, .cyan], startPoint: .leading, endPoint: .trailing)
        )
        .position(x: 330, y: 184)
      Text("Drag Harness Bar to Applications to install.")
        .font(.system(size: 15, weight: .medium))
        .foregroundStyle(ink.opacity(0.8))
        .position(x: 330, y: 330)
    }.foregroundStyle(ink).frame(width: 660, height: 432).clipped()
    let renderer = ImageRenderer(content: view)
    for scale in [1, 2] {
      renderer.scale = CGFloat(scale)
      guard let image = renderer.cgImage,
        let bytes = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
      else { throw CocoaError(.fileWriteUnknown) }
      let name = scale == 1 ? "install.png" : "install@2x.png"
      try bytes.write(to: URL(fileURLWithPath: CommandLine.arguments[1]).appending(path: name))
    }
  }
}
