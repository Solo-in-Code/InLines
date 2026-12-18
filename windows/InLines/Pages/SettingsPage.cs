// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Linq;
using System.Reflection;
using InLines.Core;
using InLines.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace InLines.Pages;

/// <summary>
/// Settings, as on the other apps: Background, Network, Files, Display (Appearance, Block
/// screenshots), Language, Security, About, License.
/// </summary>
public sealed class SettingsPage
{
    private const string Repo = "https://github.com/Solo-in-Code/InLines";
    private readonly MainWindow _w;

    /// <summary>Kept between refreshes, so typing a port is never interrupted.</summary>
    private readonly TextBox _port = new() { Width = 84, TextAlignment = TextAlignment.Right };
    private Action<int>? _savePort;

    public SettingsPage(MainWindow w)
    {
        _w = w;
        _port.KeyDown += (_, e) =>
        {
            if (e.Key == Windows.System.VirtualKey.Enter) CommitPort();
        };
        _port.LostFocus += (_, _) => CommitPort();
    }

    private void CommitPort()
    {
        if (int.TryParse(_port.Text.Trim(), out var p)) _savePort?.Invoke(Math.Clamp(p, 1024, 65535));
    }

    private static NodeService Node => NodeService.Instance;

    public static string AppVersion =>
        Assembly.GetExecutingAssembly().GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion
            .Split('+')[0] ?? "?";

    public UIElement Build(Snapshot snap)
    {
        var s = snap.Settings;
        var page = new StackPanel();
        var prefs = Prefs.Current;

        // Background
        page.Children.Add(Ui.Group(L.Tr("Background"), L.Tr("InLines keeps running in the notification area after you close its window, and starts when you sign in, so changes from your other devices arrive at any time. To stop it, choose Quit InLines from its icon there."),
            Ui.Row(L.Tr("Synchronize in the background"), null, null, Ui.Switch(prefs.Background, on =>
            {
                prefs.Background = on;
                prefs.Save();
                Background.SetAutostart(on);
                _w.UpdateTray();
            }))));

        // Network and files: the node's settings.
        NodeSettings current = s;
        void Save(NodeSettings changed)
        {
            current = changed;
            _ = Node.Do(n => n.SetSettings(changed));
        }
        var port = Math.Max((int)s.listenPort, 1024);
        _savePort = p =>
        {
            _port.Text = p.ToString(System.Globalization.CultureInfo.InvariantCulture);
            if ((ushort)p != current.listenPort) Save(current with { listenPort = (ushort)p });
        };
        if (_port.FocusState == FocusState.Unfocused)
            _port.Text = port.ToString(System.Globalization.CultureInfo.InvariantCulture);
        Ui.Flat(_port);
        page.Children.Add(Ui.Group(L.Tr("Network"), L.Tr("Changes apply after restarting InLines."),
            Ui.Row(L.Tr("Accept incoming connections"),
                snap.Port is ushort p ? L.Trf("Port %1$d", p) : L.Tr("Not listening"), null,
                Ui.Switch(s.listen, on => Save(current with { listen = on }))),
            Ui.Row(L.Tr("Find paired devices on this network"), L.Tr("Rotating tags only your paired devices recognise"), null,
                Ui.Switch(s.discovery, on => Save(current with { discovery = on }))),
            Ui.Row(L.Tr("Port"), null, null, Ui.Stepper(L.Tr("Port"), port, 1024, 65535, p => _savePort(p), _port))));

        page.Children.Add(Ui.Group(L.Tr("Files"), null,
            Ui.Row(L.Tr("Versions kept per database"), null, null,
                Ui.Stepper(L.Tr("Versions kept per database"), (int)s.versionsToKeep, 1, 100,
                    v => Save(current with { versionsToKeep = (uint)v }))),
            Ui.Row(L.Tr("Apply deletions from other devices"), L.Tr("Deleted databases are always kept in the history"), null,
                Ui.Switch(s.propagateDeletes, on => Save(current with { propagateDeletes = on })))));

        // Display
        var looks = new ComboBox();
        Ui.Flat(looks);
        foreach (var t in new[] { L.Tr("Automatic"), L.Tr("Light"), L.Tr("Dark") }) looks.Items.Add(t);
        looks.SelectedIndex = (int)prefs.Appearance;
        looks.SelectionChanged += (_, _) =>
        {
            if (looks.SelectedIndex < 0 || (Appearance)looks.SelectedIndex == prefs.Appearance) return;
            prefs.Appearance = (Appearance)looks.SelectedIndex;
            prefs.Save();
            _w.ApplyTheme();
        };
        page.Children.Add(Ui.Group(L.Tr("Display"), null,
            Ui.Row(L.Tr("Appearance"), null, null, looks),
            Ui.Row(L.Tr("Block screenshots"),
                L.Tr("Hides InLines from screenshots, screen recordings and the recent apps preview, so pairing codes and device IDs stay private."),
                null, Ui.Switch(prefs.BlockScreenshots, on =>
                {
                    prefs.BlockScreenshots = on;
                    prefs.Save();
                    _w.ApplyScreenshotBlocking();
                }))));

        // Language: applies at once (every text is looked up when a page is built).
        var codes = new string?[] { null }.Concat(L.Supported).ToArray();
        var langs = new ComboBox();
        Ui.Flat(langs);
        foreach (var c in codes) langs.Items.Add(c is null ? L.Tr("Same as system") : L.DisplayName(c));
        langs.SelectedIndex = Math.Max(0, Array.IndexOf(codes, prefs.Language));
        langs.SelectionChanged += (_, _) =>
        {
            if (langs.SelectedIndex < 0) return;
            var chosen = codes[langs.SelectedIndex];
            if (chosen == prefs.Language) return;
            prefs.Language = chosen;
            prefs.Save();
            L.Use(chosen);
            _w.Relabel();
        };
        page.Children.Add(Ui.Group(L.Tr("Language"), L.Tr("Changes the language of InLines only."),
            Ui.Row(L.Tr("Language"), null, null, langs)));

        // Security
        var sec = InLinesCoreMethods.SecurityInfo();
        page.Children.Add(Ui.Group(L.Tr("Security"),
            L.Tr("InLines never sees your KeePass master password. It moves your encrypted databases directly between your own devices, without any server.")
            + "\n\n" + L.Tr("InLines keeps its keys encrypted for your Windows account (DPAPI)."),
            Ui.Property(L.Tr("Key exchange"), sec.keyExchange),
            Ui.Property(L.Tr("Device identity"), sec.signatures),
            Ui.Property(L.Tr("Encryption"), sec.ciphers),
            Ui.Property(L.Tr("Local state"), $"{sec.atRest} (DPAPI)")));

        // About
        page.Children.Add(Ui.Group(L.Tr("About"), null,
            Ui.Row(L.Tr("Version"), null, null, Ui.Text(AppVersion, secondary: true)),
            Ui.Row(L.Tr("Core"), null, null, Ui.Text(sec.coreVersion, secondary: true))));

        // License
        page.Children.Add(Ui.Group(L.Tr("License"),
            L.Tr("© 2026 the InLines contributors") + "\n\n" +
            L.Tr("InLines is free software: you can share and change it under the terms of the GNU General Public License, version 3 or (at your option) any later version, with an additional permission for app stores. It comes with absolutely no warranty.")
            + "\n\n" + L.Tr("The InLines logo is not covered by this license; all rights reserved."),
            Ui.ActionRow(L.Tr("View the license"), null, Ui.IconDocument, () => Ui.OpenLink("https://www.gnu.org/licenses/gpl-3.0.html")),
            Ui.ActionRow(L.Tr("App store permission"), null, Ui.IconShield, () => Ui.OpenLink($"{Repo}/blob/main/APP_STORE_EXCEPTION.md")),
            Ui.ActionRow(L.Tr("Source code"), null, Ui.IconCode, () => Ui.OpenLink(Repo))));
        return page;
    }
}
