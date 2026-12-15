// SPDX-License-Identifier: GPL-3.0-or-later
// Mac: Settings, laid out like the Linux app's (and SaveKey's): Network, Files, Display,
// Language, Security, About, License.

#if os(macOS)
import SwiftUI

struct MacSettingsView: View {
    @EnvironmentObject var c: NodeController
    @AppStorage("appearance") private var appearance = AppAppearance.system.rawValue
    @AppStorage("blockScreenshots") private var blockScreenshots = true
    @State private var language = AppLanguage.chosen ?? ""
    @State private var showRestartNotice = false
    private let info = securityInfo()
    private static let repo = "https://github.com/Solo-in-Code/InLines"

    var body: some View {
        MacPage {
            MacGroup(title: tr("Network")) {
                MacRow(title: tr("Accept incoming connections")) {
                    EmptyView()
                } trailing: {
                    Toggle(tr("Accept incoming connections"), isOn: setting(\.listen)).labelsHidden().greenSwitch()
                }
                MacLine()
                value(tr("Port"), c.port.map { String($0) } ?? tr("Not listening"))
                MacLine()
                MacRow(title: tr("Find paired devices on this network"),
                       subtitle: tr("Rotating tags only your paired devices recognise")) {
                    EmptyView()
                } trailing: {
                    Toggle(tr("Find paired devices on this network"), isOn: setting(\.discovery)).labelsHidden().greenSwitch()
                }
            }

            MacGroup(title: tr("Files")) {
                MacRow(title: tr("Versions kept per database")) {
                    EmptyView()
                } trailing: {
                    Text(verbatim: "\(c.settings.versionsToKeep)").monospacedDigit()
                    Stepper(tr("Versions kept per database"), value: Binding(
                        get: { Int(c.settings.versionsToKeep) },
                        set: { var s = c.settings; s.versionsToKeep = UInt32(max(1, min(100, $0))); c.save(settings: s) }
                    ), in: 1...100)
                    .labelsHidden()
                }
                MacLine()
                MacRow(title: tr("Apply deletions from other devices"),
                       subtitle: tr("Deleted databases are always kept in the history")) {
                    EmptyView()
                } trailing: {
                    Toggle(tr("Apply deletions from other devices"), isOn: setting(\.propagateDeletes)).labelsHidden().greenSwitch()
                }
            }

            MacGroup(title: tr("Display"),
                     note: tr("Hides InLines from screenshots, screen recordings and the recent apps preview, so pairing codes and device IDs stay private.")) {
                MacRow(title: tr("Appearance")) {
                    EmptyView()
                } trailing: {
                    Picker(tr("Appearance"), selection: $appearance) {
                        ForEach(AppAppearance.allCases) { Text($0.label).tag($0.rawValue) }
                    }
                    .labelsHidden()
                    .fixedSize()
                }
                MacLine()
                MacRow(title: tr("Block screenshots")) {
                    EmptyView()
                } trailing: {
                    Toggle(tr("Block screenshots"), isOn: $blockScreenshots).labelsHidden().greenSwitch()
                }
            }

            MacGroup(title: tr("Language"), note: tr("Changes the language of InLines only, after restarting it.")) {
                MacRow(title: tr("Language")) {
                    EmptyView()
                } trailing: {
                    Picker(tr("Language"), selection: Binding(get: { language }, set: { changeLanguage($0) })) {
                        Text(tr("Same as system")).tag("")
                        ForEach(AppLanguage.supported, id: \.self) { code in
                            Text(AppLanguage.displayName(code)).tag(code)
                        }
                    }
                    .labelsHidden()
                    .fixedSize()
                }
            }

            MacGroup(title: tr("Security"),
                     note: tr("InLines never sees your KeePass master password. It moves your encrypted databases directly between your own devices, without any server.")) {
                MacRow(tr("Key exchange"), subtitle: info.keyExchange)
                MacLine()
                MacRow(tr("Device identity"), subtitle: info.signatures)
                MacLine()
                MacRow(tr("Encryption"), subtitle: info.ciphers)
                MacLine()
                MacRow(tr("Local state"), subtitle: "\(info.atRest) (Keychain)")
            }

            MacGroup(title: tr("About")) {
                value(tr("Version"), Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")
                MacLine()
                value(tr("Core"), info.coreVersion)
                MacLine()
                value(tr("Edition"), NodeController.isFreeBuild ? tr("Free (direct install)") : "App Store")
            }

            MacGroup(title: tr("License"),
                     note: [
                        tr("© 2026 the InLines contributors"),
                        tr("InLines is free software: you can share and change it under the terms of the GNU General Public License, version 3 or (at your option) any later version, with an additional permission for app stores. It comes with absolutely no warranty."),
                        tr("The InLines logo is not covered by this license; all rights reserved."),
                     ].joined(separator: "\n\n")) {
                link(tr("View the license"), "doc.text", "https://www.gnu.org/licenses/gpl-3.0.html")
                MacDivider()
                link(tr("App store permission"), "checkmark.seal", "\(Self.repo)/blob/main/APP_STORE_EXCEPTION.md")
                MacDivider()
                link(tr("Source code"), "chevron.left.forwardslash.chevron.right", Self.repo)
            }
        }
        .onChange(of: blockScreenshots) { _, _ in Mac.applyScreenshotBlocking() }
        .alert(tr("Restart InLines"), isPresented: $showRestartNotice) {
            Button(tr("OK"), role: .cancel) {}
        } message: {
            Text(tr("To see InLines in the new language, close it and open it again."))
        }
    }

    private func value(_ title: String, _ value: String) -> some View {
        MacRow(title: title) { EmptyView() } trailing: {
            Text(value).foregroundStyle(Theme.secondary).textSelection(.enabled)
        }
    }

    private func link(_ title: String, _ icon: String, _ url: String) -> some View {
        Link(destination: URL(string: url)!) {
            MacRow(title: title, titleColor: Theme.accent) {
                Image(systemName: icon).foregroundStyle(Theme.accent)
            } trailing: {
                Image(systemName: "arrow.up.right").font(.caption).foregroundStyle(Theme.secondary)
            }
        }
        .buttonStyle(.plain)
    }

    private func setting(_ kp: WritableKeyPath<NodeSettings, Bool>) -> Binding<Bool> {
        Binding(
            get: { c.settings[keyPath: kp] },
            set: { var s = c.settings; s[keyPath: kp] = $0; c.save(settings: s) }
        )
    }

    /// Stores the language for InLines only.
    private func changeLanguage(_ code: String) {
        guard code != language else { return }
        language = code
        AppLanguage.choose(code.isEmpty ? nil : code)
        showRestartNotice = true
    }
}
#endif
