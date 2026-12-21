import Foundation

enum LogScan {
  // Offload synchronous file I/O, SQLite queries, and process waits off the cooperative pool.
  static func runBlocking<T: Sendable>(_ work: @escaping @Sendable () -> T) async -> T {
    await withCheckedContinuation { continuation in
      DispatchQueue.global(qos: .utility).async {
        continuation.resume(returning: work())
      }
    }
  }

  // Antigravity stores tool artifacts alongside its transcripts. Only descend
  // into logs inside generated folders, without following directory symlinks.
  static func isTranscript(_ file: URL, in files: FileManager.DirectoryEnumerator) -> Bool {
    let path = file.path
    if path.hasSuffix("/.system_generated/logs/transcript.jsonl") { return true }
    if file.hasDirectoryPath, path.contains("/.system_generated/"),
      !path.hasSuffix("/.system_generated/logs")
    {
      files.skipDescendants()
    }
    return false
  }

  static func lineEnd(in bytes: Data, from offset: Int) -> Int {
    precondition(bytes.indices.contains(offset) || offset == bytes.endIndex)
    return bytes.withUnsafeBytes { (raw: UnsafeRawBufferPointer) in
      let index = offset - bytes.startIndex
      guard let base = raw.baseAddress,
        let match = memchr(base.advanced(by: index), 10, raw.count - index)
      else { return bytes.endIndex }
      return bytes.startIndex + base.distance(to: UnsafeRawPointer(match))
    }
  }
}

struct AntigravityScanResult: Sendable {
  let exists: Bool
  let incomplete: Bool
  let gemini: History
  let other: History
}

// Single-pass scanner & cache for `.gemini/antigravity-cli/brain` shared by Ledger and LocalLedger.
actor AntigravityScanner {
  static let shared = AntigravityScanner()

  private struct Entry: Sendable {
    let modified: Date
    let size: Int
    let timeZone: String
    let gemini: [Date: Int]
    let other: [Date: Int]
  }

  private struct ScanKey: Hashable, Sendable {
    let rootPath: String
    let dayStart: Date
    let timeZone: String
  }

  private var cache: [URL: Entry] = [:]
  private var inFlight: [ScanKey: Task<AntigravityScanResult, Never>] = [:]

  func read(home: URL, now: Date) async -> AntigravityScanResult {
    let calendar = Calendar.current
    let today = calendar.startOfDay(for: now)
    let tz = TimeZone.current.identifier
    let root = home.appending(path: ".gemini/antigravity-cli/brain").standardizedFileURL
    let key = ScanKey(rootPath: root.path, dayStart: today, timeZone: tz)
    if let existing = inFlight[key] {
      return await existing.value
    }
    let snapshot = cache
    let task = Task { () -> AntigravityScanResult in
      let (result, updatedCache) = await LogScan.runBlocking {
        Self.scan(root: root, now: now, today: today, timeZone: tz, cached: snapshot)
      }
      self.mergeCache(updatedCache, under: root.path)
      return result
    }
    inFlight[key] = task
    let result = await task.value
    inFlight[key] = nil
    return result
  }

  private func mergeCache(_ updated: [URL: Entry], under rootPath: String) {
    let prefix = rootPath.hasSuffix("/") ? rootPath : rootPath + "/"
    cache = cache.filter { !$0.key.path.hasPrefix(prefix) }
    for (url, entry) in updated {
      cache[url] = entry
    }
  }

  private static func scan(
    root: URL, now: Date, today: Date, timeZone: String, cached: [URL: Entry]
  ) -> (AntigravityScanResult, [URL: Entry]) {
    let fm = FileManager.default
    let calendar = Calendar.current
    let start = calendar.date(byAdding: .day, value: -6, to: today) ?? now
    guard fm.fileExists(atPath: root.path) else {
      return (
        AntigravityScanResult(
          exists: false, incomplete: false,
          gemini: History(referenceDay: today), other: History(referenceDay: today)),
        [:]
      )
    }
    let keys: Set<URLResourceKey> = [
      .contentModificationDateKey, .fileSizeKey, .isRegularFileKey, .isSymbolicLinkKey,
    ]
    var incomplete = false
    var next = [URL: Entry]()
    var geminiHistory = History(referenceDay: today)
    var otherHistory = History(referenceDay: today)
    if let files = fm.enumerator(
      at: root, includingPropertiesForKeys: Array(keys),
      errorHandler: { _, _ in
        incomplete = true
        return true
      })
    {
      for case let file as URL in files {
        guard LogScan.isTranscript(file, in: files) else { continue }
        guard let meta = try? file.resourceValues(forKeys: keys), meta.isRegularFile == true,
          meta.isSymbolicLink != true, let modified = meta.contentModificationDate,
          modified >= start, let size = meta.fileSize, size > 0
        else { continue }
        let entry: Entry
        if let hit = cached[file], hit.modified == modified, hit.size == size,
          hit.timeZone == timeZone
        {
          entry = hit
        } else if let bytes = try? Data(contentsOf: file, options: .mappedIfSafe) {
          let parsed = autoreleasepool { Self.parseTranscript(bytes) }
          entry = Entry(
            modified: modified, size: size, timeZone: timeZone, gemini: parsed.gemini,
            other: parsed.other)
        } else {
          incomplete = true
          continue
        }
        next[file] = entry
        for (date, value) in entry.gemini where date >= start && date <= now {
          geminiHistory.days[date, default: 0] += value
        }
        for (date, value) in entry.other where date >= start && date <= now {
          otherHistory.days[date, default: 0] += value
        }
      }
    } else {
      incomplete = true
    }
    return (
      AntigravityScanResult(
        exists: true, incomplete: incomplete, gemini: geminiHistory, other: otherHistory),
      next
    )
  }

  static func parseTranscript(_ bytes: Data) -> (gemini: [Date: Int], other: [Date: Int]) {
    let calendar = Calendar.current
    let marker = Data("input_tokens".utf8)
    var geminiSteps = [Int: (Date, Int)]()
    var otherSteps = [Int: (Date, Int)]()
    var start = bytes.startIndex
    while start < bytes.endIndex {
      let end = LogScan.lineEnd(in: bytes, from: start)
      let line = bytes[start..<end]
      start = end + 1
      guard line.range(of: marker) != nil,
        let row = try? JSONSerialization.jsonObject(with: line) as? Object,
        let model = (row["model"] as? String)?.lowercased(),
        let index = row["step_index"] as? Int,
        let time = isoDate((row["created_at"] ?? row["timestamp"]) as? String)
      else { continue }
      let input = min(1_000_000_000_000, max(0, row["input_tokens"] as? Int ?? 0))
      let output = min(1_000_000_000_000, max(0, row["output_tokens"] as? Int ?? 0))
      let amount = input + output
      guard amount > 0 else { continue }
      let day = calendar.startOfDay(for: time)
      if model.contains("gemini") {
        if (geminiSteps[index]?.1 ?? 0) < amount { geminiSteps[index] = (day, amount) }
      } else if model.contains("claude") || model.contains("gpt") {
        if (otherSteps[index]?.1 ?? 0) < amount { otherSteps[index] = (day, amount) }
      }
    }
    var gemini = [Date: Int]()
    for (day, value) in geminiSteps.values { gemini[day, default: 0] += value }
    var other = [Date: Int]()
    for (day, value) in otherSteps.values { other[day, default: 0] += value }
    return (gemini, other)
  }
}
