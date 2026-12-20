import Core
import SwiftUI

extension View {
  @ViewBuilder func menuControl<S: InsettableShape>(in shape: S) -> some View {
    if #available(macOS 26.0, *) {
      self.buttonStyle(.plain).foregroundStyle(Color(nsColor: .labelColor)).background {
        Color.clear.glassEffect(.regular, in: shape).allowsHitTesting(false)
      }
    } else {
      self.buttonStyle(.bordered)
    }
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

struct QuotaBar: View {
  let value: Double
  let tint: Color
  @Environment(\.accessibilityReduceMotion) private var reduced
  var body: some View {
    ProgressView(value: value, total: 100)
      .progressViewStyle(.linear)
      .tint(value >= 90 ? .orange : tint)
      .frame(width: 58)
      .animation(reduced ? nil : .smooth(duration: 0.36), value: value)
      .accessibilityHidden(true)
  }
}
