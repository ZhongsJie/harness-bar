import SwiftUI

// The menu template and full-color artwork share a 100-unit drawing grid.
enum Mark {
  static let silhouette = Path { p in
    p.move(to: CGPoint(x: 50, y: 6))
    p.addCurve(
      to: CGPoint(x: 81, y: 30), control1: CGPoint(x: 65, y: 6), control2: CGPoint(x: 74, y: 17))
    p.addLine(to: CGPoint(x: 95, y: 58))
    p.addCurve(
      to: CGPoint(x: 76, y: 88), control1: CGPoint(x: 103, y: 76), control2: CGPoint(x: 96, y: 88))
    p.addQuadCurve(to: CGPoint(x: 24, y: 88), control: CGPoint(x: 50, y: 91))
    p.addCurve(
      to: CGPoint(x: 5, y: 58), control1: CGPoint(x: 4, y: 88), control2: CGPoint(x: -3, y: 76))
    p.addLine(to: CGPoint(x: 19, y: 30))
    p.addCurve(
      to: CGPoint(x: 50, y: 6), control1: CGPoint(x: 26, y: 17), control2: CGPoint(x: 35, y: 6))
    p.closeSubpath()
  }
  static func template(warning: Bool) -> NSImage {
    let image = NSImage(size: NSSize(width: 20, height: 18), flipped: true) { _ in
      guard let g = NSGraphicsContext.current?.cgContext else { return false }
      g.scaleBy(x: 0.185, y: 0.185)
      g.translateBy(x: 4, y: 0)
      g.addPath(silhouette.cgPath)
      g.setFillColor(NSColor.black.cgColor)
      g.fillPath()
      g.setBlendMode(.clear)
      if warning {
        g.fill(CGRect(x: 44, y: 29, width: 12, height: 27))
        g.fillEllipse(in: CGRect(x: 43, y: 63, width: 14, height: 14))
      } else {
        for x in [18, 54] { g.fillEllipse(in: CGRect(x: x, y: 34, width: 28, height: 30)) }
        g.setBlendMode(.normal)
        for x in [27, 63] { g.fillEllipse(in: CGRect(x: x, y: 41, width: 10, height: 17)) }
      }
      return true
    }
    image.isTemplate = true
    return image
  }
  static let regular = template(warning: false)
  static let warning = template(warning: true)
}

struct Mascot: View {
  var blink = false
  var body: some View {
    Canvas { ctx, size in
      ctx.scaleBy(x: size.width / 100, y: size.height / 100)
      let ink = Color(red: 0.105, green: 0.089, blue: 0.095)
      ctx.fill(
        Mark.silhouette,
        with: .radialGradient(
          Gradient(colors: [
            Color(red: 1, green: 0.93, blue: 0.58), Color(red: 1, green: 0.75, blue: 0.16),
            Color(red: 0.91, green: 0.51, blue: 0.02), Color(red: 0.62, green: 0.32, blue: 0.02),
          ]), center: CGPoint(x: 36, y: 17), startRadius: 0, endRadius: 83))
      ctx.stroke(
        Mark.silhouette,
        with: .linearGradient(
          Gradient(colors: [.white.opacity(0.75), .orange.opacity(0.45)]), startPoint: .zero,
          endPoint: CGPoint(x: 0, y: 80)), lineWidth: 1.3)
      for x in [CGFloat(32), 68] {
        let lens = Path(ellipseIn: CGRect(x: x - 15, y: 31, width: 30, height: 33))
        ctx.fill(
          lens,
          with: .linearGradient(
            Gradient(colors: [.white.opacity(0.48), .white.opacity(0.03)]),
            startPoint: CGPoint(x: x - 10, y: 30), endPoint: CGPoint(x: x + 5, y: 51)))
        ctx.stroke(lens, with: .color(ink), lineWidth: 4)
        let eye = CGRect(x: x - 3.4, y: blink ? 48 : 42, width: 6.8, height: blink ? 2 : 13)
        ctx.fill(Path(roundedRect: eye, cornerRadius: 3.4), with: .color(ink))
      }
      ctx.fill(Path(CGRect(x: 47, y: 45, width: 6, height: 4)), with: .color(ink))
      for direction in [-1.0, 1.0] {
        let wing = Path { path in
          path.move(to: CGPoint(x: 50, y: 86))
          path.addLine(to: CGPoint(x: 50 + direction * 17, y: 79))
          path.addQuadCurve(
            to: CGPoint(x: 50 + direction * 17, y: 95),
            control: CGPoint(x: 50 + direction * 20, y: 87))
          path.addLine(to: CGPoint(x: 50, y: 89))
          path.closeSubpath()
        }
        ctx.fill(wing, with: .color(ink))
      }
      ctx.fill(
        Path(ellipseIn: CGRect(x: 45, y: 82, width: 10, height: 10)),
        with: .color(Color(white: 0.22)))
    }
    .aspectRatio(1, contentMode: .fit).accessibilityHidden(true)
  }
}
