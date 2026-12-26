//! The app is in English only. These stand in for upstream's translations, so its code, which
//! passes every text through them, can still be merged as it is.
pub fn tr(en: &str) -> &str {
    en
}

macro_rules! tr_format {
    ($($arg:tt)*) => { format!($($arg)*) };
}
