//! padrs.exe : serveur, icône de la zone de notification et fenêtre du menu.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod crash;
mod sys;
mod ui;

use padrs_core::config::Config;
use padrs_server::AppState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let dir = padrs_core::app_dir().join("logs");
    let _ = std::fs::create_dir_all(&dir);
    let file = tracing_appender::rolling::daily(&dir, "padrs.log");
    let (writer, guard) = tracing_appender::non_blocking(file);
    let _ = tracing_subscriber::fmt().with_writer(writer).with_ansi(false).with_max_level(tracing::Level::INFO).try_init();
    Some(guard)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let headless = args.iter().any(|a| a == "--headless");
    let multi = args.iter().any(|a| a == "--allow-multiple");
    let _log = init_logging();
    crash::install();

    if !multi && !sys::single_instance() {
        tracing::info!("Padrs tourne déjà : sortie");
        return;
    }

    let config = Config::load_or_create();
    if config.settings.run_as_admin && !padrs_win::system::is_elevated() && !multi {
        if sys::relaunch_elevated() {
            return; // l'instance élevée prend le relais
        }
        tracing::warn!("élévation refusée : démarrage sans droits d'administrateur");
    }

    let state = AppState::new(config);
    let online = Arc::new(AtomicBool::new(true));
    {
        let state = Arc::clone(&state);
        let online = Arc::clone(&online);
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime tokio");
            rt.block_on(async {
                if let Err(e) = padrs_server::run(state).await {
                    tracing::error!("le serveur s'est arrêté : {e:#}");
                    eprintln!("le serveur s'est arrêté : {e:#}");
                }
            });
            online.store(false, Ordering::SeqCst);
        });
    }

    if headless {
        let mut last = String::new();
        loop {
            let (code, left) = state.pairing_code();
            if code != last {
                println!("code d'appairage : {code} (valable {left} s) — http://127.0.0.1:{}/", state.port());
                last = code;
            }
            if !online.load(Ordering::SeqCst) {
                std::process::exit(1);
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }

    // Au premier lancement (aucune tablette appairée), on ouvre le menu pour montrer le code.
    let show_menu = args.iter().any(|a| a == "--show-menu") || state.devices().is_empty();
    if let Err(e) = ui::run(state, online, show_menu) {
        tracing::error!("interface : {e:#}");
        eprintln!("interface : {e:#}");
    }
}
