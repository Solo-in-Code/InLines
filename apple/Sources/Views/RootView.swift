// SPDX-License-Identifier: GPL-3.0-or-later
import SwiftUI

struct RootView: View {
    @EnvironmentObject var c: NodeController
    @AppStorage("appearance") private var appearance = AppAppearance.system.rawValue
    @State private var offerToReview: VaultOffer?

    var body: some View {
        Group {
            if let err = c.startupError {
                ContentUnavailableView {
                    Label(tr("InLines cannot start"), systemImage: "exclamationmark.triangle")
                } description: {
                    Text(err)
                } actions: {
                    Button(tr("Try again")) { c.open() }
                }
            } else {
                #if os(macOS)
                MacRootView()
                #else
                TabView {
                    VaultsView()
                        .tabItem { Label(tr("Vaults"), systemImage: "lock.doc") }
                    DevicesView()
                        .tabItem { Label(tr("Devices"), systemImage: "laptopcomputer.and.iphone") }
                    SettingsView()
                        .tabItem { Label(tr("Settings"), systemImage: "gearshape") }
                }
                #endif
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
            Alert(title: Text(verbatim: "InLines"), message: Text(n.text))
        }
        .preferredColorScheme(AppAppearance(rawValue: appearance)?.colorScheme)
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
        HStack(spacing: 12) {
            IconTile(systemName: "tray.and.arrow.down")
            Text(trf("%1$s wants to share “%2$s” with you", offer.deviceName, offer.label))
                .foregroundStyle(Theme.text)
                .lineLimit(2)
            Spacer()
            Button(tr("Review"), action: review).buttonStyle(.borderedProminent)
        }
        .padding(12)
        .background(Theme.row, in: RoundedRectangle(cornerRadius: 22, style: .continuous))
        .shadow(color: .black.opacity(0.08), radius: 6, y: 2)
        .padding(.horizontal)
    }
}

struct OfferSheet: View {
    @EnvironmentObject var c: NodeController
    @Environment(\.dismiss) private var dismiss
    let offer: VaultOffer
    @State private var picking = false
    @State private var picker = FolderPicker.existingVault
    #if os(macOS)
    @State private var choosingRoot = false
    #endif

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    LabeledContent(tr("Vault"), value: offer.label)
                    LabeledContent(tr("From"), value: offer.deviceName)
                } footer: {
                    Text(tr("Only accept vaults from your own devices. The databases stay encrypted with your KeePass master password; InLines never sees it."))
                }
                .themedRows()
                Section {
                    #if os(iOS)
                    Button(tr("Keep in InLines (visible in the Files app)")) {
                        c.accept(offer, folder: nil); dismiss()
                    }
                    #endif
                    #if os(macOS)
                    Button(tr("Keep in InLines Vaults")) {
                        if c.vaultsRoot == nil { choosingRoot = true } else { c.accept(offer, folder: nil); dismiss() }
                    }
                    #endif
                    Button(tr("Choose folder…")) { picker = .existingVault; picking = true }
                    Button(tr("Ignore"), role: .destructive) { c.dismiss(offer); dismiss() }
                }
                .themedRows()
            }
            .formStyle(.grouped)
            .themedBackground()
            #if os(macOS)
            .tint(Theme.accent)
            #endif
            .navigationTitle(tr("Shared vault"))
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button(tr("Later")) { dismiss() } } }
            .fileImporter(isPresented: $picking, allowedContentTypes: [.folder]) { result in
                guard case .success(let url) = result else { return }
                switch picker {
                case .existingVault:
                    c.accept(offer, folder: url)
                case .vaultsRoot:
                    #if os(macOS)
                    c.setVaultsRoot(url)
                    c.accept(offer, folder: nil)
                    #endif
                    break
                }
                dismiss()
            }
            #if os(macOS)
            .alert(Text(verbatim: "InLines Vaults"), isPresented: $choosingRoot) {
                Button(tr("Choose folder…")) { picker = .vaultsRoot; picking = true }
                Button(tr("Cancel"), role: .cancel) {}
            } message: {
                Text(vaultsRootExplanation)
            }
            #endif
        }
        #if os(macOS)
        .frame(width: 460, height: 380)
        #endif
    }
}
