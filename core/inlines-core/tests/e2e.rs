// SPDX-License-Identifier: GPL-3.0-or-later
//! End-to-end tests: real nodes talking TLS over localhost.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use inlines_core::kdbx::synthetic_kdbx4;
use inlines_core::node::{Event, EventSink, Node, NodeOptions, Settings};
use inlines_core::{DeviceId, MemorySecretStore, VaultId};

#[derive(Default)]
struct Events(Mutex<Vec<Event>>);
impl EventSink for Events {
    fn on_event(&self, e: Event) {
        self.0.lock().unwrap().push(e);
    }
}
impl Events {
    fn has(&self, f: impl Fn(&Event) -> bool) -> bool {
        self.0.lock().unwrap().iter().any(f)
    }
}

struct TestNode {
    node: Node,
    events: Arc<Events>,
    _data: tempfile::TempDir,
    port: u16,
}

async fn make(name: &str) -> TestNode {
    let data = tempfile::tempdir().unwrap();
    let events = Arc::new(Events::default());
    let opts = NodeOptions {
        settle_ms: 0,
        scan_interval: Duration::from_millis(150),
        connect_interval: Duration::from_millis(200),
        io_timeout: Duration::from_secs(5),
    };
    let node = Node::open(
        data.path().to_path_buf(),
        Arc::new(MemorySecretStore::default()),
        events.clone(),
        name,
        opts,
    )
    .unwrap();
    node.set_settings(Settings {
        listen: true,
        listen_port: 0,
        discovery: false,
        versions_to_keep: 5,
        propagate_deletes: true,
    })
    .await
    .unwrap();
    let port = node.start().await.unwrap().unwrap();
    TestNode { node, events, _data: data, port }
}

async fn wait_for<F, Fut>(what: &str, mut f: F)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    for _ in 0..200 {
        if f().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out waiting for: {what}");
}

async fn connected(n: &Node, peer: DeviceId) -> bool {
    n.devices().await.iter().any(|d| d.id == peer && d.connected)
}

fn kdbx_files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".kdbx"))
        .map(|n| {
            let c = std::fs::read(dir.join(&n)).unwrap();
            (n, c)
        })
        // Only real databases (junk such as fake.kdbx stays local).
        .filter(|(_, c)| inlines_core::kdbx::validate(c).is_ok())
        .collect();
    v.sort();
    v
}

async fn pair(a: &TestNode, b: &TestNode) {
    let uri = a.node.create_invite(vec![format!("127.0.0.1:{}", a.port)]).await.unwrap();
    b.node.accept_invite(&uri).await.unwrap();
    let (ia, ib) = (a.node.device_id(), b.node.device_id());
    wait_for("pairing", || async { connected(&a.node, ib).await && connected(&b.node, ia).await }).await;
}

async fn share(a: &TestNode, b: &TestNode, dir_a: &Path, dir_b: &Path) -> VaultId {
    let v = a.node.add_vault("Family", dir_a).await.unwrap();
    a.node.share_vault(&v, &b.node.device_id()).await.unwrap();
    let ia = a.node.device_id();
    wait_for("offer", || async { b.node.pending_offers().await.iter().any(|o| o.vault == v) }).await;
    b.node.accept_offer(&ia, &v, dir_b).await.unwrap();
    v
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pair_share_sync_conflict_delete() {
    let a = make("Alice laptop").await;
    let b = make("Alice phone").await;
    pair(&a, &b).await;
    assert!(a.events.has(|e| matches!(e, Event::DevicePaired { .. })));
    assert!(b.events.has(|e| matches!(e, Event::DevicePaired { .. })));
    // Names travel with the authenticated hello.
    assert_eq!(b.node.devices().await[0].name, "Alice laptop");

    let da = tempfile::tempdir().unwrap();
    let db = tempfile::tempdir().unwrap();
    std::fs::write(da.path().join("Passwords.kdbx"), synthetic_kdbx4(b"v1")).unwrap();
    let v = share(&a, &b, da.path(), db.path()).await;

    // 1. Initial sync A -> B.
    wait_for("initial sync", || async { kdbx_files(db.path()) == kdbx_files(da.path()) }).await;

    // 2. Edit on B propagates to A, and A keeps the old version.
    tokio::time::sleep(Duration::from_millis(50)).await;
    std::fs::write(db.path().join("Passwords.kdbx"), synthetic_kdbx4(b"v2 from phone")).unwrap();
    wait_for("edit B -> A", || async {
        std::fs::read(da.path().join("Passwords.kdbx")).unwrap() == synthetic_kdbx4(b"v2 from phone")
    })
    .await;
    assert_eq!(a.node.versions(&v, "Passwords.kdbx").await.unwrap().len(), 1);

    // 3. Junk is never synchronized.
    std::fs::write(da.path().join("notes.txt"), b"hello").unwrap();
    std::fs::write(da.path().join("fake.kdbx"), b"this is not a database").unwrap();
    std::fs::create_dir(da.path().join("sub")).unwrap();
    std::fs::write(da.path().join("sub").join("deep.kdbx"), synthetic_kdbx4(b"x")).unwrap();

    // 4. Conflict: edit both while disconnected.
    let (ia, ib) = (a.node.device_id(), b.node.device_id());
    a.node.set_device_paused(&ib, true).await.unwrap();
    wait_for("disconnect", || async { !connected(&b.node, ia).await }).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    std::fs::write(da.path().join("Passwords.kdbx"), synthetic_kdbx4(b"laptop edit")).unwrap();
    std::fs::write(db.path().join("Passwords.kdbx"), synthetic_kdbx4(b"phone edit")).unwrap();
    a.node.sync_now().await;
    b.node.sync_now().await;
    a.node.set_device_paused(&ib, false).await.unwrap();
    wait_for("conflict resolved identically on both sides", || async {
        let fa = kdbx_files(da.path());
        fa.len() == 2 && fa == kdbx_files(db.path())
    })
    .await;
    let names: Vec<String> = kdbx_files(da.path()).into_iter().map(|(n, _)| n).collect();
    assert!(names.contains(&"Passwords.kdbx".to_string()));
    assert!(names.iter().any(|n| n.starts_with("Passwords (conflict ")), "{names:?}");
    // Both edits survive somewhere.
    let contents: Vec<Vec<u8>> = kdbx_files(da.path()).into_iter().map(|(_, c)| c).collect();
    assert!(contents.contains(&synthetic_kdbx4(b"laptop edit")));
    assert!(contents.contains(&synthetic_kdbx4(b"phone edit")));
    assert!(!db.path().join("notes.txt").exists());
    assert!(!db.path().join("fake.kdbx").exists());
    assert!(!db.path().join("sub").exists());
    assert!(
        a.events.has(|e| matches!(e, Event::ConflictCreated { .. }))
            || b.events.has(|e| matches!(e, Event::ConflictCreated { .. }))
    );

    // 5. Deletion propagates and the file is kept in the version store.
    let conflict = names.iter().find(|n| n.contains("conflict")).unwrap().clone();
    std::fs::remove_file(da.path().join(&conflict)).unwrap();
    wait_for("delete A -> B", || async { !db.path().join(&conflict).exists() }).await;
    assert!(!b.node.versions(&v, &conflict).await.unwrap().is_empty());

    // 6. File info reflects sync state.
    wait_for("in sync", || async {
        let f = b.node.files(&v).await.unwrap();
        f.iter().filter(|x| !x.deleted).all(|x| x.peers_in_sync == 1)
    })
    .await;

    a.node.stop().await;
    b.node.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn strangers_and_reused_invites_are_rejected() {
    let a = make("A").await;
    let b = make("B").await;
    let mallory = make("Mallory").await;

    // Mallory knows A's device ID and address but holds no invitation.
    let fake = inlines_core::invite::Invite {
        device_id: a.node.device_id(),
        secret: [0x42; 32],
        name: "A".into(),
        addresses: vec![format!("127.0.0.1:{}", a.port)],
    };
    mallory.node.accept_invite(&fake.to_uri()).await.unwrap();

    // A legitimate pairing, then Mallory tries to reuse the same invitation.
    let uri = a.node.create_invite(vec![format!("127.0.0.1:{}", a.port)]).await.unwrap();
    b.node.accept_invite(&uri).await.unwrap();
    wait_for("B paired", || async { connected(&b.node, a.node.device_id()).await }).await;
    let m2 = make("Mallory 2").await;
    m2.node.accept_invite(&uri).await.unwrap();

    tokio::time::sleep(Duration::from_secs(2)).await;
    let a_devices = a.node.devices().await;
    assert_eq!(a_devices.len(), 1, "only B was admitted: {a_devices:?}");
    assert_eq!(a_devices[0].id, b.node.device_id());
    assert!(!connected(&mallory.node, a.node.device_id()).await);
    assert!(!connected(&m2.node, a.node.device_id()).await);

    // An impostor answering at an address cannot pass as another device:
    // B is told that A lives at Mallory's address.
    b.node
        .set_device_addresses(&a.node.device_id(), vec![format!("127.0.0.1:{}", mallory.port)])
        .await
        .unwrap();
    assert!(connected(&b.node, a.node.device_id()).await, "existing session unaffected");

    // B reaches A at more than one address here (127.0.0.1 and the invitation's own), but it
    // opened one session only, which nobody closed: no connect-disconnect churn.
    let churn =
        b.events.0.lock().unwrap().iter().filter(|e| matches!(e, Event::DeviceDisconnected { .. })).count();
    assert_eq!(churn, 0, "B's session with A was never dropped");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn classical_only_tls_client_is_refused() {
    use rustls::crypto::aws_lc_rs;
    let a = make("A").await;

    // A client that only offers classical X25519.
    let mut provider = aws_lc_rs::default_provider();
    provider.kx_groups = vec![aws_lc_rs::kx_group::X25519];
    let cert = inlines_core::tls::TlsCert::generate().unwrap();
    let pq_cfg = inlines_core::tls::client_config(&cert).unwrap();
    let classical = inlines_core::tls::client_config_with(&cert, provider).unwrap();
    let tcp = tokio::net::TcpStream::connect(("127.0.0.1", a.port)).await.unwrap();
    let r = tokio_rustls::TlsConnector::from(classical).connect(inlines_core::tls::server_name(), tcp).await;
    assert!(r.is_err(), "handshake without ML-KEM must fail");

    // And the PQ client negotiates X25519MLKEM768.
    let tcp = tokio::net::TcpStream::connect(("127.0.0.1", a.port)).await.unwrap();
    let s = tokio_rustls::TlsConnector::from(pq_cfg)
        .connect(inlines_core::tls::server_name(), tcp)
        .await
        .unwrap();
    let group = s.get_ref().1.negotiated_key_exchange_group().unwrap().name();
    assert_eq!(group, rustls::NamedGroup::X25519MLKEM768);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unreachable_device_reports_why() {
    let a = make("A").await;
    // A port where nothing listens, and an invitation that has already expired.
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let fake = inlines_core::invite::Invite {
        device_id: DeviceId([9; 32]),
        secret: [1; 32],
        name: "Gone".into(),
        addresses: vec![format!("127.0.0.1:{closed}")],
    };
    a.node.accept_invite(&fake.to_uri()).await.unwrap();
    wait_for("an error is recorded", || async {
        a.node.devices().await.iter().any(|d| d.last_error.as_deref().is_some_and(|e| e.contains("refused")))
    })
    .await;

    // A device that answers but does not hold the invitation closes the connection.
    let b = make("B").await;
    let wrong = inlines_core::invite::Invite {
        device_id: b.node.device_id(),
        secret: [2; 32],
        name: "B".into(),
        addresses: vec![format!("127.0.0.1:{}", b.port)],
    };
    a.node.accept_invite(&wrong.to_uri()).await.unwrap();
    let bid = b.node.device_id();
    wait_for("the refusal is explained", || async {
        a.node.devices().await.iter().any(|d| {
            d.id == bid && d.last_error.as_deref().is_some_and(|e| e.contains("invitation may have expired"))
        })
    })
    .await;

    // Invitations list this device's addresses.
    let addrs = a.node.local_addresses().await;
    assert!(!addrs.is_empty());
    assert!(addrs.iter().all(|x| !x.starts_with("127.") && !x.starts_with("[fe80")), "{addrs:?}");
}

/// iOS moves vault folders into its file provider: the vault keeps synchronizing from the new
/// folder, and a database already there is not treated as a new local change.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn relocated_vault_keeps_synchronizing() {
    let a = make("Laptop").await;
    let b = make("Phone").await;
    pair(&a, &b).await;
    let da = tempfile::tempdir().unwrap();
    let db = tempfile::tempdir().unwrap();
    std::fs::write(da.path().join("Passwords.kdbx"), synthetic_kdbx4(b"v1")).unwrap();
    let v = share(&a, &b, da.path(), db.path()).await;
    wait_for("initial sync", || async { kdbx_files(db.path()) == kdbx_files(da.path()) }).await;

    // Move B's folder elsewhere, then point the vault at it.
    let moved = tempfile::tempdir().unwrap();
    let new_b = moved.path().join("Family");
    std::fs::rename(db.path(), &new_b).unwrap();
    b.node.relocate_vault(&v, &new_b).await.unwrap();
    assert_eq!(b.node.vaults().await[0].path, std::fs::canonicalize(&new_b).unwrap());
    // Relocating to the same folder again changes nothing; an unknown vault is an error.
    b.node.relocate_vault(&v, &new_b).await.unwrap();
    assert!(b.node.relocate_vault(&VaultId([7; 16]), &new_b).await.is_err());

    // Edits still travel both ways, and no conflict copy appears.
    tokio::time::sleep(Duration::from_millis(50)).await;
    std::fs::write(da.path().join("Passwords.kdbx"), synthetic_kdbx4(b"v2 from laptop")).unwrap();
    wait_for("edit A -> moved B", || async {
        std::fs::read(new_b.join("Passwords.kdbx")).ok() == Some(synthetic_kdbx4(b"v2 from laptop"))
    })
    .await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    std::fs::write(new_b.join("Passwords.kdbx"), synthetic_kdbx4(b"v3 from phone")).unwrap();
    wait_for("edit moved B -> A", || async {
        std::fs::read(da.path().join("Passwords.kdbx")).unwrap() == synthetic_kdbx4(b"v3 from phone")
    })
    .await;
    assert_eq!(kdbx_files(da.path()).len(), 1);
    assert_eq!(kdbx_files(&new_b).len(), 1);
}
