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

use crate::hotkeys::{Chord, Hotkeys};
use crate::routing::Row as RoutedRow;
use crate::selection::{ClipboardPayload, Point, SelectionProbe, Surface, Target, UiaRead};
use crate::settings::{Keywords, Settings as SettingsData};
use crate::win_selection::WindowsSelection;
use crate::{
    Bar, Popup, ResultRow, ResultWindow, Settings, Shell, ShellEvent, ShellPlatform, TimerAlert,
    Tray, WorkArea,
};

struct HotkeyIds {
    bar: u32,
    selection_mode: Option<u32>,
    selected_text: Option<u32>,
}

/// Slint-backed platform: the Bar, Settings and tray windows plus Alt+Space.
pub struct Desktop {
    bar: Bar,
    popup: Popup,
    result: ResultWindow,
    settings: Settings,
    tray: Tray,
    alert: TimerAlert,
    selection: WindowsSelection,
    hotkey_manager: Option<GlobalHotKeyManager>,
    registered_hotkeys: Vec<HotKey>,
    hotkey_ids: Option<HotkeyIds>,
    previous_foreground: Option<HWND>,
}

impl Desktop {
    pub fn new() -> Result<Self, PlatformError> {
        let bar = Bar::new()?;
        let popup = Popup::new()?;
        let result = ResultWindow::new()?;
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
            popup,
            result,
            settings,
            tray,
            alert,
            selection: WindowsSelection::new(),
            hotkey_manager: None,
            registered_hotkeys: Vec::new(),
            hotkey_ids: None,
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

        let weak = shell.clone();
        self.settings.on_hotkeys_edited(move |hotkeys| {
            dispatch(
                &weak,
                ShellEvent::HotkeysChanged {
                    selection_mode: hotkeys.selection_mode.to_string(),
                    selected_text: hotkeys.selected_text.to_string(),
                },
            );
        });

        let weak = shell.clone();
        self.popup.on_action_chosen(move |index| {
            dispatch(&weak, ShellEvent::PopupAction(index as usize));
        });

        let weak = shell.clone();
        self.popup.on_dismissed(move || {
            dispatch(&weak, ShellEvent::PopupDismissed);
        });

        let weak = shell.clone();
        self.popup.window().on_winit_window_event(move |_, event| {
            if let winit::event::WindowEvent::Focused(false) = event {
                dispatch(&weak, ShellEvent::PopupDismissed);
            }
            EventResult::Propagate
        });

        let weak = shell.clone();
        self.result.on_copy_requested(move || {
            dispatch(&weak, ShellEvent::ResultCopy);
        });

        let weak = shell.clone();
        self.result.on_replace_requested(move || {
            dispatch(&weak, ShellEvent::ResultReplace);
        });

        let weak = shell;
        self.result.window().on_close_requested(move || {
            dispatch(&weak, ShellEvent::ResultClosed);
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
    fn register_hotkeys(&mut self, hotkeys: &Hotkeys) -> Result<(), String> {
        if let Some(manager) = self.hotkey_manager.take() {
            let _ = manager.unregister_all(&self.registered_hotkeys);
        }
        self.registered_hotkeys.clear();
        self.hotkey_ids = None;

        let manager =
            GlobalHotKeyManager::new().map_err(|error| format!("hotkey manager: {error}"))?;
        let bar = HotKey::new(Some(Modifiers::ALT), Code::Space);
        manager
            .register(bar)
            .map_err(|error| format!("Alt+Space: {error}"))?;
        let mut ids = HotkeyIds {
            bar: bar.id(),
            selection_mode: None,
            selected_text: None,
        };
        let mut registered = vec![bar];
        let mut errors = Vec::new();

        for (slot, chord, id_slot) in [
            (
                "Selection mode",
                &hotkeys.selection_mode,
                &mut ids.selection_mode,
            ),
            (
                "Selected text",
                &hotkeys.selected_text,
                &mut ids.selected_text,
            ),
        ] {
            let Some(hotkey) = chord_hotkey(chord) else {
                errors.push(format!("{} is not a supported key", chord.to_text()));
                continue;
            };
            match manager.register(hotkey) {
                Ok(()) => {
                    *id_slot = Some(hotkey.id());
                    registered.push(hotkey);
                }
                Err(error) => errors.push(format!("{slot} {}: {error}", chord.to_text())),
            }
        }

        self.hotkey_manager = Some(manager);
        self.registered_hotkeys = registered;
        self.hotkey_ids = Some(ids);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    fn shell_event_for_hotkey(&self, id: u32) -> Option<ShellEvent> {
        let ids = self.hotkey_ids.as_ref()?;
        if id == ids.bar {
            Some(ShellEvent::Hotkey)
        } else if Some(id) == ids.selection_mode {
            Some(ShellEvent::SelectionModeHotkey)
        } else if Some(id) == ids.selected_text {
            Some(ShellEvent::SelectedTextHotkey)
        } else {
            None
        }
    }

    fn set_selection_mode(&mut self, active: bool) {
        self.selection.set_mode(active);
    }

    fn show_popup(&mut self, actions: &[String], at: Point) {
        let actions: Vec<slint::SharedString> = actions
            .iter()
            .map(|action| action.as_str().into())
            .collect();
        self.popup
            .set_actions(ModelRc::new(VecModel::from(actions)));
        if let Err(error) = self.popup.show() {
            eprintln!("could not show the Popup: {error}");
            return;
        }
        let size = self.popup.window().size();
        let area = primary_work_area();
        let x = (at.x + 16)
            .min(area.x + area.width as i32 - size.width as i32)
            .max(area.x);
        let y = (at.y + 16)
            .min(area.y + area.height as i32 - size.height as i32)
            .max(area.y);
        self.popup
            .window()
            .set_position(PhysicalPosition::new(x, y));
        self.popup
            .window()
            .with_winit_window(|window| window.focus_window());
    }

    fn hide_popup(&mut self) {
        if let Err(error) = self.popup.hide() {
            eprintln!("could not hide the Popup: {error}");
        }
    }

    fn popup_visible(&self) -> bool {
        self.popup.window().is_visible()
    }

    fn show_result(&mut self, text: &str, can_replace: bool) {
        self.result.set_result_text(text.into());
        self.result.set_can_replace(can_replace);
        if let Err(error) = self.result.show() {
            eprintln!("could not show the result window: {error}");
            return;
        }
        self.result
            .window()
            .with_winit_window(|window| window.focus_window());
    }

    fn set_result_status(&mut self, text: &str) {
        self.result.set_status(text.into());
    }

    fn hide_result(&mut self) {
        if let Err(error) = self.result.hide() {
            eprintln!("could not hide the result window: {error}");
        }
    }

    fn result_visible(&self) -> bool {
        self.result.window().is_visible()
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
            .set_selection_hotkey(settings.hotkeys.selection_mode.to_text().as_str().into());
        self.settings
            .set_selected_text_hotkey(settings.hotkeys.selected_text.to_text().as_str().into());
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

pub(crate) fn send_unicode(text: &str) -> bool {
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

/// Maps a Settings chord to the platform hotkey, when the key is supported.
fn chord_hotkey(chord: &Chord) -> Option<HotKey> {
    let mut modifiers = Modifiers::empty();
    if chord.ctrl {
        modifiers |= Modifiers::CONTROL;
    }
    if chord.alt {
        modifiers |= Modifiers::ALT;
    }
    if chord.shift {
        modifiers |= Modifiers::SHIFT;
    }
    if chord.win {
        modifiers |= Modifiers::META;
    }
    Some(HotKey::new(Some(modifiers), code_for(&chord.key)?))
}

fn code_for(key: &str) -> Option<Code> {
    match key {
        "SPACE" => return "Space".parse().ok(),
        "ENTER" => return "Enter".parse().ok(),
        "TAB" => return "Tab".parse().ok(),
        _ => {}
    }
    let name = if key.len() == 1 && key.chars().next()?.is_ascii_alphabetic() {
        format!("Key{key}")
    } else if key.len() == 1 && key.chars().next()?.is_ascii_digit() {
        format!("Digit{key}")
    } else {
        key.to_string()
    };
    name.parse().ok()
}

impl SelectionProbe for Desktop {
    fn uia_selection(&self, point: Point) -> UiaRead {
        self.selection.uia_selection(point)
    }

    fn classic_selection(&self, point: Point) -> Option<String> {
        self.selection.classic_selection(point)
    }

    fn surface(&self, point: Point) -> Surface {
        self.selection.surface(point)
    }

    fn clipboard_payload(&self) -> ClipboardPayload {
        self.selection.clipboard_payload()
    }

    fn simulate_copy(&mut self) -> Option<String> {
        self.selection.simulate_copy()
    }

    fn restore_clipboard(&mut self, prior: &ClipboardPayload) {
        self.selection.restore_clipboard(prior);
    }

    fn selection_target(&self, point: Point) -> Option<Target> {
        self.selection.selection_target(point)
    }

    fn selection_still_there(&self, target: Target, point: Point, text: &str) -> bool {
        self.selection.selection_still_there(target, point, text)
    }

    fn insert_into(&mut self, target: Target, text: &str) -> bool {
        self.selection.insert_into(target, text)
    }

    fn take_selection_release(&mut self) -> Option<Point> {
        self.selection.take_selection_release()
    }

    fn escape_pressed(&self) -> bool {
        self.selection.escape_pressed()
    }

    fn cursor(&self) -> Point {
        self.selection.cursor()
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
