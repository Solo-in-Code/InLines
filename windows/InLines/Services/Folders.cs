// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using InLines.Core;

namespace InLines.Services;

/// <summary>
/// Vault folders that InLines keeps for you in "InLines Vaults" in your user folder, one folder per
/// vault, as on Linux and Android. (You can still choose any other folder.)
///
/// Each folder made here holds a hidden ".inlines-vault" file with the vault's ID (never
/// synchronized: only .kdbx files are). When a vault that was stopped is shared with this computer
/// again, its old folder is used again instead of a new "Name 2" copy.
/// </summary>
public static class Folders
{
    private const string Marker = ".inlines-vault";

    private static string Home => Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);

    /// <summary>C:\Users\you\InLines Vaults.</summary>
    public static string Root => Path.Combine(Home, "InLines Vaults");

    /// <summary>The path as people read it: "InLines Vaults\Name" inside the user folder.</summary>
    public static string Display(string path)
    {
        var home = Home.TrimEnd('\\') + "\\";
        return path.StartsWith(home, StringComparison.OrdinalIgnoreCase) ? path[home.Length..] : path;
    }

    private static string Canonical(string p)
    {
        try { return Path.GetFullPath(p).TrimEnd('\\').ToLowerInvariant(); }
        catch (Exception) { return p.ToLowerInvariant(); }
    }

    private static bool InsideRoot(string p) =>
        string.Equals(Path.GetDirectoryName(Canonical(p)), Canonical(Root), StringComparison.OrdinalIgnoreCase);

    private static string? MarkerOf(string dir)
    {
        try
        {
            var f = Path.Combine(dir, Marker);
            if (!File.Exists(f)) return null;
            var s = File.ReadAllText(f).Trim();
            return s.Length > 0 ? s : null;
        }
        catch (Exception) { return null; }
    }

    /// <summary>Remember which vault a folder in InLines Vaults belongs to.</summary>
    public static void Mark(string dir, string vaultId)
    {
        if (!InsideRoot(dir) || MarkerOf(dir) == vaultId) return;
        try
        {
            var f = Path.Combine(dir, Marker);
            if (File.Exists(f)) File.SetAttributes(f, FileAttributes.Normal);
            File.WriteAllText(f, vaultId);
            File.SetAttributes(f, FileAttributes.Hidden);
        }
        catch (Exception) { }
    }

    /// <summary>Folders made before markers existed get one.</summary>
    public static void MarkExisting(IEnumerable<Vault> vaults)
    {
        foreach (var v in vaults) Mark(v.path, v.id);
    }

    private static HashSet<string> Used(IEnumerable<Vault> vaults) => vaults.Select(v => Canonical(v.path)).ToHashSet();

    private static bool IsFreeAndEmpty(string dir, HashSet<string> used) =>
        !Directory.Exists(dir)
        || (!used.Contains(Canonical(dir)) && MarkerOf(dir) is null && !Directory.EnumerateFileSystemEntries(dir).Any());

    /// <summary>"Name", or "Name 2", "Name 3"… if that is taken. Not created yet.</summary>
    private static string NewFolder(string label, HashSet<string> used)
    {
        var safe = InLinesCoreMethods.SafeFolderName(label);
        var f = Path.Combine(Root, safe);
        for (var i = 2; !IsFreeAndEmpty(f, used); i++) f = Path.Combine(Root, $"{safe} {i}");
        return f;
    }

    /// <summary>The folder for a new vault. Not created yet.</summary>
    public static string ForNewVault(string label, IEnumerable<Vault> vaults) => NewFolder(label, Used(vaults));

    /// <summary>The folder for a vault shared by another device. Not created yet.</summary>
    public static string ForShared(string label, string vaultId, IList<Vault> vaults)
    {
        var already = vaults.FirstOrDefault(v => v.id == vaultId);
        if (already is not null) return already.path;
        var used = Used(vaults);
        var free = Directory.Exists(Root)
            ? Directory.EnumerateDirectories(Root).Where(p => !used.Contains(Canonical(p))).ToList()
            : new List<string>();
        // 1. The folder this vault used before it was stopped on this computer.
        var previous = free.FirstOrDefault(p => MarkerOf(p) == vaultId);
        if (previous is not null) return previous;
        // 2. A folder with the same name, from before markers existed. Files that differ from the
        //    other device's are kept as conflict copies, so nothing can be lost.
        var safe = InLinesCoreMethods.SafeFolderName(label);
        var same = free.FirstOrDefault(p => Path.GetFileName(p) == safe && MarkerOf(p) is null);
        return same ?? NewFolder(label, used);
    }
}
