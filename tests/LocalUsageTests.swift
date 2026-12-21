import Foundation
import SQLite3
import XCTest

@testable import Core
@testable import HarnessBar

final class LocalUsageTests: XCTestCase {
  private let home = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
  private let now = Date(timeIntervalSince1970: 1_780_000_000)
  override func tearDownWithError() throws {
    if FileManager.default.fileExists(atPath: home.path) {
      try FileManager.default.removeItem(at: home)
    }
  }
  @discardableResult
  private func write(_ name: String, _ body: String) throws -> URL {
    let path = home.appending(path: name)
    try FileManager.default.createDirectory(
      at: path.deletingLastPathComponent(), withIntermediateDirectories: true)
    try Data(body.utf8).write(to: path)
    return path
  }
  func testClaudeDedupAndWindow() async throws {
    let log =
      #"{"type":"assistant","timestamp":1779999999,"message":{"id":"a","usage":{"input_tokens":10,"output_tokens":2,"cache_creation_input_tokens":3,"cache_read_input_tokens":4}}}"#
    let larger = log.replacingOccurrences(of: "tokens\":2", with: "tokens\":8")
    try write(".claude/projects/one/x.jsonl", log + "\n" + larger + "\n{")
    try write(".claude/projects/two/y.jsonl", log)
    let ledger = LocalLedger()
    let first = await ledger.read(home: home, now: now)
    XCTAssertEqual(first.histories[.claude]?.total, 25)
    let later = await ledger.read(home: home, now: now.addingTimeInterval(8 * 86400))
    XCTAssertEqual(later.histories[.claude]?.total, 0)
  }
  func testNonNativeEntrypoints() async throws {
    for entry in ["cli", "orca", "sdk-cli"] {
      let line =
        #"{"type":"assistant","entrypoint":"\#(entry)","timestamp":1779999999,"message":{"id":"\#(entry)","usage":{"output_tokens":15}}}"#
      try write(".claude/projects/demo/" + entry + ".jsonl", line)
    }
    let result = await LocalLedger().read(home: home, now: now)
    XCTAssertEqual(result.histories[.claude]?.total, 15)
    let event =
      #"{"timestamp":"2026-05-27T08:00:00Z","type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"total_tokens":15}}}}"#
    let proxy = #"{"type":"session_meta","payload":{"originator":"orca"}}"# + "\n" + event
    XCTAssertTrue(Ledger.parse(Data(proxy.utf8), codex: true, json: false).isEmpty)
    XCTAssertEqual(
      Ledger.parse(
        Data(proxy.replacingOccurrences(of: "orca", with: "codex-tui").utf8), codex: true,
        json: false
      ).values.first, 15)
  }
  func testClientFormatsAndExpiry() async throws {
    let step =
      #"{"type":"function_call","timestamp":1779999999000,"providerData":{"messageId":"x","rawUsage":{"quota":{"model":"m","percent":12,"reset_at":"1780000100"}}},"message":{"usage":{"input_tokens":20,"cache_read_input_tokens":10,"total_tokens":22}}}"#
    let rawOnly =
      #"{"type":"function_call","timestamp":1779999999000,"providerData":{"messageId":"raw-only","rawUsage":{"input_tokens":7,"output_tokens":3}}}"#
    for root in [".workbuddy", ".workbuddy-ai", ".codebuddy"] {
      try write(root + "/projects/a/x.jsonl", step + "\n" + step + "\n" + rawOnly)
    }
    try write(
      ".pi/agent/sessions/a/x.jsonl",
      #"{"type":"message","timestamp":1779999999,"message":{"role":"assistant","usage":{"totalTokens":15,"input":10,"output":5,"reasoning":3}}}"#
    )
    try write(
      ".atomcode/sessions/a/x.events",
      #"{"at":1779999999000,"event":{"kind":"usage","usage":{"prompt":11,"completion":3,"cached":10}}}"#
    )
    try write(
      ".atomcode/sessions/a/y.jsonl",
      #"{"ts":1779999999000,"turn_id":"t","usage":{"prompt":12,"completion":3}}"#)
    let ledger = LocalLedger()
    let result = await ledger.read(home: home, now: now)
    for key in [Client.work, .workAI, .buddy] { XCTAssertEqual(result.histories[key]?.total, 32) }
    XCTAssertEqual(result.quota[.workAI]?.used, 12)
    XCTAssertEqual(result.histories[.pi]?.total, 15)
    XCTAssertEqual(result.histories[.atom]?.total, 29)
    let later = await ledger.read(home: home, now: now.addingTimeInterval(120))
    XCTAssertNil(later.quota[.workAI])
  }
  func testOnlyNativeTranscripts() async throws {
    let events = """
      {"step_index":1,"created_at":"2026-05-27T08:00:00Z","model":"gemini-flash","input_tokens":12,"output_tokens":3}
      {"step_index":2,"created_at":"2026-05-27T08:00:00Z","model":"claude-opus","input_tokens":11,"output_tokens":3}
      """
    try write(
      ".gemini/antigravity-cli/brain/native/.system_generated/logs/transcript.jsonl", events)
    try write(
      "Library/Application Support/orca/agy-sessions/profile/brain/extra/.system_generated/logs/transcript.jsonl",
      events)
    let at = try XCTUnwrap(isoDate("2026-05-28T08:00:00Z"))
    let primary = await Ledger().read(home: home, now: at)
    let others = await LocalLedger().read(home: home, now: at)
    XCTAssertEqual(primary[.antigravity]?.total, 15)
    XCTAssertEqual(others.histories[.agy]?.total, 14)
  }
  func testReadOnlyDatabasesAndLegacy() async throws {
    func create(_ file: String, _ sql: String) throws {
      let path = try write(file, "")
      var db: OpaquePointer?
      defer { sqlite3_close(db) }
      XCTAssertEqual(sqlite3_open(path.path, &db), SQLITE_OK)
      XCTAssertEqual(sqlite3_exec(db, sql, nil, nil, nil), SQLITE_OK)
    }
    try create(
      ".hermes/state.db",
      "CREATE TABLE sessions(id,started_at,input_tokens,output_tokens,cache_read_tokens,cache_write_tokens);INSERT INTO sessions VALUES('h',1779999999,10,2,3,4);"
    )
    try create(
      ".local/share/opencode/opencode.db",
      #"""
      CREATE TABLE session_message(id,time_created,type,data);
      CREATE TABLE message(id,time_created,data);
      INSERT INTO message VALUES('x',1779999999000,'{"role":"assistant","tokens":{"input":5,"output":2,"reasoning":3,"cache":{"read":10,"write":2}}}');
      """#)
    try write(
      ".local/share/opencode/storage/message/a.json",
      #"{"id":"x","role":"assistant","time":{"created":1779999999000},"tokens":{"input":5}}"#)
    let result = await LocalLedger().read(home: home, now: now)
    XCTAssertEqual(result.histories[.open]?.total, 22)
    XCTAssertEqual(result.histories[.hermes]?.total, 19)
    XCTAssertTrue(result.unavailable.isEmpty)
  }
  @MainActor func testRollup() {
    let store = Dashboard(start: false)
    var history = History()
    history.days[Date()] = 5
    store.history[.codex] = history
    store.local.histories[.workAI] = history
    store.local.histories[.pi] = History()
    XCTAssertEqual(store.counted.map(\.total).reduce(0, +), 10)
  }
}

extension LocalUsageTests {
  func testSkipAntigravityArtifacts() throws {
    let root = ".gemini/antigravity-cli/brain"
    for id in ["a", "b"] {
      try write(root + "/" + id + "/.system_generated/logs/transcript.jsonl", "{}")
      try write(root + "/" + id + "/.system_generated/logs/tools/ignored.jsonl", "{}")
      try write(root + "/" + id + "/.system_generated/artifacts/ignored.jsonl", "{}")
    }
    let files = try XCTUnwrap(
      FileManager.default.enumerator(
        at: home.appending(path: root), includingPropertiesForKeys: nil))
    var found = 0
    for case let file as URL in files {
      XCTAssertNotEqual(file.lastPathComponent, "ignored.jsonl")
      if LogScan.isTranscript(file, in: files) { found += 1 }
    }
    XCTAssertEqual(found, 2)
  }

  func testSameFilenameAcrossDirectoriesDoesNotCollide() async throws {
    let record =
      #"{"id":"m1","type":"message","timestamp":1779999999,"message":{"role":"assistant","usage":{"totalTokens":15}}}"#
    try write(".pi/agent/sessions/projA/session.jsonl", record)
    try write(".pi/agent/sessions/projB/session.jsonl", record)
    let result = await LocalLedger().read(home: home, now: now)
    XCTAssertEqual(result.histories[.pi]?.total, 30)
  }
}
