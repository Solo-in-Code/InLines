// SPDX-License-Identifier: GPL-3.0-or-later
import SwiftUI

struct VaultsView: View {
    @EnvironmentObject var c: NodeController
    @State private var adding = false
    @State private var picking = false
    @State private var newLabel = "Passwords"

    var body: some View {
        NavigationStack {
            List {
                if c.vaults.isEmpty {
                    ContentUnavailableView {
                        Label("No vaults yet", systemImage: "lock.doc")
                    } description: {
                        Text("A vault is a folder of KeePass databases (.kdbx). Add one here, or accept one shared from your other device.")
                    }
                }
                ForEach(c.vaults, id: \.id) { v in
                    NavigationLink(value: v.id) { VaultRow(vault: v, files: c.files[v.id] ?? []) }
                }
            }
            .navigationTitle("Vaults")
            .navigationDestination(for: String.self) { id in
                if let v = c.vaults.first(where: { $0.id == id }) { VaultDetailView(vault: v) }
            }
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Menu {
                        #if os(iOS)
                        Button("New vault in In Lines") { adding = true }
                        #endif
                        Button("Use an existing folder…") { picking = true }
                    } label: { Label("Add", systemImage: "plus") }
                }
            }
            .refreshable { c.rescan() }
            .alert("New vault", isPresented: $adding) {
                TextField("Name", text: $newLabel)
                Button("Create") { c.addVaultInDocuments(label: newLabel) }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text("Creates a folder in Files › On My iPhone › In Lines. Save or move your .kdbx files there.")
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
        HStack(spacing: 12) {
            Image(systemName: vault.lastError == nil ? "lock.doc.fill" : "exclamationmark.triangle.fill")
                .foregroundStyle(vault.lastError == nil ? Color.accentColor : .orange)
                .font(.title2)
            VStack(alignment: .leading, spacing: 2) {
                Text(vault.label).font(.headline)
                Text("\(live.count) database(s) · shared with \(vault.deviceIds.count) device(s)")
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
                Section { Label(err, systemImage: "exclamationmark.triangle").foregroundStyle(.orange) }
            }
            Section("Databases") {
                if files.isEmpty { Text("No .kdbx files yet").foregroundStyle(.secondary) }
                ForEach(files, id: \.name) { f in
                    NavigationLink {
                        VersionsView(vaultId: vault.id, name: f.name)
                    } label: {
                        FileRow(file: f)
                    }
                }
            }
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
                }
                if c.devices.isEmpty { Text("Pair a device first (Devices tab).").foregroundStyle(.secondary) }
            } header: {
                Text("Shared with")
            }
            Section {
                LabeledContent("Folder", value: vault.path).font(.caption)
                Button("Stop synchronizing", role: .destructive) { confirmRemove = true }
            } footer: {
                Text("Only .kdbx files are synchronized. Each received file is checked (SHA-256 and KeePass structure) before it replaces anything, and earlier versions are kept.")
            }
        }
        .navigationTitle(vault.label)
        .confirmationDialog("Stop synchronizing “\(vault.label)”?", isPresented: $confirmRemove, titleVisibility: .visible) {
            Button("Stop", role: .destructive) { c.removeVault(vault); dismiss() }
        } message: {
            Text("Your files stay where they are.")
        }
    }
}

struct FileRow: View {
    let file: VaultFile
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack {
                if file.name.contains(" (conflict ") {
                    Image(systemName: "exclamationmark.2").foregroundStyle(.orange)
                }
                Text(file.name).lineLimit(1)
            }
            HStack(spacing: 6) {
                Text(ByteCountFormatter.string(fromByteCount: Int64(file.size), countStyle: .file))
                Text("·")
                Text(Date(timeIntervalSince1970: Double(file.modifiedMs) / 1000), style: .relative)
                Text("·")
                if file.peersConnected == 0 {
                    Text("no device connected")
                } else if file.peersInSync == file.peersConnected {
                    Label("in sync", systemImage: "checkmark.circle").labelStyle(.titleAndIcon)
                } else {
                    Text("syncing \(file.peersInSync)/\(file.peersConnected)")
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
                if versions.isEmpty { Text("No earlier versions yet").foregroundStyle(.secondary) }
                ForEach(versions, id: \.file) { v in
                    HStack {
                        VStack(alignment: .leading) {
                            Text(Date(timeIntervalSince1970: Double(v.savedMs) / 1000), format: .dateTime)
                            Text("sha256 \(v.sha256Prefix)… · \(ByteCountFormatter.string(fromByteCount: Int64(v.size), countStyle: .file))")
                                .font(.caption.monospaced()).foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button("Restore") { c.restore(vault: vaultId, file: v.file) }
                    }
                }
            } footer: {
                Text("A restored version becomes the current one and is synchronized to your other devices. The version it replaces is kept here.")
            }
        }
        .navigationTitle(name)
        .task { versions = await c.versions(vault: vaultId, name: name) }
    }
}
