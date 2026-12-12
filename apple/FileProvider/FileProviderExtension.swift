// SPDX-License-Identifier: GPL-3.0-or-later
// InLines Files extension — the "InLines" location in the Files app (iOS and iPadOS).
//
// It shows the vaults kept inside InLines. iOS starts it whenever an app such as SaveKey or
// KeePassium saves a database there, so the change is written into the vault folder and sent
// to the other devices at once, even while the InLines app is closed.

import FileProvider

final class FileProviderExtension: NSObject, NSFileProviderReplicatedExtension {
    private let domain: NSFileProviderDomain
    private let folders: VaultFolders?
    private let queue = DispatchQueue(label: "app.inlines.files", qos: .userInitiated)

    required init(domain: NSFileProviderDomain) {
        self.domain = domain
        folders = AppGroup.vaultsDirectory.map { VaultFolders(root: $0) }
        super.init()
    }

    func invalidate() {}

    private static var noSuchItem: Error { NSFileProviderError(.noSuchItem) }
    private static var unsupported: Error { NSError(domain: NSCocoaErrorDomain, code: NSFeatureUnsupportedError) }

    func item(for identifier: NSFileProviderItemIdentifier, request: NSFileProviderRequest,
              completionHandler: @escaping (NSFileProviderItem?, Error?) -> Void) -> Progress {
        if let item = folders?.item(identifier) {
            completionHandler(item, nil)
        } else {
            completionHandler(nil, Self.noSuchItem)
        }
        return Progress()
    }

    func enumerator(for containerItemIdentifier: NSFileProviderItemIdentifier,
                    request: NSFileProviderRequest) throws -> NSFileProviderEnumerator {
        Enumerator(container: containerItemIdentifier, folders: folders)
    }

    // MARK: reading

    func fetchContents(for itemIdentifier: NSFileProviderItemIdentifier, version requestedVersion: NSFileProviderItemVersion?,
                       request: NSFileProviderRequest,
                       completionHandler: @escaping (URL?, NSFileProviderItem?, Error?) -> Void) -> Progress {
        let progress = Progress(totalUnitCount: 1)
        let domain = self.domain
        let folders = self.folders
        queue.async {
            // A database is being opened: first give the other devices a moment to hand over a
            // newer version (returns at once when the InLines app is running: it already is).
            ExtensionSync.shared.freshen(limit: 4)
            guard let folders, let url = folders.url(for: itemIdentifier) else {
                completionHandler(nil, nil, Self.noSuchItem)
                return
            }
            do {
                let tmpDir = (try? NSFileProviderManager(for: domain)?.temporaryDirectoryURL())
                    ?? FileManager.default.temporaryDirectory
                // Retry if the file changes while it is copied, so content and version match.
                for _ in 0..<3 {
                    guard let before = folders.item(itemIdentifier), !before.isFolder else { throw Self.noSuchItem }
                    let copy = tmpDir.appendingPathComponent(UUID().uuidString)
                    try FileManager.default.copyItem(at: url, to: copy)
                    if let after = folders.item(itemIdentifier), after.versionKey == before.versionKey {
                        progress.completedUnitCount = 1
                        completionHandler(copy, after, nil)
                        return
                    }
                    try? FileManager.default.removeItem(at: copy)
                }
                throw NSFileProviderError(.serverUnreachable)
            } catch {
                completionHandler(nil, nil, error)
            }
        }
        return progress
    }

    // MARK: writing

    func createItem(basedOn itemTemplate: NSFileProviderItem, fields: NSFileProviderItemFields, contents url: URL?,
                    options: NSFileProviderCreateItemOptions = [], request: NSFileProviderRequest,
                    completionHandler: @escaping (NSFileProviderItem?, NSFileProviderItemFields, Bool, Error?) -> Void) -> Progress {
        let progress = Progress(totalUnitCount: 1)
        queue.async { [folders] in
            do {
                guard let folders else { throw Self.noSuchItem }
                let type = itemTemplate.contentType ?? .data
                // Databases live directly in a vault's folder: no new folders, no links.
                guard !type.conforms(to: .folder), !type.conforms(to: .directory), !type.conforms(to: .symbolicLink),
                      let id = folders.identifier(in: itemTemplate.parentItemIdentifier, name: itemTemplate.filename),
                      id.rawValue.contains("/"), let dst = folders.url(for: id) else { throw Self.unsupported }
                if FileManager.default.fileExists(atPath: dst.path) && !options.contains(.mayAlreadyExist) {
                    throw NSFileProviderError(.filenameCollision)
                }
                try Self.write(url, to: dst)
                guard let item = folders.item(id) else { throw Self.noSuchItem }
                progress.completedUnitCount = 1
                completionHandler(item, [], false, nil)
                ExtensionSync.shared.push()
            } catch {
                completionHandler(nil, [], false, error)
            }
        }
        return progress
    }

    func modifyItem(_ item: NSFileProviderItem, baseVersion version: NSFileProviderItemVersion,
                    changedFields: NSFileProviderItemFields, contents newContents: URL?,
                    options: NSFileProviderModifyItemOptions = [], request: NSFileProviderRequest,
                    completionHandler: @escaping (NSFileProviderItem?, NSFileProviderItemFields, Bool, Error?) -> Void) -> Progress {
        let progress = Progress(totalUnitCount: 1)
        queue.async { [folders] in
            do {
                guard let folders, let current = folders.item(item.itemIdentifier) else { throw Self.noSuchItem }
                var id = item.itemIdentifier
                var changed = false
                if changedFields.contains(.filename) || changedFields.contains(.parentItemIdentifier) {
                    // Files may be renamed or moved between vaults; vault folders may not.
                    guard !current.isFolder,
                          let newId = folders.identifier(in: item.parentItemIdentifier, name: item.filename),
                          newId.rawValue.contains("/"),
                          let from = folders.url(for: id), let to = folders.url(for: newId) else { throw Self.unsupported }
                    if newId != id {
                        if FileManager.default.fileExists(atPath: to.path) { throw NSFileProviderError(.filenameCollision) }
                        try FileManager.default.moveItem(at: from, to: to)
                        id = newId
                        changed = true
                    }
                }
                if changedFields.contains(.contents), let newContents {
                    guard !current.isFolder, let dst = folders.url(for: id) else { throw Self.unsupported }
                    try Self.write(newContents, to: dst)
                    changed = true
                }
                guard let result = folders.item(id) else { throw Self.noSuchItem }
                progress.completedUnitCount = 1
                // Other fields (dates, tags, favourites) are not kept; the Files app keeps them.
                completionHandler(result, [], false, nil)
                if changed { ExtensionSync.shared.push() }
            } catch {
                completionHandler(nil, [], false, error)
            }
        }
        return progress
    }

    func deleteItem(identifier: NSFileProviderItemIdentifier, baseVersion version: NSFileProviderItemVersion,
                    options: NSFileProviderDeleteItemOptions = [], request: NSFileProviderRequest,
                    completionHandler: @escaping (Error?) -> Void) -> Progress {
        queue.async { [folders] in
            guard let folders, let url = folders.url(for: identifier), let item = folders.item(identifier) else {
                completionHandler(nil) // Already gone.
                return
            }
            if item.isFolder {
                // A vault that still synchronizes is stopped in InLines first.
                if item.isVault {
                    completionHandler(NSFileProviderError(.deletionRejected))
                    return
                }
                let children = (try? FileManager.default.contentsOfDirectory(atPath: url.path)) ?? []
                if !children.isEmpty && !options.contains(.recursive) {
                    completionHandler(NSFileProviderError(.directoryNotEmpty))
                    return
                }
            }
            do {
                try FileManager.default.removeItem(at: url)
                completionHandler(nil)
                ExtensionSync.shared.push()
            } catch {
                completionHandler(error)
            }
        }
        return Progress()
    }

    /// Replaces `dst` in one step (a temporary file in the same folder, then a rename), so
    /// InLines never sends a half-written database.
    private static func write(_ source: URL?, to dst: URL) throws {
        let tmp = dst.deletingLastPathComponent().appendingPathComponent(".inlines-files-\(UUID().uuidString).tmp")
        do {
            if let source {
                try FileManager.default.copyItem(at: source, to: tmp)
            } else {
                try Data().write(to: tmp)
            }
            guard rename(tmp.path, dst.path) == 0 else {
                throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
            }
        } catch {
            try? FileManager.default.removeItem(at: tmp)
            throw error
        }
    }
}
