//! Actions système : verrouillage, alimentation, écran, anti-veille, thème sombre, ouverture, capture.
use anyhow::{anyhow, Result};
use std::sync::{mpsc, Mutex};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn lock() -> Result<()> {
    unsafe { windows::Win32::System::Shutdown::LockWorkStation()? };
    Ok(())
}

pub fn sleep() -> Result<()> {
    // Hibernation désactivée : on veut une vraie mise en veille.
    let ok = unsafe { SetSuspendState(0, 0, 0) } != 0;
    if ok { Ok(()) } else { Err(anyhow!("mise en veille refusée")) }
}

pub fn shutdown() -> Result<()> {
    crate::run_hidden("shutdown.exe", &["/s", "/t", "0"])?;
    Ok(())
}

pub fn restart() -> Result<()> {
    crate::run_hidden("shutdown.exe", &["/r", "/t", "0"])?;
    Ok(())
}

pub fn screen_off() -> Result<()> {
    // SC_MONITORPOWER = 0xF170 ; 2 = éteindre. PostMessage pour ne pas bloquer.
    unsafe { PostMessageW(Some(HWND(0xFFFF as *mut _)), WM_SYSCOMMAND, WPARAM(0xF170), LPARAM(2))? };
    Ok(())
}

/// Ouvre un fichier, une application ou une URL.
pub fn open_target(target: &str) -> Result<()> {
    open::that_detached(target).map_err(|e| anyhow!("ouverture impossible : {e}"))
}

pub fn run_script(command: &str) -> Result<()> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", command])
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| anyhow!("script impossible à lancer : {e}"))?;
    Ok(())
}

// --- Anti-veille : SetThreadExecutionState vaut par fil, il faut donc un fil dédié. ---
static KEEP_AWAKE: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);

pub fn keep_awake_enabled() -> bool {
    KEEP_AWAKE.lock().map(|g| g.is_some()).unwrap_or(false)
}

pub fn keep_awake_toggle() -> bool {
    let mut guard = KEEP_AWAKE.lock().unwrap();
    if guard.take().is_some() {
        return false; // l'expéditeur est détruit, le fil se termine
    }
    let (tx, rx) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        let _ = rx.recv(); // bloque jusqu'à la fermeture du canal
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    });
    *guard = Some(tx);
    true
}

// --- Thème sombre : clés du registre, puis diffusion de WM_SETTINGCHANGE. ---
const PERSONALIZE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

fn read_dword(name: PCWSTR) -> Option<u32> {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PERSONALIZE, None, KEY_READ, &mut key).is_err() {
            return None;
        }
        let mut data = 0u32;
        let mut size = 4u32;
        let r = RegQueryValueExW(key, name, None, None, Some(&mut data as *mut u32 as *mut u8), Some(&mut size));
        let _ = RegCloseKey(key);
        if r.is_ok() { Some(data) } else { None }
    }
}

fn write_dword(name: PCWSTR, value: u32) -> Result<()> {
    unsafe {
        let mut key = HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, PERSONALIZE, None, KEY_WRITE, &mut key).ok()?;
        let bytes = value.to_le_bytes();
        let r = RegSetValueExW(key, name, None, REG_DWORD, Some(&bytes));
        let _ = RegCloseKey(key);
        r.ok()?;
    }
    Ok(())
}

pub fn dark_mode_enabled() -> bool {
    read_dword(w!("AppsUseLightTheme")).map(|v| v == 0).unwrap_or(false)
}

/// Bascule le thème sombre et renvoie le nouvel état.
pub fn dark_mode_toggle() -> Result<bool> {
    let dark = !dark_mode_enabled();
    let v = if dark { 0 } else { 1 };
    write_dword(w!("AppsUseLightTheme"), v)?;
    write_dword(w!("SystemUsesLightTheme"), v)?;
    let mut res = 0usize;
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            2000,
            Some(&mut res),
        );
    }
    Ok(dark)
}

/// Capture de l'écran principal enregistrée dans Images\Padrs. Renvoie le chemin du fichier.
pub fn screenshot() -> Result<String> {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        if w <= 0 || h <= 0 {
            return Err(anyhow!("écran introuvable"));
        }
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let blit = BitBlt(mem, 0, 0, w, h, Some(screen), 0, 0, SRCCOPY);
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h; // image à l'endroit
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut px = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(mem, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        blit?;
        if lines == 0 {
            return Err(anyhow!("lecture des pixels impossible"));
        }
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2); // BGRA → RGBA
            p[3] = 255;
        }
        let img = image::RgbaImage::from_raw(w as u32, h as u32, px).ok_or_else(|| anyhow!("image invalide"))?;
        let dir = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default().join("Pictures").join("Padrs");
        std::fs::create_dir_all(&dir)?;
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
        let path = dir.join(format!("capture-{secs}.png"));
        img.save(&path)?;
        Ok(path.to_string_lossy().to_string())
    }
}

/// Vrai si le processus tourne avec les droits d'administrateur.
pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Security::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(token, TokenElevation, Some(&mut elev as *mut _ as *mut _), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(token);
        ok && elev.TokenIsElevated != 0
    }
}

