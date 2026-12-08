//! Serveur Padrs : HTTP et WebSocket pour la tablette, éditeur local, annonce mDNS.
mod actions;
mod client;
mod editor;
pub mod pairing;
mod sources;
pub mod util;

use axum::body::Body;
use axum::extract::{ConnectInfo, Query, Request, State, WebSocketUpgrade};
use axum::http::{header, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use padrs_core::config::Config;
use padrs_core::devices::{Device, DeviceStore};
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::Value;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::broadcast;

#[derive(RustEmbed)]
#[folder = "../../client/"]
struct ClientAssets;

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Config,
    Devices,
}

pub struct AppState {
    pub config: RwLock<Config>,
    pub pairing: Mutex<pairing::Pairing>,
    pub devices: Mutex<DeviceStore>,
    pub events: broadcast::Sender<Event>,
    pub(crate) src: sources::Sources,
}

impl AppState {
    pub fn new(config: Config) -> Arc<Self> {
        let (events, _) = broadcast::channel(16);
        Arc::new(AppState {
            config: RwLock::new(config),
            pairing: Mutex::new(pairing::Pairing::new()),
            devices: Mutex::new(DeviceStore::load()),
            events,
            src: sources::Sources::new(),
        })
    }

    pub fn config_snapshot(&self) -> Config {
        self.config.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Remplace la configuration (après validation), l'enregistre et prévient les tablettes.
    pub fn update_config(&self, cfg: Config) -> Result<(), Vec<String>> {
        let errs = cfg.validate();
        if !errs.is_empty() {
            return Err(errs);
        }
        cfg.save().map_err(|e| vec![format!("enregistrement impossible : {e}")])?;
        *self.config.write().unwrap_or_else(|e| e.into_inner()) = cfg;
        let _ = self.events.send(Event::Config);
        Ok(())
    }

    /// Code d'appairage courant et secondes restantes.
    pub fn pairing_code(&self) -> (String, u64) {
        self.pairing.lock().unwrap_or_else(|e| e.into_inner()).current()
    }

    pub fn devices(&self) -> Vec<Device> {
        self.devices.lock().unwrap_or_else(|e| e.into_inner()).devices.clone()
    }

    pub fn revoke_device(&self, id: &str) -> bool {
        let ok = self.devices.lock().unwrap_or_else(|e| e.into_inner()).revoke(id);
        if ok {
            let _ = self.events.send(Event::Devices);
        }
        ok
    }

    pub fn port(&self) -> u16 {
        self.config.read().unwrap_or_else(|e| e.into_inner()).settings.port
    }

    /// Configuration pour la tablette : sans commandes ni réglages du PC.
    /// Chaque bouton n'expose que le *type* de son action, jamais son contenu.
    pub fn client_config(&self) -> Value {
        let cfg = self.config_snapshot();
        let mut v = serde_json::to_value(&cfg).unwrap_or(Value::Null);
        if let Some(obj) = v.as_object_mut() {
            obj.remove("settings");
        }
        if let Some(pages) = v.get_mut("pages").and_then(|p| p.as_object_mut()) {
            for page in pages.values_mut() {
                for cell in page.get_mut("cells").and_then(|c| c.as_array_mut()).into_iter().flatten() {
                    if let Some(o) = cell.as_object_mut() {
                        if let Some(a) = o.remove("action") {
                            if let Some(k) = a.get("kind") {
                                o.insert("akind".into(), k.clone());
                            }
                            // La page cible n'a rien de secret : la tablette navigue seule.
                            if let Some(pg) = a.get("page") {
                                o.insert("page".into(), pg.clone());
                            }
                        }
                    }
                }
            }
        }
        v
    }
}

// ---------------------------------------------------------------- HTTP tablette

async fn guard(ConnectInfo(addr): ConnectInfo<SocketAddr>, req: Request, next: Next) -> Response {
    if !util::is_private(addr.ip()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(req).await
}

fn bytes_response(content_type: &'static str, cache: &'static str, bytes: Vec<u8>) -> Response {
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, cache)
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn static_handler(uri: Uri) -> Response {
    let mut path = uri.path().trim_start_matches('/').to_string();
    if path.is_empty() {
        path = "index.html".into();
    }
    match ClientAssets::get(&path) {
        Some(f) => {
            let cache = if path.starts_with("icons/") { "public, max-age=86400" } else { "no-cache" };
            bytes_response(util::content_type(&path), cache, f.data.into_owned())
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn ws_handler(ws: WebSocketUpgrade, ConnectInfo(addr): ConnectInfo<SocketAddr>, State(st): State<Arc<AppState>>) -> Response {
    ws.max_message_size(16 * 1024).on_upgrade(move |sock| client::run(sock, st, addr.ip()))
}

async fn art_handler(State(st): State<Arc<AppState>>) -> Response {
    let bytes = st.src.cover();
    if bytes.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let ct = util::sniff_image(&bytes);
    bytes_response(ct, "no-cache", bytes)
}

#[derive(Deserialize)]
struct NameQuery {
    name: String,
}

pub fn images_dir() -> std::path::PathBuf {
    let d = padrs_core::app_dir().join("images");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Nom de fichier sûr : pas de séparateur, pas de « .. ».
pub(crate) fn safe_name(name: &str) -> Option<String> {
    let n = std::path::Path::new(name).file_name()?.to_str()?.to_string();
    if n != name || n.starts_with('.') || n.is_empty() {
        None
    } else {
        Some(n)
    }
}

async fn img_handler(Query(q): Query<NameQuery>) -> Response {
    let Some(name) = safe_name(&q.name) else { return StatusCode::BAD_REQUEST.into_response() };
    match tokio::fs::read(images_dir().join(&name)).await {
        Ok(b) => {
            let ct = util::sniff_image(&b);
            bytes_response(ct, "public, max-age=3600", b)
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct IdQuery {
    id: String,
}

/// Icône d'un .exe. Seuls les chemins présents dans la configuration sont servis.
async fn appicon_handler(State(st): State<Arc<AppState>>, Query(q): Query<IdQuery>) -> Response {
    let wanted = format!("app:{}", q.id);
    let known = st.config.read().unwrap_or_else(|e| e.into_inner()).pages.values().any(|p| p.cells.iter().any(|c| c.icon == wanted));
    if !known {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Some(png) = st.src.icon_cached(&q.id) {
        return bytes_response("image/png", "public, max-age=3600", png);
    }
    let path = q.id.clone();
    match tokio::task::spawn_blocking(move || padrs_win::icons::exe_icon_png(&path)).await {
        Ok(Ok(png)) => {
            st.src.icon_store(&q.id, png.clone());
            bytes_response("image/png", "public, max-age=3600", png)
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct SlideQuery {
    n: usize,
    w: Option<u32>,
    h: Option<u32>,
}

/// Photo du diaporama, redimensionnée avant l'envoi pour ménager la mémoire de la tablette.
async fn slide_handler(State(st): State<Arc<AppState>>, Query(q): Query<SlideQuery>) -> Response {
    let dir = st.config.read().unwrap_or_else(|e| e.into_inner()).settings.slideshow_dir.clone();
    if dir.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let (w, h) = (q.w.unwrap_or(800).clamp(64, 1600), q.h.unwrap_or(600).clamp(64, 1600));
    let s2 = Arc::clone(&st);
    let res = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<u8>> {
        let files = s2.src.slide_files(&dir);
        let path = files.get(q.n).ok_or_else(|| anyhow::anyhow!("photo introuvable"))?;
        let img = image::open(path)?.resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgb8();
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80).encode_image(&img)?;
        Ok(out)
    })
    .await;
    match res {
        Ok(Ok(b)) => bytes_response("image/jpeg", "public, max-age=600", b),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

pub fn tablet_router(st: Arc<AppState>) -> Router {
    Router::new()
        .route("/ws", get(ws_handler))
        .route("/art", get(art_handler))
        .route("/img", get(img_handler))
        .route("/appicon", get(appicon_handler))
        .route("/slide", get(slide_handler))
        .fallback(static_handler)
        .layer(middleware::from_fn(guard))
        .with_state(st)
}

// ---------------------------------------------------------------- annonce mDNS

fn start_mdns(port: u16) -> Option<mdns_sd::ServiceDaemon> {
    let daemon = mdns_sd::ServiceDaemon::new().ok()?;
    // Le serveur n'écoute qu'en IPv4 : on n'annonce pas d'adresse IPv6, sinon les clients
    // l'essaieraient en premier et attendraient un délai avant de revenir à l'IPv4.
    let _ = daemon.disable_interface(mdns_sd::IfKind::IPv6);
    let ip = util::lan_ip()?;
    let info = mdns_sd::ServiceInfo::new("_http._tcp.local.", "Padrs", "padrs.local.", ip.to_string().as_str(), port, None::<std::collections::HashMap<String, String>>).ok()?;
    daemon.register(info.enable_addr_auto()).ok()?;
    tracing::info!("annonce mDNS : padrs.local → {ip}:{port}");
    Some(daemon)
}

/// Démarre le serveur de la tablette et l'éditeur local ; ne rend la main qu'en cas d'erreur.
pub async fn run(st: Arc<AppState>) -> anyhow::Result<()> {
    let port = st.port();
    let tablet = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    let editor_listener = tokio::net::TcpListener::bind(("127.0.0.1", port + 1)).await?;
    tracing::info!("serveur tablette sur le port {port}, éditeur sur 127.0.0.1:{}", port + 1);
    let _mdns = match start_mdns(port) {
        Some(d) => Some(d),
        None => {
            tracing::warn!("annonce mDNS indisponible : utiliser le QR code ou l'adresse IP");
            None
        }
    };
    let app = tablet_router(Arc::clone(&st)).into_make_service_with_connect_info::<SocketAddr>();
    let ed = editor::router(Arc::clone(&st), port + 1);
    tokio::try_join!(
        async { axum::serve(tablet, app).await.map_err(anyhow::Error::from) },
        async { axum::serve(editor_listener, ed).await.map_err(anyhow::Error::from) },
    )?;
    Ok(())
}
