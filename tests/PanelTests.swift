import SwiftUI
import XCTest

@testable import Core
@testable import HarnessBar

final class PanelTests: XCTestCase {
  @MainActor func testPanel() throws {
    guard ProcessInfo.processInfo.environment["HARNESS_UI"] == "1" else {
      throw XCTSkip("Requires a graphical login session")
    }
    _ = NSApplication.shared
    let store = Dashboard(start: false)
    store.reports[.codex] = Report("Plus", [try XCTUnwrap(Meter("5h", 12, nil))])
    let host = NSHostingView(rootView: Panel(store: store))
    let window = NSWindow(
      contentRect: NSRect(origin: .zero, size: host.fittingSize), styleMask: .borderless,
      backing: .buffered, defer: false)
    window.contentView = host
    host.layoutSubtreeIfNeeded()
    let initial = host.fittingSize
    XCTAssertEqual(initial.width, 402)
    window.alphaValue = 0.01
    window.makeKeyAndOrderFront(nil)
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    defer { window.orderOut(nil) }
    func click(_ x: CGFloat, _ y: CGFloat) throws {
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
      RunLoop.main.run(until: Date().addingTimeInterval(0.15))
      host.layoutSubtreeIfNeeded()
      window.setContentSize(host.fittingSize)
    }
    try click(90, 80)
    XCTAssertGreaterThan(host.fittingSize.height, initial.height)
    try click(90, 80)
    XCTAssertEqual(host.fittingSize.height, initial.height)
    try click(378, 24)
    XCTAssertGreaterThan(host.fittingSize.height, initial.height)
  }
}
