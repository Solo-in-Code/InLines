// SPDX-License-Identifier: GPL-3.0-or-later
// In Lines — Keychain-backed secret storage.
//
// The core's two secrets (identity seed, storage key) and the security-scoped
// bookmarks for user-chosen folders live in the Keychain, never in
// UserDefaults or plain files (Sushitrain audit, observation L5).
// Items are device-only (not synchronized, not in backups) and available
// after the first unlock, so background sync works.

import Foundation
import Security

enum Keychain {
    static let coreService = "app.inlines.core"
    static let bookmarkService = "app.inlines.bookmarks"

    private static func baseQuery(service: String, account: String?) -> [String: Any] {
        var q: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrSynchronizable as String: kCFBooleanFalse as Any,
        ]
        if let account { q[kSecAttrAccount as String] = account }
        #if os(macOS)
        if useDataProtection { q[kSecUseDataProtectionKeychain as String] = true }
        #endif
        return q
    }

    #if os(macOS)
    /// The data-protection keychain needs a signed app with a team. Ad-hoc
    /// signed "free" builds fall back to the login keychain.
    nonisolated(unsafe) static var useDataProtection = true
    #endif

    static func read(service: String, account: String) -> Data? {
        var q = baseQuery(service: service, account: account)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        let status = SecItemCopyMatching(q as CFDictionary, &out)
        #if os(macOS)
        if status == errSecMissingEntitlement && useDataProtection {
            useDataProtection = false
            return read(service: service, account: account)
        }
        #endif
        return status == errSecSuccess ? out as? Data : nil
    }

    @discardableResult
    static func write(service: String, account: String, data: Data) -> Bool {
        let q = baseQuery(service: service, account: account)
        let attrs: [String: Any] = [
            kSecValueData as String: data,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        var status = SecItemUpdate(q as CFDictionary, attrs as CFDictionary)
        if status == errSecItemNotFound {
            var add = q
            add.merge(attrs) { $1 }
            status = SecItemAdd(add as CFDictionary, nil)
        }
        #if os(macOS)
        if status == errSecMissingEntitlement && useDataProtection {
            useDataProtection = false
            return write(service: service, account: account, data: data)
        }
        #endif
        return status == errSecSuccess
    }

    @discardableResult
    static func delete(service: String, account: String) -> Bool {
        let status = SecItemDelete(baseQuery(service: service, account: account) as CFDictionary)
        return status == errSecSuccess || status == errSecItemNotFound
    }

    static func allAccounts(service: String) -> [String: Data] {
        var q = baseQuery(service: service, account: nil)
        q[kSecReturnData as String] = true
        q[kSecReturnAttributes as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitAll
        var out: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess,
              let items = out as? [[String: Any]] else { return [:] }
        var result: [String: Data] = [:]
        for item in items {
            if let a = item[kSecAttrAccount as String] as? String, let d = item[kSecValueData as String] as? Data {
                result[a] = d
            }
        }
        return result
    }
}

/// The core's secret store, implemented on the Keychain.
final class KeychainSecretStore: PlatformSecretStore, @unchecked Sendable {
    func get(key: String) -> Data? { Keychain.read(service: Keychain.coreService, account: key) }
    func set(key: String, value: Data) -> Bool { Keychain.write(service: Keychain.coreService, account: key, data: value) }
    func delete(key: String) -> Bool { Keychain.delete(service: Keychain.coreService, account: key) }
}

/// Security-scoped bookmarks for folders the user picked, kept in the Keychain.
enum FolderAccess {
    nonisolated(unsafe) private static var active: [URL] = []

    /// Remember a folder picked with the system picker and keep access to it.
    static func remember(_ url: URL) -> Bool {
        let started = url.startAccessingSecurityScopedResource()
        #if os(macOS)
        let options: URL.BookmarkCreationOptions = [.withSecurityScope]
        #else
        let options: URL.BookmarkCreationOptions = []
        #endif
        guard let data = try? url.bookmarkData(options: options, includingResourceValuesForKeys: nil, relativeTo: nil) else {
            if started { url.stopAccessingSecurityScopedResource() }
            return false
        }
        Keychain.write(service: Keychain.bookmarkService, account: url.standardizedFileURL.path, data: data)
        if started { active.append(url) }
        return true
    }

    /// Re-open every remembered folder (call before starting the node).
    static func restoreAll() {
        for (_, data) in Keychain.allAccounts(service: Keychain.bookmarkService) {
            var stale = false
            #if os(macOS)
            let options: URL.BookmarkResolutionOptions = [.withSecurityScope]
            #else
            let options: URL.BookmarkResolutionOptions = []
            #endif
            guard let url = try? URL(resolvingBookmarkData: data, options: options, relativeTo: nil, bookmarkDataIsStale: &stale) else { continue }
            if url.startAccessingSecurityScopedResource() { active.append(url) }
            if stale { _ = remember(url) }
        }
    }

    static func forget(path: String) {
        Keychain.delete(service: Keychain.bookmarkService, account: path)
    }
}
