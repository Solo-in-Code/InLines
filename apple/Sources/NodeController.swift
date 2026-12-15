// SPDX-License-Identifier: GPL-3.0-or-later
// InLines — bridge between the Rust core and SwiftUI.

import Foundation
import SwiftUI
#if os(iOS)
import FileProvider
import UIKit
#endif

/// Receives core events on a Rust thread and forwards them to the main actor.
/// The node is a Rust object (`Send + Sync`): it may be used from any thread. The generated
/// Swift class does not say so, which the Swift 6 compiler reports when it is used on `queue`.
extension InLinesNode: @unchecked Sendable {}

final class EventBridge: EventListener, @unchecked Sendable {
    weak var controller: NodeController?
    func onEvent(event: NodeEvent) {
        Task { @MainActor [weak controller] in controller?.handle(event) }
    }
}

@MainActor
final class NodeController: ObservableObject {
    /// One node per process: the UI and background tasks share it.
    static let shared = NodeController()

    @Published var deviceId = ""
    @Published var shortDeviceId = ""
    @Published var deviceName = ""
    @Published var devices: [Device] = []
    @Published var vaults: [Vault] = []
    #if os(macOS)
    /// The folder chosen for vaults kept "Inside InLines Vaults" (one folder per vault in it),
    /// like ~/InLines Vaults on Linux. The app is sandboxed, so the user picks it once.
    @Published private(set) var vaultsRoot: URL? = UserDefaults.standard.string(forKey: "vaultsRoot")
        .map { URL(fileURLWithPath: $0, isDirectory: true) }
    #endif
    @Published var files: [String: [VaultFile]] = [:]
    @Published var offers: [VaultOffer] = []
    @Published var settings = NodeSettings(listen: true, listenPort: 22100, discovery: true, versionsToKeep: 10, propagateDeletes: true)
    @Published var port: UInt16?
    @Published var addresses: [String] = []
    @Published var running = false
    /// The app is on screen (iOS): background work must not stop the node then.
    var isActive = false
    @Published var startupError: String?
    @Published var notice: String?

    private var node: InLinesNode?
    /// open() is running: the node is being created.
    private var opening = false
    /// close() was asked for while open() was still running.
    private var closeWhenOpen = false
    private let bridge = EventBridge()
    /// iOS: held while the node is open, so the Files extension never runs one at the same time.
    private let nodeLock = NodeLock(directory: AppGroup.container)
    /// All core calls run on this serial queue: they may block briefly.
    private let queue = DispatchQueue(label: "app.inlines.core", qos: .userInitiated)
    private let bonjour = Bonjour()

    static var isFreeBuild: Bool {
        #if INLINES_FREE
        true
        #else
        false
        #endif
    }

    /// Where earlier versions kept the node's data (and macOS still does).
    nonisolated static var appDataDirectory: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        var dir = base.appendingPathComponent("InLines", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? dir.setResourceValues(values)
        return dir
    }

    /// The node's data. On iOS it is in the App Group, shared with the Files extension; data
    /// left by an earlier version in the app's own folder is moved there first.
    /// Only uses the file system, so it may be used from the node's queue.
    nonisolated static var dataDirectory: URL {
        let old = appDataDirectory
        guard let group = AppGroup.nodeDirectory else { return old }
        let fm = FileManager.default
        if !fm.fileExists(atPath: group.appendingPathComponent("config.bin").path),
           fm.fileExists(atPath: old.appendingPathComponent("config.bin").path) {
            for name in (try? fm.contentsOfDirectory(atPath: old.path)) ?? [] {
                let dst = group.appendingPathComponent(name)
                try? fm.removeItem(at: dst)
                try? fm.moveItem(at: old.appendingPathComponent(name), to: dst)
            }
        }
        return group
    }

    /// The app's Documents folder: where earlier versions kept the vaults on iOS (Files ›
    /// On My iPhone › InLines), and the fallback when the App Group is missing.
    nonisolated static var documentsDirectory: URL {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
    }

    /// Where new vaults kept inside InLines go: on iOS the "InLines" location in the Files
    /// app, where iOS tells InLines about every save.
    nonisolated static var insideDirectory: URL {
        AppGroup.vaultsDirectory ?? documentsDirectory
    }

    /// The vault's folder as the user finds it in the Files app, when it is kept inside InLines.
    func displayPath(_ v: Vault) -> String {
        #if os(iOS)
        if let inside = AppGroup.vaultsDirectory {
            let folder = URL(fileURLWithPath: Self.realPath(v.path))
            if folder.deletingLastPathComponent().path == Self.realPath(inside.path) {
                return trf("Files › InLines › %1$s", folder.lastPathComponent)
            }
        }
        #endif
        return v.path
    }

    nonisolated static func realPath(_ path: String) -> String { AppGroup.realPath(path) }

    private init() {
        bridge.controller = self
    }

    // MARK: lifecycle

    func open() {
        guard node == nil, !opening else { return }
        opening = true
        closeWhenOpen = false
        startupError = nil
        FolderAccess.restoreAll()
        let bridge = self.bridge
        let name = Self.defaultDeviceName()
        let lock = nodeLock
        queue.async {
            #if os(iOS)
            Keychain.moveCoreSecretsToAppGroup()
            // The Files extension may be running a short sync: wait for it (it ends within
            // about 30 seconds, and iOS ends it if it is suspended while holding the lock).
            if let lock, !lock.tryLock() {
                // Ask it to stop early.
                if let f = AppGroup.appWaitingFile { FileManager.default.createFile(atPath: f.path, contents: nil) }
                while !lock.tryLock() { Thread.sleep(forTimeInterval: 0.25) }
            }
            if let f = AppGroup.appWaitingFile { try? FileManager.default.removeItem(at: f) }
            #endif
            do {
                let dir = Self.dataDirectory
                // Keys are created only with a new node: a node that has data but whose keys
                // cannot be read must fail, not get new keys that would hide the old ones.
                let isNew = !FileManager.default.fileExists(atPath: dir.appendingPathComponent("config.bin").path)
                if !isNew && Keychain.read(service: Keychain.coreService, account: "identity") == nil {
                    // The node has data, so its keys exist: macOS did not hand them over (a new
                    // copy of the app that the Keychain does not trust yet, or a denied prompt).
                    let status = Keychain.lastReadStatus
                    lock?.unlock()
                    Task { @MainActor in
                        self.opening = false
                        self.startupError = tr("InLines cannot read its keys from the Keychain. Your pairings and vaults are safe. If your Mac asks whether InLines may use them, choose “Always Allow”, then try again.")
                            + "\n\n(Keychain \(status))"
                    }
                    return
                }
                let n = try InLinesNode(
                    dataDir: dir.path,
                    deviceName: name,
                    secrets: KeychainSecretStore(readOnly: !isNew),
                    listener: bridge
                )
                #if os(iOS)
                // iOS needs a special Apple entitlement for UDP broadcast;
                // peers are found with Bonjour instead.
                var s = n.settings()
                if s.discovery { s.discovery = false; try? n.setSettings(s: s) }
                Self.moveVaultsInside(n)
                AppGroup.recordVaultFolders(n.vaults().map(\.path))
                Self.registerFilesLocation()
                #endif
                Task { @MainActor in
                    self.node = n
                    self.opening = false
                    if self.closeWhenOpen { self.close() } else { self.start() }
                }
            } catch {
                lock?.unlock()
                Task { @MainActor in
                    self.opening = false
                    self.startupError = "\(error)"
                }
            }
        }
    }

    #if os(iOS)
    /// Moves the vaults that earlier versions kept in Documents (Files › On My iPhone ›
    /// InLines) into the "InLines" location, and follows the App Group if its path changed.
    nonisolated static func moveVaultsInside(_ n: InLinesNode) {
        guard let inside = AppGroup.vaultsDirectory else { return }
        let fm = FileManager.default
        let docs = realPath(documentsDirectory.path)
        for v in n.vaults() {
            let folder = URL(fileURLWithPath: realPath(v.path))
            let parent = folder.deletingLastPathComponent().path
            if parent == docs && fm.fileExists(atPath: folder.path) {
                let dst = unusedFolder(in: inside, name: folder.lastPathComponent)
                do {
                    try fm.moveItem(at: folder, to: dst)
                } catch {
                    NSLog("InLines: could not move %@: %@", folder.path, "\(error)")
                    continue
                }
                do {
                    try n.relocateVault(vaultId: v.id, path: dst.path)
                } catch {
                    // Put it back, so the vault keeps working where it was.
                    try? fm.moveItem(at: dst, to: folder)
                    NSLog("InLines: could not move vault %@: %@", v.label, "\(error)")
                }
            } else if !fm.fileExists(atPath: folder.path),
                      folder.deletingLastPathComponent().lastPathComponent == "Vaults" {
                // The App Group's folder can move when the app is reinstalled or restored.
                let dst = inside.appendingPathComponent(folder.lastPathComponent, isDirectory: true)
                if fm.fileExists(atPath: dst.path) { try? n.relocateVault(vaultId: v.id, path: dst.path) }
            }
        }
    }

    nonisolated static func unusedFolder(in dir: URL, name: String) -> URL {
        var url = dir.appendingPathComponent(name, isDirectory: true)
        var i = 2
        while FileManager.default.fileExists(atPath: url.path) {
            url = dir.appendingPathComponent("\(name) \(i)", isDirectory: true)
            i += 1
        }
        return url
    }

    /// Adds the "InLines" location to the Files app (once; later calls change nothing).
    nonisolated static func registerFilesLocation() {
        guard AppGroup.id != nil else { return }
        NSFileProviderManager.add(FilesLocation.domain) { error in
            if let error { NSLog("InLines: Files location: %@", "\(error)") }
        }
    }
    #endif

    func start() {
        perform { [self] n in
            let port = try n.start()
            Task { @MainActor in
                self.port = port
                self.running = true
                if let port { self.bonjour.publish(port: port) }
                self.bonjour.browse { [weak self] address in
                    guard let self else { return }
                    self.perform { try $0.hintAddress(address: address) }
                }
            }
        }
        refresh()
    }

    func stop() {
        bonjour.stop()
        perform { n in
            n.stop()
            Task { @MainActor in self.running = false }
        }
    }

    /// Back on screen: open the node again if it was closed, or start it.
    func resume() {
        closeWhenOpen = false
        if node == nil { open() } else { start() }
    }

    /// iOS: stops and closes the node and lets the Files extension run one while the app is
    /// away. The node is opened again (with what the extension saved) on return.
    func close() {
        #if os(iOS)
        if opening { closeWhenOpen = true }
        guard let n = node else { return }
        node = nil
        running = false
        bonjour.stop()
        queue.async { n.stop() }
        // Once the node is released on the queue, nothing in this process uses its data.
        let lock = nodeLock
        queue.async { lock?.unlock() }
        #else
        stop()
        #endif
    }

    /// Waits until open() has created the node (a background launch starts from nothing).
    func waitUntilOpen(timeout: Double) async {
        let end = Date().addingTimeInterval(timeout)
        while node == nil && startupError == nil && Date() < end {
            try? await Task.sleep(nanoseconds: 200_000_000)
        }
    }

    /// Stops (iOS: closes) the node unless the app is on screen.
    func stopIfInBackground() {
        if !isActive { close() }
    }

    /// For BGAppRefreshTask: start, give peers time to connect, sync, stop.
    nonisolated func backgroundSync(seconds: Double, completion: @escaping @Sendable () -> Void) {
        Task { @MainActor in
            guard let n = self.node else { completion(); return }
            self.queue.async {
                _ = try? n.start()
                Thread.sleep(forTimeInterval: seconds)
                n.syncNow()
                completion()
            }
        }
    }

    static func defaultDeviceName() -> String {
        #if os(iOS)
        return UIDevice.current.name
        #else
        return Host.current().localizedName ?? "Mac"
        #endif
    }

    // MARK: helpers

    func perform(_ work: @escaping @Sendable (InLinesNode) throws -> Void) {
        guard let n = node else { return }
        queue.async {
            do { try work(n) } catch {
                let message = Self.describe(error)
                Task { @MainActor in self.notice = message }
            }
            Task { @MainActor in self.refresh() }
        }
    }

    nonisolated static func describe(_ error: Error) -> String {
        if let e = error as? InLinesError {
            switch e {
            case .Failed(let m), .InvalidInput(let m), .NotFound(let m), .Security(let m): return m
            }
        }
        return "\(error)"
    }

    private var refreshScheduled = false

    func refresh() {
        guard let n = node, !refreshScheduled else { return }
        refreshScheduled = true
        queue.asyncAfter(deadline: .now() + 0.2) {
            let devices = n.devices()
            let vaults = n.vaults()
            AppGroup.recordVaultFolders(vaults.map(\.path))
            var files: [String: [VaultFile]] = [:]
            for v in vaults { files[v.id] = (try? n.files(vaultId: v.id)) ?? [] }
            let offers = n.pendingOffers()
            let settings = n.settings()
            let id = n.deviceId(), short = n.shortDeviceId(), name = n.deviceName()
            let port = n.listeningPort()
            let addresses = n.localAddresses()
            Task { @MainActor in
                self.addresses = addresses
                self.refreshScheduled = false
                self.devices = devices
                self.vaults = vaults
                self.files = files
                self.offers = offers
                self.settings = settings
                self.deviceId = id
                self.shortDeviceId = short
                self.deviceName = name
                self.port = port
            }
        }
    }

    func handle(_ event: NodeEvent) {
        #if os(iOS)
        switch event {
        case .fileUpdated, .fileDeleted, .conflictCreated, .stateChanged: signalFiles()
        default: break
        }
        #endif
        switch event {
        case .devicePaired(_, let name):
            notice = trf("Paired with %1$s", name)
        case .conflictCreated(_, let name, let conflictName):
            notice = trf("Conflict on %1$s: the other version was saved as “%2$s”. Open the database in SaveKey and choose Merge, or merge it in another KeePass app.", name, conflictName)
        case .error(_, let message):
            NSLog("InLines: %@", message)
        default:
            break
        }
        refresh()
    }

    #if os(iOS)
    private var signalScheduled = false

    /// Tells the Files app to look again, at most once a second.
    private func signalFiles() {
        guard !signalScheduled else { return }
        signalScheduled = true
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 1_000_000_000)
            self.signalScheduled = false
            FilesLocation.signalChanges()
        }
    }
    #endif

    // MARK: actions

    func createInvite() async -> String? {
        guard let n = node else { return nil }
        return await withCheckedContinuation { cont in
            queue.async { cont.resume(returning: try? n.createInvite(extraAddresses: [])) }
        }
    }

    func join(uri: String) { perform { _ = try $0.acceptInvite(uri: uri) } }

    func addVault(label: String, folder: URL, remember: Bool) {
        if remember { _ = FolderAccess.remember(folder) }
        let path = folder.path
        perform { _ = try $0.addVault(label: label, path: path) }
    }

    /// Where vaults kept inside InLines go: on iOS the "InLines" location in the Files app, on
    /// macOS the InLines Vaults folder the user chose (nil until then).
    var insideFolder: URL? {
        #if os(macOS)
        return vaultsRoot
        #else
        return Self.insideDirectory
        #endif
    }

    #if os(macOS)
    func setVaultsRoot(_ url: URL) {
        _ = FolderAccess.remember(url)
        UserDefaults.standard.set(url.path, forKey: "vaultsRoot")
        vaultsRoot = url
    }

    /// The InLines Vaults folder as people write it (~/InLines Vaults). In the sandbox the
    /// home folder Foundation reports is the app's container, so ask the system for the real one.
    var vaultsRootDisplay: String {
        guard let path = vaultsRoot?.path else { return "" }
        if let pw = getpwuid(getuid()), let home = pw.pointee.pw_dir.map({ String(cString: $0) }),
           path == home || path.hasPrefix(home + "/") {
            return "~" + path.dropFirst(home.count)
        }
        return path
    }
    #endif

    /// The folder for a new vault in `dir`: named after the vault, reusing a folder left by a
    /// stopped vault, never one that another vault still uses.
    func folderForNewVault(in dir: URL, label: String) -> URL {
        let name = safeFolderName(label: label)
        let used = Set(vaults.map { Self.realPath($0.path) })
        var url = dir.appendingPathComponent(name, isDirectory: true)
        var i = 2
        while used.contains(Self.realPath(url.path)) {
            url = dir.appendingPathComponent("\(name) \(i)", isDirectory: true)
            i += 1
        }
        return url
    }

    /// Creates a vault folder inside InLines: the "InLines" location in the Files app (iOS),
    /// or the InLines Vaults folder (macOS).
    func addVaultInside(label: String) {
        guard let dir = insideFolder else { return }
        let url = folderForNewVault(in: dir, label: label)
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        addVault(label: label, folder: url, remember: false)
    }

    func removeVault(_ v: Vault) {
        FolderAccess.forget(path: v.path)
        perform { try $0.removeVault(vaultId: v.id) }
    }

    func setShared(_ v: Vault, device: Device, on: Bool) {
        perform { n in
            if on { try n.shareVault(vaultId: v.id, deviceId: device.id) } else { try n.unshareVault(vaultId: v.id, deviceId: device.id) }
        }
    }

    func accept(_ o: VaultOffer, folder: URL?) {
        let url: URL
        if let folder {
            _ = FolderAccess.remember(folder)
            url = folder
        } else {
            // The label comes from the other device: never use it as a path.
            guard let dir = insideFolder else { return }
            url = folderForNewVault(in: dir, label: o.label)
            try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        }
        let path = url.path
        perform { try $0.acceptOffer(deviceId: o.deviceId, vaultId: o.vaultId, path: path) }
    }

    func dismiss(_ o: VaultOffer) { perform { try $0.dismissOffer(deviceId: o.deviceId, vaultId: o.vaultId) } }
    func removeDevice(_ d: Device) { perform { try $0.removeDevice(deviceId: d.id) } }
    func setPaused(_ d: Device, _ paused: Bool) { perform { try $0.setDevicePaused(deviceId: d.id, paused: paused) } }
    func rename(_ name: String) { perform { try $0.setDeviceName(name: name) } }
    func save(settings s: NodeSettings) { perform { try $0.setSettings(s: s) } }
    func rescan() { perform { $0.rescan() } }

    func versions(vault: String, name: String) async -> [FileVersion] {
        guard let n = node else { return [] }
        return await withCheckedContinuation { cont in
            queue.async { cont.resume(returning: (try? n.versions(vaultId: vault, name: name)) ?? []) }
        }
    }

    func restore(vault: String, file: String) { perform { try $0.restoreVersion(vaultId: vault, versionFile: file) } }
}

