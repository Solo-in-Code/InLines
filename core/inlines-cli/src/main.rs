// SPDX-License-Identifier: GPL-3.0-or-later
//! `inlines`: headless InLines node for servers, NAS boxes and testing.
//!
//! ```text
//! inlines [--data DIR] [--name NAME] id
//! inlines [--data DIR] [--name NAME] [--port N] [--auto-accept DIR] run
//! ```
//!
//! `run` starts the node and reads commands from standard input
//! (type `help`). Secrets are kept in `DIR/secrets` with mode 0600; desktop
//! and mobile apps use the operating system's secure storage instead.

use std::io::BufRead;
use std::path::PathBuf;
use std::sync::Arc;

use inlines_core::node::{Event, EventSink, NodeOptions};
use inlines_core::{DeviceId, FileSecretStore, Node, VaultId};

struct Printer;
impl EventSink for Printer {
    fn on_event(&self, e: Event) {
        match e {
            Event::StateChanged => {}
            Event::DeviceConnected { device, name } => {
                println!("* connected: {name} ({})", device.short_display())
            }
            Event::DeviceDisconnected { device } => println!("* disconnected: {}", device.short_display()),
            Event::DevicePaired { device, name } => {
                println!("* paired with {name} ({})", device.short_display())
            }
            Event::VaultOffered { device, vault, label } => println!(
                "* {} offers vault \"{label}\" — accept with: accept {} {} <folder>",
                device.short_display(),
                device,
                vault
            ),
            Event::FileUpdated { name, .. } => println!("* updated {name}"),
            Event::FileDeleted { name, .. } => println!("* deleted {name} (kept in version history)"),
            Event::ConflictCreated { name, conflict_name, .. } => {
                println!(
                    "* CONFLICT on {name}: other version saved as \"{conflict_name}\" — merge it in KeePass"
                )
            }
            Event::Error { context, message } => eprintln!("! {context}: {message}"),
        }
    }
}

struct Args {
    data: PathBuf,
    name: String,
    port: Option<u16>,
    auto_accept: Option<PathBuf>,
    command: String,
}

fn default_data_dir() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(x).join("inlines-cli");
    }
    if let Some(h) = std::env::var_os("HOME") {
        return PathBuf::from(h).join(".local/share/inlines-cli");
    }
    PathBuf::from("inlines-data")
}

fn parse_args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    let host = std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()).unwrap_or_default();
    let mut args = Args {
        data: default_data_dir(),
        name: if host.is_empty() { "InLines server".into() } else { host },
        port: None,
        auto_accept: None,
        command: String::new(),
    };
    while let Some(x) = a.next() {
        match x.as_str() {
            "--data" => args.data = a.next().ok_or("--data needs a value")?.into(),
            "--name" => args.name = a.next().ok_or("--name needs a value")?,
            "--port" => {
                args.port = Some(a.next().ok_or("--port needs a value")?.parse().map_err(|_| "bad port")?)
            }
            "--auto-accept" => args.auto_accept = Some(a.next().ok_or("--auto-accept needs a value")?.into()),
            "-h" | "--help" => args.command = "help".into(),
            "-V" | "--version" => args.command = "version".into(),
            c if !c.starts_with('-') && args.command.is_empty() => args.command = c.into(),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if args.command.is_empty() {
        args.command = "help".into();
    }
    Ok(args)
}

const HELP: &str = "commands:
  invite                       create a one-time pairing invitation (valid 15 min)
  join <inlines://pair?...>    pair with the device that created the invitation
  devices                      list paired devices
  remove-device <device-id>
  vaults                       list vaults
  add <label> <folder>         start synchronizing a folder of .kdbx files
  share <vault-id> <device-id> offer a vault to a paired device
  offers                       vaults offered by other devices
  accept <device-id> <vault-id> <folder>
  files <vault-id>
  versions <vault-id> <file.kdbx>
  restore <vault-id> <version-file>
  addr <device-id> <host:port> [...]  set known addresses of a device
  security                     show the cryptography in use
  quit";

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    if args.command == "version" {
        println!("inlines {}", inlines_core::VERSION);
        return;
    }
    if args.command == "help" {
        println!(
            "usage: inlines [--data DIR] [--name NAME] [--port N] [--auto-accept DIR] (id | run)\n\n{HELP}"
        );
        return;
    }
    let secrets = match FileSecretStore::new(args.data.join("secrets")) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("cannot open secret store: {e}");
            std::process::exit(1);
        }
    };
    let node =
        match Node::open(args.data.clone(), secrets, Arc::new(Printer), &args.name, NodeOptions::default()) {
            Ok(n) => n,
            Err(e) => {
                eprintln!("cannot open node: {e}");
                std::process::exit(1);
            }
        };
    match args.command.as_str() {
        "id" => println!("{}", node.device_id()),
        "run" => run(node, args).await,
        other => {
            eprintln!("unknown command {other}");
            std::process::exit(2);
        }
    }
}

async fn run(node: Node, args: Args) {
    if let Some(p) = args.port {
        let mut s = node.settings().await;
        s.listen_port = p;
        if let Err(e) = node.set_settings(s).await {
            eprintln!("{e}");
        }
    }
    match node.start().await {
        Ok(port) => println!(
            "InLines {} — device {} ({}) listening on {:?}",
            inlines_core::VERSION,
            node.device_id().short_display(),
            node.device_name().await,
            port
        ),
        Err(e) => {
            eprintln!("cannot start: {e}");
            std::process::exit(1);
        }
    }
    println!("type `help` for commands");

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            match line {
                Ok(l) => {
                    if tx.send(l).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    let mut accept_tick = tokio::time::interval(std::time::Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            _ = accept_tick.tick(), if args.auto_accept.is_some() => {
                if let Some(base) = &args.auto_accept {
                    for o in node.pending_offers().await {
                        let dir = base.join(o.vault.to_display());
                        if std::fs::create_dir_all(&dir).is_ok() {
                            match node.accept_offer(&o.device, &o.vault, &dir).await {
                                Ok(()) => println!("* auto-accepted \"{}\" into {}", o.label, dir.display()),
                                Err(e) => eprintln!("! auto-accept failed: {e}"),
                            }
                        }
                    }
                }
            }
            line = rx.recv() => {
                let Some(line) = line else { break };
                if !command(&node, line.trim()).await { break }
            }
        }
    }
    node.stop().await;
}

async fn command(node: &Node, line: &str) -> bool {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let res: Result<(), String> = async {
        match parts.as_slice() {
            [] => Ok(()),
            ["help"] => {
                println!("{HELP}");
                Ok(())
            }
            ["quit"] | ["exit"] => Err("quit".into()),
            ["invite"] => {
                let uri = node.create_invite(vec![]).await.map_err(|e| e.to_string())?;
                println!(
                    "{uri}\nShow this on the other device (or scan it as a QR code). Valid 15 minutes, once."
                );
                Ok(())
            }
            ["join", uri] => {
                let id = node.accept_invite(uri).await.map_err(|e| e.to_string())?;
                println!("joining {} — verify this matches the other device: {}", id.short_display(), id);
                Ok(())
            }
            ["devices"] => {
                for d in node.devices().await {
                    println!(
                        "{} {:<24} {} {}",
                        if d.connected { "●" } else { "○" },
                        d.name,
                        d.id,
                        d.current_address.unwrap_or_default()
                    );
                }
                Ok(())
            }
            ["remove-device", id] => node.remove_device(&dev(id)?).await.map_err(|e| e.to_string()),
            ["vaults"] => {
                for v in node.vaults().await {
                    println!(
                        "{} \"{}\" {} files={} shared_with={} {}",
                        v.id,
                        v.label,
                        v.path.display(),
                        v.file_count,
                        v.devices.len(),
                        v.last_error.map(|e| format!("error: {e}")).unwrap_or_default()
                    );
                }
                Ok(())
            }
            ["add", label, path] => {
                let id = node.add_vault(label, &PathBuf::from(path)).await.map_err(|e| e.to_string())?;
                println!("vault {id}");
                Ok(())
            }
            ["share", v, d] => node.share_vault(&vlt(v)?, &dev(d)?).await.map_err(|e| e.to_string()),
            ["offers"] => {
                for o in node.pending_offers().await {
                    println!("{} \"{}\" from {} ({})", o.vault, o.label, o.device_name, o.device);
                }
                Ok(())
            }
            ["accept", d, v, path] => {
                node.accept_offer(&dev(d)?, &vlt(v)?, &PathBuf::from(path)).await.map_err(|e| e.to_string())
            }
            ["files", v] => {
                for f in node.files(&vlt(v)?).await.map_err(|e| e.to_string())? {
                    println!(
                        "{} {:<40} {:>10} sha256:{} in-sync {}/{}",
                        if f.deleted { "✗" } else { " " },
                        f.name,
                        f.size,
                        f.sha256_prefix,
                        f.peers_in_sync,
                        f.peers_connected
                    );
                }
                Ok(())
            }
            ["versions", v, name] => {
                for x in node.versions(&vlt(v)?, name).await.map_err(|e| e.to_string())? {
                    println!("{} saved_ms={} size={}", x.file, x.saved_ms, x.size);
                }
                Ok(())
            }
            ["restore", v, file] => node.restore_version(&vlt(v)?, file).await.map_err(|e| e.to_string()),
            ["addr", d, addrs @ ..] => node
                .set_device_addresses(&dev(d)?, addrs.iter().map(|s| s.to_string()).collect())
                .await
                .map_err(|e| e.to_string()),
            ["security"] => {
                println!("key exchange : TLS 1.3, X25519MLKEM768 only (ML-KEM-768, FIPS 203)");
                println!("identity     : Ed25519 + ML-DSA-65 (FIPS 204), both verified");
                println!("ciphers      : AES-256-GCM, ChaCha20-Poly1305");
                println!("local state  : AES-256-GCM-SIV");
                Ok(())
            }
            _ => Err("unknown command (type `help`)".into()),
        }
    }
    .await;
    match res {
        Ok(()) => true,
        Err(e) if e == "quit" => false,
        Err(e) => {
            eprintln!("! {e}");
            true
        }
    }
}

fn dev(s: &str) -> Result<DeviceId, String> {
    DeviceId::parse(s).map_err(|e| e.to_string())
}
fn vlt(s: &str) -> Result<VaultId, String> {
    VaultId::parse(s).map_err(|e| e.to_string())
}
