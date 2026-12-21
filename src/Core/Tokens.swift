import Foundation

public struct History {
  public var days: [Date: Int] = [:]
  public var total: Int { days.values.reduce(0, +) }
  public var today: Int { days[Calendar.current.startOfDay(for: Date())] ?? 0 }
  public init() {}
}

// Keep only counts in memory. Unchanged logs cost one metadata lookup per refresh.
public actor Ledger {
  private struct Entry {
    let modified: Date
    let size: Int
    let counts: [Date: Int]
  }
  private var cache: [URL: Entry] = [:]
  public init() {}
  public func read(home: URL = FileManager.default.homeDirectoryForCurrentUser, now: Date = Date())
    -> [Agent: History]
  {
    let calendar = Calendar.current
    let start = calendar.date(byAdding: .day, value: -6, to: calendar.startOfDay(for: now)) ?? now
    var result = [Agent: History]()
    var next = [URL: Entry]()
    let fm = FileManager.default
    for folder in [
      ".codex/sessions", ".codex/archived_sessions", ".gemini/tmp", ".gemini/antigravity-cli/brain",
    ] {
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
        if folder.contains("brain") {
          guard LogScan.isTranscript(file, in: files) else { continue }
        } else if agent == .codex {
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
        if let entry = cache[file], entry.modified == modified, entry.size == size {
          next[file] = entry
        } else if let bytes = try? Data(contentsOf: file, options: .mappedIfSafe) {
          next[file] = Entry(
            modified: modified, size: size,
            counts: autoreleasepool {
              Self.parse(bytes, codex: agent == .codex, json: file.pathExtension == "json")
            })
        }
        for (date, value) in next[file]?.counts ?? [:] where date >= start && date <= now {
          result[agent, default: History()].days[date, default: 0] += value
        }
      }
    }
    cache = next
    return result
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
      } else if (row["model"] as? String)?.lowercased().contains("gemini") == true {
        amount = clamped(row["input_tokens"]) + clamped(row["output_tokens"])
        if let index = row["step_index"] as? Int, amount > 0 {
          let key = String(index)
          if (messages[key]?.1 ?? 0) < amount { messages[key] = (day, amount) }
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
      let marker = Data("token_count".utf8)
      let metadata = Data("session_meta".utf8)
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
        if !codex || line.range(of: marker) != nil { consume(line) }
        start = end + 1
      }
    }
    for (day, value) in messages.values { counts[day, default: 0] += value }
    return counts
  }
}
