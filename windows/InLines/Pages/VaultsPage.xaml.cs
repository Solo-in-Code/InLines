// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Linq;
using InLines.Core;
using InLines.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace InLines.Pages;

public sealed partial class VaultsPage : Page
{
    public VaultsPage()
    {
        InitializeComponent();
        PageHelpers.Attach(this, Render);
    }

    private void Render()
    {
        var s = NodeService.Instance;
        Root.Children.Clear();
        if (s.StartupError is not null)
        {
            Root.Children.Add(new InfoBar { IsOpen = true, Severity = InfoBarSeverity.Error, Title = "In Lines cannot start", Message = s.StartupError, IsClosable = false });
            return;
        }
        var head = new Grid();
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.Children.Add(Ui.Header("Vaults"));
        var add = new Button { Content = "Add folder…", Style = (Style)Application.Current.Resources["AccentButtonStyle"], VerticalAlignment = VerticalAlignment.Bottom };
        add.Click += async (_, _) =>
        {
            if (App.MainWindow is null) return;
            var path = await Ui.PickFolderAsync(App.MainWindow);
            if (path is not null) await s.Do(n => n.AddVault(System.IO.Path.GetFileName(path), path));
        };
        Grid.SetColumn(add, 1);
        head.Children.Add(add);
        Root.Children.Add(head);
        Root.Children.Add(Ui.Caption("Folders of KeePass databases (.kdbx). Only .kdbx files are synchronized, and every received file is verified before it replaces anything."));

        if (s.Vaults.Count == 0)
            Root.Children.Add(new TextBlock { Text = "No vaults yet. Add the folder that holds your .kdbx files, then share it with a paired device.", Margin = new Thickness(0, 12, 0, 0), TextWrapping = TextWrapping.Wrap });

        foreach (var v in s.Vaults)
        {
            var files = s.Files.TryGetValue(v.id, out var f) ? f.Where(x => !x.deleted).ToList() : new();
            var panel = new StackPanel { Spacing = 4 };
            if (v.lastError is not null)
                panel.Children.Add(new InfoBar { IsOpen = true, Severity = InfoBarSeverity.Warning, Message = v.lastError, IsClosable = false });
            foreach (var file in files)
            {
                var row = new Grid();
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                var sync = file.peersConnected == 0 ? "no device connected" : file.peersInSync == file.peersConnected ? "in sync" : $"syncing {file.peersInSync}/{file.peersConnected}";
                var text = new StackPanel();
                text.Children.Add(new TextBlock { Text = (file.name.Contains(" (conflict ") ? "⚠ " : "") + file.name });
                text.Children.Add(Ui.Caption($"{Ui.Size(file.size)} · {Ui.Time(file.modifiedMs)} · {sync}"));
                row.Children.Add(text);
                var hist = new Button { Content = "History" };
                var (vid, name) = (v.id, file.name);
                hist.Click += (_, _) => ShowHistory(vid, name);
                Grid.SetColumn(hist, 1);
                row.Children.Add(hist);
                panel.Children.Add(row);
            }
            if (files.Count == 0) panel.Children.Add(Ui.Caption("No .kdbx files yet."));
            panel.Children.Add(Ui.Header("Shared with"));
            foreach (var d in s.Devices)
            {
                var t = new ToggleSwitch { Header = $"{d.name} ({d.shortId})", IsOn = v.deviceIds.Contains(d.id) };
                var (vault, dev) = (v, d);
                t.Toggled += async (_, _) =>
                {
                    var on = t.IsOn;
                    await s.Do(n => { if (on) n.ShareVault(vault.id, dev.id); else n.UnshareVault(vault.id, dev.id); });
                };
                panel.Children.Add(t);
            }
            if (s.Devices.Count == 0) panel.Children.Add(Ui.Caption("Pair a device first (Devices)."));
            var remove = new HyperlinkButton { Content = "Stop synchronizing this vault (files stay on disk)" };
            var vv = v;
            remove.Click += async (_, _) =>
            {
                var dlg = new ContentDialog { XamlRoot = XamlRoot, Title = $"Stop synchronizing “{vv.label}”?", Content = "Your files stay where they are.", PrimaryButtonText = "Stop", CloseButtonText = "Cancel" };
                if (await dlg.ShowAsync() == ContentDialogResult.Primary) await s.Do(n => n.RemoveVault(vv.id));
            };
            panel.Children.Add(remove);

            Root.Children.Add(new Expander
            {
                Header = $"{v.label} — {files.Count} database(s) · shared with {v.deviceIds.Count} device(s) · {v.path}",
                Content = panel,
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Stretch,
                IsExpanded = s.Vaults.Count == 1,
            });
        }
    }

    private async void ShowHistory(string vaultId, string name)
    {
        var s = NodeService.Instance;
        var versions = await s.Get(n => n.Versions(vaultId, name)) ?? new();
        var list = new StackPanel { Spacing = 6 };
        if (versions.Count == 0) list.Children.Add(new TextBlock { Text = "No earlier versions yet." });
        var dlg = new ContentDialog { XamlRoot = XamlRoot, Title = $"Version history — {name}", CloseButtonText = "Close" };
        foreach (var v in versions)
        {
            var row = new Grid();
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            row.Children.Add(new TextBlock { Text = $"{Ui.Time(v.savedMs)} · {Ui.Size(v.size)} · sha256 {v.sha256Prefix}…" });
            var b = new Button { Content = "Restore" };
            var file = v.file;
            b.Click += async (_, _) => { dlg.Hide(); await s.Do(n => n.RestoreVersion(vaultId, file)); };
            Grid.SetColumn(b, 1);
            row.Children.Add(b);
            list.Children.Add(row);
        }
        dlg.Content = new ScrollViewer { Content = list, MaxHeight = 360 };
        await dlg.ShowAsync();
    }
}
