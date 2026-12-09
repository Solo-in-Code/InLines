// SPDX-License-Identifier: GPL-3.0-or-later
import SwiftUI

struct VaultsView: View {
    @EnvironmentObject var c: NodeController
    @State private var adding = false
    @State private var picking = false
    @State private var newLabel = tr("Passwords")

    private var footer: String {
        #if os(iOS)
        tr("A vault is a folder of KeePass databases. Open them from SaveKey, KeePassium, Strongbox or any KeePass app through the Files app; saved changes are synchronized automatically.")
        #else
        tr("A vault is a folder of KeePass databases. Open them from KeePassXC or any KeePass app; saved changes are synchronized automatically.")
        #endif
    }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    if c.vaults.isEmpty {
                        HStack(spacing: 12) {
                            IconTile(systemName: "lock.doc")
                            VStack(alignment: .leading, spacing: 2) {
                                Text(tr("No vaults yet"))
                                Text(tr("Add the folder that holds your .kdbx files, then share it with a paired device."))
                                    .font(.caption).foregroundStyle(.secondary)
                            }
                        }
                    }
                    ForEach(c.vaults, id: \.id) { v in
                        NavigationLink(value: v.id) { VaultRow(vault: v, files: c.files[v.id] ?? []) }
                    }
                } header: {
                    Text(tr("Your vaults"))
                } footer: {
                    Text(footer)
                }
                .themedRows()
            }
            .themedBackground()
            .navigationTitle(tr("Vaults"))
            .navigationDestination(for: String.self) { id in
                if let v = c.vaults.first(where: { $0.id == id }) { VaultDetailView(vault: v) }
            }
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Menu {
                        #if os(iOS)
                        Button(tr("New vault in InLines")) { adding = true }
                        #endif
                        Button(tr("Use an existing folder…")) { picking = true }
                    } label: { Label(tr("Add"), systemImage: "plus") }
                }
            }
            .refreshable { c.rescan() }
            .alert(tr("New vault"), isPresented: $adding) {
                TextField(tr("Name"), text: $newLabel)
                Button(tr("Create")) { c.addVaultInDocuments(label: newLabel) }
                Button(tr("Cancel"), role: .cancel) {}
            } message: {
                Text(tr("Creates a folder in Files › On My iPhone › InLines. Save or move your .kdbx files there."))
            }
            .fileImporter(isPresented: $picking, allowedContentTypes: [.folder]) { result in
                if case .success(let url) = result {
                    c.addVault(label: url.lastPathComponent, folder: url, remember: true)
                }
            }
        }
    }
}

struct VaultRow: View {
    let vault: Vault
    let files: [VaultFile]
    var body: some View {
        let live = files.filter { !$0.deleted }
        let shared = vault.deviceIds.isEmpty
            ? tr("not shared yet")
            : trn("shared with %d device", "shared with %d devices", vault.deviceIds.count)
        HStack(spacing: 12) {
            IconTile(systemName: vault.lastError == nil ? "lock.fill" : "exclamationmark.triangle.fill")
            VStack(alignment: .leading, spacing: 2) {
                Text(vault.label).font(.headline)
                Text(trn("%d database", "%d databases", live.count) + " · " + shared)
                    .font(.caption).foregroundStyle(.secondary)
            }
        }
        .padding(.vertical, 4)
    }
}

struct VaultDetailView: View {
    @EnvironmentObject var c: NodeController
    @Environment(\.dismiss) private var dismiss
    let vault: Vault
    @State private var confirmRemove = false

    var body: some View {
        let files = (c.files[vault.id] ?? []).filter { !$0.deleted }
        List {
            if let err = vault.lastError {
                Section { Label(err, systemImage: "exclamationmark.triangle").foregroundStyle(Theme.red) }
                    .themedRows()
            }
            Section {
                if files.isEmpty { Text(tr("No .kdbx files yet.")).foregroundStyle(.secondary) }
                ForEach(files, id: \.name) { f in
                    NavigationLink {
                        VersionsView(vaultId: vault.id, name: f.name)
                    } label: {
                        FileRow(file: f)
                    }
                }
            } header: {
                Text(tr("Databases"))
            } footer: {
                Text(tr("Only .kdbx files are synchronized. Every received file is checked (SHA-256 and KeePass structure) before it replaces anything, and earlier versions are kept."))
            }
            .themedRows()
            Section {
                ForEach(c.devices, id: \.id) { d in
                    Toggle(isOn: Binding(
                        get: { vault.deviceIds.contains(d.id) },
                        set: { c.setShared(vault, device: d, on: $0) }
                    )) {
                        VStack(alignment: .leading) {
                            Text(d.name)
                            Text(d.shortId).font(.caption.monospaced()).foregroundStyle(.secondary)
                        }
                    }
                    .greenSwitch()
                }
                if c.devices.isEmpty { Text(tr("Pair a device first (Devices tab).")).foregroundStyle(.secondary) }
            } header: {
                Text(tr("Shared with"))
            }
            .themedRows()
            Section {
                LabeledContent(tr("Folder"), value: vault.path).font(.caption)
                Button(tr("Stop synchronizing"), role: .destructive) { confirmRemove = true }
            }
            .themedRows()
        }
        .themedBackground()
        .navigationTitle(vault.label)
        .confirmationDialog(trf("Stop synchronizing “%1$s”?", vault.label), isPresented: $confirmRemove, titleVisibility: .visible) {
            Button(tr("Stop"), role: .destructive) { c.removeVault(vault); dismiss() }
        } message: {
            Text(tr("Your files stay where they are, and your other devices keep their copies."))
        }
    }
}

struct FileRow: View {
    let file: VaultFile
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack {
                if file.name.contains(" (conflict ") {
                    Image(systemName: "exclamationmark.2").foregroundStyle(Theme.yellow)
                        .accessibilityLabel(tr("Conflict"))
                }
                Text(file.name).lineLimit(1)
            }
            HStack(spacing: 6) {
                Text(ByteCountFormatter.string(fromByteCount: Int64(file.size), countStyle: .file))
                Text(verbatim: "·")
                Text(Date(timeIntervalSince1970: Double(file.modifiedMs) / 1000), style: .relative)
                Text(verbatim: "·")
                if file.peersConnected == 0 {
                    Text(tr("no device connected"))
                } else if file.peersInSync == file.peersConnected {
                    Label(tr("in sync"), systemImage: "checkmark.circle").labelStyle(.titleAndIcon)
                } else {
                    Text(trf("syncing %1$d/%2$d", file.peersInSync, file.peersConnected))
                }
            }
            .font(.caption).foregroundStyle(.secondary)
        }
    }
}

struct VersionsView: View {
    @EnvironmentObject var c: NodeController
    let vaultId: String
    let name: String
    @State private var versions: [FileVersion] = []

    var body: some View {
        List {
            Section {
                if versions.isEmpty { Text(tr("No earlier versions yet.")).foregroundStyle(.secondary) }
                ForEach(versions, id: \.file) { v in
                    HStack {
                        VStack(alignment: .leading) {
                            Text(Date(timeIntervalSince1970: Double(v.savedMs) / 1000), format: .dateTime)
                            Text(verbatim: "sha256 \(v.sha256Prefix)… · \(ByteCountFormatter.string(fromByteCount: Int64(v.size), countStyle: .file))")
                                .font(.caption.monospaced()).foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button(tr("Restore")) { c.restore(vault: vaultId, file: v.file) }
                    }
                }
            } header: {
                Text(tr("Version history"))
            } footer: {
                Text(tr("A restored version becomes the current one and is synchronized to your other devices. The version it replaces is kept here."))
            }
            .themedRows()
        }
        .themedBackground()
        .navigationTitle(name)
        .task { versions = await c.versions(vault: vaultId, name: name) }
    }
}
