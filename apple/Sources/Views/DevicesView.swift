// SPDX-License-Identifier: GPL-3.0-or-later
import SwiftUI
import CoreImage.CIFilterBuiltins

struct DevicesView: View {
    @EnvironmentObject var c: NodeController
    @State private var showInvite = false
    @State private var showJoin = false
    @State private var removing: Device?

    var body: some View {
        NavigationStack {
            List {
                Section(tr("This device")) {
                    LabeledContent(tr("Name")) {
                        TextField(tr("Name"), text: Binding(get: { c.deviceName }, set: { c.deviceName = $0 }))
                            .multilineTextAlignment(.trailing)
                            .onSubmit { c.rename(c.deviceName) }
                    }
                    VStack(alignment: .leading, spacing: 4) {
                        Text(tr("Device ID")).font(.caption).foregroundStyle(.secondary)
                        Text(c.deviceId).font(.caption.monospaced()).textSelection(.enabled)
                    }
                    VStack(alignment: .leading, spacing: 4) {
                        Text(tr("Reachable at")).font(.caption).foregroundStyle(.secondary)
                        Text(c.addresses.isEmpty ? tr("Not listening") : c.addresses.joined(separator: "\n"))
                            .font(.caption.monospaced()).textSelection(.enabled)
                    }
                }
                .themedRows()
                Section {
                    Button { showInvite = true } label: { Label(tr("Show a pairing code"), systemImage: "qrcode") }
                    Button { showJoin = true } label: {
                        #if os(iOS)
                        Label(tr("Scan a pairing code"), systemImage: "qrcode.viewfinder")
                        #else
                        Label(tr("Paste a pairing code"), systemImage: "doc.on.clipboard")
                        #endif
                    }
                } header: {
                    Text(tr("Pair a device"))
                } footer: {
                    Text(tr("Show the code on one device and scan it with the other. A code works once and expires in 15 minutes."))
                }
                .themedRows()
                Section {
                    if c.devices.isEmpty {
                        Text(tr("No paired devices yet.")).foregroundStyle(.secondary)
                    }
                    ForEach(c.devices, id: \.id) { d in
                        DeviceRow(device: d) { on in c.setPaused(d, !on) }
                            .swipeActions {
                                Button(tr("Remove"), role: .destructive) { removing = d }
                            }
                            .contextMenu {
                                Button(d.paused ? tr("Resume") : tr("Pause")) { c.setPaused(d, !d.paused) }
                                Button(tr("Remove"), role: .destructive) { removing = d }
                            }
                    }
                } header: {
                    Text(tr("Paired devices"))
                } footer: {
                    Text(tr("Only devices paired with a one-time code can connect. Every connection is authenticated with Ed25519 + ML-DSA-65 and encrypted with a post-quantum key exchange. Switch a device off to pause it; tap it to remove it."))
                }
                .themedRows()
            }
            .themedBackground()
            .navigationTitle(tr("Devices"))
            .sheet(isPresented: $showInvite) { InviteSheet().environmentObject(c) }
            .sheet(isPresented: $showJoin) { JoinSheet().environmentObject(c) }
            .confirmationDialog(trf("Remove %1$s?", removing?.name ?? ""), isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), titleVisibility: .visible) {
                Button(tr("Remove device"), role: .destructive) { if let d = removing { c.removeDevice(d) }; removing = nil }
            } message: {
                Text(tr("Remove it so it can no longer connect. You can pair it again later."))
            }
        }
    }
}

struct DeviceRow: View {
    let device: Device
    let setActive: (Bool) -> Void
    var body: some View {
        HStack(spacing: 12) {
            Circle()
                .fill(device.paused ? Color.secondary : (device.connected ? Theme.green : Theme.yellow))
                .frame(width: 10, height: 10)
            VStack(alignment: .leading, spacing: 2) {
                Text(device.name).font(.headline)
                Text(verbatim: "\(device.shortId) · " + status)
                    .font(.caption).foregroundStyle(.secondary)
                if !device.connected && !device.paused, let why = device.lastError {
                    Text(why).font(.caption).foregroundStyle(Theme.red)
                }
                if !device.connected && !device.paused && !device.addresses.isEmpty {
                    Text(trf("Trying: %1$s", device.addresses.joined(separator: ", ")))
                        .font(.caption).foregroundStyle(.secondary)
                }
            }
            Spacer()
            Toggle(tr("Synchronize with this device"), isOn: Binding(get: { !device.paused }, set: setActive))
                .labelsHidden()
                .greenSwitch()
        }
    }

    private var status: String {
        if device.paused { return tr("paused") }
        if device.connected {
            if let addr = device.currentAddress { return tr("connected") + " · " + addr }
            return tr("connected")
        }
        return tr("not connected")
    }
}

enum QRCode {
    static func image(_ text: String) -> CGImage? {
        let f = CIFilter.qrCodeGenerator()
        f.message = Data(text.utf8)
        f.correctionLevel = "M"
        guard let out = f.outputImage?.transformed(by: CGAffineTransform(scaleX: 8, y: 8)) else { return nil }
        return CIContext().createCGImage(out, from: out.extent)
    }
}

struct InviteSheet: View {
    @EnvironmentObject var c: NodeController
    @Environment(\.dismiss) private var dismiss
    @State private var uri: String?

    var body: some View {
        NavigationStack {
            VStack(spacing: 20) {
                if let uri, let img = QRCode.image(uri) {
                    Image(decorative: img, scale: 1)
                        .interpolation(.none)
                        .resizable()
                        .scaledToFit()
                        .frame(maxWidth: 280)
                        .padding()
                        .background(Color.white, in: RoundedRectangle(cornerRadius: 16))
                    Text(tr("Scan with InLines on the other device. Works once, expires in 15 minutes."))
                        .multilineTextAlignment(.center).font(.callout)
                    Text(trf("This device: %1$s", c.shortDeviceId)).font(.caption.monospaced()).foregroundStyle(.secondary)
                    ShareLink(item: uri) { Label(tr("Send pairing code"), systemImage: "square.and.arrow.up") }
                    Text(tr("Send it only through a channel you trust.")).font(.caption).foregroundStyle(.secondary)
                } else {
                    ProgressView()
                }
            }
            .padding()
            #if os(macOS)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .foregroundStyle(Theme.text)
            .background(Theme.row)
            .tint(Theme.accent)
            #endif
            .navigationTitle(tr("Pair a device"))
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button(tr("Done")) { dismiss() } } }
            .task { uri = await c.createInvite() }
        }
        #if os(macOS)
        .frame(width: 420, height: 560)
        #endif
    }
}

struct JoinSheet: View {
    @EnvironmentObject var c: NodeController
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var preview: InvitePreview?
    @State private var error: String?
    @State private var scanning = false

    var body: some View {
        NavigationStack {
            Form {
                #if os(iOS)
                Section {
                    Button { scanning = true } label: { Label(tr("Scan a pairing code"), systemImage: "qrcode.viewfinder") }
                }
                #endif
                Section(tr("Or paste the pairing code")) {
                    TextField("inlines://pair?…", text: $text, axis: .vertical)
                        .font(.caption.monospaced())
                        .onChange(of: text) { _, t in check(t) }
                }
                .macThemedRows()
                if let p = preview {
                    Section {
                        LabeledContent(tr("Device"), value: p.name)
                        LabeledContent(tr("ID"), value: p.shortId).font(.body.monospaced())
                        Button(trf("Pair with %1$s", p.name)) { c.join(uri: text); dismiss() }
                            .buttonStyle(.borderedProminent)
                    } footer: {
                        Text(tr("Check that the other device shows the same ID."))
                    }
                    .macThemedRows()
                } else if let error {
                    Section { Text(error).foregroundStyle(.red) }
                }
            }
            #if os(macOS)
            .formStyle(.grouped)
            .themedBackground()
            .tint(Theme.accent)
            #endif
            .navigationTitle(tr("Pairing code"))
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button(tr("Cancel")) { dismiss() } } }
            #if os(iOS)
            .sheet(isPresented: $scanning) {
                QRScannerView { code in
                    scanning = false
                    text = code
                }
                .ignoresSafeArea()
            }
            #endif
        }
        #if os(macOS)
        .frame(width: 460, height: 380)
        #endif
    }

    private func check(_ t: String) {
        do {
            preview = try previewInvite(uri: t.trimmingCharacters(in: .whitespacesAndNewlines))
            error = nil
        } catch {
            preview = nil
            self.error = t.isEmpty ? nil : tr("This is not a valid InLines pairing code.")
        }
    }
}
