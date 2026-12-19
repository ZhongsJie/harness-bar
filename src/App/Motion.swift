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
  let count: Int
  @Environment(\.accessibilityReduceMotion) private var reduced
  var body: some View {
    Text(compact(count)).monospacedDigit()
      .contentTransition(reduced ? .identity : .numericText(value: Double(count)))
      .animation(reduced ? nil : .smooth(duration: 0.32), value: count)
      .help(count.formatted())
  }
}

struct WeekChart: View {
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
        Text(hovered == nil ? "近 7 天 Token" : focus.formatted(.dateTime.month().day()))
          .foregroundStyle(.secondary)
        Spacer()
        let count = hovered == nil ? history.total : history.days[focus, default: 0]
        Text(count.formatted()).fontWeight(.semibold).monospacedDigit()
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
            Text(offset == 0 ? "今" : date.formatted(.dateTime.day())).foregroundStyle(
              highlighted ? Color.primary : .secondary)
          }.padding(.horizontal, 3).contentShape(Rectangle())
            .onHover { inside in
              if inside { hovered = offset } else if hovered == offset { hovered = nil }
            }.accessibilityElement(children: .ignore).accessibilityLabel(
              "\(date.formatted(date:.abbreviated,time:.omitted))，\(count) Token")
        }
      }
    }.animation(reduced ? nil : .easeOut(duration: 0.14), value: hovered)
  }
}

extension View {
  func lens<S: InsettableShape>(_ shape: S) -> some View {
    self.background {
      shape.fill(.primary.opacity(0.055))
        .overlay(
          shape.fill(
            LinearGradient(
              colors: [.white.opacity(0.08), .clear], startPoint: .topLeading,
              endPoint: .bottomTrailing))
        )
        .overlay(shape.strokeBorder(.primary.opacity(0.09), lineWidth: 0.6))
        .overlay(
          shape.strokeBorder(
            LinearGradient(
              colors: [.white.opacity(0.25), .clear], startPoint: .topLeading,
              endPoint: .bottomTrailing), lineWidth: 0.8))
    }
  }
}

struct Identity: View {
  let refreshing: Bool
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var blink = false
  @State private var hover = false
  var body: some View {
    VStack(spacing: -2) {
      Mascot(blink: blink).frame(width: 42, height: 42)
        .rotationEffect(.degrees(hover && !reduced ? -8 : 0))
        .scaleEffect(hover && !reduced ? 1.08 : 1)
        .shadow(color: .black.opacity(0.15), radius: 2, y: 2).zIndex(1)
      Text("Harness Bar").font(.system(size: 13, weight: .semibold, design: .rounded)).padding(
        .horizontal, 11
      ).padding(.vertical, 4).lens(Capsule())
    }.onHover { hover = $0 }.animation(
      reduced ? nil : .spring(duration: 0.28, bounce: 0.32), value: hover
    )
    .onChange(of: refreshing) { old, new in
      if old && !new && !reduced {
        blink = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.13) { blink = false }
      }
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
