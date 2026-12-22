import SwiftUI
import XCTest

@testable import Core
@testable import HarnessBar

final class PanelTests: XCTestCase {
  @MainActor private func sendClick(_ x: CGFloat, _ y: CGFloat, to window: NSWindow) throws {
    let point = NSPoint(x: x, y: window.frame.height - y)
    func mouse(_ type: NSEvent.EventType) throws -> NSEvent {
      try XCTUnwrap(
        NSEvent.mouseEvent(
          with: type, location: point, modifierFlags: [],
          timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
          context: nil, eventNumber: 1, clickCount: 1, pressure: 1))
    }
    let down = try mouse(.leftMouseDown)
    NSApp.postEvent(try mouse(.leftMouseUp), atStart: true)
    NSApp.sendEvent(down)
    if let up = NSApp.nextEvent(
      matching: .leftMouseUp, until: .distantPast, inMode: .default, dequeue: true)
    {
      NSApp.sendEvent(up)
    }
    RunLoop.main.run(until: Date().addingTimeInterval(0.35))
  }

  @MainActor func testNativeMenuPopover() throws {
    guard ProcessInfo.processInfo.environment["HARNESS_UI"] == "1" else {
      throw XCTSkip("Requires a graphical login session")
    }
    _ = NSApplication.shared
    let item = NSStatusBar.system.statusItem(withLength: 30)
    defer { NSStatusBar.system.removeStatusItem(item) }
    let store = Dashboard(start: false)
    let popover = UsagePopover(store: store)
    item.button?.image = Mark.regular
    RunLoop.main.run(until: Date().addingTimeInterval(0.4))
    let button = try XCTUnwrap(item.button)
    // XCTest may receive a zero-height status item when the menu bar is crowded.
    let anchor = NSWindow(
      contentRect: NSRect(x: 500, y: 500, width: 40, height: 24),
      styleMask: .borderless, backing: .buffered, defer: false)
    defer { anchor.orderOut(nil) }
    if button.bounds.height > 0 && button.window?.frame.height != 0 {
      popover.show(below: button)
    } else {
      anchor.alphaValue = 0.01
      anchor.makeKeyAndOrderFront(nil)
      let view = try XCTUnwrap(anchor.contentView)
      popover.show(relativeTo: view.bounds, of: view, preferredEdge: .minY)
    }
    defer { popover.close() }
    RunLoop.main.run(until: Date().addingTimeInterval(0.5))
    XCTAssertTrue(popover.isShown)
    XCTAssertTrue(popover.styleMask.contains(.borderless))
    XCTAssertFalse(popover.isOpaque)
    let view = try XCTUnwrap(popover.contentViewController?.view)
    let window = try XCTUnwrap(view.window)
    let initial = view.bounds.size
    XCTAssertEqual(initial.width, Panel.width, accuracy: 1)
    XCTAssertGreaterThanOrEqual(initial.height, 230)
    func clickTokens() throws {
      let point = view.convert(
        NSPoint(
          x: 90, y: view.isFlipped ? initial.height - 32 : view.bounds.height - initial.height + 32),
        to: nil)
      try sendClick(point.x, window.frame.height - point.y, to: window)
    }
    try clickTokens()
    XCTAssertGreaterThan(view.bounds.height, initial.height + 60)
    try clickTokens()
    XCTAssertEqual(view.bounds.height, initial.height, accuracy: 1)
    popover.animates = false
    popover.close()
    RunLoop.main.run(until: Date().addingTimeInterval(0.4))
    XCTAssertFalse(popover.isShown)
  }

  @MainActor func testPanel() throws {
    guard ProcessInfo.processInfo.environment["HARNESS_UI"] == "1" else {
      throw XCTSkip("Requires a graphical login session")
    }
    _ = NSApplication.shared
    let env = ProcessInfo.processInfo.environment
    let store = Dashboard(start: false)
    let capture = env["HARNESS_SHOTS"] == "1"
    let live = capture && env["HARNESS_LIVE"] == "1"
    if live {
      store.refresh()
      let deadline = Date().addingTimeInterval(65)
      while store.refreshing && Date() < deadline {
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
      }
      XCTAssertFalse(store.refreshing)
      for (client, history) in store.local.histories where history.total > 0 {
        print(client.rawValue, history.today, history.total)
      }
      for (agent, history) in store.history { print(agent.rawValue, history.today, history.total) }
      print(
        "Combined", store.counted.map(\.today).reduce(0, +), store.counted.map(\.total).reduce(0, +)
      )
      for agent in Agent.visible {
        XCTAssertFalse(try XCTUnwrap(store.reports[agent]).meters.isEmpty)
      }
    } else {
      store.checked = Date()
      for agent in Agent.allCases {
        switch agent {
        case .codex:
          store.reports[agent] = Report(
            "Plus",
            [
              try XCTUnwrap(Meter("5h", 38, Date().addingTimeInterval(6390))),
              try XCTUnwrap(Meter("Weekly", 61, Date().addingTimeInterval(186300))),
            ])
        case .antigravity:
          store.reports[agent] = Report(
            "Pro",
            [
              try XCTUnwrap(Meter("5h", 14, Date().addingTimeInterval(6390))),
              try XCTUnwrap(Meter("Weekly", 32, Date().addingTimeInterval(186300))),
            ])
        case .gemini:
          store.reports[agent] = Report(
            "Pro",
            [
              try XCTUnwrap(Meter("gemini-2.5-pro", 26, Date().addingTimeInterval(186300)))
            ])
        }
        var history = History()
        let scale = agent == .codex ? 6712 : agent == .antigravity ? 1804 : 940
        for (index, count) in [83, 29, 100, 39, 80, 0, 24].enumerated() {
          let date = Calendar.current.date(byAdding: .day, value: index - 6, to: Date()) ?? Date()
          history.days[Calendar.current.startOfDay(for: date)] = count * scale
        }
        store.history[agent] = history
      }
      for (client, scale) in [(Client.claude, 4920), (.open, 1480), (.pi, 620)] {
        var history = History()
        for (index, count) in [64, 42, 78, 51, 90, 18, 35].enumerated() {
          let date = Calendar.current.date(byAdding: .day, value: index - 6, to: Date()) ?? Date()
          history.days[Calendar.current.startOfDay(for: date)] = count * scale
        }
        store.local.histories[client] = history
      }
    }
    let language = env["HARNESS_TEST_LOCALE"]
    let host = NSHostingView(
      rootView: Panel(store: store).environment(
        \.locale, language.map { Locale(identifier: $0) } ?? .current
      ).background(.regularMaterial))
    let window = NSWindow(
      contentRect: NSRect(origin: NSPoint(x: 100, y: 400), size: host.fittingSize),
      styleMask: .borderless,
      backing: .buffered, defer: false)
    window.contentView = host
    host.layoutSubtreeIfNeeded()
    let initial = host.fittingSize
    XCTAssertEqual(initial.width, Panel.width)
    let probe = NSHostingController(rootView: host.rootView)
    func assertMinimumHeight() {
      let minimum = probe.sizeThatFits(in: NSSize(width: Panel.width, height: 0))
      XCTAssertGreaterThanOrEqual(minimum.height, 240)
    }
    assertMinimumHeight()
    window.alphaValue = 0.01
    window.makeKeyAndOrderFront(nil)
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    defer { window.orderOut(nil) }
    var constrained = false
    func click(_ x: CGFloat, _ y: CGFloat) throws {
      try sendClick(x, y, to: window)
      host.layoutSubtreeIfNeeded()
      if !constrained {
        window.setContentSize(host.fittingSize)
        host.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.15))
      }
    }
    func save(_ name: String, dark: Bool) throws {
      guard capture else { return }
      window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
      RunLoop.main.run(until: Date().addingTimeInterval(0.35))
      host.layoutSubtreeIfNeeded()
      let bitmap = try XCTUnwrap(host.bitmapImageRepForCachingDisplay(in: host.bounds))
      host.cacheDisplay(in: host.bounds, to: bitmap)
      let base = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .deletingLastPathComponent()
      let directory = base.appending(
        path: language.map { "release/screenshots/" + $0 }
          ?? (live ? "release/screenshots" : "docs"))
      try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
      try XCTUnwrap(bitmap.representation(using: .png, properties: [:])).write(
        to: directory.appending(path: name + ".png"))
    }
    try save("overview", dark: false)
    try click(90, 94)
    try save("details", dark: true)
    XCTAssertGreaterThan(host.fittingSize.height, initial.height)
    try click(90, 94)
    XCTAssertEqual(host.fittingSize.height, initial.height)
    try click(90, initial.height - 32)
    XCTAssertGreaterThan(host.fittingSize.height, initial.height)
    try save("agents", dark: true)
    let expanded = host.fittingSize.height
    try click(90, initial.height + 36)
    XCTAssertGreaterThan(host.fittingSize.height, expanded)
    if language != nil { try save("agent-chart", dark: false) }
    try click(90, initial.height - 32)
    XCTAssertEqual(host.fittingSize.height, initial.height)
    constrained = true
    window.setContentSize(NSSize(width: Panel.width, height: 378))
    RunLoop.main.run(until: Date().addingTimeInterval(0.25))
    XCTAssertEqual(host.bounds.height, 378)
    try click(90, 85)
    XCTAssertGreaterThan(host.fittingSize.height, initial.height)
    if language != nil { try save("compact-details", dark: true) }
  }
}

extension PanelTests {
  @MainActor func testTokenIconSizes() throws {
    guard ProcessInfo.processInfo.environment["HARNESS_UI"] == "1" else {
      throw XCTSkip("Requires a graphical login session")
    }
    _ = NSApplication.shared
    let icons =
      Agent.allCases.map { TokenIcon(agent: $0, client: nil) }
      + Client.allCases.map { TokenIcon(agent: nil, client: $0) }
    for icon in icons {
      let renderer = ImageRenderer(content: icon)
      renderer.scale = 2
      let image = try XCTUnwrap(renderer.cgImage)
      XCTAssertEqual(image.width, 44)
      XCTAssertEqual(image.height, 44)
    }
    let padded = NSImage(size: NSSize(width: 128, height: 128), flipped: false) { _ in
      NSColor.red.setFill()
      NSRect(x: 14, y: 14, width: 100, height: 100).fill()
      return true
    }
    let trimmed = try XCTUnwrap(TokenIcon.trimmed(padded))
    XCTAssertEqual(trimmed.width, 100)
    XCTAssertEqual(trimmed.height, 100)
  }

  @MainActor func testMenuArtwork() throws {
    for brand in ProviderLogo.Brand.allCases { XCTAssertNotNil(ProviderLogo.artwork[brand]) }
    XCTAssertEqual(ProviderLogo.Brand.subscription(.codex), .openai)
    XCTAssertEqual(ProviderLogo.Brand.subscription(.antigravity), .antigravity)
    XCTAssertEqual(ProviderLogo.Brand.subscription(.gemini), .gemini)
    for icon in [Mark.regular, Mark.warning] {
      XCTAssertTrue(icon.isTemplate)
      XCTAssertEqual(icon.size, NSSize(width: 20, height: 18))
    }
    let normal = try XCTUnwrap(Mark.regular.tiffRepresentation)
    let alert = try XCTUnwrap(Mark.warning.tiffRepresentation)
    XCTAssertNotEqual(normal, alert)
  }
}

extension PanelTests {
  func testLanguages() {
    let chinese = Strings(Locale(identifier: "zh-Hans-CN"))
    let english = Strings(Locale(identifier: "en-CN"))
    XCTAssertEqual(chinese("Usage"), "订阅用量")
    XCTAssertEqual(english("Usage"), "Usage")
    XCTAssertEqual(chinese("Updated %@", "12:00"), "12:00 更新")
    XCTAssertEqual(english("Updated %@", "12:00"), "Updated 12:00")
    XCTAssertEqual(chinese("Weekly"), "每周")
    XCTAssertEqual(english("Weekly"), "Weekly")
    XCTAssertEqual(chinese("%@ not found · Expand for setup", "agy"), "未找到 agy · 展开查看登录说明")
    XCTAssertEqual(chinese("Avg %@", "226K"), "日均 226K")
    XCTAssertEqual(english("Avg %@", "226K"), "Avg 226K")
    XCTAssertEqual(chinese("Sign in"), "去登录")
    XCTAssertEqual(english("Sign in"), "Sign in")
  }
}

extension PanelTests {
  @MainActor func testStatusMenu() throws {
    guard ProcessInfo.processInfo.environment["HARNESS_UI"] == "1" else {
      throw XCTSkip("Requires a graphical login session")
    }
    _ = NSApplication.shared
    let item = NSStatusBar.system.statusItem(withLength: 30)
    defer { NSStatusBar.system.removeStatusItem(item) }
    let window = try XCTUnwrap(item.button?.window)
    func click(_ type: NSEvent.EventType, _ flags: NSEvent.ModifierFlags = [], in target: NSWindow)
      throws -> Bool
    {
      let event = try XCTUnwrap(
        NSEvent.mouseEvent(
          with: type, location: NSPoint(x: 10, y: 10), modifierFlags: flags,
          timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: target.windowNumber,
          context: nil, eventNumber: 1, clickCount: 1, pressure: 1))
      return StatusMenu.isContextClick(event)
    }
    XCTAssertTrue(try click(.rightMouseDown, in: window))
    XCTAssertTrue(try click(.leftMouseDown, .control, in: window))
    XCTAssertFalse(try click(.leftMouseDown, in: window))
    let panel = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 402, height: 378), styleMask: .borderless,
      backing: .buffered, defer: false)
    XCTAssertFalse(try click(.rightMouseDown, in: panel))
    for (language, title) in [("en", "Quit Harness Bar"), ("zh-Hans", "退出 Harness Bar")] {
      let controller = StatusMenu()
      controller.store = Dashboard(start: false)
      let menu = controller.menu(locale: Locale(identifier: language))
      let settings = try XCTUnwrap(menu.items.first?.submenu)
      XCTAssertEqual(menu.items.first?.title, language == "en" ? "Settings" : "设置")
      XCTAssertEqual(settings.items.suffix(5).map(\.tag), [0, 5, 15, 30, 60])
      XCTAssertEqual(settings.items.suffix(5).filter { $0.state == .on }.count, 1)
      let quit = try XCTUnwrap(menu.items.last)
      XCTAssertEqual(quit.title, title)
      XCTAssertTrue(quit.target === NSApp)
      XCTAssertEqual(quit.action, #selector(NSApplication.terminate(_:)))
      XCTAssertEqual(quit.keyEquivalent, "q")
    }
  }
}
