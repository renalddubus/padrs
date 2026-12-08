//! Icône de la zone de notification et fenêtre du menu (page HTML dans une WebView2).
use crate::sys;
use anyhow::{anyhow, Result};
use padrs_server::AppState;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::WindowBuilder;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::WebViewBuilder;

enum Ev {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    Ipc(String),
    Tick,
}

const WIN_W: f64 = 360.0;
const WIN_H: f64 = 640.0;

fn inline_svg(svg: &str) -> String {
    svg.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn flyout_html() -> String {
    let mut html = include_str!("flyout.html").to_string();
    let icons: [(&str, &str); 7] = [
        ("pencil", include_str!("../../../client/icons/pencil.svg")),
        ("power", include_str!("../../../client/icons/power.svg")),
        ("shield", include_str!("../../../client/icons/shield.svg")),
        ("shield-check", include_str!("../../../client/icons/shield-check.svg")),
        ("file-text", include_str!("../../../client/icons/file-text.svg")),
        ("logout", include_str!("../../../client/icons/logout.svg")),
        ("device-tablet", include_str!("../../../client/icons/device-tablet.svg")),
    ];
    for (name, svg) in icons {
        html = html.replace(&format!("{{{{{name}}}}}"), &inline_svg(svg));
    }
    html
}

/// Icône 32×32 : un carré sombre avec quatre points, dont un orange.
fn tray_icon_image() -> Result<Icon> {
    let n = 32usize;
    let mut px = vec![0u8; n * n * 4];
    let dots = [(10.5, 10.5, [245u8, 167, 66]), (21.5, 10.5, [241, 239, 233]), (10.5, 21.5, [241, 239, 233]), (21.5, 21.5, [241, 239, 233])];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Carré arrondi de rayon 7.
            let (cx, cy) = ((fx - 16.0).abs() - 9.0, (fy - 16.0).abs() - 9.0);
            let d = (cx.max(0.0).powi(2) + cy.max(0.0).powi(2)).sqrt() + cx.max(cy).min(0.0) - 7.0;
            let mut c = [0u8; 4];
            if d < 0.5 {
                c = [23, 24, 28, (255.0 * (0.5 - d).clamp(0.0, 1.0)) as u8];
                for (dx, dy, col) in dots {
                    let r = ((fx - dx as f32).powi(2) + (fy - dy as f32).powi(2)).sqrt();
                    let a = (3.6 - r).clamp(0.0, 1.0);
                    if a > 0.0 {
                        for k in 0..3 {
                            c[k] = (c[k] as f32 * (1.0 - a) + col[k] as f32 * a) as u8;
                        }
                    }
                }
            }
            px[(y * n + x) * 4..(y * n + x) * 4 + 4].copy_from_slice(&c);
        }
    }
    Icon::from_rgba(px, n as u32, n as u32).map_err(|e| anyhow!("icône : {e}"))
}

fn qr_svg(url: &str) -> String {
    use qrcode::render::svg;
    match qrcode::QrCode::new(url.as_bytes()) {
        Ok(code) => {
            let s = code.render::<svg::Color>().quiet_zone(false).min_dimensions(120, 120).dark_color(svg::Color("#1b1e26")).light_color(svg::Color("#ebe9e3")).build();
            s.find("<svg").map(|i| s[i..].to_string()).unwrap_or_default()
        }
        Err(_) => String::new(),
    }
}

struct Ctx {
    state: Arc<AppState>,
    online: Arc<AtomicBool>,
    firewall_missing: bool,
    qr_url: String,
    qr: String,
}

impl Ctx {
    fn snapshot(&mut self) -> serde_json::Value {
        let (code, left) = self.state.pairing_code();
        let cfg = self.state.config_snapshot();
        let port = cfg.settings.port;
        let url = padrs_server::util::lan_ip().map(|ip| format!("http://{ip}:{port}"));
        if let Some(u) = &url {
            if *u != self.qr_url {
                self.qr = qr_svg(u);
                self.qr_url = u.clone();
            }
        }
        let devices: Vec<_> = self.state.devices().iter().map(|d| json!({ "id": d.id, "name": d.name, "date": d.paired_at })).collect();
        json!({
            "online": self.online.load(Ordering::SeqCst),
            "host": format!("padrs.local:{port}"),
            "code": code,
            "left": left,
            "total": 300,
            "url": url,
            "qr": self.qr,
            "devices": devices,
            "autostart": sys::autostart_enabled(),
            "admin": cfg.settings.run_as_admin,
            "admin_pending": cfg.settings.run_as_admin != padrs_win::system::is_elevated(),
            "firewall_missing": self.firewall_missing,
        })
    }
}

pub fn run(state: Arc<AppState>, online: Arc<AtomicBool>, show_menu: bool) -> Result<()> {
    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    {
        let p = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |e| {
            let _ = p.send_event(Ev::Tray(e));
        }));
        let p = proxy.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let _ = p.send_event(Ev::Menu(e));
        })));
        let p = proxy.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(1000));
            if p.send_event(Ev::Tick).is_err() {
                break;
            }
        });
    }

    // Menu natif (clic droit) : secours si la fenêtre du menu ne s'affiche pas.
    let menu = Menu::new();
    let open_item = MenuItem::new("Ouvrir Padrs", true, None);
    let editor_item = MenuItem::new("Ouvrir l’éditeur de configuration", true, None);
    let quit_item = MenuItem::new("Quitter Padrs", true, None);
    menu.append_items(&[&open_item, &editor_item, &PredefinedMenuItem::separator(), &quit_item])?;
    let (open_id, editor_id, quit_id) = (open_item.id().clone(), editor_item.id().clone(), quit_item.id().clone());

    let _tray = TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip("Padrs").with_icon(tray_icon_image()?).build()?;

    let window = WindowBuilder::new()
        .with_decorations(false)
        .with_transparent(true)
        .with_visible(false)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_skip_taskbar(true)
        .with_title("Padrs")
        .with_inner_size(LogicalSize::new(WIN_W, WIN_H))
        .build(&event_loop)?;
    window.set_undecorated_shadow(true);

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_transparent(true)
        .with_html(flyout_html())
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(Ev::Ipc(req.body().to_string()));
        })
        .build(&window)?;

    let mut ctx = Ctx { state: Arc::clone(&state), online, firewall_missing: false, qr_url: String::new(), qr: String::new() };
    let mut hidden_at = Instant::now() - Duration::from_secs(10);
    let mut visible = false;
    if show_menu {
        ctx.firewall_missing = !sys::firewall_rule_exists();
        show_center(&window);
        visible = true;
        let js = format!("window.update({})", ctx.snapshot());
        let _ = webview.evaluate_script(&js);
    }

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let push = |ctx: &mut Ctx| {
            let js = format!("window.update({})", ctx.snapshot());
            let _ = webview.evaluate_script(&js);
        };
        match event {
            Event::WindowEvent { event: WindowEvent::Focused(false), .. } => {
                if visible {
                    window.set_visible(false);
                    visible = false;
                    hidden_at = Instant::now();
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                window.set_visible(false);
                visible = false;
            }
            Event::UserEvent(Ev::Tick) => {
                if visible {
                    push(&mut ctx);
                }
            }
            Event::UserEvent(Ev::Tray(TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. })) => {
                // Un clic sur l'icône pendant que le menu est ouvert l'a déjà fait perdre le focus.
                if visible || hidden_at.elapsed() < Duration::from_millis(300) {
                    window.set_visible(false);
                    visible = false;
                } else {
                    ctx.firewall_missing = !sys::firewall_rule_exists();
                    show_near(&window, rect.position.x, rect.position.y, rect.size.width as f64, rect.size.height as f64);
                    visible = true;
                    push(&mut ctx);
                }
            }
            Event::UserEvent(Ev::Menu(e)) => {
                if e.id == quit_id {
                    *flow = ControlFlow::Exit;
                } else if e.id == editor_id {
                    open_editor(&state);
                } else if e.id == open_id {
                    ctx.firewall_missing = !sys::firewall_rule_exists();
                    show_center(&window);
                    visible = true;
                    push(&mut ctx);
                }
            }
            Event::UserEvent(Ev::Ipc(msg)) => {
                match msg.as_str() {
                    "ready" => push(&mut ctx),
                    "hide" => {
                        window.set_visible(false);
                        visible = false;
                    }
                    "quit" => *flow = ControlFlow::Exit,
                    "editor" => open_editor(&state),
                    "logs" => {
                        let _ = open::that_detached(padrs_core::app_dir().join("logs"));
                    }
                    "autostart" => {
                        if let Err(e) = sys::set_autostart(!sys::autostart_enabled()) {
                            tracing::warn!("{e:#}");
                        }
                    }
                    "admin" => {
                        let mut cfg = state.config_snapshot();
                        cfg.settings.run_as_admin = !cfg.settings.run_as_admin;
                        if let Err(e) = state.update_config(cfg) {
                            tracing::warn!("configuration refusée : {e:?}");
                        }
                    }
                    "firewall" => match sys::add_firewall_rule(state.port()) {
                        Ok(()) => {
                            // L'invite UAC est asynchrone : on revérifie un peu plus tard.
                            std::thread::sleep(Duration::from_millis(1500));
                            ctx.firewall_missing = !sys::firewall_rule_exists();
                        }
                        Err(e) => tracing::warn!("{e:#}"),
                    },
                    other => {
                        if let Some(id) = other.strip_prefix("revoke:") {
                            state.revoke_device(id);
                        }
                    }
                }
                if visible {
                    push(&mut ctx);
                }
            }
            _ => {}
        }
    });
}

fn open_editor(state: &Arc<AppState>) {
    let _ = open::that_detached(format!("http://127.0.0.1:{}/", state.port() + 1));
}

/// Place la fenêtre au-dessus (ou au-dessous) de l'icône, sans sortir de l'écran.
fn show_near(window: &tao::window::Window, ix: f64, iy: f64, iw: f64, ih: f64) {
    let size = window.outer_size();
    let (w, h) = (size.width as f64, size.height as f64);
    let mon = window
        .available_monitors()
        .find(|m| {
            let (p, s) = (m.position(), m.size());
            ix >= p.x as f64 && ix < p.x as f64 + s.width as f64 && iy >= p.y as f64 && iy < p.y as f64 + s.height as f64
        })
        .or_else(|| window.primary_monitor());
    let (mx, my, mw, mh) = match &mon {
        Some(m) => (m.position().x as f64, m.position().y as f64, m.size().width as f64, m.size().height as f64),
        None => (0.0, 0.0, 1920.0, 1080.0),
    };
    let gap = 12.0;
    let mut x = ix + iw / 2.0 - w / 2.0;
    x = x.max(mx + gap).min(mx + mw - w - gap);
    let y = if iy > my + mh / 2.0 { iy - h - gap } else { iy + ih + gap };
    let y = y.max(my + gap).min(my + mh - h - gap);
    window.set_outer_position(PhysicalPosition::new(x, y));
    window.set_visible(true);
    window.set_focus();
}

fn show_center(window: &tao::window::Window) {
    if let Some(m) = window.primary_monitor() {
        let size = window.outer_size();
        let x = m.position().x as f64 + (m.size().width as f64 - size.width as f64) / 2.0;
        let y = m.position().y as f64 + (m.size().height as f64 - size.height as f64) / 2.0;
        window.set_outer_position(PhysicalPosition::new(x, y));
    }
    window.set_visible(true);
    window.set_focus();
}
