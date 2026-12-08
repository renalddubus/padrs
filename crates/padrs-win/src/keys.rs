//! Clavier simulé avec SendInput : touches multimédia, raccourcis et saisie de texte.
use anyhow::{anyhow, Result};
use std::mem::size_of;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn vk_from_name(name: &str) -> Option<u16> {
    let n = name.trim().to_lowercase();
    let v = match n.as_str() {
        "ctrl" | "control" => 0x11,
        "shift" | "maj" => 0x10,
        "alt" => 0x12,
        "win" | "meta" | "cmd" | "super" => 0x5B,
        "space" | "espace" => 0x20,
        "enter" | "return" | "entree" => 0x0D,
        "tab" => 0x09,
        "esc" | "escape" => 0x1B,
        "backspace" => 0x08,
        "delete" | "del" | "suppr" => 0x2E,
        "insert" | "ins" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "printscreen" | "prtsc" => 0x2C,
        "play_pause" | "playpause" => 0xB3,
        "next" | "nexttrack" => 0xB0,
        "prev" | "prevtrack" => 0xB1,
        "stop" => 0xB2,
        "volumeup" => 0xAF,
        "volumedown" => 0xAE,
        "volumemute" => 0xAD,
        "plus" => 0xBB,
        "minus" => 0xBD,
        "comma" => 0xBC,
        "period" => 0xBE,
        _ => {
            let c: Vec<char> = n.chars().collect();
            if c.len() == 1 && c[0].is_ascii_alphabetic() {
                c[0].to_ascii_uppercase() as u16
            } else if c.len() == 1 && c[0].is_ascii_digit() {
                c[0] as u16
            } else if n.starts_with('f') && n.len() <= 3 {
                match n[1..].parse::<u16>() {
                    Ok(k) if (1..=24).contains(&k) => 0x6F + k,
                    _ => return None,
                }
            } else {
                return None;
            }
        }
    };
    Some(v)
}

fn is_extended(vk: u16) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x2C | 0xAD..=0xB3)
}

fn key_input(vk: u16, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if is_extended(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

fn send(inputs: &[INPUT]) -> Result<()> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(anyhow!("SendInput a envoyé {sent} événements sur {} (fenêtre en administrateur ?)", inputs.len()));
    }
    Ok(())
}

/// Combinaison du type « ctrl+shift+m ».
pub fn send_combo(combo: &str) -> Result<()> {
    let mut vks = vec![];
    for part in combo.split('+') {
        vks.push(vk_from_name(part).ok_or_else(|| anyhow!("touche inconnue : « {part} »"))?);
    }
    let mut inputs: Vec<INPUT> = vks.iter().map(|&v| key_input(v, false)).collect();
    inputs.extend(vks.iter().rev().map(|&v| key_input(v, true)));
    send(&inputs)
}

/// Touche multimédia : play_pause, next, prev, stop.
pub fn media_key(key: &str) -> Result<()> {
    match key {
        "play_pause" | "next" | "prev" | "stop" => send_combo(key),
        other => Err(anyhow!("touche multimédia inconnue : {other}")),
    }
}

/// Saisie de texte (Unicode) dans la fenêtre active.
pub fn type_text(text: &str) -> Result<()> {
    let mut inputs = vec![];
    for unit in text.encode_utf16() {
        for up in [false, true] {
            let mut flags = KEYEVENTF_UNICODE;
            if up {
                flags |= KEYEVENTF_KEYUP;
            }
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
            });
        }
    }
    send(&inputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn noms_de_touches() {
        assert_eq!(vk_from_name("ctrl"), Some(0x11));
        assert_eq!(vk_from_name("M"), Some(0x4D));
        assert_eq!(vk_from_name("f5"), Some(0x74));
        assert_eq!(vk_from_name("5"), Some(0x35));
        assert_eq!(vk_from_name("inconnue"), None);
    }
}
