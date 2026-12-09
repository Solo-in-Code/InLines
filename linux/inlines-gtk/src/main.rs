// SPDX-License-Identifier: GPL-3.0-or-later
//! InLines for Linux — GTK 4 / libadwaita.
//!
//! The Rust core is linked directly (no FFI). Secrets live in the Secret
//! Service (GNOME Keyring, KWallet) through `oo7`; inside Flatpak, `oo7`
//! uses the sandboxed keyring through the Secret portal.

mod background;
mod folders;
mod i18n;
mod prefs;
mod secrets;
#[allow(clippy::type_complexity)] // generated tables
#[rustfmt::skip]
mod strings;
mod ui;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use adw::prelude::*;

pub const APP_ID: &str = "app.inlines.InLines";

/// Started at login with `--background`: run without opening the window.
static START_HIDDEN: AtomicBool = AtomicBool::new(false);

pub fn start_hidden() -> bool {
    START_HIDDEN.load(Ordering::Relaxed)
}

static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

pub fn runtime() -> &'static tokio::runtime::Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("inlines")
            .enable_all()
            .build()
            .unwrap_or_else(|e| {
                eprintln!("cannot start the async runtime: {e}");
                std::process::exit(1)
            })
    })
}

/// Run a future on the Tokio runtime and await its result from the GTK
/// main loop.
pub async fn bg<T, F>(fut: F) -> Option<T>
where
    T: Send + 'static,
    F: std::future::Future<Output = T> + Send + 'static,
{
    let (tx, rx) = async_channel::bounded(1);
    runtime().spawn(async move {
        let _ = tx.send(fut.await).await;
    });
    rx.recv().await.ok()
}

fn main() -> gtk::glib::ExitCode {
    // Answered before GTK starts, so packaging tests can run the program without a display.
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("inlines-gtk {} (core {})", env!("CARGO_PKG_VERSION"), inlines_core::VERSION);
        return gtk::glib::ExitCode::SUCCESS;
    }
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::from_default_env()).init();
    i18n::init(prefs::language().as_deref());
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| {
        prefs::apply_appearance(prefs::appearance());
        prefs::install_theme();
    });
    app.connect_activate(ui::activate);
    // GTK does not know --background: take it out before GTK reads the arguments.
    let mut args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == background::ARG) {
        START_HIDDEN.store(true, Ordering::Relaxed);
        args.retain(|a| a != background::ARG);
    }
    app.run_with_args(&args)
}
