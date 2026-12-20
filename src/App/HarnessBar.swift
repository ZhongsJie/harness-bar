import Core
import SwiftUI

@main
struct HarnessBar: App {
  @NSApplicationDelegateAdaptor(StatusMenu.self) private var statusMenu
  @Environment(\.locale) private var locale
  private var strings: Strings { Strings(locale) }
  @StateObject private var store = Dashboard()
  var body: some Scene {
    MenuBarExtra {
      Panel(store: store)
    } label: {
      let warning = store.reports.values.flatMap(\.meters).contains { $0.used >= 90 }
      Image(nsImage: warning ? Mark.warning : Mark.regular).accessibilityLabel(
        warning ? strings("Harness Bar, at least 90% of quota used") : "Harness Bar")
    }.menuBarExtraStyle(.window)
  }
}

@MainActor final class Dashboard: ObservableObject {
  @Published var reports = [Agent: Report]()
  @Published var history = [Agent: History]()
  @Published var preferGeminiCLI = UserDefaults.standard.bool(forKey: "geminiCLI") {
    didSet {
      UserDefaults.standard.set(preferGeminiCLI, forKey: "geminiCLI")
      refresh()
    }
  }
  @Published var refreshing = false
  @Published var checked: Date?
  @Published var interval = UserDefaults.standard.object(forKey: "minutes") as? Int ?? 15 {
    didSet {
      UserDefaults.standard.set(interval, forKey: "minutes")
      schedule()
    }
  }
  private let ledger = Ledger()
  private let additional = LocalLedger()
  @Published var local = LocalUsage()
  var counted: [History] { Array(history.values) + local.histories.values.filter { $0.total > 0 } }
  private var timer: Timer?
  init(start: Bool = true) {
    guard start else { return }
    refresh()
    schedule()
  }
  func schedule() {
    timer?.invalidate()
    guard interval > 0 else { return }
    timer = Timer.scheduledTimer(withTimeInterval: Double(interval) * 60, repeats: true) {
      [weak self] _ in
      Task { @MainActor in self?.refresh() }
    }
    timer?.tolerance = 15
  }
  func refresh() {
    guard !refreshing else { return }
    refreshing = true
    Task {
      let prefer = preferGeminiCLI
      async let counts = ledger.read()
      async let extra = additional.read()
      await withTaskGroup(of: (Agent, Report).self) { group in
        for agent in Agent.allCases {
          group.addTask { (agent, await agent.fetch(preferGeminiCLI: prefer)) }
        }
        for await (agent, result) in group { reports[agent] = result }
      }
      (history, local) = await (counts, extra)
      checked = Date()
      refreshing = false
    }
  }
}

struct Panel: View {
  @Environment(\.locale) private var locale
  private var strings: Strings { Strings(locale) }
  @Environment(\.accessibilityReduceMotion) private var reduced
  @ObservedObject var store: Dashboard
  @State private var selected: Agent?
  @State private var preferences = false
  @State private var breakdown = false
  private var subscriptions: some View {
    VStack(spacing: 0) {
      if preferences {
        Toggle(strings("Prefer Gemini CLI subscription"), isOn: $store.preferGeminiCLI).disabled(
          store.refreshing
        )
        .padding(.top, 12)
        Picker(strings("Auto-refresh"), selection: $store.interval) {
          Text(strings("Manual")).tag(0)
          ForEach([5, 15, 30, 60], id: \.self) { Text(strings("%@ min", String($0))).tag($0) }
        }.padding()
        Button(strings("Quit Harness Bar")) { NSApplication.shared.terminate(nil) }
          .keyboardShortcut("q")
          .buttonStyle(.plain)
          .foregroundStyle(.secondary).padding(.bottom, 12)
        Divider()
      }
      VStack(spacing: 2) {
        ForEach(Agent.allCases) { agent in
          UsageRow(
            agent: agent, report: store.reports[agent], history: store.history[agent],
            expanded: selected == agent
          ) {
            withAnimation(reduced ? nil : .smooth(duration: 0.22)) {
              selected = selected == agent ? nil : agent
            }
          }
        }
      }.padding(.horizontal, 7).padding(.vertical, 4)
    }
  }
  var body: some View {
    VStack(spacing: 0) {
      ZStack {
        VStack(spacing: 3) {
          Text(strings(breakdown ? "All agents" : "Usage")).font(
            .system(size: 15, weight: .semibold))
          if let checked = store.checked {
            Text(strings("Updated %@", checked.formatted(.dateTime.hour().minute().locale(locale))))
              .font(.caption)
              .foregroundStyle(.secondary)
          } else {
            Text(strings("Checking subscriptions…")).font(.caption).foregroundStyle(.secondary)
          }
        }
        HStack {
          if store.refreshing {
            ProgressView().controlSize(.small).frame(width: 34, height: 34).lens(Circle())
              .accessibilityLabel(strings("Refreshing"))
          } else {
            Button(strings("Refresh now"), systemImage: "arrow.clockwise", action: store.refresh)
              .keyboardShortcut(
                "r"
              ).help(strings("Refresh now"))
          }
          Spacer()
          Button(strings("Settings"), systemImage: preferences ? "xmark" : "slider.horizontal.3") {
            withAnimation(reduced ? nil : .smooth(duration: 0.2)) {
              preferences.toggle()
              breakdown = false
              selected = nil
            }
          }.help(strings("Refresh settings"))
        }.labelStyle(.iconOnly).buttonStyle(ToolStyle()).padding(.horizontal, 14)
      }.fixedSize(horizontal: false, vertical: true).padding(.top, 15).padding(.bottom, 10)
      if breakdown {
        Breakdown(store: store)
      } else {
        // MenuBarExtra can keep the previous window height during navigation.
        ViewThatFits(in: .vertical) {
          subscriptions
          ScrollView { subscriptions }
        }
        // MenuBarExtra may request the minimum size. A ScrollView alone permits zero.
        .frame(minHeight: 146, maxHeight: 340, alignment: .top)
      }
      Button {
        withAnimation(reduced ? nil : .smooth(duration: 0.2)) {
          breakdown.toggle()
          preferences = false
          selected = nil
        }
      } label: {
        HStack(spacing: 6) {
          Label(strings("Tokens"), systemImage: "chart.bar.fill").font(
            .system(size: 13, weight: .semibold, design: .rounded))
          Spacer()
          let values = store.counted
          if values.isEmpty {
            Text(store.refreshing ? strings("Reading…") : strings("No local activity"))
              .foregroundStyle(.secondary)
          } else {
            Text(strings("Today")).foregroundStyle(.secondary)
            Amount(count: values.map(\.today).reduce(0, +))
            Text(strings("7 days")).foregroundStyle(.secondary)
            Amount(count: values.map(\.total).reduce(0, +))
          }
          Image(systemName: breakdown ? "chevron.up" : "chevron.down").font(.caption)
            .foregroundStyle(.secondary)
        }.monospacedDigit().lineLimit(1).minimumScaleFactor(0.85).padding(.horizontal, 16).padding(
          .vertical, 13
        ).lens(Capsule()).padding(
          .horizontal, 12
        ).padding(.top, 5)
          .padding(.bottom, 12)
      }.fixedSize(horizontal: false, vertical: true).buttonStyle(.plain).help(
        strings(breakdown ? "Show subscriptions" : "Show tokens by agent"))
    }.frame(width: 402)
      .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
      .overlay(
        RoundedRectangle(cornerRadius: 28, style: .continuous).strokeBorder(
          .white.opacity(0.16), lineWidth: 0.8
        ).allowsHitTesting(false)
      )

  }
}

struct UsageRow: View {
  let agent: Agent
  let report: Report?
  let history: History?
  let expanded: Bool
  let toggle: () -> Void
  @Environment(\.locale) private var locale
  private var strings: Strings { Strings(locale) }
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var hover = false
  var meterDetails: some View {
    VStack(spacing: 9) {
      ForEach(report?.meters ?? []) { meter in
        HStack {
          Text(meter.label == "Weekly" ? strings("Weekly") : meter.label).lineLimit(1)
          Text(meter.used / 100, format: .percent.precision(.fractionLength(0)))
          Text(strings("Resets"))
          Spacer()
          Text(
            meter.reset?.formatted(
              .dateTime.month().day().hour().minute().locale(locale)) ?? strings("Unavailable"))
        }
      }
    }
  }
  var tint: Color {
    agent == .codex
      ? Color(red: 0.38, green: 0.43, blue: 0.96) : Color(red: 0.21, green: 0.56, blue: 0.96)
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Button(action: toggle) {
        HStack(alignment: .center, spacing: 9) {
          ProviderLogo(agent: agent)
          VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 5) {
              Text(agent.rawValue).font(.system(size: 14, weight: .semibold, design: .rounded))
              if let report, !report.plan.isEmpty {
                Text(report.plan).font(.system(size: 11, weight: .medium)).foregroundStyle(
                  .secondary
                ).lineLimit(1).padding(.horizontal, 7).padding(.vertical, 2).background(
                  .primary.opacity(0.055), in: Capsule())
              }
              Spacer(minLength: 0)
              if let reset = report?.meters.compactMap(\.reset).min() {
                TimelineView(.periodic(from: .now, by: 60)) { time in
                  let mins = Int(ceil(reset.timeIntervalSince(time.date) / 60))
                  Text(
                    mins <= 0
                      ? strings("Refresh due")
                      : strings("Resets in %@", (mins >= 60 ? "\(mins/60)h " : "") + "\(mins%60)m")
                  )
                  .font(.caption).foregroundStyle(.secondary)
                }
              }
            }
            if let report {
              if !report.note.isEmpty {
                Text(strings(report.note, agent.command)).font(.caption).foregroundStyle(.secondary)
              }
              HStack(spacing: 16) {
                ForEach(report.meters.prefix(report.geminiCLI ? 1 : 2)) { meter in
                  HStack(spacing: 6) {
                    Text(meter.label == "Weekly" ? strings("Weekly") : meter.label).lineLimit(1)
                      .foregroundStyle(.secondary)
                    QuotaBar(value: meter.used, tint: tint)
                    Text(meter.used / 100, format: .percent.precision(.fractionLength(0)))
                      .monospacedDigit().contentTransition(
                        reduced ? .identity : .numericText(value: meter.used)
                      )
                      .animation(reduced ? nil : .smooth(duration: 0.32), value: meter.used)
                  }.font(.callout).accessibilityElement(children: .combine)
                }
              }
            } else {
              Text(strings("Fetching limits…")).foregroundStyle(.secondary).font(.caption)
            }
          }
          Image(systemName: "chevron.right").rotationEffect(.degrees(expanded ? 90 : 0)).font(
            .caption
          )
          .foregroundStyle(.secondary)
        }.padding(.horizontal, 5).padding(.vertical, 13).contentShape(Rectangle())
      }.buttonStyle(.plain).onHover { hover = $0 }
      if expanded {
        VStack(alignment: .leading, spacing: 9) {
          meterDetails
          Divider()
          if let history {
            WeekChart(history: history, tint: tint)
          } else {
            Text(strings("No local token activity in the last 7 days")).foregroundStyle(.secondary)
          }
          if report?.meters.isEmpty == false {
            HStack {
              Text(
                report?.geminiCLI == true
                  ? "Gemini CLI" : agent == .codex ? "Codex CLI" : "Antigravity CLI")
              Spacer()
              Text(
                strings(
                  "Today · %@ tokens", history?.today.formatted(.number.locale(locale)) ?? "—")
              ).monospacedDigit()
            }.foregroundStyle(.secondary)
          } else {
            Text(
              agent == .codex
                ? strings("Codex CLI · Sign in with codex login.")
                : report?.geminiCLI == true
                  ? strings(
                    "Gemini CLI · Run gemini to sign in again. The overview shows the most used model."
                  )
                  : strings(
                    "Antigravity CLI · Sign in with agy login. Tokens include local Gemini activity from both CLIs."
                  )
            ).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
          }
        }.font(.caption).padding(.horizontal, 14).padding(.bottom, 14).transition(
          reduced ? .identity : .opacity.combined(with: .offset(y: -5)))
      }
    }.background(
      Color.primary.opacity(hover || expanded ? 0.07 : 0), in: RoundedRectangle(cornerRadius: 14)
    ).animation(reduced ? nil : .easeOut(duration: 0.14), value: hover)
  }
}
