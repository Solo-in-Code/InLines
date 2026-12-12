// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Threading.Tasks;
using InLines.Core;
using Microsoft.UI.Dispatching;

namespace InLines.Services;

/// <summary>
/// Owns the InLines node. Core calls may block briefly, so they run on the
/// thread pool; results and events are delivered on the UI thread.
/// </summary>
public sealed class NodeService : EventListener
{
    public static NodeService Instance { get; } = new();

    private InLinesNode? _node;
    private DispatcherQueue? _ui;

    public event Action? Changed;
    public event Action<string>? Notice;

    public string DeviceId { get; private set; } = "";
    public string ShortDeviceId { get; private set; } = "";
    public string DeviceName { get; private set; } = "";
    public List<Device> Devices { get; private set; } = new();
    public List<Vault> Vaults { get; private set; } = new();
    public Dictionary<string, List<VaultFile>> Files { get; private set; } = new();
    public List<VaultOffer> Offers { get; private set; } = new();
    public NodeSettings? Settings { get; private set; }
    public ushort? Port { get; private set; }
    public List<string> Addresses { get; private set; } = new();
    public string? StartupError { get; private set; }

    public static bool IsFreeBuild =>
#if INLINES_FREE
        true;
#else
        false;
#endif

    private static string DataRoot =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "InLines");

    public void Open(DispatcherQueue ui)
    {
        _ui = ui;
        Task.Run(() =>
        {
            try
            {
                var node = new InLinesNode(
                    Path.Combine(DataRoot, "node"),
                    Environment.MachineName,
                    new DpapiSecretStore(Path.Combine(DataRoot, "secrets")),
                    this);
                Port = node.Start();
                _node = node;
            }
            catch (Exception e)
            {
                StartupError = Describe(e);
            }
            Refresh();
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

    /// <summary>Run an action on the node, report errors, then refresh.</summary>
    public Task Do(Action<InLinesNode> action) => Task.Run(() =>
    {
        if (_node is null) return;
        try { action(_node); }
        catch (Exception e) { Post(() => Notice?.Invoke(Describe(e))); }
        Refresh();
    });

    public Task<T?> Get<T>(Func<InLinesNode, T> f) => Task.Run(() =>
    {
        if (_node is null) return default;
        try { return f(_node); }
        catch (Exception e) { Post(() => Notice?.Invoke(Describe(e))); return default(T); }
    });

    private void Post(Action a) => _ui?.TryEnqueue(() => a());

    public void Refresh()
    {
        var n = _node;
        if (n is null) { Post(() => Changed?.Invoke()); return; }
        var vaults = n.Vaults();
        var files = new Dictionary<string, List<VaultFile>>();
        foreach (var v in vaults)
        {
            try { files[v.id] = n.Files(v.id); } catch (Exception) { files[v.id] = new(); }
        }
        var devices = n.Devices();
        var offers = n.PendingOffers();
        var settings = n.Settings();
        var id = n.DeviceId();
        var shortId = n.ShortDeviceId();
        var name = n.DeviceName();
        var port = n.ListeningPort();
        var addresses = n.LocalAddresses();
        Post(() =>
        {
            Addresses = addresses;
            Vaults = vaults; Files = files; Devices = devices; Offers = offers; Settings = settings;
            DeviceId = id; ShortDeviceId = shortId; DeviceName = name; Port = port;
            Changed?.Invoke();
        });
    }

    // Called by the core on one of its threads.
    public void OnEvent(NodeEvent @event)
    {
        switch (@event)
        {
            case NodeEvent.DevicePaired p:
                Post(() => Notice?.Invoke($"Paired with {p.name}"));
                break;
            case NodeEvent.ConflictCreated c:
                Post(() => Notice?.Invoke($"Conflict on {c.name}: the other version was saved as “{c.conflictName}”. Open the database in SaveKey and choose Merge, or merge it in another KeePass app."));
                break;
        }
        Task.Run(Refresh);
    }
}
