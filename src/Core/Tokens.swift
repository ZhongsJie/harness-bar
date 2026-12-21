import Foundation

public struct History: Sendable {
  public var days: [Date: Int] = [:]
  public var referenceDay: Date?
  public var total: Int { days.values.reduce(0, +) }
  public var today: Int { days[referenceDay ?? Calendar.current.startOfDay(for: Date())] ?? 0 }
  public init(days: [Date: Int] = [:], referenceDay: Date? = nil) {
    self.days = days
    self.referenceDay = referenceDay
  }
}

// Keep only counts in memory. Unchanged logs cost one metadata lookup per refresh.
public actor Ledger {
  private struct Entry: Sendable {
    let modified: Date
    let size: Int
    let timeZone: String
    let counts: [Date: Int]
  }
  private var cache: [URL: Entry] = [:]
  private var generation: UInt64 = 0
  public init() {}
  public func read(home: URL = FileManager.default.homeDirectoryForCurrentUser, now: Date = Date())
    async -> [Agent: History]
  {
    generation &+= 1
    let current = generation
    let snapshot = cache
    async let antigravity = AntigravityScanner.shared.read(home: home, now: now)
    let (baseResult, nextCache) = await LogScan.runBlocking {
      Self.scanFolders(home: home, now: now, cached: snapshot)
    }
    if current == generation {
      cache = nextCache
    }
    var result = baseResult
    let agy = await antigravity
    if agy.gemini.total > 0 {
      result[.antigravity] = agy.gemini
    }
    return result
  }

  private static func scanFolders(
    home: URL, now: Date, cached: [URL: Entry]
  ) -> ([Agent: History], [URL: Entry]) {
    let calendar = Calendar.current
    let timeZone = TimeZone.current.identifier
    let today = calendar.startOfDay(for: now)
    let start = calendar.date(byAdding: .day, value: -6, to: today) ?? now
    var result = [Agent: History]()
    var next = [URL: Entry]()
    let fm = FileManager.default
    for folder in [".codex/sessions", ".codex/archived_sessions", ".gemini/tmp"] {
      let agent: Agent = folder.hasPrefix(".codex") ? .codex : .gemini
      let keys: Set<URLResourceKey> = [
        .contentModificationDateKey, .fileSizeKey, .isRegularFileKey, .isSymbolicLinkKey,
      ]
      guard
        let files = fm.enumerator(
          at: home.appending(path: folder), includingPropertiesForKeys: Array(keys))
      else { continue }
      for case let file as URL in files {
        let name = file.lastPathComponent
        if agent == .codex {
          guard name.hasPrefix("rollout-"), file.pathExtension == "jsonl" else { continue }
        } else {
          guard name.hasPrefix("session-"), ["jsonl", "json"].contains(file.pathExtension),
            file.path.contains("/chats/")
          else { continue }
        }
        guard let meta = try? file.resourceValues(forKeys: keys), meta.isRegularFile == true,
          meta.isSymbolicLink != true, let modified = meta.contentModificationDate,
          modified >= start, let size = meta.fileSize
        else { continue }
        if let entry = cached[file], entry.modified == modified, entry.size == size,
          entry.timeZone == timeZone
        {
          next[file] = entry
        } else if let bytes = try? Data(contentsOf: file, options: .mappedIfSafe) {
          next[file] = Entry(
            modified: modified, size: size, timeZone: timeZone,
            counts: autoreleasepool {
              Self.parse(bytes, codex: agent == .codex, json: file.pathExtension == "json")
            })
        }
        for (date, value) in next[file]?.counts ?? [:] where date >= start && date <= now {
          if result[agent] == nil { result[agent] = History(referenceDay: today) }
          result[agent]?.days[date, default: 0] += value
        }
      }
    }
    return (result, next)
  }

  static func parse(_ bytes: Data, codex: Bool, json: Bool) -> [Date: Int] {
    let calendar = Calendar.current
    var counts = [Date: Int]()
    var messages = [String: (Date, Int)]()
    var previous: Int?
    func clamped(_ value: Any?) -> Int {
      min(1_000_000_000_000, max(0, value as? Int ?? 0))
    }
    func record(_ row: Object) {
      guard let time = isoDate((row["timestamp"] ?? row["created_at"]) as? String) else { return }
      let day = calendar.startOfDay(for: time)
      var amount = 0
      if codex {
        guard row["type"] as? String == "event_msg", let p = row["payload"] as? Object,
          p["type"] as? String == "token_count", let info = p["info"] as? Object
        else { return }
        let current = (info["total_token_usage"] as? Object)?["total_tokens"] as? Int
        if let current {
          if current == previous { return }
          previous = current
        }
        amount = clamped((info["last_token_usage"] as? Object)?["total_tokens"])
      } else if let t = (row["tokens"] ?? row["tokensSummary"]) as? Object {
        amount = clamped(t["total"] ?? t["totalTokens"])
        if amount == 0 {
          for key in ["input", "output", "thoughts", "tool"] {
            amount += clamped(t[key] ?? t[key + "Tokens"])
          }
        }
        if let id = row["id"] as? String, amount > 0 {
          if (messages[id]?.1 ?? 0) < amount { messages[id] = (day, amount) }
          return
        }
      }
      if amount > 0 { counts[day, default: 0] += amount }
    }
    func consume(_ data: Data) {
      guard let row = try? JSONSerialization.jsonObject(with: data) as? Object else { return }
      if let list = ((row["$set"] as? Object ?? row)["messages"]) as? [Object] {
        list.forEach(record)
      } else {
        record(row)
      }
    }
    if json {
      consume(bytes)
    } else {
      let codexMarker = Data("token_count".utf8)
      let metadata = Data("session_meta".utf8)
      let geminiMarker = Data("tokens".utf8)
      var start = bytes.startIndex
      while start < bytes.endIndex {
        let end = LogScan.lineEnd(in: bytes, from: start)
        let line = bytes[start..<end]
        if codex, line.range(of: metadata) != nil,
          let row = try? JSONSerialization.jsonObject(with: line) as? Object,
          row["type"] as? String == "session_meta", let payload = row["payload"] as? Object,
          let origin = payload["originator"] as? String,
          ["orca", "cc-switch", "cc switch", "open-design", "open design", "claude-code-router"]
            .contains(origin.lowercased())
        {
          return [:]
        }
        if codex {
          if line.range(of: codexMarker) != nil { consume(line) }
        } else if line.range(of: geminiMarker) != nil {
          consume(line)
        }
        start = end + 1
      }
    }
    for (day, value) in messages.values { counts[day, default: 0] += value }
    return counts
  }
}
