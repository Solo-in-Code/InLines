// SPDX-License-Identifier: GPL-3.0-or-later
// InLines — bridge between the Rust core and SwiftUI.

import Foundation
import SwiftUI
#if os(iOS)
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
    private let bridge = EventBridge()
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

    /// Only reads the file system, so it may be used from the node's queue.
    nonisolated static var dataDirectory: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        var dir = base.appendingPathComponent("InLines", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? dir.setResourceValues(values)
        return dir
    }

    /// Default place for vaults on iOS: the app's Documents folder, which is
    /// visible in the Files app so KeePassium, Strongbox and others can open
    /// the databases in place.
    static var documentsDirectory: URL {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
    }

    private init() {
        bridge.controller = self
    }

    // MARK: lifecycle

    func open() {
        guard node == nil else { return }
        FolderAccess.restoreAll()
        let bridge = self.bridge
        let name = Self.defaultDeviceName()
        queue.async {
            do {
                let n = try InLinesNode(
                    dataDir: Self.dataDirectory.path,
                    deviceName: name,
                    secrets: KeychainSecretStore(),
                    listener: bridge
                )
                #if os(iOS)
                // iOS needs a special Apple entitlement for UDP broadcast;
                // peers are found with Bonjour instead.
                var s = n.settings()
                if s.discovery { s.discovery = false; try? n.setSettings(s: s) }
                #endif
                Task { @MainActor in
                    self.node = n
                    self.start()
                }
            } catch {
                Task { @MainActor in self.startupError = "\(error)" }
            }
        }
    }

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

    /// Waits until open() has created the node (a background launch starts from nothing).
    func waitUntilOpen(timeout: Double) async {
        let end = Date().addingTimeInterval(timeout)
        while node == nil && startupError == nil && Date() < end {
            try? await Task.sleep(nanoseconds: 200_000_000)
        }
    }

    /// Stops the node unless the app is on screen.
    func stopIfInBackground() {
        if !isActive { stop() }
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
        switch event {
        case .devicePaired(_, let name):
            notice = trf("Paired with %1$s", name)
        case .conflictCreated(_, let name, let conflictName):
            notice = trf("Conflict on %1$s: the other version was saved as “%2$s”. Merge it in your KeePass app.", name, conflictName)
        case .error(_, let message):
            NSLog("InLines: %@", message)
        default:
            break
        }
        refresh()
    }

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

    /// iOS: create a vault folder inside the app's Documents directory.
    func addVaultInDocuments(label: String) {
        let url = Self.documentsDirectory.appendingPathComponent(safeFolderName(label: label), isDirectory: true)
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
            url = Self.documentsDirectory.appendingPathComponent(safeFolderName(label: o.label), isDirectory: true)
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

