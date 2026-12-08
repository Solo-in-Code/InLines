// SPDX-License-Identifier: GPL-3.0-or-later
using Microsoft.UI.Xaml;
using InLines.Services;

namespace InLines;

public partial class App : Application
{
    public static MainWindow? MainWindow { get; private set; }

    public App()
    {
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        MainWindow = new MainWindow();
        NodeService.Instance.Open(MainWindow.DispatcherQueue);
        MainWindow.Activate();
        // Invitation passed on the command line (inlines://pair?...).
        foreach (var a in System.Environment.GetCommandLineArgs())
        {
            if (a.StartsWith("inlines://pair?", System.StringComparison.Ordinal))
                MainWindow.ConfirmJoin(a);
        }
    }
}
