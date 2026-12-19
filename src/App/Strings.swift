import Foundation

struct Strings {
  let locale: Locale
  private let bundle: Bundle
  private static func resources(_ language: String) -> Bundle {
    let directory = language + ".lproj"
    if let url = Bundle.main.resourceURL?.appending(path: directory),
      let bundle = Bundle(url: url)
    {
      return bundle
    }
    let module = Bundle.module
    guard let url = module.url(forResource: language, withExtension: "lproj") else { return module }
    return Bundle(url: url) ?? module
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
