import Foundation
import SQLite3

// These clients expose local usage, independently of the subscription APIs.
public enum Client: String, CaseIterable, Identifiable, Sendable {
  case agy = "Antigravity · Claude/GPT"
  case claude = "Claude Code"
  case workAI = "WorkBuddy AI"
  case work = "WorkBuddy"
  case buddy = "CodeBuddy"
  case pi = "Pi"
  case atom = "AtomCode"
  case deep = "DeepSeek Harness"
  case open = "OpenCode"
  case hermes = "Hermes"
  public var id: String { rawValue }
  var directory: String {
    switch self {
    case .agy: return ".gemini/antigravity-cli/brain"
    case .claude: return ".claude/projects"
    case .workAI: return ".workbuddy-ai/projects"
    case .work: return ".workbuddy/projects"
    case .buddy: return ".codebuddy/projects"
    case .pi: return ".pi/agent/sessions"
    case .atom: return ".atomcode/sessions"
    case .deep: return ".dsh/sessions"
    case .open: return ".local/share/opencode"
    case .hermes: return ".hermes"
    }
  }
  public var app: String? {
    switch self {
    case .claude: return "Claude"
    case .workAI, .work, .deep: return rawValue
    default: return nil
    }
  }
}

public struct LocalUsage: Sendable {
  public var histories: [Client: History] = [:]
  public var unavailable: Set<Client> = []
  public var quota: [Client: Meter] = [:]
  public init() {}
}

private struct Sample: Sendable {
  let id: String
  let time: Date
  let count: Int
  var quota: Meter?
}

public actor LocalLedger {
  private struct Entry: Sendable {
    let modified: Date
    let size: Int
    let samples: [Sample]
  }
  private struct DBStamp: Equatable, Sendable {
    let dbModified: Date
    let dbSize: Int
    let walModified: Date?
    let walSize: Int?
    let windowStart: Date
  }
  private struct DBEntry: Sendable {
    let stamp: DBStamp
    let samples: [Sample]
  }
  private var cache: [URL: Entry] = [:]
  private var dbCache: [URL: DBEntry] = [:]
  private var generation: UInt64 = 0
  public init() {}
  public func read(home: URL = FileManager.default.homeDirectoryForCurrentUser, now: Date = Date())
    async -> LocalUsage
  {
    generation &+= 1
    let current = generation
    let fileSnapshot = cache
    let dbSnapshot = dbCache
    async let antigravity = AntigravityScanner.shared.read(home: home, now: now)
    let (baseResult, nextFiles, nextDBs) = await LogScan.runBlocking {
      Self.scanAll(home: home, now: now, cachedFiles: fileSnapshot, cachedDBs: dbSnapshot)
    }
    if current == generation {
      cache = nextFiles
      dbCache = nextDBs
    }
    var result = baseResult
    let agy = await antigravity
    if agy.exists {
      result.histories[.agy] = agy.other
      if agy.incomplete { result.unavailable.insert(.agy) }
    }
    return result
  }

  private static func scanAll(
    home: URL, now: Date, cachedFiles: [URL: Entry], cachedDBs: [URL: DBEntry]
  ) -> (LocalUsage, [URL: Entry], [URL: DBEntry]) {
    let fm = FileManager.default
    let calendar = Calendar.current
    let today = calendar.startOfDay(for: now)
    let start = calendar.date(byAdding: .day, value: -6, to: today) ?? now
    var result = LocalUsage()
    var nextFiles = [URL: Entry]()
    var nextDBs = [URL: DBEntry]()
    for client in Client.allCases where client != .agy {
      let root = home.appending(path: client.directory)
      guard fm.fileExists(atPath: root.path) else { continue }
      var records = [String: Sample]()
      var incomplete = false
      func put(_ item: Sample) {
        guard item.time >= start, item.time <= now, item.count > 0, item.count <= 5_000_000_000_000
        else { return }
        if let old = records[item.id], old.count >= item.count { return }
        records[item.id] = item
      }
      if client == .open || client == .hermes {
        let db = root.appending(path: client == .open ? "opencode.db" : "state.db")
        if fm.fileExists(atPath: db.path) {
          let beforeStamp = Self.dbStamp(for: db, windowStart: start)
          if let beforeStamp, let hit = cachedDBs[db], hit.stamp == beforeStamp {
            nextDBs[db] = hit
            hit.samples.forEach(put)
          } else {
            var dbSamples = [Sample]()
            let ok = Self.database(db, client: client, start: start) { dbSamples.append($0) }
            if ok, let beforeStamp,
              let afterStamp = Self.dbStamp(for: db, windowStart: start),
              beforeStamp == afterStamp
            {
              nextDBs[db] = DBEntry(stamp: afterStamp, samples: dbSamples)
            }
            dbSamples.forEach(put)
            incomplete = !ok
          }
        } else if client == .hermes {
          incomplete = true
        }
      }
      let base = client == .open ? root.appending(path: "storage/message") : root
      if client != .hermes && (client != .open || fm.fileExists(atPath: base.path)) {
        let keys: Set<URLResourceKey> = [
          .contentModificationDateKey, .fileSizeKey, .isRegularFileKey, .isSymbolicLinkKey,
        ]
        if let files = fm.enumerator(
          at: base, includingPropertiesForKeys: Array(keys),
          options: [.skipsHiddenFiles],
          errorHandler: { _, _ in
            incomplete = true
            return true
          })
        {
          for case let url as URL in files {
            let ext = url.pathExtension
            switch client {
            case .open: guard ext == "json" else { continue }
            case .atom: guard ext == "events" || ext == "jsonl" else { continue }
            case .deep:
              guard
                ["session.v4.jsonl.zstd", "session.jsonl.zstd"].contains(url.lastPathComponent)
              else { continue }
              if url.lastPathComponent == "session.jsonl.zstd"
                && fm.fileExists(
                  atPath: url.deletingLastPathComponent().appending(path: "session.v4.jsonl.zstd")
                    .path)
              {
                continue
              }
            default: guard ext == "jsonl" else { continue }
            }
            guard let meta = try? url.resourceValues(forKeys: keys), meta.isRegularFile == true,
              meta.isSymbolicLink != true, let size = meta.fileSize, size > 0,
              let modified = meta.contentModificationDate, modified >= start
            else { continue }
            if let entry = cachedFiles[url], entry.modified == modified, entry.size == size {
              nextFiles[url] = entry
            } else {
              guard
                let data = ext == "zstd"
                  ? Self.decompress(url) : try? Data(contentsOf: url, options: .mappedIfSafe)
              else {
                incomplete = true
                continue
              }
              let basePath = base.standardizedFileURL.path + "/"
              let urlPath = url.standardizedFileURL.path
              let relative =
                urlPath.hasPrefix(basePath)
                ? String(urlPath.dropFirst(basePath.count)) : url.lastPathComponent
              nextFiles[url] = Entry(
                modified: modified, size: size,
                samples: autoreleasepool {
                  Self.parse(
                    data, client: client,
                    file: client == .deep
                      ? url.deletingLastPathComponent().lastPathComponent : relative)
                })
            }
            nextFiles[url]?.samples.forEach(put)
          }
        } else {
          incomplete = true
        }
      }
      if incomplete { result.unavailable.insert(client) }
      var history = History(referenceDay: today)
      for sample in records.values {
        history.days[calendar.startOfDay(for: sample.time), default: 0] += sample.count
      }
      result.histories[client] = history
      let metered = records.values.lazy.filter { $0.quota != nil }
      if let latest = metered.max(by: { $0.time < $1.time }),
        let quota = latest.quota, let reset = quota.reset, reset > now
      {
        result.quota[client] = quota
      }
    }
    return (result, nextFiles, nextDBs)
  }

  private static func dbStamp(for db: URL, windowStart: Date) -> DBStamp? {
    let keys: Set<URLResourceKey> = [.contentModificationDateKey, .fileSizeKey]
    guard let meta = try? db.resourceValues(forKeys: keys),
      let mod = meta.contentModificationDate, let size = meta.fileSize
    else { return nil }
    let wal = URL(fileURLWithPath: db.path + "-wal")
    let walMeta = try? wal.resourceValues(forKeys: keys)
    return DBStamp(
      dbModified: mod, dbSize: size,
      walModified: walMeta?.contentModificationDate, walSize: walMeta?.fileSize,
      windowStart: windowStart)
  }

  private static func decompress(_ url: URL) -> Data? {
    guard
      let binary = ["/opt/homebrew/bin/zstd", "/usr/local/bin/zstd"].first(
        where: FileManager.default.isExecutableFile)
    else { return nil }
    let process = Process()
    let pipe = Pipe()
    process.executableURL = URL(fileURLWithPath: binary)
    process.arguments = ["-dcq", "--", url.path]
    process.standardInput = FileHandle.nullDevice
    process.standardError = FileHandle.nullDevice
    process.standardOutput = pipe
    do {
      try process.run()
      let lock = NSLock()
      var finished = false
      let timeout = DispatchWorkItem {
        lock.lock()
        let shouldKill = !finished && process.isRunning
        if shouldKill { finished = true }
        lock.unlock()
        if shouldKill {
          Agent.terminateProcess(process)
        }
      }
      DispatchQueue.global().asyncAfter(deadline: .now() + 25, execute: timeout)
      defer {
        timeout.cancel()
        lock.lock()
        finished = true
        lock.unlock()
        try? pipe.fileHandleForReading.close()
        Agent.terminateAndReap(process)
      }
      let limit = 128 * 1024 * 1024
      var data = Data()
      while let chunk = try pipe.fileHandleForReading.read(upToCount: 65536), !chunk.isEmpty {
        guard chunk.count <= limit - data.count else { return nil }
        data.append(chunk)
      }
      process.waitUntilExit()
      return process.terminationStatus == 0 ? data : nil
    } catch { return nil }
  }

  private static func parse(_ bytes: Data, client: Client, file: String) -> [Sample] {
    var output = [Sample]()
    let marker = Data("usage".utf8)
    let rawUsageMarker = Data("Usage".utf8)
    let checkRawUsage = client == .work || client == .workAI || client == .buddy
    var start = bytes.startIndex
    while start < bytes.endIndex {
      let end =
        client == .open ? bytes.endIndex : LogScan.lineEnd(in: bytes, from: start)
      let line = bytes[start..<end]
      let fallback = file + "#" + String(start)
      start = end + 1
      let matchesMarker =
        client == .open || line.range(of: marker) != nil
        || (checkRawUsage && line.range(of: rawUsageMarker) != nil)
      guard matchesMarker,
        let row = try? JSONSerialization.jsonObject(with: line) as? Object
      else { continue }
      let msg = row["message"] as? Object ?? [:]
      let kind = row["type"] as? String
      let provider = row["providerData"] as? Object ?? [:]
      var time: Any? = row["timestamp"]
      var id = row["id"] as? String ?? fallback
      var amount = 0
      var quota: Meter?
      switch client {
      case .agy:
        continue
      case .claude:
        // Third-party launchers may write records inside the native projects folder.
        if let entry = row["entrypoint"] as? String, !entry.isEmpty,
          ![
            "cli", "claude-desktop", "claude-code", "vscode", "jetbrains", "desktop",
            "claude-vscode",
          ].contains(entry.lowercased())
        {
          continue
        }
        guard kind == "assistant", let usage = msg["usage"] as? Object else { continue }
        id =
          msg["id"] as? String ?? row["requestId"] as? String ?? row["uuid"] as? String ?? fallback
        amount = sum(
          usage,
          [
            "input_tokens", "output_tokens", "cache_read_input_tokens",
            "cache_creation_input_tokens",
          ])
      case .work, .workAI, .buddy:
        guard
          kind == "function_call" || (kind == "message" && row["role"] as? String == "assistant")
        else { continue }
        let raw = provider["rawUsage"] as? Object ?? [:]
        let u = msg["usage"] as? Object ?? provider["usage"] as? Object ?? raw
        id = provider["messageId"] as? String ?? id
        amount =
          (u["total_tokens"] ?? u["totalTokens"]) as? Int
          ?? sum(u, ["input_tokens", "output_tokens"])
        if let q = raw["quota"] as? Object, let epoch = q["reset_at"] as? String,
          let seconds = Double(epoch)
        {
          quota = Meter(
            q["model"] as? String ?? client.rawValue, q["percent"] as? Double,
            Date(timeIntervalSince1970: seconds))
        }
      case .pi:
        guard msg["role"] as? String == "assistant" || kind == "compaction",
          let u = (msg["usage"] ?? row["usage"]) as? Object
        else { continue }
        id = file + "#" + id
        amount = u["totalTokens"] as? Int ?? sum(u, ["input", "output", "cacheRead", "cacheWrite"])
      case .atom:
        let event = row["event"] as? Object
        if let event, event["kind"] as? String != "usage" { continue }
        guard let u = (event ?? row)["usage"] as? Object else { continue }
        time = row["at"] ?? row["iso"] ?? row["ts"]
        id = file + "#" + (row["turn_id"] as? String ?? fallback)
        amount = sum(u, ["prompt", "completion"])
      case .deep:
        guard kind == "assistant/message", let data = row["data"] as? Object,
          let u = data["usage"] as? Object
        else { continue }
        time = row["time"]
        amount = sum(u, ["inputTokens", "outputTokens"])
        id = file + "#" + String(row["seq"] as? Int ?? start)
      case .open:
        guard row["role"] as? String == "assistant", let t = row["tokens"] as? Object else {
          continue
        }
        time = (row["time"] as? Object)?["created"]
        amount = openTokens(t)
      case .hermes: continue
      }
      guard amount > 0, let date = timestamp(time) else { continue }
      output.append(Sample(id: id, time: date, count: amount, quota: quota))
    }
    return output
  }

  private static func timestamp(_ raw: Any?) -> Date? {
    if let epoch = raw as? Double {
      return Date(timeIntervalSince1970: epoch > 1e11 ? epoch / 1000 : epoch)
    }
    return isoDate(raw as? String)
  }

  private static func sum(_ usage: Object, _ keys: [String]) -> Int {
    keys.reduce(0) { $0 + min(1_000_000_000_000, max(0, usage[$1] as? Int ?? 0)) }
  }

  private static func openTokens(_ t: Object) -> Int {
    sum(t, ["input", "output", "reasoning"]) + sum(t["cache"] as? Object ?? [:], ["read", "write"])
  }

  private static func database(_ url: URL, client: Client, start: Date, put: (Sample) -> Void)
    -> Bool
  {
    var db: OpaquePointer?
    defer { sqlite3_close(db) }
    guard sqlite3_open_v2(url.path, &db, SQLITE_OPEN_READONLY, nil) == SQLITE_OK else {
      return false
    }
    sqlite3_busy_timeout(db, 150)
    sqlite3_exec(db, "PRAGMA trusted_schema=OFF", nil, nil, nil)
    let hermes = client == .hermes
    let queries =
      hermes
      ? [
        "SELECT id,started_at,coalesce(input_tokens,0)+coalesce(output_tokens,0)+coalesce(cache_read_tokens,0)+coalesce(cache_write_tokens,0) FROM sessions WHERE started_at>=?"
      ]
      : [
        "SELECT id,time_created,json_extract(data,'$.tokens') FROM session_message WHERE time_created>=? AND type='assistant'",
        "SELECT id,time_created,json_extract(data,'$.tokens') FROM message WHERE time_created>=? AND json_extract(data,'$.role')='assistant'",
      ]
    var success = false
    for sql in queries {
      var stmt: OpaquePointer?
      defer { sqlite3_finalize(stmt) }
      guard sqlite3_prepare_v2(db, sql, -1, &stmt, nil) == SQLITE_OK else { continue }
      sqlite3_bind_double(stmt, 1, start.timeIntervalSince1970 * (hermes ? 1 : 1000))
      var rowCount = 0
      var status = sqlite3_step(stmt)
      while status == SQLITE_ROW {
        defer { status = sqlite3_step(stmt) }
        rowCount += 1
        guard let key = sqlite3_column_text(stmt, 0) else { continue }
        let date = Date(timeIntervalSince1970: sqlite3_column_double(stmt, 1) / (hermes ? 1 : 1000))
        var amount = 0
        if hermes {
          amount = Int(sqlite3_column_int64(stmt, 2))
        } else if let text = sqlite3_column_text(stmt, 2),
          let t = try? JSONSerialization.jsonObject(with: Data(String(cString: text).utf8))
            as? Object
        {
          amount = openTokens(t)
        }
        put(Sample(id: String(cString: key), time: date, count: amount))
      }
      if status == SQLITE_DONE {
        success = true
        if hermes || rowCount > 0 { break }
      }
    }
    return success
  }
}
