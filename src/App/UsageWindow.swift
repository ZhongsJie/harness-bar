import SwiftUI

// Own the only window surface. MenuBarExtra adds a system bezel outside the content.
@MainActor final class UsageWindow: NSPanel {
  private weak var anchor: NSStatusBarButton?
  private var measured = CGSize(width: 402, height: 246)
  override var canBecomeKey: Bool { true }

  init(store: Dashboard) {
    super.init(
      contentRect: NSRect(origin: .zero, size: measured),
      styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
    isOpaque = false
    backgroundColor = .clear
    hasShadow = true
    isReleasedWhenClosed = false
    hidesOnDeactivate = false
    level = .popUpMenu
    collectionBehavior = [.transient, .moveToActiveSpace, .fullScreenAuxiliary]
    let host = NSHostingView(
      rootView: Panel(store: store)
        .fixedSize(horizontal: false, vertical: true)
        .onGeometryChange(for: CGSize.self) {
          $0.size
        } action: { [weak self] size in
          guard let self, size.height > 0, size != self.measured else { return }
          self.measured = size
          self.position()
        })
    host.sizingOptions = []
    contentView = host
  }

  func show(below button: NSStatusBarButton) {
    anchor = button
    position()
    makeKeyAndOrderFront(nil)
  }

  private func position() {
    guard let anchor, let window = anchor.window, let screen = window.screen else { return }
    let rect = window.convertToScreen(anchor.convert(anchor.bounds, to: nil))
    let bounds = screen.visibleFrame.insetBy(dx: 6, dy: 4)
    let x = max(bounds.minX, min(rect.midX - measured.width / 2, bounds.maxX - measured.width))
    let top = min(bounds.maxY, rect.minY - 4)
    setFrame(
      NSRect(
        x: x.rounded(), y: top - measured.height, width: measured.width,
        height: measured.height), display: true)
    invalidateShadow()
  }

  override func cancelOperation(_ sender: Any?) { orderOut(nil) }

  override func resignKey() {
    super.resignKey()
    if isVisible { orderOut(nil) }
  }
}
