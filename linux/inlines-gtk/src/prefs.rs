// SPDX-License-Identifier: GPL-3.0-or-later
//! The app's own settings (appearance, language) and the SaveKey colours.
//!
//! Settings are kept in `~/.config/inlines/settings.ini` (nothing secret). The synchronization
//! settings live in the core.

use gtk::{gdk, glib};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Appearance {
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

    fn key(self) -> &'static str {
        match self {
            Appearance::System => "system",
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        }
    }
}

const GROUP: &str = "app";

fn path() -> std::path::PathBuf {
    glib::user_config_dir().join("inlines").join("settings.ini")
}

fn load() -> glib::KeyFile {
    let k = glib::KeyFile::new();
    let _ = k.load_from_file(path(), glib::KeyFileFlags::NONE);
    k
}

fn store(k: &glib::KeyFile) {
    let p = path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = k.save_to_file(&p) {
        tracing::warn!("cannot save settings: {e}");
    }
}

pub fn appearance() -> Appearance {
    match load().string(GROUP, "appearance").map(|s| s.to_string()).as_deref() {
        Ok("light") => Appearance::Light,
        Ok("dark") => Appearance::Dark,
        _ => Appearance::System,
    }
}

pub fn set_appearance(a: Appearance) {
    let k = load();
    k.set_string(GROUP, "appearance", a.key());
    store(&k);
    apply_appearance(a);
}

pub fn apply_appearance(a: Appearance) {
    adw::StyleManager::default().set_color_scheme(match a {
        Appearance::System => adw::ColorScheme::Default,
        Appearance::Light => adw::ColorScheme::ForceLight,
        Appearance::Dark => adw::ColorScheme::ForceDark,
    });
}

/// Keep running after the window is closed, and start at login (on unless turned off).
pub fn background() -> bool {
    load().boolean(GROUP, "background").unwrap_or(true)
}

pub fn set_background(on: bool) {
    let k = load();
    k.set_boolean(GROUP, "background", on);
    store(&k);
}

/// Language code chosen in Settings, or `None` to follow the system.
pub fn language() -> Option<String> {
    load().string(GROUP, "language").ok().map(|s| s.to_string()).filter(|s| !s.is_empty())
}

pub fn set_language(code: Option<&str>) {
    let k = load();
    match code {
        Some(c) => k.set_string(GROUP, "language", c),
        None => {
            let _ = k.remove_key(GROUP, "language");
        }
    }
    store(&k);
}

// ---------------------------------------------------------------------------
// Colours: the same as SaveKey (slate #283438 and ivory #fffff0 in dark mode, grey and white in
// light mode, a blue accent, green switches, orange icon tiles).
// ---------------------------------------------------------------------------

struct Palette {
    background: &'static str,
    row: &'static str,
    text: &'static str,
    secondary: &'static str,
    accent: &'static str,
    red: &'static str,
    green: &'static str,
    yellow: &'static str,
    tile: &'static str,
    symbol: &'static str,
    glass: &'static str,
}

const LIGHT: Palette = Palette {
    background: "#f2f2f7",
    row: "#ffffff",
    text: "#000000",
    secondary: "rgba(60, 60, 67, 0.6)",
    accent: "#336bc7",
    red: "#ff3b30",
    green: "#34c759",
    yellow: "#ff9500",
    tile: "#283438",
    symbol: "#f15a30",
    glass: "#ffffff",
};

const DARK: Palette = Palette {
    background: "#283438",
    row: "#334247",
    text: "#fffff0",
    secondary: "rgba(255, 255, 240, 0.6)",
    accent: "#669ef5",
    red: "#ff453a",
    green: "#30d158",
    yellow: "#ff9f0a",
    tile: "#f15a30",
    symbol: "#283438",
    glass: "#3d4c52",
};

fn css(p: &Palette) -> String {
    // libadwaita 1.6+ (GTK 4.16+) reads CSS variables; 1.5 reads named colours.
    let modern = gtk::minor_version() >= 16;
    let colours = [
        ("accent-bg-color", p.accent),
        ("accent-fg-color", "#ffffff"),
        ("accent-color", p.accent),
        ("window-bg-color", p.background),
        ("window-fg-color", p.text),
        ("view-bg-color", p.background),
        ("view-fg-color", p.text),
        ("headerbar-bg-color", p.background),
        ("headerbar-fg-color", p.text),
        ("headerbar-backdrop-color", p.background),
        ("sidebar-bg-color", p.background),
        ("sidebar-fg-color", p.text),
        ("card-bg-color", p.row),
        ("card-fg-color", p.text),
        ("dialog-bg-color", p.row),
        ("dialog-fg-color", p.text),
        ("popover-bg-color", p.row),
        ("popover-fg-color", p.text),
        ("destructive-bg-color", p.red),
        ("destructive-color", p.red),
        ("error-color", p.red),
        ("success-color", p.green),
        ("warning-color", p.yellow),
    ];
    let mut s = String::new();
    if modern {
        s.push_str(":root {\n");
        for (name, value) in colours {
            s.push_str(&format!("  --{name}: {value};\n"));
        }
        s.push_str("}\n");
    } else {
        for (name, value) in colours {
            s.push_str(&format!("@define-color {} {value};\n", name.replace('-', "_")));
        }
    }
    s.push_str(&format!(
        r#"
/* Inset grouped lists with large rounded corners, as in SaveKey. */
.boxed-list, list.boxed-list, preferencesgroup .boxed-list {{ border-radius: 18px; background-color: {row}; }}
.boxed-list > row:first-child {{ border-top-left-radius: 18px; border-top-right-radius: 18px; }}
.boxed-list > row:last-child {{ border-bottom-left-radius: 18px; border-bottom-right-radius: 18px; }}
row .subtitle {{ color: {secondary}; opacity: 1; }}
row.property .subtitle {{ color: {text}; opacity: 0.85; }}
row.mono-subtitle .subtitle {{ font-family: monospace; }}
preferencesgroup > box > box.header .title, preferencesgroup .heading {{ font-weight: 600; font-size: 1.05em; }}

/* Green switches. */
switch:checked {{ background-color: {green}; }}
switch:checked:hover {{ background-color: {green}; }}

/* Buttons and links in the accent colour; destructive actions in red. */
row.accent-row .title {{ color: {accent}; }}
row.error .title, row.destructive-row .title {{ color: {red}; }}
button.suggested-action {{ background-color: {accent}; color: #ffffff; }}
button.pill {{ border-radius: 999px; }}
button.vault-button {{ border-radius: 18px; padding: 10px 18px; }}
button.vault-button .button-subtitle {{ opacity: 0.8; }}
.vault-note {{ font-size: 0.95em; }}

/* Round icon tiles in the logo's colours. */
.icon-tile {{ background-color: {tile}; color: {symbol}; border-radius: 9px; min-width: 32px; min-height: 32px; padding: 0; }}
.status-dot {{ border-radius: 999px; min-width: 10px; min-height: 10px; }}
.status-connected {{ background-color: {green}; }}
.status-waiting {{ background-color: {yellow}; }}
.status-paused {{ background-color: {secondary}; }}
.qr-frame {{ background-color: #ffffff; border-radius: 16px; padding: 8px; }}
.glass {{ background-color: {glass}; border-radius: 999px; }}
"#,
        row = p.row,
        secondary = p.secondary,
        text = p.text,
        green = p.green,
        accent = p.accent,
        red = p.red,
        yellow = p.yellow,
        tile = p.tile,
        symbol = p.symbol,
        glass = p.glass,
    ));
    s
}

/// Load the SaveKey colours and switch them with the light or dark appearance.
pub fn install_theme() {
    let Some(display) = gdk::Display::default() else { return };
    let provider = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let style = adw::StyleManager::default();
    let load = {
        let provider = provider.clone();
        move |dark: bool| provider.load_from_string(&css(if dark { &DARK } else { &LIGHT }))
    };
    load(style.is_dark());
    style.connect_dark_notify(move |s| load(s.is_dark()));
}
