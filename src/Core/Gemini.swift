import Foundation

// Only use the current Gemini CLI session. Never exchange or write refresh credentials.
final class GoogleSession: NSObject, URLSessionTaskDelegate {
  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
    completionHandler: @escaping (URLRequest?) -> Void
  ) {
    completionHandler(nil)
  }
  static func parse(_ account: Object, _ quota: Object) -> Report {
    let tier = (account["paidTier"] ?? account["currentTier"]) as? Object
    let name = (tier?["name"] ?? tier?["id"]) as? String ?? "Gemini CLI"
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
    return Report(
      name, sorted, sorted.isEmpty ? "Gemini CLI returned no model quotas" : "", geminiCLI: true)
  }
  static func fetch() async -> Report {
    let file = FileManager.default.homeDirectoryForCurrentUser.appending(
      path: ".gemini/oauth_creds.json")
    guard let bytes = try? Data(contentsOf: file),
      let auth = try? JSONSerialization.jsonObject(with: bytes) as? Object,
      let token = auth["access_token"] as? String, !token.isEmpty,
      (auth["expiry_date"] as? Double ?? .infinity) > Date().timeIntervalSince1970 * 1000
    else { return Report("", [], "Run gemini to sign in again or install agy", geminiCLI: true) }
    let session = URLSession(
      configuration: .ephemeral, delegate: GoogleSession(), delegateQueue: nil)
    defer { session.invalidateAndCancel() }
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
      guard (response as? HTTPURLResponse)?.statusCode == 200,
        let result = try JSONSerialization.jsonObject(with: data) as? Object
      else { throw URLError(.badServerResponse) }
      return result
    }
    do {
      let account = try await post(
        "loadCodeAssist",
        [
          "metadata": [
            "ideType": "IDE_UNSPECIFIED", "platform": "PLATFORM_UNSPECIFIED",
            "pluginType": "GEMINI",
          ]
        ])
      guard let project = account["cloudaicompanionProject"] as? String else {
        return parse(account, [:])
      }
      let quota = try? await post("retrieveUserQuota", ["project": project])
      return parse(account, quota ?? [:])
    } catch { return Report("", [], "Check your network and Gemini CLI login", geminiCLI: true) }
  }
}
