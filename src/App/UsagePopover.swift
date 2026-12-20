import SwiftUI

@MainActor final class UsagePopover: NSPopover {
  init(store: Dashboard) {
    super.init()
    behavior = .transient
    let host = NSHostingController(
      rootView: Panel(store: store).fixedSize(horizontal: false, vertical: true))
    host.sizingOptions = [.preferredContentSize]
    contentViewController = host
    contentSize = host.sizeThatFits(in: NSSize(width: 402, height: 800))
  }

  required init?(coder: NSCoder) { nil }

  func show(below button: NSStatusBarButton) {
    animates = !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
  }
}
