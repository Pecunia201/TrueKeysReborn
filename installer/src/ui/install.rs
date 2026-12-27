//! The Install tab: pick the game folder, install, update or uninstall truekeys.

use crate::i18n::tr;
use std::path::PathBuf;
use std::sync::mpsc;

use eframe::egui::{self, RichText};

use super::{theme, Shared};
use crate::core::{self, Loader, Status};
#[cfg(windows)]
use crate::darner;
use crate::pengvin;

/// A status in words, and whether it is good news.
pub fn describe(s: &Status) -> (String, bool) {
    let Some(game) = &s.game else {
        return (tr("No supported game exe in this folder. Pick the folder that has the game's .exe.").into(), false);
    };
    let game = core::file_name(game);
    let pengvin = match (s.pengvin(), s.vodka) {
        (true, true) => tr(" It is set up for PengVIn and VODKA too."),
        (true, false) => tr(" It is set up for PengVIn too."),
        (false, true) => tr(" It is set up for VODKA too."),
        (false, false) => "",
    };
    match s.loader {
        Loader::Truekeys { current: true } => (tr_format!("truekeys is installed and up to date ({game}).{pengvin}", game = game, pengvin = pengvin), true),
        Loader::Truekeys { current: false } => (tr_format!("An older truekeys is installed ({game}). Update to this version.{pengvin}", game = game, pengvin = pengvin), true),
        Loader::Original => (tr_format!("Supported game found ({game}). Ready to install.", game = game), true),
        Loader::Missing if s.original_kept => (tr_format!("Supported game found ({game}). Ready to install.", game = game), true),
        Loader::Missing => (tr_format!("The game's {} is missing: restore the game's files first.", core::LOADER), false),
        Loader::Unknown => (tr_format!("{} here isn't the game's own (another mod?). Put the game's file back first.", core::LOADER), false),
    }
}

/// What the player starts the game with: it decides which steps the tab shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Host {
    #[cfg(windows)]
    Darner,
    Lmb,
    LarpCity,
    Tequila,
    Vodka,
    #[cfg(not(windows))]
    Pengvin,
    Other,
}

impl Host {
    const ALL: &[Host] = &[
        #[cfg(windows)]
        Host::Darner,
        Host::Lmb,
        Host::LarpCity,
        Host::Tequila,
        Host::Vodka,
        #[cfg(not(windows))]
        Host::Pengvin,
        Host::Other,
    ];

    fn name(self) -> &'static str {
        match self {
            #[cfg(windows)]
            Host::Darner => "Darner",
            Host::Lmb => "LMB",
            Host::LarpCity => "LarpCity",
            Host::Tequila => "Tequila",
            Host::Vodka => "VODKA / Vodka Continued",
            #[cfg(not(windows))]
            Host::Pengvin => "PengVIn",
            Host::Other => "Other",
        }
    }

    /// What to know or do for it, besides Install.
    fn note(self) -> &'static str {
        match self {
            #[cfg(windows)]
            Host::Darner => "In Darner's settings, set Keyboard and mouse controls to TrueKeys. Start the game once, close it, then install.",
            Host::Lmb => "In LMB's launcher, turn Keyboard and mouse off.",
            Host::LarpCity => "In LarpCity's settings (F10, Controls), set Input mode to Gamepad. It counts from the next start.",
            Host::Tequila => "In Tequila's settings (F10), set Input mode to Gamepad. It counts from the next start.",
            Host::Vodka => "Installing turns its own keyboard and mouse mode off. In Vodka Continued, keep Settings, Graphics, Renderer on Normal: with Native, no keys would work.",
            #[cfg(not(windows))]
            Host::Pengvin => "Nothing else to set: installing turns PengVIn's own keyboard and mouse mode off. The mouse extras don't run there.",
            Host::Other => "If your host has its own keyboard and mouse mode, turn it off. If nothing changes in the game, the host isn't compatible: Uninstall puts everything back.",
        }
    }
}

enum Job {
    Inspect,
    Install,
    Uninstall,
}

/// A finished job: the folder's status after it, and its log.
struct Done {
    status: Result<Status, String>,
    log: Vec<String>,
    error: Option<String>,
}

pub struct InstallTab {
    folder: String,
    /// The host, once the user has picked. Until then: as the folder has it.
    host: Option<Host>,
    status: Option<Result<Status, String>>,
    log: Vec<String>,
    busy: Option<mpsc::Receiver<Done>>,
    started: bool,
    #[cfg(windows)]
    darner: Option<darner::State>,
}

impl InstallTab {
    pub fn new() -> Self {
        InstallTab { folder: String::new(), host: None, status: None, log: Vec::new(), busy: None, started: false, #[cfg(windows)] darner: None }
    }

    fn run(&mut self, job: Job, ctx: &egui::Context) {
        let dir = PathBuf::from(self.folder.trim());
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let (on_pengvin, on_vodka) = match self.host {
            None => (None, None),
            Some(Host::Vodka) => (None, Some(true)),
            #[cfg(not(windows))]
            Some(Host::Pengvin) => (Some(true), None),
            Some(_) => (Some(false), Some(false)),
        };
        std::thread::spawn(move || {
            let mut log = Vec::new();
            let config = pengvin::config();
            let config = config.as_deref();
            let error = match job {
                Job::Inspect => None,
                Job::Install => core::install(&dir, on_pengvin, on_vodka, config, &mut log).err(),
                Job::Uninstall => core::uninstall(&dir, config, &mut log).err(),
            };
            let status = core::inspect(&dir).map_err(|e| tr_format!("Can't read {}: {e}", dir.display(), e = e));
            let _ = tx.send(Done { status, log, error });
            ctx.request_repaint();
        });
        self.busy = Some(rx);
    }

    /// The host picked, or else the one this PC looks set up for.
    fn host(&mut self) -> Host {
        if let Some(h) = self.host {
            return h;
        }
        if let Some(Ok(s)) = &self.status {
            #[cfg(not(windows))]
            if s.pengvin() {
                return Host::Pengvin;
            }
            if s.vodka {
                return Host::Vodka;
            }
            if s.installed() {
                return Host::Other;
            }
        }
        #[cfg(windows)]
        if self.darner_state().is_some_and(|s| s != darner::State::NoDarner) {
            return Host::Darner;
        }
        Host::Other
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &mut Shared) {
        let ctx = ui.ctx().clone();
        if !self.started {
            self.started = true;
            self.folder = shared.settings.game_folder.clone();
            // Darner's own folder has the keys, not the game.
            #[cfg(windows)]
            if darner::folder().is_ok_and(|d| d == std::path::Path::new(self.folder.trim())) {
                self.host = Some(Host::Darner);
                self.folder.clear();
            }
            if !self.folder.trim().is_empty() {
                self.run(Job::Inspect, &ctx);
            }
        }
        if let Some(rx) = &self.busy {
            if let Ok(done) = rx.try_recv() {
                self.busy = None;
                // A folder with the game in it becomes the app's game folder (the Bindings tab's too).
                if done.status.as_ref().is_ok_and(|s| s.game.is_some()) && shared.settings.game_folder != self.folder.trim() {
                    shared.settings.game_folder = self.folder.trim().to_string();
                    shared.save_settings();
                }
                self.status = Some(done.status);
                if !done.log.is_empty() || done.error.is_some() {
                    self.log = done.log;
                    if let Some(e) = done.error {
                        shared.toast(tr_format!("Stopped: {e}", e = e), false);
                        self.log.push(tr_format!("Stopped: {e}", e = e));
                    }
                }
            }
        }
        let busy = self.busy.is_some();

        super::page(ui, 600.0, |ui| {
            let host = self.host();
            section(ui, "Host");
            ui.horizontal_wrapped(|ui| {
                for &h in Host::ALL {
                    let on = h == host;
                    let button = egui::Button::new(RichText::new(h.name()).color(if on { theme::TEXT } else { theme::MUTED }))
                        .fill(if on { theme::CAP } else { theme::BG })
                        .stroke(egui::Stroke::new(1.0_f32, if on { theme::TEXT } else { theme::LINE }))
                        .min_size(egui::vec2(88.0, 34.0));
                    if ui.add_enabled(!busy, button).clicked() {
                        self.host = Some(h);
                        self.log.clear();
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(theme::muted(host.note()));
            ui.add_space(24.0);

            #[cfg(windows)]
            if host == Host::Darner {
                self.darner(ui, shared, busy);
                self.show_log(ui);
                return;
            }

            section(ui, "Game folder");
            ui.horizontal(|ui| {
                let w = ui.available_width() - 100.0;
                let edit = ui.add_enabled(!busy, egui::TextEdit::singleline(&mut self.folder).hint_text("The folder with the game's .exe").desired_width(w).margin(egui::vec2(10.0, 8.0)));
                if edit.lost_focus() && !self.folder.trim().is_empty() {
                    self.run(Job::Inspect, &ctx);
                }
                if ui.add_enabled(!busy, egui::Button::new("Browse…").min_size(egui::vec2(92.0, 34.0))).clicked() {
                    if let Some(p) = rfd::FileDialog::new().set_title("The game folder").pick_folder() {
                        self.folder = p.display().to_string();
                        self.log.clear();
                        self.run(Job::Inspect, &ctx);
                    }
                }
            });
            ui.add_space(4.0);
            if busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(theme::muted("Working…"));
                });
            } else if let Some(s) = &self.status {
                match s {
                    Ok(s) => {
                        let (text, good) = describe(s);
                        status_line(ui, &text, if good { theme::GOOD } else { theme::WARN });
                        if !s.patched_copies.is_empty() {
                            status_line(ui, "An older truekeys (a patched copy of the game) is here; it isn't needed any more. Uninstall removes it.", theme::WARN);
                        }
                    }
                    Err(e) => status_line(ui, e, theme::BAD),
                }
            }
            ui.add_space(20.0);

            let st = self.status.as_ref().and_then(|s| s.as_ref().ok());
            let can_install = st.is_some_and(|s| s.game.is_some() && describe(s).1);
            let installed = st.is_some_and(Status::anything);
            let label = match st {
                Some(s) if s.up_to_date() => tr("Reinstall"),
                Some(s) if s.installed() => tr("Update"),
                _ => tr("Install"),
            };

            ui.horizontal(|ui| {
                if ui.add_enabled(!busy && can_install, theme::primary(label).min_size(egui::vec2(140.0, 36.0))).clicked() {
                    self.run(Job::Install, &ctx);
                }
                if ui.add_enabled(!busy && installed, egui::Button::new(tr("Uninstall")).min_size(egui::vec2(110.0, 36.0))).clicked() {
                    self.run(Job::Uninstall, &ctx);
                }
            });
            self.show_log(ui);
        });
    }

    fn show_log(&self, ui: &mut egui::Ui) {
        if !self.log.is_empty() {
            ui.add_space(16.0);
            egui::CollapsingHeader::new(theme::muted("Details")).default_open(false).show(ui, |ui| {
                egui::Frame::new().fill(theme::CAP_OFF).corner_radius(8).inner_margin(12).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().max_height(200.0).stick_to_bottom(true).show(ui, |ui| {
                        for line in &self.log {
                            ui.label(RichText::new(line).monospace().color(theme::MUTED));
                        }
                    });
                });
            });
        }
    }
}

#[cfg(windows)]
impl InstallTab {
    /// Looked at again with every job, not with every frame (it reads the DLL).
    fn darner_state(&mut self) -> Option<darner::State> {
        if self.darner.is_none() {
            self.darner = darner::folder().ok().map(|dir| darner::state(&dir));
        }
        self.darner
    }

    /// Looks again after a job: whether it is installed now.
    fn darner_after(&mut self, dir: &std::path::Path) -> bool {
        let state = darner::state(dir);
        self.darner = Some(state);
        matches!(state, darner::State::Installed { .. })
    }

    /// Darner: truekeys is built in there, so this goes into its own folder instead of the game's.
    fn darner(&mut self, ui: &mut egui::Ui, shared: &mut Shared, busy: bool) {
        let Ok(dir) = darner::folder() else { return };
        let Some(state) = self.darner_state() else { return };
        let mut job: Option<fn(&std::path::Path, &mut Vec<String>) -> Result<(), String>> = None;
        let (text, color, label) = match state {
            darner::State::NoDarner => ("Darner hasn't run on this PC yet. Start the game with it once.", theme::WARN, "Install"),
            darner::State::NotInstalled => ("Ready to install.", theme::GOOD, "Install"),
            darner::State::Installed { current: true } => ("Installed and up to date.", theme::GOOD, "Reinstall"),
            darner::State::Installed { current: false } => ("Another version is installed.", theme::WARN, "Update"),
        };
        status_line(ui, text, color);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy && state != darner::State::NoDarner, theme::primary(label).min_size(egui::vec2(140.0, 36.0))).clicked() {
                job = Some(darner::install);
            }
            if ui.add_enabled(!busy && matches!(state, darner::State::Installed { .. }), egui::Button::new("Uninstall").min_size(egui::vec2(110.0, 36.0))).clicked() {
                job = Some(darner::uninstall);
            }
        });
        if let Some(job) = job {
            self.log.clear();
            if let Err(e) = job(&dir, &mut self.log) {
                shared.toast(format!("Stopped: {e}"), false);
                self.log.push(format!("Stopped: {e}"));
            }
            // The Bindings tab works on the keys there.
            if self.darner_after(&dir) && shared.settings.game_folder != dir.display().to_string() {
                shared.settings.game_folder = dir.display().to_string();
                shared.save_settings();
            }
        }
    }
}

/// A small heading over a part of the page.
fn section(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(13.0).strong().color(theme::TEXT));
    ui.add_space(2.0);
}

/// A coloured dot and a line of text.
fn status_line(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    ui.horizontal_top(|ui| {
        let (r, p) = ui.allocate_painter(egui::vec2(10.0, 18.0), egui::Sense::hover());
        p.circle_filled(egui::pos2(r.rect.center().x, r.rect.top() + 9.0), 4.0, color);
        ui.add(egui::Label::new(RichText::new(text).color(theme::TEXT)).wrap());
    });
}
