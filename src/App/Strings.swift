import Foundation

struct Strings {
  let locale: Locale
  private let bundle: Bundle
  private static func resources(_ language: String) -> Bundle {
    let directory = language + ".lproj"
    var candidates = [URL]()
    if let url = Bundle.main.resourceURL?.appending(path: directory) {
      candidates.append(url)
    }
    #if SWIFT_PACKAGE
      if let url = Bundle.module.resourceURL?.appending(path: directory) {
        candidates.append(url)
      }
      candidates.append(Bundle.module.bundleURL.appending(path: directory))
      if let url = Bundle.module.url(forResource: language, withExtension: "lproj") {
        candidates.append(url)
      }
    #endif
    for url in candidates {
      if let bundle = Bundle(url: url),
        bundle.localizedString(forKey: "Usage", value: "__missing__", table: nil) != "__missing__"
      {
        return bundle
      }
    }
    #if SWIFT_PACKAGE
      return Bundle.module
    #else
      return Bundle.main
    #endif
  }
  private static let english = resources("en")
  private static let chinese = resources("zh-Hans")
  init(_ locale: Locale) {
    self.locale = locale
    bundle = locale.language.languageCode?.identifier == "zh" ? Self.chinese : Self.english
  }
  func callAsFunction(_ key: String, _ values: String...) -> String {
    let format = bundle.localizedString(forKey: key, value: key, table: nil)
    return values.isEmpty || !format.contains("%@")
      ? format : String(format: format, locale: locale, arguments: values)
  }
}
