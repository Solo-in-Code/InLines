// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using InLines.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.ApplicationModel.DataTransfer;

namespace InLines.Pages;

public sealed partial class DevicesPage : Page
{
    public DevicesPage()
    {
        InitializeComponent();
        PageHelpers.Attach(this, Render);
    }

    private void Render()
    {
        var s = NodeService.Instance;
        Root.Children.Clear();
        Root.Children.Add(Ui.Header("This device"));
        var name = new TextBox { Header = "Device name", Text = s.DeviceName, MaxWidth = 420, HorizontalAlignment = HorizontalAlignment.Left };
        name.LostFocus += async (_, _) => { var t = name.Text; if (t != s.DeviceName) await s.Do(n => n.SetDeviceName(t)); };
        Root.Children.Add(name);
        Root.Children.Add(Ui.Caption("Device ID"));
        Root.Children.Add(new TextBlock { Text = s.DeviceId, FontFamily = new Microsoft.UI.Xaml.Media.FontFamily("Consolas"), IsTextSelectionEnabled = true, TextWrapping = TextWrapping.Wrap });
        if (s.Addresses.Count > 0)
        {
            Root.Children.Add(Ui.Caption("Reachable at"));
            Root.Children.Add(new TextBlock { Text = string.Join("\n", s.Addresses), FontFamily = new Microsoft.UI.Xaml.Media.FontFamily("Consolas"), IsTextSelectionEnabled = true });
        }

        Root.Children.Add(Ui.Header("Paired devices"));
        var buttons = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        var pair = new Button { Content = "Pair new device", Style = (Style)Application.Current.Resources["AccentButtonStyle"] };
        pair.Click += async (_, _) => await ShowInvite();
        var join = new Button { Content = "Join with code…" };
        join.Click += async (_, _) => await ShowJoin();
        buttons.Children.Add(pair);
        buttons.Children.Add(join);
        Root.Children.Add(buttons);
        Root.Children.Add(Ui.Caption("Only devices paired with a one-time invitation can connect. Every connection is authenticated with Ed25519 + ML-DSA-65 and encrypted with a post-quantum key exchange."));

        if (s.Devices.Count == 0) Root.Children.Add(new TextBlock { Text = "No paired devices yet.", Margin = new Thickness(0, 8, 0, 0) });
        foreach (var d in s.Devices)
        {
            var row = new Grid { Margin = new Thickness(0, 8, 0, 0) };
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            var text = new StackPanel();
            var dot = d.paused ? "⏸" : d.connected ? "🟢" : "🟠";
            text.Children.Add(new TextBlock { Text = $"{dot} {d.name}" });
            text.Children.Add(Ui.Caption($"{d.shortId} · " + (d.paused ? "paused" : d.connected ? $"connected · {d.currentAddress}" : "not connected")));
            if (!d.connected && !d.paused && d.lastError is string why)
                text.Children.Add(new TextBlock { Text = why, TextWrapping = TextWrapping.Wrap, Foreground = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.OrangeRed) });
            row.Children.Add(text);
            var sw = new ToggleSwitch { IsOn = !d.paused, OnContent = "Sync", OffContent = "Paused" };
            var dev = d;
            sw.Toggled += async (_, _) => { var on = sw.IsOn; await s.Do(n => n.SetDevicePaused(dev.id, !on)); };
            Grid.SetColumn(sw, 1);
            row.Children.Add(sw);
            var rm = new Button { Content = "Remove" };
            rm.Click += async (_, _) =>
            {
                var dlg = new ContentDialog { XamlRoot = XamlRoot, Title = $"Remove {dev.name}?", Content = "It will no longer be able to connect. You can pair it again later.", PrimaryButtonText = "Remove", CloseButtonText = "Cancel" };
                if (await dlg.ShowAsync() == ContentDialogResult.Primary) await s.Do(n => n.RemoveDevice(dev.id));
            };
            Grid.SetColumn(rm, 2);
            row.Children.Add(rm);
            Root.Children.Add(row);
        }
    }

    private async System.Threading.Tasks.Task ShowInvite()
    {
        var s = NodeService.Instance;
        var uri = await s.Get(n => n.CreateInvite(new System.Collections.Generic.List<string>()));
        if (uri is null) return;
        var panel = new StackPanel { Spacing = 10, HorizontalAlignment = HorizontalAlignment.Center };
        panel.Children.Add(await Ui.QrImageAsync(uri));
        panel.Children.Add(new TextBlock { Text = "Scan with InLines on the other device. Works once, expires in 15 minutes.", TextWrapping = TextWrapping.Wrap, MaxWidth = 320 });
        panel.Children.Add(new TextBlock { Text = $"This device: {s.ShortDeviceId}", FontFamily = new Microsoft.UI.Xaml.Media.FontFamily("Consolas") });
        var dlg = new ContentDialog { XamlRoot = XamlRoot, Title = "Pair a new device", Content = panel, PrimaryButtonText = "Copy invitation", CloseButtonText = "Done" };
        if (await dlg.ShowAsync() == ContentDialogResult.Primary)
        {
            var pkg = new DataPackage();
            pkg.SetText(uri);
            Clipboard.SetContent(pkg);
        }
    }

    private async System.Threading.Tasks.Task ShowJoin()
    {
        var box = new TextBox { PlaceholderText = "inlines://pair?…", AcceptsReturn = false, Width = 400 };
        var dlg = new ContentDialog { XamlRoot = XamlRoot, Title = "Join another device", Content = box, PrimaryButtonText = "Continue", CloseButtonText = "Cancel" };
        if (await dlg.ShowAsync() == ContentDialogResult.Primary) App.MainWindow?.ConfirmJoin(box.Text.Trim());
    }
}
