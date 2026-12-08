//! Audio : volume, micro, VU-mètre et changement de sortie (Core Audio).
#![allow(non_snake_case)] // les noms des méthodes COM suivent la convention Windows
use anyhow::{anyhow, Result};
use windows::core::{interface, IUnknown, Interface, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Output,
    Input,
}

impl Flow {
    fn data_flow(self) -> EDataFlow {
        match self {
            Flow::Output => eRender,
            Flow::Input => eCapture,
        }
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    crate::com();
    Ok(unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? })
}

fn default_device(flow: Flow) -> Result<IMMDevice> {
    Ok(unsafe { enumerator()?.GetDefaultAudioEndpoint(flow.data_flow(), eConsole)? })
}

fn endpoint(flow: Flow) -> Result<IAudioEndpointVolume> {
    let dev = default_device(flow)?;
    Ok(unsafe { dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)? })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct VolumeState {
    pub value: f32,
    pub muted: bool,
}

pub fn get(flow: Flow) -> Result<VolumeState> {
    let ep = endpoint(flow)?;
    unsafe { Ok(VolumeState { value: ep.GetMasterVolumeLevelScalar()?, muted: ep.GetMute()?.as_bool() }) }
}

pub fn set_volume(flow: Flow, value: f32) -> Result<()> {
    let ep = endpoint(flow)?;
    unsafe { ep.SetMasterVolumeLevelScalar(value.clamp(0.0, 1.0), std::ptr::null())? };
    Ok(())
}

pub fn step_volume(flow: Flow, delta_percent: i32) -> Result<()> {
    let ep = endpoint(flow)?;
    unsafe {
        let v = ep.GetMasterVolumeLevelScalar()? + delta_percent as f32 / 100.0;
        ep.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null())?;
        if delta_percent > 0 {
            ep.SetMute(false, std::ptr::null())?;
        }
    }
    Ok(())
}

/// Bascule le mutisme et renvoie le nouvel état.
pub fn toggle_mute(flow: Flow) -> Result<bool> {
    let ep = endpoint(flow)?;
    unsafe {
        let now = !ep.GetMute()?.as_bool();
        ep.SetMute(now, std::ptr::null())?;
        Ok(now)
    }
}

/// Crête du signal de sortie (0.0 – 1.0) pour le VU-mètre.
pub fn peak() -> Result<f32> {
    let dev = default_device(Flow::Output)?;
    let meter = unsafe { dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)? };
    Ok(unsafe { meter.GetPeakValue()? })
}

fn friendly_name(dev: &IMMDevice) -> String {
    unsafe {
        let store = match dev.OpenPropertyStore(STGM_READ) {
            Ok(s) => s,
            Err(_) => return String::new(),
        };
        let key: PROPERTYKEY = PKEY_Device_FriendlyName;
        match store.GetValue(&key) {
            Ok(pv) => match PropVariantToStringAlloc(&pv as *const _) {
                Ok(p) => {
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                }
                Err(_) => String::new(),
            },
            Err(_) => String::new(),
        }
    }
}

fn device_id(dev: &IMMDevice) -> Result<String> {
    unsafe {
        let p: PWSTR = dev.GetId()?;
        let s = p.to_string()?;
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(s)
    }
}

pub fn default_output_name() -> String {
    let full = default_device(Flow::Output).map(|d| friendly_name(&d)).unwrap_or_default();
    short_name(&full)
}

/// « Haut-parleurs (Realtek Audio) » → « Haut-parleurs » : plus lisible sur la tablette.
fn short_name(full: &str) -> String {
    match full.find(" (") {
        Some(i) if i > 0 => full[..i].to_string(),
        _ => full.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::short_name;
    #[test]
    fn noms_courts() {
        assert_eq!(short_name("Haut-parleurs (Realtek Audio)"), "Haut-parleurs");
        assert_eq!(short_name("Casque"), "Casque");
        assert_eq!(short_name(""), "");
    }
}

/// Sorties actives : (identifiant, nom).
pub fn outputs() -> Result<Vec<(String, String)>> {
    let en = enumerator()?;
    let col = unsafe { en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)? };
    let n = unsafe { col.GetCount()? };
    let mut out = vec![];
    for i in 0..n {
        let dev = unsafe { col.Item(i)? };
        out.push((device_id(&dev)?, friendly_name(&dev)));
    }
    Ok(out)
}

// --- Interface COM non documentée : IPolicyConfig (changement de sortie par défaut). ---
// Le code est isolé ici : si une mise à jour de Windows la casse, seul ce module est touché.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn GetMixFormat(&self, device: PCWSTR, format: *mut *mut core::ffi::c_void) -> HRESULT;
    unsafe fn GetDeviceFormat(&self, device: PCWSTR, default: i32, format: *mut *mut core::ffi::c_void) -> HRESULT;
    unsafe fn ResetDeviceFormat(&self, device: PCWSTR) -> HRESULT;
    unsafe fn SetDeviceFormat(&self, device: PCWSTR, endpoint: *mut core::ffi::c_void, mix: *mut core::ffi::c_void) -> HRESULT;
    unsafe fn GetProcessingPeriod(&self, device: PCWSTR, default: i32, a: *mut i64, b: *mut i64) -> HRESULT;
    unsafe fn SetProcessingPeriod(&self, device: PCWSTR, period: *mut i64) -> HRESULT;
    unsafe fn GetShareMode(&self, device: PCWSTR, mode: *mut core::ffi::c_void) -> HRESULT;
    unsafe fn SetShareMode(&self, device: PCWSTR, mode: *mut core::ffi::c_void) -> HRESULT;
    unsafe fn GetPropertyValue(&self, device: PCWSTR, fx: i32, key: *const PROPERTYKEY, value: *mut core::ffi::c_void) -> HRESULT;
    unsafe fn SetPropertyValue(&self, device: PCWSTR, fx: i32, key: *const PROPERTYKEY, value: *mut core::ffi::c_void) -> HRESULT;
    unsafe fn SetDefaultEndpoint(&self, device: PCWSTR, role: i32) -> HRESULT;
    unsafe fn SetEndpointVisibility(&self, device: PCWSTR, visible: i32) -> HRESULT;
}

const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn set_default_output(id: &str) -> Result<()> {
    crate::com();
    let policy: IPolicyConfig = unsafe { CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)? };
    let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
    for role in [0, 1, 2] {
        // 0 = console, 1 = multimédia, 2 = communications
        unsafe { policy.SetDefaultEndpoint(PCWSTR(wide.as_ptr()), role).ok()? };
    }
    Ok(())
}

/// Passe à la sortie audio suivante et renvoie son nom.
/// Repli si l'interface non documentée ne répond plus : ouvre les paramètres Son.
pub fn cycle_output() -> Result<String> {
    let list = outputs()?;
    if list.is_empty() {
        return Err(anyhow!("aucune sortie audio active"));
    }
    let cur = device_id(&default_device(Flow::Output)?)?;
    let idx = list.iter().position(|(id, _)| *id == cur).unwrap_or(0);
    let (next_id, next_name) = &list[(idx + 1) % list.len()];
    match set_default_output(next_id) {
        Ok(()) => Ok(short_name(next_name)),
        Err(e) => {
            tracing::warn!("IPolicyConfig indisponible ({e}), ouverture des paramètres Son");
            let _ = open::that_detached("ms-settings:sound");
            Err(anyhow!("changement de sortie impossible, paramètres Son ouverts"))
        }
    }
}

#[allow(dead_code)]
fn _assert_interface() {
    let _ = IPolicyConfig::IID;
}

