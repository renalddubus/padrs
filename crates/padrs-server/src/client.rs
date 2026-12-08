//! Connexion WebSocket d'une tablette : authentification, appairage, appuis et état des widgets.
use crate::pairing::PairError;
use crate::{actions, sources, AppState, Event};
use axum::extract::ws::{Message, WebSocket};
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use padrs_core::config::Action;
use padrs_core::protocol::{ClientMsg, ServerMsg};
use padrs_win::{audio, audio::Flow};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Tx = SplitSink<WebSocket, Message>;

async fn send(tx: &mut Tx, msg: &ServerMsg) -> bool {
    match serde_json::to_string(msg) {
        Ok(s) => tx.send(Message::Text(s.into())).await.is_ok(),
        Err(_) => false,
    }
}

struct Session {
    authed: bool,
    device_id: String,
    page: String,
    /// Dernier envoi par case : date et valeur sérialisée.
    sent: HashMap<String, (Instant, String)>,
    ip: IpAddr,
}

pub async fn run(socket: WebSocket, st: Arc<AppState>, ip: IpAddr) {
    let (mut tx, mut rx) = socket.split();
    let mut events = st.events.subscribe();
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    let started = Instant::now();
    let mut s = Session { authed: false, device_id: String::new(), page: "home".into(), sent: HashMap::new(), ip };
    if !send(&mut tx, &ServerMsg::NeedAuth).await {
        return;
    }
    loop {
        tokio::select! {
            msg = rx.next() => match msg {
                Some(Ok(Message::Text(t))) => {
                    if !handle(&st, &mut s, &mut tx, t.as_str()).await {
                        break;
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                _ => {}
            },
            _ = tick.tick() => {
                if !s.authed {
                    if started.elapsed() > Duration::from_secs(120) {
                        break; // connexion jamais authentifiée
                    }
                } else if !push_state(&st, &mut s, &mut tx).await {
                    break;
                }
            }
            ev = events.recv(), if s.authed => {
                match ev {
                    Ok(Event::Devices) => {
                        let still = st.devices.lock().unwrap_or_else(|e| e.into_inner()).devices.iter().any(|d| d.id == s.device_id);
                        if !still {
                            let _ = send(&mut tx, &ServerMsg::Denied { reason: "token".into() }).await;
                            break;
                        }
                    }
                    _ => {
                        s.sent.clear();
                        if !send(&mut tx, &ServerMsg::Config { config: st.client_config() }).await {
                            break;
                        }
                    }
                }
            }
        }
    }
}

/// Renvoie `false` pour fermer la connexion.
async fn handle(st: &Arc<AppState>, s: &mut Session, tx: &mut Tx, text: &str) -> bool {
    let msg: ClientMsg = match serde_json::from_str(text) {
        Ok(m) => m,
        Err(_) => return true,
    };
    if !s.authed {
        return handle_unauthed(st, s, tx, msg).await;
    }
    match msg {
        ClientMsg::Press { id } => press(st, s, tx, &id).await,
        ClientMsg::Slider { id, value } => {
            slider(st, &id, value).await;
            true
        }
        ClientMsg::View { page } => {
            if st.config.read().unwrap_or_else(|e| e.into_inner()).pages.contains_key(&page) {
                s.page = page;
                s.sent.clear();
            }
            true
        }
        ClientMsg::GetState => {
            s.sent.clear();
            true
        }
        ClientMsg::Auth { .. } | ClientMsg::Pair { .. } => true,
    }
}

async fn handle_unauthed(st: &Arc<AppState>, s: &mut Session, tx: &mut Tx, msg: ClientMsg) -> bool {
    match msg {
        ClientMsg::Auth { token } => {
            let found = st.devices.lock().unwrap_or_else(|e| e.into_inner()).check(&token).map(|d| d.id.clone());
            match found {
                Some(id) => {
                    s.authed = true;
                    s.device_id = id;
                    send(tx, &ServerMsg::AuthOk).await && send(tx, &ServerMsg::Config { config: st.client_config() }).await
                }
                None => send(tx, &ServerMsg::Denied { reason: "token".into() }).await,
            }
        }
        ClientMsg::Pair { code, name } => {
            let res = st.pairing.lock().unwrap_or_else(|e| e.into_inner()).try_pair(s.ip, code.trim());
            match res {
                Ok(()) => {
                    let date = padrs_core::devices::today();
                    let token = st.devices.lock().unwrap_or_else(|e| e.into_inner()).add(&name, date);
                    let _ = st.events.send(Event::Devices);
                    tracing::info!("appareil appairé : {name} ({})", s.ip);
                    send(tx, &ServerMsg::Paired { token }).await
                }
                Err(PairError::Blocked) => {
                    tracing::warn!("appairage bloqué pour {}", s.ip);
                    send(tx, &ServerMsg::Denied { reason: "blocked".into() }).await
                }
                Err(PairError::Wrong) => send(tx, &ServerMsg::Denied { reason: "code".into() }).await,
            }
        }
        // Sans jeton valide, seul l'appairage est accepté.
        _ => true,
    }
}

async fn press(st: &Arc<AppState>, s: &mut Session, tx: &mut Tx, id: &str) -> bool {
    let cell = st.config.read().unwrap_or_else(|e| e.into_inner()).find_cell(id).cloned();
    let Some(cell) = cell else { return true };
    let action = match cell.kind.as_str() {
        "button" => cell.action.clone(),
        "widget" if cell.widget == "now_playing" => Some(Action::Media { key: "play_pause".into() }),
        _ => None,
    };
    let Some(action) = action else { return true };
    match actions::run(action).await {
        Ok(Some(text)) => {
            if !send(tx, &ServerMsg::Toast { text, error: false }).await {
                return false;
            }
        }
        Ok(None) => {}
        Err(e) => {
            tracing::warn!("action « {id} » en échec : {e:#}");
            if !send(tx, &ServerMsg::Toast { text: format!("{e}"), error: true }).await {
                return false;
            }
        }
    }
    s.sent.clear(); // état à jour tout de suite
    true
}

async fn slider(st: &Arc<AppState>, id: &str, value: f64) {
    let cell = st.config.read().unwrap_or_else(|e| e.into_inner()).find_cell(id).cloned();
    let Some(cell) = cell else { return };
    if cell.kind != "widget" || !value.is_finite() {
        return;
    }
    let flow = match cell.widget.as_str() {
        "volume" => Flow::Output,
        "mic" => Flow::Input,
        _ => return,
    };
    let v = value.clamp(0.0, 1.0) as f32;
    let _ = tokio::task::spawn_blocking(move || audio::set_volume(flow, v)).await;
}

async fn push_state(st: &Arc<AppState>, s: &mut Session, tx: &mut Tx) -> bool {
    // On ne calcule que les cases de la page affichée.
    let cells: Vec<(String, padrs_core::config::Cell)> = {
        let cfg = st.config.read().unwrap_or_else(|e| e.into_inner());
        match cfg.pages.get(&s.page) {
            Some(p) => p.cells.iter().enumerate().map(|(i, c)| (padrs_core::config::cell_id(&s.page, i), c.clone())).collect(),
            None => vec![],
        }
    };
    let due: Vec<(String, padrs_core::config::Cell)> = cells
        .into_iter()
        .filter(|(id, cell)| s.sent.get(id).map(|(t, _)| t.elapsed() >= sources::refresh_interval(cell)).unwrap_or(true))
        .collect();
    // Toutes les cases en parallèle : une source lente ne retarde plus les autres.
    let results = futures_util::future::join_all(due.into_iter().map(|(id, cell)| async move {
        let v = sources::cell_state(st, &cell).await;
        (id, v)
    }))
    .await;
    let mut values = Map::new();
    for (id, v) in results {
        if let Some(v) = v {
            let ser = v.to_string();
            let changed = s.sent.get(&id).map(|(_, old)| *old != ser).unwrap_or(true);
            s.sent.insert(id.clone(), (Instant::now(), ser));
            if changed {
                values.insert(id, v);
            }
        } else {
            s.sent.insert(id, (Instant::now(), String::new()));
        }
    }
    if values.is_empty() {
        return true;
    }
    send(tx, &ServerMsg::State { values: Value::Object(values) }).await
}
