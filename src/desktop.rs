use std::cell::RefCell;
use std::rc::Weak;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{
    CloseRequestResponse, ComponentHandle, ModelRc, PhysicalPosition, PlatformError, VecModel,
};

use crate::routing::Row as RoutedRow;
use crate::settings::{Keywords, Settings as SettingsData};
use crate::{Bar, ResultRow, Settings, Shell, ShellEvent, ShellPlatform, Tray, WorkArea};

/// Slint-backed platform: the Bar, Settings and tray windows plus Alt+Space.
pub struct Desktop {
    bar: Bar,
    settings: Settings,
    tray: Tray,
    hotkey_manager: Option<GlobalHotKeyManager>,
}

impl Desktop {
    pub fn new() -> Result<Self, PlatformError> {
        let bar = Bar::new()?;
        let settings = Settings::new()?;
        let tray = Tray::new()?;
        Ok(Self {
            bar,
            settings,
            tray,
            hotkey_manager: None,
        })
    }

    /// Connects the Slint callbacks to the shell. Call once the shell exists.
    pub fn wire(&self, shell: Weak<RefCell<Shell<Self>>>) {
        let weak = shell.clone();
        self.bar.on_hide_requested(move || {
            dispatch(&weak, ShellEvent::Escape);
        });

        let weak = shell.clone();
        self.bar.on_query_edited(move |text| {
            dispatch(&weak, ShellEvent::QueryEdited(text.to_string()));
        });

        let weak = shell.clone();
        self.bar.on_row_activated(move |index| {
            dispatch(&weak, ShellEvent::Activate(index as usize));
        });

        let weak = shell.clone();
        self.settings.on_keywords_edited(move |keywords| {
            dispatch(
                &weak,
                ShellEvent::KeywordsChanged(Keywords {
                    calculator: keywords.calculator.to_string(),
                    emoji: keywords.emoji.to_string(),
                    color: keywords.color.to_string(),
                    clipboard: keywords.clipboard.to_string(),
                    timer: keywords.timer.to_string(),
                    capture: keywords.capture.to_string(),
                }),
            );
        });

        let weak = shell.clone();
        self.settings.on_llm_saved(move |setup| {
            dispatch(
                &weak,
                ShellEvent::LlmSaved {
                    endpoint: setup.endpoint.to_string(),
                    model: setup.model.to_string(),
                    api_key: setup.api_key.to_string(),
                },
            );
        });

        let weak = shell.clone();
        self.settings.on_llm_test_requested(move || {
            dispatch(&weak, ShellEvent::LlmTest);
        });

        let weak = shell.clone();
        self.tray.on_toggle_bar(move || {
            dispatch(&weak, ShellEvent::Hotkey);
        });

        let weak = shell.clone();
        self.tray.on_settings_requested(move || {
            dispatch(&weak, ShellEvent::Settings);
        });

        let weak = shell.clone();
        self.tray.on_quit_requested(move || {
            dispatch(&weak, ShellEvent::Quit);
        });

        let weak = shell.clone();
        self.bar.window().on_winit_window_event(move |_, event| {
            if let winit::event::WindowEvent::Focused(false) = event {
                dispatch(&weak, ShellEvent::FocusLost);
            }
            EventResult::Propagate
        });

        let weak = shell;
        self.settings.window().on_close_requested(move || {
            dispatch(&weak, ShellEvent::SettingsClosed);
            CloseRequestResponse::HideWindow
        });
    }
}

fn dispatch(shell: &Weak<RefCell<Shell<Desktop>>>, event: ShellEvent) {
    if let Some(shell) = shell.upgrade() {
        shell.borrow_mut().handle(event);
    }
}

impl ShellPlatform for Desktop {
    fn register_hotkey(&mut self) -> Result<(), String> {
        let manager =
            GlobalHotKeyManager::new().map_err(|error| format!("hotkey manager: {error}"))?;
        let hotkey = HotKey::new(Some(Modifiers::ALT), Code::Space);
        manager
            .register(hotkey)
            .map_err(|error| format!("Alt+Space: {error}"))?;
        self.hotkey_manager = Some(manager);
        Ok(())
    }

    fn show_bar(&mut self) {
        if let Err(error) = self.bar.show() {
            eprintln!("could not show the Bar: {error}");
            return;
        }
        self.bar
            .window()
            .with_winit_window(|window| window.focus_window());
    }

    fn hide_bar(&mut self) {
        if let Err(error) = self.bar.hide() {
            eprintln!("could not hide the Bar: {error}");
        }
    }

    fn bar_visible(&self) -> bool {
        self.bar.window().is_visible()
    }

    fn bar_size(&self) -> (u32, u32) {
        let size = self.bar.window().size();
        (size.width, size.height)
    }

    fn move_bar(&mut self, position: (i32, i32)) {
        self.bar
            .window()
            .set_position(PhysicalPosition::new(position.0, position.1));
    }

    fn display_results(&mut self, rows: &[RoutedRow], selected: usize) {
        let rows: Vec<ResultRow> = rows
            .iter()
            .map(|row| ResultRow {
                title: row.title.as_str().into(),
                subtitle: row.subtitle.as_str().into(),
            })
            .collect();
        self.bar.set_rows(ModelRc::new(VecModel::from(rows)));
        self.bar.set_selected(selected as i32);
    }

    fn copy_text(&mut self, text: &str) {
        let result = arboard::Clipboard::new()
            .and_then(|mut clipboard| clipboard.set_text(text.to_string()));
        if let Err(error) = result {
            eprintln!("could not copy the result: {error}");
        }
    }

    fn show_settings(&mut self, settings: &SettingsData) {
        let keywords = &settings.keywords;
        self.settings
            .set_calculator_keyword(keywords.calculator.as_str().into());
        self.settings
            .set_emoji_keyword(keywords.emoji.as_str().into());
        self.settings
            .set_color_keyword(keywords.color.as_str().into());
        self.settings
            .set_clipboard_keyword(keywords.clipboard.as_str().into());
        self.settings
            .set_timer_keyword(keywords.timer.as_str().into());
        self.settings
            .set_capture_keyword(keywords.capture.as_str().into());
        self.settings
            .set_llm_endpoint(settings.llm.endpoint.as_str().into());
        self.settings
            .set_llm_model(settings.llm.model.as_str().into());
        // The stored key is never echoed back into the form.
        self.settings.set_llm_api_key("".into());
        self.settings.set_llm_status("".into());
        if let Err(error) = self.settings.show() {
            eprintln!("could not show Settings: {error}");
        }
    }

    fn show_llm_status(&mut self, text: &str) {
        self.settings.set_llm_status(text.into());
    }

    fn hide_settings(&mut self) {
        if let Err(error) = self.settings.hide() {
            eprintln!("could not hide Settings: {error}");
        }
    }

    fn settings_visible(&self) -> bool {
        self.settings.window().is_visible()
    }

    fn work_area(&self) -> WorkArea {
        primary_work_area()
    }

    fn quit(&mut self) {
        let _ = slint::quit_event_loop();
    }
}

fn primary_work_area() -> WorkArea {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};

    let mut rect: RECT = unsafe { std::mem::zeroed() };
    let ok =
        unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rect as *mut RECT as *mut _, 0) };
    if ok != 0 {
        WorkArea {
            x: rect.left,
            y: rect.top,
            width: (rect.right - rect.left) as u32,
            height: (rect.bottom - rect.top) as u32,
        }
    } else {
        eprintln!("could not read the monitor work area; assuming a 1920x1080 primary display");
        WorkArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }
    }
}
