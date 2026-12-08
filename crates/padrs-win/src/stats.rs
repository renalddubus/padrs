//! Statistiques système : processeur, mémoire, réseau.
use std::time::Instant;
use sysinfo::{Disks, Networks, System};

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Stats {
    pub cpu: f32,
    pub mem: f32,
    /// Ko/s reçus et émis.
    pub down: f64,
    pub up: f64,
    /// Mémoire utilisée et totale, en Go.
    pub mem_used: f32,
    pub mem_total: f32,
    /// Disque système : pourcentage utilisé, Go libres, Go totaux.
    pub disk: f32,
    pub disk_free: f32,
    pub disk_total: f32,
    /// Tous les disques (lettre, % utilisé, Go libres, Go totaux).
    pub disks: Vec<DiskInfo>,
    /// Secondes depuis le démarrage de Windows.
    pub uptime: u64,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct DiskInfo {
    pub name: String,
    pub pct: f32,
    pub free: f32,
    pub total: f32,
}

pub struct Sampler {
    sys: System,
    nets: Networks,
    disks: Disks,
    last: Instant,
    cache: Stats,
}

impl Sampler {
    pub fn new() -> Self {
        let mut sys = System::new().expect("sysinfo indisponible");
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let nets = Networks::new_with_refreshed_list().expect("sysinfo reseau indisponible");
        let disks = Disks::new_with_refreshed_list().expect("sysinfo disques indisponible");
        Sampler { sys, nets, disks, last: Instant::now(), cache: Stats::default() }
    }

    /// Valeurs rafraîchies au plus une fois par seconde, quel que soit le nombre de clients.
    pub fn sample(&mut self) -> Stats {
        let dt = self.last.elapsed().as_secs_f64();
        if dt < 1.0 {
            return self.cache.clone();
        }
        self.last = Instant::now();
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.nets.refresh(true);
        self.disks.refresh(true);
        let (mut rx, mut tx) = (0u64, 0u64);
        for (_, n) in self.nets.iter() {
            rx += n.received();
            tx += n.transmitted();
        }
        let total = self.sys.total_memory().max(1) as f32;
        const GO: f32 = 1024.0 * 1024.0 * 1024.0;
        // Disque système (C:) sinon le premier disque listé.
        let disk = self
            .disks
            .iter()
            .find(|d| d.mount_point().to_string_lossy().to_uppercase().starts_with("C:"))
            .or_else(|| self.disks.iter().next());
        let (dt_total, dt_free) = disk.map(|d| (d.total_space() as f32, d.available_space() as f32)).unwrap_or((0.0, 0.0));
        self.cache = Stats {
            cpu: self.sys.global_cpu_usage(),
            mem: self.sys.used_memory() as f32 / total * 100.0,
            down: rx as f64 / 1024.0 / dt,
            up: tx as f64 / 1024.0 / dt,
            mem_used: self.sys.used_memory() as f32 / GO,
            mem_total: total / GO,
            disk: if dt_total > 0.0 { (dt_total - dt_free) / dt_total * 100.0 } else { 0.0 },
            disk_free: dt_free / GO,
            disk_total: dt_total / GO,
            disks: self
                .disks
                .iter()
                .filter(|d| d.total_space() > 0)
                .map(|d| {
                    let (t, f) = (d.total_space() as f32, d.available_space() as f32);
                    let mp = d.mount_point().to_string_lossy().to_string();
                    DiskInfo { name: mp.trim_end_matches('\\').to_string(), pct: (t - f) / t * 100.0, free: f / GO, total: t / GO }
                })
                .collect(),
            uptime: System::uptime().unwrap_or(0),
        };
        self.cache.clone()
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}
