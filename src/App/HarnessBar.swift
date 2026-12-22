import Core
import SwiftUI

@main
struct HarnessBar: App {
  @NSApplicationDelegateAdaptor(StatusMenu.self) private var statusMenu
  var body: some Scene {
    Settings { EmptyView() }
  }
}

@MainActor final class Dashboard: ObservableObject {
  @Published var reports = [Agent: Report]()
  @Published var history = [Agent: History]()
  @Published var signingIn = Set<Agent>()
  @Published var lastSignedIn: Agent?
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
  var counted: [History] {
    Agent.visible.compactMap { history[$0] } + local.histories.values.filter { $0.total > 0 }
  }
  private var timer: Timer?
  private var signInTasks = [Agent: Task<Void, Never>]()
  private var pendingRefresh = false
  init(start: Bool = true) {
    guard start else { return }
    refresh()
    schedule()
  }
  deinit {
    timer?.invalidate()
    for task in signInTasks.values { task.cancel() }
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
  func refresh(userInitiated: Bool = false) {
    if refreshing {
      pendingRefresh = true
      return
    }
    refreshing = true
    pendingRefresh = false
    Task(priority: userInitiated ? .userInitiated : .utility) {
      await withTaskGroup(of: Void.self) { group in
        group.addTask {
          async let counts = self.ledger.read()
          async let extra = self.additional.read()
          let (h, l) = await (counts, extra)
          await MainActor.run {
            self.history = h
            self.local = l
          }
        }
        for agent in Agent.visible {
          group.addTask {
            let started = ContinuousClock.now
            var result = await agent.fetch()
            let elapsed = ContinuousClock.now - started
            let shouldRetry =
              result.status == .noQuota
              || (result.status == .networkError && elapsed < .seconds(10))
            if shouldRetry {
              let hadReady = await MainActor.run { self.reports[agent]?.status == .ready }
              if hadReady {
                try? await Task.sleep(nanoseconds: 1_500_000_000)
                result = await agent.fetch()
              }
            }
            let finalResult = result
            await MainActor.run {
              self.reports[agent] = finalResult
              if !finalResult.meters.isEmpty {
                self.signInTasks[agent]?.cancel()
                self.signInTasks[agent] = nil
                self.signingIn.remove(agent)
              }
            }
          }
        }
      }
      checked = Date()
      refreshing = false
      if pendingRefresh {
        pendingRefresh = false
        refresh()
      }
    }
  }
  var onSignInComplete: (() -> Void)?
  func beginSignIn(for agent: Agent) {
    let command = agent.loginCommand
    guard Self.launchTerminalCommand(command, tag: agent.rawValue.lowercased()) else { return }
    signInTasks[agent]?.cancel()
    signingIn.insert(agent)
    signInTasks[agent] = Task(priority: .utility) { [weak self] in
      guard let self else { return }
      let deadline = Date().addingTimeInterval(120)
      var delaySeconds: UInt64 = 2
      while !Task.isCancelled && Date() < deadline {
        try? await Task.sleep(nanoseconds: delaySeconds * 1_000_000_000)
        delaySeconds = min(6, delaySeconds + 2)
        if Task.isCancelled { return }
        let report = await agent.fetch()
        if Task.isCancelled { return }
        if !report.meters.isEmpty {
          self.reports[agent] = report
          self.checked = Date()
          self.signingIn.remove(agent)
          self.signInTasks[agent] = nil
          self.lastSignedIn = agent
          self.onSignInComplete?()
          self.refresh()
          return
        }
      }
      if !Task.isCancelled {
        self.signingIn.remove(agent)
        self.signInTasks[agent] = nil
      }
    }
  }
  private static func launchTerminalCommand(_ command: String, tag: String) -> Bool {
    let paths = Agent.cliSearchPaths.joined(separator: ":")
    let escapedPaths = paths.replacingOccurrences(of: "'", with: "'\\''")
    let script = """
      #!/bin/bash
      trap 'rm -f "$0"' EXIT
      export PATH='\(escapedPaths)':"$PATH"
      clear
      echo "Harness Bar · Running: \(command)"
      echo ""
      \(command)
      status=$?
      echo ""
      if [ $status -eq 0 ]; then
        echo "Sign-in complete. Harness Bar will refresh automatically."
      else
        echo "Command exited with status $status."
      fi
      """
    let url = FileManager.default.temporaryDirectory.appending(
      path: "harness-bar-login-\(tag)-\(UUID().uuidString).command")
    do {
      try script.write(to: url, atomically: true, encoding: .utf8)
      try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: url.path)
      return NSWorkspace.shared.open(url)
    } catch {
      return false
    }
  }
}

struct Panel: View {
  static let width: CGFloat = 356
  @Environment(\.locale) private var locale
  private var strings: Strings { Strings(locale) }
  @Environment(\.accessibilityReduceMotion) private var reduced
  @ObservedObject var store: Dashboard
  @State private var selected: Agent?
  @State private var breakdown = false
  private var subscriptions: some View {
    VStack(spacing: 2) {
      ForEach(Agent.visible) { agent in
        UsageRow(
          agent: agent, report: store.reports[agent], history: store.history[agent],
          expanded: selected == agent, signingIn: store.signingIn.contains(agent),
          onSignIn: { store.beginSignIn(for: agent) }
        ) {
          breakdown = false
          selected = selected == agent ? nil : agent
        }
      }
    }.padding(.horizontal, 7).padding(.vertical, 4)
  }
  var body: some View {
    VStack(spacing: 0) {
      HStack(spacing: 10) {
        Text(strings("Usage")).font(.system(size: 15, weight: .semibold))
        Spacer()
        if let checked = store.checked {
          Text(strings("Updated %@", checked.formatted(.dateTime.hour().minute().locale(locale))))
            .font(.caption)
            .foregroundStyle(.secondary)
        } else {
          Text(strings("Checking subscriptions…")).font(.caption).foregroundStyle(.secondary)
        }
        if store.refreshing {
          ProgressView().controlSize(.small).frame(width: 32, height: 32)
            .accessibilityLabel(strings("Refreshing"))
        } else {
          Button {
            store.refresh(userInitiated: true)
          } label: {
            Image(systemName: "arrow.clockwise").frame(width: 30, height: 30).contentShape(Circle())
          }.accessibilityLabel(strings("Refresh now")).menuControl(in: Circle())
            .keyboardShortcut(
              "r"
            ).help(strings("Refresh now"))
        }
      }.padding(.leading, 18)
        .padding(.trailing, 12)
        .frame(height: 34).padding(.top, 10).padding(.bottom, 4).fixedSize(
          horizontal: false, vertical: true
        )
        .transaction { $0.animation = nil }
      ViewThatFits(in: .vertical) {
        subscriptions
        ScrollView { subscriptions }
      }
      .frame(minHeight: 138, maxHeight: 460, alignment: .top)
      .fixedSize(horizontal: false, vertical: breakdown)
      Button {
        breakdown.toggle()
        selected = nil
      } label: {
        HStack(spacing: 6) {
          HStack(spacing: 6) {
            LinearGradient(
              colors: Monogram.colors, startPoint: .bottomLeading, endPoint: .topTrailing
            )
            .frame(width: 12, height: 13)
            .mask {
              HStack(alignment: .bottom, spacing: 2) {
                Capsule().frame(width: 2.5, height: 6)
                Capsule().frame(width: 2.5, height: 9.5)
                Capsule().frame(width: 2.5, height: 13)
              }
            }
            Text(strings("Tokens"))
          }.font(.system(size: 13, weight: .semibold, design: .rounded))
          Spacer()
          let values = store.counted
          if values.isEmpty {
            if store.refreshing {
              HStack(spacing: 8) {
                ShimmerBar(width: 44, height: 11)
                ShimmerBar(width: 48, height: 11)
              }
            } else {
              Text(strings("No local activity"))
                .foregroundStyle(.secondary)
            }
          } else {
            Text(strings("Today")).foregroundStyle(.secondary)
            Amount(count: values.map(\.today).reduce(0, +))
            Text(strings("7 days")).foregroundStyle(.secondary)
            Amount(count: values.map(\.total).reduce(0, +))
          }
          Image(systemName: "chevron.down")
            .rotationEffect(.degrees(breakdown ? 180 : 0))
            .animation(reduced ? nil : .smooth(duration: 0.18), value: breakdown)
            .font(.caption)
            .foregroundStyle(.secondary)
        }.monospacedDigit().lineLimit(1).minimumScaleFactor(0.85).padding(.horizontal, 12).padding(
          .vertical, 11
        ).frame(maxWidth: .infinity).contentShape(Capsule())
      }.buttonBorderShape(.capsule).menuControl(in: Capsule()).padding(.horizontal, 10)
        .padding(.top, 5).padding(.bottom, 12)
        .fixedSize(horizontal: false, vertical: true).help(
          strings(breakdown ? "Hide agent usage" : "Show tokens by agent"))
      if breakdown {
        Breakdown(store: store).padding(.bottom, 12)
      }
    }
    .frame(width: Self.width)
    .onChange(of: store.lastSignedIn) { _, agent in
      guard let agent else { return }
      breakdown = false
      selected = agent
      store.lastSignedIn = nil
    }
  }
}

struct UsageRow: View {
  let agent: Agent
  let report: Report?
  let history: History?
  let expanded: Bool
  let signingIn: Bool
  let onSignIn: () -> Void
  let toggle: () -> Void
  @Environment(\.locale) private var locale
  private var strings: Strings { Strings(locale) }
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var hover = false

  private var cliTitle: String {
    switch agent {
    case .codex: return "Codex CLI"
    case .antigravity: return "Antigravity CLI"
    case .gemini: return "Gemini CLI"
    }
  }

  private var setupHint: String {
    switch agent {
    case .codex:
      return strings("Codex CLI · Sign in with codex login.")
    case .antigravity:
      return strings("Antigravity CLI · Sign in with agy login.")
    case .gemini:
      return strings(
        "Gemini CLI · Run gemini to sign in again. The overview shows the most used model.")
    }
  }

  private func statusMessage(for report: Report) -> String {
    switch report.status {
    case .ready:
      return ""
    case .missingCLI:
      return strings("%@ not found · Expand for setup", agent.command)
    case .unreadable:
      return strings("Cannot read %@ · Check version and sign-in", agent.command)
    case .networkError:
      return agent == .gemini
        ? strings("Check your network and Gemini CLI login")
        : strings("Check your network or run %@ login", agent.command)
    case .needsLogin:
      switch agent {
      case .codex: return strings("No quota available. Sign in to Codex with ChatGPT.")
      case .antigravity: return strings("Sign in with %@", agent.loginCommand)
      case .gemini: return strings("Run gemini to sign in")
      }
    case .noQuota:
      switch agent {
      case .codex: return strings("No quota available. Sign in to Codex with ChatGPT.")
      case .antigravity: return strings("Antigravity quota unavailable")
      case .gemini: return strings("Gemini CLI returned no model quotas")
      }
    }
  }

  private var meterDetails: some View {
    VStack(spacing: 9) {
      ForEach(report?.meters ?? []) { meter in
        HStack(spacing: 8) {
          Text(meter.label == "Weekly" ? strings("Weekly") : meter.label)
            .lineLimit(1)
            .frame(minWidth: 46, alignment: .leading)
          Text(meter.used / 100, format: .percent.precision(.fractionLength(0)))
            .monospacedDigit()
            .frame(width: 34, alignment: .trailing)
          Text(strings("Resets"))
          Spacer()
          Text(
            meter.reset?.formatted(
              .dateTime.month().day().hour().minute().locale(locale)) ?? strings("Unavailable")
          ).monospacedDigit()
        }
      }
    }
  }

  private var signInButton: some View {
    Button(action: onSignIn) {
      HStack(spacing: 4) {
        if signingIn {
          ProgressView()
            .controlSize(.mini)
            .environment(\.colorScheme, .dark)
          Text(strings("Signing in…"))
        } else {
          Text(strings("Sign in"))
          Image(systemName: "arrow.up.right").font(.system(size: 9, weight: .semibold))
        }
      }
      .font(.system(size: 11, weight: .semibold))
      .foregroundStyle(.white)
      .padding(.horizontal, 9)
      .padding(.vertical, 3.5)
      .background(
        LinearGradient(
          colors: [Monogram.indigo, Monogram.sky], startPoint: .leading, endPoint: .trailing),
        in: Capsule()
      )
    }
    .buttonStyle(.plain)
    .disabled(signingIn)
    .help(strings("Sign in with %@", agent.loginCommand))
  }

  private var rowHeader: some View {
    HStack(spacing: 5) {
      Text(agent.rawValue).font(.system(size: 14, weight: .semibold, design: .rounded))
      if let report, !report.plan.isEmpty {
        Text(report.plan).font(.system(size: 11, weight: .medium)).foregroundStyle(.secondary)
          .lineLimit(1).padding(.horizontal, 7).padding(.vertical, 2).background(
            .primary.opacity(0.055), in: Capsule())
      }
      Spacer(minLength: 0)
      if report == nil {
        ShimmerBar(width: 68, height: 10)
      } else if let reset = report?.meters.compactMap(\.reset).min() {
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
  }

  @ViewBuilder private var skeletonMetrics: some View {
    if agent == .gemini {
      HStack(spacing: 5) {
        ShimmerBar(width: 64, height: 10)
        ShimmerBar(width: 50, height: 5)
        ShimmerBar(width: 22, height: 10)
      }.font(.callout)
    } else {
      HStack(spacing: 12) {
        HStack(spacing: 5) {
          Text("5h").foregroundStyle(.tertiary).frame(minWidth: 20, alignment: .leading)
          ShimmerBar(width: 50, height: 5)
          ShimmerBar(width: 22, height: 10).frame(width: 34, alignment: .leading)
        }
        HStack(spacing: 5) {
          Text(strings("Weekly")).foregroundStyle(.tertiary)
          ShimmerBar(width: 50, height: 5)
          ShimmerBar(width: 22, height: 10).frame(width: 34, alignment: .leading)
        }
      }.font(.callout)
    }
  }

  @ViewBuilder private func rowMetrics(for report: Report) -> some View {
    let message = statusMessage(for: report)
    if report.meters.isEmpty {
      Text(message)
        .font(.caption)
        .foregroundStyle(.secondary)
        .lineLimit(1)
    } else {
      if !message.isEmpty {
        Text(message).font(.caption).foregroundStyle(.secondary)
      }
      HStack(spacing: 12) {
        ForEach(report.meters.prefix(agent == .gemini ? 1 : 2)) { meter in
          HStack(spacing: 5) {
            Text(meter.label == "Weekly" ? strings("Weekly") : meter.label).lineLimit(1)
              .foregroundStyle(.secondary)
              .frame(minWidth: 20, alignment: .leading)
            QuotaBar(value: meter.used)
            Text(meter.used / 100, format: .percent.precision(.fractionLength(0)))
              .monospacedDigit()
              .frame(width: 34, alignment: .leading)
              .contentTransition(
                reduced ? .identity : .numericText(value: meter.used)
              )
              .animation(reduced ? nil : .smooth(duration: 0.32), value: meter.used)
          }.font(.callout).accessibilityElement(children: .combine)
        }
      }
    }
  }

  private var expandedSection: some View {
    VStack(alignment: .leading, spacing: 9) {
      meterDetails
      Divider()
      if let history {
        WeekChart(history: history)
      } else {
        Text(strings("No local token activity in the last 7 days")).foregroundStyle(.secondary)
      }
      if report?.meters.isEmpty == false {
        HStack {
          Text(cliTitle)
          Spacer()
          Text(
            strings(
              "Today · %@ tokens", history?.today.formatted(.number.locale(locale)) ?? "—")
          ).monospacedDigit()
        }.foregroundStyle(.secondary)
      } else {
        HStack(alignment: .center, spacing: 8) {
          Text(setupHint).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
          if report?.missingCLI == false {
            Spacer(minLength: 4)
            signInButton
          }
        }
      }
    }.font(.caption).padding(.horizontal, 12).padding(.bottom, 12)
  }

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      HStack(alignment: .center, spacing: 0) {
        Button(action: toggle) {
          HStack(alignment: .center, spacing: 9) {
            ProviderLogo(brand: .subscription(agent))
              .transaction { $0.animation = nil }
            VStack(alignment: .leading, spacing: 7) {
              rowHeader
              if let report {
                rowMetrics(for: report)
              } else {
                skeletonMetrics
              }
            }
            if report?.needsLogin != true {
              Image(systemName: "chevron.right")
                .rotationEffect(.degrees(expanded ? 90 : 0))
                .animation(reduced ? nil : .smooth(duration: 0.18), value: expanded)
                .font(.caption)
                .foregroundStyle(.secondary)
            }
          }.padding(.horizontal, 5).padding(.vertical, 10).contentShape(Rectangle())
        }.buttonStyle(.plain)
        if report?.needsLogin == true {
          signInButton.padding(.trailing, 8)
        }
      }.onHover { hover = $0 }
      if expanded {
        expandedSection
      }
    }.background(
      Color.primary.opacity(hover || expanded ? 0.07 : 0), in: RoundedRectangle(cornerRadius: 14)
    ).animation(reduced ? nil : .easeOut(duration: 0.14), value: hover)
  }
}
