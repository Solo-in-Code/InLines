// SPDX-License-Identifier: GPL-3.0-or-later
// Translations, from the table in i18n/ (generated into Resources/*.lproj/Localizable.strings).
//
// Texts are looked up by their English wording, written with Android-style placeholders as in
// the table: tr(english), trf(english, args…) and trn(one, other, count).
// i18n/make_strings.py --check fails when one of them has no translation.

import Foundation

/// The key Swift's .strings use for a table text: %@ for text and %lld for numbers, not numbered.
private func stringsKey(_ text: String) -> String {
    text.replacingOccurrences(of: #"%(\d+\$)?s"#, with: "%@", options: .regularExpression)
        .replacingOccurrences(of: #"%(\d+\$)?d"#, with: "%lld", options: .regularExpression)
}

/// The text in the app's language.
func tr(_ english: String) -> String {
    let key = stringsKey(english)
    return Bundle.main.localizedString(forKey: key, value: key, table: nil)
}

/// [tr], then fill the placeholders: strings for %s, integers for %d.
func trf(_ english: String, _ args: Any...) -> String {
    let format = tr(english)
    let values: [CVarArg] = args.map { a in
        switch a {
        case let i as Int: return Int64(i)
        case let i as Int64: return i
        case let i as UInt32: return Int64(i)
        case let i as UInt16: return Int64(i)
        case let i as UInt64: return Int64(i)
        default: return "\(a)" as NSString
        }
    }
    return String(format: format, locale: Locale.current, arguments: values)
}

/// "1 device" or "3 devices".
func trn(_ one: String, _ other: String, _ n: Int) -> String {
    // French and Brazilian Portuguese use the singular for 0 and 1.
    let lang = Bundle.main.preferredLocalizations.first ?? "en"
    let singular = (lang == "fr" || lang == "pt-BR") ? n <= 1 : n == 1
    return trf(singular ? one : other, n)
}

/// The language of InLines only (Settings → Language), as in SaveKey. Applies after a restart.
enum AppLanguage {
    /// The translations in the app (the .lproj folder names), in the order they are listed.
    static let supported = ["en", "de", "es", "fr", "it", "nb", "nn", "pt-BR", "pt-PT"]
    private static let key = "AppleLanguages"

    /// The language chosen for InLines only, or nil when it follows the system.
    static var chosen: String? {
        guard let id = Bundle.main.bundleIdentifier,
              let languages = UserDefaults.standard.persistentDomain(forName: id)?[key] as? [String],
              let first = languages.first else { return nil }
        return match(first)
    }

    static func choose(_ code: String?) {
        if let code {
            UserDefaults.standard.set([code], forKey: key)
        } else {
            UserDefaults.standard.removeObject(forKey: key)
        }
    }

    /// Maps a language ID such as "pt-PT", "de-CH" or "nb-NO" to one of `supported`.
    static func match(_ id: String) -> String? {
        if supported.contains(id) { return id }
        let parts = id.split(whereSeparator: { $0 == "-" || $0 == "_" }).map(String.init)
        let language = parts.first ?? id
        if language == "pt" {
            let region = parts.dropFirst().first { $0.count == 2 }?.uppercased()
            return region == nil || region == "BR" ? "pt-BR" : "pt-PT"
        }
        if language == "no" { return "nb" }
        return supported.contains(language) ? language : nil
    }

    /// The language's name in that language, e.g. "Deutsch" or "Português (Brasil)".
    static func displayName(_ code: String) -> String {
        let name = Locale(identifier: code).localizedString(forIdentifier: code) ?? code
        return name.prefix(1).uppercased() + name.dropFirst()
    }
}
