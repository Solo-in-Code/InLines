// SPDX-License-Identifier: GPL-3.0-or-later
// Mac: the Vaults page, laid out like the Linux app's. One group of vaults whose rows open in
// place (databases, sharing, folder, stop), the two New vault buttons under it, then the notes.

#if os(macOS)
import SwiftUI

struct MacVaultsView: View {
    @EnvironmentObject var c: NodeController
    @State private var expanded: Set<String> = []
    @State private var adding = false
    @State private var picking = false
    @State private var newLabel = tr("Passwords")
    @State private var picker = FolderPicker.existingVault
    @State private var choosingRoot = false
    @State private var afterRoot: AfterRoot = .nothing
    @State private var removing: Vault?
    @State private var history: HistoryTarget?

    var body: some View {
        MacPage {
            MacGroup(title: tr("Your vaults")) {
                if c.vaults.isEmpty {
                    MacRow(title: tr("No vaults yet"),
                           subtitle: tr("Add the folder that holds your .kdbx files, then share it with a paired device.")) {
                        IconTile(systemName: "lock.doc")
                    } trailing: { EmptyView() }
                }
                ForEach(Array(c.vaults.enumerated()), id: \.element.id) { i, v in
                    if i > 0 { MacLine() }
                    vaultRow(v)
                }
            }

            HStack(spacing: 12) {
                MacTwoLineButton(title: tr("New vault"), subtitle: tr("Outside InLines Vaults")) {
                    pick(.existingVault)
                }
                MacTwoLineButton(title: tr("New vault"), subtitle: tr("Inside InLines Vaults"), suggested: true) {
                    if c.vaultsRoot == nil { askRoot(then: .newVault) } else { adding = true }
                }
            }

            VStack(alignment: .leading, spacing: 10) {
                Text(tr("A vault is a folder of KeePass databases. Open them from KeePassXC or any KeePass app; saved changes are synchronized automatically."))
                Text(tr("Only .kdbx files are synchronized. Every received file is checked (SHA-256 and KeePass structure) before it replaces anything, and earlier versions are kept."))
                if c.vaultsRoot != nil {
                    HStack(spacing: 6) {
                        Text(verbatim: "InLines Vaults: \(c.vaultsRootDisplay)")
                        Button(tr("Change InLines Vaults folder…")) { askRoot(then: .nothing) }
                            .buttonStyle(.plain)
                            .foregroundStyle(Theme.accent)
                    }
                }
            }
            .font(.caption)
            .foregroundStyle(Theme.secondary)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 12)
        }
        .alert(Text(verbatim: "InLines Vaults"), isPresented: $choosingRoot) {
            Button(tr("Choose folder…")) { pick(.vaultsRoot) }
            Button(tr("Cancel"), role: .cancel) {}
        } message: {
            Text(vaultsRootExplanation)
        }
        .alert(tr("New vault"), isPresented: $adding) {
            TextField(tr("Name"), text: $newLabel)
            Button(tr("Create")) { c.addVaultInside(label: newLabel) }
            Button(tr("Cancel"), role: .cancel) {}
        } message: {
            Text(trf("The vault is a new folder in %1$s. Save or move your .kdbx files there.", c.vaultsRootDisplay))
        }
        .confirmationDialog(trf("Stop synchronizing “%1$s”?", removing?.label ?? ""),
                            isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
                            titleVisibility: .visible) {
            Button(tr("Stop"), role: .destructive) {
                if let v = removing { c.removeVault(v); expanded.remove(v.id) }
                removing = nil
            }
        } message: {
            Text(tr("Your files stay where they are, and your other devices keep their copies."))
        }
        .sheet(item: $history) { h in
            MacVersionsSheet(vaultId: h.vaultId, name: h.name).environmentObject(c)
        }
        .fileImporter(isPresented: $picking, allowedContentTypes: [.folder]) { result in
            guard case .success(let url) = result else { return }
            switch picker {
            case .existingVault:
                c.addVault(label: url.lastPathComponent, folder: url, remember: true)
            case .vaultsRoot:
                c.setVaultsRoot(url)
                if afterRoot == .newVault {
                    // Let the folder window close before the next question opens.
                    Task { @MainActor in
                        try? await Task.sleep(nanoseconds: 400_000_000)
                        adding = true
                    }
                }
                afterRoot = .nothing
            }
        }
    }

    private func pick(_ kind: FolderPicker) {
        picker = kind
        picking = true
    }

    private func askRoot(then next: AfterRoot) {
        afterRoot = next
        choosingRoot = true
    }

    // MARK: A vault

    @ViewBuilder
    private func vaultRow(_ v: Vault) -> some View {
        let files = (c.files[v.id] ?? []).filter { !$0.deleted }
        let shared = v.deviceIds.isEmpty
            ? tr("not shared yet")
            : trn("shared with %d device", "shared with %d devices", v.deviceIds.count)
        let open = expanded.contains(v.id)

        Button {
            withAnimation(.easeInOut(duration: 0.15)) {
                if open { expanded.remove(v.id) } else { expanded.insert(v.id) }
            }
        } label: {
            MacRow(title: v.label,
                   subtitle: [trn("%d database", "%d databases", files.count), shared, Mac.shortPath(v.path)].joined(separator: " · ")) {
                IconTile(systemName: v.lastError == nil ? "lock.fill" : "exclamationmark.triangle.fill")
            } trailing: {
                Image(systemName: "chevron.down")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(Theme.secondary)
                    .rotationEffect(.degrees(open ? 0 : -90))
            }
        }
        .buttonStyle(.plain)

        if open {
            VStack(spacing: 0) {
                if let err = v.lastError {
                    MacDivider()
                    MacRow(title: tr("Last problem"), subtitle: err, titleColor: Theme.red) {
                        Image(systemName: "exclamationmark.triangle").foregroundStyle(Theme.red)
                    } trailing: { EmptyView() }
                }
                if files.isEmpty {
                    MacDivider()
                    MacRow(tr("No .kdbx files yet."))
                }
                ForEach(files, id: \.name) { f in
                    MacDivider()
                    fileRow(v, f)
                }
                ForEach(c.devices, id: \.id) { d in
                    MacDivider()
                    MacRow(title: trf("Share with %1$s", d.name), subtitle: d.shortId, monospaced: true) {
                        Image(systemName: "laptopcomputer.and.iphone").foregroundStyle(Theme.secondary)
                    } trailing: {
                        Toggle(trf("Share with %1$s", d.name), isOn: Binding(
                            get: { v.deviceIds.contains(d.id) },
                            set: { c.setShared(v, device: d, on: $0) }
                        ))
                        .labelsHidden()
                        .greenSwitch()
                    }
                }
                if c.devices.isEmpty {
                    MacDivider()
                    MacRow(tr("Pair a device first (Devices tab)."))
                }
                MacDivider()
                MacActionRow(title: tr("Open folder"), subtitle: Mac.shortPath(v.path), systemImage: "folder") {
                    Mac.reveal(v.path)
                }
                MacDivider()
                MacActionRow(title: tr("Stop synchronizing"), subtitle: tr("The files stay where they are"), destructive: true) {
                    removing = v
                }
            }
            .background(Theme.text.opacity(0.03))
        }
    }

    private func fileRow(_ v: Vault, _ f: VaultFile) -> some View {
        let sync: String
        if f.peersConnected == 0 {
            sync = tr("no device connected")
        } else if f.peersInSync == f.peersConnected {
            sync = tr("in sync")
        } else {
            sync = trf("syncing %1$d/%2$d", f.peersInSync, f.peersConnected)
        }
        let when = Date(timeIntervalSince1970: Double(f.modifiedMs) / 1000)
            .formatted(date: .numeric, time: .shortened)
        let subtitle = [
            ByteCountFormatter.string(fromByteCount: Int64(f.size), countStyle: .file),
            when,
            f.modifiedHere ? tr("changed here") : tr("changed elsewhere"),
            sync,
        ].joined(separator: " · ")
        return MacRow(title: f.name, subtitle: subtitle) {
            if f.name.contains(" (conflict ") {
                Image(systemName: "exclamationmark.2").foregroundStyle(Theme.yellow).help(tr("Conflict"))
            } else {
                Image(systemName: "doc").foregroundStyle(Theme.secondary)
            }
        } trailing: {
            Button { history = HistoryTarget(vaultId: v.id, name: f.name) } label: {
                Image(systemName: "clock.arrow.circlepath").foregroundStyle(Theme.accent)
            }
            .buttonStyle(.borderless)
            .help(tr("Version history"))
        }
    }
}

struct HistoryTarget: Identifiable {
    let vaultId: String
    let name: String
    var id: String { vaultId + "/" + name }
}

/// Earlier versions of one database, with Restore, as the Linux app's history window.
struct MacVersionsSheet: View {
    @EnvironmentObject var c: NodeController
    @Environment(\.dismiss) private var dismiss
    let vaultId: String
    let name: String
    @State private var versions: [FileVersion]?

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(tr("Version history")).font(.title3.weight(.semibold))
            Text(trf("Earlier versions of %1$s, kept when a newer one arrived.", name))
                .font(.callout).foregroundStyle(Theme.secondary)
                .fixedSize(horizontal: false, vertical: true)
            ScrollView {
                MacGroup(note: tr("A restored version becomes the current one and is synchronized to your other devices. The version it replaces is kept here.")) {
                    if let versions {
                        if versions.isEmpty { MacRow(tr("No earlier versions yet.")) }
                        ForEach(Array(versions.enumerated()), id: \.element.file) { i, v in
                            if i > 0 { MacLine() }
                            MacRow(title: Date(timeIntervalSince1970: Double(v.savedMs) / 1000).formatted(date: .numeric, time: .shortened),
                                   subtitle: "sha256 \(v.sha256Prefix)… · " + ByteCountFormatter.string(fromByteCount: Int64(v.size), countStyle: .file),
                                   monospaced: true) {
                                Image(systemName: "clock").foregroundStyle(Theme.secondary)
                            } trailing: {
                                Button(tr("Restore")) {
                                    c.restore(vault: vaultId, file: v.file)
                                    c.notice = tr("Version restored; it will be synchronized as a new change.")
                                    dismiss()
                                }
                            }
                        }
                    } else {
                        ProgressView().padding()
                    }
                }
            }
            HStack {
                Spacer()
                Button(tr("Close")) { dismiss() }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(20)
        .foregroundStyle(Theme.text)
        .frame(width: 520, height: 460)
        .background(Theme.row)
        .tint(Theme.accent)
        .task { versions = await c.versions(vault: vaultId, name: name) }
    }
}
#endif
