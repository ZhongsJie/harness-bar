import AppKit

@MainActor final class StatusMenu: NSObject, NSApplicationDelegate {
  lazy var store = Dashboard()
  private var monitor: Any?

  func applicationDidFinishLaunching(_ notification: Notification) {
    // MenuBarExtra owns the status button. Leave normal clicks to SwiftUI.
    monitor = NSEvent.addLocalMonitorForEvents(matching: [.rightMouseDown, .leftMouseDown]) {
      [weak self] event in
      guard let self, Self.isContextClick(event), let view = event.window?.contentView else {
        return event
      }
      NSMenu.popUpContextMenu(self.menu(locale: .autoupdatingCurrent), with: event, for: view)
      return nil
    }
  }

  func applicationWillTerminate(_ notification: Notification) {
    if let monitor { NSEvent.removeMonitor(monitor) }
    monitor = nil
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
