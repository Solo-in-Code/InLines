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
                Section("This device") {
                    LabeledContent("Name") {
                        TextField("Name", text: Binding(get: { c.deviceName }, set: { c.deviceName = $0 }))
                            .multilineTextAlignment(.trailing)
                            .onSubmit { c.rename(c.deviceName) }
                    }
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Device ID").font(.caption).foregroundStyle(.secondary)
                        Text(c.deviceId).font(.caption.monospaced()).textSelection(.enabled)
                    }
                    if !c.addresses.isEmpty {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Reachable at").font(.caption).foregroundStyle(.secondary)
                            Text(c.addresses.joined(separator: "\n")).font(.caption.monospaced()).textSelection(.enabled)
                        }
                    }
                }
                Section {
                    if c.devices.isEmpty {
                        Text("No paired devices yet.").foregroundStyle(.secondary)
                    }
                    ForEach(c.devices, id: \.id) { d in
                        DeviceRow(device: d)
                            .swipeActions {
                                Button("Remove", role: .destructive) { removing = d }
                                Button(d.paused ? "Resume" : "Pause") { c.setPaused(d, !d.paused) }
                            }
                            .contextMenu {
                                Button(d.paused ? "Resume" : "Pause") { c.setPaused(d, !d.paused) }
                                Button("Remove", role: .destructive) { removing = d }
                            }
                    }
                } header: {
                    Text("Paired devices")
                } footer: {
                    Text("Only devices paired with a one-time invitation can connect. Each connection is authenticated with Ed25519 and ML-DSA-65 signatures.")
                }
            }
            .navigationTitle("Devices")
            .toolbar {
                ToolbarItemGroup(placement: .primaryAction) {
                    Button { showJoin = true } label: { Label("Join", systemImage: "qrcode.viewfinder") }
                    Button { showInvite = true } label: { Label("Pair", systemImage: "plus") }
                }
            }
            .sheet(isPresented: $showInvite) { InviteSheet().environmentObject(c) }
            .sheet(isPresented: $showJoin) { JoinSheet().environmentObject(c) }
            .confirmationDialog("Remove \(removing?.name ?? "")?", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), titleVisibility: .visible) {
                Button("Remove", role: .destructive) { if let d = removing { c.removeDevice(d) }; removing = nil }
            } message: {
                Text("It will no longer be able to connect. You can pair it again later.")
            }
        }
    }
}

struct DeviceRow: View {
    let device: Device
    var body: some View {
        HStack(spacing: 12) {
            Circle()
                .fill(device.paused ? Color.gray : (device.connected ? Color.green : Color.orange))
                .frame(width: 10, height: 10)
            VStack(alignment: .leading, spacing: 2) {
                Text(device.name).font(.headline)
                Text(device.shortId).font(.caption.monospaced()).foregroundStyle(.secondary)
                Text(device.paused ? "Paused" : (device.connected ? "Connected · \(device.currentAddress ?? "")" : "Not connected"))
                    .font(.caption).foregroundStyle(.secondary)
                if !device.connected && !device.paused, let why = device.lastError {
                    Text(why).font(.caption).foregroundStyle(.red)
                }
            }
        }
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
                    Text("Scan with InLines on your other device. The code works once and expires in 15 minutes.")
                        .multilineTextAlignment(.center).font(.callout)
                    Text("This device: \(c.shortDeviceId)").font(.caption.monospaced()).foregroundStyle(.secondary)
                    ShareLink(item: uri) { Label("Send invitation", systemImage: "square.and.arrow.up") }
                    Text("Send it only through a channel you trust.").font(.caption).foregroundStyle(.secondary)
                } else {
                    ProgressView()
                }
            }
            .padding()
            .navigationTitle("Pair a device")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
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
                    Button { scanning = true } label: { Label("Scan QR code", systemImage: "qrcode.viewfinder") }
                }
                #endif
                Section("Or paste the invitation") {
                    TextField("inlines://pair?…", text: $text, axis: .vertical)
                        .font(.caption.monospaced())
                        .onChange(of: text) { _, t in check(t) }
                }
                if let p = preview {
                    Section {
                        LabeledContent("Device", value: p.name)
                        LabeledContent("ID", value: p.shortId).font(.body.monospaced())
                        Button("Pair with \(p.name)") { c.join(uri: text); dismiss() }
                            .buttonStyle(.borderedProminent)
                    } footer: {
                        Text("Check that the other device shows the same ID.")
                    }
                } else if let error {
                    Section { Text(error).foregroundStyle(.red) }
                }
            }
            .navigationTitle("Join a device")
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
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
            self.error = t.isEmpty ? nil : NodeController.describe(error)
        }
    }
}
