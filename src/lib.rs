slint::include_modules!();

pub mod calculator;
pub mod colors;
pub mod desktop;
pub mod emoji;
pub mod routing;
pub mod settings;
pub mod timer;

use std::path::PathBuf;
use std::time::Instant;

use routing::{Router, Row, RowAction};
use settings::Keywords;

/// A rectangle of the primary monitor that is free for windows, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Top-centre placement for a window of `window_width` physical pixels.
pub fn top_center_position(work_area: WorkArea, window_width: u32) -> (i32, i32) {
    (
        work_area.x + (work_area.width as i32 - window_width as i32) / 2,
        work_area.y,
    )
}

/// The platform services the resident shell needs; tests replace them with fakes.
pub trait ShellPlatform {
    fn register_hotkey(&mut self) -> Result<(), String>;
    fn show_bar(&mut self);
    fn hide_bar(&mut self);
    fn bar_visible(&self) -> bool;
    /// Physical size of the Bar, valid after it has been shown.
    fn bar_size(&self) -> (u32, u32);
    fn move_bar(&mut self, position: (i32, i32));
    /// Replaces the rows shown in the Bar and selects the given index.
    fn display_results(&mut self, rows: &[Row], selected: usize);
    /// Copies the text to the Clipboard.
    fn copy_text(&mut self, text: &str);
    /// Inserts text into the foreground app; false when the platform cannot.
    fn insert_text(&mut self, text: &str) -> bool;
    /// Shows an on-screen alert when a Timer finishes.
    fn show_timer_alert(&mut self, message: &str);
    fn show_settings(&mut self, keywords: &Keywords);
    fn hide_settings(&mut self);
    fn settings_visible(&self) -> bool;
    fn work_area(&self) -> WorkArea;
    fn quit(&mut self);
}

pub enum ShellEvent {
    /// The Alt+Space hotkey fired.
    Hotkey,
    /// Escape was pressed inside the Bar.
    Escape,
    /// The Bar lost the foreground.
    FocusLost,
    /// Settings was requested from the tray.
    Settings,
    /// The Settings window was closed.
    SettingsClosed,
    /// The text in the Bar changed.
    QueryEdited(String),
    /// Enter was pressed on a row of the current results.
    Activate(usize),
    /// A keyword was edited in Settings.
    KeywordsChanged(Keywords),
    /// Quit was requested from the tray.
    Quit,
}

/// Resident state machine: the public surface the end-to-end harness drives.
pub struct Shell<P: ShellPlatform> {
    platform: P,
    router: Router,
    settings: settings::Settings,
    settings_path: Option<PathBuf>,
    rows: Vec<Row>,
    timer: Option<crate::timer::Countdown>,
}

impl<P: ShellPlatform> Shell<P> {
    pub fn new(platform: P) -> Self {
        Self::with_settings(platform, settings::Settings::default(), None)
    }

    pub fn with_settings(
        mut platform: P,
        settings: settings::Settings,
        settings_path: Option<PathBuf>,
    ) -> Self {
        if let Err(error) = platform.register_hotkey() {
            eprintln!("the Alt+Space hotkey is unavailable: {error}");
        }
        let router = Router::new(settings.keywords.clone());
        Self {
            platform,
            router,
            settings,
            settings_path,
            rows: Vec::new(),
            timer: None,
        }
    }

    pub fn handle(&mut self, event: ShellEvent) {
        match event {
            ShellEvent::Hotkey => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                } else {
                    self.platform.show_bar();
                    let (width, _) = self.platform.bar_size();
                    let position = top_center_position(self.platform.work_area(), width);
                    self.platform.move_bar(position);
                }
            }
            ShellEvent::Escape | ShellEvent::FocusLost => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                }
            }
            ShellEvent::Settings => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                }
                self.platform.show_settings(&self.settings.keywords);
            }
            ShellEvent::SettingsClosed => self.platform.hide_settings(),
            ShellEvent::QueryEdited(text) => {
                let routed = self.router.route(&text);
                self.rows = routed.rows;
                self.platform.display_results(&self.rows, routed.selected);
            }
            ShellEvent::Activate(index) => {
                if let Some(row) = self.rows.get(index) {
                    match &row.action {
                        RowAction::Copy(text) => self.platform.copy_text(text),
                        RowAction::Insert(text) => {
                            if !self.platform.insert_text(text) {
                                self.platform.copy_text(text);
                            }
                        }
                        RowAction::StartTimer(seconds) => {
                            self.timer = crate::timer::Countdown::new(Instant::now(), *seconds);
                        }
                        RowAction::Stub => {}
                    }
                }
            }
            ShellEvent::KeywordsChanged(keywords) => {
                let Some(keywords) = keywords.normalized() else {
                    eprintln!("ignored Bar keywords containing whitespace or duplicates");
                    return;
                };
                self.settings.keywords = keywords;
                self.router.set_keywords(self.settings.keywords.clone());
                if let Some(path) = &self.settings_path {
                    if let Err(error) = self.settings.save(path) {
                        eprintln!("could not save the settings: {error}");
                    }
                }
            }
            ShellEvent::Quit => self.platform.quit(),
        }
    }

    /// Advances the resident clock; a finished Timer alerts once.
    pub fn tick(&mut self, now: Instant) {
        if self.timer.is_some_and(|countdown| countdown.expired(now)) {
            self.timer = None;
            self.platform.show_timer_alert("Timer finished");
        }
    }

    pub fn bar_visible(&self) -> bool {
        self.platform.bar_visible()
    }

    pub fn settings_visible(&self) -> bool {
        self.platform.settings_visible()
    }

    pub fn platform(&self) -> &P {
        &self.platform
    }

    pub fn settings(&self) -> &settings::Settings {
        &self.settings
    }
}
