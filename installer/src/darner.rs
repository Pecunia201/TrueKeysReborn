//! Darner has truekeys built in, so nothing goes into the game's folder there: the add-on goes into
//! `mods` in Darner's own folder, where Darner loads it from, and the bindings beside it.

use std::path::{Path, PathBuf};

use crate::{core, hash, payload};

/// Darner's own folder: `%LOCALAPPDATA%\darner`, or where `DARNER_DATA_DIR` says.
pub fn folder() -> Result<PathBuf, String> {
    if let Some(d) = std::env::var_os("DARNER_DATA_DIR").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(d));
    }
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("darner")).ok_or_else(|| "Darner runs on Windows only".into())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// Darner hasn't run on this PC.
    NoDarner,
    NotInstalled,
    Installed { current: bool },
}

pub fn state(dir: &Path) -> State {
    if !dir.is_dir() {
        return State::NoDarner;
    }
    match std::fs::read(dir.join("mods").join(payload::ADDON_FILE)) {
        Ok(dll) => State::Installed { current: hash::bytes(&dll).is_ok_and(|h| h == payload::ADDON_SHA256) },
        Err(_) => State::NotInstalled,
    }
}

pub fn install(dir: &Path, log: &mut Vec<String>) -> Result<(), String> {
    if state(dir) == State::NoDarner {
        return Err(format!("{} isn't there. Start the game with Darner once, close it, and try again", dir.display()));
    }
    let mods = dir.join("mods");
    std::fs::create_dir_all(&mods).map_err(|e| format!("making {}: {e}", mods.display()))?;
    // The add-on first: these bindings need it.
    core::put_addon(&mods, log)?;
    core::put_ini(&dir.join(core::INI), payload::INI, log)?;
    log.push("done: start the game with Darner as usual".into());
    Ok(())
}

/// Takes the add-on out. The bindings are kept under another name; Darner makes its own again.
pub fn uninstall(dir: &Path, log: &mut Vec<String>) -> Result<(), String> {
    core::remove_addon(&dir.join("mods"), log)?;
    let ini = dir.join(core::INI);
    if ini.is_file() {
        let kept = core::backup_name(&ini);
        std::fs::rename(&ini, &kept).map_err(|e| format!("setting truekeys.ini aside: {e}"))?;
        log.push(format!("your bindings are kept as {}; Darner makes its own truekeys.ini at the next start", core::file_name(&kept)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_and_out() {
        let d = std::env::temp_dir().join(format!("truekeys-installer-test-darner-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut log = Vec::new();
        assert!(install(&d, &mut log).unwrap_err().contains("Start the game with Darner once"));
        assert!(!d.exists());
        // Darner's own file: truekeys' default and a line of the user's.
        std::fs::create_dir_all(d.join("mods")).unwrap();
        std::fs::write(d.join("mods/other.dll"), b"another mod").unwrap();
        let theirs = payload::STOCK_INI.replacen("tap_ms = 120", "tap_ms = 90", 1);
        std::fs::write(d.join(core::INI), &theirs).unwrap();
        install(&d, &mut log).unwrap();
        assert_eq!(state(&d), State::Installed { current: true });
        let ini = std::fs::read_to_string(d.join(core::INI)).unwrap();
        assert!(ini.contains("Home = OPEN_WHEEL_MENU") && ini.contains("log_reads = on") && ini.contains("tap_ms = 90"), "{log:?}");
        assert_eq!(std::fs::read_to_string(d.join("truekeys.ini.before-1")).unwrap(), theirs);
        // Again, with the add-on's settings changed: they stay, and nothing is saved twice.
        std::fs::write(d.join("mods/radio-mouse.ini"), "phone_counts = 50\n").unwrap();
        install(&d, &mut log).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("mods/radio-mouse.ini")).unwrap(), "phone_counts = 50\n");
        assert!(!d.join("truekeys.ini.before-2").exists());
        uninstall(&d, &mut log).unwrap();
        assert_eq!(state(&d), State::NotInstalled);
        assert!(!d.join(core::INI).exists() && d.join("truekeys.ini.before-2").exists() && d.join("mods/other.dll").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
