// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Diagnostics;
using Microsoft.Win32;

namespace InLines.Services;

/// <summary>
/// Starting InLines at sign-in (in the notification area), for the current user only: the Run
/// key for the download, the package's startup task for the Microsoft Store app.
/// </summary>
public static class Background
{
    private const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string Name = "InLines";

#if INLINES_STORE
    private const string TaskId = "InLinesStartup";

    public static async void SetAutostart(bool on)
    {
        try
        {
            var task = await Windows.ApplicationModel.StartupTask.GetAsync(TaskId);
            if (on) await task.RequestEnableAsync();
            else task.Disable();
        }
        catch (Exception) { }
    }
#else
    public static void SetAutostart(bool on)
    {
        try
        {
            using var key = Registry.CurrentUser.CreateSubKey(RunKey, writable: true);
            if (on)
            {
                var exe = Environment.ProcessPath ?? Process.GetCurrentProcess().MainModule?.FileName;
                if (exe is not null) key.SetValue(Name, $"\"{exe}\" --background");
            }
            else if (key.GetValue(Name) is not null)
            {
                key.DeleteValue(Name, throwOnMissingValue: false);
            }
        }
        catch (Exception) { }
    }
#endif
}
