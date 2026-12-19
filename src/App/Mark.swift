import SwiftUI

enum Mark {
  static func template(warning: Bool) -> NSImage {
    let image = NSImage(size: NSSize(width: 20, height: 18), flipped: true) { _ in
      NSColor.black.setFill()
      for (x, y, w, h) in [(2, 2, 3.5, 14), (8.25, 6, 3.5, 6), (14.5, 2, 3.5, warning ? 9 : 14)]
        as [(CGFloat, CGFloat, CGFloat, CGFloat)]
      {
        NSBezierPath(
          roundedRect: NSRect(x: x, y: y, width: w, height: h), xRadius: 1.75, yRadius: 1.75
        ).fill()
      }
      if warning { NSBezierPath(ovalIn: NSRect(x: 14.5, y: 12.5, width: 3.5, height: 3.5)).fill() }
      return true
    }
    image.isTemplate = true
    return image
  }
  static let regular = template(warning: false)
  static let warning = template(warning: true)
}

struct Monogram: View {
  var body: some View {
    HStack(spacing: 72) {
      ForEach(0..<3) { index in
        Capsule().fill(
          LinearGradient(colors: [.white, Color(white: 0.76)], startPoint: .top, endPoint: .bottom)
        ).frame(width: 128, height: index == 1 ? 218 : 520)
      }
    }
  }
}
