// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using InLines.Core;
using InLines.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace InLines.Pages;

/// <summary>Your vaults: their databases, devices, history; new vaults inside or outside InLines Vaults.</summary>
public sealed class VaultsPage
{
    private readonly MainWindow _w;
    private readonly HashSet<string> _open = new();

    public VaultsPage(MainWindow w) => _w = w;

    private static NodeService Node => NodeService.Instance;

    public UIElement Build(Snapshot s)
    {
        var page = new StackPanel();
        var rows = new List<UIElement>();
        if (s.Vaults.Count == 0)
        {
            rows.Add(Ui.Row(L.Tr("No vaults yet"),
                L.Tr("Add the folder that holds your .kdbx files, then share it with a paired device."),
                Ui.Tile(Ui.IconLock)));
        }
        foreach (var v in s.Vaults) rows.Add(VaultRow(v, s.Files.GetValueOrDefault(v.id) ?? new(), s.Devices));
        page.Children.Add(Ui.Group(L.Tr("Your vaults"), null, rows.ToArray()));

        // Under the list: New vault outside or inside InLines Vaults, side by side.
        var buttons = new Grid { ColumnSpacing = 12, Margin = new Thickness(0, 0, 0, 22) };
        buttons.ColumnDefinitions.Add(new ColumnDefinition());
        buttons.ColumnDefinitions.Add(new ColumnDefinition());
        var outside = Ui.TwoLineButton(L.Tr("New vault"), L.Tr("Outside InLines Vaults"), false, () => _ = AddVaultAsync());
        var inside = Ui.TwoLineButton(L.Tr("New vault"), L.Tr("Inside InLines Vaults"), true, () => _ = NewVaultAsync());
        Grid.SetColumn(inside, 1);
        buttons.Children.Add(outside);
        buttons.Children.Add(inside);
        page.Children.Add(buttons);

        // What a vault is, under everything.
        var note = Ui.Text(
            L.Tr("A vault is a folder of KeePass databases. Open them from KeePassXC or any KeePass app; saved changes are synchronized automatically.")
            + "\n\n" +
            L.Tr("Only .kdbx files are synchronized. Every received file is checked (SHA-256 and KeePass structure) before it replaces anything, and earlier versions are kept."),
            secondary: true, size: 12);
        note.Margin = new Thickness(14, 0, 14, 0);
        page.Children.Add(note);
        return page;
    }

    private UIElement VaultRow(Vault v, List<VaultFile> files, List<Device> devices)
    {
        var live = files.Where(f => !f.deleted).ToList();
        var shared = v.deviceIds.Count == 0
            ? L.Tr("not shared yet")
            : L.Trn("shared with %d device", "shared with %d devices", v.deviceIds.Count);
        var open = _open.Contains(v.id);
        var head = Ui.Row(v.label,
            $"{L.Trn("%d database", "%d databases", live.Count)} · {shared} · {Folders.Display(v.path)}",
            Ui.Tile(v.lastError is null ? Ui.IconLock : Ui.IconWarning, warning: v.lastError is not null),
            Ui.Icon(open ? Ui.IconChevronUp : Ui.IconChevronDown, 12, Theme.Brush(Theme.P.Secondary)));
        var box = new StackPanel();
        box.Children.Add(Ui.Clickable(head, () =>
        {
            if (!_open.Remove(v.id)) _open.Add(v.id);
            _w.Rebuild();
        }));
        if (!open) return box;

        var details = new StackPanel { Margin = new Thickness(42, 0, 0, 6) };
        if (v.lastError is not null)
            details.Children.Add(Ui.Row(L.Tr("Last problem"), v.lastError, Ui.Icon(Ui.IconWarning, 16, Theme.Brush(Theme.P.Red))));
        foreach (var f in live)
        {
            var sync = f.peersConnected == 0
                ? L.Tr("no device connected")
                : f.peersInSync == f.peersConnected ? L.Tr("in sync") : L.Trf("syncing %1$d/%2$d", f.peersInSync, f.peersConnected);
            var conflict = f.name.Contains(" (conflict ", StringComparison.Ordinal);
            UIElement? mark = null;
            if (conflict)
            {
                var w = Ui.Icon(Ui.IconWarning, 16, Theme.Brush(Theme.P.Yellow));
                ToolTipService.SetToolTip(w, L.Tr("Conflict"));
                mark = w;
            }
            var name = f.name;
            details.Children.Add(Ui.Row(f.name,
                $"{Ui.Size(f.size)} · {Ui.Time(f.modifiedMs)} · {(f.modifiedHere ? L.Tr("changed here") : L.Tr("changed elsewhere"))} · {sync}",
                mark,
                Ui.IconButton(Ui.IconHistory, L.Tr("Version history"), () => _ = ShowVersionsAsync(v.id, name))));
        }
        foreach (var d in devices)
        {
            var did = d.id;
            details.Children.Add(Ui.Row(L.Trf("Share with %1$s", d.name), d.shortId, null,
                Ui.Switch(v.deviceIds.Contains(d.id), on => _ = Node.Do(n =>
                {
                    if (on) n.ShareVault(v.id, did); else n.UnshareVault(v.id, did);
                }))));
        }
        details.Children.Add(Ui.ActionRow(L.Tr("Open folder"), Folders.Display(v.path), Ui.IconFolder, () => Ui.OpenFolder(v.path)));
        details.Children.Add(Ui.ActionRow(L.Tr("Stop synchronizing"), L.Tr("The files stay where they are"), null,
            () => _ = ConfirmRemoveAsync(v), destructive: true));
        box.Children.Add(details);
        return box;
    }

    /// <summary>A new vault in InLines Vaults, as on Linux and Android.</summary>
    private async Task NewVaultAsync()
    {
        var name = new TextBox { Text = L.Tr("Passwords"), Margin = new Thickness(0, 12, 0, 0) };
        name.SelectAll();
        var content = new StackPanel();
        content.Children.Add(Ui.Text(L.Trf("The vault is a new folder in %1$s. Save or move your .kdbx files there.",
            Folders.Display(Folders.Root))));
        content.Children.Add(name);
        var d = Ui.Dialog(L.Tr("New vault"), content, L.Tr("Create"), null, L.Tr("Cancel"));
        if (await _w.ShowAsync(d) != ContentDialogResult.Primary) return;
        var label = name.Text.Trim();
        if (label.Length == 0) return;
        string? path = null;
        var ok = await Node.Do(n =>
        {
            path = Folders.ForNewVault(label, n.Vaults());
            Directory.CreateDirectory(path);
            var id = n.AddVault(label, path);
            Folders.Mark(path, id);
        });
        if (ok && path is not null) _w.ShowNotice(Folders.Display(path));
    }

    private async Task AddVaultAsync()
    {
        var path = await Ui.PickFolderAsync(_w);
        if (path is null) return;
        var label = Path.GetFileName(path.TrimEnd('\\'));
        if (string.IsNullOrEmpty(label)) label = L.Tr("Passwords");
        if (await Node.Do(n => n.AddVault(label, path)))
            _w.ShowNotice(L.Tr("Vault added. Share it with a device from its row."));
    }

    private async Task ConfirmRemoveAsync(Vault v)
    {
        var d = Ui.Dialog(L.Trf("Stop synchronizing “%1$s”?", v.label),
            L.Tr("Your files stay where they are, and your other devices keep their copies."),
            L.Tr("Stop"), null, L.Tr("Cancel"), destructive: true);
        if (await _w.ShowAsync(d) == ContentDialogResult.Primary) await Node.Do(n => n.RemoveVault(v.id));
    }

    private async Task ShowVersionsAsync(string vaultId, string name)
    {
        var versions = await Node.Get(n => n.Versions(vaultId, name)) ?? new List<FileVersion>();
        var list = new StackPanel { Spacing = 4, Margin = new Thickness(0, 12, 0, 0) };
        ContentDialog? dialog = null;
        if (versions.Count == 0) list.Children.Add(Ui.Text(L.Tr("No earlier versions yet."), secondary: true));
        foreach (var ver in versions)
        {
            var file = ver.file;
            var restore = new Button { Content = L.Tr("Restore") };
            restore.Click += async (_, _) =>
            {
                dialog?.Hide();
                if (await Node.Do(n => n.RestoreVersion(vaultId, file)))
                    _w.ShowNotice(L.Tr("Version restored; it will be synchronized as a new change."));
            };
            list.Children.Add(Ui.Row(Ui.Time(ver.savedMs), $"{Ui.Size(ver.size)} · sha256 {ver.sha256Prefix}…", null, restore));
        }
        var content = new StackPanel();
        content.Children.Add(Ui.Text(L.Trf("Earlier versions of %1$s, kept when a newer one arrived.", name)));
        content.Children.Add(new ScrollViewer { Content = list, MaxHeight = 360 });
        dialog = Ui.Dialog(L.Tr("Version history"), content, null, null, L.Tr("Close"));
        await _w.ShowAsync(dialog);
    }

    /// <summary>A vault another device wants to share (the banner's Review).</summary>
    public async Task ReviewOfferAsync()
    {
        var s = Node.Last;
        var o = s?.Offers.FirstOrDefault();
        if (s is null || o is null) return;
        // As on Linux and Android: one folder per vault in InLines Vaults (or the one it used before).
        var folder = Folders.ForShared(o.label, o.vaultId, s.Vaults);
        var short_ = s.Devices.FirstOrDefault(d => d.id == o.deviceId)?.shortId;
        var who = short_ is null ? o.deviceName : $"{o.deviceName} ({short_})";
        var content = new StackPanel { Spacing = 12 };
        content.Children.Add(Ui.Text(L.Trf("%1$s wants to share the vault “%2$s”. Only accept vaults from your own devices.", who, o.label)));
        content.Children.Add(Ui.Text(L.Trf("It will be kept in %1$s. You can also choose another folder.", Folders.Display(folder))));
        var ignore = new HyperlinkButton { Content = L.Tr("Ignore"), Padding = new Thickness(0) };
        content.Children.Add(ignore);
        var d = Ui.Dialog(L.Tr("Accept shared vault?"), content, L.Tr("Accept"), L.Tr("Choose folder…"), L.Tr("Cancel"));
        var ignored = false;
        ignore.Click += (_, _) => { ignored = true; d.Hide(); };
        var r = await _w.ShowAsync(d);
        if (ignored)
        {
            await Node.Do(n => n.DismissOffer(o.deviceId, o.vaultId));
            return;
        }
        string? path = r switch
        {
            ContentDialogResult.Primary => folder,
            ContentDialogResult.Secondary => await Ui.PickFolderAsync(_w),
            _ => null,
        };
        if (path is null) return;
        await Node.Do(n =>
        {
            Directory.CreateDirectory(path);
            n.AcceptOffer(o.deviceId, o.vaultId, path);
            Folders.Mark(path, o.vaultId);
        });
    }
}
