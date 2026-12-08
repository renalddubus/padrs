use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Grid {
    pub cols: u32,
    pub rows: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CustomTheme {
    pub bg: String,
    pub card: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Weather {
    pub city: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "d_port")]
    pub port: u16,
    #[serde(default)]
    pub run_as_admin: bool,
    #[serde(default)]
    pub slideshow_dir: String,
    #[serde(default = "d_weather")]
    pub weather: Weather,
}

fn d_port() -> u16 {
    7341
}
fn d_weather() -> Weather {
    Weather { city: "Paris".into(), lat: 48.8566, lon: 2.3522 }
}

impl Default for Settings {
    fn default() -> Self {
        Settings { port: d_port(), run_as_admin: false, slideshow_dir: String::new(), weather: d_weather() }
    }
}

/// Action exécutée par le PC. Elle n'existe que dans la configuration du PC :
/// la tablette envoie uniquement l'identifiant d'une case.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// key : play_pause | next | prev | stop
    Media { key: String },
    VolumeStep { delta: i32 },
    VolumeMuteToggle,
    MicMuteToggle,
    Open { target: String },
    DarkModeToggle,
    KeepAwakeToggle,
    /// Ouvre une autre page sur la tablette (aucune action sur le PC).
    OpenPage { page: String },
    Lock,
    Screenshot,
    /// combo : « ctrl+shift+m »
    Keys { combo: String },
    Text { text: String },
    /// Commande PowerShell.
    Script { command: String },
    Shutdown,
    Restart,
    Sleep,
    ScreenOff,
    AudioOutputCycle,
    /// Ouvre la page des paramètres de notifications (repli du mode Concentration).
    FocusSettings,
}

fn is_zero(n: &u32) -> bool { *n == 0 }
fn is_one(n: &u32) -> bool { *n == 1 }
fn one() -> u32 { 1 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cell {
    /// Écran de la page (0 = premier), atteint en balayant.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub screen: u32,
    pub pos: [u32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[u32; 2]>,
    /// button | widget (l'ancien type « folder » est converti au chargement)
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sublabel: String,
    /// Petite étiquette colorée au-dessus du titre (ex. TEAMS).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
    /// Ancien champ des dossiers : lu uniquement pour la migration.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub page: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub widget: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub options: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub name: String,
    /// Nombre d'écrans (1 par défaut).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub screens: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default)]
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub theme: String,
    pub grid: Grid,
    #[serde(default)]
    pub custom_theme: CustomTheme,
    #[serde(default)]
    pub settings: Settings,
    pub pages: BTreeMap<String, Page>,
    /// Ordre d'affichage des pages dans l'éditeur (les pages absentes suivent par ordre alphabétique).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
}

pub fn cell_id(page: &str, idx: usize) -> String {
    format!("{}:{}", page, idx)
}

impl Config {
    pub fn path() -> PathBuf {
        crate::app_dir().join("config.json")
    }

    /// Charge la configuration ; la crée avec les valeurs par défaut si elle manque.
    pub fn load_or_create() -> Config {
        let path = Self::path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            match serde_json::from_str::<Config>(&text) {
                Ok(mut c) => {
                    if c.migrate() {
                        let _ = c.save();
                    }
                    return c;
                }
                Err(e) => {
                    // On garde le fichier fautif à côté plutôt que de l'écraser.
                    let _ = std::fs::copy(&path, path.with_extension("json.invalide"));
                    eprintln!("config.json invalide ({e}), valeurs par défaut utilisées");
                }
            }
        }
        let c = Config::default_config();
        let _ = c.save();
        c
    }

    /// Convertit les anciens dossiers en boutons « ouvrir une page ». Renvoie vrai si la config a changé.
    pub fn migrate(&mut self) -> bool {
        let mut changed = false;
        for page in self.pages.values_mut() {
            for c in page.cells.iter_mut().filter(|c| c.kind == "folder") {
                c.kind = "button".into();
                c.action = Some(Action::OpenPage { page: std::mem::take(&mut c.page) });
                if c.sublabel == "Dossier" {
                    c.sublabel.clear();
                }
                changed = true;
            }
        }
        changed
    }

    pub fn save(&self) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let path = Self::path();
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)
    }

    /// Vérifie la cohérence : renvoie la liste des problèmes (vide si tout va bien).
    pub fn validate(&self) -> Vec<String> {
        let mut errs = vec![];
        if !self.pages.contains_key("home") {
            errs.push("la page « home » est obligatoire".into());
        }
        if self.grid.cols == 0 || self.grid.rows == 0 || self.grid.cols > 12 || self.grid.rows > 12 {
            errs.push("la grille doit faire de 1 à 12 colonnes et lignes".into());
        }
        for (pid, page) in &self.pages {
            if let Some(p) = &page.parent {
                if !self.pages.contains_key(p) {
                    errs.push(format!("page « {pid} » : parent « {p} » inconnu"));
                }
            }
            for (i, c) in page.cells.iter().enumerate() {
                if c.screen >= page.screens.max(1) {
                    errs.push(format!("page « {pid} », case {i} : écran inexistant"));
                }
                let [x, y] = c.pos;
                let [w, h] = c.size.unwrap_or([1, 1]);
                if x + w > self.grid.cols || y + h > self.grid.rows || w == 0 || h == 0 {
                    errs.push(format!("page « {pid} », case {i} : hors de la grille"));
                }
                match c.kind.as_str() {
                    "button" => {
                        if let Some(Action::OpenPage { page: target }) = &c.action {
                            if !self.pages.contains_key(target) {
                                errs.push(format!("page « {pid} », case {i} : page « {target} » inconnue"))
                            } else if self.is_self_or_ancestor(pid, target) {
                                errs.push(format!("page « {pid} », case {i} : une page ne peut pas ouvrir sa page parente « {target} »"))
                            }
                        }
                    }
                    "widget" if c.widget.is_empty() => {
                        errs.push(format!("page « {pid} », case {i} : widget non précisé"))
                    }
                    "widget" => {}
                    other => errs.push(format!("page « {pid} », case {i} : type « {other} » inconnu")),
                }
            }
        }
        errs
    }

    /// Vrai si `target` est `page` elle-même ou l'un de ses parents.
    fn is_self_or_ancestor(&self, page: &str, target: &str) -> bool {
        let mut cur = Some(page);
        for _ in 0..=self.pages.len() {
            match cur {
                Some(p) if p == target => return true,
                Some(p) => cur = self.pages.get(p).and_then(|x| x.parent.as_deref()),
                None => return false,
            }
        }
        false
    }

    pub fn find_cell(&self, id: &str) -> Option<&Cell> {
        let (page, idx) = id.rsplit_once(':')?;
        self.pages.get(page)?.cells.get(idx.parse::<usize>().ok()?)
    }
}

fn btn(pos: [u32; 2], icon: &str, label: &str, sub: &str, action: Action) -> Cell {
    Cell {
        screen: 0,
        pos,
        size: None,
        kind: "button".into(),
        icon: icon.into(),
        label: label.into(),
        sublabel: sub.into(),
        tag: String::new(),
        tone: String::new(),
        action: Some(action),
        page: String::new(),
        widget: String::new(),
        options: Value::Null,
    }
}

fn widget(pos: [u32; 2], size: [u32; 2], name: &str, options: Value) -> Cell {
    Cell {
        screen: 0,
        pos,
        size: if size == [1, 1] { None } else { Some(size) },
        kind: "widget".into(),
        icon: String::new(),
        label: String::new(),
        sublabel: String::new(),
        tag: String::new(),
        tone: String::new(),
        action: None,
        page: String::new(),
        widget: name.into(),
        options,
    }
}

impl Config {
    /// Configuration d'origine, identique à l'aperçu de l'écran d'accueil.
    pub fn default_config() -> Config {
        let home = vec![
            btn([0, 0], "player-skip-forward", "Lecture / pause", "Multimédia", Action::Media { key: "play_pause".into() }),
            btn([1, 0], "player-track-next", "Suivant", "Multimédia", Action::Media { key: "next".into() }),
            widget([2, 0], [2, 1], "now_playing", Value::Null),
            widget([4, 0], [1, 1], "clock", Value::Null),
            btn([0, 1], "microphone-off", "Micro", "Couper / réactiver", Action::MicMuteToggle),
            widget([1, 1], [2, 1], "volume", Value::Null),
            btn([3, 1], "video", "Visio", "Page de raccourcis", Action::OpenPage { page: "visio".into() }),
            btn([4, 1], "lock", "Verrouiller", "Session Windows", Action::Lock),
            btn([0, 2], "screenshot", "Capture", "Écran → Images", Action::Screenshot),
            btn([1, 2], "moon", "Mode sombre", "Basculer", Action::DarkModeToggle),
            btn([2, 2], "coffee", "Anti-veille", "Basculer", Action::KeepAwakeToggle),
            btn([3, 2], "terminal-2", "Terminal", "Ctrl + Alt + T", Action::Keys { combo: "ctrl+alt+t".into() }),
            widget([4, 2], [1, 1], "pomodoro", Value::Null),
        ];
        let visio = crate::presets::visio_cells();
        let mut pages = BTreeMap::new();
        pages.insert("home".to_string(), Page { name: "Accueil".into(), screens: 1, parent: None, cells: home });
        pages.insert("visio".to_string(), Page { name: "Visio".into(), screens: 1, parent: Some("home".into()), cells: visio });
        Config {
            theme: "points".into(),
            grid: Grid { cols: 5, rows: 3 },
            custom_theme: CustomTheme {
                bg: "#101218".into(),
                card: "#1b1e26".into(),
                text: "#f1efe9".into(),
                muted: "#9a9ea8".into(),
                accent: "#f5a742".into(),
            },
            settings: Settings::default(),
            pages,
            order: vec![],
        }
    }
}
