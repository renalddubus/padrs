//! Valeurs en direct des cases : état des boutons à bascule et données des widgets.
//! Les valeurs coûteuses sont mises en cache et partagées entre tous les clients.
use crate::AppState;
use padrs_core::config::{Action, Cell};
use padrs_win::{audio, audio::Flow, battery, media, stats, system};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct NowPlayingCache {
    at: Option<Instant>,
    value: Value,
    cover_key: String,
    cover: Vec<u8>,
    version: u64,
}

#[derive(Default)]
struct WeatherCache {
    at: Option<Instant>,
    value: Value,
    failed: bool,
    /// Un rafraîchissement est déjà en cours en arrière-plan.
    busy: bool,
}

#[derive(Default)]
struct BatteryCache {
    at: Option<Instant>,
    value: Value,
    /// Une lecture est déjà en cours (PowerShell : plus de 10 s).
    busy: bool,
}

#[derive(Default)]
struct SlideCache {
    at: Option<Instant>,
    dir: String,
    files: Vec<PathBuf>,
}

pub struct Sources {
    stats: Mutex<stats::Sampler>,
    np: Mutex<NowPlayingCache>,
    weather: Mutex<WeatherCache>,
    battery: Mutex<BatteryCache>,
    slides: Mutex<SlideCache>,
    icons: Mutex<HashMap<String, Vec<u8>>>,
    http: reqwest::Client,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Sources {
    pub fn new() -> Self {
        Sources {
            stats: Mutex::new(stats::Sampler::new()),
            np: Mutex::new(NowPlayingCache::default()),
            weather: Mutex::new(WeatherCache::default()),
            battery: Mutex::new(BatteryCache::default()),
            slides: Mutex::new(SlideCache::default()),
            icons: Mutex::new(HashMap::new()),
            http: reqwest::Client::builder().timeout(Duration::from_secs(8)).user_agent("Padrs/0.1").build().unwrap_or_default(),
        }
    }

    pub fn cover(&self) -> Vec<u8> {
        lock(&self.np).cover.clone()
    }

    pub fn icon_cached(&self, path: &str) -> Option<Vec<u8>> {
        lock(&self.icons).get(path).cloned()
    }

    pub fn icon_store(&self, path: &str, png: Vec<u8>) {
        lock(&self.icons).insert(path.to_string(), png);
    }

    /// Liste des photos du dossier choisi (jpg, jpeg, png), rafraîchie toutes les 30 s.
    pub fn slide_files(&self, dir: &str) -> Vec<PathBuf> {
        let mut c = lock(&self.slides);
        let fresh = c.at.map(|t| t.elapsed() < Duration::from_secs(30)).unwrap_or(false) && c.dir == dir;
        if !fresh {
            let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .map(|e| e.path())
                        .filter(|p| {
                            p.extension()
                                .and_then(|x| x.to_str())
                                .map(|x| matches!(x.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"))
                                .unwrap_or(false)
                        })
                        .collect()
                })
                .unwrap_or_default();
            files.sort();
            files.truncate(500);
            c.files = files;
            c.dir = dir.to_string();
            c.at = Some(Instant::now());
        }
        c.files.clone()
    }
}

impl Default for Sources {
    fn default() -> Self {
        Self::new()
    }
}

/// Intervalle minimal entre deux envois pour une case.
pub fn refresh_interval(cell: &Cell) -> Duration {
    match cell.widget.as_str() {
        "vu_meter" => Duration::from_millis(200),
        "volume" | "mic" => Duration::from_millis(600),
        _ => Duration::from_millis(1000),
    }
}

/// Valeur courante d'une case, ou `None` si elle n'a pas d'état (bouton simple, widget local).
pub async fn cell_state(st: &Arc<AppState>, cell: &Cell) -> Option<Value> {
    match cell.kind.as_str() {
        "button" => button_state(cell).await,
        "widget" => widget_state(st, cell).await,
        _ => None,
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(f).await.ok()
}

async fn button_state(cell: &Cell) -> Option<Value> {
    let on = match cell.action.as_ref()? {
        Action::MicMuteToggle => blocking(|| audio::get(Flow::Input).map(|v| v.muted).unwrap_or(false)).await?,
        Action::VolumeMuteToggle => blocking(|| audio::get(Flow::Output).map(|v| v.muted).unwrap_or(false)).await?,
        Action::DarkModeToggle => blocking(system::dark_mode_enabled).await?,
        Action::KeepAwakeToggle => system::keep_awake_enabled(),
        _ => return None,
    };
    Some(json!({ "on": on }))
}

async fn widget_state(st: &Arc<AppState>, cell: &Cell) -> Option<Value> {
    match cell.widget.as_str() {
        "volume" => blocking(|| {
            let v = audio::get(Flow::Output).ok()?;
            Some(json!({ "value": v.value, "muted": v.muted, "sub": format!("Sortie : {}", audio::default_output_name()) }))
        })
        .await?,
        "mic" => blocking(|| {
            let v = audio::get(Flow::Input).ok()?;
            Some(json!({ "value": v.value, "muted": v.muted, "sub": "Entrée par défaut" }))
        })
        .await?,
        "vu_meter" => blocking(|| Some(json!({ "level": audio::peak().unwrap_or(0.0) }))).await?,
        "sysinfo" | "cpu" | "ram" | "disk" | "net" | "uptime" => {
            let s = Arc::clone(st);
            blocking(move || {
                let v = lock(&s.src.stats).sample();
                Some(json!({
                    "cpu": v.cpu, "mem": v.mem, "down": v.down, "up": v.up,
                    "mem_used": v.mem_used, "mem_total": v.mem_total,
                    "disks": v.disks, "disk": v.disk, "disk_free": v.disk_free, "disk_total": v.disk_total,
                    "uptime": v.uptime
                }))
            })
            .await?
        }
        "now_playing" => {
            let s = Arc::clone(st);
            blocking(move || now_playing(&s)).await?
        }
        "weather" => Some(weather(st)),
        "world_clock" => Some(world_clock(&cell.options)),
        "battery" => {
            let s = Arc::clone(st);
            blocking(move || battery_state(&s)).await?
        }
        "slideshow" => {
            let dir = st.config.read().unwrap_or_else(|e| e.into_inner()).settings.slideshow_dir.clone();
            let s = Arc::clone(st);
            blocking(move || {
                let n = if dir.is_empty() { 0 } else { s.src.slide_files(&dir).len() };
                Some(json!({ "count": n }))
            })
            .await?
        }
        _ => None, // horloge, minuteur, pomodoro : calculés côté tablette
    }
}

fn now_playing(st: &Arc<AppState>) -> Option<Value> {
    {
        let c = lock(&st.src.np);
        if c.at.map(|t| t.elapsed() < Duration::from_millis(700)).unwrap_or(false) {
            return Some(c.value.clone());
        }
    }
    let first = media::now_playing(false).ok().flatten();
    let mut c = lock(&st.src.np);
    let value = match first {
        None => {
            c.cover_key.clear();
            c.cover.clear();
            c.version = c.version.wrapping_add(1);
            json!({ "title": "", "artist": "", "app": "", "playing": false, "pos": 0, "dur": 0, "art": 0 })
        }
        Some((np, _)) => {
            let key = format!("{}|{}|{}", np.app, np.artist, np.title);
            if key != c.cover_key {
                // La pochette n'est relue que si le morceau a changé.
                let cover = media::now_playing(true).ok().flatten().and_then(|(_, c)| c).map(|c| c.0).unwrap_or_default();
                c.cover = cover;
                c.cover_key = key;
                c.version = c.version.wrapping_add(1).max(1);
            }
            let art = if c.cover.is_empty() { 0 } else { c.version };
            json!({ "title": np.title, "artist": np.artist, "app": np.app, "playing": np.playing, "pos": np.pos, "dur": np.dur, "art": art })
        }
    };
    c.value = value.clone();
    c.at = Some(Instant::now());
    Some(value)
}

/// Valeur en cache, rendue tout de suite : la lecture (PowerShell, très lente)
/// se fait dans un thread à part et ne retarde jamais les autres cases.
fn battery_state(st: &Arc<AppState>) -> Option<Value> {
    let mut c = lock(&st.src.battery);
    if !c.busy && c.at.map(|t| t.elapsed() > Duration::from_secs(90)).unwrap_or(true) {
        c.busy = true;
        let s = Arc::clone(st);
        std::thread::spawn(move || {
            let v = serde_json::to_value(battery::read()).unwrap_or(Value::Null);
            let mut c = lock(&s.src.battery);
            c.value = v;
            c.at = Some(Instant::now());
            c.busy = false;
        });
    }
    Some(if c.value.is_null() { json!([]) } else { c.value.clone() })
}

fn world_clock(options: &Value) -> Value {
    use chrono::Utc;
    let default = json!([{"name": "Paris", "tz": "Europe/Paris"}, {"name": "New York", "tz": "America/New_York"}, {"name": "Tokyo", "tz": "Asia/Tokyo"}]);
    let zones = options.get("zones").filter(|z| z.is_array()).unwrap_or(&default);
    let now = Utc::now();
    let out: Vec<Value> = zones
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|z| {
            let tz: chrono_tz::Tz = z.get("tz")?.as_str()?.parse().ok()?;
            let name = z.get("name").and_then(|n| n.as_str()).unwrap_or(tz.name());
            Some(json!({ "name": name, "time": now.with_timezone(&tz).format("%H:%M").to_string() }))
        })
        .collect();
    Value::Array(out)
}

/// Valeur en cache, rendue tout de suite : l'appel internet se fait en arrière-plan,
/// pour ne jamais retarder les autres cases ni les appuis de la tablette.
fn weather(st: &Arc<AppState>) -> Value {
    let mut c = lock(&st.src.weather);
    let ttl = if c.failed { Duration::from_secs(60) } else { Duration::from_secs(600) };
    if !c.busy && c.at.map(|t| t.elapsed() > ttl).unwrap_or(true) {
        c.busy = true;
        tokio::spawn(refresh_weather(Arc::clone(st)));
    }
    if c.value.is_null() {
        json!({ "loading": true })
    } else {
        c.value.clone()
    }
}

async fn refresh_weather(st: Arc<AppState>) {
    let w = st.config.read().unwrap_or_else(|e| e.into_inner()).settings.weather.clone();
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,wind_speed_10m",
        w.lat, w.lon
    );
    let res = async {
        let v: Value = st.src.http.get(url).send().await?.error_for_status()?.json().await?;
        Ok::<Value, reqwest::Error>(v)
    }
    .await;
    let mut c = lock(&st.src.weather);
    c.at = Some(Instant::now());
    c.busy = false;
    match res {
        Ok(v) if v.get("current").is_some() => {
            let cur = &v["current"];
            c.value = json!({
                "city": w.city,
                "temp": cur["temperature_2m"],
                "code": cur["weather_code"],
                "wind": cur["wind_speed_10m"],
            });
            c.failed = false;
        }
        _ => {
            c.failed = true;
            if c.value.is_null() {
                c.value = json!({ "error": true });
            }
        }
    }
}
