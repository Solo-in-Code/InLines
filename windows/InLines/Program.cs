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

    private static string? _log;

    /// <summary>
    /// Notes a step of the start in %LOCALAPPDATA%\InLines\startup.log (written anew at each
    /// start), so that even a start Windows cuts short shows how far it got.
    /// </summary>
    public static void Trace(string step)
    {
        try
        {
            if (_log is null)
            {
                var dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "InLines");
                Directory.CreateDirectory(dir);
                _log = Path.Combine(dir, "startup.log");
                File.WriteAllText(_log, $"{DateTime.Now:u} InLines {typeof(Program).Assembly.GetName().Version} on {Environment.OSVersion} {RuntimeInformation.ProcessArchitecture}\n");
            }
            File.AppendAllText(_log, $"{DateTime.Now:HH:mm:ss.fff} {step}\n");
        }
        catch (Exception)
        {
            // A log that cannot be written must not stop InLines.
        }
    }

    [STAThread]
    public static int Main(string[] args)
    {
        Trace("start");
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
        var activated = AppInstance.GetCurrent().GetActivatedEventArgs();
        // Started at sign-in: by the Run key (--background) or the Store app's startup task.
        StartHidden = Array.Exists(args, a => a == "--background")
            || activated.Kind == ExtendedActivationKind.StartupTask;
        PairingCode = CodeIn(activated) ?? Array.Find(args, a => a.StartsWith("inlines://pair?", StringComparison.Ordinal));
        var main = AppInstance.FindOrRegisterForKey("InLines");
        if (!main.IsCurrent)
        {
            Trace("already running: bringing that one forward");
            Task.Run(() => main.RedirectActivationToAsync(activated).AsTask()).Wait();
            return 0;
        }
        main.Activated += (_, e) =>
        {
            App.Instance?.ShowWindowFromAnyThread();
            if (CodeIn(e) is string code) App.Instance?.JoinFromAnyThread(code);
        };
        Trace("starting WinUI");
        Application.Start(_ =>
        {
            try
            {
                SynchronizationContext.SetSynchronizationContext(
                    new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread()));
                new App();
            }
            catch (Exception e)
            {
                // Inside WinUI an exception would end the process without a word.
                Fail(e);
                Environment.Exit(1);
            }
        });
        Trace("WinUI ended");
        return 0;
    }

    /// <summary>A pairing code InLines was opened with (an inlines://pair?… link), if any.</summary>
    public static string? PairingCode { get; private set; }

    /// <summary>The pairing code in an activation: a link opened (the Store app) or a command line.</summary>
    private static string? CodeIn(AppActivationArguments a)
    {
        try
        {
            if (a.Kind == ExtendedActivationKind.Protocol && a.Data is Windows.ApplicationModel.Activation.IProtocolActivatedEventArgs p)
            {
                var uri = p.Uri.AbsoluteUri;
                return uri.StartsWith("inlines://pair?", StringComparison.Ordinal) ? uri : null;
            }
            if (a.Kind == ExtendedActivationKind.Launch && a.Data is Windows.ApplicationModel.Activation.ILaunchActivatedEventArgs l)
            {
                foreach (var part in l.Arguments.Split(' ', StringSplitOptions.RemoveEmptyEntries))
                {
                    var t = part.Trim('"');
                    if (t.StartsWith("inlines://pair?", StringComparison.Ordinal)) return t;
                }
            }
        }
        catch (Exception) { }
        return null;
    }

    /// <summary>
    /// Says why InLines stopped instead of closing without a word: a message box, and the
    /// details in %LOCALAPPDATA%\InLines\startup-error.txt.
    /// </summary>
    public static void Fail(Exception e)
    {
        Trace("failed: " + e.GetType().Name + ": " + e.Message);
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
