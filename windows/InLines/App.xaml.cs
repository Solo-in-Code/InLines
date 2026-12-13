// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Linq;
using InLines.Services;
using Microsoft.UI.Xaml;

namespace InLines;

public partial class App : Application
{
    public static App? Instance { get; private set; }
    private MainWindow? _window;

    public App()
    {
        Instance = this;
        L.Use(Prefs.Current.Language);
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        _window = new MainWindow();
        if (Prefs.Current.Background) Background.SetAutostart(true);
        NodeService.Instance.Open(_window.DispatcherQueue, () => { });
        // Started at sign-in: stay in the notification area (only while synchronizing in the background).
        if (!(Program.StartHidden && Prefs.Current.Background)) _window.Activate();
        var code = Environment.GetCommandLineArgs().FirstOrDefault(a => a.StartsWith("inlines://pair?", StringComparison.Ordinal));
        if (code is not null) _window.Join(code);
    }

    /// <summary>InLines was started again: bring the window forward.</summary>
    public void ShowWindowFromAnyThread() => _window?.DispatcherQueue.TryEnqueue(() => _window.ShowFromTray());
}
