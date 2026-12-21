import Combine
import Darwin
import SwiftUI

@MainActor final class StatusMenu: NSObject, NSApplicationDelegate {
  lazy var store = Dashboard()
  private var item: NSStatusItem?
  private var reports: AnyCancellable?
  private lazy var panel = UsagePopover(store: store)

  func applicationDidFinishLaunching(_ notification: Notification) {
    signal(SIGPIPE, SIG_IGN)
    NSApp.setActivationPolicy(.accessory)
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    item.autosaveName = "HarnessBar"
    self.item = item
    guard let button = item.button else { return }
    button.target = self
    button.action = #selector(pressed(_:))
    button.sendAction(on: [.leftMouseDown, .rightMouseDown])
    reports = store.$reports.sink { [weak button] reports in
      let warning = reports.values.flatMap(\.meters).contains { $0.used >= 90 }
      button?.image = warning ? Mark.warning : Mark.regular
      button?.setAccessibilityLabel(
        warning
          ? Strings(.autoupdatingCurrent)("Harness Bar, at least 90% of quota used") : "Harness Bar"
      )
    }
  }

  @objc private func pressed(_ button: NSStatusBarButton) {
    if let event = NSApp.currentEvent, Self.isContextClick(event) {
      panel.close()
      NSMenu.popUpContextMenu(menu(locale: .autoupdatingCurrent), with: event, for: button)
    } else if panel.isShown {
      panel.close()
    } else {
      panel.show(below: button)
    }
  }

  static func isContextClick(_ event: NSEvent) -> Bool {
    guard
      event.type == .rightMouseDown
        || (event.type == .leftMouseDown && event.modifierFlags.contains(.control)),
      let window = event.window, let content = window.contentView
    else { return false }
    var view = content.hitTest(event.locationInWindow)
    while let current = view {
      if current is NSStatusBarButton { return true }
      view = current.superview
    }
    return window.level == .statusBar
  }

  @objc private func toggleGemini() { store.preferGeminiCLI.toggle() }
  @objc private func chooseInterval(_ sender: NSMenuItem) { store.interval = sender.tag }

  func menu(locale: Locale) -> NSMenu {
    let strings = Strings(locale)
    let menu = NSMenu()
    let settings = NSMenu()
    settings.autoenablesItems = false
    let entry = menu.addItem(withTitle: strings("Settings"), action: nil, keyEquivalent: "")
    entry.image = NSImage(systemSymbolName: "gearshape", accessibilityDescription: nil)
    entry.submenu = settings
    let gemini = settings.addItem(
      withTitle: strings("Prefer Gemini CLI subscription"),
      action: #selector(toggleGemini), keyEquivalent: "")
    gemini.target = self
    gemini.state = store.preferGeminiCLI ? .on : .off
    gemini.isEnabled = !store.refreshing
    settings.addItem(.separator())
    settings.addItem(.sectionHeader(title: strings("Auto-refresh")))
    for minutes in [0, 5, 15, 30, 60] {
      let title = minutes == 0 ? strings("Manual") : strings("%@ min", String(minutes))
      let option = settings.addItem(
        withTitle: title, action: #selector(chooseInterval(_:)), keyEquivalent: "")
      option.target = self
      option.tag = minutes
      option.state = store.interval == minutes ? .on : .off
    }
    menu.addItem(.separator())
    let quit = menu.addItem(
      withTitle: Strings(locale)("Quit Harness Bar"),
      action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
    quit.target = NSApp
    return menu
  }
}
