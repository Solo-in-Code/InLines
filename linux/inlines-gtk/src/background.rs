// SPDX-License-Identifier: GPL-3.0-or-later
//! Synchronizing in the background: InLines keeps running after its window is closed, and starts
//! (without a window) when you log in.
//!
//! Start at login: an XDG autostart entry (`~/.config/autostart`), which every desktop reads; in
//! Flatpak, the Background portal, which also lets the desktop show InLines as a background app.

use std::path::PathBuf;

use gtk::{gio, glib, prelude::*};

use crate::i18n::tr;

/// The argument that starts InLines without a window (used at login).
pub const ARG: &str = "--background";

fn in_flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
}

fn autostart_file() -> PathBuf {
    glib::user_config_dir().join("autostart").join(format!("{}.desktop", crate::APP_ID))
}

/// Start (or no longer start) InLines when you log in.
pub fn set_autostart(on: bool) {
    if in_flatpak() {
        request_portal(on);
        return;
    }
    let file = autostart_file();
    if !on {
        let _ = std::fs::remove_file(&file);
        return;
    }
    let exe =
        std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "inlines-gtk".into());
    // Desktop-entry quoting: the path in double quotes, with \ " ` $ escaped.
    let quoted: String = exe
        .chars()
        .flat_map(|c| if matches!(c, '\\' | '"' | '`' | '$') { vec!['\\', c] } else { vec![c] })
        .collect();
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=InLines\nComment={}\nExec=\"{quoted}\" {ARG}\nIcon={}\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n",
        tr("Synchronize in the background"),
        crate::APP_ID,
    );
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::read_to_string(&file).ok().as_deref() != Some(entry.as_str()) {
        if let Err(e) = std::fs::write(&file, entry) {
            tracing::warn!("cannot write {}: {e}", file.display());
        }
    }
}

/// org.freedesktop.portal.Background.RequestBackground (the answer comes later; nothing to wait for).
fn request_portal(autostart: bool) {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else { return };
    let options = glib::VariantDict::new(None);
    options.insert("reason", tr("Synchronize in the background"));
    options.insert("autostart", autostart);
    options.insert("commandline", vec!["inlines-gtk".to_string(), ARG.to_string()]);
    options.insert("dbus-activatable", false);
    let args = glib::Variant::tuple_from_iter(["".to_variant(), options.end()]);
    bus.call(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Background",
        "RequestBackground",
        Some(&args),
        None,
        gio::DBusCallFlags::NONE,
        -1,
        gio::Cancellable::NONE,
        |r| {
            if let Err(e) = r {
                tracing::warn!("background portal: {e}");
            }
        },
    );
}
