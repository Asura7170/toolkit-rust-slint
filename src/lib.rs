slint::include_modules!();

pub mod desktop;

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
    fn show_settings(&mut self);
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
    /// Quit was requested from the tray.
    Quit,
}

/// Resident state machine: the public surface the end-to-end harness drives.
pub struct Shell<P: ShellPlatform> {
    platform: P,
}

impl<P: ShellPlatform> Shell<P> {
    pub fn new(mut platform: P) -> Self {
        if let Err(error) = platform.register_hotkey() {
            eprintln!("the Alt+Space hotkey is unavailable: {error}");
        }
        Self { platform }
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
                self.platform.show_settings();
            }
            ShellEvent::SettingsClosed => self.platform.hide_settings(),
            ShellEvent::Quit => self.platform.quit(),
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
}
