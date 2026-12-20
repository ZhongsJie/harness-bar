import Core
import SwiftUI

struct Breakdown: View {
  @ObservedObject var store: Dashboard
  @State private var focus: String?
  @State private var listHeight: CGFloat = 88
  @Environment(\.locale) private var locale
  @Environment(\.accessibilityReduceMotion) private var reduced
  private var strings: Strings { Strings(locale) }
  private var clients: [Client] {
    store.local.histories.keys.sorted {
      let a = store.local.histories[$0]?.total ?? 0
      let b = store.local.histories[$1]?.total ?? 0
      return a == b ? $0.rawValue < $1.rawValue : a > b
    }
  }
  private var empty: [String] {
    clients.filter {
      store.local.histories[$0]?.total == 0 && !store.local.unavailable.contains($0)
    }.map(\.rawValue)
  }
  var body: some View {
    VStack(spacing: 8) {
      HStack {
        Text(strings("Local tokens"))
        Spacer()
        Text(strings("Today")).lineLimit(1).minimumScaleFactor(0.8).frame(
          width: 78, alignment: .trailing)
        Text(strings("7 days")).lineLimit(1).minimumScaleFactor(0.8).frame(
          width: 82, alignment: .trailing)
      }.font(.caption).foregroundStyle(.secondary).padding(.horizontal, 12)
      ScrollView {
        VStack(spacing: 2) {
          ForEach(Agent.allCases) { agent in
            row(agent.rawValue, store.history[agent], agent: agent)
          }
          ForEach(clients) { client in
            if let history = store.local.histories[client], history.total > 0 {
              row(client.rawValue, history, client: client)
            }
          }
          if !empty.isEmpty || !store.local.unavailable.isEmpty { Divider().padding(.vertical, 4) }
          section("No records in the last 7 days", empty)
          section(
            "Incomplete · check access or zstd", store.local.unavailable.map(\.rawValue).sorted())
        }.padding(.bottom, 2)
          .onGeometryChange(for: CGFloat.self) {
            ceil($0.size.height)
          } action: { height in
            listHeight = min(300, height)
          }
      }.frame(height: listHeight).scrollBounceBehavior(.basedOnSize)
    }.padding(.horizontal, 12)
  }
  @ViewBuilder private func section(_ key: String, _ names: [String]) -> some View {
    if !names.isEmpty {
      VStack(alignment: .leading, spacing: 3) {
        Text(strings(key)).fontWeight(.medium)
        Text(names.joined(separator: " · ")).foregroundStyle(.secondary).fixedSize(
          horizontal: false, vertical: true)
      }.font(.caption).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 12)
        .padding(.vertical, 4)
    }
  }
  private func row(_ title: String, _ history: History?, agent: Agent? = nil, client: Client? = nil)
    -> some View
  {
    let active = focus == title
    return VStack(spacing: 6) {
      Button {
        withAnimation(reduced ? nil : .smooth(duration: 0.18)) { focus = active ? nil : title }
      } label: {
        HStack {
          if let agent {
            ProviderLogo(brand: .subscription(agent, report: store.reports[agent]), size: 22)
          } else if client == .claude || client == .agy {
            ProviderLogo(brand: client == .claude ? .claude : .antigravity, size: 22)
          } else if let app = client?.app,
            FileManager.default.fileExists(atPath: "/Applications/" + app + ".app")
          {
            Image(nsImage: NSWorkspace.shared.icon(forFile: "/Applications/" + app + ".app"))
              .resizable().frame(width: 28, height: 28)
          }
          Text(title).fontWeight(.medium).lineLimit(1)
          Spacer(minLength: 0)
          if let history {
            Amount(count: history.today).lineLimit(1).minimumScaleFactor(0.8).frame(
              width: 78, alignment: .trailing)
            Amount(count: history.total).lineLimit(1).minimumScaleFactor(0.8).frame(
              width: 82, alignment: .trailing)
          } else {
            Text(strings("No local activity")).foregroundStyle(.secondary)
          }
        }.frame(minHeight: 28).contentShape(Rectangle())
      }.buttonStyle(.plain).disabled(history == nil)
      if let client, let meter = store.local.quota[client], let reset = meter.reset, reset > Date()
      {
        HStack {
          Text(meter.label).lineLimit(1)
          Spacer()
          Text(meter.used / 100, format: .percent)
          Text(strings("Resets"))
          Text(reset, format: .dateTime.month().day().hour().minute())
        }.font(.caption).foregroundStyle(.secondary)
      }
      if active, let history {
        WeekChart(history: history, tint: .accentColor).font(.caption)
        if client == .hermes {
          Text(strings("Grouped by session start")).font(.caption).foregroundStyle(.secondary)
        }
      }
    }.padding(.horizontal, 12).padding(.vertical, 3)
      .background(Color.primary.opacity(active ? 0.06 : 0), in: RoundedRectangle(cornerRadius: 12))
  }
}
