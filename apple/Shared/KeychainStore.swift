// SPDX-License-Identifier: GPL-3.0-or-later
// InLines — Keychain-backed secret storage.
//
// The core's two secrets (identity seed, storage key) and the security-scoped
// bookmarks for user-chosen folders live in the Keychain, never in
// UserDefaults or plain files (Sushitrain audit, observation L5).
// Items are device-only (not synchronized, not in backups) and available
// after the first unlock, so background sync works. On iOS the core's secrets
// are kept in the App Group's access group, so the Files extension can use
// them too; the bookmarks stay private to the app.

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
        #if os(iOS)
        if service == coreService, useAppGroup, let group = AppGroup.id { q[kSecAttrAccessGroup as String] = group }
        #endif
        #if os(macOS)
        if useDataProtection { q[kSecUseDataProtectionKeychain as String] = true }
        #endif
        return q
    }

    #if os(iOS)
    /// Turned off if the app was signed without its App Group, so the keys already in the
    /// app's own access group are still found (never silently replaced by new ones).
    nonisolated(unsafe) static var useAppGroup = true
    #endif

    #if os(macOS)
    /// The data-protection keychain needs a signed app with a team. Ad-hoc
    /// signed "free" builds fall back to the login keychain.
    nonisolated(unsafe) static var useDataProtection = true
    #endif

    /// The result of the last read (errSecSuccess, errSecItemNotFound, or why macOS refused).
    nonisolated(unsafe) static var lastReadStatus: OSStatus = errSecSuccess

    static func read(service: String, account: String) -> Data? {
        var q = baseQuery(service: service, account: account)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        let status = SecItemCopyMatching(q as CFDictionary, &out)
        #if os(iOS)
        if status == errSecMissingEntitlement && useAppGroup && service == coreService {
            useAppGroup = false
            return read(service: service, account: account)
        }
        #endif
        #if os(macOS)
        if status == errSecMissingEntitlement && useDataProtection {
            useDataProtection = false
            return read(service: service, account: account)
        }
        if status != errSecSuccess && useDataProtection {
            // Not in the data-protection keychain: free builds keep their keys in the login
            // keychain, so look there too before calling a key missing.
            q.removeValue(forKey: kSecUseDataProtectionKeychain as String)
            var legacy: CFTypeRef?
            let s = SecItemCopyMatching(q as CFDictionary, &legacy)
            if s == errSecSuccess || status == errSecItemNotFound {
                lastReadStatus = s
                return s == errSecSuccess ? legacy as? Data : nil
            }
        }
        #endif
        lastReadStatus = status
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
        #if os(iOS)
        if status == errSecMissingEntitlement && useAppGroup && service == coreService {
            useAppGroup = false
            return write(service: service, account: account, data: data)
        }
        #endif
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

    #if os(iOS)
    /// Moves the core's secrets, kept in the app's own access group by earlier versions, into the
    /// App Group's, where the Files extension can read them. Runs before the node is opened.
    /// The old item is removed only once the new one reads back from the App Group.
    static func moveCoreSecretsToAppGroup() {
        guard let group = AppGroup.id else { return }
        for account in ["identity", "storage-key"] {
            guard useAppGroup else { return }
            if read(service: coreService, account: account) != nil { continue }
            let base: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: coreService,
                kSecAttrAccount as String: account,
                kSecAttrSynchronizable as String: kCFBooleanFalse as Any,
            ]
            // Without an access group the query searches every group the app may use.
            var find = base
            find[kSecReturnData as String] = true
            find[kSecReturnAttributes as String] = true
            find[kSecMatchLimit as String] = kSecMatchLimitOne
            var out: CFTypeRef?
            guard SecItemCopyMatching(find as CFDictionary, &out) == errSecSuccess,
                  let item = out as? [String: Any],
                  let data = item[kSecValueData as String] as? Data,
                  let oldGroup = item[kSecAttrAccessGroup as String] as? String,
                  oldGroup != group else { continue }
            var add = base
            add[kSecAttrAccessGroup as String] = group
            add[kSecValueData as String] = data
            add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            let status = SecItemAdd(add as CFDictionary, nil)
            guard status == errSecSuccess || status == errSecDuplicateItem else { continue }
            var check = base
            check[kSecAttrAccessGroup as String] = group
            check[kSecReturnData as String] = true
            check[kSecMatchLimit as String] = kSecMatchLimitOne
            var copy: CFTypeRef?
            guard SecItemCopyMatching(check as CFDictionary, &copy) == errSecSuccess,
                  copy as? Data == data else { continue }
            var old = base
            old[kSecAttrAccessGroup as String] = oldGroup
            _ = SecItemDelete(old as CFDictionary)
        }
    }
    #endif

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
    /// The Files extension only uses the app's keys: it must never create new ones.
    let readOnly: Bool
    init(readOnly: Bool = false) { self.readOnly = readOnly }

    func get(key: String) -> Data? { Keychain.read(service: Keychain.coreService, account: key) }
    func set(key: String, value: Data) -> Bool {
        if readOnly { return false }
        return Keychain.write(service: Keychain.coreService, account: key, data: value)
    }
    func delete(key: String) -> Bool {
        if readOnly { return false }
        return Keychain.delete(service: Keychain.coreService, account: key)
    }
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
