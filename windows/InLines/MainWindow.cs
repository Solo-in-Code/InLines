// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Linq;
using System.Threading.Tasks;
using InLines.Pages;
using InLines.Services;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace InLines;

/// <summary>
/// The window: Vaults, Devices and Settings along the top, a banner for vaults shared with you,
/// short notices. Closing it keeps InLines in the notification area while it synchronizes in the
/// background; Quit InLines (on the icon there) stops it.
/// </summary>
public sealed class MainWindow : Window
{
    private readonly Grid _root = new();
    private readonly NavigationView _nav = new();
    private readonly NavigationViewItem _vaultsItem = new() { Tag = "vaults" };
    private readonly NavigationViewItem _devicesItem = new() { Tag = "devices" };
    private readonly NavigationViewItem _settingsItem = new() { Tag = "settings" };
    private readonly ScrollViewer _scroll = new() { HorizontalScrollMode = ScrollMode.Disabled };
    private readonly Border _content = new() { MaxWidth = 760, Padding = new Thickness(24, 20, 24, 32) };
    private readonly InfoBar _offer = new() { IsClosable = false, Severity = InfoBarSeverity.Informational };
    private readonly InfoBar _notice = new() { IsClosable = true, Severity = InfoBarSeverity.Success };
    private readonly Button _review = new();
    private readonly DispatcherQueueTimer _noticeTimer;
    private readonly VaultsPage _vaults;
    private readonly DevicesPage _devices;
    private readonly SettingsPage _settings;
    private string _page = "vaults";
    private Tray? _tray;
    private bool _quitting;

    public IntPtr Hwnd { get; }

    public MainWindow()
    {
        Title = "InLines";
        Hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        AppWindow.Resize(new Windows.Graphics.SizeInt32(960, 720));
        AppWindow.SetIcon(System.IO.Path.Combine(AppContext.BaseDirectory, "Assets", "InLines.ico"));
        _vaults = new VaultsPage(this);
        _devices = new DevicesPage(this);
        _settings = new SettingsPage(this);

        _nav.PaneDisplayMode = NavigationViewPaneDisplayMode.Top;
        _nav.IsBackButtonVisible = NavigationViewBackButtonVisible.Collapsed;
        _nav.IsSettingsVisible = false;
        _vaultsItem.Icon = Ui.Icon(Ui.IconLock);
        _devicesItem.Icon = Ui.Icon(Ui.IconDevices);
        _settingsItem.Icon = Ui.Icon(Ui.IconSettings);
        _nav.MenuItems.Add(_vaultsItem);
        _nav.MenuItems.Add(_devicesItem);
        _nav.MenuItems.Add(_settingsItem);
        _nav.SelectedItem = _vaultsItem;
        _nav.SelectionChanged += (_, e) =>
        {
            _page = (e.SelectedItem as NavigationViewItem)?.Tag as string ?? "vaults";
            Rebuild();
            _scroll.ChangeView(null, 0, null, true);
        };
        _content.HorizontalAlignment = HorizontalAlignment.Stretch;
        _scroll.Content = new Grid { Children = { _content } };
        _nav.Content = _scroll;

        _review.Click += async (_, _) => await _vaults.ReviewOfferAsync();
        _offer.ActionButton = _review;
        _root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        _root.RowDefinitions.Add(new RowDefinition());
        Grid.SetRow(_notice, 1);
        Grid.SetRow(_nav, 2);
        _root.Children.Add(_offer);
        _root.Children.Add(_notice);
        _root.Children.Add(_nav);
        Content = _root;

        _noticeTimer = DispatcherQueue.CreateTimer();
        _noticeTimer.Interval = TimeSpan.FromSeconds(6);
        _noticeTimer.IsRepeating = false;
        _noticeTimer.Tick += (_, _) => _notice.IsOpen = false;

        Relabel();
        ApplyTheme();
        ApplyScreenshotBlocking();
        NodeService.Instance.Changed += _ => Rebuild();
        NodeService.Instance.Notice += ShowNotice;
        Windows.UI.ViewManagement.UISettings settings = new();
        settings.ColorValuesChanged += (_, _) => DispatcherQueue.TryEnqueue(() =>
        {
            if (Prefs.Current.Appearance == Appearance.Automatic) ApplyTheme();
        });
        _systemSettings = settings;

        AppWindow.Closing += OnClosing;
        UpdateTray();
    }

    private readonly Windows.UI.ViewManagement.UISettings _systemSettings;

    /// <summary>The window's close button: hide while synchronizing in the background, else quit.</summary>
    private void OnClosing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (_quitting) return;
        if (Prefs.Current.Background)
        {
            args.Cancel = true;
            AppWindow.Hide();
            return;
        }
        Quit();
    }

    public void ShowFromTray()
    {
        AppWindow.Show();
        if (AppWindow.Presenter is OverlappedPresenter p && p.State == OverlappedPresenterState.Minimized) p.Restore();
        Activate();
        Native.SetForegroundWindow(Hwnd);
    }

    public void Quit()
    {
        if (_quitting) return;
        _quitting = true;
        _tray?.Dispose();
        _tray = null;
        NodeService.Instance.Stop();
        Application.Current.Exit();
    }

    /// <summary>The notification-area icon is there while InLines synchronizes in the background.</summary>
    public void UpdateTray()
    {
        if (Prefs.Current.Background)
        {
            _tray ??= new Tray(Hwnd, ShowFromTray, Quit);
            _tray.SetVisible(true);
        }
        else
        {
            _tray?.SetVisible(false);
        }
    }

    public void ApplyScreenshotBlocking() =>
        Native.SetWindowDisplayAffinity(Hwnd, Prefs.Current.BlockScreenshots ? Native.WDA_EXCLUDEFROMCAPTURE : Native.WDA_NONE);

    public void ApplyTheme()
    {
        _root.RequestedTheme = Theme.Element;
        _root.Background = Theme.Brush(Theme.P.Background);
        _nav.Background = Theme.Brush(Theme.P.Background);
        if (AppWindowTitleBar.IsCustomizationSupported())
        {
            var tb = AppWindow.TitleBar;
            tb.BackgroundColor = tb.InactiveBackgroundColor = Theme.P.Background;
            tb.ButtonBackgroundColor = tb.ButtonInactiveBackgroundColor = Theme.P.Background;
            tb.ForegroundColor = tb.ButtonForegroundColor = Theme.P.Text;
            tb.InactiveForegroundColor = tb.ButtonInactiveForegroundColor = Theme.P.Secondary;
        }
        Rebuild();
    }

    /// <summary>Texts again, in the language just chosen.</summary>
    public void Relabel()
    {
        _vaultsItem.Content = L.Tr("Vaults");
        _devicesItem.Content = L.Tr("Devices");
        _settingsItem.Content = L.Tr("Settings");
        _review.Content = L.Tr("Review");
        Rebuild();
    }

    /// <summary>Builds the page on screen again from the latest data.</summary>
    public void Rebuild()
    {
        var s = NodeService.Instance.Last;
        if (NodeService.Instance.StartupError is string error)
        {
            _offer.IsOpen = false;
            var e = Ui.Group(null, null, Ui.Row(L.Tr("InLines cannot start"), error, Ui.Tile(Ui.IconWarning, warning: true)));
            _content.Child = e;
            return;
        }
        if (s is null)
        {
            _content.Child = new ProgressRing { IsActive = true, Margin = new Thickness(0, 60, 0, 0) };
            return;
        }
        _offer.IsOpen = s.Offers.Count > 0;
        _offer.Message = s.Offers.Count switch
        {
            0 => "",
            1 => L.Trf("%1$s wants to share “%2$s” with you", s.Offers[0].deviceName, s.Offers[0].label),
            var n => L.Trf("%1$d vaults are waiting for your approval", n),
        };
        _content.Child = _page switch
        {
            "devices" => _devices.Build(s),
            "settings" => _settings.Build(s),
            _ => _vaults.Build(s),
        };
    }

    public void ShowNotice(string text)
    {
        _notice.Message = text;
        _notice.IsOpen = true;
        _noticeTimer.Stop();
        _noticeTimer.Start();
    }

    public Task<ContentDialogResult> ShowAsync(ContentDialog d) => Ui.ShowAsync(d, _root.XamlRoot);

    /// <summary>An invitation given on the command line (inlines://pair?…).</summary>
    public void Join(string code)
    {
        _nav.SelectedItem = _devicesItem;
        _ = _devices.JoinAsync(code);
    }
}
