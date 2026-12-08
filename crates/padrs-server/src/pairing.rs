//! Code d'appairage à 6 chiffres : à usage unique, renouvelé toutes les 5 minutes,
//! avec limitation des essais par adresse IP.
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

pub const CODE_LIFETIME: Duration = Duration::from_secs(300);
pub const MAX_ATTEMPTS_PER_MINUTE: u32 = 5;
pub const BLOCK_DURATION: Duration = Duration::from_secs(300);

#[derive(Debug, PartialEq, Eq)]
pub enum PairError {
    Blocked,
    Wrong,
}

struct Attempts {
    count: u32,
    window_start: Instant,
    blocked_until: Option<Instant>,
}

pub struct Pairing {
    code: String,
    expires: Instant,
    attempts: HashMap<IpAddr, Attempts>,
}

fn new_code() -> String {
    // Rejet des valeurs hors plage pour éviter tout biais.
    loop {
        let b = padrs_core::random_bytes::<4>();
        let n = u32::from_le_bytes(b);
        if n < 4_000_000_000 {
            return format!("{:06}", n % 1_000_000);
        }
    }
}

fn constant_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl Pairing {
    pub fn new() -> Self {
        Pairing { code: new_code(), expires: Instant::now() + CODE_LIFETIME, attempts: HashMap::new() }
    }

    fn rotate_if_needed(&mut self) {
        if Instant::now() >= self.expires {
            self.rotate();
        }
    }

    fn rotate(&mut self) {
        self.code = new_code();
        self.expires = Instant::now() + CODE_LIFETIME;
    }

    /// Code courant et secondes restantes avant son renouvellement.
    pub fn current(&mut self) -> (String, u64) {
        self.rotate_if_needed();
        (self.code.clone(), self.expires.saturating_duration_since(Instant::now()).as_secs())
    }

    pub fn try_pair(&mut self, ip: IpAddr, code: &str) -> Result<(), PairError> {
        self.rotate_if_needed();
        let now = Instant::now();
        // Nettoyage des entrées anciennes.
        self.attempts.retain(|_, a| {
            a.blocked_until.map(|b| b > now).unwrap_or(false) || now.duration_since(a.window_start) < Duration::from_secs(60)
        });
        let a = self.attempts.entry(ip).or_insert(Attempts { count: 0, window_start: now, blocked_until: None });
        if let Some(b) = a.blocked_until {
            if b > now {
                return Err(PairError::Blocked);
            }
            a.blocked_until = None;
            a.count = 0;
            a.window_start = now;
        }
        if now.duration_since(a.window_start) >= Duration::from_secs(60) {
            a.count = 0;
            a.window_start = now;
        }
        a.count += 1;
        if a.count > MAX_ATTEMPTS_PER_MINUTE {
            a.blocked_until = Some(now + BLOCK_DURATION);
            return Err(PairError::Blocked);
        }
        if constant_eq(code, &self.code) {
            self.attempts.remove(&ip);
            self.rotate(); // usage unique
            Ok(())
        } else {
            Err(PairError::Wrong)
        }
    }

    #[cfg(test)]
    fn force_code(&mut self, c: &str) {
        self.code = c.to_string();
    }
}

impl Default for Pairing {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ip(n: u8) -> IpAddr {
        IpAddr::from([192, 168, 1, n])
    }

    #[test]
    fn le_code_a_six_chiffres() {
        let mut p = Pairing::new();
        let (c, left) = p.current();
        assert_eq!(c.len(), 6);
        assert!(c.chars().all(|x| x.is_ascii_digit()));
        assert!(left <= 300 && left >= 298);
    }

    #[test]
    fn le_code_ne_sert_qu_une_fois() {
        let mut p = Pairing::new();
        p.force_code("123456");
        assert_eq!(p.try_pair(ip(1), "123456"), Ok(()));
        // Le code a changé : le même code ne marche plus (sauf coïncidence 1/1 000 000).
        p.force_code("654321");
        assert_eq!(p.try_pair(ip(1), "123456"), Err(PairError::Wrong));
    }

    #[test]
    fn cinq_essais_par_minute_puis_blocage() {
        let mut p = Pairing::new();
        p.force_code("111111");
        for _ in 0..5 {
            assert_eq!(p.try_pair(ip(2), "000000"), Err(PairError::Wrong));
        }
        assert_eq!(p.try_pair(ip(2), "000000"), Err(PairError::Blocked));
        // Même avec le bon code, l'adresse reste bloquée.
        assert_eq!(p.try_pair(ip(2), "111111"), Err(PairError::Blocked));
        // Une autre adresse n'est pas touchée.
        assert_eq!(p.try_pair(ip(3), "111111"), Ok(()));
    }
}
