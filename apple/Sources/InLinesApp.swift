// SPDX-License-Identifier: GPL-3.0-or-later
// InLines — app entry point (iOS, iPadOS, macOS).

import SwiftUI
#if os(iOS)
import BackgroundTasks
#endif

@main
struct InLinesApp: App {
    @StateObject private var controller = NodeController.shared
    @Environment(\.scenePhase) private var scenePhase
    #if os(macOS)
    @NSApplicationDelegateAdaptor(MacAppDelegate.self) private var appDelegate
    @AppStorage(MacBackground.key) private var background = true
    #endif

    /// Short wake-ups that iOS grants from time to time (about 30 seconds each).
    static let refreshTaskId = "app.inlines.sync"
    /// Longer runs that iOS grants when the phone is idle, usually at night while charging.
    static let processingTaskId = "app.inlines.sync.long"

    init() {
        #if os(iOS)
        BGTaskScheduler.shared.register(forTaskWithIdentifier: Self.refreshTaskId, using: nil) { task in
            Self.runInBackground(task, seconds: 22)
        }
        BGTaskScheduler.shared.register(forTaskWithIdentifier: Self.processingTaskId, using: nil) { task in
            Self.runInBackground(task, seconds: 120)
        }
        #endif
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(controller)
                .onAppear { controller.open() }
                .onOpenURL { url in
                    if url.scheme == "inlines" { controller.join(uri: url.absoluteString) }
                }
        }
        .onChange(of: scenePhase) { _, phase in
            #if os(iOS)
            switch phase {
            case .active:
                controller.isActive = true
                controller.resume()
            case .background:
                controller.isActive = false
                Self.scheduleBackgroundWork()
                // Keep synchronizing for as long as iOS allows after leaving the app (about
                // 30 seconds), so a change just saved still reaches the other devices.
                let extra = BackgroundTime()
                extra.id = UIApplication.shared.beginBackgroundTask(withName: "InLines sync") {
                    // iOS calls this on the main thread when the time is up.
                    MainActor.assumeIsolated {
                        controller.stopIfInBackground()
                        extra.end()
                    }
                }
                DispatchQueue.main.asyncAfter(deadline: .now() + 25) {
                    controller.stopIfInBackground()
                    extra.end()
                }
            default:
                break
            }
            #endif
        }
        #if os(macOS)
        MenuBarExtra("InLines", systemImage: "lock.rotation", isInserted: $background) {
            MenuBarView().environmentObject(controller)
        }
        Settings {
            MacSettingsView().environmentObject(controller).frame(width: 600, height: 640)
        }
        #endif
    }

    #if os(iOS)
    /// Asks iOS for the next background runs. iOS decides when they happen.
    static func scheduleBackgroundWork() {
        let refresh = BGAppRefreshTaskRequest(identifier: refreshTaskId)
        refresh.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        try? BGTaskScheduler.shared.submit(refresh)
        let long = BGProcessingTaskRequest(identifier: processingTaskId)
        long.requiresNetworkConnectivity = true
        long.earliestBeginDate = Date(timeIntervalSinceNow: 60 * 60)
        try? BGTaskScheduler.shared.submit(long)
    }

    /// A background run: start the node (iOS may have launched the app just for this),
    /// give the other devices time to connect and exchange changes, then stop.
    static func runInBackground(_ task: BGTask, seconds: Double) {
        scheduleBackgroundWork()
        task.expirationHandler = {
            Task { @MainActor in NodeController.shared.stopIfInBackground() }
        }
        Task { @MainActor in
            let controller = NodeController.shared
            controller.open()
            await controller.waitUntilOpen(timeout: 8)
            controller.backgroundSync(seconds: seconds) {
                Task { @MainActor in
                    controller.stopIfInBackground()
                    task.setTaskCompleted(success: true)
                }
            }
        }
    }
    #endif
}

#if os(iOS)
/// The extra time iOS grants after leaving the app; ended once.
@MainActor
final class BackgroundTime {
    var id = UIBackgroundTaskIdentifier.invalid

    func end() {
        guard id != .invalid else { return }
        UIApplication.shared.endBackgroundTask(id)
        id = .invalid
    }
}
#endif

#if os(macOS)
struct MenuBarView: View {
    @EnvironmentObject var c: NodeController
    var body: some View {
        let connected = c.devices.filter(\.connected).count
        Text(c.running ? trf("%1$d of %2$d devices connected", connected, c.devices.filter { !$0.paused }.count) : tr("Stopped"))
        Divider()
        ForEach(c.vaults, id: \.id) { v in
            Text(verbatim: "\(v.label): " + trn("%d database", "%d databases", Int(v.fileCount)) + (v.lastError == nil ? "" : " ⚠︎"))
        }
        Divider()
        Button(tr("Sync now")) { c.rescan() }
        Button(tr("Quit InLines")) { NSApplication.shared.terminate(nil) }
    }
}
#endif
