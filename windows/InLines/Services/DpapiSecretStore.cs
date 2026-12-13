// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using InLines.Core;

namespace InLines.Services;

/// <summary>
/// The core's secrets (identity seed, storage key), encrypted with Windows
/// DPAPI for the current user. Files live in the app's local data folder,
/// which is not roamed. Never written in clear.
/// </summary>
public sealed class DpapiSecretStore : PlatformSecretStore
{
    private readonly string _dir;
    /// <summary>
    /// When the node already has data, its keys exist: the store must never make new ones (if
    /// the old ones cannot be read, starting must fail instead of hiding them behind new keys).
    /// </summary>
    private readonly bool _readOnly;

    public DpapiSecretStore(string dir, bool readOnly)
    {
        _dir = dir;
        _readOnly = readOnly;
        Directory.CreateDirectory(dir);
    }

    private string PathOf(string key)
    {
        if (!key.All(c => char.IsAsciiLetterOrDigit(c) || c == '-')) throw new ArgumentException("bad key name");
        return Path.Combine(_dir, key + ".bin");
    }

    private static byte[] Entropy(string key) => SHA256.HashData(Encoding.UTF8.GetBytes("InLines secret v1:" + key));

    public byte[]? Get(string key)
    {
        try
        {
            var p = PathOf(key);
            if (!File.Exists(p)) return null;
            return ProtectedData.Unprotect(File.ReadAllBytes(p), Entropy(key), DataProtectionScope.CurrentUser);
        }
        catch (Exception) { return null; }
    }

    public bool Set(string key, byte[] value)
    {
        if (_readOnly) return false;
        try
        {
            var p = PathOf(key);
            var tmp = p + ".tmp";
            var blob = ProtectedData.Protect(value, Entropy(key), DataProtectionScope.CurrentUser);
            using (var f = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None))
            {
                f.Write(blob);
                f.Flush(true);
            }
            File.Move(tmp, p, overwrite: true);
            return true;
        }
        catch (Exception) { return false; }
    }

    public bool Delete(string key)
    {
        if (_readOnly) return false;
        try { File.Delete(PathOf(key)); return true; }
        catch (Exception) { return false; }
    }
}
