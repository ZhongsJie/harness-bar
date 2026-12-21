import SwiftUI

enum Mark {
  static func template(warning: Bool) -> NSImage {
    let image = NSImage(size: NSSize(width: 20, height: 18), flipped: true) { _ in
      NSColor.black.setFill()
      for (x, y, w, h) in [(2.5, 2, 2.5, 14), (8.75, 6, 2.5, 6), (15, 2, 2.5, warning ? 9 : 14)]
        as [(CGFloat, CGFloat, CGFloat, CGFloat)]
      {
        NSBezierPath(
          roundedRect: NSRect(x: x, y: y, width: w, height: h), xRadius: w / 2, yRadius: w / 2
        ).fill()
      }
      if warning { NSBezierPath(ovalIn: NSRect(x: 15, y: 13.5, width: 2.5, height: 2.5)).fill() }
      return true
    }
    image.isTemplate = true
    return image
  }
  static let regular = template(warning: false)
  static let warning = template(warning: true)
}

struct Monogram: View {
  static let violet = Color(red: 0.56, green: 0.24, blue: 0.98)
  static let indigo = Color(red: 0.24, green: 0.36, blue: 0.98)
  static let sky = Color(red: 0.04, green: 0.59, blue: 0.94)
  static let teal = Color(red: 0.00, green: 0.75, blue: 0.70)
  static let colors: [Color] = [violet, indigo, sky, teal]

  var body: some View {
    LinearGradient(
      colors: Self.colors, startPoint: UnitPoint(x: 0, y: 0.24), endPoint: UnitPoint(x: 1, y: 0.76)
    ).frame(width: 492, height: 520).mask {
      HStack(spacing: 108) {
        ForEach(0..<3) { index in
          Capsule().frame(width: 92, height: index == 1 ? 218 : 520)
        }
      }
    }
  }
}
