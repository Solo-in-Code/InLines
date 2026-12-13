// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Text.Json;

namespace InLines.Services;

public enum Appearance { Automatic, Light, Dark }

/// <summary>The app's own choices (the node's settings are in the core), in prefs.json.</summary>
public sealed class Prefs
{
    public Appearance Appearance { get; set; } = Appearance.Automatic;
    /// <summary>A language code, or null to follow Windows.</summary>
    public string? Language { get; set; }
    /// <summary>Keep running in the notification area, and start at sign-in.</summary>
    public bool Background { get; set; } = true;
    /// <summary>Hide the window from screenshots and screen recordings (as on Android and iPhone).</summary>
    public bool BlockScreenshots { get; set; } = true;

    public static string DataRoot { get; } =
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "InLines");

    private static string FilePath => Path.Combine(DataRoot, "prefs.json");

    public static Prefs Current { get; } = Load();

    private static Prefs Load()
    {
        try
        {
            if (File.Exists(FilePath))
                return JsonSerializer.Deserialize<Prefs>(File.ReadAllText(FilePath)) ?? new Prefs();
        }
        catch (Exception) { }
        return new Prefs();
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(DataRoot);
            var tmp = FilePath + ".tmp";
            File.WriteAllText(tmp, JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true }));
            File.Move(tmp, FilePath, overwrite: true);
        }
        catch (Exception) { }
    }
}
