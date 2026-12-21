import Foundation

// Only use the current Gemini CLI session. Never exchange or write refresh credentials.
final class GoogleSession: NSObject, URLSessionTaskDelegate {
  private enum SessionError: Error {
    case unauthorized
    case badResponse
  }

  private struct CachedAccount: Sendable {
    let token: String
    let plan: String
    let project: String
  }

  private actor AccountCache {
    var entry: CachedAccount?
    func get(token: String) -> CachedAccount? {
      entry?.token == token ? entry : nil
    }
    func set(_ value: CachedAccount?) {
      entry = value
    }
  }

  private static let accountCache = AccountCache()
  private static let sharedDelegate = GoogleSession()
  private static let session: URLSession = {
    let config = URLSessionConfiguration.ephemeral
    config.timeoutIntervalForRequest = 12
    config.timeoutIntervalForResource = 20
    return URLSession(configuration: config, delegate: sharedDelegate, delegateQueue: nil)
  }()

  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
    completionHandler: @escaping (URLRequest?) -> Void
  ) {
    completionHandler(nil)
  }

  static func parse(_ account: Object, _ quota: Object) -> Report {
    parseQuota(plan: planName(from: account), quota: quota)
  }

  static func planName(from account: Object) -> String {
    let tier = (account["paidTier"] ?? account["currentTier"]) as? Object
    let rawName = (tier?["name"] ?? tier?["id"]) as? String
    return Report.normalizedTier(rawName)
  }

  static func parseQuota(plan: String, quota: Object) -> Report {
    var models = [String: Meter]()
    for bucket in quota["buckets"] as? [Object] ?? [] {
      guard let model = bucket["modelId"] as? String, model.hasPrefix("gemini-"),
        let fraction = bucket["remainingFraction"] as? Double
      else { continue }
      let label = String(model.dropFirst(7))
      if let meter = Meter(label, (1 - fraction) * 100, isoDate(bucket["resetTime"] as? String)),
        meter.used > (models[label]?.used ?? -1)
      {
        models[label] = meter
      }
    }
    let sorted = models.values.sorted {
      $0.used == $1.used ? $0.label < $1.label : $0.used > $1.used
    }
    return Report(plan, sorted, status: sorted.isEmpty ? .noQuota : .ready)
  }

  static func fetch() async -> Report {
    let file = FileManager.default.homeDirectoryForCurrentUser.appending(
      path: ".gemini/oauth_creds.json")
    guard let bytes = try? Data(contentsOf: file),
      let auth = try? JSONSerialization.jsonObject(with: bytes) as? Object,
      let token = auth["access_token"] as? String, !token.isEmpty,
      (auth["expiry_date"] as? Double ?? .infinity) > Date().timeIntervalSince1970 * 1000
    else { return Report(status: .needsLogin) }
    func post(_ action: String, _ body: Object) async throws -> Object {
      guard let url = URL(string: "https://cloudcode-pa.googleapis.com/v1internal:" + action) else {
        throw URLError(.badURL)
      }
      var request = URLRequest(url: url, timeoutInterval: 12)
      request.httpMethod = "POST"
      request.setValue("Bearer " + token, forHTTPHeaderField: "Authorization")
      request.setValue("application/json", forHTTPHeaderField: "Content-Type")
      request.httpBody = try JSONSerialization.data(withJSONObject: body)
      let (data, response) = try await session.data(for: request)
      guard let http = response as? HTTPURLResponse else { throw SessionError.badResponse }
      if http.statusCode == 401 || http.statusCode == 403 {
        throw SessionError.unauthorized
      }
      guard http.statusCode == 200,
        let result = try JSONSerialization.jsonObject(with: data) as? Object
      else { throw SessionError.badResponse }
      return result
    }
    do {
      if let cached = await accountCache.get(token: token) {
        do {
          let quota = try await post("retrieveUserQuota", ["project": cached.project])
          return parseQuota(plan: cached.plan, quota: quota)
        } catch SessionError.unauthorized {
          await accountCache.set(nil)
          return Report(status: .needsLogin)
        } catch is URLError {
          return Report(status: .networkError)
        } catch {
          await accountCache.set(nil)
        }
      }
      let account = try await post(
        "loadCodeAssist",
        [
          "metadata": [
            "ideType": "IDE_UNSPECIFIED", "platform": "PLATFORM_UNSPECIFIED",
            "pluginType": "GEMINI",
          ]
        ])
      let plan = planName(from: account)
      guard let project = account["cloudaicompanionProject"] as? String else {
        return parseQuota(plan: plan, quota: [:])
      }
      await accountCache.set(CachedAccount(token: token, plan: plan, project: project))
      let quota = try await post("retrieveUserQuota", ["project": project])
      return parseQuota(plan: plan, quota: quota)
    } catch SessionError.unauthorized {
      await accountCache.set(nil)
      return Report(status: .needsLogin)
    } catch {
      return Report(status: .networkError)
    }
  }
}
