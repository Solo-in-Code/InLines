// SPDX-License-Identifier: GPL-3.0-or-later
// Mac: Settings › Background › Synchronize in the background, as on Linux and Windows.
// On: InLines stays in the menu bar after its window closes and starts when you log in.
// Off: no menu bar icon, no login item, and closing the window quits InLines.

#if os(macOS)
import AppKit
import ServiceManagement

enum MacBackground {
    static let key = "background"

    static var isOn: Bool {
        UserDefaults.standard.object(forKey: key) as? Bool ?? true
    }

    /// Adds or removes InLines from the login items to match the setting.
    static func apply() {
        let service = SMAppService.mainApp
        do {
            if isOn {
                if service.status != .enabled { try service.register() }
            } else if service.status == .enabled {
                try service.unregister()
            }
        } catch {
            NSLog("InLines: login item: %@", error.localizedDescription)
        }
    }
}

final class MacAppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        MacBackground.apply()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        !MacBackground.isOn
    }
}
#endif
