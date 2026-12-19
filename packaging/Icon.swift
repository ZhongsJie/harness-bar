import SwiftUI

@main
struct Icon {
  @MainActor static func main() throws {
    let view = ZStack {
      RoundedRectangle(cornerRadius: 190, style: .continuous)
        .fill(.white)
        .overlay(
          RoundedRectangle(cornerRadius: 190, style: .continuous)
            .strokeBorder(.black.opacity(0.09), lineWidth: 4)
        )
        .frame(width: 826, height: 826).shadow(color: .black.opacity(0.19), radius: 20, y: 18)
      Monogram().frame(width: 660, height: 660)
        .shadow(color: .indigo.opacity(0.15), radius: 12, y: 10)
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
