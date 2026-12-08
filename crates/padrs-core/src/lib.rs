//! Modèle de configuration, actions, widgets et protocole de Padrs.
pub mod config;
pub mod devices;
pub mod presets;
pub mod protocol;

use std::path::PathBuf;

/// Dossier de données : `%APPDATA%\Padrs`.
pub fn app_dir() -> PathBuf {
    // PADRS_DIR : dossier de données alternatif (tests, essais) pour ne jamais toucher aux vrais réglages.
    if let Some(custom) = std::env::var_os("PADRS_DIR") {
        let dir = PathBuf::from(custom);
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }
    let base = directories::BaseDirs::new()
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Padrs");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Octets aléatoires fournis par le système.
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).expect("générateur aléatoire du système indisponible");
    buf
}
