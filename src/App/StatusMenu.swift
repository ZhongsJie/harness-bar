import AppKit

@MainActor final class StatusMenu: NSObject, NSApplicationDelegate {
  private var monitor: Any?

  func applicationDidFinishLaunching(_ notification: Notification) {
    // MenuBarExtra owns the status button. Leave normal clicks to SwiftUI.
    monitor = NSEvent.addLocalMonitorForEvents(matching: [.rightMouseDown, .leftMouseDown]) {
      event in
      guard Self.isContextClick(event), let view = event.window?.contentView else { return event }
      NSMenu.popUpContextMenu(Self.menu(locale: .autoupdatingCurrent), with: event, for: view)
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

  static func menu(locale: Locale) -> NSMenu {
    let menu = NSMenu()
    let quit = menu.addItem(
      withTitle: Strings(locale)("Quit Harness Bar"),
      action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
    quit.target = NSApp
    return menu
  }
}
