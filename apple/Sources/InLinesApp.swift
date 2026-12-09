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

    static let refreshTaskId = "app.inlines.sync"

    init() {
        #if os(iOS)
        BGTaskScheduler.shared.register(forTaskWithIdentifier: Self.refreshTaskId, using: nil) { task in
            Self.handleRefresh(task)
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
                controller.start()
            case .background:
                Self.scheduleRefresh()
                // Finish in-flight transfers, then close all connections.
                let id = UIApplication.shared.beginBackgroundTask(withName: "InLines sync")
                DispatchQueue.main.asyncAfter(deadline: .now() + 20) {
                    controller.stop()
                    UIApplication.shared.endBackgroundTask(id)
                }
            default:
                break
            }
            #endif
        }
        #if os(macOS)
        MenuBarExtra("InLines", systemImage: "lock.rotation") {
            MenuBarView().environmentObject(controller)
        }
        Settings {
            SettingsView().environmentObject(controller).frame(width: 520, height: 620)
        }
        #endif
    }

    #if os(iOS)
    static func scheduleRefresh() {
        let req = BGAppRefreshTaskRequest(identifier: refreshTaskId)
        req.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        try? BGTaskScheduler.shared.submit(req)
    }

    static func handleRefresh(_ task: BGTask) {
        scheduleRefresh()
        Task { @MainActor in
            let controller = NodeController.shared
            controller.open()
            controller.backgroundSync(seconds: 12) {
                Task { @MainActor in
                    controller.stop()
                    task.setTaskCompleted(success: true)
                }
            }
        }
        task.expirationHandler = {
            Task { @MainActor in NodeController.shared.stop() }
        }
    }
    #endif
}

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
