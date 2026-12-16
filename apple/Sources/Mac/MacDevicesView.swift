// SPDX-License-Identifier: GPL-3.0-or-later
// Mac: the Devices page, laid out like the Linux app's: this device, pairing, paired devices.

#if os(macOS)
import SwiftUI

struct MacDevicesView: View {
    @EnvironmentObject var c: NodeController
    @State private var name = ""
    @State private var editingName = false
    @FocusState private var nameFocused: Bool
    @State private var copied = false
    @State private var showInvite = false
    @State private var showJoin = false
    @State private var removing: Device?

    var body: some View {
        MacPage {
            MacGroup(title: tr("This device")) {
                if editingName {
                    MacRow(title: tr("Device name")) {
                        EmptyView()
                    } trailing: {
                        TextField(tr("Device name"), text: $name)
                            .textFieldStyle(.roundedBorder)
                            .frame(maxWidth: 300)
                            .focused($nameFocused)
                            .onSubmit(saveName)
                            .onExitCommand { name = c.deviceName; editingName = false }
                        Button(action: saveName) {
                            Image(systemName: "checkmark").foregroundStyle(Theme.accent)
                        }
                        .buttonStyle(.borderless)
                        .help(tr("Save"))
                    }
                } else {
                    MacPropertyRow(title: tr("Device name"), value: c.deviceName) {
                        Button {
                            name = c.deviceName
                            editingName = true
                            nameFocused = true
                        } label: {
                            Image(systemName: "pencil").foregroundStyle(Theme.text)
                        }
                        .buttonStyle(.borderless)
                        .help(tr("Device name"))
                    }
                }
                MacLine()
                MacPropertyRow(title: tr("Device ID"), value: c.deviceId, monospaced: true) {
                    Button {
                        Mac.copy(c.deviceId)
                        copied = true
                        Task { @MainActor in
                            try? await Task.sleep(nanoseconds: 1_500_000_000)
                            copied = false
                        }
                    } label: {
                        Image(systemName: copied ? "checkmark" : "doc.on.doc").foregroundStyle(Theme.accent)
                    }
                    .buttonStyle(.borderless)
                    .help(copied ? tr("Device ID copied") : tr("Copy"))
                }
                MacLine()
                MacPropertyRow(title: tr("Reachable at"),
                               value: c.addresses.isEmpty ? tr("Not listening") : c.addresses.joined(separator: "\n"),
                               monospaced: !c.addresses.isEmpty)
            }

            MacGroup(title: tr("Pair a device"),
                     note: tr("Show the code on one device and scan it with the other. A code works once and expires in 15 minutes.")) {
                MacActionRow(title: tr("Show a pairing code"), systemImage: "qrcode") { showInvite = true }
                MacDivider()
                MacActionRow(title: tr("Paste a pairing code"), systemImage: "doc.on.clipboard") { showJoin = true }
            }

            MacGroup(title: tr("Paired devices"),
                     note: tr("Only devices paired with a one-time code can connect. Every connection is authenticated with Ed25519 + ML-DSA-65 and encrypted with a post-quantum key exchange. Switch a device off to pause it; tap it to remove it.")) {
                if c.devices.isEmpty {
                    MacRow(title: tr("No paired devices yet."),
                           subtitle: tr("Choose “Show a pairing code” and scan it with InLines on your other device.")) {
                        IconTile(systemName: "laptopcomputer.and.iphone")
                    } trailing: { EmptyView() }
                }
                ForEach(Array(c.devices.enumerated()), id: \.element.id) { i, d in
                    if i > 0 { MacDivider() }
                    deviceRow(d)
                }
            }
        }
        .onAppear { name = c.deviceName }
        .onChange(of: c.deviceName) { _, new in name = new }
        .sheet(isPresented: $showInvite) { InviteSheet().environmentObject(c) }
        .sheet(isPresented: $showJoin) { JoinSheet().environmentObject(c) }
        .confirmationDialog(trf("Remove %1$s?", removing?.name ?? ""),
                            isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
                            titleVisibility: .visible) {
            Button(tr("Remove device"), role: .destructive) {
                if let d = removing { c.removeDevice(d) }
                removing = nil
            }
        } message: {
            Text(tr("Remove it so it can no longer connect. You can pair it again later."))
        }
    }

    private func saveName() {
        let n = name.trimmingCharacters(in: .whitespaces)
        editingName = false
        guard !n.isEmpty, n != c.deviceName else { name = c.deviceName; return }
        c.deviceName = n
        c.rename(n)
    }

    private func deviceRow(_ d: Device) -> some View {
        var lines = [d.shortId + " · " + status(d)]
        if !d.connected && !d.paused, let why = d.lastError { lines.append(why) }
        if !d.connected && !d.paused && !d.addresses.isEmpty {
            lines.append(trf("Trying: %1$s", d.addresses.joined(separator: ", ")))
        }
        return MacRow(title: d.name, subtitle: lines.joined(separator: "\n")) {
            StatusDot(color: d.paused ? Theme.secondary : (d.connected ? Theme.green : Theme.yellow))
        } trailing: {
            Toggle(tr("Synchronize with this device"), isOn: Binding(
                get: { !d.paused },
                set: { c.setPaused(d, !$0) }
            ))
            .labelsHidden()
            .greenSwitch()
            .help(tr("Synchronize with this device"))
        }
        .onTapGesture { removing = d }
        .contextMenu {
            Button(d.paused ? tr("Resume") : tr("Pause")) { c.setPaused(d, !d.paused) }
            Button(tr("Remove"), role: .destructive) { removing = d }
        }
    }

    private func status(_ d: Device) -> String {
        if d.paused { return tr("paused") }
        if d.connected {
            if let addr = d.currentAddress { return tr("connected") + " · " + addr }
            return tr("connected")
        }
        return tr("not connected")
    }
}
#endif
