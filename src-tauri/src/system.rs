//! Things only the operating system can do.

use std::path::Path;

/// Keeps the computer from falling asleep. Windows ties this to the calling
/// thread, so it is always called from the same one.
pub fn keep_awake(on: bool) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
        SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
    }
    #[cfg(not(windows))]
    let _ = on;
}

/// The value name matches the product name: the uninstaller removes it.
#[cfg(windows)]
pub fn set_autostart(on: bool) -> std::io::Result<()> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (run, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    if on {
        run.set_value("DROPPER", &format!("\"{}\" --hidden", std::env::current_exe()?.display()))
    } else {
        match run.delete_value("DROPPER") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

#[cfg(not(windows))]
pub fn set_autostart(_: bool) -> std::io::Result<()> {
    Ok(())
}

/// Marks a received program as coming from outside, the way browsers do, so
/// Windows checks it before the first run.
pub fn mark_from_web(file: &Path) {
    #[cfg(windows)]
    {
        let mut stream = file.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let _ = std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    #[cfg(not(windows))]
    let _ = file;
}

/// A folder is good for receiving when a file can be put into it.
pub fn can_write(folder: &Path) -> bool {
    let probe = folder.join(format!(".kraplia-{}", std::process::id()));
    let good = std::fs::create_dir_all(folder).is_ok() && std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    good
}
