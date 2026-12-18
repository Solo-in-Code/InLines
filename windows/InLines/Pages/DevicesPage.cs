// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Threading.Tasks;
using InLines.Core;
using InLines.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace InLines.Pages;

/// <summary>This device, pairing, and paired devices.</summary>
public sealed class DevicesPage
{
    private readonly MainWindow _w;
    /// <summary>Kept between refreshes, so typing a name is never interrupted.</summary>
    private readonly TextBox _name = new() { MinWidth = 240 };
    /// <summary>The name is shown as text with a pencil; the pencil opens the box (as on Linux).</summary>
    private bool _editing;

    public DevicesPage(MainWindow w)
    {
        _w = w;
        _name.KeyDown += (_, e) =>
        {
            if (e.Key == Windows.System.VirtualKey.Enter) SaveName();
            if (e.Key == Windows.System.VirtualKey.Escape)
            {
                _editing = false;
                _w.Rebuild();
            }
        };
    }

    private static NodeService Node => NodeService.Instance;

    private void SaveName()
    {
        var t = _name.Text.Trim();
        _editing = false;
        if (t.Length > 0) _ = Node.Do(n => n.SetDeviceName(t));
        _w.Rebuild();
    }

    public UIElement Build(Snapshot s)
    {
        var page = new StackPanel();
        UIElement nameRow;
        if (_editing)
        {
            if (_name.Parent is Panel old) old.Children.Remove(_name);
            Ui.Flat(_name);
            var box = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
            box.Children.Add(_name);
            box.Children.Add(Ui.IconButton(Ui.IconCheck, L.Tr("Save"), SaveName));
            nameRow = Ui.Row(L.Tr("Device name"), null, null, box);
        }
        else
        {
            nameRow = Ui.Property(L.Tr("Device name"), s.DeviceName,
                Ui.IconButton(Ui.IconEdit, L.Tr("Device name"), () =>
                {
                    _name.Text = s.DeviceName;
                    _editing = true;
                    _w.Rebuild();
                    _name.Focus(FocusState.Programmatic);
                    _name.SelectAll();
                }));
        }
        page.Children.Add(Ui.Group(L.Tr("This device"), null,
            nameRow,
            Ui.Property(L.Tr("Device ID"), s.DeviceId,
                Ui.IconButton(Ui.IconCopy, L.Tr("Copy"), () =>
                {
                    Ui.Copy(s.DeviceId);
                    _w.ShowNotice(L.Tr("Device ID copied"));
                }), mono: true),
            Ui.Property(L.Tr("Reachable at"), s.Addresses.Count == 0 ? L.Tr("Not listening") : string.Join("\n", s.Addresses),
                null, mono: s.Addresses.Count > 0)));

        page.Children.Add(Ui.Group(L.Tr("Pair a device"),
            L.Tr("Show the code on one device and scan it with the other. A code works once and expires in 15 minutes."),
            Ui.ActionRow(L.Tr("Show a pairing code"), null, Ui.IconQr, () => _ = ShowInviteAsync(s.ShortDeviceId)),
            Ui.ActionRow(L.Tr("Paste a pairing code"), null, Ui.IconPaste, () => _ = JoinAsync(null))));

        var rows = new List<UIElement>();
        if (s.Devices.Count == 0)
        {
            rows.Add(Ui.Row(L.Tr("No paired devices yet."),
                L.Tr("Choose “Show a pairing code” and scan it with InLines on your other device.")));
        }
        foreach (var d in s.Devices) rows.Add(DeviceRow(d));
        page.Children.Add(Ui.Group(L.Tr("Paired devices"),
            L.Tr("Only devices paired with a one-time code can connect. Every connection is authenticated with Ed25519 + ML-DSA-65 and encrypted with a post-quantum key exchange. Switch a device off to pause it; tap it to remove it."),
            rows.ToArray()));
        return page;
    }

    private UIElement DeviceRow(Device d)
    {
        var status = d.paused ? L.Tr("paused")
            : d.connected ? (d.currentAddress is null ? L.Tr("connected") : $"{L.Tr("connected")} · {d.currentAddress}")
            : L.Tr("not connected");
        var subtitle = $"{d.shortId} · {status}";
        if (!d.connected && !d.paused && d.lastError is not null) subtitle += "\n" + d.lastError;
        if (!d.connected && !d.paused && d.addresses.Count > 0) subtitle += "\n" + L.Trf("Trying: %1$s", string.Join(", ", d.addresses));
        var dot = Ui.Dot(d.paused ? Theme.P.Secondary : d.connected ? Theme.P.Green : Theme.P.Yellow);
        var did = d.id;
        var sw = Ui.Switch(!d.paused, on => _ = Node.Do(n => n.SetDevicePaused(did, !on)));
        ToolTipService.SetToolTip(sw, L.Tr("Synchronize with this device"));
        return Ui.Clickable(Ui.Row(d.name, subtitle, dot, sw), () => _ = ConfirmRemoveAsync(d));
    }

    private async Task ShowInviteAsync(string shortId)
    {
        var uri = await Node.Get(n => n.CreateInvite(new List<string>()));
        if (uri is null) return;
        var content = new StackPanel { Spacing = 12 };
        content.Children.Add(Ui.Text(L.Tr("Scan this code with InLines on the other device, or copy it. It works once and expires in 15 minutes. Afterwards, check that both devices show the same device IDs.")));
        var qr = await Ui.QrImageAsync(uri);
        content.Children.Add(new Border
        {
            Background = Theme.Brush(Microsoft.UI.Colors.White),
            CornerRadius = new CornerRadius(12),
            Padding = new Thickness(12),
            HorizontalAlignment = HorizontalAlignment.Center,
            Child = qr,
        });
        var me = Ui.Text(L.Trf("This device: %1$s", shortId), secondary: true);
        me.HorizontalAlignment = HorizontalAlignment.Center;
        me.FontFamily = new Microsoft.UI.Xaml.Media.FontFamily("Cascadia Mono,Consolas");
        content.Children.Add(me);
        var d = Ui.Dialog(L.Tr("Pair a device"), content, L.Tr("Copy pairing code"), null, L.Tr("Done"));
        if (await _w.ShowAsync(d) == ContentDialogResult.Primary)
        {
            Ui.Copy(uri);
            _w.ShowNotice(L.Tr("Pairing code copied. Send it only through a channel you trust."));
        }
    }

    /// <summary>Pairs with the device whose code is pasted (or given on the command line).</summary>
    public async Task JoinAsync(string? code)
    {
        var box = new TextBox { PlaceholderText = "inlines://pair?…", Text = code ?? "", Margin = new Thickness(0, 12, 0, 0) };
        var content = new StackPanel();
        content.Children.Add(Ui.Text(L.Tr("Paste the pairing code shown on the other device.")));
        content.Children.Add(box);
        var d = Ui.Dialog(L.Tr("Paste pairing code"), content, L.Tr("Pair"), null, L.Tr("Cancel"));
        if (await _w.ShowAsync(d) != ContentDialogResult.Primary) return;
        var uri = box.Text.Trim();
        InvitePreview preview;
        try { preview = InLinesCoreMethods.PreviewInvite(uri); }
        catch (Exception)
        {
            _w.ShowNotice(L.Tr("This is not a valid InLines pairing code."));
            return;
        }
        var id = await Node.Get(n => n.AcceptInvite(uri));
        if (id is not null)
            _w.ShowNotice(L.Trf("Pairing with %1$s (%2$s). Check that the same ID is shown there.", preview.name, preview.shortId));
        Node.Refresh();
    }

    private async Task ConfirmRemoveAsync(Device dev)
    {
        var d = Ui.Dialog(L.Trf("Remove %1$s?", dev.name),
            L.Tr("Remove it so it can no longer connect. You can pair it again later."),
            L.Tr("Remove device"), null, L.Tr("Cancel"), destructive: true);
        if (await _w.ShowAsync(d) == ContentDialogResult.Primary) await Node.Do(n => n.RemoveDevice(dev.id));
    }
}
