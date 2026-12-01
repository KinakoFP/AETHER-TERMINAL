//! Lancement avec Windows : valeur « Aether Terminal » dans
//! `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run` (sans droits admin,
//! même mécanisme que Yozora). Sans effet hors Windows.

#[cfg(windows)]
pub fn set(on: bool) -> Result<(), String> {
    use winreg::{enums::*, RegKey};
    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "Aether Terminal";

    let run = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(RUN_KEY)
        .map_err(|e| e.to_string())?
        .0;
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // L'argument permet d'appliquer [startup] only_at_boot (lancement avec Windows).
        let cmd = format!("\"{}\" {}", exe.display(), crate::startup::AUTOSTART_ARG);
        // Évite une écriture inutile à chaque rechargement.
        if run.get_value::<String, _>(VALUE).map(|v| v == cmd).unwrap_or(false) {
            return Ok(());
        }
        run.set_value(VALUE, &cmd).map_err(|e| e.to_string())
    } else {
        match run.delete_value(VALUE) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

#[cfg(not(windows))]
pub fn set(_on: bool) -> Result<(), String> {
    Ok(())
}
