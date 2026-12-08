//! Éditeur de configuration : servi uniquement sur 127.0.0.1, jamais depuis la tablette.
use crate::{util, AppState, ClientAssets};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, Request, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use padrs_core::config::Config;
use padrs_core::presets;
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(RustEmbed)]
#[folder = "../../editor/"]
struct EditorAssets;

#[derive(Clone)]
struct Ctx {
    st: Arc<AppState>,
    port: u16,
}

/// Protège contre les pages web tierces qui tenteraient d'atteindre l'éditeur
/// (rebond DNS, requêtes inter-sites) : l'hôte et l'origine doivent être locaux.
async fn host_guard(State(ctx): State<Ctx>, req: Request, next: Next) -> Response {
    let ok_hosts = [format!("127.0.0.1:{}", ctx.port), format!("localhost:{}", ctx.port)];
    let host_ok = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).map(|h| ok_hosts.iter().any(|o| o == h)).unwrap_or(false);
    let origin_ok = match req.headers().get(header::ORIGIN).and_then(|h| h.to_str().ok()) {
        None => true,
        Some(o) => ok_hosts.iter().any(|h| o == format!("http://{h}")),
    };
    if !host_ok || !origin_ok {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(req).await
}

async fn static_handler(uri: Uri) -> Response {
    let mut path = uri.path().trim_start_matches('/').to_string();
    if path.is_empty() {
        path = "index.html".into();
    }
    match EditorAssets::get(&path) {
        Some(f) => Response::builder()
            .header(header::CONTENT_TYPE, util::content_type(&path))
            .header(header::CACHE_CONTROL, "no-cache")
            .body(axum::body::Body::from(f.data.into_owned()))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        None => {
            // Les icônes du client servent aussi à l'éditeur.
            if let Some(name) = path.strip_prefix("client/") {
                if let Some(f) = ClientAssets::get(name) {
                    return Response::builder()
                        .header(header::CONTENT_TYPE, util::content_type(name))
                        .body(axum::body::Body::from(f.data.into_owned()))
                        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
                }
            }
            StatusCode::NOT_FOUND.into_response()
        }
    }
}

async fn get_config(State(c): State<Ctx>) -> Json<Config> {
    Json(c.st.config_snapshot())
}

async fn put_config(State(c): State<Ctx>, Json(cfg): Json<Config>) -> Response {
    match c.st.update_config(cfg) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(errors) => (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "ok": false, "errors": errors }))).into_response(),
    }
}

async fn get_presets() -> Json<Value> {
    let list: Vec<Value> = presets::presets()
        .iter()
        .map(|p| json!({ "app": p.app, "label": p.label, "icon": p.icon, "combo": p.combo, "danger": p.danger, "cell": presets::preset_cell(p, [0, 0]) }))
        .collect();
    Json(Value::Array(list))
}

async fn get_icons() -> Json<Vec<String>> {
    let mut names: Vec<String> = ClientAssets::iter()
        .filter_map(|p| p.strip_prefix("icons/").and_then(|n| n.strip_suffix(".svg")).map(|n| n.to_string()))
        .collect();
    names.sort();
    Json(names)
}

fn list_images() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(crate::images_dir())
        .map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

async fn get_images() -> Json<Vec<String>> {
    Json(list_images())
}

#[derive(Deserialize)]
struct NameQuery {
    name: String,
}

async fn post_image(Query(q): Query<NameQuery>, headers: HeaderMap, body: Bytes) -> Response {
    let _ = headers;
    let Some(name) = crate::safe_name(&q.name) else { return (StatusCode::BAD_REQUEST, "nom invalide").into_response() };
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
        return (StatusCode::BAD_REQUEST, "formats acceptés : png, jpg").into_response();
    }
    // On vérifie que c'est bien une image, puis on la réduit : l'iPad 2 n'a que 512 Mo.
    let img = match image::load_from_memory(&body) {
        Ok(i) => i,
        Err(_) => return (StatusCode::BAD_REQUEST, "image illisible").into_response(),
    };
    let img = if img.width() > 512 || img.height() > 512 { img.thumbnail(512, 512) } else { img };
    let path = crate::images_dir().join(&name);
    let fmt = if ext == "png" { image::ImageFormat::Png } else { image::ImageFormat::Jpeg };
    let saved = if fmt == image::ImageFormat::Jpeg { image::DynamicImage::ImageRgb8(img.to_rgb8()).save_with_format(&path, fmt) } else { img.save_with_format(&path, fmt) };
    match saved {
        Ok(()) => Json(json!({ "ok": true, "name": name })).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("{e}")).into_response(),
    }
}

async fn get_info(State(c): State<Ctx>) -> Json<Value> {
    let ip = util::lan_ip().map(|i| i.to_string());
    let port = c.st.port();
    Json(json!({
        "port": port,
        "ip": ip,
        "url": ip.as_ref().map(|i| format!("http://{i}:{port}")),
        "devices": c.st.devices().iter().map(|d| json!({ "id": d.id, "name": d.name, "paired_at": d.paired_at })).collect::<Vec<_>>(),
    }))
}

pub fn router(st: Arc<AppState>, port: u16) -> Router {
    let ctx = Ctx { st, port };
    Router::new()
        .route("/api/config", get(get_config).put(put_config))
        .route("/api/presets", get(get_presets))
        .route("/api/icons", get(get_icons))
        .route("/api/images", get(get_images))
        .route("/api/images/upload", post(post_image).layer(DefaultBodyLimit::max(6 * 1024 * 1024)))
        .route("/api/info", get(get_info))
        .fallback(static_handler)
        .layer(middleware::from_fn_with_state(ctx.clone(), host_guard))
        .with_state(ctx)
}
