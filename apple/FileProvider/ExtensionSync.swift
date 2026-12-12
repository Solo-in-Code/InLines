// SPDX-License-Identifier: GPL-3.0-or-later
// InLines Files extension — short synchronization runs while the InLines app is closed.

import FileProvider
import Foundation

/// Runs the node for a short while from the extension: after a save, until the other devices
/// had time to take the change; when a database is opened, to bring in a newer version first.
/// Only when the InLines app does not have the node open (it is synchronizing then anyway).
final class ExtensionSync: @unchecked Sendable {
    static let shared = ExtensionSync()

    private let state = NSLock()
    private var running = false
    private var deadline = Date.distantPast
    private var syncWanted = false
    private var expired = false
    /// When a device first connected in the current run.
    private var connectedAt: Date?
    private var filesChanged = false

    /// A database was saved here: keep the node running long enough to hand it over.
    func push() { request(seconds: 20, sync: true) }

    /// The Files app is looking at the vaults: a short run brings in changes from elsewhere.
    func refresh() { request(seconds: 12, sync: false) }

    /// Starts a run and waits (at most `limit` seconds) until another device had the chance to
    /// send a newer version. Returns at once when no run is possible.
    func freshen(limit: TimeInterval) {
        request(seconds: 15, sync: false)
        let end = Date().addingTimeInterval(limit)
        while Date() < end {
            let done: Bool = state.withLock {
                guard running else { return true }
                if let c = connectedAt { return Date().timeIntervalSince(c) > 1.5 }
                return false
            }
            if done { return }
            Thread.sleep(forTimeInterval: 0.2)
        }
    }

    private func request(seconds: TimeInterval, sync: Bool) {
        let start: Bool = state.withLock {
            deadline = max(deadline, Date().addingTimeInterval(seconds))
            if sync { syncWanted = true }
            if running { return false }
            running = true
            expired = false
            connectedAt = nil
            return true
        }
        guard start else { return }
        // iOS keeps the extension running while the activity lasts, and warns before ending it.
        ProcessInfo.processInfo.performExpiringActivity(withReason: "InLines sync") { expired in
            if expired {
                self.state.withLock {
                    self.expired = true
                    // Refused from the start (no run began): allow a later attempt.
                    if !self.inRun { self.running = false }
                }
                return
            }
            self.run()
        }
    }

    /// The run itself has started (it ends by clearing `running`).
    private var inRun = false

    private func run() {
        let go: Bool = state.withLock {
            if expired { return false }
            inRun = true
            return true
        }
        guard go else { return }
        defer {
            let changed: Bool = state.withLock {
                running = false
                inRun = false
                defer { filesChanged = false }
                return filesChanged
            }
            if changed { FilesLocation.signalChanges() }
        }
        guard AppGroup.nodeIsSetUp, let dir = AppGroup.nodeDirectory,
              Keychain.read(service: Keychain.coreService, account: "identity") != nil,
              let lock = NodeLock(directory: AppGroup.container) else { return }
        // The app may have the node open for a few more seconds after it was left: wait for it.
        while !lock.tryLock() {
            if state.withLock({ expired || Date() >= deadline }) { return }
            Thread.sleep(forTimeInterval: 1)
        }
        defer { lock.unlock() }
        let node: InLinesNode
        do {
            node = try InLinesNode(dataDir: dir.path, deviceName: "iPhone",
                                   secrets: KeychainSecretStore(readOnly: true), listener: Listener(sync: self))
            _ = try node.start()
        } catch {
            NSLog("InLines Files: %@", "\(error)")
            return
        }
        defer { node.stop() }
        node.syncNow()
        while true {
            let (stop, sync) = state.withLock { () -> (Bool, Bool) in
                let s = syncWanted
                syncWanted = false
                return (expired || Date() >= deadline, s)
            }
            // The app is being opened and waits for the node: it takes over (and sends the
            // change itself if it was not sent yet).
            if stop || AppGroup.appIsWaiting { break }
            if sync { node.syncNow() }
            if node.devices().contains(where: \.connected) {
                state.withLock { if connectedAt == nil { connectedAt = Date() } }
            }
            Thread.sleep(forTimeInterval: 0.25)
        }
    }

    fileprivate func noteFilesChanged() {
        state.withLock { filesChanged = true }
        FilesLocation.signalChanges()
    }
}

private final class Listener: EventListener, @unchecked Sendable {
    weak var sync: ExtensionSync?
    init(sync: ExtensionSync) { self.sync = sync }

    func onEvent(event: NodeEvent) {
        switch event {
        case .fileUpdated, .fileDeleted, .conflictCreated: sync?.noteFilesChanged()
        default: break
        }
    }
}
