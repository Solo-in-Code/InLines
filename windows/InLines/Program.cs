// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using InLines.Services;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppLifecycle;

namespace InLines;

/// <summary>
/// Starts InLines once: a second start (from the Start menu, or at sign-in while it already runs)
/// only brings the running one's window forward.
/// </summary>
public static class Program
{
    /// <summary>Started at sign-in: stay in the notification area.</summary>
    public static bool StartHidden { get; private set; }

    [STAThread]
    public static int Main(string[] args)
    {
        AppDomain.CurrentDomain.UnhandledException += (_, e) =>
        {
            if (e.ExceptionObject is Exception ex) Fail(ex);
        };
        try
        {
            return Run(args);
        }
        catch (Exception e)
        {
            Fail(e);
            return 1;
        }
    }

    private static int Run(string[] args)
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        StartHidden = Array.Exists(args, a => a == "--background");
        var main = AppInstance.FindOrRegisterForKey("InLines");
        if (!main.IsCurrent)
        {
            var activation = AppInstance.GetCurrent().GetActivatedEventArgs();
            Task.Run(() => main.RedirectActivationToAsync(activation).AsTask()).Wait();
            return 0;
        }
        main.Activated += (_, _) => App.Instance?.ShowWindowFromAnyThread();
        Application.Start(_ =>
        {
            SynchronizationContext.SetSynchronizationContext(
                new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
            new App();
        });
        return 0;
    }

    /// <summary>
    /// Says why InLines stopped instead of closing without a word: a message box, and the
    /// details in %LOCALAPPDATA%\InLines\startup-error.txt.
    /// </summary>
    private static void Fail(Exception e)
    {
        var file = "";
        try
        {
            var dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "InLines");
            Directory.CreateDirectory(dir);
            file = Path.Combine(dir, "startup-error.txt");
            File.WriteAllText(file, $"{DateTime.Now:u}\n{Environment.OSVersion} {RuntimeInformation.ProcessArchitecture}\n\n{e}\n");
        }
        catch (Exception)
        {
            file = "";
        }
        var title = "InLines could not start.";
        try
        {
            L.Use(null);
            title = L.Tr("InLines could not start.");
        }
        catch (Exception)
        {
            // English, then.
        }
        var text = $"{title}\n\n{e.GetType().Name}: {e.Message}" + (file.Length > 0 ? $"\n\n{file}" : "");
        Native.MessageBoxW(IntPtr.Zero, text, "InLines", Native.MB_ICONERROR);
    }
}
