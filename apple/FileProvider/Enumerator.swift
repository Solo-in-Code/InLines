// SPDX-License-Identifier: GPL-3.0-or-later
// InLines Files extension — lists items and tells the Files app what changed.

import CryptoKit
import FileProvider

/// The Files app asks "what changed since anchor X?". An anchor is the digest of a list of
/// items and their versions; the list itself is kept in the App Group (an anchor must be
/// small), so changes are found by comparing it with the folders as they are now.
enum Snapshots {
    private static var dir: URL? {
        guard let d = AppGroup.container?.appendingPathComponent("FileProvider", isDirectory: true) else { return nil }
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }

    static func versions(_ items: [VaultItem]) -> [String: String] {
        Dictionary(items.map { ($0.itemIdentifier.rawValue, $0.versionKey) }, uniquingKeysWith: { a, _ in a })
    }

    /// Saves the list and returns its anchor.
    static func anchor(for items: [VaultItem]) -> NSFileProviderSyncAnchor {
        let v = versions(items)
        let data = (try? PropertyListEncoder().encode(v)) ?? Data()
        let digest = Data(SHA256.hash(data: data))
        if let dir {
            let file = dir.appendingPathComponent(digest.map { String(format: "%02x", $0) }.joined())
            if !FileManager.default.fileExists(atPath: file.path) {
                try? data.write(to: file, options: .atomic)
                prune(dir)
            } else {
                // Recently used: keep it when pruning.
                try? FileManager.default.setAttributes([.modificationDate: Date()], ofItemAtPath: file.path)
            }
        }
        return NSFileProviderSyncAnchor(digest)
    }

    static func load(_ anchor: NSFileProviderSyncAnchor) -> [String: String]? {
        guard let dir else { return nil }
        let file = dir.appendingPathComponent(anchor.rawValue.map { String(format: "%02x", $0) }.joined())
        guard let data = try? Data(contentsOf: file) else { return nil }
        return try? PropertyListDecoder().decode([String: String].self, from: data)
    }

    /// Keeps the 50 most recent lists; an older anchor makes the Files app list everything again.
    private static func prune(_ dir: URL) {
        let fm = FileManager.default
        guard let files = try? fm.contentsOfDirectory(at: dir, includingPropertiesForKeys: [.contentModificationDateKey]),
              files.count > 50 else { return }
        let sorted = files.sorted {
            let a = (try? $0.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
            let b = (try? $1.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
            return a > b
        }
        for f in sorted.dropFirst(50) { try? fm.removeItem(at: f) }
    }
}

final class Enumerator: NSObject, NSFileProviderEnumerator {
    private let container: NSFileProviderItemIdentifier
    private let folders: VaultFolders?

    init(container: NSFileProviderItemIdentifier, folders: VaultFolders?) {
        self.container = container
        self.folders = folders
    }

    private func items() -> [VaultItem] {
        guard let folders else { return [] }
        switch container {
        case .workingSet: return folders.all()
        case .trashContainer: return []
        default: return folders.children(of: container)
        }
    }

    func invalidate() {}

    func enumerateItems(for observer: NSFileProviderEnumerationObserver, startingAt page: NSFileProviderPage) {
        // Someone is looking at the vaults: bring in what changed on the other devices.
        ExtensionSync.shared.refresh()
        observer.didEnumerate(items())
        observer.finishEnumerating(upTo: nil)
    }

    func enumerateChanges(for observer: NSFileProviderChangeObserver, from anchor: NSFileProviderSyncAnchor) {
        guard let old = Snapshots.load(anchor) else {
            observer.finishEnumeratingWithError(NSFileProviderError(.syncAnchorExpired))
            return
        }
        let now = items()
        let current = Snapshots.versions(now)
        let updated = now.filter { old[$0.itemIdentifier.rawValue] != current[$0.itemIdentifier.rawValue] }
        let deleted = old.keys.filter { current[$0] == nil }.map { NSFileProviderItemIdentifier($0) }
        if !updated.isEmpty { observer.didUpdate(updated) }
        if !deleted.isEmpty { observer.didDeleteItems(withIdentifiers: deleted) }
        observer.finishEnumeratingChanges(upTo: Snapshots.anchor(for: now), moreComing: false)
    }

    func currentSyncAnchor(completionHandler: @escaping (NSFileProviderSyncAnchor?) -> Void) {
        completionHandler(Snapshots.anchor(for: items()))
    }
}
