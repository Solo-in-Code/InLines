// SPDX-License-Identifier: GPL-3.0-or-later
import SwiftUI

struct RootView: View {
    @EnvironmentObject var c: NodeController
    @State private var offerToReview: VaultOffer?

    var body: some View {
        Group {
            if let err = c.startupError {
                ContentUnavailableView {
                    Label("In Lines cannot start", systemImage: "exclamationmark.triangle")
                } description: {
                    Text(err)
                }
            } else {
                TabView {
                    VaultsView()
                        .tabItem { Label("Vaults", systemImage: "lock.doc") }
                    DevicesView()
                        .tabItem { Label("Devices", systemImage: "laptopcomputer.and.iphone") }
                    SecurityView()
                        .tabItem { Label("Security", systemImage: "checkmark.shield") }
                }
            }
        }
        .safeAreaInset(edge: .top) {
            if let o = c.offers.first {
                OfferBanner(offer: o) { offerToReview = o }
            }
        }
        .sheet(item: $offerToReview) { o in
            OfferSheet(offer: o).environmentObject(c)
        }
        .alert(item: Binding(get: { c.notice.map(Notice.init) }, set: { _ in c.notice = nil })) { n in
            Alert(title: Text("In Lines"), message: Text(n.text))
        }
        #if os(macOS)
        .frame(minWidth: 720, minHeight: 520)
        #endif
    }
}

struct Notice: Identifiable {
    let text: String
    var id: String { text }
}

extension VaultOffer: Identifiable {
    public var id: String { deviceId + vaultId }
}

struct OfferBanner: View {
    let offer: VaultOffer
    let review: () -> Void
    var body: some View {
        HStack {
            Image(systemName: "tray.and.arrow.down")
            Text("\(offer.deviceName) wants to share “\(offer.label)”")
                .lineLimit(2)
            Spacer()
            Button("Review", action: review).buttonStyle(.borderedProminent)
        }
        .padding(10)
        .background(.thinMaterial, in: RoundedRectangle(cornerRadius: 12))
        .padding(.horizontal)
    }
}

struct OfferSheet: View {
    @EnvironmentObject var c: NodeController
    @Environment(\.dismiss) private var dismiss
    let offer: VaultOffer
    @State private var picking = false

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LabeledContent("Vault", value: offer.label)
                    LabeledContent("From", value: offer.deviceName)
                } footer: {
                    Text("Only accept vaults from your own devices. The databases stay encrypted with your KeePass master password; In Lines never sees it.")
                }
                Section {
                    #if os(iOS)
                    Button("Keep in In Lines (visible in the Files app)") {
                        c.accept(offer, folder: nil); dismiss()
                    }
                    #endif
                    Button("Choose a folder…") { picking = true }
                    Button("Ignore", role: .destructive) { c.dismiss(offer); dismiss() }
                }
            }
            .navigationTitle("Shared vault")
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Later") { dismiss() } } }
            .fileImporter(isPresented: $picking, allowedContentTypes: [.folder]) { result in
                if case .success(let url) = result { c.accept(offer, folder: url); dismiss() }
            }
        }
        #if os(macOS)
        .frame(width: 460, height: 340)
        #endif
    }
}
