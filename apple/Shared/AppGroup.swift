// SPDX-License-Identifier: GPL-3.0-or-later
// InLines — what the iOS app and its Files extension share.

import Foundation
#if os(iOS)
import FileProvider
#endif

/// The App Group shared by the app and its Files extension (iOS only). It holds the vaults
/// kept inside InLines, the node's data and, in the Keychain, the node's keys.
enum AppGroup {
    /// The group's identifier, from Info.plist; nil when the app was signed without it.
    static let id: String? = {
        #if os(iOS)
        guard let id = Bundle.main.object(forInfoDictionaryKey: "InLinesAppGroup") as? String,
              !id.isEmpty, !id.contains("$("),
              FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: id) != nil
        else { return nil }
        return id
        #else
        return nil
        #endif
    }()

    static var container: URL? {
        guard let id else { return nil }
        return FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: id)
    }

    /// The node's data (configuration, versions), kept out of backups like before.
    static var nodeDirectory: URL? {
        guard let dir = container?.appendingPathComponent("Node", isDirectory: true) else { return nil }
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var d = dir
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? d.setResourceValues(values)
        return dir
    }

    /// One folder per vault kept inside InLines: the "InLines" location in the Files app.
    static var vaultsDirectory: URL? {
        guard let dir = container?.appendingPathComponent("Vaults", isDirectory: true) else { return nil }
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    /// Set by the app while it waits for the Files extension to close the node.
    static var appWaitingFile: URL? { container?.appendingPathComponent("app-waiting") }

    /// Only a recent mark counts: one left by an app that was ended while waiting does not.
    static var appIsWaiting: Bool {
        guard let f = appWaitingFile,
              let date = (try? FileManager.default.attributesOfItem(atPath: f.path))?[.modificationDate] as? Date
        else { return false }
        return Date().timeIntervalSince(date) < 60
    }

    /// The folders in Vaults that belong to a vault InLines synchronizes, written by the app
    /// whenever its vaults change. The Files extension lets the others (vaults that were
    /// stopped) be deleted.
    private static var vaultFoldersFile: URL? { container?.appendingPathComponent("vault-folders.plist") }

    static func recordVaultFolders(_ paths: [String]) {
        guard let file = vaultFoldersFile, let inside = vaultsDirectory else { return }
        let root = realPath(inside.path)
        let names = paths.map { URL(fileURLWithPath: realPath($0)) }
            .filter { $0.deletingLastPathComponent().path == root }
            .map(\.lastPathComponent)
            .sorted()
        if let old = try? Data(contentsOf: file),
           (try? PropertyListDecoder().decode([String].self, from: old)) == names { return }
        if let data = try? PropertyListEncoder().encode(names) { try? data.write(to: file, options: .atomic) }
        #if os(iOS)
        FilesLocation.signalChanges()
        #endif
    }

    /// nil until the app has written the list: then every folder counts as a vault.
    static func vaultFolderNames() -> Set<String>? {
        guard let file = vaultFoldersFile, let data = try? Data(contentsOf: file),
              let names = try? PropertyListDecoder().decode([String].self, from: data) else { return nil }
        return Set(names)
    }

    static func realPath(_ path: String) -> String {
        guard let r = realpath(path, nil) else { return path }
        defer { free(r) }
        return String(cString: r)
    }

    /// Whether the node's data and keys are in place (the app has run since it was updated).
    static var nodeIsSetUp: Bool {
        guard let dir = nodeDirectory else { return false }
        return FileManager.default.fileExists(atPath: dir.appendingPathComponent("config.bin").path)
    }
}

/// Only one process may run the node at a time: the app or the Files extension. Both open
/// the same data, so the second one would overwrite what the first one saved. iOS also ends
/// a suspended app that still holds a lock in an App Group, so each holds it only while its
/// node is open.
final class NodeLock: @unchecked Sendable {
    private let path: String
    private var fd: Int32 = -1
    private let mutex = NSLock()

    init?(directory: URL?) {
        guard let directory else { return nil }
        path = directory.appendingPathComponent("node.lock").path
    }

    /// Takes the lock if no other process holds it. Never waits.
    func tryLock() -> Bool {
        mutex.withLock { () -> Bool in
            if fd >= 0 { return true }
            let f = open(path, O_RDWR | O_CREAT | O_CLOEXEC, 0o600)
            guard f >= 0 else { return false }
            if flock(f, LOCK_EX | LOCK_NB) == 0 {
                fd = f
                return true
            }
            close(f)
            return false
        }
    }

    func unlock() {
        mutex.withLock {
            guard fd >= 0 else { return }
            flock(fd, LOCK_UN)
            close(fd)
            fd = -1
        }
    }
}

#if os(iOS)
/// The "InLines" location in the Files app.
enum FilesLocation {
    static var domain: NSFileProviderDomain {
        NSFileProviderDomain(identifier: NSFileProviderDomainIdentifier(rawValue: "vaults"), displayName: "InLines")
    }

    /// Tells the Files app that vault files changed, so it shows (and hands out) the new ones.
    static func signalChanges() {
        NSFileProviderManager(for: domain)?.signalEnumerator(for: .workingSet) { _ in }
    }
}
#endif
