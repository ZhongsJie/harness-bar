import Core
import SwiftUI

struct ToolStyle: ButtonStyle {
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var hovered = false
  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .font(.system(size: 14, weight: .medium))
      .frame(width: 34, height: 34).lens(Circle())
      .foregroundStyle(hovered ? Color.primary : Color.secondary)
      .background(
        .primary.opacity(configuration.isPressed ? 0.13 : hovered ? 0.07 : 0), in: Circle()
      )
      .contentShape(Circle())
      .scaleEffect(configuration.isPressed && !reduced ? 0.89 : 1)
      .animation(reduced ? nil : .snappy(duration: 0.16), value: configuration.isPressed)
      .animation(reduced ? nil : .easeOut(duration: 0.13), value: hovered)
      .onHover { hovered = $0 }
  }
}

struct Amount: View {
  @Environment(\.locale) private var locale
  let count: Int
  @Environment(\.accessibilityReduceMotion) private var reduced
  var body: some View {
    Text(
      count.formatted(
        .number.notation(.compactName).precision(.fractionLength(0...2)).locale(locale))
    ).monospacedDigit()
      .contentTransition(reduced ? .identity : .numericText(value: Double(count)))
      .animation(reduced ? nil : .smooth(duration: 0.32), value: count)
      .help(count.formatted(.number.locale(locale)))
  }
}

struct WeekChart: View {
  @Environment(\.locale) private var locale
  private var strings: Strings { Strings(locale) }
  let history: History
  let tint: Color
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var hovered: Int?
  var body: some View {
    let calendar = Calendar.current
    let today = calendar.startOfDay(for: Date())
    let peak = max(1, history.days.values.max() ?? 1)
    let focus = calendar.date(byAdding: .day, value: hovered ?? 0, to: today) ?? today
    VStack(spacing: 10) {
      HStack {
        Text(
          hovered == nil
            ? strings("Tokens · Last 7 days")
            : focus.formatted(.dateTime.month().day().locale(locale))
        )
        .foregroundStyle(.secondary)
        Spacer()
        let count = hovered == nil ? history.total : history.days[focus, default: 0]
        Text(count.formatted(.number.locale(locale))).fontWeight(.semibold).monospacedDigit()
          .contentTransition(reduced ? .identity : .numericText(value: Double(count)))
      }
      HStack(alignment: .bottom, spacing: 0) {
        ForEach(-6...0, id: \.self) { offset in
          let date = calendar.date(byAdding: .day, value: offset, to: today) ?? today
          let count = history.days[date, default: 0]
          let highlighted = (hovered ?? 0) == offset
          VStack(spacing: 6) {
            ZStack(alignment: .bottom) {
              RoundedRectangle(cornerRadius: 5).fill(.primary.opacity(0.035))
              RoundedRectangle(cornerRadius: 5).fill(
                tint.opacity(highlighted ? 1 : hovered == nil ? 0.52 : 0.24)
              )
              .frame(height: max(2, 48 * CGFloat(count) / CGFloat(peak)))
            }.frame(height: 48)
            Text(
              offset == 0 ? strings("Today short") : date.formatted(.dateTime.day().locale(locale))
            ).foregroundStyle(
              highlighted ? Color.primary : .secondary)
          }.padding(.horizontal, 3).contentShape(Rectangle())
            .onHover { inside in
              if inside { hovered = offset } else if hovered == offset { hovered = nil }
            }.accessibilityElement(children: .ignore).accessibilityLabel(
              strings(
                "%@, %@ tokens", date.formatted(.dateTime.month().day().locale(locale)),
                count.formatted(.number.locale(locale))))
        }
      }
    }.animation(reduced ? nil : .easeOut(duration: 0.14), value: hovered)
  }
}

private struct Backdrop: NSViewRepresentable {
  func makeNSView(context: Context) -> NSVisualEffectView {
    let view = NSVisualEffectView()
    view.blendingMode = .behindWindow
    view.material = .underWindowBackground
    view.state = .active
    return view
  }
  func updateNSView(_ view: NSVisualEffectView, context: Context) {}
}

struct PanelSurface: ViewModifier {
  @Environment(\.colorScheme) private var scheme
  @Environment(\.accessibilityReduceTransparency) private var solid
  @Environment(\.displayScale) private var scale
  func body(content: Content) -> some View {
    let dark = scheme == .dark
    let shape = RoundedRectangle(cornerRadius: 30, style: .continuous)
    let tint = dark ? Color(red: 51 / 255, green: 55 / 255, blue: 57 / 255) : Color(white: 0.965)
    content.background {
      if solid {
        tint
      } else {
        Backdrop().opacity(dark ? 0.32 : 0.72)
        // Compensate for the neutral system blur over a charcoal desktop.
        if dark {
          Color(red: 70 / 255, green: 99 / 255, blue: 108 / 255).opacity(0.12)
        } else {
          tint.opacity(0.36)
        }
        Color.white.opacity(dark ? 0.055 : 0.03)
      }
    }
    .clipShape(shape)
    .overlay {
      shape.strokeBorder(
        LinearGradient(
          colors: dark
            ? [
              .white.opacity(0.21), .white.opacity(0.045), .white.opacity(0.035),
              .white.opacity(0.14),
            ]
            : [.black.opacity(0.08), .black.opacity(0.11)],
          startPoint: .top, endPoint: .bottom),
        lineWidth: 1 / scale
      ).allowsHitTesting(false)
    }
  }
}

extension View {
  func lens<S: InsettableShape>(_ shape: S) -> some View {
    self.background {
      shape.fill(.primary.opacity(0.105))
        .overlay(
          shape.strokeBorder(
            LinearGradient(
              colors: [.white.opacity(0.22), .black.opacity(0.13), .white.opacity(0.16)],
              startPoint: .top, endPoint: .bottom), lineWidth: 0.6))
    }
  }
}

struct QuotaBar: View {
  let value: Double
  let tint: Color
  @Environment(\.accessibilityReduceMotion) private var reduced
  var body: some View {
    Capsule().fill(.primary.opacity(0.09))
      .overlay(alignment: .leading) {
        Capsule().fill(value >= 90 ? Color.orange : tint)
          .frame(width: value == 0 ? 0 : max(3, 58 * value / 100))
          .animation(reduced ? nil : .smooth(duration: 0.36), value: value)
      }.frame(width: 58, height: 6).accessibilityHidden(true)
  }
}
