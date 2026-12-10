// SPDX-License-Identifier: GPL-3.0-or-later
import SwiftUI

/// Settings, laid out like SaveKey's.
struct SettingsView: View {
    @EnvironmentObject var c: NodeController
    @AppStorage("appearance") private var appearance = AppAppearance.system.rawValue
    @State private var language = AppLanguage.chosen ?? ""
    @State private var showRestartNotice = false
    private let info = securityInfo()
    private static let repo = "https://github.com/Solo-in-Code/InLines"

    var body: some View {
        NavigationStack {
            Form {
                #if os(iOS)
                Section {
                    Button(tr("Background App Refresh")) {
                        if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
                    }
                } header: {
                    Text(tr("Background"))
                } footer: {
                    Text(tr("iPhone does not let apps stay connected in the background. InLines synchronizes while it is open, for about half a minute after you leave it, and from time to time when iOS wakes it, more often at night while charging. Keep Background App Refresh on for InLines and do not close it from the app switcher. Changes from your other devices wait there until then, so nothing is lost."))
                }
                .themedRows()
                #endif

                Section {
                    Toggle(tr("Accept incoming connections"), isOn: setting(\.listen)).greenSwitch()
                    #if os(macOS)
                    Toggle(tr("Find paired devices on this network"), isOn: setting(\.discovery)).greenSwitch()
                    #endif
                    LabeledContent(tr("Port"), value: c.port.map { String($0) } ?? tr("Not listening"))
                } header: {
                    Text(tr("Network"))
                }
                .themedRows()

                Section {
                    Stepper(trf("Versions kept per database: %1$d", c.settings.versionsToKeep), value: Binding(
                        get: { Int(c.settings.versionsToKeep) },
                        set: { var s = c.settings; s.versionsToKeep = UInt32(max(1, min(100, $0))); c.save(settings: s) }
                    ), in: 1...100)
                    Toggle(tr("Apply deletions from other devices"), isOn: setting(\.propagateDeletes)).greenSwitch()
                } header: {
                    Text(tr("Files"))
                } footer: {
                    Text(tr("Deleted databases are always kept in the history"))
                }
                .themedRows()

                Section {
                    Picker(tr("Appearance"), selection: $appearance) {
                        ForEach(AppAppearance.allCases) { Text($0.label).tag($0.rawValue) }
                    }
                } header: {
                    Text(tr("Display"))
                }
                .themedRows()

                Section {
                    Picker(tr("Language"), selection: Binding(get: { language }, set: { changeLanguage($0) })) {
                        Text(tr("Same as system")).tag("")
                        ForEach(AppLanguage.supported, id: \.self) { code in
                            Text(AppLanguage.displayName(code)).tag(code)
                        }
                    }
                } header: {
                    Text(tr("Language"))
                } footer: {
                    #if os(iOS)
                    Text(tr("Changes the language of InLines only. You can also change it in iPhone Settings › Apps › InLines › Language."))
                    #else
                    Text(tr("Changes the language of InLines only, after restarting it."))
                    #endif
                }
                .themedRows()

                Section {
                    LabeledContent(tr("Key exchange"), value: info.keyExchange)
                    LabeledContent(tr("Device identity"), value: info.signatures)
                    LabeledContent(tr("Encryption"), value: info.ciphers)
                    LabeledContent(tr("Local state"), value: "\(info.atRest) (Keychain)")
                } header: {
                    Text(tr("Security"))
                } footer: {
                    Text(tr("InLines never sees your KeePass master password. It moves your encrypted databases directly between your own devices, without any server."))
                }
                .themedRows()

                Section {
                    LabeledContent(tr("Version"), value: Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")
                    LabeledContent(tr("Core"), value: info.coreVersion)
                    LabeledContent(tr("Edition"), value: NodeController.isFreeBuild ? tr("Free (direct install)") : "App Store")
                } header: {
                    Text(tr("About"))
                }
                .themedRows()

                Section {
                    Link(destination: URL(string: "https://www.gnu.org/licenses/gpl-3.0.html")!) {
                        Label(tr("View the license"), systemImage: "doc.text")
                    }
                    Link(destination: URL(string: "\(Self.repo)/blob/main/APP_STORE_EXCEPTION.md")!) {
                        Label(tr("App store permission"), systemImage: "checkmark.seal")
                    }
                    Link(destination: URL(string: Self.repo)!) {
                        Label(tr("Source code"), systemImage: "chevron.left.forwardslash.chevron.right")
                    }
                } header: {
                    Text(tr("License"))
                } footer: {
                    VStack(alignment: .leading, spacing: 8) {
                        Text(tr("© 2026 the InLines contributors"))
                        Text(tr("InLines is free software: you can share and change it under the terms of the GNU General Public License, version 3 or (at your option) any later version, with an additional permission for app stores. It comes with absolutely no warranty."))
                        Text(tr("The InLines logo is not covered by this license; all rights reserved."))
                    }
                }
                .themedRows()
            }
            .formStyle(.grouped)
            .themedBackground()
            .navigationTitle(tr("Settings"))
            .alert(tr("Restart InLines"), isPresented: $showRestartNotice) {
                Button(tr("OK"), role: .cancel) {}
            } message: {
                Text(tr("To see InLines in the new language, close it and open it again."))
            }
        }
    }

    private func setting(_ kp: WritableKeyPath<NodeSettings, Bool>) -> Binding<Bool> {
        Binding(
            get: { c.settings[keyPath: kp] },
            set: { var s = c.settings; s[keyPath: kp] = $0; c.save(settings: s) }
        )
    }

    /// Stores the language for InLines only (where the system keeps its per-app language).
    private func changeLanguage(_ code: String) {
        guard code != language else { return }
        language = code
        AppLanguage.choose(code.isEmpty ? nil : code)
        showRestartNotice = true
    }
}
