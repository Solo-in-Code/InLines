// SPDX-License-Identifier: GPL-3.0-or-later
// Mac: the window, like the Linux app's: a view switcher (Vaults, Devices, Settings) in the
// middle of the title bar and one page under it.

#if os(macOS)
import AppKit
import SwiftUI

enum MacPageKind: String, CaseIterable, Identifiable {
    case vaults, devices, settings
    var id: String { rawValue }

    var title: String {
        switch self {
        case .vaults: return tr("Vaults")
        case .devices: return tr("Devices")
        case .settings: return tr("Settings")
        }
    }

    var icon: String {
        switch self {
        case .vaults: return "lock.doc"
        case .devices: return "laptopcomputer.and.iphone"
        case .settings: return "gearshape"
        }
    }
}

struct MacRootView: View {
    @SceneStorage("page") private var page = MacPageKind.vaults

    var body: some View {
        Group {
            switch page {
            case .vaults: MacVaultsView()
            case .devices: MacDevicesView()
            case .settings: MacSettingsView()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Theme.background)
        .navigationTitle(Text(verbatim: "InLines"))
        .toolbar {
            ToolbarItem(placement: .principal) {
                Picker(selection: $page) {
                    ForEach(MacPageKind.allCases) { p in
                        Label(p.title, systemImage: p.icon).labelStyle(.titleAndIcon).tag(p)
                    }
                } label: {
                    Text(verbatim: "InLines")
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .fixedSize()
            }
        }
        .toolbarBackground(Theme.background, for: .windowToolbar)
        .onAppear { Mac.applyScreenshotBlocking() }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didBecomeKeyNotification)) { _ in
            Mac.applyScreenshotBlocking()
        }
        // ⌘1, ⌘2 and ⌘3 switch pages.
        .background {
            VStack {
                ForEach(Array(MacPageKind.allCases.enumerated()), id: \.element) { i, p in
                    Button("") { page = p }.keyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: .command)
                }
            }
            .opacity(0)
            .accessibilityHidden(true)
        }
    }
}
#endif
