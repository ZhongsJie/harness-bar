import Core
import SwiftUI

@main
struct HarnessBar: App {
  @StateObject private var store = Dashboard()
  var body: some Scene {
    MenuBarExtra {
      Panel(store: store)
    } label: {
      Image(
        systemName: store.reports.values.flatMap(\.meters).contains { $0.used >= 90 }
          ? "gauge.with.dots.needle.100percent" : "gauge.with.dots.needle.50percent"
      ).accessibilityLabel("Harness Bar")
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
  @ObservedObject var store: Dashboard
  @State private var selected: Agent?
  @State private var preferences = false
  var body: some View {
    VStack(spacing: 0) {
      HStack(spacing: 10) {
        Text("用量").font(.headline)
        Text("· 已用比例").foregroundStyle(.secondary)
        Spacer()
        if store.refreshing {
          ProgressView().controlSize(.small)
        } else {
          Button("立即刷新", systemImage: "arrow.clockwise", action: store.refresh).keyboardShortcut(
            "r"
          ).help("立即刷新")
        }
        Button("设置", systemImage: "slider.horizontal.3") { preferences.toggle() }.help("刷新设置")
      }.labelStyle(.iconOnly).buttonStyle(.borderless).padding(16)
      Divider()
      if preferences {
        Toggle("优先使用 Gemini CLI 订阅", isOn: $store.preferGeminiCLI).disabled(store.refreshing)
          .padding(.top, 12)
        Picker("自动刷新", selection: $store.interval) {
          Text("手动").tag(0)
          ForEach([5, 15, 30, 60], id: \.self) { Text("\($0) 分钟").tag($0) }
        }.padding()
        Divider()
      }
      VStack(spacing: 2) {
        ForEach(Agent.allCases) { agent in
          UsageRow(
            agent: agent, report: store.reports[agent], history: store.history[agent],
            expanded: selected == agent
          ) {
            selected = selected == agent ? nil : agent
          }
        }
      }.padding(6)
      Divider()
      HStack {
        Text("Token").bold()
        Spacer()
        let values = store.history.values
        if values.isEmpty {
          Text(store.refreshing ? "正在读取…" : "暂无本地记录").foregroundStyle(.secondary)
        } else {
          Text("今天").foregroundStyle(.secondary)
          Text(compact(values.map(\.today).reduce(0, +)))
          Text("近 7 天").foregroundStyle(.secondary)
          Text(compact(values.map(\.total).reduce(0, +)))
        }
      }.monospacedDigit().padding(16)
      Divider()
      HStack {
        if let checked = store.checked {
          Text("上次检查 \(checked.formatted(date:.omitted,time:.shortened))")
        } else {
          Text("正在识别本机订阅…")
        }
        Spacer()
        Button("退出 Harness Bar") { NSApplication.shared.terminate(nil) }.keyboardShortcut("q")
          .buttonStyle(.plain)
      }.font(.caption).foregroundStyle(.secondary).padding(.horizontal, 16).padding(.vertical, 12)
    }.frame(width: 402)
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
  @State private var hover = false
  var meterDetails: some View {
    VStack(spacing: 9) {
      ForEach(report?.meters ?? []) { meter in
        HStack {
          Text(meter.label).lineLimit(1)
          Text(meter.used / 100, format: .percent.precision(.fractionLength(0)))
          Text("重置")
          Spacer()
          Text(meter.reset?.formatted(date: .abbreviated, time: .shortened) ?? "未提供")
        }
      }
    }
  }
  var tint: Color { agent == .codex ? .teal : .indigo }
  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Button(action: toggle) {
        HStack(alignment: .top, spacing: 11) {
          Image(systemName: agent == .codex ? "terminal" : "sparkle").font(
            .system(size: 16, weight: .medium)
          ).foregroundStyle(tint)
            .frame(width: 28, height: 28).background(
              tint.opacity(0.12), in: RoundedRectangle(cornerRadius: 9))
          VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 5) {
              Text(agent.rawValue).font(.headline)
              if let report, !report.plan.isEmpty {
                Text("· " + report.plan).foregroundStyle(.secondary).lineLimit(1)
              }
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
              HStack(spacing: 14) {
                ForEach(report.meters.prefix(report.geminiCLI ? 1 : 2)) { meter in
                  HStack(spacing: 6) {
                    Text(meter.label).lineLimit(1).foregroundStyle(.secondary)
                    ProgressView(value: meter.used, total: 100).tint(
                      meter.used >= 90 ? .orange : tint
                    ).frame(width: 57)
                    Text(meter.used / 100, format: .percent.precision(.fractionLength(0)))
                      .monospacedDigit()
                  }.font(.callout).accessibilityElement(children: .combine)
                }
              }
            } else {
              Text("正在获取额度…").foregroundStyle(.secondary).font(.caption)
            }
          }
          Spacer(minLength: 0)
          Image(systemName: expanded ? "chevron.down" : "chevron.right").font(.caption)
            .foregroundStyle(.secondary)
        }.padding(12).contentShape(Rectangle())
      }.buttonStyle(.plain).onHover { hover = $0 }
      if expanded {
        VStack(alignment: .leading, spacing: 9) {
          if (report?.meters.count ?? 0) > 3 {
            ScrollView { meterDetails }.frame(height: 94)
          } else {
            meterDetails
          }
          Divider()
          HStack {
            Text("本地 Token · 近 7 天").bold()
            Spacer()
            Text(history?.total.formatted() ?? "暂无记录")
          }
          if let history {
            HStack(alignment: .bottom, spacing: 6) {
              ForEach(-6...0, id: \.self) { offset in
                let date =
                  Calendar.current.date(byAdding: .day, value: offset, to: Date()) ?? Date()
                let count = history.days[Calendar.current.startOfDay(for: date)] ?? 0
                VStack(spacing: 4) {
                  RoundedRectangle(cornerRadius: 3).fill(
                    count == 0 ? Color.secondary.opacity(0.2) : tint.opacity(offset == 0 ? 1 : 0.55)
                  ).frame(
                    height: max(
                      2, 40 * CGFloat(count) / CGFloat(max(1, history.days.values.max() ?? 1))))
                  Text(date, format: .dateTime.day()).foregroundStyle(.secondary)
                }.frame(maxWidth: .infinity).help("\(count.formatted()) Token").accessibilityLabel(
                  "\(date.formatted(date:.abbreviated,time:.omitted))，\(count) Token")
              }
            }
            Text("今天  \(history.today.formatted()) Token")
          }
          Text(
            agent == .codex
              ? "数据来自 Codex CLI · 使用 codex login 登录"
              : report?.geminiCLI == true
                ? "额度来自 Gemini CLI · 运行 gemini 更新登录。总览显示用量最高的模型。"
                : "额度来自 Antigravity CLI · 使用 agy login 登录。Token 包含本机 Gemini CLI 和 Antigravity 的 Gemini 记录。"
          ).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }.font(.caption).padding(.horizontal, 14).padding(.bottom, 14)
      }
    }.background(
      Color.primary.opacity(hover || expanded ? 0.07 : 0), in: RoundedRectangle(cornerRadius: 10))
  }
}
