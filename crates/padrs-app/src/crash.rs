//! Journal de plantage : en cas de violation d'accès, on écrit l'adresse et une trace dans
//! `%APPDATA%\Padrs\logs\crash.txt`, ce qui permet de diagnostiquer un arrêt silencieux.
use windows::Win32::Foundation::EXCEPTION_ACCESS_VIOLATION;
use windows::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS};

const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

unsafe extern "system" fn handler(info: *mut EXCEPTION_POINTERS) -> i32 {
    unsafe {
        if info.is_null() || (*info).ExceptionRecord.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let rec = &*(*info).ExceptionRecord;
        if rec.ExceptionCode == EXCEPTION_ACCESS_VIOLATION {
            let text = format!(
                "violation d'accès à l'adresse {:p} (infos {:?}), thread {:?}\n{}\n",
                rec.ExceptionAddress,
                &rec.ExceptionInformation[..2],
                std::thread::current().name(),
                std::backtrace::Backtrace::force_capture()
            );
            let _ = std::fs::write(padrs_core::app_dir().join("logs").join("crash.txt"), text);
        }
    }
    EXCEPTION_CONTINUE_SEARCH
}

pub fn install() {
    unsafe {
        AddVectoredExceptionHandler(1, Some(handler));
    }
}
