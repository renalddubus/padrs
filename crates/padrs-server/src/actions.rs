//! Exécution des actions. Seules les actions écrites dans la configuration du PC peuvent être lancées.
use anyhow::Result;
use padrs_core::config::Action;
use padrs_win::{audio, audio::Flow, keys, system};

/// Exécute une action sur le PC. Renvoie un message à afficher sur la tablette, s'il y en a un.
pub async fn run(action: Action) -> Result<Option<String>> {
    tokio::task::spawn_blocking(move || exec(action)).await?
}

fn exec(action: Action) -> Result<Option<String>> {
    match action {
        Action::Media { key } => keys::media_key(&key).map(|_| None),
        Action::VolumeStep { delta } => audio::step_volume(Flow::Output, delta).map(|_| None),
        Action::VolumeMuteToggle => audio::toggle_mute(Flow::Output).map(|_| None),
        Action::MicMuteToggle => audio::toggle_mute(Flow::Input).map(|_| None),
        Action::Open { target } => system::open_target(&target).map(|_| None),
        Action::DarkModeToggle => system::dark_mode_toggle().map(|_| None),
        Action::KeepAwakeToggle => {
            let on = system::keep_awake_toggle();
            Ok(Some(if on { "Anti-veille activé".into() } else { "Anti-veille désactivé".into() }))
        }
        Action::OpenPage { .. } => Ok(None), // la navigation se fait sur la tablette
        Action::Lock => system::lock().map(|_| None),
        Action::Screenshot => system::screenshot().map(|p| Some(format!("Capture enregistrée : {}", file_name(&p)))),
        Action::Keys { combo } => keys::send_combo(&combo).map(|_| None),
        Action::Text { text } => keys::type_text(&text).map(|_| None),
        Action::Script { command } => system::run_script(&command).map(|_| None),
        Action::Shutdown => system::shutdown().map(|_| Some("Extinction…".into())),
        Action::Restart => system::restart().map(|_| Some("Redémarrage…".into())),
        Action::Sleep => system::sleep().map(|_| None),
        Action::ScreenOff => system::screen_off().map(|_| None),
        Action::AudioOutputCycle => audio::cycle_output().map(|n| Some(format!("Sortie : {n}"))),
        Action::FocusSettings => system::open_target("ms-settings:notifications").map(|_| None),
    }
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string())
}
