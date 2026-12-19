import SwiftUI

@main
struct Icon {
  @MainActor static func main() throws {
    let view = ZStack {
      RoundedRectangle(cornerRadius: 190, style: .continuous)
        .fill(
          LinearGradient(
            colors: [Color(white: 0.27), Color(white: 0.065)], startPoint: .topLeading,
            endPoint: .bottomTrailing)
        )
        .overlay(
          RoundedRectangle(cornerRadius: 190, style: .continuous).stroke(
            .white.opacity(0.22), lineWidth: 5)
        )
        .frame(width: 826, height: 826).shadow(color: .black.opacity(0.24), radius: 20, y: 19)
      Monogram().frame(width: 660, height: 660).shadow(
        color: .black.opacity(0.35), radius: 15, y: 24)
    }.frame(width: 1024, height: 1024)
    let renderer = ImageRenderer(content: view)
    for size in [16, 32, 128, 256, 512] {
      for scale in [1, 2] {
        renderer.scale = Double(size * scale) / 1024
        guard let image = renderer.cgImage,
          let bytes = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
        else { throw CocoaError(.fileWriteUnknown) }
        let name = "icon_\(size)x\(size)" + (scale == 1 ? "" : "@2x") + ".png"
        try bytes.write(to: URL(fileURLWithPath: CommandLine.arguments[1]).appending(path: name))
      }
    }
  }
}
