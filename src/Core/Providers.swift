import Darwin
import Foundation

typealias Object = [String: Any]

public struct Meter: Identifiable, Sendable {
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

public struct Report: Sendable {
  public enum Status: Equatable, Sendable {
    case ready
    case missingCLI
    case needsLogin
    case noQuota
    case unreadable
    case networkError
  }

  public let status: Status
  public let plan: String
  public let meters: [Meter]
  public var missingCLI: Bool { status == .missingCLI }
  public var needsLogin: Bool { status == .needsLogin }

  public init(_ plan: String = "", _ meters: [Meter] = [], status: Status? = nil) {
    self.plan = plan
    self.meters = meters
    self.status = status ?? (meters.isEmpty ? .noQuota : .ready)
  }

  static func normalizedTier(_ raw: String?) -> String {
    guard let raw else { return "" }
    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !trimmed.isEmpty else { return "" }
    let lower = trimmed.lowercased()
    if lower == "antigravity" || lower == "gemini cli" || lower == "gemini" { return "" }
    if lower.contains("ultra") { return "Ultra" }
    if lower.contains("pro") { return "Pro" }
    if lower.contains("plus") { return "Plus" }
    if lower.contains("enterprise") { return "Enterprise" }
    if lower.contains("business") { return "Business" }
    if lower.contains("team") { return "Team" }
    if lower.contains("standard") { return "Standard" }
    if lower.contains("free") { return "Free" }
    return trimmed.capitalized
  }

  static func codex(_ account: Object, _ limits: Object) -> Self {
    let raw = limits["planType"] as? String ?? account["planType"] as? String
    let plan = normalizedTier(raw)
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
    return Self(plan, meters, status: meters.isEmpty ? .needsLogin : .ready)
  }

  static func codexWham(_ data: Object) -> Self? {
    guard let rateLimit = data["rate_limit"] as? Object else { return nil }
    let plan = normalizedTier(data["plan_type"] as? String)
    let meters = ["primary_window", "secondary_window"].compactMap { key -> Meter? in
      guard let w = rateLimit[key] as? Object,
        let seconds = (w["limit_window_seconds"] as? NSNumber)?.intValue, seconds > 0
      else { return nil }
      let minutes = max(1, seconds / 60)
      let label =
        minutes == 10080 ? "Weekly" : minutes % 60 == 0 ? "\(minutes / 60)h" : "\(minutes)m"
      return Meter(
        label, (w["used_percent"] as? NSNumber)?.doubleValue,
        ((w["reset_at"] as? NSNumber)?.doubleValue).map(Date.init(timeIntervalSince1970:)))
    }
    guard !meters.isEmpty else { return nil }
    return Self(plan, meters, status: .ready)
  }

  static func google(_ data: Object) -> Self {
    let groups = data["groups"] as? [Object] ?? []
    var deduped = [String: Meter]()
    for group in groups
    where (group["name"] as? String)?.localizedCaseInsensitiveContains("Gemini") == true {
      for b in group["buckets"] as? [Object] ?? [] {
        guard let fraction = (b["remaining_fraction"] as? NSNumber)?.doubleValue,
          let rawWindow = b["window"] as? String
        else { continue }
        let window = rawWindow.lowercased()
        let label =
          window == "weekly"
          ? "Weekly" : window.contains("5") || window.contains("five") ? "5h" : rawWindow
        if let meter = Meter(label, (1 - fraction) * 100, isoDate(b["reset_time"] as? String)),
          meter.used > (deduped[label]?.used ?? -1)
        {
          deduped[label] = meter
        }
      }
    }
    let meters = deduped.values.sorted { $0.label < $1.label }
    let rawTier: String? =
      (data["tier"] as? String)
      ?? ((data["tier"] as? Object)?["name"] as? String)
      ?? ((data["tier"] as? Object)?["id"] as? String)
      ?? (data["plan"] as? String)
      ?? (data["subscription_tier"] as? String)
    let plan = normalizedTier(rawTier)
    return Self(plan, meters, status: meters.isEmpty ? .noQuota : .ready)
  }

  static func antigravity(_ stdout: Data, stderr: Data = Data()) -> Self {
    if let root = try? JSONSerialization.jsonObject(with: stdout) as? Object {
      if let cmd = root["command"] as? Object, let data = cmd["data"] as? Object {
        return .google(data)
      }
    }
    if looksLikeAuthError(stdout) || looksLikeAuthError(stderr) {
      return Self(status: .needsLogin)
    }
    if looksLikeNetworkError(stdout) || looksLikeNetworkError(stderr) {
      return Self(status: .networkError)
    }
    return Self(status: .unreadable)
  }

  static func classifyRPCError(_ error: Any) -> Status {
    let message: String
    if let dict = error as? Object {
      message = [dict["message"] as? String, dict["data"] as? String]
        .compactMap { $0 }.joined(separator: " ")
    } else if let text = error as? String {
      message = text
    } else {
      message = ""
    }
    let data = Data(message.utf8)
    if looksLikeAuthError(data) { return .needsLogin }
    if looksLikeNetworkError(data) { return .networkError }
    return .unreadable
  }

  private static func looksLikeNetworkError(_ data: Data) -> Bool {
    guard !data.isEmpty, let text = String(data: data, encoding: .utf8)?.lowercased() else {
      return false
    }
    let markers = [
      "i/o timeout", "timeout", "timed out", "connection refused", "connection reset",
      "network is unreachable", "no such host", "temporary failure", "tls handshake",
      "dns lookup", "unexpected eof",
    ]
    return markers.contains { text.contains($0) }
  }

  private static func looksLikeAuthError(_ data: Data) -> Bool {
    guard !data.isEmpty, let text = String(data: data, encoding: .utf8)?.lowercased() else {
      return false
    }
    let markers = [
      "agy login", "please login", "please sign in", "not logged in", "not signed in",
      "unauthenticated", "not authenticated", "unauthorized", "invalid_grant",
      "auth required", "authentication required",
    ]
    return markers.contains { text.contains($0) }
  }
}

func isoDate(_ value: String?) -> Date? {
  guard let value, !value.isEmpty else { return nil }
  if value.contains(".") {
    return (try? Date(value, strategy: .iso8601.time(includingFractionalSeconds: true)))
      ?? (try? Date(value, strategy: .iso8601))
  }
  return try? Date(value, strategy: .iso8601)
}

public enum Agent: String, CaseIterable, Identifiable, Sendable {
  case codex = "Codex"
  case antigravity = "Antigravity"
  case gemini = "Gemini"
  // Gemini CLI is temporarily hidden from the UI while keeping the integration intact.
  public static let visible: [Agent] = [.codex, .antigravity]
  public var id: String { rawValue }
  public var command: String {
    switch self {
    case .codex: return "codex"
    case .antigravity: return "agy"
    case .gemini: return "gemini"
    }
  }
  public var loginCommand: String {
    switch self {
    case .codex: return "codex login"
    case .antigravity: return "agy login"
    case .gemini: return "gemini"
    }
  }
  public static var cliSearchPaths: [String] {
    let home = FileManager.default.homeDirectoryForCurrentUser.path
    return [
      "/opt/homebrew/bin", "/usr/local/bin", home + "/.local/bin", home + "/.npm-global/bin",
      home + "/.bun/bin", "/Applications/Codex.app/Contents/Resources", "/usr/bin", "/bin",
    ]
  }
  public func fetch() async -> Report {
    if self == .gemini {
      return await GoogleSession.fetch()
    }
    if self == .codex {
      switch await CodexSession.fetch() {
      case .report(let report): return report
      case .networkError: return Report(status: .networkError)
      case .fallbackToCLI: break
      }
    }
    return await LogScan.runBlocking { self.readCLI() }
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

  static func drainPrefix(_ handle: FileHandle, limit: Int) -> Data {
    var data = Data()
    while let chunk = try? handle.read(upToCount: 65536), !chunk.isEmpty {
      if data.count < limit {
        data.append(chunk.prefix(limit - data.count))
      }
    }
    return data
  }

  static func terminateProcess(_ process: Process) {
    guard process.isRunning else { return }
    process.terminate()
    let deadline = Date().addingTimeInterval(0.2)
    while process.isRunning && Date() < deadline {
      Thread.sleep(forTimeInterval: 0.01)
    }
    if process.isRunning {
      kill(process.processIdentifier, SIGKILL)
    }
  }

  static func terminateAndReap(_ process: Process) {
    terminateProcess(process)
    process.waitUntilExit()
  }

  private func readCLI() -> Report {
    let home = FileManager.default.homeDirectoryForCurrentUser.path
    let paths = Self.cliSearchPaths
    guard
      let file = paths.map({ $0 + "/" + command }).first(
        where: FileManager.default.isExecutableFile)
    else { return Report(status: .missingCLI) }
    let process = Process()
    let input = Pipe()
    let output = Pipe()
    let errorPipe = self == .antigravity ? Pipe() : nil
    _ = fcntl(input.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1)
    process.executableURL = URL(fileURLWithPath: file)
    process.currentDirectoryURL = URL(fileURLWithPath: home)
    process.environment = ProcessInfo.processInfo.environment.merging([
      "PATH": paths.joined(separator: ":"), "LANG": "en_US.UTF-8",
    ]) { _, new in new }
    process.arguments = self == .codex ? ["app-server"] : ["usage", "--json"]
    process.standardInput = input
    process.standardOutput = output
    process.standardError = errorPipe ?? FileHandle.nullDevice
    let lock = NSLock()
    var finished = false
    var timedOut = false
    do {
      try process.run()
      let timeout = DispatchWorkItem {
        lock.lock()
        let shouldKill = !finished && process.isRunning
        if shouldKill {
          timedOut = true
          finished = true
        }
        lock.unlock()
        if shouldKill {
          Self.terminateProcess(process)
        }
      }
      DispatchQueue.global().asyncAfter(deadline: .now() + 25, execute: timeout)
      var stderrData = Data()
      let stderrGroup = DispatchGroup()
      defer {
        timeout.cancel()
        lock.lock()
        finished = true
        lock.unlock()
        try? input.fileHandleForWriting.close()
        try? output.fileHandleForReading.close()
        DispatchQueue.global(qos: .utility).async {
          Self.terminateAndReap(process)
          stderrGroup.wait()
          try? errorPipe?.fileHandleForReading.close()
        }
      }
      if self == .antigravity {
        if let errorHandle = errorPipe?.fileHandleForReading {
          stderrGroup.enter()
          DispatchQueue.global(qos: .utility).async {
            defer { stderrGroup.leave() }
            stderrData = Self.drainPrefix(errorHandle, limit: 64 * 1024)
          }
        }
        let body = try Self.boundedOutput(output.fileHandleForReading)
        stderrGroup.wait()
        lock.lock()
        let wasTimeout = timedOut
        lock.unlock()
        if wasTimeout { return Report(status: .networkError) }
        return .antigravity(body, stderr: stderrData)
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
            if let rpcError = object["error"], !(rpcError is NSNull) {
              return Report(status: Report.classifyRPCError(rpcError))
            }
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
      lock.lock()
      let wasTimeout = timedOut
      lock.unlock()
      return Report(status: wasTimeout ? .networkError : .unreadable)
    } catch {
      lock.lock()
      let wasTimeout = timedOut
      lock.unlock()
      return Report(status: wasTimeout ? .networkError : .unreadable)
    }
  }
}

// Fast direct HTTP path for Codex using local OAuth credentials, falling back to CLI on any miss.
final class CodexSession: NSObject, URLSessionTaskDelegate {
  private static let sharedDelegate = CodexSession()
  private static let session: URLSession = {
    let config = URLSessionConfiguration.ephemeral
    config.timeoutIntervalForRequest = 10
    config.timeoutIntervalForResource = 15
    return URLSession(configuration: config, delegate: sharedDelegate, delegateQueue: nil)
  }()

  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
    completionHandler: @escaping (URLRequest?) -> Void
  ) {
    completionHandler(nil)
  }

  static func credentials(from data: Data) -> (token: String, accountId: String?)? {
    guard let root = try? JSONSerialization.jsonObject(with: data) as? Object else { return nil }
    let tokens = root["tokens"] as? Object
    guard let token = (tokens?["access_token"] ?? root["access_token"]) as? String, !token.isEmpty
    else { return nil }
    let accountId = (tokens?["account_id"] ?? root["account_id"]) as? String
    return (token, accountId?.isEmpty == false ? accountId : nil)
  }

  enum FetchOutcome: Sendable {
    case report(Report)
    case networkError
    case fallbackToCLI
  }

  static func fetch() async -> FetchOutcome {
    let codexHome: URL
    if let custom = ProcessInfo.processInfo.environment["CODEX_HOME"], !custom.isEmpty {
      codexHome = URL(fileURLWithPath: custom)
    } else {
      codexHome = FileManager.default.homeDirectoryForCurrentUser.appending(path: ".codex")
    }
    let authFile = codexHome.appending(path: "auth.json")
    guard let bytes = try? Data(contentsOf: authFile),
      let creds = credentials(from: bytes),
      let url = URL(string: "https://chatgpt.com/backend-api/wham/usage")
    else { return .fallbackToCLI }
    var request = URLRequest(url: url, timeoutInterval: 10)
    request.httpMethod = "GET"
    request.setValue("Bearer " + creds.token, forHTTPHeaderField: "Authorization")
    request.setValue("application/json", forHTTPHeaderField: "Accept")
    if let accountId = creds.accountId {
      request.setValue(accountId, forHTTPHeaderField: "ChatGPT-Account-Id")
    }
    do {
      let (data, response) = try await session.data(for: request)
      guard (response as? HTTPURLResponse)?.statusCode == 200,
        let object = try JSONSerialization.jsonObject(with: data) as? Object,
        let report = Report.codexWham(object)
      else { return .fallbackToCLI }
      return .report(report)
    } catch is URLError {
      return .networkError
    } catch {
      return .fallbackToCLI
    }
  }
}
