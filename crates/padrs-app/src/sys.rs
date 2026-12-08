//! Outils système propres à l'application : instance unique, droits, pare-feu, démarrage.
use anyhow::{anyhow, Result};
use std::os::windows::process::CommandExt;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Vrai si c'est la seule instance de Padrs pour cet utilisateur.
pub fn single_instance() -> bool {
    unsafe {
        match CreateMutexW(None, true, w!("Local\\Padrs-instance-unique")) {
            Ok(handle) => {
                let already = GetLastError() == ERROR_ALREADY_EXISTS;
                let _ = handle; // HANDLE est Copy et n'a pas de Drop : le verrou vit autant que le processus
                !already
            }
            Err(_) => true,
        }
    }
}

pub fn exe_path() -> std::path::PathBuf {
    std::env::current_exe().unwrap_or_else(|_| "padrs.exe".into())
}

/// Relance Padrs avec les droits d'administrateur (invite UAC). Renvoie `true` si le lancement a démarré.
pub fn relaunch_elevated() -> bool {
    let exe = wide(&exe_path().to_string_lossy());
    let args = wide("--allow-multiple");
    let r = unsafe { ShellExecuteW(None, w!("runas"), PCWSTR(exe.as_ptr()), PCWSTR(args.as_ptr()), None, SW_SHOWNORMAL) };
    r.0 as isize > 32
}

/// Vrai si une règle de pare-feu « Padrs » existe déjà.
pub fn firewall_rule_exists() -> bool {
    std::process::Command::new("netsh")
        .args(["advfirewall", "firewall", "show", "rule", "name=Padrs"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(true) // dans le doute, on ne harcèle pas l'utilisateur
}

/// Ajoute la règle entrante pour le profil Privé uniquement (invite UAC).
pub fn add_firewall_rule(port: u16) -> Result<()> {
    let exe = exe_path();
    let params = wide(&format!(
        "advfirewall firewall add rule name=Padrs dir=in action=allow program=\"{}\" profile=private protocol=TCP localport={}",
        exe.display(),
        port
    ));
    let r = unsafe { ShellExecuteW(None, w!("runas"), w!("netsh.exe"), PCWSTR(params.as_ptr()), None, SW_HIDE) };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(anyhow!("règle de pare-feu non ajoutée (invite refusée ?)"))
    }
}

fn autolaunch() -> Result<auto_launch::AutoLaunch> {
    let exe = exe_path();
    auto_launch::AutoLaunchBuilder::new()
        .set_app_name("Padrs")
        .set_app_path(&exe.to_string_lossy())
        .build()
        .map_err(|e| anyhow!("démarrage automatique indisponible : {e}"))
}

pub fn autostart_enabled() -> bool {
    autolaunch().and_then(|a| a.is_enabled().map_err(|e| anyhow!("{e}"))).unwrap_or(false)
}

pub fn set_autostart(on: bool) -> Result<()> {
    let a = autolaunch()?;
    if on { a.enable() } else { a.disable() }.map_err(|e| anyhow!("{e}"))
}
