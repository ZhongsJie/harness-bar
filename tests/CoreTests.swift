import XCTest

@testable import Core

final class CoreTests: XCTestCase {
  func testLive() async throws {
    guard ProcessInfo.processInfo.environment["HARNESS_LIVE"] == "1" else {
      throw XCTSkip("Opt-in CLI smoke test")
    }
    let totals = await Ledger().read()
    for agent in Agent.allCases {
      let report = await agent.fetch()
      print(
        agent, report.plan, report.meters.map { ($0.label, Int($0.used)) }, report.note,
        totals[agent]?.total ?? 0)
      XCTAssertFalse(report.meters.isEmpty)
      if agent == .codex { XCTAssertFalse(report.plan.isEmpty) }
      XCTAssertTrue(report.meters.allSatisfy { (0...100).contains($0.used) })
    }
  }
}

extension CoreTests {
  func testCodex() {
    let report = Report.codex(
      ["planType": "plus"],
      [
        "primary": ["windowDurationMins": 300, "usedPercent": 21, "resetsAt": 1780000000.0],
        "secondary": ["windowDurationMins": 10080, "usedPercent": 102],
      ])
    XCTAssertEqual(report.plan, "Plus")
    XCTAssertEqual(report.meters.map(\.label), ["5h"])
    XCTAssertEqual(report.meters.first?.used, 21)
    XCTAssertEqual(report.meters.first?.reset?.timeIntervalSince1970, 1_780_000_000)
    XCTAssertFalse(Report.codex([:], [:]).note.isEmpty)
  }
  func testGoogle() {
    let data: Object = [
      "groups": [
        [
          "name": "Gemini Models",
          "buckets": [
            ["window": "weekly", "remaining_fraction": 0.75],
            ["window": "5h", "remaining_fraction": 0.5, "reset_time": "2026-06-01T12:30:00Z"],
          ],
        ], ["name": "Claude", "buckets": [["window": "weekly", "remaining_fraction": 0]]],
      ]
    ]
    let report = Report.google(data)
    XCTAssertEqual(report.meters.map(\.used), [50, 25])
    XCTAssertNotNil(report.meters.first?.reset)
  }
  func testGeminiTier() {
    let report = GoogleSession.parse(
      ["currentTier": ["id": "free"], "paidTier": ["name": "Pro"]],
      [
        "buckets": [
          ["modelId": "gemini-flash", "remainingFraction": 0.75],
          ["modelId": "gemini-flash", "remainingFraction": 0.25],
        ]
      ])
    XCTAssertEqual(report.plan, "Pro")
    XCTAssertEqual(report.meters.map(\.used), [75])
  }
  func testTokens() {
    let event =
      #"{"timestamp":"2026-06-01T12:00:00.234Z","type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"total_tokens":123},"total_token_usage":{"total_tokens":400}}}}"#
    let data = Data((event + "\n" + event + "\n{").utf8)
    XCTAssertEqual(Ledger.parse(data, codex: true, json: false).values.first, 123)
    let log =
      #"{"messages":[{"id":"a","timestamp":"2026-06-01T12:00:00Z","tokens":{"total":456}},{"id":"a","timestamp":"2026-06-01T12:00:00Z","tokens":{"total":123}}]}"#
    XCTAssertEqual(Ledger.parse(Data(log.utf8), codex: false, json: true).values.first, 456)
    let agy = """
      {"step_index":1,"model":"gemini-pro","created_at":"2026-06-01T12:00:00Z","input_tokens":80,"output_tokens":20}
      {"step_index":1,"model":"gemini-pro","created_at":"2026-06-01T12:00:00Z","input_tokens":10,"output_tokens":-5}
      """
    XCTAssertEqual(Ledger.parse(Data(agy.utf8), codex: false, json: false).values.first, 100)
  }
  func testLocalFiles() async throws {
    let home = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: home) }
    let dir = home.appending(path: ".gemini/antigravity-cli/brain/id/.system_generated/logs")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let file = dir.appending(path: "transcript.jsonl")
    let event =
      #"{"step_index":2,"model":"gemini-pro","created_at":"2026-06-01T12:00:00Z","input_tokens":50,"output_tokens":10,"cache_read_tokens":40}"#
    try event.write(to: file, atomically: true, encoding: .utf8)
    let ledger = Ledger()
    let now = try XCTUnwrap(isoDate("2026-06-02T12:00:00Z"))
    let totals = await ledger.read(home: home, now: now)
    XCTAssertEqual(totals[.gemini]?.total, 60)
    let old = await ledger.read(home: home, now: now.addingTimeInterval(86400 * 8))
    XCTAssertNil(old[.gemini])
  }
}

extension CoreTests {
  func testLineOffsets() {
    let bytes = Data("skip\n你好\n\nend".utf8).dropFirst(5)
    for i in bytes.startIndex...bytes.endIndex {
      XCTAssertEqual(
        LogScan.lineEnd(in: bytes, from: i), bytes[i...].firstIndex(of: 10) ?? bytes.endIndex)
    }
    XCTAssertEqual(LogScan.lineEnd(in: Data(), from: 0), 0)
  }

  func testCLIOutputLimit() throws {
    let url = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: url) }
    let data = Data(repeating: 1, count: 65537)
    try data.write(to: url)
    let input = try FileHandle(forReadingFrom: url)
    defer { try? input.close() }
    XCTAssertEqual(try Agent.boundedOutput(input, limit: data.count), data)
    try input.seek(toOffset: 0)
    XCTAssertThrowsError(try Agent.boundedOutput(input, limit: data.count - 1))
  }

  func testBrokenPipeDoesNotCrash() throws {
    let pipe = Pipe()
    _ = fcntl(pipe.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1)
    try pipe.fileHandleForReading.close()
    XCTAssertThrowsError(try pipe.fileHandleForWriting.write(contentsOf: Data("ping\n".utf8)))
  }
}
