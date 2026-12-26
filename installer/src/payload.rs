//! What the installer puts in the game folder (build.rs).
//!
//! The stand-in DLL: on Windows, `truekeys.dll` shipped beside the installer in the release zip
//! (checked against the SHA-256 build.rs recorded), so the exe has no program inside it: anti-virus
//! scanners read an exe carrying another one as a dropper, and a compressed one as obfuscated. On
//! Linux it is inside the installer (deflated), so that stays one file.

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

/// The DLL's name beside the Windows installer.
#[cfg_attr(not(windows), allow(dead_code))]
pub const STANDIN_FILE: &str = "truekeys.dll";

/// The add-on's (addon/), shipped the same way.
pub const ADDON_FILE: &str = "radio-mouse.dll";

/// The add-on's DLL.
pub fn addon() -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    return beside(ADDON_FILE, ADDON_LEN, ADDON_SHA256);
    #[cfg(not(windows))]
    inflate(ADDON_DEFLATED, ADDON_LEN)
}

/// The stand-in DLL, read (or inflated) on first use.
pub fn standin() -> Result<&'static [u8], String> {
    static DLL: std::sync::OnceLock<Result<Vec<u8>, String>> = std::sync::OnceLock::new();
    DLL.get_or_init(load).as_deref().map_err(Clone::clone)
}

#[cfg(windows)]
fn load() -> Result<Vec<u8>, String> {
    beside(STANDIN_FILE, STANDIN_LEN, STANDIN_SHA256)
}

/// A DLL that ships beside the installer, checked.
#[cfg(windows)]
fn beside(name: &str, len: usize, sha256: &str) -> Result<Vec<u8>, String> {
    let exe = std::env::current_exe().map_err(|e| format!("can't find the installer's own folder: {e}"))?;
    let path = exe.with_file_name(name);
    let missing = || {
        format!(
            "{name} isn't next to the installer ({}). Extract the whole release zip to a folder first, then run the installer from there",
            path.parent().map(|p| p.display().to_string()).unwrap_or_default()
        )
    };
    let dll = std::fs::read(&path).map_err(|_| missing())?;
    if dll.len() != len || crate::hash::bytes(&dll).map_err(|e| e.to_string())? != sha256 {
        return Err(format!(
            "{name} next to the installer isn't the one from this release (damaged, or from another version). Download the release zip again and extract all of it"
        ));
    }
    Ok(dll)
}

#[cfg(not(windows))]
fn load() -> Result<Vec<u8>, String> {
    inflate(STANDIN_DEFLATED, STANDIN_LEN)
}

/// The stand-in DLL for PengVIn (a Linux host).
#[cfg(not(windows))]
pub fn pengvin() -> Result<Vec<u8>, String> {
    inflate(PENGVIN_DEFLATED, PENGVIN_LEN)
}

#[cfg(not(windows))]
fn inflate(deflated: &[u8], len: usize) -> Result<Vec<u8>, String> {
    miniz_oxide::inflate::decompress_to_vec_with_limit(deflated, len)
        .ok()
        .filter(|dll| dll.len() == len)
        .ok_or_else(|| "the truekeys DLL inside the installer is damaged".into())
}
