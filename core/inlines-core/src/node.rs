// SPDX-License-Identifier: GPL-3.0-or-later
//! The synchronization node: listener, connector, LAN discovery, sessions
//! and the sync loop, plus the public API used by every platform app.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{mpsc, watch, Mutex, Notify, Semaphore};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_rustls::{TlsAcceptor, TlsConnector, TlsStream};

use crate::auth::{self, PeerIdentity, Role};
use crate::config::{DeviceConfig, NodeConfig, VaultConfig};
use crate::crypto::{DeviceId, Identity, Sha256, StorageKey};
use crate::discovery;
use crate::error::{Error, Result};
use crate::invite::{self, Invite};
use crate::protocol::{
    read_message, sanitize_label, write_message, Message, TransferError, VaultAnnounce, VaultId, CHUNK_SIZE,
    MAX_FILES_PER_VAULT, MAX_RECORDS_PER_MESSAGE,
};
use crate::secrets::{SecretStore, KEY_IDENTITY, KEY_STORAGE};
use crate::store;
use crate::tls::{self, TlsCert};
use crate::vault::{self, Action, Expect, LocalIndex, VaultFs, VersionInfo};
use crate::version::FileRecord;

const INVITE_TTL: Duration = Duration::from_secs(15 * 60);
const MAX_PENDING_HANDSHAKES: usize = 32;
const IDLE_TIMEOUT: Duration = Duration::from_secs(180);
const PING_INTERVAL: Duration = Duration::from_secs(60);
const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(30);

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

/// Events reported to the user interface.
#[derive(Debug, Clone)]
pub enum Event {
    StateChanged,
    DeviceConnected { device: DeviceId, name: String },
    DeviceDisconnected { device: DeviceId },
    DevicePaired { device: DeviceId, name: String },
    VaultOffered { device: DeviceId, vault: VaultId, label: String },
    FileUpdated { vault: VaultId, name: String },
    FileDeleted { vault: VaultId, name: String },
    ConflictCreated { vault: VaultId, name: String, conflict_name: String },
    Error { context: String, message: String },
}

pub trait EventSink: Send + Sync {
    fn on_event(&self, event: Event);
}

/// An event sink that discards everything.
pub struct NoEvents;
impl EventSink for NoEvents {
    fn on_event(&self, _e: Event) {}
}

#[derive(Debug, Clone)]
pub struct NodeOptions {
    pub settle_ms: i64,
    pub scan_interval: Duration,
    pub connect_interval: Duration,
    pub io_timeout: Duration,
}

impl Default for NodeOptions {
    fn default() -> Self {
        Self {
            settle_ms: 2000,
            scan_interval: Duration::from_secs(10),
            connect_interval: Duration::from_secs(20),
            io_timeout: Duration::from_secs(15),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub name: String,
    pub connected: bool,
    pub paused: bool,
    pub addresses: Vec<String>,
    pub current_address: Option<String>,
    /// Why the last connection attempts failed (empty while connected).
    pub last_error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct VaultInfo {
    pub id: VaultId,
    pub label: String,
    pub path: PathBuf,
    pub devices: Vec<DeviceId>,
    pub paused: bool,
    pub file_count: u32,
    pub last_error: Option<String>,
    pub last_sync_ms: i64,
}

#[derive(Debug, Clone)]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
    pub sha256_prefix: String,
    pub modified_ms: i64,
    pub modified_here: bool,
    pub deleted: bool,
    /// Connected peers that have exactly this version.
    pub peers_in_sync: u32,
    /// Connected peers that share the vault.
    pub peers_connected: u32,
}

#[derive(Debug, Clone)]
pub struct OfferInfo {
    pub device: DeviceId,
    pub device_name: String,
    pub vault: VaultId,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub listen: bool,
    pub listen_port: u16,
    pub discovery: bool,
    pub versions_to_keep: u32,
    pub propagate_deletes: bool,
}

// ---------------------------------------------------------------------------
// Internal state
// ---------------------------------------------------------------------------

struct PendingInvite {
    secret: [u8; 32],
    expires: Instant,
}

struct VaultRuntime {
    index: LocalIndex,
    last_error: Option<String>,
    last_sync_ms: i64,
}

#[derive(Default)]
struct SessionVaults {
    announced: HashSet<VaultId>,
    mutual: HashSet<VaultId>,
}

#[derive(Clone)]
struct SessionHandle {
    conn_id: u64,
    initiator: DeviceId,
    addr: SocketAddr,
    tx: mpsc::Sender<Message>,
    transfers: Arc<std::sync::Mutex<HashMap<u32, mpsc::Sender<Message>>>>,
    vaults: Arc<std::sync::Mutex<SessionVaults>>,
    serve_slots: Arc<Semaphore>,
    close: Arc<Notify>,
}

impl SessionHandle {
    fn is_mutual(&self, v: &VaultId) -> bool {
        self.vaults.lock().map(|s| s.mutual.contains(v)).unwrap_or(false)
    }
}

struct RunState {
    shutdown: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
    port: Option<u16>,
}

struct State {
    config: NodeConfig,
    vaults: HashMap<VaultId, Arc<Mutex<VaultRuntime>>>,
    sessions: HashMap<DeviceId, SessionHandle>,
    invites: Vec<PendingInvite>,
    joining: HashMap<DeviceId, [u8; 32]>,
    offers: Vec<OfferInfo>,
    discovered: HashMap<DeviceId, SocketAddr>,
    hints: Vec<String>,
    connecting: HashSet<String>,
    /// Devices with a connection attempt in flight: one at a time per device, so a device never
    /// opens two sessions to the same peer at once (see `connector_task`).
    dialing: HashSet<DeviceId>,
    /// Failed connection attempts per device: address -> (time, reason).
    attempts: HashMap<DeviceId, BTreeMap<String, (i64, String)>>,
    run: Option<RunState>,
}

type RemoteKey = (VaultId, DeviceId);

struct Inner {
    data_dir: PathBuf,
    identity: Identity,
    storage_key: StorageKey,
    tls: TlsCert,
    server_cfg: Arc<rustls::ServerConfig>,
    client_cfg: Arc<rustls::ClientConfig>,
    opts: NodeOptions,
    state: Mutex<State>,
    /// Remote indexes. A std mutex, never held across an await.
    remote: std::sync::Mutex<HashMap<RemoteKey, BTreeMap<String, FileRecord>>>,
    sync_notify: Notify,
    connect_notify: Notify,
    next_id: AtomicU64,
    events_tx: mpsc::UnboundedSender<Event>,
    events_rx: std::sync::Mutex<Option<mpsc::UnboundedReceiver<Event>>>,
    sink: Arc<dyn EventSink>,
    handshakes: Arc<Semaphore>,
}

impl Inner {
    fn emit(&self, e: Event) {
        let _ = self.events_tx.send(e);
    }

    fn me(&self) -> DeviceId {
        self.identity.device_id()
    }

    fn next(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    fn config_path(&self) -> PathBuf {
        self.data_dir.join("config.bin")
    }

    fn vault_dir(&self, v: &VaultId) -> PathBuf {
        self.data_dir.join("vaults").join(v.to_display())
    }

    fn save_config(&self, cfg: &NodeConfig) -> Result<()> {
        store::write_sealed(&self.storage_key, "inlines-config-v1", &self.config_path(), cfg)
    }

    fn vault_fs(&self, cfg: &NodeConfig, v: &VaultConfig) -> VaultFs {
        VaultFs {
            dir: v.path.clone(),
            versions_dir: self.vault_dir(&v.id).join("versions"),
            max_file_size: cfg.max_file_size,
            keep_versions: cfg.versions_to_keep,
            settle_ms: self.opts.settle_ms,
        }
    }

    fn index_ctx(v: &VaultId) -> String {
        format!("inlines-index-v1:{}", v.to_display())
    }

    fn load_runtime(&self, v: &VaultId) -> Arc<Mutex<VaultRuntime>> {
        let path = self.vault_dir(v).join("index.bin");
        let (index, last_error) =
            match store::read_sealed::<LocalIndex>(&self.storage_key, &Self::index_ctx(v), &path) {
                Ok(Some(i)) => (i, None),
                Ok(None) => (LocalIndex::default(), None),
                Err(e) => (LocalIndex::default(), Some(format!("index could not be read, rebuilt: {e}"))),
            };
        Arc::new(Mutex::new(VaultRuntime { index, last_error, last_sync_ms: 0 }))
    }
}

fn runtime_of(inner: &Inner, st: &mut State, v: &VaultId) -> Arc<Mutex<VaultRuntime>> {
    st.vaults.entry(*v).or_insert_with(|| inner.load_runtime(v)).clone()
}

// ---------------------------------------------------------------------------
// Node
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Node {
    inner: Arc<Inner>,
}

impl Node {
    /// Open (or create) a node. `data_dir` must be private to the app.
    pub fn open(
        data_dir: PathBuf,
        secrets: Arc<dyn SecretStore>,
        sink: Arc<dyn EventSink>,
        default_name: &str,
        opts: NodeOptions,
    ) -> Result<Node> {
        std::fs::create_dir_all(&data_dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&data_dir, std::fs::Permissions::from_mode(0o700));
        }

        let seed = match secrets.get(KEY_IDENTITY)? {
            Some(s) => zeroize::Zeroizing::new(s),
            None => {
                let s = Identity::generate_seed()?;
                secrets.set(KEY_IDENTITY, &s)?;
                s
            }
        };
        let identity = Identity::from_seed(&seed)?;
        let raw_key = match secrets.get(KEY_STORAGE)? {
            Some(k) => zeroize::Zeroizing::new(k),
            None => {
                let k = StorageKey::generate_raw()?;
                secrets.set(KEY_STORAGE, &k)?;
                k
            }
        };
        let storage_key = StorageKey::from_raw(&raw_key)?;
        let config = match store::read_sealed::<NodeConfig>(
            &storage_key,
            "inlines-config-v1",
            &data_dir.join("config.bin"),
        )? {
            Some(c) => c,
            None => NodeConfig { device_name: sanitize_label(default_name), ..NodeConfig::default() },
        };

        let tls_cert = TlsCert::generate()?;
        let server_cfg = tls::server_config(&tls_cert)?;
        let client_cfg = tls::client_config(&tls_cert)?;
        let (events_tx, events_rx) = mpsc::unbounded_channel();

        let inner = Arc::new(Inner {
            data_dir,
            identity,
            storage_key,
            tls: tls_cert,
            server_cfg,
            client_cfg,
            opts,
            state: Mutex::new(State {
                config,
                vaults: HashMap::new(),
                sessions: HashMap::new(),
                invites: Vec::new(),
                joining: HashMap::new(),
                offers: Vec::new(),
                discovered: HashMap::new(),
                hints: Vec::new(),
                connecting: HashSet::new(),
                dialing: HashSet::new(),
                attempts: HashMap::new(),
                run: None,
            }),
            remote: std::sync::Mutex::new(HashMap::new()),
            sync_notify: Notify::new(),
            connect_notify: Notify::new(),
            next_id: AtomicU64::new(1),
            events_tx,
            events_rx: std::sync::Mutex::new(Some(events_rx)),
            sink,
            handshakes: Arc::new(Semaphore::new(MAX_PENDING_HANDSHAKES)),
        });
        Ok(Node { inner })
    }

    pub fn device_id(&self) -> DeviceId {
        self.inner.me()
    }

    /// Start networking and synchronization. Must be called inside a Tokio
    /// runtime. Returns the TCP port listened on, if any.
    pub async fn start(&self) -> Result<Option<u16>> {
        let inner = self.inner.clone();
        if let Some(rx) = inner.events_rx.lock().ok().and_then(|mut g| g.take()) {
            let sink = inner.sink.clone();
            tokio::spawn(async move {
                let mut rx = rx;
                while let Some(e) = rx.recv().await {
                    sink.on_event(e);
                }
            });
        }

        let mut st = inner.state.lock().await;
        if st.run.is_some() {
            return Ok(st.run.as_ref().and_then(|r| r.port));
        }
        let (shutdown, _) = watch::channel(false);
        let mut tasks = Vec::new();
        let mut port = None;

        if st.config.listen {
            let listener = match TcpListener::bind(("::", st.config.listen_port)).await {
                Ok(l) => l,
                Err(_) => match TcpListener::bind(("0.0.0.0", st.config.listen_port)).await {
                    Ok(l) => l,
                    Err(_) => TcpListener::bind(("0.0.0.0", 0)).await?,
                },
            };
            port = Some(listener.local_addr()?.port());
            tasks.push(tokio::spawn(listener_task(inner.clone(), listener, shutdown.subscribe())));
        }
        tasks.push(tokio::spawn(connector_task(inner.clone(), shutdown.subscribe())));
        tasks.push(tokio::spawn(sync_task(inner.clone(), shutdown.subscribe())));
        if st.config.discovery {
            tasks.push(tokio::spawn(discovery_task(
                inner.clone(),
                st.config.discovery_port,
                port,
                shutdown.subscribe(),
            )));
        }
        st.run = Some(RunState { shutdown, tasks, port });
        drop(st);
        inner.sync_notify.notify_one();
        inner.connect_notify.notify_one();
        inner.emit(Event::StateChanged);
        Ok(port)
    }

    pub async fn stop(&self) {
        let mut st = self.inner.state.lock().await;
        if let Some(run) = st.run.take() {
            let _ = run.shutdown.send(true);
            for t in run.tasks {
                t.abort();
            }
        }
        for s in st.sessions.values() {
            s.close.notify_one();
        }
        st.sessions.clear();
        st.connecting.clear();
        st.dialing.clear();
        drop(st);
        if let Ok(mut r) = self.inner.remote.lock() {
            r.clear();
        }
        self.inner.emit(Event::StateChanged);
    }

    pub async fn is_running(&self) -> bool {
        self.inner.state.lock().await.run.is_some()
    }

    pub async fn listening_port(&self) -> Option<u16> {
        self.inner.state.lock().await.run.as_ref().and_then(|r| r.port)
    }

    pub async fn device_name(&self) -> String {
        self.inner.state.lock().await.config.device_name.clone()
    }

    pub async fn set_device_name(&self, name: &str) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        st.config.device_name = sanitize_label(name);
        self.inner.save_config(&st.config)
    }

    pub async fn settings(&self) -> Settings {
        let st = self.inner.state.lock().await;
        let c = &st.config;
        Settings {
            listen: c.listen,
            listen_port: c.listen_port,
            discovery: c.discovery,
            versions_to_keep: c.versions_to_keep,
            propagate_deletes: c.propagate_deletes,
        }
    }

    /// Change settings. Network settings apply at the next `start`.
    pub async fn set_settings(&self, s: Settings) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        st.config.listen = s.listen;
        st.config.listen_port = s.listen_port;
        st.config.discovery = s.discovery;
        st.config.versions_to_keep = s.versions_to_keep.clamp(1, 1000);
        st.config.propagate_deletes = s.propagate_deletes;
        self.inner.save_config(&st.config)
    }

    // -- pairing -------------------------------------------------------------

    /// Create a one-time invitation (show it as a QR code).
    pub async fn create_invite(&self, extra_addresses: Vec<String>) -> Result<String> {
        let secret: [u8; 32] = crate::crypto::random_bytes()?;
        let mut st = self.inner.state.lock().await;
        let now = Instant::now();
        st.invites.retain(|i| i.expires > now);
        if st.invites.len() >= 16 {
            st.invites.remove(0);
        }
        st.invites.push(PendingInvite { secret, expires: now + INVITE_TTL });
        let port = st.run.as_ref().and_then(|r| r.port).unwrap_or(st.config.listen_port);
        let mut addresses: Vec<String> =
            extra_addresses.into_iter().filter(|a| invite::validate_address(a).is_ok()).collect();
        for ip in local_ips() {
            let a = SocketAddr::new(ip, port).to_string();
            if !addresses.contains(&a) {
                addresses.push(a);
            }
        }
        let inv =
            Invite { device_id: self.inner.me(), secret, name: st.config.device_name.clone(), addresses };
        Ok(inv.to_uri())
    }

    /// Join another device using its invitation.
    pub async fn accept_invite(&self, uri: &str) -> Result<DeviceId> {
        let inv = Invite::parse(uri)?;
        if inv.device_id == self.inner.me() {
            return Err(Error::Invalid("this is this device's own invitation".into()));
        }
        let key = discovery::discovery_key(&inv.secret)?;
        let mut st = self.inner.state.lock().await;
        match st.config.device_mut(&inv.device_id) {
            Some(d) => {
                d.discovery_key = Some(key);
                for a in &inv.addresses {
                    if !d.addresses.contains(a) {
                        d.addresses.push(a.clone());
                    }
                }
            }
            None => st.config.devices.push(DeviceConfig {
                id: inv.device_id,
                name: inv.name.clone(),
                addresses: inv.addresses.clone(),
                discovery_key: Some(key),
                paused: false,
                added_ms: vault::now_ms(),
            }),
        }
        st.joining.insert(inv.device_id, inv.secret);
        self.inner.save_config(&st.config)?;
        drop(st);
        self.inner.connect_notify.notify_one();
        self.inner.emit(Event::StateChanged);
        Ok(inv.device_id)
    }

    // -- devices -------------------------------------------------------------

    pub async fn devices(&self) -> Vec<DeviceInfo> {
        let st = self.inner.state.lock().await;
        st.config
            .devices
            .iter()
            .map(|d| {
                let s = st.sessions.get(&d.id);
                DeviceInfo {
                    id: d.id,
                    name: d.name.clone(),
                    connected: s.is_some(),
                    paused: d.paused,
                    addresses: d.addresses.clone(),
                    current_address: s.map(|s| s.addr.to_string()),
                    last_error: if s.is_some() {
                        None
                    } else {
                        st.attempts.get(&d.id).filter(|m| !m.is_empty()).map(|m| {
                            m.iter()
                                .take(3)
                                .map(|(a, (_, why))| format!("{a}: {why}"))
                                .collect::<Vec<_>>()
                                .join("; ")
                        })
                    },
                }
            })
            .collect()
    }

    pub async fn remove_device(&self, id: &DeviceId) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        st.config.devices.retain(|d| d.id != *id);
        for v in &mut st.config.vaults {
            v.devices.retain(|d| d != id);
        }
        st.joining.remove(id);
        st.attempts.remove(id);
        st.offers.retain(|o| o.device != *id);
        if let Some(s) = st.sessions.remove(id) {
            s.close.notify_one();
        }
        self.inner.save_config(&st.config)?;
        drop(st);
        if let Ok(mut r) = self.inner.remote.lock() {
            r.retain(|(_, d), _| d != id);
        }
        self.inner.emit(Event::StateChanged);
        Ok(())
    }

    pub async fn set_device_paused(&self, id: &DeviceId, paused: bool) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        let d = st.config.device_mut(id).ok_or_else(|| Error::NotFound("device".into()))?;
        d.paused = paused;
        if paused {
            if let Some(s) = st.sessions.remove(id) {
                s.close.notify_one();
            }
        }
        self.inner.save_config(&st.config)?;
        drop(st);
        self.inner.connect_notify.notify_one();
        self.inner.emit(Event::StateChanged);
        Ok(())
    }

    pub async fn set_device_addresses(&self, id: &DeviceId, addresses: Vec<String>) -> Result<()> {
        for a in &addresses {
            invite::validate_address(a)?;
        }
        let mut st = self.inner.state.lock().await;
        let d = st.config.device_mut(id).ok_or_else(|| Error::NotFound("device".into()))?;
        d.addresses = addresses.into_iter().take(8).collect();
        st.attempts.remove(id);
        self.inner.save_config(&st.config)?;
        drop(st);
        self.inner.connect_notify.notify_one();
        Ok(())
    }

    /// The addresses ("ip:port") this device can be reached at, as put in invitations.
    pub async fn local_addresses(&self) -> Vec<String> {
        let st = self.inner.state.lock().await;
        let port = st.run.as_ref().and_then(|r| r.port).unwrap_or(st.config.listen_port);
        local_ips().into_iter().map(|ip| SocketAddr::new(ip, port).to_string()).collect()
    }

    /// Try an address (from Bonjour/NSD, typed by the user...). Whoever
    /// answers must still be a trusted device.
    pub async fn hint_address(&self, address: &str) -> Result<()> {
        invite::validate_address(address)?;
        let mut st = self.inner.state.lock().await;
        if st.hints.len() < 32 && !st.hints.iter().any(|h| h == address) {
            st.hints.push(address.to_string());
        }
        drop(st);
        self.inner.connect_notify.notify_one();
        Ok(())
    }

    // -- vaults --------------------------------------------------------------

    fn check_vault_path(&self, st: &State, path: &Path) -> Result<PathBuf> {
        let canon =
            std::fs::canonicalize(path).map_err(|_| Error::NotFound(format!("folder {}", path.display())))?;
        if !canon.is_dir() {
            return Err(Error::Invalid("not a folder".into()));
        }
        if let Ok(data) = std::fs::canonicalize(&self.inner.data_dir) {
            if canon.starts_with(&data) || data.starts_with(&canon) {
                return Err(Error::Invalid("vault folder overlaps the app's private data".into()));
            }
        }
        for v in &st.config.vaults {
            if let Ok(other) = std::fs::canonicalize(&v.path) {
                if other == canon {
                    return Err(Error::Invalid("folder is already used by another vault".into()));
                }
            }
        }
        Ok(canon)
    }

    pub async fn add_vault(&self, label: &str, path: &Path) -> Result<VaultId> {
        let mut st = self.inner.state.lock().await;
        let canon = self.check_vault_path(&st, path)?;
        let id = VaultId::random()?;
        st.config.vaults.push(VaultConfig {
            id,
            label: sanitize_label(label),
            path: canon,
            devices: Vec::new(),
            paused: false,
        });
        self.inner.save_config(&st.config)?;
        drop(st);
        self.inner.sync_notify.notify_one();
        self.inner.emit(Event::StateChanged);
        Ok(id)
    }

    /// Point a vault at another folder, after the app moved its files there (for example into a
    /// folder that a file provider shows). The synchronization state is kept.
    pub async fn relocate_vault(&self, v: &VaultId, path: &Path) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        let current = st.config.vault(v).ok_or_else(|| Error::NotFound("vault".into()))?.path.clone();
        let canon =
            std::fs::canonicalize(path).map_err(|_| Error::NotFound(format!("folder {}", path.display())))?;
        if std::fs::canonicalize(&current).ok().as_ref() == Some(&canon) {
            return Ok(());
        }
        let canon = self.check_vault_path(&st, &canon)?;
        st.config.vault_mut(v).ok_or_else(|| Error::NotFound("vault".into()))?.path = canon;
        self.inner.save_config(&st.config)?;
        drop(st);
        self.inner.sync_notify.notify_one();
        self.inner.emit(Event::StateChanged);
        Ok(())
    }

    /// Stop synchronizing a vault. Files on disk are left untouched.
    pub async fn remove_vault(&self, v: &VaultId) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        let peers: Vec<DeviceId> = st.config.vault(v).map(|c| c.devices.clone()).unwrap_or_default();
        st.config.vaults.retain(|x| x.id != *v);
        st.vaults.remove(v);
        self.inner.save_config(&st.config)?;
        drop(st);
        let _ = std::fs::remove_dir_all(self.inner.vault_dir(v));
        if let Ok(mut r) = self.inner.remote.lock() {
            r.retain(|(vid, _), _| vid != v);
        }
        for p in peers {
            refresh_peer(&self.inner, &p).await;
        }
        self.inner.emit(Event::StateChanged);
        Ok(())
    }

    pub async fn set_vault_paused(&self, v: &VaultId, paused: bool) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        st.config.vault_mut(v).ok_or_else(|| Error::NotFound("vault".into()))?.paused = paused;
        self.inner.save_config(&st.config)?;
        drop(st);
        self.inner.sync_notify.notify_one();
        Ok(())
    }

    pub async fn share_vault(&self, v: &VaultId, d: &DeviceId) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        if st.config.device(d).is_none() {
            return Err(Error::NotFound("device".into()));
        }
        let vc = st.config.vault_mut(v).ok_or_else(|| Error::NotFound("vault".into()))?;
        if !vc.devices.contains(d) {
            vc.devices.push(*d);
        }
        self.inner.save_config(&st.config)?;
        drop(st);
        refresh_peer(&self.inner, d).await;
        Ok(())
    }

    pub async fn unshare_vault(&self, v: &VaultId, d: &DeviceId) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        let vc = st.config.vault_mut(v).ok_or_else(|| Error::NotFound("vault".into()))?;
        vc.devices.retain(|x| x != d);
        self.inner.save_config(&st.config)?;
        drop(st);
        refresh_peer(&self.inner, d).await;
        Ok(())
    }

    pub async fn pending_offers(&self) -> Vec<OfferInfo> {
        self.inner.state.lock().await.offers.clone()
    }

    pub async fn dismiss_offer(&self, d: &DeviceId, v: &VaultId) {
        let mut st = self.inner.state.lock().await;
        st.offers.retain(|o| !(o.device == *d && o.vault == *v));
    }

    /// Accept a vault another device offered, storing it in `path`.
    pub async fn accept_offer(&self, d: &DeviceId, v: &VaultId, path: &Path) -> Result<()> {
        let mut st = self.inner.state.lock().await;
        if let Some(existing) = st.config.vault_mut(v) {
            if !existing.devices.contains(d) {
                existing.devices.push(*d);
            }
        } else {
            let offer = st
                .offers
                .iter()
                .find(|o| o.device == *d && o.vault == *v)
                .cloned()
                .ok_or_else(|| Error::NotFound("offer".into()))?;
            let canon = self.check_vault_path(&st, path)?;
            st.config.vaults.push(VaultConfig {
                id: *v,
                label: offer.label,
                path: canon,
                devices: vec![*d],
                paused: false,
            });
        }
        st.offers.retain(|o| !(o.device == *d && o.vault == *v));
        self.inner.save_config(&st.config)?;
        drop(st);
        refresh_peer(&self.inner, d).await;
        self.inner.emit(Event::StateChanged);
        Ok(())
    }

    pub async fn vaults(&self) -> Vec<VaultInfo> {
        let mut st = self.inner.state.lock().await;
        let cfgs = st.config.vaults.clone();
        let mut out = Vec::new();
        for c in cfgs {
            let rt = runtime_of(&self.inner, &mut st, &c.id);
            let (count, err, last) = match rt.try_lock() {
                Ok(r) => (
                    r.index.records.values().filter(|e| !e.rec.deleted).count() as u32,
                    r.last_error.clone(),
                    r.last_sync_ms,
                ),
                Err(_) => (0, None, 0), // busy synchronizing
            };
            out.push(VaultInfo {
                id: c.id,
                label: c.label,
                path: c.path,
                devices: c.devices,
                paused: c.paused,
                file_count: count,
                last_error: err,
                last_sync_ms: last,
            });
        }
        out
    }

    pub async fn files(&self, v: &VaultId) -> Result<Vec<FileInfo>> {
        let (rt, peers) = {
            let mut st = self.inner.state.lock().await;
            if st.config.vault(v).is_none() {
                return Err(Error::NotFound("vault".into()));
            }
            let peers: Vec<DeviceId> =
                st.sessions.iter().filter(|(_, s)| s.is_mutual(v)).map(|(d, _)| *d).collect();
            (runtime_of(&self.inner, &mut st, v), peers)
        };
        let records = rt.lock().await.index.all();
        let remote = self.inner.remote.lock().map_err(|_| Error::Invalid("lock".into()))?;
        let me = self.inner.me().short();
        Ok(records
            .into_iter()
            .map(|r| {
                let in_sync = peers
                    .iter()
                    .filter(|p| {
                        remote
                            .get(&(*v, **p))
                            .and_then(|m| m.get(&r.name))
                            .map(|x| x.version == r.version)
                            .unwrap_or(false)
                    })
                    .count() as u32;
                FileInfo {
                    sha256_prefix: data_encoding::HEXLOWER.encode(r.sha256.get(..4).unwrap_or_default()),
                    name: r.name,
                    size: r.size,
                    modified_ms: r.modified_ms,
                    modified_here: r.modified_by == me,
                    deleted: r.deleted,
                    peers_in_sync: in_sync,
                    peers_connected: peers.len() as u32,
                }
            })
            .collect())
    }

    pub async fn versions(&self, v: &VaultId, name: &str) -> Result<Vec<VersionInfo>> {
        let st = self.inner.state.lock().await;
        let vc = st.config.vault(v).ok_or_else(|| Error::NotFound("vault".into()))?;
        crate::names::validate(name)?;
        self.inner.vault_fs(&st.config, vc).list_versions(name)
    }

    pub async fn restore_version(&self, v: &VaultId, version_file: &str) -> Result<()> {
        let fs = {
            let st = self.inner.state.lock().await;
            let vc = st.config.vault(v).ok_or_else(|| Error::NotFound("vault".into()))?;
            self.inner.vault_fs(&st.config, vc)
        };
        let f = version_file.to_string();
        tokio::task::spawn_blocking(move || fs.restore_version(&f))
            .await
            .map_err(|_| Error::Invalid("worker failed".into()))??;
        self.inner.sync_notify.notify_one();
        Ok(())
    }

    /// Ask for an immediate scan and sync (e.g. after a file-system event).
    pub fn rescan(&self) {
        self.inner.sync_notify.notify_one();
        self.inner.connect_notify.notify_one();
    }

    /// Run one synchronization pass over all vaults now (used by tests and
    /// by mobile background tasks).
    pub async fn sync_now(&self) {
        sync_all(&self.inner).await;
    }
}

// ---------------------------------------------------------------------------
// Networking tasks
// ---------------------------------------------------------------------------

/// The addresses other devices can try to reach this one: first the address of the default route,
/// then every other LAN, VPN (WireGuard, Tailscale, NetBird...) and global address. Loopback and
/// IPv6 link-local addresses (unusable without an interface name) are left out.
fn local_ips() -> Vec<IpAddr> {
    let mut out: Vec<IpAddr> = Vec::new();
    for (bind, probe) in [("0.0.0.0:0", "192.0.2.1:9"), ("[::]:0", "[2001:db8::1]:9")] {
        if let Ok(s) = std::net::UdpSocket::bind(bind) {
            if s.connect(probe).is_ok() {
                if let Ok(a) = s.local_addr() {
                    out.push(a.ip());
                }
            }
        }
    }
    let mut others: Vec<IpAddr> =
        if_addrs::get_if_addrs().map(|v| v.into_iter().map(|i| i.ip()).collect()).unwrap_or_default();
    // IPv4 before IPv6, private LAN ranges first.
    others.sort_by_key(|ip| match ip {
        IpAddr::V4(v4) if v4.is_private() => 0,
        IpAddr::V4(_) => 1,
        IpAddr::V6(_) => 2,
    });
    out.extend(others);
    let mut seen = HashSet::new();
    out.retain(|ip| {
        let usable = !ip.is_unspecified()
            && !ip.is_loopback()
            && !matches!(ip, IpAddr::V6(v6) if (v6.segments()[0] & 0xffc0) == 0xfe80)
            && !matches!(ip, IpAddr::V4(v4) if v4.is_link_local());
        usable && seen.insert(*ip)
    });
    out.truncate(8);
    out
}

/// A plain-language reason for a failed TCP connection.
fn io_reason(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::ConnectionRefused => {
            "refused: InLines is not running there, or a firewall rejects port connections".into()
        }
        K::TimedOut => "no answer: another network, or a firewall drops the connection".into(),
        K::HostUnreachable | K::NetworkUnreachable => "unreachable from this network".into(),
        K::AddrNotAvailable => "address not usable from this device".into(),
        K::PermissionDenied => "blocked on this device: a VPN that blocks the local network (for example \
                                Mullvad with Local network sharing off, or Android's Block connections \
                                without VPN), or network access is turned off for InLines"
            .into(),
        _ => e.to_string(),
    }
}

/// A plain-language reason for any failed connection attempt.
fn connect_reason(e: &Error) -> String {
    match e {
        Error::Io(io) if io.kind() == std::io::ErrorKind::UnexpectedEof => {
            "the other device closed the connection: the invitation may have expired (15 minutes) or \
             been used already, or this device was removed there"
                .into()
        }
        Error::Io(io) => io_reason(io),
        Error::Timeout => "no answer in time".into(),
        Error::Unreachable(why) => why.clone(),
        other => other.to_string(),
    }
}

async fn listener_task(inner: Arc<Inner>, listener: TcpListener, mut shutdown: watch::Receiver<bool>) {
    loop {
        tokio::select! {
            r = listener.accept() => {
                let Ok((tcp, addr)) = r else { continue };
                let Ok(permit) = inner.handshakes.clone().try_acquire_owned() else {
                    continue; // too many handshakes in progress: drop
                };
                let inner = inner.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_incoming(inner, tcp, addr, permit).await {
                        tracing::debug!("incoming {addr}: {e}");
                    }
                });
            }
            _ = shutdown.changed() => break,
        }
    }
}

fn exporter_of(
    conn: &rustls::CommonState,
    export: impl FnOnce() -> std::result::Result<[u8; 64], rustls::Error>,
) -> Result<([u8; 64], [u8; 32])> {
    let certs = conn.peer_certificates().ok_or(Error::Auth("no peer certificate"))?;
    let [cert] = certs else { return Err(Error::Auth("expected exactly one certificate")) };
    let exporter = export()?;
    Ok((exporter, crate::crypto::sha256(cert.as_ref())))
}

async fn handle_incoming(
    inner: Arc<Inner>,
    tcp: TcpStream,
    addr: SocketAddr,
    permit: tokio::sync::OwnedSemaphorePermit,
) -> Result<()> {
    let to = inner.opts.io_timeout;
    tcp.set_nodelay(true)?;
    let tls = timeout(to, TlsAcceptor::from(inner.server_cfg.clone()).accept(tcp)).await??;
    let (exporter, peer_fp) = {
        let (_, conn) = tls.get_ref();
        exporter_of(conn, || conn.export_keying_material([0u8; 64], tls::EXPORTER_LABEL, None))?
    };
    let mut stream: TlsStream<TcpStream> = TlsStream::from(tls);
    let Message::Hello(h) = timeout(to, read_message(&mut stream)).await?? else {
        return Err(Error::Protocol("expected hello"));
    };
    let peer = auth::verify_hello(&h, &exporter, Role::Initiator, &peer_fp)?;
    if peer.device_id == inner.me() {
        return Err(Error::Auth("connection to self"));
    }

    // Authorize before revealing anything about this device.
    let (paired, name) = {
        let mut st = inner.state.lock().await;
        let paired = match st.config.device(&peer.device_id) {
            Some(d) if d.paused => return Err(Error::Auth("device paused")),
            Some(_) => false,
            None => {
                let proof = peer.pairing_proof.ok_or(Error::Auth("unknown device"))?;
                let now = Instant::now();
                st.invites.retain(|i| i.expires > now);
                let pos = st
                    .invites
                    .iter()
                    .position(|i| auth::check_pairing_proof(&i.secret, &exporter, &peer.device_id, &proof))
                    .ok_or(Error::Auth("invalid or expired invitation"))?;
                let inv = st.invites.remove(pos);
                st.config.devices.push(DeviceConfig {
                    id: peer.device_id,
                    name: peer.name.clone(),
                    addresses: Vec::new(),
                    discovery_key: Some(discovery::discovery_key(&inv.secret)?),
                    paused: false,
                    added_ms: vault::now_ms(),
                });
                inner.save_config(&st.config)?;
                true
            }
        };
        (paired, st.config.device_name.clone())
    };

    let hello =
        auth::build_hello(&inner.identity, &name, inner.tls.fingerprint(), &exporter, Role::Responder, None)?;
    timeout(to, write_message(&mut stream, &Message::Hello(Box::new(hello)))).await??;
    drop(permit);
    if paired {
        inner.emit(Event::DevicePaired { device: peer.device_id, name: peer.name.clone() });
    }
    let initiator = peer.device_id;
    run_session(inner, stream, peer, initiator, addr).await
}

/// Delay before trying a device's next address while the previous one has not answered yet
/// (RFC 8305, "Happy Eyeballs").
const NEXT_ADDRESS_DELAY: Duration = Duration::from_millis(250);

/// Opens a TCP connection to the first of `addresses` that answers. The addresses are tried in
/// order, each `NEXT_ADDRESS_DELAY` after the one before; once one connects the others are
/// dropped, before any TLS, so the other device only ever sees one session from this attempt.
/// On failure, the reason for each address.
async fn open_tcp(
    addresses: &[String],
    to: Duration,
) -> std::result::Result<(TcpStream, SocketAddr, String), Vec<(String, Error)>> {
    let mut set = tokio::task::JoinSet::new();
    for (i, address) in addresses.iter().enumerate() {
        let address = address.clone();
        let delay = NEXT_ADDRESS_DELAY * u32::try_from(i).unwrap_or(u32::MAX);
        set.spawn(async move {
            tokio::time::sleep(delay).await;
            let r = tcp_to(&address, to).await;
            (address, r)
        });
    }
    let mut failures = Vec::new();
    while let Some(joined) = set.join_next().await {
        let Ok((address, r)) = joined else { continue };
        match r {
            Ok((tcp, sa)) => return Ok((tcp, sa, address)),
            Err(e) => failures.push((address, e)),
        }
    }
    Err(failures)
}

async fn tcp_to(address: &str, to: Duration) -> Result<(TcpStream, SocketAddr)> {
    let addrs: Vec<SocketAddr> = timeout(to, tokio::net::lookup_host(address)).await??.take(4).collect();
    let mut last = None;
    for sa in addrs {
        match timeout(Duration::from_secs(5), TcpStream::connect(sa)).await {
            Ok(Ok(s)) => return Ok((s, sa)),
            Ok(Err(e)) => last = Some(io_reason(&e)),
            Err(_) => last = Some("no answer: another network, or a firewall drops the connection".into()),
        }
    }
    Err(Error::Unreachable(last.unwrap_or_else(|| "address not found".into())))
}

/// Connects to a device (or, for a hint, to whoever answers) at the first of `addresses` that
/// answers, and runs the session. On failure, the reason for each address that was tried.
async fn connect_to(
    inner: Arc<Inner>,
    addresses: Vec<String>,
    expected: Option<DeviceId>,
) -> std::result::Result<(), Vec<(String, Error)>> {
    let (tcp, addr, address) = open_tcp(&addresses, inner.opts.io_timeout).await?;
    session_over(inner, tcp, addr, expected).await.map_err(|e| vec![(address, e)])
}

async fn session_over(
    inner: Arc<Inner>,
    tcp: TcpStream,
    addr: SocketAddr,
    expected: Option<DeviceId>,
) -> Result<()> {
    let to = inner.opts.io_timeout;
    tcp.set_nodelay(true)?;
    let tls =
        timeout(to, TlsConnector::from(inner.client_cfg.clone()).connect(tls::server_name(), tcp)).await??;
    let (exporter, peer_fp) = {
        let (_, conn) = tls.get_ref();
        exporter_of(conn, || conn.export_keying_material([0u8; 64], tls::EXPORTER_LABEL, None))?
    };
    let mut stream: TlsStream<TcpStream> = TlsStream::from(tls);
    let me = inner.me();
    let (proof, name) = {
        let st = inner.state.lock().await;
        let proof = expected.and_then(|e| st.joining.get(&e)).map(|s| auth::pairing_proof(s, &exporter, &me));
        (proof, st.config.device_name.clone())
    };
    let hello = auth::build_hello(
        &inner.identity,
        &name,
        inner.tls.fingerprint(),
        &exporter,
        Role::Initiator,
        proof,
    )?;
    timeout(to, write_message(&mut stream, &Message::Hello(Box::new(hello)))).await??;
    let Message::Hello(h) = timeout(to, read_message(&mut stream)).await?? else {
        return Err(Error::Protocol("expected hello"));
    };
    let peer = auth::verify_hello(&h, &exporter, Role::Responder, &peer_fp)?;
    if let Some(e) = expected {
        if peer.device_id != e {
            return Err(Error::Auth("a different device answered"));
        }
    }
    let was_joining = {
        let st = inner.state.lock().await;
        match st.config.device(&peer.device_id) {
            Some(d) if !d.paused => st.joining.contains_key(&peer.device_id),
            _ => return Err(Error::Auth("device is not trusted")),
        }
    };
    if was_joining {
        inner.emit(Event::DevicePaired { device: peer.device_id, name: peer.name.clone() });
    }
    run_session(inner, stream, peer, me, addr).await
}

async fn connector_task(inner: Arc<Inner>, mut shutdown: watch::Receiver<bool>) {
    loop {
        // One attempt per device with all its addresses (the one just found on the network
        // first): two attempts at once could each open a session, and the two devices could
        // then keep different ones and close each other's, again and again.
        let targets: Vec<(Vec<String>, Option<DeviceId>)> = {
            let mut st = inner.state.lock().await;
            let mut t = Vec::new();
            for d in &st.config.devices {
                if d.paused || st.sessions.contains_key(&d.id) || st.dialing.contains(&d.id) {
                    continue;
                }
                let mut addrs: Vec<String> = Vec::new();
                for a in st
                    .discovered
                    .get(&d.id)
                    .map(|a| a.to_string())
                    .into_iter()
                    .chain(d.addresses.iter().cloned())
                {
                    if !addrs.contains(&a) {
                        addrs.push(a);
                    }
                }
                if !addrs.is_empty() {
                    t.push((addrs, Some(d.id)));
                }
            }
            for (_, id) in &t {
                if let Some(id) = id {
                    st.dialing.insert(*id);
                }
            }
            let hints: Vec<String> = std::mem::take(&mut st.hints);
            for h in hints {
                if st.connecting.insert(h.clone()) {
                    t.push((vec![h], None));
                }
            }
            t
        };
        for (addrs, expected) in targets {
            let inner = inner.clone();
            tokio::spawn(async move {
                let result = connect_to(inner.clone(), addrs.clone(), expected).await;
                let mut st = inner.state.lock().await;
                match expected {
                    Some(id) => {
                        st.dialing.remove(&id);
                    }
                    None => {
                        for a in &addrs {
                            st.connecting.remove(a);
                        }
                    }
                }
                if let (Err(failures), Some(id)) = (&result, expected) {
                    if !st.sessions.contains_key(&id) && st.config.device(&id).is_some() {
                        let attempts = st.attempts.entry(id).or_default();
                        for (addr, e) in failures {
                            tracing::debug!("connect {addr}: {e}");
                            attempts.insert(addr.clone(), (vault::now_ms(), connect_reason(e)));
                        }
                        drop(st);
                        inner.emit(Event::StateChanged);
                    }
                }
            });
        }
        tokio::select! {
            _ = inner.connect_notify.notified() => {}
            _ = tokio::time::sleep(inner.opts.connect_interval) => {}
            _ = shutdown.changed() => break,
        }
    }
}

async fn discovery_task(
    inner: Arc<Inner>,
    disc_port: u16,
    tcp_port: Option<u16>,
    mut shutdown: watch::Receiver<bool>,
) {
    let sock = match UdpSocket::bind(("0.0.0.0", disc_port)).await {
        Ok(s) => s,
        Err(e) => {
            tracing::info!("LAN discovery disabled: {e}");
            return;
        }
    };
    if sock.set_broadcast(true).is_err() {
        return;
    }
    let me = inner.me();
    let mut tick = tokio::time::interval(ANNOUNCE_INTERVAL);
    let mut buf = [0u8; 512];
    loop {
        tokio::select! {
            _ = tick.tick() => {
                let Some(port) = tcp_port else { continue };
                let keys: Vec<[u8; 32]> = {
                    let st = inner.state.lock().await;
                    st.config.devices.iter().filter(|d| !d.paused).filter_map(|d| d.discovery_key).collect()
                };
                if keys.is_empty() { continue }
                let pkt = discovery::build_packet(&me, port, &keys, discovery::current_epoch());
                let _ = sock.send_to(&pkt, ("255.255.255.255", disc_port)).await;
            }
            r = sock.recv_from(&mut buf) => {
                let Ok((n, src)) = r else { continue };
                let Some((port, tags)) = buf.get(..n).and_then(discovery::parse_packet) else { continue };
                let mut st = inner.state.lock().await;
                let peers: Vec<(DeviceId, [u8; 32])> = st.config.devices.iter()
                    .filter_map(|d| d.discovery_key.map(|k| (d.id, k))).collect();
                let hits = discovery::match_tags(&tags, &peers, discovery::current_epoch());
                let mut new = false;
                for id in hits {
                    let a = SocketAddr::new(src.ip(), port);
                    if st.discovered.insert(id, a) != Some(a) { new = true; }
                }
                drop(st);
                if new { inner.connect_notify.notify_one(); }
            }
            _ = shutdown.changed() => break,
        }
    }
}

// ---------------------------------------------------------------------------
// Sessions
// ---------------------------------------------------------------------------

async fn run_session(
    inner: Arc<Inner>,
    stream: TlsStream<TcpStream>,
    peer: PeerIdentity,
    initiator: DeviceId,
    addr: SocketAddr,
) -> Result<()> {
    let (mut rd, mut wr) = tokio::io::split(stream);
    let (tx, mut rx) = mpsc::channel::<Message>(64);
    let conn_id = inner.next();
    let handle = SessionHandle {
        conn_id,
        initiator,
        addr,
        tx,
        transfers: Arc::new(std::sync::Mutex::new(HashMap::new())),
        vaults: Arc::new(std::sync::Mutex::new(SessionVaults::default())),
        serve_slots: Arc::new(Semaphore::new(2)),
        close: Arc::new(Notify::new()),
    };
    let pid = peer.device_id;
    let replaced = {
        let mut st = inner.state.lock().await;
        if st.run.is_none() {
            return Err(Error::NotRunning);
        }
        let mut replaced = false;
        if let Some(existing) = st.sessions.get(&pid) {
            // Simultaneous connections: both sides keep the one opened by
            // the device with the smaller ID.
            let keep_new = existing.initiator == initiator || initiator < existing.initiator;
            if !keep_new {
                return Ok(());
            }
            existing.close.notify_one();
            replaced = true;
        }
        st.sessions.insert(pid, handle.clone());
        st.joining.remove(&pid);
        st.attempts.remove(&pid);
        if let Some(d) = st.config.device_mut(&pid) {
            if d.name != peer.name {
                d.name = peer.name.clone();
                let cfg = st.config.clone();
                let _ = inner.save_config(&cfg);
            }
        }
        replaced
    };
    if !replaced {
        inner.emit(Event::DeviceConnected { device: pid, name: peer.name.clone() });
    }

    let writer = tokio::spawn(async move {
        let mut ping = tokio::time::interval(PING_INTERVAL);
        ping.tick().await;
        loop {
            tokio::select! {
                m = rx.recv() => match m {
                    Some(m) => if write_message(&mut wr, &m).await.is_err() { break },
                    None => break,
                },
                _ = ping.tick() => if write_message(&mut wr, &Message::Ping).await.is_err() { break },
            }
        }
        let _ = wr.shutdown().await;
    });

    send_vault_list(&inner, &pid, &handle).await;

    let result = loop {
        tokio::select! {
            _ = handle.close.notified() => break Ok(()),
            m = timeout(IDLE_TIMEOUT, read_message(&mut rd)) => match m {
                Err(_) => break Err(Error::Timeout),
                Ok(Err(e)) => break Err(e),
                Ok(Ok(msg)) => {
                    if let Err(e) = handle_message(&inner, &pid, &handle, msg).await {
                        break Err(e);
                    }
                }
            }
        }
    };
    writer.abort();
    if let Ok(mut t) = handle.transfers.lock() {
        t.clear();
    }
    let current = {
        let mut st = inner.state.lock().await;
        if st.sessions.get(&pid).map(|s| s.conn_id) == Some(conn_id) {
            st.sessions.remove(&pid);
            true
        } else {
            false
        }
    };
    if current {
        if let Ok(mut r) = inner.remote.lock() {
            r.retain(|(_, d), _| *d != pid);
        }
        inner.emit(Event::DeviceDisconnected { device: pid });
        inner.connect_notify.notify_one();
    }
    result
}

async fn send_vault_list(inner: &Arc<Inner>, peer: &DeviceId, handle: &SessionHandle) {
    let list: Vec<VaultAnnounce> = {
        let st = inner.state.lock().await;
        st.config
            .vaults_for(peer)
            .into_iter()
            .map(|v| VaultAnnounce { id: v.id, label: v.label.clone() })
            .collect()
    };
    let _ = handle.tx.send(Message::Vaults(list)).await;
}

/// Recompute which vaults are mutually shared with a connected peer and
/// send full indexes for vaults that just became mutual.
async fn update_mutual(inner: &Arc<Inner>, peer: &DeviceId, handle: &SessionHandle) {
    let (newly, removed) = {
        let st = inner.state.lock().await;
        let mine: HashSet<VaultId> = st.config.vaults_for(peer).iter().map(|v| v.id).collect();
        let Ok(mut sv) = handle.vaults.lock() else { return };
        let mutual: HashSet<VaultId> = sv.announced.intersection(&mine).copied().collect();
        let newly: Vec<VaultId> = mutual.difference(&sv.mutual).copied().collect();
        let removed: Vec<VaultId> = sv.mutual.difference(&mutual).copied().collect();
        sv.mutual = mutual;
        (newly, removed)
    };
    if let Ok(mut r) = inner.remote.lock() {
        for v in &removed {
            r.remove(&(*v, *peer));
        }
    }
    for v in newly {
        let inner = inner.clone();
        let handle = handle.clone();
        tokio::spawn(async move { send_full_index(&inner, &handle, v).await });
    }
}

/// After a local configuration change: tell a connected peer.
async fn refresh_peer(inner: &Arc<Inner>, peer: &DeviceId) {
    let handle = inner.state.lock().await.sessions.get(peer).cloned();
    if let Some(h) = handle {
        update_mutual(inner, peer, &h).await;
        send_vault_list(inner, peer, &h).await;
    }
    inner.sync_notify.notify_one();
    inner.emit(Event::StateChanged);
}

async fn send_full_index(inner: &Arc<Inner>, handle: &SessionHandle, v: VaultId) {
    let rt = {
        let mut st = inner.state.lock().await;
        if st.config.vault(&v).is_none() {
            return;
        }
        runtime_of(inner, &mut st, &v)
    };
    // Hold the vault lock while sending so no incremental update can
    // overtake this full index.
    let rt = rt.lock().await;
    let records = rt.index.all();
    if records.is_empty() {
        let _ = handle.tx.send(Message::Index { vault: v, full: true, records: vec![] }).await;
        return;
    }
    for (i, chunk) in records.chunks(MAX_RECORDS_PER_MESSAGE).enumerate() {
        let m = Message::Index { vault: v, full: i == 0, records: chunk.to_vec() };
        if handle.tx.send(m).await.is_err() {
            return;
        }
    }
}

async fn broadcast(inner: &Arc<Inner>, v: VaultId, records: &[FileRecord]) {
    let sessions: Vec<SessionHandle> = {
        let st = inner.state.lock().await;
        st.sessions.values().filter(|s| s.is_mutual(&v)).cloned().collect()
    };
    for s in sessions {
        for chunk in records.chunks(MAX_RECORDS_PER_MESSAGE) {
            let _ = s.tx.send(Message::Index { vault: v, full: false, records: chunk.to_vec() }).await;
        }
    }
}

async fn handle_message(
    inner: &Arc<Inner>,
    peer: &DeviceId,
    handle: &SessionHandle,
    msg: Message,
) -> Result<()> {
    match msg {
        Message::Hello(_) => return Err(Error::Protocol("unexpected hello")),
        Message::Ping => {
            let _ = handle.tx.send(Message::Pong).await;
        }
        Message::Pong => {}
        Message::Close { .. } => return Err(Error::Protocol("closed by peer")),
        Message::Vaults(list) => {
            let new_offers: Vec<OfferInfo> = {
                let mut st = inner.state.lock().await;
                if let Ok(mut sv) = handle.vaults.lock() {
                    sv.announced = list.iter().map(|a| a.id).collect();
                }
                let name = st.config.device(peer).map(|d| d.name.clone()).unwrap_or_default();
                let mut new = Vec::new();
                for a in &list {
                    if st.config.vault(&a.id).is_none()
                        && !st.offers.iter().any(|o| o.device == *peer && o.vault == a.id)
                        && st.offers.len() < 64
                    {
                        let o = OfferInfo {
                            device: *peer,
                            device_name: name.clone(),
                            vault: a.id,
                            label: sanitize_label(&a.label),
                        };
                        st.offers.push(o.clone());
                        new.push(o);
                    }
                }
                new
            };
            for o in new_offers {
                inner.emit(Event::VaultOffered { device: o.device, vault: o.vault, label: o.label });
            }
            update_mutual(inner, peer, handle).await;
        }
        Message::Index { vault, full, records } => {
            if !handle.is_mutual(&vault) {
                return Ok(());
            }
            {
                let mut rem = inner.remote.lock().map_err(|_| Error::Invalid("lock".into()))?;
                let e = rem.entry((vault, *peer)).or_default();
                if full {
                    e.clear();
                }
                for r in records {
                    e.insert(r.name.clone(), r);
                }
                if e.len() > MAX_FILES_PER_VAULT {
                    return Err(Error::Limit("too many files in remote index"));
                }
            }
            inner.sync_notify.notify_one();
        }
        Message::Request { id, vault, name, sha256 } => {
            if !handle.is_mutual(&vault) {
                let _ = handle.tx.send(Message::ResponseError { id, error: TransferError::Denied }).await;
                return Ok(());
            }
            let inner = inner.clone();
            let handle = handle.clone();
            tokio::spawn(async move { serve(inner, handle, vault, id, name, sha256).await });
        }
        m @ (Message::ResponseStart { .. } | Message::ResponseError { .. } | Message::Chunk { .. }) => {
            let id = match &m {
                Message::ResponseStart { id, .. }
                | Message::ResponseError { id, .. }
                | Message::Chunk { id, .. } => *id,
                _ => return Ok(()),
            };
            let tx = handle.transfers.lock().ok().and_then(|t| t.get(&id).cloned());
            if let Some(tx) = tx {
                let _ = tx.send(m).await;
            }
        }
    }
    Ok(())
}

async fn serve(
    inner: Arc<Inner>,
    handle: SessionHandle,
    vault: VaultId,
    id: u32,
    name: String,
    sha: [u8; 32],
) {
    let Ok(_slot) = handle.serve_slots.clone().acquire_owned().await else { return };
    let fs = {
        let st = inner.state.lock().await;
        st.config.vault(&vault).map(|vc| inner.vault_fs(&st.config, vc))
    };
    let Some(fs) = fs else {
        let _ = handle.tx.send(Message::ResponseError { id, error: TransferError::Denied }).await;
        return;
    };
    let res = tokio::task::spawn_blocking(move || fs.read_verified(&name, &sha)).await;
    let data = match res {
        Ok(Ok(d)) => d,
        Ok(Err(Error::Limit(_))) => {
            let _ = handle.tx.send(Message::ResponseError { id, error: TransferError::TooLarge }).await;
            return;
        }
        Ok(Err(Error::Integrity(_))) => {
            let _ = handle.tx.send(Message::ResponseError { id, error: TransferError::Changed }).await;
            return;
        }
        _ => {
            let _ = handle.tx.send(Message::ResponseError { id, error: TransferError::NotFound }).await;
            return;
        }
    };
    if handle.tx.send(Message::ResponseStart { id, size: data.len() as u64 }).await.is_err() {
        return;
    }
    for (i, c) in data.chunks(CHUNK_SIZE).enumerate() {
        let m = Message::Chunk { id, offset: (i * CHUNK_SIZE) as u64, data: c.to_vec() };
        if handle.tx.send(m).await.is_err() {
            return;
        }
    }
}

struct TransferGuard {
    map: Arc<std::sync::Mutex<HashMap<u32, mpsc::Sender<Message>>>>,
    id: u32,
}
impl Drop for TransferGuard {
    fn drop(&mut self) {
        if let Ok(mut m) = self.map.lock() {
            m.remove(&self.id);
        }
    }
}

/// Download one file version from a peer into a temp file in the vault.
/// The content is hashed while it arrives and rejected unless it matches
/// the SHA-256 in the index (Sushitrain finding F2).
async fn fetch(
    inner: &Arc<Inner>,
    sess: &SessionHandle,
    vault: VaultId,
    r: &FileRecord,
    fs: &VaultFs,
) -> Result<PathBuf> {
    if r.size > fs.max_file_size {
        return Err(Error::Limit("remote file larger than the configured maximum"));
    }
    let id = (inner.next() & 0xFFFF_FFFF) as u32;
    let (tx, mut rx) = mpsc::channel(64);
    sess.transfers.lock().map_err(|_| Error::Invalid("lock".into()))?.insert(id, tx);
    let _guard = TransferGuard { map: sess.transfers.clone(), id };
    sess.tx
        .send(Message::Request { id, vault, name: r.name.clone(), sha256: r.sha256 })
        .await
        .map_err(|_| Error::NotRunning)?;
    let to = inner.opts.io_timeout * 2;
    let size = match timeout(to, rx.recv()).await?.ok_or(Error::Protocol("peer disconnected"))? {
        Message::ResponseStart { size, .. } => size,
        Message::ResponseError { error, .. } => {
            return Err(Error::NotFound(format!("peer could not send {}: {error:?}", r.name)))
        }
        _ => return Err(Error::Protocol("unexpected transfer message")),
    };
    if size != r.size {
        return Err(Error::Integrity("announced size differs from index"));
    }
    let (path, file) = fs.new_temp()?;
    let mut file = tokio::fs::File::from_std(file);
    let res: Result<()> = async {
        let mut off = 0u64;
        let mut hasher = Sha256::default();
        while off < size {
            match timeout(to, rx.recv()).await?.ok_or(Error::Protocol("peer disconnected"))? {
                Message::Chunk { offset, data, .. } => {
                    let end = off.checked_add(data.len() as u64).ok_or(Error::Protocol("overflow"))?;
                    if offset != off || data.is_empty() || end > size {
                        return Err(Error::Protocol("chunk out of order"));
                    }
                    hasher.update(&data);
                    file.write_all(&data).await?;
                    off = end;
                }
                Message::ResponseError { .. } => return Err(Error::Protocol("transfer aborted by peer")),
                _ => return Err(Error::Protocol("unexpected transfer message")),
            }
        }
        file.flush().await?;
        file.sync_all().await?;
        if hasher.finish() != r.sha256 {
            return Err(Error::Integrity("received data does not match its SHA-256"));
        }
        Ok(())
    }
    .await;
    drop(file);
    if let Err(e) = res {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

// ---------------------------------------------------------------------------
// Sync loop
// ---------------------------------------------------------------------------

async fn sync_task(inner: Arc<Inner>, mut shutdown: watch::Receiver<bool>) {
    loop {
        tokio::select! {
            _ = inner.sync_notify.notified() => {}
            _ = tokio::time::sleep(inner.opts.scan_interval) => {}
            _ = shutdown.changed() => break,
        }
        sync_all(&inner).await;
    }
}

async fn sync_all(inner: &Arc<Inner>) {
    let ids: Vec<VaultId> = {
        let st = inner.state.lock().await;
        st.config.vaults.iter().filter(|v| !v.paused).map(|v| v.id).collect()
    };
    for v in ids {
        if let Err(e) = sync_vault(inner, v).await {
            let msg = e.to_string();
            let rt = {
                let mut st = inner.state.lock().await;
                runtime_of(inner, &mut st, &v)
            };
            rt.lock().await.last_error = Some(msg.clone());
            inner.emit(Event::Error { context: format!("vault {v}"), message: msg });
        }
    }
}

async fn on_index<T: Send + 'static>(
    index: &mut LocalIndex,
    f: impl FnOnce(&mut LocalIndex) -> Result<T> + Send + 'static,
) -> Result<T> {
    let snapshot = index.clone();
    let mut idx = std::mem::take(index);
    match tokio::task::spawn_blocking(move || {
        let r = f(&mut idx);
        (idx, r)
    })
    .await
    {
        Ok((idx, r)) => {
            *index = idx;
            r
        }
        Err(_) => {
            *index = snapshot;
            Err(Error::Invalid("storage worker failed".into()))
        }
    }
}

async fn sync_vault(inner: &Arc<Inner>, v: VaultId) -> Result<()> {
    let (fs, rt, propagate) = {
        let mut st = inner.state.lock().await;
        let Some(vc) = st.config.vault(&v).cloned() else { return Ok(()) };
        if vc.paused {
            return Ok(());
        }
        let fs = Arc::new(inner.vault_fs(&st.config, &vc));
        (fs, runtime_of(inner, &mut st, &v), st.config.propagate_deletes)
    };
    let mut rt = rt.lock().await;
    let me = inner.me().short();
    let mut changed: Vec<FileRecord> = Vec::new();

    let f2 = fs.clone();
    let scan = on_index(&mut rt.index, move |idx| f2.scan(idx, me)).await?;
    let mut dirty = scan.dirty;
    changed.extend(scan.changed);

    let peers: Vec<(DeviceId, SessionHandle)> = {
        let st = inner.state.lock().await;
        st.sessions.iter().filter(|(_, s)| s.is_mutual(&v)).map(|(d, s)| (*d, s.clone())).collect()
    };
    let mut errors = Vec::new();
    for (peer, sess) in peers {
        let remote: Vec<FileRecord> = inner
            .remote
            .lock()
            .ok()
            .and_then(|m| m.get(&(v, peer)).map(|x| x.values().cloned().collect()))
            .unwrap_or_default();
        for r in remote {
            let action = match vault::decide(rt.index.get(&r.name), &r, propagate) {
                Ok(a) => a,
                Err(e) => {
                    errors.push(e.to_string());
                    continue;
                }
            };
            match execute(inner, v, &fs, &mut rt.index, &sess, &r, action, me).await {
                Ok(recs) if !recs.is_empty() => {
                    dirty = true;
                    changed.extend(recs);
                }
                Ok(_) => {}
                Err(e) => errors.push(format!("{}: {e}", r.name)),
            }
        }
    }

    if dirty {
        let path = inner.vault_dir(&v).join("index.bin");
        let ctx = Inner::index_ctx(&v);
        let idx = rt.index.clone();
        let inner2 = inner.clone();
        tokio::task::spawn_blocking(move || store::write_sealed(&inner2.storage_key, &ctx, &path, &idx))
            .await
            .map_err(|_| Error::Invalid("storage worker failed".into()))??;
    }
    if !changed.is_empty() {
        broadcast(inner, v, &changed).await;
        inner.emit(Event::StateChanged);
    }
    rt.last_sync_ms = vault::now_ms();
    rt.last_error = errors.first().cloned();
    for e in errors {
        inner.emit(Event::Error { context: format!("vault {v}"), message: e });
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn execute(
    inner: &Arc<Inner>,
    v: VaultId,
    fs: &Arc<VaultFs>,
    index: &mut LocalIndex,
    sess: &SessionHandle,
    remote: &FileRecord,
    action: Action,
    me: u64,
) -> Result<Vec<FileRecord>> {
    match action {
        Action::Nothing => Ok(vec![]),
        Action::Adopt(rec) => {
            index.set_record(rec.clone());
            Ok(vec![rec])
        }
        Action::Fetch { store, expect } => {
            let tmp = fetch(inner, sess, v, remote, fs).await?;
            let f2 = fs.clone();
            let s2 = store.clone();
            on_index(index, move |idx| f2.commit_incoming(idx, &tmp, s2, expect)).await?;
            inner.emit(Event::FileUpdated { vault: v, name: store.name.clone() });
            Ok(vec![store])
        }
        Action::Delete { tombstone, expect_sha } => {
            let f2 = fs.clone();
            let t2 = tombstone.clone();
            on_index(index, move |idx| f2.delete_local(idx, t2, expect_sha)).await?;
            inner.emit(Event::FileDeleted { vault: v, name: tombstone.name.clone() });
            Ok(vec![tombstone])
        }
        Action::LocalLoses { conflict, local_sha, store } => {
            let f2 = fs.clone();
            let (src, dst) = (store.name.clone(), conflict.clone());
            let crec = on_index(index, move |idx| f2.copy_local(idx, &src, local_sha, &dst, me)).await?;
            let tmp = fetch(inner, sess, v, remote, fs).await?;
            let f3 = fs.clone();
            let s2 = store.clone();
            on_index(index, move |idx| f3.commit_incoming(idx, &tmp, s2, Expect::Content(local_sha))).await?;
            inner.emit(Event::ConflictCreated {
                vault: v,
                name: store.name.clone(),
                conflict_name: conflict,
            });
            Ok(vec![crec, store])
        }
        Action::RemoteLoses { conflict, keep } => {
            let mut out = Vec::new();
            let existing = index.get(&conflict.name).cloned();
            let present =
                existing.as_ref().map(|e| !e.deleted && e.sha256 == conflict.sha256).unwrap_or(false);
            if !present {
                let mut c = conflict.clone();
                c.version = existing.map(|e| e.version).unwrap_or_default();
                c.version.bump(me);
                let tmp = fetch(inner, sess, v, remote, fs).await?;
                let f2 = fs.clone();
                let c2 = c.clone();
                on_index(index, move |idx| f2.commit_incoming(idx, &tmp, c2, Expect::Absent)).await?;
                out.push(c);
            }
            index.set_record(keep.clone());
            inner.emit(Event::ConflictCreated {
                vault: v,
                name: keep.name.clone(),
                conflict_name: conflict.name,
            });
            out.push(keep);
            Ok(out)
        }
    }
}
