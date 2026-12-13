// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Diagnostics;
using Microsoft.Win32;

namespace InLines.Services;

/// <summary>Starting InLines at sign-in (in the notification area), for the current user only.</summary>
public static class Background
{
    private const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string Name = "InLines";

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
}
