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
        case .vaults: return "lock.fill"
        case .devices: return "display"
        case .settings: return "line.3.horizontal"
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
        // As the Linux header bar: only the view switcher, no title beside it.
        .toolbar(removing: .title)
        .toolbar {
            ToolbarItem(placement: .principal) {
                // The view switcher, drawn like libadwaita's: icon and title, the page shown
                // on a light tint of the text colour.
                HStack(spacing: 4) {
                    ForEach(MacPageKind.allCases) { p in
                        Button { page = p } label: {
                            Label(p.title, systemImage: p.icon)
                                .labelStyle(.titleAndIcon)
                                .lineLimit(1)
                                .fixedSize()
                                .font(.system(size: 13, weight: page == p ? .semibold : .regular))
                                .foregroundStyle(Theme.text)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 5)
                                .background(page == p ? Theme.text.opacity(0.1) : Color.clear,
                                            in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(page == p ? .isSelected : [])
                    }
                }
            }
        }
        .toolbarBackground(Theme.background, for: .windowToolbar)
        .toolbarBackground(.visible, for: .windowToolbar)
        .tint(Theme.accent)
        .onAppear {
            Mac.styleWindows()
            Mac.applyScreenshotBlocking()
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didBecomeKeyNotification)) { _ in
            Mac.styleWindows()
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
