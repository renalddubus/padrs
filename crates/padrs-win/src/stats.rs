//! Statistiques système : processeur, mémoire, réseau.
use std::time::Instant;
use sysinfo::{Networks, System};

#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct Stats {
    pub cpu: f32,
    pub mem: f32,
    /// Ko/s reçus et émis.
    pub down: f64,
    pub up: f64,
}

pub struct Sampler {
    sys: System,
    nets: Networks,
    last: Instant,
    cache: Stats,
}

impl Sampler {
    pub fn new() -> Self {
        let mut sys = System::new().expect("sysinfo indisponible");
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let nets = Networks::new_with_refreshed_list().expect("sysinfo reseau indisponible");
        Sampler { sys, nets, last: Instant::now(), cache: Stats::default() }
    }

    /// Valeurs rafraîchies au plus une fois par seconde, quel que soit le nombre de clients.
    pub fn sample(&mut self) -> Stats {
        let dt = self.last.elapsed().as_secs_f64();
        if dt < 1.0 {
            return self.cache;
        }
        self.last = Instant::now();
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.nets.refresh(true);
        let (mut rx, mut tx) = (0u64, 0u64);
        for (_, n) in self.nets.iter() {
            rx += n.received();
            tx += n.transmitted();
        }
        let total = self.sys.total_memory().max(1) as f32;
        self.cache = Stats {
            cpu: self.sys.global_cpu_usage(),
            mem: self.sys.used_memory() as f32 / total * 100.0,
            down: rx as f64 / 1024.0 / dt,
            up: tx as f64 / 1024.0 / dt,
        };
        self.cache
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}
