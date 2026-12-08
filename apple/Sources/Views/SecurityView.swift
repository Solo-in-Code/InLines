// SPDX-License-Identifier: GPL-3.0-or-later
import SwiftUI

struct SecurityView: View {
    @EnvironmentObject var c: NodeController
    private let info = securityInfo()

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LabeledContent("Key exchange", value: info.keyExchange)
                    LabeledContent("Device identity", value: info.signatures)
                    LabeledContent("Encryption", value: info.ciphers)
                    LabeledContent("Local state", value: info.atRest)
                } header: {
                    Text("Protection")
                } footer: {
                    Text("In Lines never sees your KeePass master password. It moves your encrypted .kdbx files directly between your own devices, without any server, and verifies every file before accepting it.")
                }

                Section("Network") {
                    Toggle("Accept incoming connections", isOn: setting(\.listen))
                    #if os(macOS)
                    Toggle("Find paired devices on this network", isOn: setting(\.discovery))
                    #endif
                    LabeledContent("Listening port", value: c.port.map { String($0) } ?? "—")
                }

                Section {
                    Stepper("Keep \(c.settings.versionsToKeep) versions", value: Binding(
                        get: { Int(c.settings.versionsToKeep) },
                        set: { var s = c.settings; s.versionsToKeep = UInt32(max(1, min(100, $0))); c.save(settings: s) }
                    ), in: 1...100)
                    Toggle("Apply deletions from other devices", isOn: setting(\.propagateDeletes))
                } header: {
                    Text("Files")
                } footer: {
                    Text("Deleted or replaced databases are always kept in the version history.")
                }

                Section("About") {
                    LabeledContent("Core version", value: info.coreVersion)
                    LabeledContent("Edition", value: NodeController.isFreeBuild ? "Free (direct install)" : "App Store")
                    Link("Source code", destination: URL(string: "https://github.com/Solo-in-Code/InLines")!)
                    Link("License: GNU GPL v3 or later", destination: URL(string: "https://github.com/Solo-in-Code/InLines/blob/main/LICENSE")!)
                    Link("App store permission", destination: URL(string: "https://github.com/Solo-in-Code/InLines/blob/main/APP_STORE_EXCEPTION.md")!)
                }
            }
            .formStyle(.grouped)
            .navigationTitle("Security")
        }
    }

    private func setting(_ kp: WritableKeyPath<NodeSettings, Bool>) -> Binding<Bool> {
        Binding(
            get: { c.settings[keyPath: kp] },
            set: { var s = c.settings; s[keyPath: kp] = $0; c.save(settings: s) }
        )
    }
}
