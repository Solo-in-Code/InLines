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
use crate::i18n::{tr, trf, trn};
use crate::prefs;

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
    settings_bin: adw::Bin,
    refresh_pending: Cell<bool>,
}

pub fn activate(app: &adw::Application) {
    // Already running (maybe in the background, without a window on screen): show the window.
    if let Some(w) = app.windows().first() {
        w.present();
        return;
    }
    // Quit for real (the window's close button only hides it while synchronizing in the background).
    if app.lookup_action("quit").is_none() {
        let quit = gio::SimpleAction::new("quit", None);
        let app2 = app.clone();
        quit.connect_activate(move |_, _| {
            for w in app2.windows() {
                w.destroy();
            }
            app2.quit();
        });
        app.add_action(&quit);
        app.set_accels_for_action("app.quit", &["<Control>q"]);
    }
    if prefs::background() {
        crate::background::set_autostart(true);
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
                .title(tr("InLines cannot start"))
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
    let settings_bin = adw::Bin::new();
    stack.add_titled_with_icon(&vaults_bin, Some("vaults"), tr("Vaults"), "channel-secure-symbolic");
    stack.add_titled_with_icon(&devices_bin, Some("devices"), tr("Devices"), "computer-symbolic");
    stack.add_titled_with_icon(&settings_bin, Some("settings"), tr("Settings"), "emblem-system-symbolic");

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(
        &adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build(),
    ));
    let menu = gio::Menu::new();
    menu.append(Some(tr("Quit InLines")), Some("app.quit"));
    header.pack_end(
        &gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(&menu)
            .tooltip_text(tr("Quit InLines"))
            .build(),
    );
    let banner = adw::Banner::builder().button_label(tr("Review")).revealed(false).build();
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
        settings_bin,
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
                Some(Err(e)) => toast(&a, &trf("Networking could not start: %1$s", &[&e])),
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
                    Event::DevicePaired { name, .. } => toast(&a, &trf("Paired with %1$s", &[name])),
                    Event::ConflictCreated { name, conflict_name, .. } => toast(
                        &a,
                        &trf(
                            "Conflict on %1$s: the other version was saved as “%2$s”. Open the database in SaveKey and choose Merge, or merge it in another KeePass app.",
                            &[name, conflict_name],
                        ),
                    ),
                    Event::Error { message, .. } => tracing::warn!("{message}"),
                    _ => {}
                }
                schedule_refresh(&a);
            }
        });
    }
    {
        window.connect_close_request(move |w| {
            if prefs::background() {
                // Keep synchronizing: hide the window; the app keeps running until Quit.
                w.set_visible(false);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    {
        // Quit (menu, Ctrl+Q, or the system) also stops the node cleanly.
        let n = node.clone();
        window.connect_destroy(move |_| {
            let n = n.clone();
            crate::runtime().block_on(async move { n.stop().await });
        });
    }
    if !(crate::start_hidden() && prefs::background()) {
        window.present();
    }
}

fn open_node(tx: async_channel::Sender<Event>) -> Result<Node, String> {
    let data = glib::user_data_dir().join("inlines");
    let store = crate::secrets::KeyringStore::open().map_err(|e| {
        format!(
            "{e}\n\n{}",
            tr("InLines keeps its keys in the Secret Service (GNOME Keyring or KWallet). Please install or unlock one.")
        )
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

    {
        let vs: Vec<_> = vaults.iter().map(|(v, _)| v.clone()).collect();
        crate::folders::mark_existing(&vs);
    }
    a.banner.set_title(&match offers.len() {
        0 => String::new(),
        1 => trf("%1$s wants to share “%2$s” with you", &[&offers[0].device_name, &offers[0].label]),
        n => trf("%1$d vaults are waiting for your approval", &[&n]),
    });
    a.banner.set_revealed(!offers.is_empty());

    a.vaults_bin.set_child(Some(&vaults_page(a, &vaults, &devices)));
    a.devices_bin.set_child(Some(&devices_page(a, &devices, &name, &addresses)));
    a.settings_bin.set_child(Some(&settings_page(a, settings, port)));
}

// ---------------------------------------------------------------------------
// Shared pieces (the SaveKey look; colours in prefs.rs)
// ---------------------------------------------------------------------------

/// A rounded tile with a symbol, in the logo's colours.
fn tile(icon: &str) -> gtk::Widget {
    let img = gtk::Image::from_icon_name(icon);
    img.set_pixel_size(18);
    let b = gtk::Box::builder()
        .css_classes(["icon-tile"])
        .valign(gtk::Align::Center)
        .halign(gtk::Align::Center)
        .build();
    img.set_halign(gtk::Align::Center);
    img.set_valign(gtk::Align::Center);
    img.set_size_request(32, 32);
    b.append(&img);
    b.upcast()
}

/// A coloured dot for a device's state.
fn dot(class: &str) -> gtk::Widget {
    gtk::Box::builder()
        .css_classes(["status-dot", class])
        .valign(gtk::Align::Center)
        .halign(gtk::Align::Center)
        .build()
        .upcast()
}

/// A row that works as a button: accent text, or red for destructive actions.
fn action_row(title: &str, icon: Option<&str>, destructive: bool) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(glib::markup_escape_text(title)).activatable(true).build();
    row.add_css_class(if destructive { "destructive-row" } else { "accent-row" });
    if let Some(i) = icon {
        let img = gtk::Image::from_icon_name(i);
        if !destructive {
            img.add_css_class("accent");
        }
        row.add_prefix(&img);
    }
    row
}

/// A wide rounded button with a bold title and a small line under it.
fn two_line_button(title: &str, subtitle: &str, suggested: bool) -> gtk::Button {
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.append(&gtk::Label::builder().label(title).css_classes(["heading"]).build());
    text.append(&gtk::Label::builder().label(subtitle).css_classes(["caption", "button-subtitle"]).build());
    let b = gtk::Button::builder().child(&text).css_classes(["vault-button"]).build();
    if suggested {
        b.add_css_class("suggested-action");
    }
    b
}

fn open_link(a: &App, url: &str) {
    gtk::UriLauncher::new(url).launch(Some(&a.window), gio::Cancellable::NONE, |_| {});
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
    let group = adw::PreferencesGroup::builder().title(tr("Your vaults")).build();
    page.add(&group);

    if vaults.is_empty() {
        let row = adw::ActionRow::builder()
            .title(tr("No vaults yet"))
            .subtitle(tr("Add the folder that holds your .kdbx files, then share it with a paired device."))
            .build();
        row.add_prefix(&tile("channel-secure-symbolic"));
        group.add(&row);
    }

    for (v, files) in vaults {
        let live: Vec<_> = files.iter().filter(|f| !f.deleted).collect();
        let shared = if v.devices.is_empty() {
            tr("not shared yet").to_string()
        } else {
            trn("shared with %d device", "shared with %d devices", v.devices.len() as u64)
        };
        let exp = adw::ExpanderRow::builder()
            .title(glib::markup_escape_text(&v.label))
            .subtitle(glib::markup_escape_text(&format!(
                "{} · {} · {}",
                trn("%d database", "%d databases", live.len() as u64),
                shared,
                crate::folders::display(&v.path)
            )))
            .build();
        exp.add_prefix(&tile(if v.last_error.is_some() {
            "dialog-warning-symbolic"
        } else {
            "channel-secure-symbolic"
        }));
        if let Some(err) = &v.last_error {
            let row = adw::ActionRow::builder()
                .title(tr("Last problem"))
                .subtitle(glib::markup_escape_text(err))
                .build();
            row.add_css_class("error");
            exp.add_row(&row);
        }
        for f in &live {
            let sync = if f.peers_connected == 0 {
                tr("no device connected").to_string()
            } else if f.peers_in_sync == f.peers_connected {
                tr("in sync").to_string()
            } else {
                trf("syncing %1$d/%2$d", &[&f.peers_in_sync, &f.peers_connected])
            };
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&f.name))
                .subtitle(glib::markup_escape_text(&format!(
                    "{} · {} · {} · {}",
                    fmt_size(f.size),
                    fmt_time(f.modified_ms),
                    if f.modified_here { tr("changed here") } else { tr("changed elsewhere") },
                    sync
                )))
                .build();
            if f.name.contains(" (conflict ") {
                let w = gtk::Image::from_icon_name("dialog-warning-symbolic");
                w.add_css_class("warning");
                w.set_tooltip_text(Some(tr("Conflict")));
                row.add_prefix(&w);
            }
            let hist = gtk::Button::builder()
                .icon_name("document-open-recent-symbolic")
                .tooltip_text(tr("Version history"))
                .valign(gtk::Align::Center)
                .css_classes(["flat", "accent"])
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
                .title(glib::markup_escape_text(&trf("Share with %1$s", &[&d.name])))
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
        let open = action_row(tr("Open folder"), Some("folder-open-symbolic"), false);
        open.set_subtitle(&glib::markup_escape_text(&crate::folders::display(&v.path)));
        {
            let (a, path) = (a.clone(), v.path.clone());
            open.connect_activated(move |_| {
                gtk::FileLauncher::new(Some(&gio::File::for_path(&path))).launch(
                    Some(&a.window),
                    gio::Cancellable::NONE,
                    |_| {},
                );
            });
        }
        exp.add_row(&open);
        let remove = action_row(tr("Stop synchronizing"), None, true);
        remove.set_subtitle(tr("The files stay where they are"));
        {
            let (a, vid, label) = (a.clone(), v.id, v.label.clone());
            remove.connect_activated(move |_| confirm_remove_vault(&a, vid, &label));
        }
        exp.add_row(&remove);
        group.add(&exp);
    }
    // Under the list: New vault outside or inside ~/InLines Vaults, side by side.
    let buttons =
        gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).homogeneous(true).build();
    let outside = two_line_button(tr("New vault"), tr("Outside InLines Vaults"), false);
    let inside = two_line_button(tr("New vault"), tr("Inside InLines Vaults"), true);
    {
        let a = a.clone();
        outside.connect_clicked(move |_| {
            let a = a.clone();
            glib::spawn_future_local(async move { add_vault(&a).await });
        });
    }
    {
        let a = a.clone();
        inside.connect_clicked(move |_| new_vault(&a));
    }
    buttons.append(&outside);
    buttons.append(&inside);
    let actions = adw::PreferencesGroup::new();
    actions.add(&buttons);
    page.add(&actions);

    // What a vault is, under everything.
    let note = gtk::Label::builder()
        .label(format!(
            "{}\n\n{}",
            tr("A vault is a folder of KeePass databases. Open them from KeePassXC or any KeePass app; saved changes are synchronized automatically."),
            tr("Only .kdbx files are synchronized. Every received file is checked (SHA-256 and KeePass structure) before it replaces anything, and earlier versions are kept."),
        ))
        .wrap(true)
        .xalign(0.0)
        .css_classes(["dim-label", "vault-note"])
        .build();
    let notes = adw::PreferencesGroup::new();
    notes.add(&note);
    page.add(&notes);
    page.upcast()
}

/// A new vault in ~/InLines Vaults, like on Android.
fn new_vault(a: &Rc<App>) {
    let d = adw::AlertDialog::new(
        Some(tr("New vault")),
        Some(&trf(
            "The vault is a new folder in %1$s. Save or move your .kdbx files there.",
            &[&crate::folders::display(&crate::folders::root())],
        )),
    );
    let entry = gtk::Entry::builder().text(tr("Passwords")).activates_default(true).build();
    d.set_extra_child(Some(&entry));
    d.add_response("cancel", tr("Cancel"));
    d.add_response("create", tr("Create"));
    d.set_response_appearance("create", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("create"));
    let win = a.window.clone();
    let a = a.clone();
    d.connect_response(Some("create"), move |_, _| {
        let (a, label) = (a.clone(), entry.text().trim().to_string());
        if label.is_empty() {
            return;
        }
        glib::spawn_future_local(async move {
            let n = a.node.clone();
            let res = bg(async move {
                let path = crate::folders::for_new_vault(&label, &n.vaults().await);
                std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
                let id = n.add_vault(&label, &path).await.map_err(|e| e.to_string())?;
                crate::folders::mark(&path, &id);
                Ok::<_, String>(path)
            })
            .await;
            match res {
                Some(Ok(path)) => toast(&a, &crate::folders::display(&path)),
                Some(Err(e)) => toast(&a, &e),
                None => {}
            }
            refresh(&a).await;
        });
    });
    d.present(Some(&win));
}

async fn pick_folder(a: &App, title: &str) -> Option<std::path::PathBuf> {
    let dlg = gtk::FileDialog::builder().title(title).modal(true).build();
    dlg.select_folder_future(Some(&a.window)).await.ok().and_then(|f| f.path())
}

async fn add_vault(a: &Rc<App>) {
    let Some(path) = pick_folder(a, tr("Choose the folder with your .kdbx files")).await else { return };
    let label =
        path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| tr("Passwords").into());
    let n = a.node.clone();
    match bg(async move { n.add_vault(&label, &path).await }).await {
        Some(Ok(_)) => toast(a, tr("Vault added. Share it with a device from its row.")),
        Some(Err(e)) => toast(a, &e.to_string()),
        None => {}
    }
    refresh(a).await;
}

fn confirm_remove_vault(a: &Rc<App>, vid: VaultId, label: &str) {
    let d = adw::AlertDialog::new(
        Some(&trf("Stop synchronizing “%1$s”?", &[&label])),
        Some(tr("Your files stay where they are, and your other devices keep their copies.")),
    );
    d.add_response("cancel", tr("Cancel"));
    d.add_response("remove", tr("Stop"));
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
            list.append(&adw::ActionRow::builder().title(tr("No earlier versions yet.")).build());
        }
        let d = adw::AlertDialog::new(
            Some(tr("Version history")),
            Some(&trf("Earlier versions of %1$s, kept when a newer one arrived.", &[&name])),
        );
        for v in versions {
            let row = adw::ActionRow::builder()
                .title(fmt_time(v.saved_ms))
                .subtitle(format!("{} · sha256 {}…", fmt_size(v.size), v.sha256_prefix))
                .build();
            let b = gtk::Button::builder()
                .label(tr("Restore"))
                .valign(gtk::Align::Center)
                .css_classes(["flat", "accent"])
                .build();
            let (a2, file, d2) = (a.clone(), v.file.clone(), d.clone());
            b.connect_clicked(move |_| {
                let (a, file, d) = (a2.clone(), file.clone(), d2.clone());
                glib::spawn_future_local(async move {
                    let n = a.node.clone();
                    match bg(async move { n.restore_version(&vid, &file).await }).await {
                        Some(Ok(())) => {
                            toast(&a, tr("Version restored; it will be synchronized as a new change."))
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
        d.add_response("close", tr("Close"));
        d.present(Some(&a.window));
    });
}

fn show_offers(a: &Rc<App>) {
    let a = a.clone();
    glib::spawn_future_local(async move {
        let n = a.node.clone();
        let Some((offers, vaults)) = bg(async move { (n.pending_offers().await, n.vaults().await) }).await
        else {
            return;
        };
        let Some(o) = offers.into_iter().next() else { return };
        // Like on Android: one folder per vault in ~/InLines Vaults (or the one it used before).
        let folder = crate::folders::for_shared(&o.label, &o.vault, &vaults);
        let d = adw::AlertDialog::new(
            Some(tr("Accept shared vault?")),
            Some(&format!(
                "{}\n\n{}",
                trf(
                    "%1$s wants to share the vault “%2$s”. Only accept vaults from your own devices.",
                    &[&format!("{} ({})", o.device_name, o.device.short_display()), &o.label],
                ),
                trf(
                    "It will be kept in %1$s. You can also choose another folder.",
                    &[&crate::folders::display(&folder)]
                ),
            )),
        );
        d.add_response("dismiss", tr("Ignore"));
        d.add_response("choose", tr("Choose folder…"));
        d.add_response("accept", tr("Accept"));
        d.set_response_appearance("accept", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("accept"));
        let a2 = a.clone();
        d.connect_response(None, move |_, r| {
            let (a, o, r, folder) = (a2.clone(), o.clone(), r.to_string(), folder.clone());
            glib::spawn_future_local(async move {
                let n = a.node.clone();
                let path = match r.as_str() {
                    "accept" => folder,
                    "choose" => match pick_folder(&a, &trf("Folder for “%1$s”", &[&o.label])).await {
                        Some(p) => p,
                        None => return,
                    },
                    _ => {
                        bg(async move { n.dismiss_offer(&o.device, &o.vault).await }).await;
                        return refresh(&a).await;
                    }
                };
                let res = bg(async move {
                    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
                    n.accept_offer(&o.device, &o.vault, &path).await.map_err(|e| e.to_string())?;
                    crate::folders::mark(&path, &o.vault);
                    Ok::<_, String>(())
                })
                .await;
                if let Some(Err(e)) = res {
                    toast(&a, &e);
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

    let me = adw::PreferencesGroup::builder().title(tr("This device")).build();
    let name_row =
        adw::EntryRow::builder().title(tr("Device name")).text(name).show_apply_button(true).build();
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
        .title(tr("Device ID"))
        .subtitle(id.to_display())
        .subtitle_selectable(true)
        .css_classes(["property", "mono-subtitle"])
        .build();
    let copy = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .valign(gtk::Align::Center)
        .css_classes(["flat", "accent"])
        .tooltip_text(tr("Copy"))
        .build();
    {
        let a = a.clone();
        copy.connect_clicked(move |_| {
            a.window.clipboard().set_text(&id.to_display());
            toast(&a, tr("Device ID copied"));
        });
    }
    id_row.add_suffix(&copy);
    me.add(&id_row);
    me.add(
        &adw::ActionRow::builder()
            .title(tr("Reachable at"))
            .subtitle(if addresses.is_empty() {
                tr("Not listening").to_string()
            } else {
                addresses.join("\n")
            })
            .subtitle_selectable(true)
            .css_classes(["property", "mono-subtitle"])
            .build(),
    );
    page.add(&me);

    let pair_group = adw::PreferencesGroup::builder()
        .title(tr("Pair a device"))
        .description(tr(
            "Show the code on one device and scan it with the other. A code works once and expires in 15 minutes.",
        ))
        .build();
    let show = action_row(tr("Show a pairing code"), Some("view-grid-symbolic"), false);
    let paste = action_row(tr("Paste a pairing code"), Some("edit-paste-symbolic"), false);
    {
        let a = a.clone();
        show.connect_activated(move |_| show_invite(&a));
    }
    {
        let a = a.clone();
        paste.connect_activated(move |_| show_join(&a));
    }
    pair_group.add(&show);
    pair_group.add(&paste);
    page.add(&pair_group);

    let group = adw::PreferencesGroup::builder()
        .title(tr("Paired devices"))
        .description(tr(
            "Only devices paired with a one-time code can connect. Every connection is authenticated with Ed25519 + ML-DSA-65 and encrypted with a post-quantum key exchange. Switch a device off to pause it; tap it to remove it.",
        ))
        .build();
    if devices.is_empty() {
        group.add(
            &adw::ActionRow::builder()
                .title(tr("No paired devices yet."))
                .subtitle(tr("Choose “Show a pairing code” and scan it with InLines on your other device."))
                .build(),
        );
    }
    for d in devices {
        let status = if d.paused {
            tr("paused").to_string()
        } else if d.connected {
            match &d.current_address {
                Some(addr) => format!("{} · {addr}", tr("connected")),
                None => tr("connected").to_string(),
            }
        } else {
            tr("not connected").to_string()
        };
        let mut subtitle = format!("{} · {}", d.id.short_display(), status);
        if let (false, false, Some(why)) = (d.connected, d.paused, &d.last_error) {
            subtitle.push_str(&format!("\n{why}"));
        }
        if !d.connected && !d.paused && !d.addresses.is_empty() {
            subtitle.push('\n');
            subtitle.push_str(&trf("Trying: %1$s", &[&d.addresses.join(", ")]));
        }
        let row = adw::ActionRow::builder()
            .title(glib::markup_escape_text(&d.name))
            .subtitle(glib::markup_escape_text(&subtitle))
            .subtitle_lines(5)
            .activatable(true)
            .build();
        row.add_prefix(&dot(if d.paused {
            "status-paused"
        } else if d.connected {
            "status-connected"
        } else {
            "status-waiting"
        }));
        let sw = gtk::Switch::builder()
            .active(!d.paused)
            .valign(gtk::Align::Center)
            .tooltip_text(tr("Synchronize with this device"))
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
        {
            let (a, did, name) = (a.clone(), d.id, d.name.clone());
            row.connect_activated(move |_| confirm_remove_device(&a, did, &name));
        }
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
            Some(tr("Pair a device")),
            Some(tr(
                "Scan this code with InLines on the other device, or copy it. It works once and expires in 15 minutes. Afterwards, check that both devices show the same device IDs.",
            )),
        );
        let bx = gtk::Box::new(gtk::Orientation::Vertical, 12);
        if let Some(p) = qr_picture(&uri) {
            let frame = gtk::Box::builder().css_classes(["qr-frame"]).halign(gtk::Align::Center).build();
            frame.append(&p);
            bx.append(&frame);
        }
        let id = gtk::Label::builder()
            .label(trf("This device: %1$s", &[&a.node.device_id().short_display()]))
            .css_classes(["monospace", "dim-label"])
            .build();
        bx.append(&id);
        d.set_extra_child(Some(&bx));
        d.add_response("copy", tr("Copy pairing code"));
        d.add_response("close", tr("Done"));
        let (a2, u2) = (a.clone(), uri.clone());
        d.connect_response(Some("copy"), move |_, _| {
            a2.window.clipboard().set_text(&u2);
            toast(&a2, tr("Pairing code copied. Send it only through a channel you trust."));
        });
        d.present(Some(&a.window));
    });
}

fn show_join(a: &Rc<App>) {
    let d = adw::AlertDialog::new(
        Some(tr("Paste pairing code")),
        Some(tr("Paste the pairing code shown on the other device.")),
    );
    let entry = gtk::Entry::builder().placeholder_text("inlines://pair?…").activates_default(true).build();
    d.set_extra_child(Some(&entry));
    d.add_response("cancel", tr("Cancel"));
    d.add_response("join", tr("Pair"));
    d.set_response_appearance("join", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("join"));
    let win = a.window.clone();
    let a = a.clone();
    d.connect_response(Some("join"), move |_, _| {
        let (a, uri) = (a.clone(), entry.text().trim().to_string());
        glib::spawn_future_local(async move {
            let preview = inlines_core::invite::Invite::parse(&uri);
            let Ok(inv) = preview else {
                return toast(&a, tr("This is not a valid InLines pairing code."));
            };
            let n = a.node.clone();
            match bg(async move { n.accept_invite(&uri).await }).await {
                Some(Ok(id)) => toast(
                    &a,
                    &trf(
                        "Pairing with %1$s (%2$s). Check that the same ID is shown there.",
                        &[&inv.name, &id.short_display()],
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
        Some(&trf("Remove %1$s?", &[&name])),
        Some(tr("Remove it so it can no longer connect. You can pair it again later.")),
    );
    d.add_response("cancel", tr("Cancel"));
    d.add_response("remove", tr("Remove device"));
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
// Settings
// ---------------------------------------------------------------------------

const REPO: &str = "https://github.com/Solo-in-Code/InLines";

fn settings_page(a: &Rc<App>, s: Settings, port: Option<u16>) -> gtk::Widget {
    let page = adw::PreferencesPage::new();

    // Background
    let background = adw::PreferencesGroup::builder()
        .title(tr("Background"))
        .description(tr(
            "InLines keeps running after you close its window, and starts when you log in, so changes from your other devices arrive at any time. Choose Quit InLines in the menu to stop it.",
        ))
        .build();
    let bg_row = adw::SwitchRow::builder()
        .title(tr("Synchronize in the background"))
        .active(prefs::background())
        .build();
    bg_row.connect_active_notify(|r| {
        prefs::set_background(r.is_active());
        crate::background::set_autostart(r.is_active());
    });
    background.add(&bg_row);
    page.add(&background);

    // Network
    let net = adw::PreferencesGroup::builder()
        .title(tr("Network"))
        .description(tr("Changes apply after restarting InLines."))
        .build();
    let listen = adw::SwitchRow::builder()
        .title(tr("Accept incoming connections"))
        .subtitle(match port {
            Some(p) => trf("Port %1$d", &[&p]),
            None => tr("Not listening").into(),
        })
        .active(s.listen)
        .build();
    let disc = adw::SwitchRow::builder()
        .title(tr("Find paired devices on this network"))
        .subtitle(tr("Rotating tags only your paired devices recognise"))
        .active(s.discovery)
        .build();
    let port_row = adw::SpinRow::with_range(1024.0, 65535.0, 1.0);
    port_row.set_title(tr("Port"));
    port_row.set_value(f64::from(s.listen_port.max(1024)));
    net.add(&listen);
    net.add(&disc);
    net.add(&port_row);
    page.add(&net);

    // Files
    let files = adw::PreferencesGroup::builder().title(tr("Files")).build();
    let keep = adw::SpinRow::with_range(1.0, 100.0, 1.0);
    keep.set_title(tr("Versions kept per database"));
    keep.set_value(f64::from(s.versions_to_keep));
    let del = adw::SwitchRow::builder()
        .title(tr("Apply deletions from other devices"))
        .subtitle(tr("Deleted databases are always kept in the history"))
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

    // Display
    let display = adw::PreferencesGroup::builder().title(tr("Display")).build();
    let looks = gtk::StringList::new(&[tr("Automatic"), tr("Light"), tr("Dark")]);
    let appearance = adw::ComboRow::builder().title(tr("Appearance")).model(&looks).build();
    let current = prefs::appearance();
    appearance.set_selected(prefs::Appearance::ALL.iter().position(|x| *x == current).unwrap_or(0) as u32);
    appearance.connect_selected_notify(|r| {
        if let Some(choice) = prefs::Appearance::ALL.get(r.selected() as usize) {
            prefs::set_appearance(*choice);
        }
    });
    display.add(&appearance);
    page.add(&display);

    // Language
    let language = adw::PreferencesGroup::builder()
        .title(tr("Language"))
        .description(tr("Changes the language of InLines only, after restarting it."))
        .build();
    let codes: Vec<Option<&'static str>> =
        std::iter::once(None).chain(crate::i18n::supported().map(Some)).collect();
    let names: Vec<&str> = codes
        .iter()
        .map(|c| match c {
            None => tr("Same as system"),
            Some(code) => crate::i18n::display_name(code),
        })
        .collect();
    let lang_row =
        adw::ComboRow::builder().title(tr("Language")).model(&gtk::StringList::new(&names)).build();
    let chosen = prefs::language();
    lang_row.set_selected(codes.iter().position(|c| c.map(str::to_string) == chosen).unwrap_or(0) as u32);
    {
        let a = a.clone();
        lang_row.connect_selected_notify(move |r| {
            if let Some(code) = codes.get(r.selected() as usize) {
                prefs::set_language(*code);
                toast(&a, tr("Changes apply after restarting InLines."));
            }
        });
    }
    language.add(&lang_row);
    page.add(&language);

    // Security
    let security = adw::PreferencesGroup::builder()
        .title(tr("Security"))
        .description(tr(
            "InLines never sees your KeePass master password. It moves your encrypted databases directly between your own devices, without any server.",
        ))
        .build();
    use inlines_core::protection::{AT_REST, CIPHERS, KEY_EXCHANGE, SIGNATURES};
    let at_rest = format!("{AT_REST} (Secret Service)");
    for (t, v) in [
        (tr("Key exchange"), KEY_EXCHANGE),
        (tr("Device identity"), SIGNATURES),
        (tr("Encryption"), CIPHERS),
        (tr("Local state"), at_rest.as_str()),
    ] {
        security.add(&adw::ActionRow::builder().title(t).subtitle(v).css_classes(["property"]).build());
    }
    page.add(&security);

    // About
    let about = adw::PreferencesGroup::builder().title(tr("About")).build();
    for (t, v) in [(tr("Version"), env!("CARGO_PKG_VERSION")), (tr("Core"), inlines_core::VERSION)] {
        let row = adw::ActionRow::builder().title(t).build();
        row.add_suffix(&gtk::Label::builder().label(v).css_classes(["dim-label"]).build());
        about.add(&row);
    }
    page.add(&about);

    // License
    let license = adw::PreferencesGroup::builder()
        .title(tr("License"))
        .description(format!(
            "{}\n\n{}\n\n{}",
            tr("© 2026 the InLines contributors"),
            tr("InLines is free software: you can share and change it under the terms of the GNU General Public License, version 3 or (at your option) any later version, with an additional permission for app stores. It comes with absolutely no warranty."),
            tr("The InLines logo is not covered by this license; all rights reserved."),
        ))
        .build();
    for (title, icon, url) in [
        (
            tr("View the license"),
            "text-x-generic-symbolic",
            "https://www.gnu.org/licenses/gpl-3.0.html".to_string(),
        ),
        (
            tr("App store permission"),
            "emblem-documents-symbolic",
            format!("{REPO}/blob/main/APP_STORE_EXCEPTION.md"),
        ),
        (tr("Source code"), "applications-engineering-symbolic", REPO.to_string()),
    ] {
        let row = action_row(title, Some(icon), false);
        let a = a.clone();
        row.connect_activated(move |_| open_link(&a, &url));
        license.add(&row);
    }
    page.add(&license);

    page.upcast()
}
