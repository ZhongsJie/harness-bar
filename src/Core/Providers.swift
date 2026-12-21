import Darwin
import Foundation

typealias Object = [String: Any]

public struct Meter: Identifiable {
  public var id: String { label }
  public let label: String
  public let used: Double
  public let reset: Date?
  init?(_ label: String, _ value: Double?, _ reset: Date?) {
    guard let value, (0...100).contains(value) else { return nil }
    self.label = label
    used = value
    self.reset = reset
  }
}
public struct Report {
  let missingCLI: Bool
  public let geminiCLI: Bool
  public let plan: String
  public let meters: [Meter]
  public let note: String
  public init(
    _ plan: String = "", _ meters: [Meter] = [], _ note: String = "", geminiCLI: Bool = false,
    missingCLI: Bool = false
  ) {
    self.missingCLI = missingCLI
    self.geminiCLI = geminiCLI
    self.plan = plan
    self.meters = meters
    self.note = note
  }
  static func codex(_ account: Object, _ limits: Object) -> Self {
    let plan = (limits["planType"] as? String ?? account["planType"] as? String ?? "").capitalized
    let meters = ["primary", "secondary"].compactMap { key -> Meter? in
      guard let w = limits[key] as? Object,
        let minutes = (w["windowDurationMins"] as? NSNumber)?.intValue
      else {
        return nil
      }
      let label = minutes == 10080 ? "Weekly" : minutes % 60 == 0 ? "\(minutes/60)h" : "\(minutes)m"
      return Meter(
        label, (w["usedPercent"] as? NSNumber)?.doubleValue,
        ((w["resetsAt"] as? NSNumber)?.doubleValue).map(Date.init(timeIntervalSince1970:)))
    }
    return Self(
      plan, meters, meters.isEmpty ? "No quota available. Sign in to Codex with ChatGPT." : "")
  }
  static func google(_ data: Object) -> Self {
    let groups = data["groups"] as? [Object] ?? []
    let meters = groups.filter {
      ($0["name"] as? String)?.localizedCaseInsensitiveContains("Gemini") == true
    }.flatMap { $0["buckets"] as? [Object] ?? [] }.compactMap { b -> Meter? in
      guard let fraction = b["remaining_fraction"] as? Double, let window = b["window"] as? String
      else { return nil }
      let label =
        window == "weekly"
        ? "Weekly" : window.contains("5") || window.contains("five") ? "5h" : window
      return Meter(label, (1 - fraction) * 100, isoDate(b["reset_time"] as? String))
    }.sorted { $0.label < $1.label }
    return Self(
      data["tier"] as? String ?? "Antigravity", meters,
      meters.isEmpty ? "Gemini quota unavailable" : "")
  }
}
func isoDate(_ value: String?) -> Date? {
  guard let value else { return nil }
  return (try? Date(value, strategy: .iso8601))
    ?? (try? Date(value, strategy: .iso8601.time(includingFractionalSeconds: true)))
}

public enum Agent: String, CaseIterable, Identifiable {
  case codex = "Codex"
  case gemini = "Gemini"
  public var id: String { rawValue }
  public var command: String { self == .codex ? "codex" : "agy" }
  public func fetch(preferGeminiCLI: Bool = false) async -> Report {
    if self == .gemini && preferGeminiCLI {
      let preferred = await GoogleSession.fetch()
      guard preferred.meters.isEmpty else { return preferred }
      let alternative = await Task.detached(priority: .utility) { self.readCLI() }.value
      return alternative.meters.isEmpty ? preferred : alternative
    }
    let report = await Task.detached(priority: .utility) { self.readCLI() }.value
    if self == .gemini && report.meters.isEmpty {
      let alternative = await GoogleSession.fetch()
      if !alternative.plan.isEmpty || report.missingCLI { return alternative }
    }
    return report
  }
  // Quota responses are small. Bound memory if a CLI emits unexpected diagnostics.
  static let outputLimit = 8 * 1024 * 1024
  static func boundedOutput(_ handle: FileHandle, limit: Int = outputLimit) throws -> Data {
    var data = Data()
    while let chunk = try handle.read(upToCount: 65536), !chunk.isEmpty {
      guard chunk.count <= limit - data.count else { throw CocoaError(.fileReadTooLarge) }
      data.append(chunk)
    }
    return data
  }

  private func readCLI() -> Report {
    let home = FileManager.default.homeDirectoryForCurrentUser.path
    let paths = [
      "/opt/homebrew/bin", "/usr/local/bin", home + "/.local/bin", home + "/.npm-global/bin",
      home + "/.bun/bin", "/Applications/Codex.app/Contents/Resources", "/usr/bin", "/bin",
    ]
    guard
      let file = paths.map({ $0 + "/" + command }).first(
        where: FileManager.default.isExecutableFile)
    else { return Report("", [], "%@ not found · Expand for setup", missingCLI: true) }
    let process = Process()
    let input = Pipe()
    let output = Pipe()
    _ = fcntl(input.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1)
    process.executableURL = URL(fileURLWithPath: file)
    process.currentDirectoryURL = URL(fileURLWithPath: home)
    process.environment = ProcessInfo.processInfo.environment.merging([
      "PATH": paths.joined(separator: ":"), "LANG": "en_US.UTF-8",
    ]) { _, new in new }
    process.arguments = self == .codex ? ["app-server"] : ["usage", "--json"]
    process.standardInput = input
    process.standardOutput = output
    process.standardError = FileHandle.nullDevice
    do {
      try process.run()
      let lock = NSLock()
      var finished = false
      let stop = {
        lock.lock()
        let shouldTerminate = !finished && process.isRunning
        finished = true
        lock.unlock()
        if shouldTerminate { process.terminate() }
      }
      defer {
        try? input.fileHandleForWriting.close()
        try? output.fileHandleForReading.close()
        stop()
      }
      let timeout = DispatchWorkItem { stop() }
      DispatchQueue.global().asyncAfter(deadline: .now() + 25, execute: timeout)
      defer { timeout.cancel() }
      if self == .gemini {
        let body = try Self.boundedOutput(output.fileHandleForReading)
        let root = try JSONSerialization.jsonObject(with: body) as? Object
        if let cmd = root?["command"] as? Object, let data = cmd["data"] as? Object {
          return .google(data)
        }
      } else {
        func send(_ method: String, _ id: Int?, _ params: Object = [:]) throws {
          var request: Object = ["method": method, "params": params]
          request["id"] = id
          try input.fileHandleForWriting.write(
            contentsOf: JSONSerialization.data(withJSONObject: request) + Data([10]))
        }
        try send("initialize", 1, ["clientInfo": ["name": "harness_bar", "version": "1.0.0"]])
        var account: Object?
        var limits: Object?
        var buf = Data()
        var chunk = [UInt8](repeating: 0, count: 4096)
        let fd = output.fileHandleForReading.fileDescriptor
        while true {
          let count = Darwin.read(fd, &chunk, chunk.count)
          if count == 0 { break }
          if count < 0 {
            if errno == EINTR { continue }
            throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
          }
          guard count <= Self.outputLimit - buf.count else {
            throw CocoaError(.fileReadTooLarge)
          }
          buf.append(chunk, count: count)
          while let end = buf.firstIndex(of: 10) {
            let line = buf[..<end]
            buf.removeSubrange(...end)
            guard let object = try? JSONSerialization.jsonObject(with: line) as? Object,
              let id = object["id"] as? Int
            else { continue }
            let result = object["result"] as? Object
            switch id {
            case 1:
              try send("initialized", nil)
              try send("account/read", 2, ["refreshToken": false])
              try send("account/rateLimits/read", 3)
            case 2: account = result?["account"] as? Object ?? [:]
            case 3: limits = result?["rateLimits"] as? Object ?? [:]
            default: break
            }
            if let account, let limits { return .codex(account, limits) }
          }
        }
      }
    } catch { return Report("", [], "Cannot read %@ · Check version and sign-in") }
    return Report("", [], "Check your network or run %@ login")
  }
}
