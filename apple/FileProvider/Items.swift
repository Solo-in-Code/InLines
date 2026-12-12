// SPDX-License-Identifier: GPL-3.0-or-later
// InLines Files extension — the vault folders and their files as Files app items.

import FileProvider
import UniformTypeIdentifiers

/// One vault folder, or one file in a vault folder. Identifiers are paths inside the Vaults
/// folder ("Family" or "Family/Passwords.kdbx"); the Vaults folder is the root container.
final class VaultItem: NSObject, NSFileProviderItem {
    let itemIdentifier: NSFileProviderItemIdentifier
    let parentItemIdentifier: NSFileProviderItemIdentifier
    let filename: String
    let isFolder: Bool
    /// A folder of a vault that InLines synchronizes (not one that was stopped).
    let isVault: Bool
    let size: Int64
    let created: Date?
    let modified: Date?

    init(id: NSFileProviderItemIdentifier, parent: NSFileProviderItemIdentifier, name: String,
         isFolder: Bool, isVault: Bool = false, size: Int64, created: Date?, modified: Date?) {
        itemIdentifier = id
        parentItemIdentifier = parent
        filename = name
        self.isFolder = isFolder
        self.isVault = isVault
        self.size = size
        self.created = created
        self.modified = modified
    }

    var contentType: UTType {
        isFolder ? .folder : (UTType(filenameExtension: (filename as NSString).pathExtension) ?? .data)
    }

    var documentSize: NSNumber? { isFolder ? nil : NSNumber(value: size) }
    var creationDate: Date? { created }
    var contentModificationDate: Date? { modified }

    var capabilities: NSFileProviderItemCapabilities {
        if itemIdentifier == .rootContainer {
            // Vaults are created in InLines, never from the Files app.
            return [.allowsReading, .allowsContentEnumerating]
        }
        if isFolder {
            // A vault's folder stays where InLines keeps it while it synchronizes; once the
            // vault is stopped in InLines, its folder may be deleted.
            return isVault
                ? [.allowsReading, .allowsContentEnumerating, .allowsAddingSubItems]
                : [.allowsReading, .allowsContentEnumerating, .allowsAddingSubItems, .allowsDeleting]
        }
        return [.allowsReading, .allowsWriting, .allowsRenaming, .allowsReparenting, .allowsDeleting]
    }

    /// Changes whenever the file is written: date and size.
    /// Changes whenever the file is written (date and size), or a vault is stopped, so the
    /// Files app picks up that its folder may now be deleted.
    var versionKey: String {
        "\(modified?.timeIntervalSince1970 ?? 0)-\(size)" + (isFolder && !isVault ? "-stopped" : "")
    }

    var itemVersion: NSFileProviderItemVersion {
        let v = Data(versionKey.utf8)
        return NSFileProviderItemVersion(contentVersion: v, metadataVersion: v)
    }
}

/// Maps items to the vault folders inside the App Group's Vaults folder.
struct VaultFolders {
    let root: URL

    /// A name the extension may create: one path component, not a temporary file of the core.
    static func isValidName(_ name: String) -> Bool {
        !name.isEmpty && name != "." && name != ".." && !name.contains("/") && !name.contains("\0")
            && !isHidden(name)
    }

    /// The core's and the extension's temporary files.
    static func isHidden(_ name: String) -> Bool { name.hasPrefix(".inlines-") }

    func url(for id: NSFileProviderItemIdentifier) -> URL? {
        if id == .rootContainer { return root }
        if id == .workingSet || id == .trashContainer { return nil }
        let parts = id.rawValue.components(separatedBy: "/")
        guard (1...2).contains(parts.count), parts.allSatisfy(Self.isValidName) else { return nil }
        return parts.reduce(root) { $0.appendingPathComponent($1) }
    }

    /// The identifier of `name` in a container; only vault folders hold files.
    func identifier(in parent: NSFileProviderItemIdentifier, name: String) -> NSFileProviderItemIdentifier? {
        guard Self.isValidName(name) else { return nil }
        if parent == .rootContainer { return NSFileProviderItemIdentifier(name) }
        guard isVaultFolder(parent) else { return nil }
        return NSFileProviderItemIdentifier(parent.rawValue + "/" + name)
    }

    func isVaultFolder(_ id: NSFileProviderItemIdentifier) -> Bool {
        guard id != .rootContainer, !id.rawValue.contains("/"), let url = url(for: id) else { return false }
        var dir: ObjCBool = false
        return FileManager.default.fileExists(atPath: url.path, isDirectory: &dir) && dir.boolValue
    }

    func item(_ id: NSFileProviderItemIdentifier) -> VaultItem? {
        guard let url = url(for: id),
              let a = try? FileManager.default.attributesOfItem(atPath: url.path),
              let type = a[.type] as? FileAttributeType else { return nil }
        let isFolder = type == .typeDirectory
        // Only folders at the top, only regular files inside them.
        if id == .rootContainer {
            return VaultItem(id: .rootContainer, parent: .rootContainer, name: "InLines", isFolder: true,
                             size: 0, created: nil, modified: nil)
        }
        let depth = id.rawValue.components(separatedBy: "/").count
        guard (depth == 1 && isFolder) || (depth == 2 && type == .typeRegular) else { return nil }
        let parent: NSFileProviderItemIdentifier = depth == 1
            ? .rootContainer
            : NSFileProviderItemIdentifier(id.rawValue.components(separatedBy: "/")[0])
        let isVault = depth == 1 && (AppGroup.vaultFolderNames()?.contains(url.lastPathComponent) ?? true)
        return VaultItem(id: id, parent: parent, name: url.lastPathComponent, isFolder: isFolder,
                         isVault: isVault, size: (a[.size] as? NSNumber)?.int64Value ?? 0,
                         created: a[.creationDate] as? Date, modified: a[.modificationDate] as? Date)
    }

    func children(of id: NSFileProviderItemIdentifier) -> [VaultItem] {
        guard id == .rootContainer || isVaultFolder(id), let url = url(for: id),
              let names = try? FileManager.default.contentsOfDirectory(atPath: url.path) else { return [] }
        return names.sorted().compactMap { name in
            self.identifier(in: id, name: name).flatMap(item)
        }
    }

    /// Every vault folder and every file in them: the working set.
    func all() -> [VaultItem] {
        let folders = children(of: .rootContainer)
        return folders + folders.flatMap { children(of: $0.itemIdentifier) }
    }
}
