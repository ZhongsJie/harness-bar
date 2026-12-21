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
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var hovered: Int?
  @State private var appeared = false
  @Namespace private var hoverFocus

  private let chartHeight: CGFloat = 68
  private let barWidth: CGFloat = 16

  private func compact(_ value: Int) -> String {
    value.formatted(
      .number.notation(.compactName).precision(.fractionLength(0...1)).locale(locale))
  }

  private func barColors(ratio: Double, isToday: Bool) -> [Color] {
    if isToday {
      return [Monogram.teal, Monogram.sky, Monogram.indigo]
    }
    if ratio >= 0.72 {
      return [Monogram.violet, Monogram.indigo, Monogram.sky.opacity(0.82)]
    }
    return [Monogram.indigo, Monogram.sky, Monogram.teal.opacity(0.72)]
  }

  private func barGlow(ratio: Double, isToday: Bool) -> Color {
    if isToday { return Monogram.teal.opacity(0.45) }
    if ratio >= 0.72 { return Monogram.violet.opacity(0.45) }
    return Monogram.sky.opacity(0.4)
  }

  var body: some View {
    let calendar = Calendar.current
    let today = history.referenceDay ?? calendar.startOfDay(for: Date())
    let days: [(offset: Int, date: Date, count: Int)] = (-6...0).map { offset in
      let date = calendar.date(byAdding: .day, value: offset, to: today) ?? today
      return (offset, date, history.days[date, default: 0])
    }
    let total = history.total
    let peak = max(1, days.map(\.count).max() ?? 1)
    let peakOffset = total > 0 ? days.max(by: { $0.count < $1.count })?.offset : nil
    let average = total / 7
    let averageHeight =
      total > 0
      ? min(chartHeight - 6, max(6, (chartHeight - 6) * CGFloat(average) / CGFloat(peak))) : 0
    let focusDate = calendar.date(byAdding: .day, value: hovered ?? 0, to: today) ?? today
    let activeCount = hovered == nil ? total : history.days[focusDate, default: 0]
    let activeShare = total > 0 ? Int((Double(activeCount) / Double(total) * 100).rounded()) : 0

    VStack(spacing: 10) {
      HStack(spacing: 6) {
        Text(
          hovered == nil
            ? strings("Tokens · Last 7 days")
            : focusDate.formatted(.dateTime.month().day().locale(locale))
        )
        .foregroundStyle(hovered == nil ? Color.secondary : Color.primary)
        .fontWeight(hovered == nil ? .regular : .medium)

        if hovered != nil {
          Text("\(activeShare)%")
            .font(.system(size: 10, weight: .semibold))
            .monospacedDigit()
            .foregroundStyle(Monogram.indigo)
            .padding(.horizontal, 6)
            .padding(.vertical, 1.5)
            .background(Monogram.indigo.opacity(0.14), in: Capsule())
            .transition(reduced ? .identity : .opacity.combined(with: .scale(scale: 0.92)))
        } else if total > 0 {
          Text(strings("Avg %@", compact(average)))
            .font(.system(size: 10, weight: .medium))
            .monospacedDigit()
            .foregroundStyle(.secondary)
            .padding(.horizontal, 6)
            .padding(.vertical, 1.5)
            .background(
              .primary.opacity(0.06), in: RoundedRectangle(cornerRadius: 5, style: .continuous)
            )
            .transition(reduced ? .identity : .opacity)
        }

        Spacer(minLength: 4)

        Text(activeCount.formatted(.number.locale(locale)))
          .fontWeight(.semibold)
          .monospacedDigit()
          .contentTransition(reduced ? .identity : .numericText(value: Double(activeCount)))
      }

      ZStack(alignment: .bottom) {
        if total > 0 {
          GeometryReader { proxy in
            Path { path in
              let y = max(4, chartHeight - averageHeight)
              path.move(to: CGPoint(x: 0, y: y))
              path.addLine(to: CGPoint(x: proxy.size.width, y: y))
            }
            .stroke(
              Color.primary.opacity(0.18),
              style: StrokeStyle(lineWidth: 1, dash: [3, 3])
            )
          }
          .frame(height: chartHeight)
          .padding(.bottom, 22)
          .allowsHitTesting(false)
        }

        HStack(alignment: .bottom, spacing: 0) {
          ForEach(Array(days.enumerated()), id: \.element.offset) { index, item in
            let ratio = Double(item.count) / Double(peak)
            let isToday = item.offset == 0
            let isHovered = hovered == item.offset
            let isDimmed = hovered != nil && !isHovered
            let isHighlighted = hovered == nil ? isToday : isHovered
            let isPeak = peakOffset == item.offset && item.count > 0
            let barHeight: CGFloat =
              item.count == 0 ? 5 : max(6, (chartHeight - 6) * CGFloat(ratio))
            let shape = UnevenRoundedRectangle(
              topLeadingRadius: 6,
              bottomLeadingRadius: 2,
              bottomTrailingRadius: 2,
              topTrailingRadius: 6,
              style: .continuous
            )

            VStack(spacing: 6) {
              ZStack(alignment: .bottom) {
                Color.clear.frame(height: chartHeight)
                if item.count == 0 {
                  Circle()
                    .fill(Color.primary.opacity(0.2))
                    .frame(width: 5, height: 5)
                    .opacity(isDimmed ? 0.45 : 1)
                } else {
                  VStack(spacing: 3) {
                    if isPeak {
                      Circle()
                        .fill(Monogram.violet)
                        .frame(width: 4, height: 4)
                        .shadow(color: Monogram.violet.opacity(0.75), radius: 3)
                        .opacity(isDimmed ? 0.35 : 1)
                    }
                    shape
                      .fill(
                        LinearGradient(
                          colors: barColors(ratio: ratio, isToday: isToday),
                          startPoint: .top,
                          endPoint: .bottom
                        )
                      )
                      .overlay(
                        shape.strokeBorder(
                          LinearGradient(
                            colors: [.white.opacity(isHovered || isToday ? 0.55 : 0.32), .clear],
                            startPoint: .top,
                            endPoint: .bottom
                          ),
                          lineWidth: 0.75
                        )
                      )
                      .frame(width: barWidth, height: barHeight)
                      .shadow(
                        color: (isHovered || isToday)
                          ? barGlow(ratio: ratio, isToday: isToday) : .clear,
                        radius: isHovered ? 7 : 4,
                        y: isHovered ? 2 : 1
                      )
                      .scaleEffect(
                        x: isHovered ? 1.1 : 1,
                        y: appeared ? (isHovered ? 1.04 : 1) : 0.01,
                        anchor: .bottom
                      )
                      .opacity(isDimmed ? 0.32 : 1)
                      .animation(
                        reduced
                          ? nil
                          : .spring(response: 0.30, dampingFraction: 0.84)
                            .delay(appeared ? Double(index) * 0.022 : 0),
                        value: appeared
                      )
                      .animation(
                        reduced ? nil : .spring(duration: 0.36, bounce: 0.14),
                        value: item.count
                      )
                  }
                }
              }

              VStack(spacing: 2) {
                Text(
                  isToday
                    ? strings("Today short")
                    : item.date.formatted(.dateTime.day().locale(locale))
                )
                .fontWeight(isHighlighted ? .semibold : .regular)
                .foregroundStyle(isHighlighted ? Color.primary : .secondary)

                Circle()
                  .fill(Monogram.indigo)
                  .frame(width: 3.5, height: 3.5)
                  .opacity(isToday ? 0.9 : 0)
              }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 4)
            .background {
              if isHovered {
                RoundedRectangle(cornerRadius: 9, style: .continuous)
                  .fill(Color.primary.opacity(0.06))
                  .overlay(
                    RoundedRectangle(cornerRadius: 9, style: .continuous)
                      .strokeBorder(Color.primary.opacity(0.07), lineWidth: 0.5)
                  )
                  .matchedGeometryEffect(id: "hoverFocus", in: hoverFocus)
              }
            }
            .contentShape(Rectangle())
            .onHover { inside in
              let anim: Animation? = reduced ? nil : .spring(response: 0.24, dampingFraction: 0.82)
              withAnimation(anim) {
                if inside {
                  hovered = item.offset
                } else if hovered == item.offset {
                  hovered = nil
                }
              }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(
              strings(
                "%@, %@ tokens",
                item.date.formatted(.dateTime.month().day().locale(locale)),
                item.count.formatted(.number.locale(locale))
              )
            )
          }
        }
      }
    }
    .onAppear {
      guard !appeared else { return }
      if reduced {
        appeared = true
      } else {
        withAnimation(.spring(response: 0.30, dampingFraction: 0.84)) {
          appeared = true
        }
      }
    }
  }
}

struct QuotaBar: View {
  let value: Double
  @Environment(\.accessibilityReduceMotion) private var reduced
  var body: some View {
    let clamped = min(100, max(0, value)) / 100
    GeometryReader { proxy in
      ZStack(alignment: .leading) {
        Capsule()
          .fill(Color.primary.opacity(0.085))
        Capsule()
          .fill(
            value >= 90
              ? LinearGradient(
                colors: [.orange, Color(red: 0.96, green: 0.36, blue: 0.26)],
                startPoint: .leading,
                endPoint: .trailing
              )
              : LinearGradient(
                colors: [Monogram.violet, Monogram.indigo, Monogram.teal],
                startPoint: .leading,
                endPoint: .trailing
              )
          )
          .frame(width: clamped > 0 ? max(5, proxy.size.width * clamped) : 0)
      }
    }
    .frame(width: 50, height: 5)
    .animation(reduced ? nil : .smooth(duration: 0.36), value: value)
    .accessibilityHidden(true)
  }
}

struct ShimmerBar: View {
  let width: CGFloat
  let height: CGFloat
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var sweep = false

  var body: some View {
    Capsule()
      .fill(Color.primary.opacity(0.085))
      .overlay {
        if !reduced {
          GeometryReader { proxy in
            LinearGradient(
              colors: [.clear, Color.primary.opacity(0.09), .clear],
              startPoint: .leading,
              endPoint: .trailing
            )
            .frame(width: max(24, proxy.size.width * 0.65))
            .offset(x: sweep ? proxy.size.width : -proxy.size.width)
          }
          .clipped()
        }
      }
      .clipShape(Capsule())
      .frame(width: width, height: height)
      .onAppear {
        guard !reduced, !sweep else { return }
        withAnimation(.linear(duration: 1.25).repeatForever(autoreverses: false)) {
          sweep = true
        }
      }
      .onDisappear { sweep = false }
      .accessibilityHidden(true)
  }
}
