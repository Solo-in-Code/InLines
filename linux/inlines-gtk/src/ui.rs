// SPDX-License-Identifier: GPL-3.0-or-later
//! Main window.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use inlines_core::node::{Event, EventSink, NodeOptions, Settings};
use inlines_core::{DeviceId, Node, VaultId};

use crate::bg;

struct Sink(async_channel::Sender<Event>);
impl EventSink for Sink {
    fn on_event(&self, e: Event) {
        let _ = self.0.try_send(e);
    }
}

struct App {
    node: Node,
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    banner: adw::Banner,
    vaults_bin: adw::Bin,
    devices_bin: adw::Bin,
    security_bin: adw::Bin,
    refresh_pending: Cell<bool>,
}

pub fn activate(app: &adw::Application) {
    if let Some(w) = app.active_window() {
        w.present();
        return;
    }
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("InLines")
        .default_width(920)
        .default_height(680)
        .build();

    let (tx, rx) = async_channel::unbounded::<Event>();
    let node = match open_node(tx) {
        Ok(n) => n,
        Err(msg) => {
            let status = adw::StatusPage::builder()
                .icon_name("dialog-error-symbolic")
                .title("InLines cannot start")
                .description(msg)
                .build();
            let tv = adw::ToolbarView::new();
            tv.add_top_bar(&adw::HeaderBar::new());
            tv.set_content(Some(&status));
            window.set_content(Some(&tv));
            window.present();
            return;
        }
    };

    let stack = adw::ViewStack::new();
    let vaults_bin = adw::Bin::new();
    let devices_bin = adw::Bin::new();
    let security_bin = adw::Bin::new();
    stack.add_titled_with_icon(&vaults_bin, Some("vaults"), "Vaults", "folder-symbolic");
    stack.add_titled_with_icon(&devices_bin, Some("devices"), "Devices", "computer-symbolic");
    stack.add_titled_with_icon(&security_bin, Some("security"), "Security", "security-high-symbolic");

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(
        &adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build(),
    ));
    let banner = adw::Banner::builder().button_label("Review").revealed(false).build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&banner);
    stack.set_vexpand(true);
    content.append(&stack);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&content));
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&header);
    tv.set_content(Some(&toasts));
    window.set_content(Some(&tv));

    let app_state = Rc::new(App {
        node: node.clone(),
        window: window.clone(),
        toasts,
        banner: banner.clone(),
        vaults_bin,
        devices_bin,
        security_bin,
        refresh_pending: Cell::new(false),
    });

    {
        let a = app_state.clone();
        banner.connect_button_clicked(move |_| show_offers(&a));
    }

    // Start the node and render.
    {
        let a = app_state.clone();
        glib::spawn_future_local(async move {
            let n = a.node.clone();
            match bg(async move { n.start().await }).await {
                Some(Ok(_)) => {}
                Some(Err(e)) => toast(&a, &format!("Networking could not start: {e}")),
                None => {}
            }
            refresh(&a).await;
        });
    }
    // Events.
    {
        let a = app_state.clone();
        glib::spawn_future_local(async move {
            while let Ok(e) = rx.recv().await {
                match &e {
                    Event::DevicePaired { name, .. } => toast(&a, &format!("Paired with {name}")),
                    Event::ConflictCreated { name, conflict_name, .. } => toast(
                        &a,
                        &format!("Conflict on {name}: the other version was saved as “{conflict_name}”. Merge it in your KeePass app."),
                    ),
                    Event::Error { message, .. } => tracing::warn!("{message}"),
                    _ => {}
                }
                schedule_refresh(&a);
            }
        });
    }
    {
        let n = node.clone();
        window.connect_close_request(move |_| {
            let n = n.clone();
            crate::runtime().block_on(async move { n.stop().await });
            glib::Propagation::Proceed
        });
    }
    window.present();
}

fn open_node(tx: async_channel::Sender<Event>) -> Result<Node, String> {
    let data = glib::user_data_dir().join("inlines");
    let store = crate::secrets::KeyringStore::open().map_err(|e| {
        format!("{e}\n\nInLines keeps its keys in the Secret Service (GNOME Keyring or KWallet). Please install or unlock one.")
    })?;
    let name = glib::host_name().to_string();
    Node::open(data, Arc::new(store), Arc::new(Sink(tx)), &name, NodeOptions::default())
        .map_err(|e| e.to_string())
}

fn toast(a: &App, msg: &str) {
    a.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(msg)).timeout(5).build());
}

fn schedule_refresh(a: &Rc<App>) {
    if a.refresh_pending.replace(true) {
        return;
    }
    let a = a.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
        a.refresh_pending.set(false);
        glib::spawn_future_local(async move { refresh(&a).await });
    });
}

fn fmt_time(ms: i64) -> String {
    glib::DateTime::from_unix_local(ms / 1000)
        .ok()
        .and_then(|d| d.format("%Y-%m-%d %H:%M").ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn fmt_size(b: u64) -> String {
    glib::format_size(b).to_string()
}

async fn refresh(a: &Rc<App>) {
    let n = a.node.clone();
    let Some((vaults, devices, offers, settings, name, port, addresses)) = bg(async move {
        let vaults = n.vaults().await;
        let mut files = Vec::new();
        for v in &vaults {
            files.push(n.files(&v.id).await.unwrap_or_default());
        }
        (
            vaults.into_iter().zip(files).collect::<Vec<_>>(),
            n.devices().await,
            n.pending_offers().await,
            n.settings().await,
            n.device_name().await,
            n.listening_port().await,
            n.local_addresses().await,
        )
    })
    .await
    else {
        return;
    };

    a.banner.set_title(&match offers.len() {
        0 => String::new(),
        1 => format!("{} wants to share “{}” with you", offers[0].device_name, offers[0].label),
        n => format!("{n} vaults are waiting for your approval"),
    });
    a.banner.set_revealed(!offers.is_empty());

    a.vaults_bin.set_child(Some(&vaults_page(a, &vaults, &devices)));
    a.devices_bin.set_child(Some(&devices_page(a, &devices, &name, &addresses)));
    a.security_bin.set_child(Some(&security_page(a, settings, port)));
}

// ---------------------------------------------------------------------------
// Vaults
// ---------------------------------------------------------------------------

fn vaults_page(
    a: &Rc<App>,
    vaults: &[(inlines_core::VaultInfo, Vec<inlines_core::FileInfo>)],
    devices: &[inlines_core::DeviceInfo],
) -> gtk::Widget {
    let page = adw::PreferencesPage::new();
    let group = adw::PreferencesGroup::builder()
        .title("Vaults")
        .description("Folders of KeePass databases (.kdbx). Only .kdbx files are synchronized; every received file is verified before it replaces anything.")
        .build();
    let add = gtk::Button::builder().label("Add folder…").css_classes(["suggested-action"]).build();
    {
        let a = a.clone();
        add.connect_clicked(move |_| {
            let a = a.clone();
            glib::spawn_future_local(async move { add_vault(&a).await });
        });
    }
    group.set_header_suffix(Some(&add));
    page.add(&group);

    if vaults.is_empty() {
        let row = adw::ActionRow::builder()
            .title("No vaults yet")
            .subtitle("Add the folder that holds your .kdbx files, then share it with a paired device.")
            .build();
        group.add(&row);
        return page.upcast();
    }

    for (v, files) in vaults {
        let live: Vec<_> = files.iter().filter(|f| !f.deleted).collect();
        let shared = v.devices.len();
        let exp = adw::ExpanderRow::builder()
            .title(glib::markup_escape_text(&v.label))
            .subtitle(glib::markup_escape_text(&format!(
                "{} file(s) · shared with {} device(s) · {}",
                live.len(),
                shared,
                v.path.display()
            )))
            .build();
        let icon = if v.last_error.is_some() { "dialog-warning-symbolic" } else { "emblem-ok-symbolic" };
        exp.add_prefix(&gtk::Image::from_icon_name(icon));
        if let Some(err) = &v.last_error {
            exp.add_row(
                &adw::ActionRow::builder()
                    .title("Last problem")
                    .subtitle(glib::markup_escape_text(err))
                    .build(),
            );
        }
        for f in &live {
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&f.name))
                .subtitle(format!(
                    "{} · {} · {} · in sync with {}/{} connected",
                    fmt_size(f.size),
                    fmt_time(f.modified_ms),
                    if f.modified_here { "changed here" } else { "changed elsewhere" },
                    f.peers_in_sync,
                    f.peers_connected
                ))
                .build();
            if f.name.contains(" (conflict ") {
                row.add_prefix(&gtk::Image::from_icon_name("dialog-warning-symbolic"));
            }
            let hist = gtk::Button::builder()
                .icon_name("document-open-recent-symbolic")
                .tooltip_text("Version history")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .build();
            {
                let (a, vid, name) = (a.clone(), v.id, f.name.clone());
                hist.connect_clicked(move |_| show_versions(&a, vid, name.clone()));
            }
            row.add_suffix(&hist);
            exp.add_row(&row);
        }
        for d in devices {
            let row = adw::SwitchRow::builder()
                .title(format!("Share with {}", glib::markup_escape_text(&d.name)))
                .subtitle(d.id.short_display())
                .active(v.devices.contains(&d.id))
                .build();
            let (a2, vid, did) = (a.clone(), v.id, d.id);
            row.connect_active_notify(move |r| {
                let (a, on) = (a2.clone(), r.is_active());
                glib::spawn_future_local(async move {
                    let n = a.node.clone();
                    let res = bg(async move {
                        if on {
                            n.share_vault(&vid, &did).await
                        } else {
                            n.unshare_vault(&vid, &did).await
                        }
                    })
                    .await;
                    if let Some(Err(e)) = res {
                        toast(&a, &e.to_string());
                    }
                });
            });
            exp.add_row(&row);
        }
        let remove = adw::ActionRow::builder()
            .title("Stop synchronizing this vault")
            .subtitle("Files on disk are kept")
            .activatable(true)
            .build();
        remove.add_css_class("error");
        {
            let (a, vid, label) = (a.clone(), v.id, v.label.clone());
            remove.connect_activated(move |_| confirm_remove_vault(&a, vid, &label));
        }
        exp.add_row(&remove);
        group.add(&exp);
    }
    page.upcast()
}

async fn pick_folder(a: &App, title: &str) -> Option<std::path::PathBuf> {
    let dlg = gtk::FileDialog::builder().title(title).modal(true).build();
    dlg.select_folder_future(Some(&a.window)).await.ok().and_then(|f| f.path())
}

async fn add_vault(a: &Rc<App>) {
    let Some(path) = pick_folder(a, "Choose the folder with your .kdbx files").await else { return };
    let label = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Vault".into());
    let n = a.node.clone();
    match bg(async move { n.add_vault(&label, &path).await }).await {
        Some(Ok(_)) => toast(a, "Vault added. Share it with a device from its row."),
        Some(Err(e)) => toast(a, &e.to_string()),
        None => {}
    }
    refresh(a).await;
}

fn confirm_remove_vault(a: &Rc<App>, vid: VaultId, label: &str) {
    let d = adw::AlertDialog::new(
        Some("Stop synchronizing?"),
        Some(&format!("“{label}” will no longer be synchronized. Your files stay where they are.")),
    );
    d.add_response("cancel", "Cancel");
    d.add_response("remove", "Stop");
    d.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
    let win = a.window.clone();
    let a = a.clone();
    d.connect_response(None, move |_, r| {
        if r != "remove" {
            return;
        }
        let a = a.clone();
        glib::spawn_future_local(async move {
            let n = a.node.clone();
            if let Some(Err(e)) = bg(async move { n.remove_vault(&vid).await }).await {
                toast(&a, &e.to_string());
            }
            refresh(&a).await;
        });
    });
    d.present(Some(&win));
}

fn show_versions(a: &Rc<App>, vid: VaultId, name: String) {
    let a = a.clone();
    glib::spawn_future_local(async move {
        let n = a.node.clone();
        let nm = name.clone();
        let versions =
            bg(async move { n.versions(&vid, &nm).await }).await.and_then(|r| r.ok()).unwrap_or_default();
        let list = gtk::ListBox::builder()
            .css_classes(["boxed-list"])
            .selection_mode(gtk::SelectionMode::None)
            .build();
        if versions.is_empty() {
            list.append(&adw::ActionRow::builder().title("No earlier versions yet").build());
        }
        let d = adw::AlertDialog::new(
            Some("Version history"),
            Some(&format!("Earlier versions of {name}, kept when a newer one arrived.")),
        );
        for v in versions {
            let row = adw::ActionRow::builder()
                .title(fmt_time(v.saved_ms))
                .subtitle(format!("{} · sha256 {}…", fmt_size(v.size), v.sha256_prefix))
                .build();
            let b = gtk::Button::builder().label("Restore").valign(gtk::Align::Center).build();
            let (a2, file, d2) = (a.clone(), v.file.clone(), d.clone());
            b.connect_clicked(move |_| {
                let (a, file, d) = (a2.clone(), file.clone(), d2.clone());
                glib::spawn_future_local(async move {
                    let n = a.node.clone();
                    match bg(async move { n.restore_version(&vid, &file).await }).await {
                        Some(Ok(())) => {
                            toast(&a, "Version restored; it will be synchronized as a new change.")
                        }
                        Some(Err(e)) => toast(&a, &e.to_string()),
                        None => {}
                    }
                    d.close();
                });
            });
            row.add_suffix(&b);
            list.append(&row);
        }
        let sc = gtk::ScrolledWindow::builder().min_content_height(240).child(&list).build();
        d.set_extra_child(Some(&sc));
        d.add_response("close", "Close");
        d.present(Some(&a.window));
    });
}

fn show_offers(a: &Rc<App>) {
    let a = a.clone();
    glib::spawn_future_local(async move {
        let n = a.node.clone();
        let offers = bg(async move { n.pending_offers().await }).await.unwrap_or_default();
        let Some(o) = offers.into_iter().next() else { return };
        let d = adw::AlertDialog::new(
            Some("Accept shared vault?"),
            Some(&format!(
                "{} ({}) wants to share the vault “{}”. Choose an empty folder (or one with the same databases) to keep it in.",
                o.device_name,
                o.device.short_display(),
                o.label
            )),
        );
        d.add_response("dismiss", "Ignore");
        d.add_response("accept", "Choose folder…");
        d.set_response_appearance("accept", adw::ResponseAppearance::Suggested);
        let a2 = a.clone();
        d.connect_response(None, move |_, r| {
            let (a, o, r) = (a2.clone(), o.clone(), r.to_string());
            glib::spawn_future_local(async move {
                let n = a.node.clone();
                if r == "accept" {
                    let Some(path) = pick_folder(&a, &format!("Folder for “{}”", o.label)).await else {
                        return;
                    };
                    if let Some(Err(e)) =
                        bg(async move { n.accept_offer(&o.device, &o.vault, &path).await }).await
                    {
                        toast(&a, &e.to_string());
                    }
                } else {
                    bg(async move { n.dismiss_offer(&o.device, &o.vault).await }).await;
                }
                refresh(&a).await;
            });
        });
        d.present(Some(&a.window));
    });
}

// ---------------------------------------------------------------------------
// Devices
// ---------------------------------------------------------------------------

fn devices_page(
    a: &Rc<App>,
    devices: &[inlines_core::DeviceInfo],
    name: &str,
    addresses: &[String],
) -> gtk::Widget {
    let page = adw::PreferencesPage::new();

    let me = adw::PreferencesGroup::builder().title("This device").build();
    let name_row = adw::EntryRow::builder().title("Device name").text(name).show_apply_button(true).build();
    {
        let a = a.clone();
        name_row.connect_apply(move |r| {
            let (a, t) = (a.clone(), r.text().to_string());
            glib::spawn_future_local(async move {
                let n = a.node.clone();
                if let Some(Err(e)) = bg(async move { n.set_device_name(&t).await }).await {
                    toast(&a, &e.to_string());
                }
            });
        });
    }
    me.add(&name_row);
    let id = a.node.device_id();
    let id_row = adw::ActionRow::builder()
        .title("Device ID")
        .subtitle(id.to_display())
        .subtitle_selectable(true)
        .css_classes(["property"])
        .build();
    let copy = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .tooltip_text("Copy")
        .build();
    {
        let a = a.clone();
        copy.connect_clicked(move |_| {
            a.window.clipboard().set_text(&id.to_display());
            toast(&a, "Device ID copied");
        });
    }
    id_row.add_suffix(&copy);
    me.add(&id_row);
    if !addresses.is_empty() {
        me.add(
            &adw::ActionRow::builder()
                .title("Reachable at")
                .subtitle(addresses.join("\n"))
                .subtitle_selectable(true)
                .css_classes(["property"])
                .build(),
        );
    }
    page.add(&me);

    let group = adw::PreferencesGroup::builder()
        .title("Paired devices")
        .description("Only devices paired with a one-time invitation can connect. Every connection is authenticated with Ed25519 + ML-DSA-65.")
        .build();
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let pair = gtk::Button::builder().label("Pair new device").css_classes(["suggested-action"]).build();
    let join = gtk::Button::builder().label("Join with code…").build();
    buttons.append(&join);
    buttons.append(&pair);
    {
        let a = a.clone();
        pair.connect_clicked(move |_| show_invite(&a));
    }
    {
        let a = a.clone();
        join.connect_clicked(move |_| show_join(&a));
    }
    group.set_header_suffix(Some(&buttons));
    if devices.is_empty() {
        group.add(
            &adw::ActionRow::builder()
                .title("No paired devices")
                .subtitle("Press “Pair new device” and scan the code with InLines on your other device.")
                .build(),
        );
    }
    for d in devices {
        let status = if d.paused {
            "paused".to_string()
        } else if d.connected {
            format!("connected · {}", d.current_address.clone().unwrap_or_default())
        } else {
            "not connected".to_string()
        };
        let mut subtitle = format!("{} · {}", d.id.short_display(), status);
        if let (false, false, Some(why)) = (d.connected, d.paused, &d.last_error) {
            subtitle.push_str(&format!("\n{why}"));
        }
        let row = adw::ActionRow::builder()
            .title(glib::markup_escape_text(&d.name))
            .subtitle(glib::markup_escape_text(&subtitle))
            .subtitle_lines(4)
            .build();
        row.add_prefix(&gtk::Image::from_icon_name(if d.connected {
            "network-transmit-receive-symbolic"
        } else {
            "network-offline-symbolic"
        }));
        let sw = gtk::Switch::builder()
            .active(!d.paused)
            .valign(gtk::Align::Center)
            .tooltip_text("Synchronize with this device")
            .build();
        let (a2, did) = (a.clone(), d.id);
        sw.connect_active_notify(move |s| {
            let (a, on) = (a2.clone(), s.is_active());
            glib::spawn_future_local(async move {
                let n = a.node.clone();
                if let Some(Err(e)) = bg(async move { n.set_device_paused(&did, !on).await }).await {
                    toast(&a, &e.to_string());
                }
            });
        });
        row.add_suffix(&sw);
        let rm = gtk::Button::builder()
            .icon_name("user-trash-symbolic")
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .tooltip_text("Remove device")
            .build();
        {
            let (a, did, name) = (a.clone(), d.id, d.name.clone());
            rm.connect_clicked(move |_| confirm_remove_device(&a, did, &name));
        }
        row.add_suffix(&rm);
        group.add(&row);
    }
    page.add(&group);
    page.upcast()
}

fn qr_picture(text: &str) -> Option<gtk::Picture> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let w = code.width();
    let colors = code.to_colors();
    let scale = 6usize;
    let quiet = 4usize;
    let size = (w + 2 * quiet) * scale;
    let mut buf = vec![255u8; size * size * 4];
    for (i, c) in colors.iter().enumerate() {
        if *c != qrcode::Color::Dark {
            continue;
        }
        let (x, y) = (i % w + quiet, i / w + quiet);
        for dy in 0..scale {
            for dx in 0..scale {
                let p = ((y * scale + dy) * size + (x * scale + dx)) * 4;
                if let Some(px) = buf.get_mut(p..p + 3) {
                    px.copy_from_slice(&[0, 0, 0]);
                }
            }
        }
    }
    let tex = gdk::MemoryTexture::new(
        size as i32,
        size as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from_owned(buf),
        size * 4,
    );
    let pic = gtk::Picture::for_paintable(&tex);
    pic.set_can_shrink(false);
    Some(pic)
}

fn show_invite(a: &Rc<App>) {
    let a = a.clone();
    glib::spawn_future_local(async move {
        let n = a.node.clone();
        let uri = match bg(async move { n.create_invite(vec![]).await }).await {
            Some(Ok(u)) => u,
            Some(Err(e)) => return toast(&a, &e.to_string()),
            None => return,
        };
        let d = adw::AlertDialog::new(
            Some("Pair a new device"),
            Some("Scan this code with InLines on the other device, or copy the invitation. It works once and expires in 15 minutes. Afterwards, check that both devices show the same device IDs."),
        );
        let bx = gtk::Box::new(gtk::Orientation::Vertical, 12);
        if let Some(p) = qr_picture(&uri) {
            p.set_halign(gtk::Align::Center);
            bx.append(&p);
        }
        let id = gtk::Label::builder()
            .label(format!("This device: {}", a.node.device_id().short_display()))
            .css_classes(["monospace", "dim-label"])
            .build();
        bx.append(&id);
        d.set_extra_child(Some(&bx));
        d.add_response("copy", "Copy invitation");
        d.add_response("close", "Done");
        let (a2, u2) = (a.clone(), uri.clone());
        d.connect_response(Some("copy"), move |_, _| {
            a2.window.clipboard().set_text(&u2);
            toast(&a2, "Invitation copied — send it only through a channel you trust");
        });
        d.present(Some(&a.window));
    });
}

fn show_join(a: &Rc<App>) {
    let d = adw::AlertDialog::new(
        Some("Join another device"),
        Some("Paste the invitation shown on the other device."),
    );
    let entry = gtk::Entry::builder().placeholder_text("inlines://pair?…").activates_default(true).build();
    d.set_extra_child(Some(&entry));
    d.add_response("cancel", "Cancel");
    d.add_response("join", "Join");
    d.set_response_appearance("join", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("join"));
    let win = a.window.clone();
    let a = a.clone();
    d.connect_response(Some("join"), move |_, _| {
        let (a, uri) = (a.clone(), entry.text().to_string());
        glib::spawn_future_local(async move {
            let preview = inlines_core::invite::Invite::parse(&uri);
            let Ok(inv) = preview else {
                return toast(&a, "That is not a valid InLines invitation.");
            };
            let n = a.node.clone();
            match bg(async move { n.accept_invite(&uri).await }).await {
                Some(Ok(id)) => toast(
                    &a,
                    &format!(
                        "Joining {} ({}) — confirm the same ID is shown there.",
                        inv.name,
                        id.short_display()
                    ),
                ),
                Some(Err(e)) => toast(&a, &e.to_string()),
                None => {}
            }
            refresh(&a).await;
        });
    });
    d.present(Some(&win));
}

fn confirm_remove_device(a: &Rc<App>, did: DeviceId, name: &str) {
    let d = adw::AlertDialog::new(
        Some("Remove device?"),
        Some(&format!("{name} will no longer be able to connect. You can pair it again later.")),
    );
    d.add_response("cancel", "Cancel");
    d.add_response("remove", "Remove");
    d.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
    let win = a.window.clone();
    let a = a.clone();
    d.connect_response(Some("remove"), move |_, _| {
        let a = a.clone();
        glib::spawn_future_local(async move {
            let n = a.node.clone();
            if let Some(Err(e)) = bg(async move { n.remove_device(&did).await }).await {
                toast(&a, &e.to_string());
            }
            refresh(&a).await;
        });
    });
    d.present(Some(&win));
}

// ---------------------------------------------------------------------------
// Security & settings
// ---------------------------------------------------------------------------

fn security_page(a: &Rc<App>, s: Settings, port: Option<u16>) -> gtk::Widget {
    let page = adw::PreferencesPage::new();
    let crypto = adw::PreferencesGroup::builder()
        .title("Protection")
        .description("InLines never sees your database passwords. It moves encrypted .kdbx files between your own devices, directly, without any server.")
        .build();
    for (t, v) in [
        ("Key exchange", "TLS 1.3 with X25519MLKEM768 only — post-quantum ML-KEM-768 (FIPS 203)"),
        ("Device identity", "Ed25519 + ML-DSA-65 (FIPS 204); both signatures must verify"),
        ("Encryption in transit", "AES-256-GCM or ChaCha20-Poly1305"),
        ("Integrity", "SHA-256 and KDBX structure checked before a file is accepted"),
        ("Local state", "Encrypted with AES-256-GCM-SIV; keys kept in the Secret Service"),
        ("Core version", inlines_core::VERSION),
    ] {
        crypto.add(&adw::ActionRow::builder().title(t).subtitle(v).css_classes(["property"]).build());
    }
    page.add(&crypto);

    let about = adw::PreferencesGroup::builder().title("About").build();
    const REPO: &str = "https://github.com/Solo-in-Code/InLines";
    for (title, url) in [
        ("Source code", REPO.to_string()),
        ("License: GNU GPL v3 or later", format!("{REPO}/blob/main/LICENSE")),
        ("App store permission", format!("{REPO}/blob/main/APP_STORE_EXCEPTION.md")),
    ] {
        let row = adw::ActionRow::builder().title(title).subtitle(url.as_str()).activatable(true).build();
        row.add_suffix(&gtk::Image::from_icon_name("adw-external-link-symbolic"));
        let win = a.window.clone();
        row.connect_activated(move |_| {
            gtk::UriLauncher::new(&url).launch(Some(&win), gio::Cancellable::NONE, |_| {});
        });
        about.add(&row);
    }
    page.add(&about);

    let net = adw::PreferencesGroup::builder()
        .title("Network")
        .description("Changes apply after restarting InLines.")
        .build();
    let listen = adw::SwitchRow::builder()
        .title("Accept incoming connections")
        .subtitle(match port {
            Some(p) => format!("Listening on port {p}"),
            None => "Not listening".into(),
        })
        .active(s.listen)
        .build();
    let disc = adw::SwitchRow::builder()
        .title("Find paired devices on this network")
        .subtitle("Broadcasts rotating tags only your paired devices can recognise")
        .active(s.discovery)
        .build();
    let port_row = adw::SpinRow::with_range(1024.0, 65535.0, 1.0);
    port_row.set_title("Port");
    port_row.set_value(f64::from(s.listen_port.max(1024)));
    net.add(&listen);
    net.add(&disc);
    net.add(&port_row);
    page.add(&net);

    let files = adw::PreferencesGroup::builder().title("Files").build();
    let keep = adw::SpinRow::with_range(1.0, 100.0, 1.0);
    keep.set_title("Versions kept per database");
    keep.set_value(f64::from(s.versions_to_keep));
    let del = adw::SwitchRow::builder()
        .title("Apply deletions from other devices")
        .subtitle("Deleted databases are always kept in the version history")
        .active(s.propagate_deletes)
        .build();
    files.add(&keep);
    files.add(&del);
    page.add(&files);

    let save = {
        let (a, listen, disc, port_row, keep, del) =
            (a.clone(), listen.clone(), disc.clone(), port_row.clone(), keep.clone(), del.clone());
        move || {
            let s = Settings {
                listen: listen.is_active(),
                listen_port: port_row.value() as u16,
                discovery: disc.is_active(),
                versions_to_keep: keep.value() as u32,
                propagate_deletes: del.is_active(),
            };
            let a = a.clone();
            glib::spawn_future_local(async move {
                let n = a.node.clone();
                if let Some(Err(e)) = bg(async move { n.set_settings(s).await }).await {
                    toast(&a, &e.to_string());
                }
            });
        }
    };
    let s1 = save.clone();
    listen.connect_active_notify(move |_| s1());
    let s2 = save.clone();
    disc.connect_active_notify(move |_| s2());
    let s3 = save.clone();
    del.connect_active_notify(move |_| s3());
    let s4 = save.clone();
    keep.connect_value_notify(move |_| s4());
    let s5 = save;
    port_row.connect_value_notify(move |_| s5());

    let _ = gio::Cancellable::NONE;
    page.upcast()
}
