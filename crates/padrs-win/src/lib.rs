//! Tout ce qui touche à Windows : actions et sources de widgets.
//! Ce crate est le seul à dépendre de l'API Windows ; le reste du projet reste portable.

pub mod audio;
pub mod battery;
pub mod icons;
pub mod keys;
pub mod media;
pub mod stats;
pub mod system;

use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// Initialise COM (multithread) une seule fois par fil d'exécution.
pub(crate) fn com() {
    thread_local! {
        static INIT: () = unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); };
    }
    INIT.with(|_| {});
}

/// Lance un processus sans fenêtre console et attend sa sortie standard.
pub(crate) fn run_hidden(program: &str, args: &[&str]) -> std::io::Result<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(program).args(args).creation_flags(0x0800_0000).output()?;
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}
