use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Tablette → PC.
#[derive(Debug, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ClientMsg {
    Auth { token: String },
    Pair { code: String, name: String },
    Press { id: String },
    Slider { id: String, value: f64 },
    /// Page affichée : le serveur ne pousse que les widgets visibles.
    View { page: String },
    GetState,
}

/// PC → tablette.
#[derive(Debug, Serialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ServerMsg {
    NeedAuth,
    AuthOk,
    Paired { token: String },
    Denied { reason: String },
    Config { config: Value },
    State { values: Value },
    Toast { text: String, error: bool },
}
