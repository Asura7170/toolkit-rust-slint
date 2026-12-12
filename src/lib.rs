slint::include_modules!();

pub mod calculator;
pub mod desktop;
pub mod library;
pub mod programs;
pub mod routing;
pub mod settings;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use library::{Favorites, Library, LibraryItem};
use routing::{LaunchTarget, Router, Row, RowAction};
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
    fn show_settings(&mut self, keywords: &Keywords);
    fn hide_settings(&mut self);
    fn settings_visible(&self) -> bool;
    fn work_area(&self) -> WorkArea;
    /// Rescans the platform program inventory; the Bar calls it on every open.
    fn refresh_programs(&mut self) -> Vec<programs::Program>;
    /// The current files in the Downloads folder, partial artifacts included.
    fn download_candidates(&mut self) -> Vec<library::DownloadCandidate>;
    /// Opens a program, file or website through the shell.
    fn open_item(&mut self, target: &LaunchTarget);
    /// The process behind the current foreground window, when Windows exposes it.
    fn foreground_app(&mut self) -> Option<PathBuf>;
    /// Clears the text in the Bar after an item opens.
    fn clear_query(&mut self);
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
    /// The resident tick: foreground-window tracking and download refreshes.
    Tick,
    /// Quit was requested from the tray.
    Quit,
}

/// Resident state machine: the public surface the end-to-end harness drives.
pub struct Shell<P: ShellPlatform> {
    platform: P,
    router: Router,
    library: Rc<RefCell<Library>>,
    settings: settings::Settings,
    settings_path: Option<PathBuf>,
    rows: Vec<Row>,
    query: String,
    last_foreground: Option<PathBuf>,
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
        let favorites = settings_path
            .as_deref()
            .map(|path| Favorites::load(&favorites_path(path)))
            .unwrap_or_default();
        let library = Rc::new(RefCell::new(Library::new(favorites)));
        let router = Router::with_library(settings.keywords.clone(), library.clone());
        Self {
            platform,
            router,
            library,
            settings,
            settings_path,
            rows: Vec::new(),
            query: String::new(),
            last_foreground: None,
        }
    }

    pub fn handle(&mut self, event: ShellEvent) {
        match event {
            ShellEvent::Hotkey => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                } else {
                    self.query.clear();
                    self.platform.clear_query();
                    self.platform.show_bar();
                    let (width, _) = self.platform.bar_size();
                    let position = top_center_position(self.platform.work_area(), width);
                    self.platform.move_bar(position);
                    self.refresh_programs();
                    self.refresh_downloads();
                    self.display_current();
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
                self.query = text;
                self.display_current();
            }
            ShellEvent::Activate(index) => {
                let Some(row) = self.rows.get(index) else {
                    return;
                };
                match &row.action {
                    RowAction::Copy(text) => self.platform.copy_text(text),
                    RowAction::Open(target) => {
                        let item = LibraryItem {
                            kind: row.kind,
                            title: row.title.clone(),
                            subtitle: row.subtitle.clone(),
                            target: target.clone(),
                            icon: row.icon.clone(),
                        };
                        self.library.borrow_mut().record(item);
                        self.platform.open_item(target);
                        self.platform.hide_bar();
                        self.query.clear();
                        self.platform.clear_query();
                    }
                    RowAction::Stub => {}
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
            ShellEvent::Tick => {
                self.poll_foreground();
                if self.platform.bar_visible() && self.query.is_empty() && self.refresh_downloads()
                {
                    self.display_current();
                }
            }
            ShellEvent::Quit => self.platform.quit(),
        }
    }

    fn refresh_programs(&mut self) {
        let programs = self.platform.refresh_programs();
        self.library.borrow_mut().set_programs(programs);
    }

    /// Returns whether new downloads were recorded.
    fn refresh_downloads(&mut self) -> bool {
        let candidates = self.platform.download_candidates();
        self.library
            .borrow_mut()
            .refresh_downloads(candidates, unix_millis())
    }

    fn poll_foreground(&mut self) {
        let Some(path) = self.platform.foreground_app() else {
            return;
        };
        if self.last_foreground.as_deref() == Some(path.as_path()) {
            return;
        }
        self.library.borrow_mut().record_foreground(&path);
        self.last_foreground = Some(path);
    }

    fn display_current(&mut self) {
        let routed = self.router.route(&self.query);
        self.rows = routed.rows;
        self.platform.display_results(&self.rows, routed.selected);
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

    pub fn platform_mut(&mut self) -> &mut P {
        &mut self.platform
    }

    pub fn settings(&self) -> &settings::Settings {
        &self.settings
    }
}

fn favorites_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name("favorites.tsv")
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}
