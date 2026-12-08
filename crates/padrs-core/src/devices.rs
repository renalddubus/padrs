use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Empreinte SHA-256 du jeton ; le jeton lui-même n'est jamais stocké.
    pub hash: String,
    pub paired_at: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct DeviceStore {
    pub devices: Vec<Device>,
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

impl DeviceStore {
    fn path() -> std::path::PathBuf {
        crate::app_dir().join("devices.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), t);
        }
    }

    /// Crée un jeton de 32 octets pour un nouvel appareil et le renvoie en clair (une seule fois).
    pub fn add(&mut self, name: &str, date: String) -> String {
        let token = hex::encode(crate::random_bytes::<32>());
        let id = hex::encode(crate::random_bytes::<4>());
        self.devices.push(Device { id, name: name.chars().take(40).collect(), hash: hash_token(&token), paired_at: date });
        self.save();
        token
    }

    pub fn check(&self, token: &str) -> Option<&Device> {
        let h = hash_token(token);
        self.devices.iter().find(|d| constant_eq(&d.hash, &h))
    }

    pub fn revoke(&mut self, id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|d| d.id != id);
        self.save();
        self.devices.len() != before
    }
}

fn constant_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Date du jour au format AAAA-MM-JJ (UTC), sans dépendance de calendrier.
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    civil_from_days((secs / 86_400) as i64)
}

fn civil_from_days(z: i64) -> String {
    // Algorithme de Howard Hinnant.
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates_civiles() {
        assert_eq!(civil_from_days(0), "1970-01-01");
        assert_eq!(civil_from_days(20_795), "2026-12-08");
        assert_eq!(civil_from_days(19_782), "2024-02-29");
    }
    #[test]
    fn jeton_et_empreinte() {
        std::env::set_var("PADRS_DIR", std::env::temp_dir().join("padrs-tests"));
        let mut s = DeviceStore::default();
        let t = s.add("iPad", "2026-12-08".into());
        assert_eq!(t.len(), 64);
        assert!(s.check(&t).is_some());
        assert!(s.check("faux").is_none());
        // Le jeton en clair n'est jamais stocké.
        assert!(s.devices.iter().all(|d| d.hash != t));
        let id = s.devices[0].id.clone();
        assert!(s.revoke(&id));
        assert!(s.check(&t).is_none());
    }
}
