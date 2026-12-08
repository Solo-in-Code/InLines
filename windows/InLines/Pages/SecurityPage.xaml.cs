// SPDX-License-Identifier: GPL-3.0-or-later
using InLines.Core;
using InLines.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace InLines.Pages;

public sealed partial class SecurityPage : Page
{
    public SecurityPage()
    {
        InitializeComponent();
        PageHelpers.Attach(this, Render);
    }

    private void Render()
    {
        var s = NodeService.Instance;
        var info = InLinesCoreMethods.SecurityInfo();
        Root.Children.Clear();
        Root.Children.Add(Ui.Header("Protection"));
        Root.Children.Add(Ui.Caption("In Lines never sees your KeePass master password. It moves your encrypted databases directly between your own devices, without any server, and verifies every file before accepting it."));
        void Row(string k, string v)
        {
            Root.Children.Add(new TextBlock { Text = k, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, Margin = new Thickness(0, 8, 0, 0) });
            Root.Children.Add(new TextBlock { Text = v, TextWrapping = TextWrapping.Wrap });
        }
        Row("Key exchange", info.keyExchange);
        Row("Device identity", info.signatures);
        Row("Encryption", info.ciphers);
        Row("Local state", info.atRest + " (Windows DPAPI)");
        Row("Edition", NodeService.IsFreeBuild ? "Free (unpackaged)" : "Packaged (MSIX)");
        Row("Core version", info.coreVersion);
        const string repo = "https://github.com/Solo-in-Code/InLines";
        foreach (var (title, url) in new[] {
            ("Source code", repo),
            ("License: GNU GPL v3 or later", repo + "/blob/main/LICENSE"),
            ("App store permission", repo + "/blob/main/APP_STORE_EXCEPTION.md") })
        {
            Root.Children.Add(new HyperlinkButton { Content = title, NavigateUri = new System.Uri(url) });
        }

        if (s.Settings is not NodeSettings st) return;
        Root.Children.Add(Ui.Header("Settings"));
        Root.Children.Add(Ui.Caption("Network changes apply after restarting In Lines."));
        ToggleSwitch Toggle(string header, bool value, System.Action<bool> set)
        {
            var t = new ToggleSwitch { Header = header, IsOn = value };
            t.Toggled += async (_, _) => { var on = t.IsOn; set(on); await s.Do(n => n.SetSettings(st)); };
            Root.Children.Add(t);
            return t;
        }
        Toggle($"Accept incoming connections (port {s.Port?.ToString() ?? "—"})", st.listen, v => st = st with { listen = v });
        Toggle("Find paired devices on this network", st.discovery, v => st = st with { discovery = v });
        Toggle("Apply deletions from other devices (deleted files are kept in the history)", st.propagateDeletes, v => st = st with { propagateDeletes = v });
        var keep = new NumberBox { Header = "Versions kept per database", Value = st.versionsToKeep, Minimum = 1, Maximum = 100, SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Inline, HorizontalAlignment = HorizontalAlignment.Left };
        keep.ValueChanged += async (_, e) => { st = st with { versionsToKeep = (uint)e.NewValue }; await s.Do(n => n.SetSettings(st)); };
        Root.Children.Add(keep);
    }
}
