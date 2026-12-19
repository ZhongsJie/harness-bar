import Core
import SwiftUI

@main
struct HarnessBar: App {
  @StateObject private var store = Dashboard()
  var body: some Scene {
    MenuBarExtra {
      Panel(store: store)
    } label: {
      let warning = store.reports.values.flatMap(\.meters).contains { $0.used >= 90 }
      Image(nsImage: warning ? Mark.warning : Mark.regular).accessibilityLabel(
        warning ? "Harness Bar，额度已用超过九成" : "Harness Bar")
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
      await withTaskGroup(of: (Agent, Report).self) { group in
        for agent in Agent.allCases {
          group.addTask { (agent, await agent.fetch(preferGeminiCLI: prefer)) }
        }
        for await (agent, result) in group { reports[agent] = result }
      }
      history = await counts
      checked = Date()
      refreshing = false
    }
  }
}

struct Panel: View {
  @Environment(\.accessibilityReduceMotion) private var reduced
  @ObservedObject var store: Dashboard
  @State private var selected: Agent?
  @State private var preferences = false
  var body: some View {
    VStack(spacing: 0) {
      ZStack {
        VStack(spacing: 3) {
          Text("订阅用量").font(.system(size: 15, weight: .semibold))
          if let checked = store.checked {
            Text("\(checked.formatted(date:.omitted,time:.shortened)) 更新").font(.caption)
              .foregroundStyle(.secondary)
          } else {
            Text("正在识别订阅").font(.caption).foregroundStyle(.secondary)
          }
        }
        HStack {
          if store.refreshing {
            ProgressView().controlSize(.small).frame(width: 34, height: 34).lens(Circle())
              .accessibilityLabel("刷新中")
          } else {
            Button("立即刷新", systemImage: "arrow.clockwise", action: store.refresh).keyboardShortcut(
              "r"
            ).help("立即刷新")
          }
          Spacer()
          Button("设置", systemImage: preferences ? "xmark" : "slider.horizontal.3") {
            withAnimation(reduced ? nil : .smooth(duration: 0.2)) { preferences.toggle() }
          }.help("刷新设置")
        }.labelStyle(.iconOnly).buttonStyle(ToolStyle()).padding(.horizontal, 14)
      }.padding(.top, 15).padding(.bottom, 10)
      if preferences {
        Toggle("优先使用 Gemini CLI 订阅", isOn: $store.preferGeminiCLI).disabled(store.refreshing)
          .padding(.top, 12)
        Picker("自动刷新", selection: $store.interval) {
          Text("手动").tag(0)
          ForEach([5, 15, 30, 60], id: \.self) { Text("\($0) 分钟").tag($0) }
        }.padding()
        Button("退出 Harness Bar") { NSApplication.shared.terminate(nil) }.keyboardShortcut("q")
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
      HStack {
        Label("Token", systemImage: "chart.bar.fill").font(
          .system(size: 13, weight: .semibold, design: .rounded))
        Spacer()
        let values = store.history.values
        if values.isEmpty {
          Text(store.refreshing ? "正在读取…" : "暂无本地记录").foregroundStyle(.secondary)
        } else {
          Text("今日").foregroundStyle(.secondary)
          Amount(count: values.map(\.today).reduce(0, +))
          Text("近 7 天").foregroundStyle(.secondary)
          Amount(count: values.map(\.total).reduce(0, +))
        }
      }.monospacedDigit().padding(.horizontal, 16).padding(.vertical, 13).lens(Capsule()).padding(
        .horizontal, 12
      ).padding(.top, 5)
        .padding(.bottom, 12)
    }.frame(width: 402)
      .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
      .overlay(
        RoundedRectangle(cornerRadius: 28, style: .continuous).strokeBorder(
          .white.opacity(0.16), lineWidth: 0.8
        ).allowsHitTesting(false)
      )

  }
}

func compact(_ n: Int) -> String {
  n.formatted(.number.notation(.compactName).precision(.fractionLength(0...2)))
}

struct UsageRow: View {
  let agent: Agent
  let report: Report?
  let history: History?
  let expanded: Bool
  let toggle: () -> Void
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var hover = false
  var meterDetails: some View {
    VStack(spacing: 9) {
      ForEach(report?.meters ?? []) { meter in
        HStack {
          Text(meter.label).lineLimit(1)
          Text(meter.used / 100, format: .percent.precision(.fractionLength(0)))
          Text("重置")
          Spacer()
          Text(
            meter.reset?.formatted(
              .dateTime.month().day().hour().minute().locale(Locale(identifier: "zh_CN"))) ?? "未提供")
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
                  Text(mins <= 0 ? "待刷新" : (mins >= 60 ? "\(mins/60)h " : "") + "\(mins%60)m 后重置")
                    .font(.caption).foregroundStyle(.secondary)
                }
              }
            }
            if let report {
              if !report.note.isEmpty {
                Text(report.note).font(.caption).foregroundStyle(.secondary)
              }
              HStack(spacing: 16) {
                ForEach(report.meters.prefix(report.geminiCLI ? 1 : 2)) { meter in
                  HStack(spacing: 6) {
                    Text(meter.label).lineLimit(1).foregroundStyle(.secondary)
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
              Text("正在获取额度…").foregroundStyle(.secondary).font(.caption)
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
          if (report?.meters.count ?? 0) > 3 {
            ScrollView { meterDetails }.frame(height: 94)
          } else {
            meterDetails
          }
          Divider()
          if let history {
            WeekChart(history: history, tint: tint)
          } else {
            Text("近 7 天暂无本地 Token 记录").foregroundStyle(.secondary)
          }
          if report?.meters.isEmpty == false {
            HStack {
              Text(
                report?.geminiCLI == true
                  ? "Gemini CLI" : agent == .codex ? "Codex CLI" : "Antigravity CLI")
              Spacer()
              Text("今日  " + (history?.today.formatted() ?? "—") + " Token").monospacedDigit()
            }.foregroundStyle(.secondary)
          } else {
            Text(
              agent == .codex
                ? "数据来自 Codex CLI · 使用 codex login 登录"
                : report?.geminiCLI == true
                  ? "额度来自 Gemini CLI · 运行 gemini 更新登录。总览显示用量最高的模型。"
                  : "额度来自 Antigravity CLI · 使用 agy login 登录。Token 包含本机 Gemini CLI 和 Antigravity 的 Gemini 记录。"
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
