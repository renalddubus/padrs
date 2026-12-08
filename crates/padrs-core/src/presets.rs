//! Préréglages de raccourcis clavier pour la visio (Teams, Zoom, Meet, Slack).
use crate::config::{Action, Cell};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Preset {
    pub app: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub combo: &'static str,
    pub danger: bool,
}

pub fn presets() -> Vec<Preset> {
    let p = |app, label, icon, combo, danger| Preset { app, label, icon, combo, danger };
    vec![
        p("Teams", "Micro", "microphone", "ctrl+shift+m", false),
        p("Teams", "Caméra", "video", "ctrl+shift+o", false),
        p("Teams", "Partager l’écran", "screen-share", "ctrl+shift+e", false),
        p("Teams", "Lever la main", "hand-stop", "ctrl+shift+k", false),
        p("Teams", "Quitter", "phone-off", "ctrl+shift+h", true),
        p("Zoom", "Micro", "microphone", "alt+a", false),
        p("Zoom", "Vidéo", "video", "alt+v", false),
        p("Zoom", "Partager l’écran", "screen-share", "alt+s", false),
        p("Zoom", "Quitter", "phone-off", "alt+q", true),
        p("Slack", "Micro du huddle", "headphones", "ctrl+shift+space", false),
        p("Meet", "Micro", "microphone", "ctrl+d", false),
        p("Meet", "Caméra", "video", "ctrl+e", false),
    ]
}

pub fn combo_label(combo: &str) -> String {
    combo
        .split('+')
        .map(|k| match k {
            "ctrl" => "Ctrl".to_string(),
            "shift" => "Maj".to_string(),
            "alt" => "Alt".to_string(),
            "win" => "Win".to_string(),
            "space" => "Espace".to_string(),
            other => other.to_uppercase(),
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

pub fn preset_cell(p: &Preset, pos: [u32; 2]) -> Cell {
    Cell {
        screen: 0,
        pos,
        size: None,
        kind: "button".into(),
        icon: p.icon.into(),
        label: p.label.into(),
        sublabel: combo_label(p.combo),
        tag: p.app.to_uppercase(),
        tone: if p.danger { "danger".into() } else { p.app.to_lowercase() },
        action: Some(Action::Keys { combo: p.combo.into() }),
        page: String::new(),
        widget: String::new(),
        options: serde_json::Value::Null,
    }
}

pub fn visio_cells() -> Vec<Cell> {
    presets()
        .iter()
        .enumerate()
        .map(|(i, p)| preset_cell(p, [(i % 5) as u32, (i / 5) as u32]))
        .collect()
}
