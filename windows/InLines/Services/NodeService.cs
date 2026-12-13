// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using InLines.Core;
using Microsoft.UI.Dispatching;

namespace InLines.Services;

/// <summary>What the window shows, read from the node in one go.</summary>
public sealed record Snapshot(
    List<Vault> Vaults,
    Dictionary<string, List<VaultFile>> Files,
    List<Device> Devices,
    List<VaultOffer> Offers,
    NodeSettings Settings,
    string DeviceId,
    string ShortDeviceId,
    string DeviceName,
    ushort? Port,
    List<string> Addresses);

/// <summary>
/// Owns the InLines node. Core calls may block briefly, so they run on the thread pool; results
/// and events are delivered on the UI thread.
/// </summary>
public sealed class NodeService : EventListener
{
    public static NodeService Instance { get; } = new();

    private InLinesNode? _node;
    private DispatcherQueue? _ui;
    private int _refreshPending;

    /// <summary>New data to show (on the UI thread).</summary>
    public event Action<Snapshot>? Changed;
    /// <summary>A short message for the user (on the UI thread).</summary>
    public event Action<string>? Notice;

    public Snapshot? Last { get; private set; }
    public string? StartupError { get; private set; }

    private static string NodeDir => Path.Combine(Prefs.DataRoot, "node");

    /// <summary>Opens and starts the node; <paramref name="done"/> runs on the UI thread.</summary>
    public void Open(DispatcherQueue ui, Action done)
    {
        _ui = ui;
        Task.Run(() =>
        {
            try
            {
                var isNew = !File.Exists(Path.Combine(NodeDir, "config.bin"));
                var node = new InLinesNode(
                    NodeDir,
                    Environment.MachineName,
                    new DpapiSecretStore(Path.Combine(Prefs.DataRoot, "secrets"), readOnly: !isNew),
                    this);
                _node = node;
                try { node.Start(); }
                catch (Exception e) { Post(() => Notice?.Invoke(L.Trf("Networking could not start: %1$s", Describe(e)))); }
            }
            catch (Exception e)
            {
                StartupError = Describe(e);
            }
            Post(done);
            RefreshNow();
        });
    }

    public void Stop()
    {
        try { _node?.Stop(); } catch (Exception) { }
    }

    public static string Describe(Exception e) => e switch
    {
        InLinesException.Failed f => f.reason,
        InLinesException.InvalidInput f => f.reason,
        InLinesException.NotFound f => f.reason,
        InLinesException.Security f => f.reason,
        _ => e.Message,
    };

    /// <summary>Runs an action on the node; reports an error; then refreshes.</summary>
    public Task<bool> Do(Action<InLinesNode> action) => Task.Run(() =>
    {
        if (_node is null) return false;
        var ok = true;
        try { action(_node); }
        catch (Exception e) { ok = false; Post(() => Notice?.Invoke(Describe(e))); }
        RefreshNow();
        return ok;
    });

    /// <summary>Reads something from the node (default, and a notice, if it fails).</summary>
    public Task<T?> Get<T>(Func<InLinesNode, T> f) => Task.Run(() =>
    {
        if (_node is null) return default;
        try { return f(_node); }
        catch (Exception e) { Post(() => Notice?.Invoke(Describe(e))); return default(T); }
    });

    private void Post(Action a) => _ui?.TryEnqueue(() => a());

    /// <summary>Refreshes soon, once for a burst of events.</summary>
    public void Refresh()
    {
        if (Interlocked.Exchange(ref _refreshPending, 1) == 1) return;
        Task.Run(async () =>
        {
            await Task.Delay(300);
            Interlocked.Exchange(ref _refreshPending, 0);
            RefreshNow();
        });
    }

    private void RefreshNow()
    {
        var n = _node;
        if (n is null) return;
        try
        {
            var vaults = n.Vaults();
            var files = new Dictionary<string, List<VaultFile>>();
            foreach (var v in vaults)
            {
                try { files[v.id] = n.Files(v.id); } catch (Exception) { files[v.id] = new(); }
            }
            Folders.MarkExisting(vaults);
            var s = new Snapshot(vaults, files, n.Devices(), n.PendingOffers(), n.Settings(), n.DeviceId(),
                n.ShortDeviceId(), n.DeviceName(), n.ListeningPort(), n.LocalAddresses());
            Post(() =>
            {
                Last = s;
                Changed?.Invoke(s);
            });
        }
        catch (Exception) { }
    }

    // Called by the core on one of its threads.
    public void OnEvent(NodeEvent @event)
    {
        switch (@event)
        {
            case NodeEvent.DevicePaired p:
                Post(() => Notice?.Invoke(L.Trf("Paired with %1$s", p.name)));
                break;
            case NodeEvent.ConflictCreated c:
                Post(() => Notice?.Invoke(L.Trf(
                    "Conflict on %1$s: the other version was saved as “%2$s”. Open the database in SaveKey and choose Merge, or merge it in another KeePass app.",
                    c.name, c.conflictName)));
                break;
        }
        Refresh();
    }
}
