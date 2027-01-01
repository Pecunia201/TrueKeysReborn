//! The on-screen button pictures: key caps of the bound keys while the keyboard and mouse are in
//! use; while a controller is, the title's Xbox buttons or PlayStation symbols (issue #10).

use larp_game::prompts::{Style, hook};
use larp_hle::modules::gameinput::mnk::{self, PromptMode};
use larp_hle::modules::gameinput::{LastInput, last_input, playstation};
use larp_loader::LoadedImage;

/// # Safety
/// `image` is the mapped title of the build `hash`, and no title code runs yet.
pub unsafe fn install(image: &LoadedImage, hash: &str) {
    let Some(build) = larp_game::identify(hash) else { return };
    let Some(keys) = crate::native_input::prompt_keys() else { return };
    larp_game::prompts::add_icons_for_every_key();
    larp_game::prompts::use_bound_keys(keys);
    if let Some(down) = crate::native_input::list_down_key() {
        larp_game::prompts::use_paired_down(down);
    }
    let own = mnk::prompt_mode();
    // `LARP_PROMPTS = xbox` only turns the launcher's own prompts off, as our README asks of LARP users: from the
    // environment only PlayStation counts, Xbox only from the launcher's `bindings.ini`.
    let launcher = crate::setup::launcher_prompts()
        .and_then(PromptMode::parse_env)
        .filter(|&mode| mode == PromptMode::PlayStation)
        .or_else(mnk::launcher_prompt_mode);
    let plugged_in = launcher_pad(launcher).is_none() && playstation::plugged_in();
    let pad = pad_style(own, launcher, plugged_in);
    tracing::info!(
        ?own,
        ?launcher,
        plugged_in,
        "prompts: controller icons {}",
        match (own, pad) {
            (PromptMode::Keys, _) => "are key caps too (Button prompts = keys)",
            (_, Some(_)) => "are PlayStation symbols",
            (_, None) => "are the title's Xbox buttons",
        }
    );
    let auto_pad = pad_style(PromptMode::Auto, launcher, plugged_in);
    // Read each time: the menu's choice counts at once.
    let pick: hook::Pick = Box::new(move || shown(mnk::prompt_mode(), last_input(), auto_pad));
    // SAFETY: the caller's promise.
    match unsafe { hook::install(image, build.key_prompts, vec![Style::KeyCaps, Style::PlayStation], pick) } {
        Ok(()) => tracing::info!("prompts: hook placed"),
        Err(refused) => tracing::warn!("prompts: {refused}"),
    }
}

/// What the prompts show: the buttons chosen in the menu, whatever is in use; in `auto`, those of the device used last
/// (`auto_pad`: an Xbox controller's).
fn shown(own: PromptMode, last: Option<LastInput>, auto_pad: Option<Style>) -> Option<Style> {
    match (own, last) {
        (PromptMode::Keys, _) => Some(Style::KeyCaps),
        (PromptMode::Xbox, _) => None,
        (PromptMode::PlayStation, _) | (PromptMode::Auto, Some(LastInput::PlayStationPad)) => Some(Style::PlayStation),
        (PromptMode::Auto, Some(LastInput::Pad)) => auto_pad,
        (PromptMode::Auto, _) => Some(Style::KeyCaps),
    }
}

/// The controller's look the launcher was set to (`Some(None)`: Xbox); `None` for no choice or `auto`.
fn launcher_pad(launcher: Option<PromptMode>) -> Option<Option<Style>> {
    match launcher? {
        PromptMode::PlayStation => Some(Some(Style::PlayStation)),
        PromptMode::Xbox => Some(None),
        PromptMode::Auto | PromptMode::Keys => None,
    }
}

/// What a controller's prompts show (`None`: the title's own Xbox buttons): our `Prompts` line in
/// the F2 menu first, then the launcher's choice in `auto`, then a PlayStation pad plugged in.
fn pad_style(own: PromptMode, launcher: Option<PromptMode>, plugged_in: bool) -> Option<Style> {
    match own {
        PromptMode::PlayStation => Some(Style::PlayStation),
        PromptMode::Xbox => None,
        PromptMode::Auto | PromptMode::Keys => {
            launcher_pad(launcher).unwrap_or_else(|| plugged_in.then_some(Style::PlayStation))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_counts_whatever_is_in_use() {
        use PromptMode::*;
        for last in [None, Some(LastInput::Pad), Some(LastInput::PlayStationPad)] {
            assert_eq!(shown(Keys, last, None), Some(Style::KeyCaps));
            assert_eq!(shown(Xbox, last, Some(Style::PlayStation)), None);
            assert_eq!(shown(PlayStation, last, None), Some(Style::PlayStation));
        }
        assert_eq!(shown(Auto, None, None), Some(Style::KeyCaps));
        assert_eq!(shown(Auto, Some(LastInput::Pad), None), None);
        assert_eq!(shown(Auto, Some(LastInput::PlayStationPad), None), Some(Style::PlayStation));
    }

    #[test]
    fn the_controllers_look() {
        use PromptMode::*;
        const PS: Option<Style> = Some(Style::PlayStation);
        // Ours first.
        assert_eq!(pad_style(PlayStation, Some(Xbox), false), PS);
        assert_eq!(pad_style(Xbox, Some(PlayStation), true), None);
        // Then the launcher's (issue #10: VODKA's "Button icons" on PlayStation).
        assert_eq!(pad_style(Auto, Some(PlayStation), false), PS);
        assert_eq!(pad_style(Auto, Some(Xbox), true), None);
        // Then the pad plugged in.
        assert_eq!(pad_style(Auto, Some(Auto), true), PS);
        assert_eq!(pad_style(Auto, None, true), PS);
        assert_eq!(pad_style(Auto, None, false), None);
    }
}
