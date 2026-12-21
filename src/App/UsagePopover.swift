import SwiftUI

@MainActor final class UsagePopover: NSPanel {
  var animates = true
  var isShown: Bool { isVisible }

  private var globalMonitor: Any?
  private var localMonitor: Any?
  private var resignObserver: NSObjectProtocol?
  private var anchorTopY: CGFloat?
  private var anchorCenterX: CGFloat?
  private var anchorRect: NSRect?
  private weak var anchorScreen: NSScreen?

  override var canBecomeKey: Bool { true }
  override var canBecomeMain: Bool { false }

  init(store: Dashboard) {
    super.init(
      contentRect: NSRect(x: 0, y: 0, width: Panel.width, height: 244),
      styleMask: [.borderless],
      backing: .buffered,
      defer: false
    )
    isFloatingPanel = true
    level = .popUpMenu
    collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient, .ignoresCycle]
    isOpaque = false
    backgroundColor = .clear
    hasShadow = true
    isMovable = false
    hidesOnDeactivate = false
    animationBehavior = .none

    let host = NSHostingController(
      rootView: GlassPanelContainer(
        content: Panel(store: store),
        onHeightChange: { [weak self] height in
          self?.updateHeight(height)
        }
      )
    )
    host.view.wantsLayer = true
    host.view.layer?.backgroundColor = NSColor.clear.cgColor
    contentViewController = host
    let initial = host.sizeThatFits(in: NSSize(width: Panel.width, height: 1000))
    setContentSize(NSSize(width: Panel.width, height: max(230, ceil(initial.height))))
  }

  deinit {
    if let globalMonitor { NSEvent.removeMonitor(globalMonitor) }
    if let localMonitor { NSEvent.removeMonitor(localMonitor) }
    if let resignObserver { NotificationCenter.default.removeObserver(resignObserver) }
  }

  func show(below button: NSStatusBarButton) {
    let rect =
      button.window?.convertToScreen(button.convert(button.bounds, to: nil))
      ?? NSRect(x: 0, y: 0, width: 30, height: 24)
    show(belowRect: rect, screen: button.window?.screen ?? NSScreen.main)
  }

  func show(relativeTo rect: NSRect, of view: NSView, preferredEdge: NSRectEdge) {
    let screenRect =
      view.window?.convertToScreen(view.convert(rect, to: nil))
      ?? NSRect(x: 500, y: 500, width: 40, height: 24)
    show(belowRect: screenRect, screen: view.window?.screen ?? NSScreen.main)
  }

  override func close() {
    removeDismissMonitors()
    orderOut(nil)
  }

  private func show(belowRect rect: NSRect, screen: NSScreen?) {
    let targetScreen = screen ?? NSScreen.main
    anchorScreen = targetScreen
    anchorRect = rect
    anchorTopY = rect.minY - 6
    anchorCenterX = rect.midX

    let height: CGFloat
    if let host = contentViewController as? NSHostingController<GlassPanelContainer<Panel>> {
      host.view.layoutSubtreeIfNeeded()
      height = max(
        230, ceil(host.sizeThatFits(in: NSSize(width: Panel.width, height: 1000)).height))
    } else {
      height = max(230, frame.height)
    }

    setFrame(frameForHeight(height), display: true, animate: false)
    invalidateShadow()
    NSApp.activate()
    if animates && !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion {
      alphaValue = 0
      makeKeyAndOrderFront(nil)
      NSAnimationContext.runAnimationGroup { context in
        context.duration = 0.12
        context.timingFunction = CAMediaTimingFunction(name: .easeOut)
        animator().alphaValue = 1
      }
    } else {
      alphaValue = 1
      makeKeyAndOrderFront(nil)
    }
    installDismissMonitors()
  }

  private func updateHeight(_ newHeight: CGFloat) {
    let clamped = max(230, ceil(newHeight))
    guard abs(frame.height - clamped) >= 1 else { return }
    setFrame(frameForHeight(clamped), display: true, animate: false)
    invalidateShadow()
  }

  private func frameForHeight(_ height: CGFloat) -> NSRect {
    let topY = anchorTopY ?? frame.maxY
    let centerX = anchorCenterX ?? frame.midX
    let visible = (anchorScreen ?? screen ?? NSScreen.main)?.visibleFrame
    let clampedHeight = visible.map { min(height, max(230, $0.height - 16)) } ?? height
    var originX = round(centerX - Panel.width / 2)
    var originY = round(topY - clampedHeight)
    if let visible {
      let minX = visible.minX + 8
      let maxX = visible.maxX - Panel.width - 8
      originX = min(max(originX, minX), max(minX, maxX))
      originY = max(visible.minY + 8, originY)
    }
    return NSRect(x: originX, y: originY, width: Panel.width, height: clampedHeight)
  }

  private func installDismissMonitors() {
    guard globalMonitor == nil else { return }
    globalMonitor = NSEvent.addGlobalMonitorForEvents(
      matching: [.leftMouseDown, .rightMouseDown, .otherMouseDown]
    ) { [weak self] _ in
      let location = NSEvent.mouseLocation
      Task { @MainActor [weak self] in
        guard let self, self.isShown else { return }
        if let anchorRect = self.anchorRect, anchorRect.contains(location) { return }
        self.close()
      }
    }
    localMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
      if event.keyCode == 53, let self, self.isShown {
        self.close()
        return nil
      }
      return event
    }
    resignObserver = NotificationCenter.default.addObserver(
      forName: NSApplication.didResignActiveNotification, object: nil, queue: .main
    ) { [weak self] _ in
      Task { @MainActor [weak self] in
        guard let self, self.isShown else { return }
        self.close()
      }
    }
  }

  private func removeDismissMonitors() {
    if let globalMonitor {
      NSEvent.removeMonitor(globalMonitor)
      self.globalMonitor = nil
    }
    if let localMonitor {
      NSEvent.removeMonitor(localMonitor)
      self.localMonitor = nil
    }
    if let resignObserver {
      NotificationCenter.default.removeObserver(resignObserver)
      self.resignObserver = nil
    }
  }
}

private struct GlassPanelContainer<Content: View>: View {
  let content: Content
  let onHeightChange: (CGFloat) -> Void
  private let shape = RoundedRectangle(cornerRadius: 20, style: .continuous)

  var body: some View {
    styled
      .fixedSize(horizontal: false, vertical: true)
      .onGeometryChange(for: CGFloat.self) {
        ceil($0.size.height)
      } action: { height in
        if height > 0 { onHeightChange(height) }
      }
  }

  @ViewBuilder private var styled: some View {
    if #available(macOS 26.0, *) {
      content
        .background {
          Color.clear.glassEffect(.regular, in: shape).allowsHitTesting(false)
        }
        .clipShape(shape)
    } else {
      content
        .background(.regularMaterial, in: shape)
        .overlay(shape.strokeBorder(Color.primary.opacity(0.14), lineWidth: 0.5))
        .clipShape(shape)
    }
  }
}
