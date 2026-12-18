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
        Program.Trace("loading XAML resources");
        InitializeComponent();
        // An exception WinUI does not handle would end InLines without a word: say it first.
        UnhandledException += (_, e) =>
        {
            Program.Fail(e.Exception);
            Environment.Exit(1);
        };
        Program.Trace("XAML resources loaded");
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        try
        {
            Program.Trace("building the window");
            _window = new MainWindow();
            if (Prefs.Current.Background) Background.SetAutostart(true);
            Program.Trace("opening the core");
            NodeService.Instance.Open(_window.DispatcherQueue, () => { });
            // Started at sign-in: stay in the notification area (only while synchronizing in the background).
            if (!(Program.StartHidden && Prefs.Current.Background)) _window.Activate();
            Program.Trace(Program.StartHidden ? "started in the notification area" : "window shown");
            if (Program.PairingCode is string code) _window.Join(code);
        }
        catch (Exception e)
        {
            Program.Fail(e);
            Environment.Exit(1);
        }
    }

    /// <summary>InLines was started again: bring the window forward.</summary>
    public void ShowWindowFromAnyThread() => _window?.DispatcherQueue.TryEnqueue(() => _window.ShowFromTray());

    /// <summary>A pairing link opened while InLines was already running.</summary>
    public void JoinFromAnyThread(string code) => _window?.DispatcherQueue.TryEnqueue(() => _window.Join(code));
}
