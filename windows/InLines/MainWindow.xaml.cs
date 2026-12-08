// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Linq;
using InLines.Core;
using InLines.Pages;
using InLines.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace InLines;

public sealed partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1000, 720));
        AppWindow.SetIcon("Assets/InLines.ico");
        ContentFrame.Navigate(typeof(VaultsPage));
        NodeService.Instance.Changed += UpdateOfferBar;
        NodeService.Instance.Notice += ShowNotice;
        Closed += (_, _) => NodeService.Instance.Stop();
    }

    private void OnNavigate(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        var tag = (args.SelectedItem as NavigationViewItem)?.Tag as string;
        ContentFrame.Navigate(tag switch
        {
            "devices" => typeof(DevicesPage),
            "security" => typeof(SecurityPage),
            _ => typeof(VaultsPage),
        });
    }

    private void ShowNotice(string text)
    {
        NoticeBar.Message = text;
        NoticeBar.IsOpen = true;
    }

    private void UpdateOfferBar()
    {
        var o = NodeService.Instance.Offers.FirstOrDefault();
        OfferBar.IsOpen = o is not null;
        if (o is not null) OfferBar.Message = $"{o.deviceName} wants to share “{o.label}” with you.";
    }

    private async void OnReviewOffer(object sender, RoutedEventArgs e)
    {
        var o = NodeService.Instance.Offers.FirstOrDefault();
        if (o is null) return;
        var dlg = new ContentDialog
        {
            XamlRoot = Content.XamlRoot,
            Title = "Accept shared vault?",
            Content = $"{o.deviceName} wants to share the vault “{o.label}”. Only accept vaults from your own devices. Choose a folder to keep it in.",
            PrimaryButtonText = "Choose folder…",
            SecondaryButtonText = "Ignore",
            CloseButtonText = "Later",
            DefaultButton = ContentDialogButton.Primary,
        };
        var r = await dlg.ShowAsync();
        if (r == ContentDialogResult.Primary)
        {
            var path = await Ui.PickFolderAsync(this);
            if (path is not null) await NodeService.Instance.Do(n => n.AcceptOffer(o.deviceId, o.vaultId, path));
        }
        else if (r == ContentDialogResult.Secondary)
        {
            await NodeService.Instance.Do(n => n.DismissOffer(o.deviceId, o.vaultId));
        }
    }

    public async void ConfirmJoin(string uri)
    {
        InvitePreview p;
        try { p = InLinesCoreMethods.PreviewInvite(uri); }
        catch (Exception) { ShowNotice("That is not a valid In Lines invitation."); return; }
        // Wait until the window has a XamlRoot.
        while (Content.XamlRoot is null) await System.Threading.Tasks.Task.Delay(50);
        var dlg = new ContentDialog
        {
            XamlRoot = Content.XamlRoot,
            Title = $"Pair with {p.name}?",
            Content = $"Device ID {p.shortId}\nCheck that the other device shows the same ID.",
            PrimaryButtonText = "Pair",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
        };
        if (await dlg.ShowAsync() == ContentDialogResult.Primary)
            await NodeService.Instance.Do(n => n.AcceptInvite(uri));
    }
}
