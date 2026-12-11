use std::cell::RefCell;
use std::rc::Weak;
use std::time::Duration;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{
    CloseRequestResponse, Color, ComponentHandle, ModelRc, PhysicalPosition, PlatformError,
    VecModel,
};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IsWindow, SetForegroundWindow,
};

use crate::routing::Row as RoutedRow;
use crate::settings::{Keywords, Settings as SettingsData};
use crate::{
    Bar, ResultRow, Settings, Shell, ShellEvent, ShellPlatform, TimerAlert, Tray, WorkArea,
};

/// Slint-backed platform: the Bar, Settings and tray windows plus Alt+Space.
pub struct Desktop {
    bar: Bar,
    settings: Settings,
    tray: Tray,
    alert: TimerAlert,
    hotkey_manager: Option<GlobalHotKeyManager>,
    previous_foreground: Option<HWND>,
}

impl Desktop {
    pub fn new() -> Result<Self, PlatformError> {
        let bar = Bar::new()?;
        let settings = Settings::new()?;
        let tray = Tray::new()?;
        let alert = TimerAlert::new()?;
        let alert_weak = alert.as_weak();
        alert.on_dismissed(move || {
            if let Some(alert) = alert_weak.upgrade() {
                let _ = alert.hide();
            }
        });
        Ok(Self {
            bar,
            settings,
            tray,
            alert,
            hotkey_manager: None,
            previous_foreground: None,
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
        self.previous_foreground = foreground_window();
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
                swatch: row
                    .swatch
                    .map(|(red, green, blue)| Color::from_rgb_u8(red, green, blue))
                    .unwrap_or_else(|| Color::from_argb_u8(0, 0, 0, 0)),
                has_swatch: row.swatch.is_some(),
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

    fn insert_text(&mut self, text: &str) -> bool {
        let Some(target) = self.previous_foreground else {
            return false;
        };
        if unsafe { IsWindow(target) } == 0 {
            return false;
        }
        self.hide_bar();
        if unsafe { SetForegroundWindow(target) } == 0 {
            return false;
        }
        // The foreground switch is applied asynchronously by the shell.
        std::thread::sleep(Duration::from_millis(30));
        if unsafe { GetForegroundWindow() } != target {
            return false;
        }
        send_unicode(text)
    }

    fn show_timer_alert(&mut self, message: &str) {
        self.alert.set_message(message.into());
        let area = primary_work_area();
        let size = self.alert.window().size();
        self.alert.window().set_position(PhysicalPosition::new(
            area.x + (area.width as i32 - size.width as i32) / 2,
            area.y + (area.height as i32 - size.height as i32) / 2,
        ));
        if let Err(error) = self.alert.show() {
            eprintln!("could not show the Timer alert: {error}");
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

/// The window that was in front of the Bar, if any.
fn foreground_window() -> Option<HWND> {
    let window = unsafe { GetForegroundWindow() };
    (!window.is_null()).then_some(window)
}

/// One Unicode key-down and key-up per UTF-16 code unit; a non-BMP glyph
/// becomes its two surrogate units, so insertion handles it.
fn unicode_inputs(text: &str) -> Vec<INPUT> {
    text.encode_utf16()
        .flat_map(|unit| {
            [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP].map(|flags| {
                let mut input: INPUT = unsafe { std::mem::zeroed() };
                input.r#type = INPUT_KEYBOARD;
                input.Anonymous = INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: unit,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                };
                input
            })
        })
        .collect()
}

fn send_unicode(text: &str) -> bool {
    let inputs = unicode_inputs(text);
    if inputs.is_empty() {
        return false;
    }
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
    sent == inputs.len() as u32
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

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::KEYEVENTF_UNICODE;

    #[test]
    fn a_non_bmp_glyph_becomes_two_unicode_code_units() {
        let inputs = super::unicode_inputs("😀");

        assert_eq!(inputs.len(), 4, "two code units, each down and up");
        let first = unsafe { inputs[0].Anonymous.ki };
        let second = unsafe { inputs[2].Anonymous.ki };
        assert_eq!(first.wScan, 0xd83d);
        assert_eq!(second.wScan, 0xde00);
        assert_eq!(first.dwFlags, KEYEVENTF_UNICODE);
    }
}
