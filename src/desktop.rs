use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Weak;
#[cfg(windows)]
use std::time::Duration;
use std::time::UNIX_EPOCH;

#[cfg(windows)]
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
#[cfg(windows)]
use global_hotkey::GlobalHotKeyManager;
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{
    CloseRequestResponse, Color, ComponentHandle, ModelRc, PhysicalPosition, PlatformError,
    VecModel,
};
#[cfg(windows)]
use slint::{PhysicalSize, Rgba8Pixel, SharedPixelBuffer};
#[cfg(windows)]
use windows::core::{w, PCWSTR, PWSTR};
#[cfg(windows)]
use windows::Win32::Foundation::CloseHandle;
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    GetObjectW, GetPixel, ReleaseDC, SelectObject, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    CAPTUREBLT, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, SRCCOPY,
};
#[cfg(windows)]
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
#[cfg(windows)]
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
#[cfg(windows)]
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, ILFree, SHGetFileInfoW, SHParseDisplayName, ShellExecuteW, SHFILEINFOW,
    SHGFI_ICON, SHGFI_LARGEICON, SHGFI_PIDL,
};
#[cfg(windows)]
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FILEOPENDIALOGOPTIONS, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_PATHMUSTEXIST, SIGDN_FILESYSPATH,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetIconInfo, HICON, ICONINFO, SW_SHOWNORMAL,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    VK_CONTROL, VK_V,
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowDisplayAffinity, GetWindowLongPtrW, GetWindowThreadProcessId,
    IsWindow, SetForegroundWindow, SetWindowDisplayAffinity, SetWindowLongPtrW, WindowFromPoint,
    GWL_EXSTYLE, WDA_EXCLUDEFROMCAPTURE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

use crate::actions::{Action, ActionIcon, EditorStep};
use crate::capture::{self, Capture};
#[cfg(windows)]
use crate::double_chord;
#[cfg(windows)]
use crate::hotkeys::Chord;
use crate::hotkeys::Hotkeys;
use crate::library::{DownloadCandidate, Favorite};
#[cfg(windows)]
use crate::loupe;
use crate::ocr::Models;
use crate::programs::{self, Program};
use crate::routing::Row as RoutedRow;
use crate::routing::{IconSource, LaunchTarget};
#[cfg(windows)]
use crate::selection::CurrentSelection;
#[cfg(windows)]
use crate::selection::Target;
use crate::selection::{ClipboardPayload, Point, ScreenRect, SelectionProbe, Surface, UiaRead};
use crate::settings::{Keywords, Sequences, Settings as SettingsData};
#[cfg(windows)]
use crate::win_double_chord::SequenceHook;
#[cfg(windows)]
use crate::win_selection::WindowsSelection;
use crate::{
    ActionEditor, ActionEntry, Bar, CaptureSurface, FavoriteEntry, Loupe, Popup, PopupEntry,
    PopupItem, ResultRow, ResultWindow, Settings, Shell, ShellEvent, ShellPlatform, TimerAlert,
    Tray, WorkArea,
};

#[cfg(windows)]
struct MagnifierLoupe {
    hwnd: HWND,
    last_source: Option<(i32, i32, i32, i32)>,
    last_size: (i32, i32),
}

#[cfg(windows)]
struct HotkeyIds {
    bar: u32,
    capture: Option<u32>,
    loupe: Option<u32>,
}

/// The virtual-screen bitmap and where it starts, kept while Capture is open.
struct ScreenCapture {
    origin: Point,
    capture: Capture,
}

/// Slint-backed platform: the Bar, Settings and tray windows plus the Bar hotkey.
pub struct Desktop {
    bar: Bar,
    popup: Popup,
    action_editor: ActionEditor,
    loupe: Loupe,
    result: ResultWindow,
    settings: Settings,
    tray: Tray,
    alert: TimerAlert,
    capture_surface: CaptureSurface,
    screen: Option<ScreenCapture>,
    #[cfg(windows)]
    selection: WindowsSelection,
    #[cfg(windows)]
    hotkey_manager: Option<GlobalHotKeyManager>,
    #[cfg(windows)]
    registered_hotkeys: Vec<HotKey>,
    #[cfg(windows)]
    hotkey_ids: Option<HotkeyIds>,
    #[cfg(windows)]
    sequence_hook: Option<SequenceHook>,
    #[cfg(windows)]
    previous_foreground: Option<HWND>,
    #[cfg(windows)]
    loupe_point: Option<Point>,
    #[cfg(windows)]
    loupe_magnifier: Option<MagnifierLoupe>,
    #[cfg(windows)]
    loupe_magnifier_failed: bool,
    icons: HashMap<IconSource, slint::Image>,
    #[cfg(windows)]
    clipboard_listener: crate::win_clipboard::ClipboardListener,
    #[cfg(target_os = "linux")]
    portal_events: std::sync::mpsc::Receiver<crate::ShellEvent>,
    #[cfg(target_os = "linux")]
    portal_sender: std::sync::mpsc::Sender<crate::ShellEvent>,
    #[cfg(target_os = "linux")]
    loupe_notice_shown: bool,
    #[cfg(target_os = "linux")]
    portal_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    #[cfg(target_os = "linux")]
    portal_hotkeys: Hotkeys,
    #[cfg(target_os = "linux")]
    portal_sequences: Sequences,
}

impl Desktop {
    pub fn new() -> Result<Self, PlatformError> {
        let bar = Bar::new()?;
        let popup = Popup::new()?;
        let action_editor = ActionEditor::new()?;
        let loupe = Loupe::new()?;
        let result = ResultWindow::new()?;
        let settings = Settings::new()?;
        let tray = Tray::new()?;
        if let Err(error) = tray.show() {
            eprintln!("could not show the tray icon: {error}");
        }
        let alert = TimerAlert::new()?;
        let capture_surface = CaptureSurface::new()?;
        let alert_weak = alert.as_weak();
        alert.on_dismissed(move || {
            if let Some(alert) = alert_weak.upgrade() {
                let _ = alert.hide();
            }
        });
        #[cfg(target_os = "linux")]
        let (portal_sender, portal_events) = std::sync::mpsc::channel();
        #[cfg(target_os = "linux")]
        crate::linux_portal::spawn_tray_watcher_check(portal_sender.clone());
        let desktop = Self {
            bar,
            popup,
            action_editor,
            loupe,
            result,
            settings,
            tray,
            alert,
            capture_surface,
            screen: None,
            #[cfg(windows)]
            selection: WindowsSelection::new(),
            #[cfg(windows)]
            hotkey_manager: None,
            #[cfg(windows)]
            registered_hotkeys: Vec::new(),
            #[cfg(windows)]
            hotkey_ids: None,
            #[cfg(windows)]
            sequence_hook: None,
            #[cfg(windows)]
            previous_foreground: None,
            #[cfg(windows)]
            loupe_point: None,
            #[cfg(windows)]
            loupe_magnifier: None,
            #[cfg(windows)]
            loupe_magnifier_failed: false,
            icons: HashMap::new(),
            #[cfg(windows)]
            clipboard_listener: crate::win_clipboard::ClipboardListener::start(),
            #[cfg(target_os = "linux")]
            portal_events,
            #[cfg(target_os = "linux")]
            portal_sender,
            #[cfg(target_os = "linux")]
            loupe_notice_shown: false,
            #[cfg(target_os = "linux")]
            portal_generation: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            #[cfg(target_os = "linux")]
            portal_hotkeys: Hotkeys::default(),
            #[cfg(target_os = "linux")]
            portal_sequences: Sequences::default(),
        };
        #[cfg(windows)]
        desktop.prime_popup_noactivate();
        Ok(desktop)
    }

    /// Creates the Popup's native window with WS_EX_NOACTIVATE already
    /// on it, so even the first automatic show cannot take keyboard
    /// focus from the app being read. Hiding rewrites the exstyle in
    /// winit, so the bit is reapplied after the prime hide too.
    #[cfg(windows)]
    fn prime_popup_noactivate(&self) {
        if !self.popup.window().has_winit_window() {
            let _ = self.popup.show();
        }
        self.set_popup_noactivate(true);
        if self.popup.window().is_visible() {
            let _ = self.popup.hide();
        }
        self.set_popup_noactivate(true);
    }

    /// Sets or clears WS_EX_NOACTIVATE on the Popup's native window.
    #[cfg(windows)]
    fn set_popup_noactivate(&self, noactivate: bool) {
        self.popup.window().with_winit_window(|window| unsafe {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let Ok(handle) = window.window_handle() else {
                return;
            };
            let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                return;
            };
            let hwnd = handle.hwnd.get() as HWND;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let styled = if noactivate {
                style | WS_EX_NOACTIVATE as isize
            } else {
                style & !(WS_EX_NOACTIVATE as isize)
            };
            if styled != style {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, styled);
            }
        });
    }

    /// Puts WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED on
    /// the Loupe's native window: never focused, and transparent to
    /// hit-testing so the cursor and clicks reach the app underneath.
    #[cfg(windows)]
    fn style_loupe(&self) {
        self.loupe.window().with_winit_window(|window| unsafe {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let Ok(handle) = window.window_handle() else {
                return;
            };
            let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                return;
            };
            let hwnd = handle.hwnd.get() as HWND;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let styled = style
                | WS_EX_NOACTIVATE as isize
                | WS_EX_TRANSPARENT as isize
                | WS_EX_LAYERED as isize;
            if styled != style {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, styled);
            }
            // The magnified surface must never include the Loupe
            // itself: centered on the cursor, it would magnify its
            // own window in a feedback loop.
            // Only when missing: re-setting it every show makes DWM
            // recompose the window, which reads as flicker.
            let mut affinity = 0u32;
            if GetWindowDisplayAffinity(hwnd, &mut affinity) != 0
                && affinity != WDA_EXCLUDEFROMCAPTURE
            {
                let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            }
        });
    }

    /// Windows Magnification API path: a live DWM magnifier child
    /// window follows the cursor, so movement and scrolling render
    /// from the composited screen surface with system smoothing —
    /// no per-frame capture, scaling, or repaint on our side.
    /// False when the API cannot be created: the Loupe stays hidden.
    #[cfg(windows)]
    fn magnifier_loupe(&mut self, at: Point, readout: bool, size: slint::PhysicalSize) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics;
        let scale = self.loupe.window().scale_factor();
        let border = scale.round().max(1.0) as i32;
        let strip = if readout {
            (24.0 * scale).round() as i32
        } else {
            0
        };
        let child_w = size.width as i32 - 2 * border;
        let child_h = size.height as i32 - 2 * border - strip;
        if child_w <= 0 || child_h <= 0 {
            return false;
        }
        if self.loupe_magnifier.is_none() {
            if !mag_initialize() {
                self.loupe_magnifier_failed = true;
                return false;
            }
            let mut parent: Option<*mut std::ffi::c_void> = None;
            self.loupe.window().with_winit_window(|window| {
                use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                if let Ok(handle) = window.window_handle() {
                    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                        parent = Some(handle.hwnd.get() as *mut std::ffi::c_void);
                    }
                }
            });
            let Some(parent) = parent else {
                self.loupe_magnifier_failed = true;
                return false;
            };
            let created = unsafe {
                windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
                    windows::core::w!("Magnifier"),
                    windows::core::PCWSTR::null(),
                    windows::Win32::UI::WindowsAndMessaging::WS_CHILD
                        | windows::Win32::UI::WindowsAndMessaging::WS_VISIBLE,
                    border,
                    border,
                    child_w,
                    child_h,
                    Some(windows::Win32::Foundation::HWND(parent)),
                    None,
                    None,
                    None,
                )
            };
            let Ok(hwnd) = created else {
                self.loupe_magnifier_failed = true;
                return false;
            };
            if hwnd.0.is_null() {
                self.loupe_magnifier_failed = true;
                return false;
            }
            self.loupe_magnifier = Some(MagnifierLoupe {
                hwnd: hwnd.0,
                last_source: None,
                last_size: (0, 0),
            });
            mag_set_smoothing(hwnd.0, false);
        }
        let source_w = ((child_w as f32 / 1.75).round() as i32).max(1);
        let source_h = ((child_h as f32 / 1.75).round() as i32).max(1);
        let hwnd = self.loupe_magnifier.as_ref().expect("created above").hwnd;
        let win = windows::Win32::Foundation::HWND(hwnd);
        let resized = self
            .loupe_magnifier
            .as_ref()
            .expect("created above")
            .last_size
            != (child_w, child_h);
        if resized {
            let _ = unsafe {
                windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                    win,
                    None,
                    border,
                    border,
                    child_w,
                    child_h,
                    windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE
                        | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
                )
            };
            let radius = (8.0 * scale).round() as i32;
            let region = unsafe {
                windows::Win32::Graphics::Gdi::CreateRoundRectRgn(
                    0,
                    0,
                    child_w + 1,
                    child_h + 1,
                    2 * radius,
                    2 * radius,
                )
            };
            let _ = unsafe { windows::Win32::Graphics::Gdi::SetWindowRgn(win, Some(region), true) };
            let transform = MagAffine {
                m: [
                    [child_w as f32 / source_w as f32, 0.0, 0.0],
                    [0.0, child_h as f32 / source_h as f32, 0.0],
                    [0.0, 0.0, 1.0],
                ],
            };
            if unsafe { MagSetWindowTransform(hwnd, &transform) } == 0 {
                let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::DestroyWindow(win) };
                self.loupe_magnifier = None;
                self.loupe_magnifier_failed = true;
                return false;
            }
            self.loupe_magnifier
                .as_mut()
                .expect("created above")
                .last_size = (child_w, child_h);
        }
        let (vx, vw) = unsafe {
            (
                GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_XVIRTUALSCREEN),
                GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXVIRTUALSCREEN),
            )
        };
        let (vy, vh) = unsafe {
            (
                GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_YVIRTUALSCREEN),
                GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CYVIRTUALSCREEN),
            )
        };
        let left = (at.x - source_w / 2).clamp(vx, (vx + vw - source_w).max(vx));
        let top = (at.y - source_h / 2).clamp(vy, (vy + vh - source_h).max(vy));
        let rect = (left, top, left + source_w, top + source_h);
        if self
            .loupe_magnifier
            .as_ref()
            .expect("created above")
            .last_source
            != Some(rect)
        {
            let source = RECT {
                left: rect.0,
                top: rect.1,
                right: rect.2,
                bottom: rect.3,
            };
            if unsafe { MagSetWindowSource(hwnd, &source) } == 0 {
                let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::DestroyWindow(win) };
                self.loupe_magnifier = None;
                self.loupe_magnifier_failed = true;
                return false;
            }
            self.loupe_magnifier
                .as_mut()
                .expect("created above")
                .last_source = Some(rect);
        }
        true
    }

    /// The next shell event delivered by a portal thread, if any.
    #[cfg(target_os = "linux")]
    pub fn take_portal_event(&mut self) -> Option<ShellEvent> {
        self.portal_events.try_recv().ok()
    }

    /// Re-plans the portal shortcuts from the stored hotkeys and Popup
    /// sequence and respawns their thread; the generation bump retires
    /// the previous session (shortcut: during the brief overlap both
    /// sessions may answer, until the old thread notices within 25 ms).
    #[cfg(target_os = "linux")]
    fn spawn_portal_shortcuts(&mut self) -> Result<(), String> {
        self.portal_generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (plan, refusals) =
            crate::linux_portal::shortcut_plan(&self.portal_hotkeys, &self.portal_sequences);
        crate::linux_portal::spawn_portal_shortcuts(
            self.portal_sender.clone(),
            plan,
            refusals,
            self.portal_sequences.window_ms,
            self.portal_generation.clone(),
        )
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
        self.settings.on_favorite_added(move |name, target| {
            dispatch(
                &weak,
                ShellEvent::FavoriteAdded {
                    name: name.to_string(),
                    target: target.to_string(),
                },
            );
        });

        let weak = shell.clone();
        self.settings.on_favorite_removed(move |index| {
            dispatch(&weak, ShellEvent::FavoriteRemoved(index as usize));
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
        self.settings.on_speech_provider_selected(move |index| {
            dispatch(&weak, ShellEvent::SpeechProviderSelected(index as usize));
        });

        let weak = shell.clone();
        self.settings.on_speech_voice_selected(move |index| {
            dispatch(&weak, ShellEvent::SpeechVoiceSelected(index as usize));
        });

        let weak = shell.clone();
        self.settings.on_speech_voices_requested(move || {
            dispatch(&weak, ShellEvent::SpeechVoicesRequested);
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
        self.settings.on_caps_edited(move |clipboard, capture| {
            dispatch(
                &weak,
                ShellEvent::ListsCapsChanged {
                    clipboard: clipboard.to_string(),
                    capture: capture.to_string(),
                },
            );
        });

        let weak = shell.clone();
        self.settings
            .on_sequences_edited(move |enabled, window_ms, action| {
                dispatch(
                    &weak,
                    ShellEvent::SequencesChanged {
                        enabled,
                        window_ms,
                        action: action.to_string(),
                    },
                );
            });

        let weak = shell.clone();
        self.settings.on_auto_popup_edited(move |enabled| {
            dispatch(&weak, ShellEvent::AutoPopupChanged(enabled));
        });

        let weak = shell.clone();
        self.settings.on_autostart_edited(move |enabled| {
            dispatch(&weak, ShellEvent::AutostartChanged(enabled));
        });

        let weak = shell.clone();
        self.settings.on_hotkeys_edited(move |hotkeys| {
            dispatch(
                &weak,
                ShellEvent::HotkeysChanged {
                    bar: hotkeys.bar.to_string(),
                    capture: hotkeys.capture.to_string(),
                    loupe: hotkeys.loupe.to_string(),
                    double_press: hotkeys.double_press.to_string(),
                },
            );
        });

        let weak = shell.clone();
        self.settings.on_ocr_model_chosen(move |model| {
            if let Some(model) = crate::ocr::OcrModel::parse(&model) {
                dispatch(&weak, ShellEvent::OcrModelChanged(model));
            }
        });

        let weak = shell.clone();
        self.settings.on_ocr_download_requested(move |model| {
            if let Some(model) = crate::ocr::OcrModel::parse(&model) {
                dispatch(&weak, ShellEvent::OcrDownload(model));
            }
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
        self.popup.on_new_action_requested(move || {
            dispatch(&weak, ShellEvent::NewAction);
        });

        let weak = shell.clone();
        self.action_editor.on_icon_chosen(move |key| {
            dispatch(&weak, ShellEvent::ActionIconChosen(key.to_string()));
        });

        let weak = shell.clone();
        self.action_editor.on_svg_upload_requested(move || {
            dispatch(&weak, ShellEvent::ActionSvgUpload);
        });

        let weak = shell.clone();
        self.action_editor.on_back_requested(move || {
            dispatch(&weak, ShellEvent::ActionEditorBack);
        });

        let weak = shell.clone();
        self.action_editor.on_cancelled(move || {
            dispatch(&weak, ShellEvent::ActionEditorCancelled);
        });

        let weak = shell.clone();
        self.action_editor.on_saved(move |name, instruction| {
            dispatch(
                &weak,
                ShellEvent::ActionCreated {
                    name: name.to_string(),
                    instruction: instruction.to_string(),
                },
            );
        });

        let weak = shell.clone();
        self.action_editor.window().on_close_requested(move || {
            dispatch(&weak, ShellEvent::ActionEditorCancelled);
            CloseRequestResponse::HideWindow
        });

        let weak = shell.clone();
        self.settings
            .on_action_instruction_edited(move |index, instruction| {
                dispatch(
                    &weak,
                    ShellEvent::ActionInstructionEdited {
                        index: index as usize,
                        instruction: instruction.to_string(),
                    },
                );
            });

        let weak = shell.clone();
        self.settings.on_action_removed(move |index| {
            dispatch(&weak, ShellEvent::ActionRemoved(index as usize));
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
        self.result.on_listen_requested(move || {
            dispatch(&weak, ShellEvent::ResultListen);
        });

        let weak = shell.clone();
        self.result.on_replace_requested(move || {
            dispatch(&weak, ShellEvent::ResultReplace);
        });

        let weak = shell.clone();
        self.capture_surface.on_completed(move |x1, y1, x2, y2| {
            let Some(shell) = weak.upgrade() else {
                return;
            };
            let finished = shell
                .borrow_mut()
                .platform_mut()
                .finish_capture((x1, y1), (x2, y2));
            if let Some((capture, at)) = finished {
                shell
                    .borrow_mut()
                    .handle(ShellEvent::CaptureDelimited { capture, at });
            }
        });

        let weak = shell.clone();
        self.capture_surface.on_cancelled(move || {
            if let Some(shell) = weak.upgrade() {
                shell.borrow_mut().platform_mut().hide_capture();
            }
        });

        let weak = shell.clone();
        self.capture_surface
            .window()
            .on_winit_window_event(move |_, event| {
                if let winit::event::WindowEvent::Focused(false) = event {
                    if let Some(shell) = weak.upgrade() {
                        shell.borrow_mut().platform_mut().hide_capture();
                    }
                }
                EventResult::Propagate
            });

        let weak = shell;
        self.result.window().on_close_requested(move || {
            dispatch(&weak, ShellEvent::ResultClosed);
            CloseRequestResponse::HideWindow
        });
    }

    /// Crops the stored virtual-screen bitmap to the finished drag and
    /// answers where the Popup should open, in screen coordinates.
    fn finish_capture(&mut self, start: (f32, f32), end: (f32, f32)) -> Option<(Capture, Point)> {
        let screen = self.screen.take()?;
        let scale = self.capture_surface.window().scale_factor();
        let physical = |logical: f32| (logical * scale).round() as i32;
        let Some(rect) = capture::clamp_rect(
            screen.capture.width,
            screen.capture.height,
            (physical(start.0), physical(start.1)),
            (physical(end.0), physical(end.1)),
        ) else {
            self.hide_capture();
            return None;
        };
        let Some(cropped) = capture::crop(&screen.capture, rect) else {
            self.hide_capture();
            return None;
        };
        let at = Point {
            x: screen.origin.x + rect.x as i32 + rect.width as i32,
            y: screen.origin.y + rect.y as i32 + rect.height as i32,
        };
        self.hide_capture();
        Some((cropped, at))
    }

    fn hide_capture(&mut self) {
        self.screen = None;
        if let Err(error) = self.capture_surface.hide() {
            eprintln!("could not hide the Capture surface: {error}");
        }
    }

    fn icon(&mut self, source: Option<&IconSource>) -> slint::Image {
        let Some(source) = source else {
            return slint::Image::default();
        };
        if let Some(image) = self.icons.get(source) {
            return image.clone();
        }
        #[cfg(windows)]
        let image = shell_icon(source).unwrap_or_default();
        #[cfg(not(windows))]
        let image = match source {
            IconSource::File(path) => slint::Image::load_from_path(path).unwrap_or_default(),
            IconSource::AppId(_) => slint::Image::default(),
        };
        // Bounded cache: past the cap, drop it wholesale and let the
        // visible rows refill it instead of retaining every icon forever.
        if self.icons.len() >= 256 {
            self.icons.clear();
        }
        self.icons.insert(source.clone(), image.clone());
        image
    }
}

fn dispatch(shell: &Weak<RefCell<Shell<Desktop>>>, event: ShellEvent) {
    if let Some(shell) = shell.upgrade() {
        shell.borrow_mut().handle(event);
    }
}

/// The Popup and Settings carry built-in icons as a key and user SVGs as an
/// image loaded from the file the user picked.
fn icon_parts(icon: &ActionIcon) -> (slint::SharedString, slint::Image, bool) {
    match icon {
        ActionIcon::Builtin(key) => (key.as_str().into(), slint::Image::default(), false),
        ActionIcon::Svg(path) => (
            "".into(),
            slint::Image::load_from_path(path).unwrap_or_default(),
            true,
        ),
    }
}

/// The native file picker for a user-supplied SVG icon.
#[cfg(windows)]
fn pick_svg_dialog() -> Option<PathBuf> {
    unsafe {
        let uninitialize = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| {
            let dialog: IFileOpenDialog = CoCreateInstance(
                &FileOpenDialog,
                None::<&windows::core::IUnknown>,
                CLSCTX_INPROC_SERVER,
            )
            .ok()?;
            let _ = dialog.SetTitle(w!("Choose an SVG icon"));
            let filters = [COMDLG_FILTERSPEC {
                pszName: w!("SVG images"),
                pszSpec: w!("*.svg"),
            }];
            let _ = dialog.SetFileTypes(&filters);
            let options = dialog.GetOptions().ok()?;
            let _ = dialog.SetOptions(FILEOPENDIALOGOPTIONS(
                options.0 | FOS_FILEMUSTEXIST.0 | FOS_PATHMUSTEXIST.0 | FOS_FORCEFILESYSTEM.0,
            ));
            if dialog.Show(None).is_err() {
                return None;
            }
            let item = dialog.GetResult().ok()?;
            let display = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            if display.0.is_null() {
                return None;
            }
            let mut length = 0usize;
            while *display.0.add(length) != 0 {
                length += 1;
            }
            let path = PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(
                display.0, length,
            )));
            CoTaskMemFree(Some(display.0 as *const _));
            Some(path)
        })();
        if uninitialize {
            CoUninitialize();
        }
        result
    }
}

impl ShellPlatform for Desktop {
    #[cfg(windows)]
    fn register_hotkeys(&mut self, hotkeys: &Hotkeys) -> Result<(), String> {
        if let Some(manager) = self.hotkey_manager.take() {
            let _ = manager.unregister_all(&self.registered_hotkeys);
        }
        self.registered_hotkeys.clear();
        self.hotkey_ids = None;

        let manager =
            GlobalHotKeyManager::new().map_err(|error| format!("hotkey manager: {error}"))?;
        let bar = chord_hotkey(&hotkeys.bar)
            .ok_or_else(|| format!("Bar {} is not a supported key", hotkeys.bar.to_text()))?;
        manager
            .register(bar)
            .map_err(|error| format!("Bar {}: {error}", hotkeys.bar.to_text()))?;
        let mut ids = HotkeyIds {
            bar: bar.id(),
            capture: None,
            loupe: None,
        };
        let mut registered = vec![bar];
        let mut errors = Vec::new();

        for (slot, chord, id_slot) in [
            ("Capture", &hotkeys.capture, &mut ids.capture),
            ("Loupe", &hotkeys.loupe, &mut ids.loupe),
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

    #[cfg(target_os = "linux")]
    fn register_hotkeys(&mut self, hotkeys: &Hotkeys) -> Result<(), String> {
        self.portal_hotkeys = hotkeys.clone();
        self.spawn_portal_shortcuts()
    }

    #[cfg(target_os = "linux")]
    fn shell_event_for_hotkey(&self, id: u32) -> Option<ShellEvent> {
        crate::linux_portal::event_for_portal_id(id)
    }

    #[cfg(target_os = "linux")]
    fn set_sequences(&mut self, sequences: &Sequences) -> Result<(), String> {
        // Portal-counted instead of a keyboard hook: the stored snapshot is
        // re-planned on the next spawn, with the 200-500 ms window carried
        // by Sequences. Ctrl+C is refused by the plan, never bound.
        self.portal_sequences = sequences.clone();
        self.spawn_portal_shortcuts()
    }

    #[cfg(target_os = "linux")]
    fn take_sequence_fired(&mut self) -> bool {
        false
    }

    #[cfg(target_os = "linux")]
    fn show_loupe(&mut self, _at: Point, _readout: bool) -> bool {
        if !self.loupe_notice_shown {
            self.loupe_notice_shown = true;
            self.show_result(&crate::linux_portal::unavailable_notice("the Loupe"), false);
        }
        false
    }

    #[cfg(target_os = "linux")]
    fn set_picker(&mut self, _active: bool) {}

    #[cfg(target_os = "linux")]
    fn take_pick_click(&mut self) -> Option<Point> {
        None
    }

    #[cfg(target_os = "linux")]
    fn pick_pixel(&self, _point: Point) -> Option<(u8, u8, u8)> {
        None
    }

    #[cfg(target_os = "linux")]
    fn begin_capture(&mut self) -> bool {
        // The desktop's own area selection; the Capture arrives as an event.
        crate::linux_portal::spawn_capture_request(self.portal_sender.clone())
    }

    #[cfg(target_os = "linux")]
    fn clipboard_monitoring(&self) -> bool {
        // Honest unavailable state: ashpd's Clipboard portal needs an
        // InputCapture/RemoteDesktop session, so no standalone Linux
        // Clipboard feed exists here. The Bar shows the notice from
        // ticket 12 instead of an empty list.
        false
    }

    #[cfg(target_os = "linux")]
    fn set_autostart(&mut self, enabled: bool) -> Result<(), String> {
        crate::linux_autostart::set_enabled(enabled)
    }

    #[cfg(target_os = "linux")]
    fn autostart_state(&self) -> Option<bool> {
        crate::linux_autostart::current_state()
    }

    #[cfg(target_os = "linux")]
    fn pick_svg_file(&mut self) -> Option<PathBuf> {
        // The desktop's own chooser; the shell validates the SVG after.
        crate::linux_portal::pick_svg_file_blocking()
    }

    #[cfg(target_os = "linux")]
    fn insert_text(&mut self, _text: &str) -> bool {
        // No insertion without copy on this desktop; the shell copies instead.
        false
    }

    #[cfg(target_os = "linux")]
    fn download_candidates(&mut self) -> Vec<DownloadCandidate> {
        let Some(home) = std::env::var_os("HOME") else {
            return Vec::new();
        };
        let Ok(entries) = std::fs::read_dir(PathBuf::from(home).join("Downloads")) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let metadata = entry.metadata().ok()?;
                if !metadata.is_file() {
                    return None;
                }
                let modified_ms = metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map(|elapsed| elapsed.as_millis() as u64)
                    .unwrap_or_default();
                Some(DownloadCandidate {
                    path: entry.path(),
                    size: metadata.len(),
                    modified_ms,
                })
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    fn open_item(&mut self, target: &LaunchTarget) {
        let spawned = match target {
            LaunchTarget::Path(path) if path.extension().is_some_and(|ext| ext == "desktop") => {
                match crate::linux_programs::launch_command(path) {
                    Some(command) => std::process::Command::new("sh")
                        .arg("-c")
                        .arg(command)
                        .spawn(),
                    None => return,
                }
            }
            LaunchTarget::Path(path) => std::process::Command::new("xdg-open").arg(path).spawn(),
            LaunchTarget::Url(url) => std::process::Command::new("xdg-open").arg(url).spawn(),
            LaunchTarget::AppId(id) => std::process::Command::new("xdg-open").arg(id).spawn(),
        };
        if let Err(error) = spawned {
            eprintln!("could not open the item: {error}");
        }
    }

    #[cfg(target_os = "linux")]
    fn foreground_app(&mut self) -> Option<PathBuf> {
        // The desktop does not expose other windows; Recents learns only
        // from items opened through the Bar.
        None
    }
    #[cfg(windows)]
    fn shell_event_for_hotkey(&self, id: u32) -> Option<ShellEvent> {
        let ids = self.hotkey_ids.as_ref()?;
        if id == ids.bar {
            Some(ShellEvent::Hotkey)
        } else if Some(id) == ids.capture {
            Some(ShellEvent::CaptureHotkey)
        } else if Some(id) == ids.loupe {
            Some(ShellEvent::LoupeHotkey)
        } else {
            None
        }
    }

    #[cfg(windows)]
    fn set_sequences(&mut self, sequences: &Sequences) -> Result<(), String> {
        self.sequence_hook = None;
        if sequences.enabled {
            let binding = double_chord::binding_for(&sequences.chord, sequences.window_ms)
                .ok_or_else(|| {
                    format!(
                        "{} is not a supported sequence key",
                        sequences.chord.to_text()
                    )
                })?;
            self.sequence_hook = Some(SequenceHook::install(binding)?);
        }
        Ok(())
    }

    #[cfg(windows)]
    fn take_sequence_fired(&mut self) -> bool {
        self.sequence_hook
            .as_mut()
            .is_some_and(SequenceHook::take_fired)
    }

    #[cfg(windows)]
    fn set_auto_popup_watch(&mut self, active: bool) {
        self.selection.set_watch(active);
    }

    fn show_popup(&mut self, entries: &[PopupItem], new_action: bool, at: Point, activate: bool) {
        let entries: Vec<PopupEntry> = entries
            .iter()
            .map(|entry| {
                let (icon_key, icon_image, has_svg) = icon_parts(&entry.icon);
                PopupEntry {
                    name: entry.name.as_str().into(),
                    icon_key,
                    icon_image,
                    has_svg,
                    enabled: entry.enabled,
                }
            })
            .collect();
        self.popup
            .set_actions(ModelRc::new(VecModel::from(entries)));
        self.popup.set_new_action(new_action);
        // Before the show, not after: the automatic Popup must never
        // take the keyboard focus from the app being read, and a show
        // that activated first would already have stolen it. The
        // legacy activated path clears the bit again before its show.
        #[cfg(windows)]
        self.set_popup_noactivate(!activate);
        if let Err(error) = self.popup.show() {
            eprintln!("could not show the Popup: {error}");
            return;
        }
        let size = self.popup.window().size();
        let (x, y) = anchored_position(at, size.width, size.height);
        self.popup
            .window()
            .set_position(PhysicalPosition::new(x, y));
        // Reapplied after the show as well, in case the native window
        // was only created by this show.
        #[cfg(windows)]
        self.set_popup_noactivate(!activate);
        if activate {
            self.popup
                .window()
                .with_winit_window(|window| window.focus_window());
        }
    }

    fn hide_popup(&mut self) {
        if let Err(error) = self.popup.hide() {
            eprintln!("could not hide the Popup: {error}");
        }
        // winit rewrites the exstyle on hide; leave WS_EX_NOACTIVATE on
        // so the next automatic show starts non-activating. An
        // activated legacy show clears it before showing again.
        #[cfg(windows)]
        self.set_popup_noactivate(true);
    }

    fn popup_visible(&self) -> bool {
        self.popup.window().is_visible()
    }

    fn popup_bounds(&self) -> Option<ScreenRect> {
        if !self.popup_visible() {
            return None;
        }
        let size = self.popup.window().size();
        let mut bounds = None;
        self.popup.window().with_winit_window(|window| {
            if let Ok(position) = window.inner_position() {
                bounds = Some(ScreenRect {
                    x: position.x,
                    y: position.y,
                    width: size.width,
                    height: size.height,
                });
            }
        });
        bounds
    }

    #[cfg(windows)]
    fn show_loupe(&mut self, at: Point, readout: bool) -> bool {
        // The toolkit's own windows are never magnified: the frame is skipped
        // instead of capturing the Loupe or the Bar underneath the cursor.
        if toolkit_window_at(at) {
            self.hide_loupe();
            return false;
        }
        // The Magnification API renders the live screen surface
        // itself, so no capture or repaint of ours can flicker or
        // go stale: scrolling under a still cursor just works.
        let size = self.loupe.window().size();
        if self.loupe_magnifier_failed || !self.magnifier_loupe(at, readout, size) {
            self.hide_loupe();
            return false;
        }
        let (x, y) =
            loupe::centered_position(at, size.width as i32, size.height as i32, work_area_at(at));
        if self.loupe_point != Some(at) {
            self.loupe
                .window()
                .set_position(PhysicalPosition::new(x, y));
        }
        self.loupe_point = Some(at);
        self.loupe.set_readout_visible(readout);
        if readout {
            if let Some(pixel) = pixel_at(at) {
                let hex = loupe::hex(pixel);
                self.loupe.set_readout(hex.as_str().into());
            }
        }
        if !self.loupe.window().is_visible() {
            // Before the show: winit rewrites the exstyle on hide, so
            // the click-through bits from a previous appearance may be
            // gone by now.
            self.style_loupe();
            if let Err(error) = self.loupe.show() {
                eprintln!("could not show the Loupe: {error}");
            }
        }
        // Every show: the Loupe sits under the cursor, so it must never
        // take focus, hit-test, or block clicks meant for the app below.
        self.style_loupe();
        true
    }

    #[cfg(windows)]
    fn hide_loupe(&mut self) {
        if self.loupe.window().is_visible() {
            if let Err(error) = self.loupe.hide() {
                eprintln!("could not hide the Loupe: {error}");
            }
        }
        self.loupe_point = None;
    }

    #[cfg(target_os = "linux")]
    fn hide_loupe(&mut self) {
        self.loupe_notice_shown = false;
        if self.loupe.window().is_visible() {
            if let Err(error) = self.loupe.hide() {
                eprintln!("could not hide the Loupe: {error}");
            }
        }
    }
    #[cfg(windows)]
    fn set_picker(&mut self, active: bool) {
        self.selection.set_picker(active);
    }

    #[cfg(windows)]
    fn take_pick_click(&mut self) -> Option<Point> {
        self.selection.take_pick_click()
    }

    #[cfg(windows)]
    fn pick_pixel(&self, point: Point) -> Option<(u8, u8, u8)> {
        if toolkit_window_at(point) {
            return None;
        }
        pixel_at(point)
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

    fn show_result_at(&mut self, text: &str, can_replace: bool, at: Point) {
        self.show_result(text, can_replace);
        let size = self.result.window().size();
        let (x, y) = anchored_position(at, size.width, size.height);
        self.result
            .window()
            .set_position(PhysicalPosition::new(x, y));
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

    #[cfg(windows)]
    fn begin_capture(&mut self) -> bool {
        let Some((origin, capture)) = grab_virtual_screen() else {
            eprintln!("the Capture could not read the virtual screen");
            return false;
        };
        let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            &capture.rgba,
            capture.width,
            capture.height,
        );
        let image = slint::Image::from_rgba8(buffer);
        self.capture_surface.set_image(image);
        self.capture_surface.set_selecting(false);
        self.capture_surface.set_start_x(0.0);
        self.capture_surface.set_start_y(0.0);
        self.capture_surface.set_end_x(0.0);
        self.capture_surface.set_end_y(0.0);
        self.capture_surface.set_kb_active(false);
        self.capture_surface.set_anchor_set(false);
        let width = capture.width;
        let height = capture.height;
        self.screen = Some(ScreenCapture { origin, capture });
        if let Err(error) = self.capture_surface.show() {
            eprintln!("could not show the Capture surface: {error}");
            self.screen = None;
            return false;
        }
        self.capture_surface
            .window()
            .set_position(PhysicalPosition::new(origin.x, origin.y));
        self.capture_surface
            .window()
            .set_size(PhysicalSize::new(width, height));
        self.capture_surface
            .window()
            .with_winit_window(|window| window.focus_window());
        true
    }

    #[cfg(windows)]
    fn clipboard_change(&mut self) -> Option<crate::lists::ClipboardObservation> {
        if !self.clipboard_listener.take_pending() {
            return None;
        }
        let payload = self.selection.clipboard_payload();
        self.clipboard_listener.observe(payload)
    }

    #[cfg(windows)]
    fn clipboard_sequence(&self) -> u32 {
        self.clipboard_listener.sequence()
    }

    #[cfg(windows)]
    fn clipboard_monitoring(&self) -> bool {
        self.clipboard_listener.available()
    }

    fn copy_image(&mut self, capture: &Capture) -> bool {
        let image = arboard::ImageData {
            width: capture.width as usize,
            height: capture.height as usize,
            bytes: std::borrow::Cow::Owned(capture.rgba.clone()),
        };
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_image(image)) {
            Ok(()) => true,
            Err(error) => {
                eprintln!("could not copy the Capture image: {error}");
                false
            }
        }
    }

    #[cfg(windows)]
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

    #[cfg(target_os = "linux")]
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
            .map(|row| {
                let icon = self.icon(row.icon.as_ref());
                let has_icon = icon.size().width > 0;
                ResultRow {
                    title: row.title.as_str().into(),
                    subtitle: row.subtitle.as_str().into(),
                    icon,
                    has_icon,
                    swatch: row
                        .swatch
                        .map(|(red, green, blue)| Color::from_rgb_u8(red, green, blue))
                        .unwrap_or_else(|| Color::from_argb_u8(0, 0, 0, 0)),
                    has_swatch: row.swatch.is_some(),
                }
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

    #[cfg(windows)]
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
        if insert_via_paste(text) {
            // Long text: write it to the Clipboard, paste with Ctrl+V,
            // then put the prior Clipboard text back (best effort; only
            // text is restored). Our own writes are kept out of the
            // Clipboard list by sequence suppression in the shell.
            let prior = <Self as SelectionProbe>::clipboard_payload(self);
            let before = self.clipboard_listener.sequence();
            self.copy_text(text);
            for _ in 0..10 {
                if self.clipboard_listener.sequence() != before {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            if !send_paste() {
                return false;
            }
            // Give the target a moment to read the paste before the prior
            // Clipboard text goes back.
            std::thread::sleep(Duration::from_millis(50));
            if let ClipboardPayload::Text(prior_text) = prior {
                self.copy_text(&prior_text);
            }
            true
        } else {
            send_unicode(text)
        }
    }

    fn show_timer_alert(&mut self, message: &str) {
        self.alert.set_message(message.into());
        // Grow with the wrapped message (about 24 chars per line at this
        // width) so long text keeps Dismiss on screen; the .slint height
        // cannot depend on the laid-out Text height without a binding loop.
        let lines = message.chars().count().div_ceil(24).clamp(1, 8);
        let scale = self.alert.window().scale_factor();
        self.alert.window().set_size(slint::PhysicalSize::new(
            (340.0 * scale).round() as u32,
            ((132.0 + (lines - 1) as f32 * 26.0) * scale).round() as u32,
        ));
        let area = primary_work_area();
        let size = self.alert.window().size();
        self.alert.window().set_position(PhysicalPosition::new(
            area.x + (area.width as i32 - size.width as i32) / 2,
            area.y + (area.height as i32 - size.height as i32) / 2,
        ));
        if let Err(error) = self.alert.show() {
            eprintln!("could not show the Timer alert: {error}");
        }
        self.alert
            .window()
            .with_winit_window(|window| window.focus_window());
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
            .set_bar_hotkey(settings.hotkeys.bar.to_text().as_str().into());
        self.settings
            .set_capture_hotkey(settings.hotkeys.capture.to_text().as_str().into());
        self.settings
            .set_loupe_hotkey(settings.hotkeys.loupe.to_text().as_str().into());
        self.settings
            .set_double_press_hotkey(settings.hotkeys.double_press.to_text().as_str().into());
        #[cfg(target_os = "linux")]
        {
            self.settings.set_linux_available(true);
            self.settings.set_autostart_enabled(
                self.autostart_state().unwrap_or(settings.autostart_enabled),
            );
        }
        self.settings
            .set_clipboard_capacity(settings.clipboard_cap.to_string().as_str().into());
        self.settings
            .set_capture_capacity(settings.capture_cap.to_string().as_str().into());
        self.settings
            .set_sequence_enabled(settings.sequences.enabled);
        self.settings
            .set_sequence_window(f32::from(settings.sequences.window_ms));
        self.settings
            .set_sequence_action_name(settings.sequences.direct_action.as_str().into());
        self.settings
            .set_auto_popup_enabled(settings.auto_popup_enabled);
        self.settings
            .set_ocr_active(settings.ocr_model.label().into());
        self.settings.set_ocr_status("".into());
        self.settings
            .set_llm_endpoint(settings.llm.endpoint.as_str().into());
        self.settings
            .set_llm_model(settings.llm.model.as_str().into());
        // The stored key is never echoed back into the form.
        self.settings.set_llm_api_key("".into());
        self.settings.set_llm_status("".into());
        self.settings
            .set_speech_provider_index(settings.speech.provider.index() as i32);
        self.settings.set_speech_voices(ModelRc::new(VecModel::from(
            Vec::<slint::SharedString>::new(),
        )));
        self.settings.set_speech_voice_index(0);
        self.settings.set_speech_status("".into());
        if let Err(error) = self.settings.show() {
            eprintln!("could not show Settings: {error}");
        }
        self.settings
            .window()
            .with_winit_window(|window| window.focus_window());
    }

    fn show_speech_voices(&mut self, voices: &[String], selected: Option<&str>, status: &str) {
        let model: Vec<slint::SharedString> =
            voices.iter().map(|voice| voice.as_str().into()).collect();
        self.settings
            .set_speech_voices(ModelRc::new(VecModel::from(model)));
        let index = selected
            .and_then(|selected| voices.iter().position(|voice| voice == selected))
            .unwrap_or(0);
        self.settings.set_speech_voice_index(index as i32);
        self.settings.set_speech_status(status.into());
    }

    fn show_speech_status(&mut self, text: &str) {
        self.settings.set_speech_status(text.into());
    }

    fn show_favorite_error(&mut self, text: &str) {
        self.settings.set_favorite_error(text.into());
    }

    fn show_favorites(&mut self, favorites: &[Favorite]) {
        let rows: Vec<FavoriteEntry> = favorites
            .iter()
            .map(|favorite| {
                let target = match &favorite.target {
                    LaunchTarget::Path(path) => path.to_string_lossy().into_owned(),
                    LaunchTarget::Url(url) => url.clone(),
                    LaunchTarget::AppId(id) => id.clone(),
                };
                FavoriteEntry {
                    name: favorite.name.as_str().into(),
                    target: target.as_str().into(),
                }
            })
            .collect();
        self.settings
            .set_favorites(ModelRc::new(VecModel::from(rows)));
    }

    fn show_actions(&mut self, actions: &[Action]) {
        let rows: Vec<ActionEntry> = actions
            .iter()
            .map(|action| {
                let (icon_key, icon_image, has_svg) = icon_parts(&action.icon);
                ActionEntry {
                    name: action.name.as_str().into(),
                    instruction: action.instruction.as_str().into(),
                    icon_key,
                    icon_image,
                    has_svg,
                }
            })
            .collect();
        self.settings
            .set_actions(ModelRc::new(VecModel::from(rows)));
        self.settings
            .set_sequence_actions(ModelRc::new(VecModel::from(
                actions
                    .iter()
                    .map(|action| action.name.as_str().into())
                    .collect::<Vec<slint::SharedString>>(),
            )));
        let target = self.settings.get_sequence_action_name().to_string();
        // -1 when the configured Action no longer exists: Settings shows
        // no selection instead of pointing at an Action the chord would
        // not run.
        let index = crate::actions::direct_action_index(actions, &target)
            .map(|index| index as i32)
            .unwrap_or(-1);
        self.settings.set_sequence_action_index(index);
    }

    fn show_action_editor(&mut self, step: EditorStep, icon: Option<&ActionIcon>) {
        let icons: Vec<slint::SharedString> = crate::actions::BUILTIN_ICONS
            .iter()
            .map(|key| (*key).into())
            .collect();
        self.action_editor
            .set_builtin_icons(ModelRc::new(VecModel::from(icons)));
        self.action_editor.set_error_text("".into());
        let (icon_key, icon_image, has_svg) = match icon {
            Some(icon) => icon_parts(icon),
            None => (
                slint::SharedString::default(),
                slint::Image::default(),
                false,
            ),
        };
        self.action_editor.set_icon_key(icon_key);
        self.action_editor.set_icon_image(icon_image);
        self.action_editor.set_has_svg(has_svg);
        if step == EditorStep::ChooseIcon {
            self.action_editor.set_step(1);
            self.action_editor.set_action_name("".into());
            self.action_editor.set_action_instruction("".into());
        } else {
            self.action_editor.set_step(2);
        }
        if let Err(error) = self.action_editor.show() {
            eprintln!("could not show the Action editor: {error}");
            return;
        }
        self.action_editor
            .window()
            .with_winit_window(|window| window.focus_window());
    }

    fn show_action_editor_error(&mut self, text: &str) {
        self.action_editor.set_error_text(text.into());
    }

    fn hide_action_editor(&mut self) {
        if let Err(error) = self.action_editor.hide() {
            eprintln!("could not hide the Action editor: {error}");
        }
    }

    fn action_editor_visible(&self) -> bool {
        self.action_editor.window().is_visible()
    }

    #[cfg(windows)]
    fn pick_svg_file(&mut self) -> Option<PathBuf> {
        pick_svg_dialog()
    }

    fn show_llm_status(&mut self, text: &str) {
        self.settings.set_llm_status(text.into());
    }

    fn show_ocr_models(&mut self, models: &Models, status: &str) {
        self.settings.set_ocr_active(models.active.label().into());
        self.settings.set_ocr_tiny_available(models.tiny);
        self.settings.set_ocr_medium_available(models.medium);
        self.settings.set_ocr_status(status.into());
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

    fn refresh_programs(&mut self) -> Vec<Program> {
        programs::scan()
    }

    #[cfg(windows)]
    fn download_candidates(&mut self) -> Vec<DownloadCandidate> {
        let Some(folder) = programs::known_folder(&FOLDERID_Downloads) else {
            return Vec::new();
        };
        let Ok(entries) = std::fs::read_dir(folder) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let metadata = entry.metadata().ok()?;
                if !metadata.is_file() {
                    return None;
                }
                let modified_ms = metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map(|elapsed| elapsed.as_millis() as u64)
                    .unwrap_or_default();
                Some(DownloadCandidate {
                    path: entry.path(),
                    size: metadata.len(),
                    modified_ms,
                })
            })
            .collect()
    }

    #[cfg(windows)]
    fn open_item(&mut self, target: &LaunchTarget) {
        match target {
            LaunchTarget::Path(path) => shell_open(&path.to_string_lossy()),
            LaunchTarget::Url(url) => shell_open(url),
            LaunchTarget::AppId(id) => {
                let result = std::process::Command::new("explorer.exe")
                    .arg(format!("shell:AppsFolder\\{id}"))
                    .spawn();
                if let Err(error) = result {
                    eprintln!("could not open the packaged app: {error}");
                }
            }
        }
    }

    #[cfg(windows)]
    fn foreground_app(&mut self) -> Option<PathBuf> {
        unsafe {
            let window = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
            if window.0.is_null() {
                return None;
            }
            let mut process_id = 0u32;
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                window,
                Some(&mut process_id),
            );
            if process_id == std::process::id() {
                return None;
            }
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?;
            let mut buffer = [0u16; 1024];
            let mut size = buffer.len() as u32;
            let result = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut size,
            );
            let _ = CloseHandle(process);
            result.ok()?;
            Some(PathBuf::from(String::from_utf16_lossy(
                &buffer[..size as usize],
            )))
        }
    }

    #[cfg(windows)]
    fn foreground_fullscreen(&self) -> bool {
        foreground_window_is_fullscreen()
    }

    fn clear_query(&mut self) {
        self.bar.set_query_text("".into());
    }

    fn quit(&mut self) {
        let _ = slint::quit_event_loop();
    }
}

/// The window that was in front of the Bar, if any.
#[cfg(windows)]
fn foreground_window() -> Option<HWND> {
    let window = unsafe { GetForegroundWindow() };
    (!window.is_null()).then_some(window)
}

/// True when the foreground window covers its whole monitor, compared
/// against `rcMonitor` (not `rcWork`, so the taskbar strip counts). The
/// monitor is the window's own. No per-app knowledge: the geometry is
/// the whole rule.
#[cfg(windows)]
fn foreground_window_is_fullscreen() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect};
    unsafe {
        let window = GetForegroundWindow();
        if window.0.is_null() {
            return false;
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() {
            return false;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(window, &mut rect).is_err() {
            return false;
        }
        rect == info.rcMonitor
    }
}

/// One Unicode key-down and key-up per UTF-16 code unit; a non-BMP glyph
/// becomes its two surrogate units, so insertion handles it.
#[cfg(windows)]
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

/// Insertion pastes instead of typing Unicode past this many characters:
/// per-code-unit SendInput gets slow and fragile on long text, while a
/// paste is one clipboard write plus Ctrl+V.
#[cfg(windows)]
pub(crate) const INSERT_PASTE_MIN_CHARS: usize = 120;

#[cfg(windows)]
pub(crate) fn insert_via_paste(text: &str) -> bool {
    text.chars().count() > INSERT_PASTE_MIN_CHARS
}

#[cfg(windows)]
pub(crate) fn send_paste() -> bool {
    // Ctrl down, V down, V up, Ctrl up.
    let order = [
        (VK_CONTROL, false),
        (VK_V, false),
        (VK_V, true),
        (VK_CONTROL, true),
    ];
    let inputs: Vec<INPUT> = order
        .into_iter()
        .map(|(virtual_key, up)| {
            let mut input: INPUT = unsafe { std::mem::zeroed() };
            input.r#type = INPUT_KEYBOARD;
            input.Anonymous = INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: virtual_key,
                    wScan: 0,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: 0,
                },
            };
            input
        })
        .collect();
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
    sent == inputs.len() as u32
}

#[cfg(windows)]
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

#[cfg(windows)]
fn shell_open(text: &str) {
    let wide = to_wide(text);
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        eprintln!("could not open {text}: shell error {}", result.0 as isize);
    }
}

#[cfg(windows)]
fn shell_icon(source: &IconSource) -> Option<slint::Image> {
    unsafe {
        let mut info = SHFILEINFOW::default();
        let ok = match source {
            IconSource::File(path) => {
                let wide = to_wide(&path.to_string_lossy());
                SHGetFileInfoW(
                    PCWSTR(wide.as_ptr()),
                    windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
                    Some(&mut info),
                    std::mem::size_of::<SHFILEINFOW>() as u32,
                    SHGFI_ICON | SHGFI_LARGEICON,
                )
            }
            IconSource::AppId(id) => {
                let shell_path = to_wide(&format!("shell:AppsFolder\\{id}"));
                let mut item: *mut windows::Win32::UI::Shell::Common::ITEMIDLIST =
                    std::ptr::null_mut();
                if SHParseDisplayName(PCWSTR(shell_path.as_ptr()), None, &mut item, 0u32, None)
                    .is_err()
                {
                    return None;
                }
                let ok = SHGetFileInfoW(
                    PCWSTR(item as *const u16),
                    windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
                    Some(&mut info),
                    std::mem::size_of::<SHFILEINFOW>() as u32,
                    SHGFI_PIDL | SHGFI_ICON | SHGFI_LARGEICON,
                );
                ILFree(Some(item as *const _));
                ok
            }
        };
        if ok == 0 || info.hIcon.0.is_null() {
            return None;
        }
        let image = icon_to_image(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        image
    }
}

#[cfg(windows)]
fn icon_to_image(icon: HICON) -> Option<slint::Image> {
    unsafe {
        let mut info = ICONINFO::default();
        if GetIconInfo(icon, &mut info).is_err() {
            return None;
        }
        if info.hbmColor.0.is_null() {
            cleanup_bitmaps(&info);
            return None;
        }
        let mut bitmap = BITMAP::default();
        if GetObjectW(
            HGDIOBJ(info.hbmColor.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bitmap as *mut _ as *mut _),
        ) == 0
        {
            cleanup_bitmaps(&info);
            return None;
        }
        let width = bitmap.bmWidth.max(1) as u32;
        let height = bitmap.bmHeight.max(1) as u32;
        let mut bitmap_info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = CreateCompatibleDC(None);
        if dc.0.is_null() {
            cleanup_bitmaps(&info);
            return None;
        }
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let lines = GetDIBits(
            dc,
            info.hbmColor,
            0,
            height,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut bitmap_info,
            DIB_RGB_COLORS,
        );
        let mut alpha = vec![255u8; (width * height) as usize];
        if lines != 0 {
            let mut opaque = false;
            for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let a = pixel[3];
                alpha[index] = a;
                opaque |= a != 0;
            }
            if !opaque {
                let mask = mask_pixels(dc, info.hbmMask, width, height);
                if let Some(mask) = mask {
                    let stride = width.div_ceil(32) * 4;
                    for (index, a) in alpha.iter_mut().enumerate() {
                        let row = index as u32 / width;
                        let column = index as u32 % width;
                        let Some(byte) = mask.get((row * stride + column / 8) as usize) else {
                            continue;
                        };
                        *a = if byte & (0x80 >> (column % 8)) == 0 {
                            255
                        } else {
                            0
                        };
                    }
                }
            }
        } else {
            cleanup_bitmaps(&info);
            let _ = DeleteDC(dc);
            return None;
        }
        let _ = DeleteDC(dc);
        cleanup_bitmaps(&info);

        let mut buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(width, height);
        for (index, (target, source)) in buffer
            .make_mut_slice()
            .iter_mut()
            .zip(pixels.as_chunks::<4>().0.iter())
            .enumerate()
        {
            *target = slint::Rgba8Pixel {
                r: source[2],
                g: source[1],
                b: source[0],
                a: alpha[index],
            };
        }
        Some(slint::Image::from_rgba8(buffer))
    }
}

#[cfg(windows)]
fn mask_pixels(dc: HDC, mask: HBITMAP, width: u32, height: u32) -> Option<Vec<u8>> {
    if mask.0.is_null() {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 1,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let stride = width.div_ceil(32) * 4;
    let mut mask_pixels = vec![0u8; (stride * height) as usize];
    let lines = unsafe {
        GetDIBits(
            dc,
            mask,
            0,
            height,
            Some(mask_pixels.as_mut_ptr() as *mut _),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    if lines == 0 {
        return None;
    }
    Some(mask_pixels)
}

#[cfg(windows)]
fn cleanup_bitmaps(info: &ICONINFO) {
    unsafe {
        if !info.hbmColor.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        }
        if !info.hbmMask.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        }
    }
}

#[cfg(windows)]
fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// BitBlt once over the whole virtual screen, top-down RGBA for Slint and
/// OCR. Coordinates are physical because the process is DPI aware.
#[cfg(windows)]
fn grab_virtual_screen() -> Option<(Point, Capture)> {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if width <= 0 || height <= 0 {
            return None;
        }

        let screen = GetDC(None);
        if screen.0.is_null() {
            return None;
        }
        let memory = CreateCompatibleDC(Some(screen));
        if memory.0.is_null() {
            let _ = ReleaseDC(None, screen);
            return None;
        }
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        if bitmap.0.is_null() {
            let _ = DeleteDC(memory);
            let _ = ReleaseDC(None, screen);
            return None;
        }
        let previous = SelectObject(memory, HGDIOBJ(bitmap.0));
        let copied = BitBlt(
            memory,
            0,
            0,
            width,
            height,
            Some(screen),
            x,
            y,
            SRCCOPY | CAPTUREBLT,
        )
        .is_ok();

        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = GetDIBits(
            memory,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut info,
            DIB_RGB_COLORS,
        );

        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(None, screen);

        if !copied || lines == 0 {
            return None;
        }
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        Some((
            Point { x, y },
            Capture {
                width: width as u32,
                height: height as u32,
                rgba: pixels,
            },
        ))
    }
}

#[cfg(windows)]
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
#[cfg(not(windows))]
fn primary_work_area() -> WorkArea {
    // shortcut: the compositor decides placement on this desktop; this
    // fallback only keeps Popup and alert clamping arithmetic in bounds.
    WorkArea {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    }
}
#[cfg(windows)]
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

#[cfg(windows)]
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

#[cfg(windows)]
impl SelectionProbe for Desktop {
    fn uia_selection(&self, point: Point) -> UiaRead {
        self.selection.uia_selection(point)
    }

    fn current_selection(&self) -> Option<CurrentSelection> {
        self.selection.current_selection()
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

    fn take_double_click(&mut self) -> Option<Point> {
        self.selection.take_double_click()
    }

    fn take_mouse_press(&mut self) -> Option<Point> {
        self.selection.take_mouse_press()
    }

    fn escape_pressed(&self) -> bool {
        self.selection.escape_pressed()
    }

    fn cursor(&self) -> Point {
        self.selection.cursor()
    }

    fn dragging(&self) -> bool {
        self.selection.dragging()
    }
}

/// The source pixels around the cursor the Loupe shows, at 3x in the UI
/// (123 display pixels).
#[cfg(not(windows))]
impl SelectionProbe for Desktop {
    fn uia_selection(&self, _point: Point) -> UiaRead {
        UiaRead::NoSelection
    }

    fn classic_selection(&self, _point: Point) -> Option<String> {
        None
    }

    fn surface(&self, _point: Point) -> Surface {
        Surface::Other
    }

    fn clipboard_payload(&self) -> ClipboardPayload {
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            return ClipboardPayload::Empty;
        };
        if let Ok(text) = clipboard.get_text() {
            return ClipboardPayload::Text(text);
        }
        if let Ok(image) = clipboard.get_image() {
            return ClipboardPayload::Image {
                width: image.width,
                height: image.height,
                bytes: image.bytes.into_owned(),
            };
        }
        ClipboardPayload::Empty
    }
}
#[cfg(windows)]
#[repr(C)]
struct MagAffine {
    m: [[f32; 3]; 3],
}

#[cfg(windows)]
#[link(name = "magnification")]
extern "system" {
    fn MagInitialize() -> i32;
    fn MagSetWindowSource(hwnd: HWND, source: *const RECT) -> i32;
    fn MagSetWindowTransform(hwnd: HWND, transform: *const MagAffine) -> i32;
}

#[cfg(windows)]
fn mag_initialize() -> bool {
    static INITIALIZED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *INITIALIZED.get_or_init(|| unsafe { MagInitialize() != 0 })
}

/// Sets bitmap smoothing on the magnifier window (off = nearest
/// neighbor: sharp but blocky). Resolved at runtime: the SDK import
/// library carries this one symbol under a mangled C++ name, while
/// the DLL exports the plain name.
#[cfg(windows)]
fn mag_set_smoothing(hwnd: HWND, enabled: bool) {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    static FUNC: std::sync::OnceLock<Option<unsafe extern "system" fn(HWND, i32) -> i32>> =
        std::sync::OnceLock::new();
    let func = FUNC.get_or_init(|| unsafe {
        let lib = LoadLibraryW(windows_sys::core::w!("magnification.dll"));
        if lib.is_null() {
            return None;
        }
        let proc = GetProcAddress(lib, windows_sys::core::s!("MagSetLensUseBitmapSmoothing"));
        proc.map(|p| {
            std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "system" fn(HWND, i32) -> i32,
            >(p)
        })
    });
    if let Some(func) = func {
        let _ = unsafe { func(hwnd, i32::from(enabled)) };
    }
}
/// The exact screen pixel, in the same coordinates as the cursor.
#[cfg(windows)]
fn pixel_at(point: Point) -> Option<(u8, u8, u8)> {
    unsafe {
        let screen = GetDC(None);
        if screen.0.is_null() {
            return None;
        }
        let color = GetPixel(screen, point.x, point.y);
        let _ = ReleaseDC(None, screen);
        if color.0 == u32::MAX {
            return None;
        }
        let red = color.0 as u8;
        let green = (color.0 >> 8) as u8;
        let blue = (color.0 >> 16) as u8;
        Some((red, green, blue))
    }
}

/// True when the window under the point belongs to the toolkit itself.
#[cfg(windows)]
fn toolkit_window_at(point: Point) -> bool {
    let window = unsafe {
        WindowFromPoint(POINT {
            x: point.x,
            y: point.y,
        })
    };
    if window.is_null() {
        return false;
    }
    let mut process = 0u32;
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    process == std::process::id()
}

/// The Popup's on-screen clamp: a window anchored at the point, pushed
/// 16 px right and down, flipped to the other side of the anchor near
/// the work area edges, then kept inside that work area. The result
/// window shares it so an Action's result opens where the Popup was.
fn anchored_position(at: Point, width: u32, height: u32) -> (i32, i32) {
    anchored_position_in(at, width, height, work_area_at(at))
}

fn anchored_position_in(at: Point, width: u32, height: u32, area: WorkArea) -> (i32, i32) {
    // i64 throughout: extreme anchors clamp instead of overflowing.
    let width = i64::from(width);
    let height = i64::from(height);
    let right = i64::from(area.x) + i64::from(area.width);
    let bottom = i64::from(area.y) + i64::from(area.height);
    let mut x = i64::from(at.x) + 16;
    if x + width > right {
        x = i64::from(at.x) - width - 16;
    }
    let mut y = i64::from(at.y) + 16;
    if y + height > bottom {
        y = i64::from(at.y) - height - 16;
    }
    let clamp = |value: i64| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    (
        clamp(x.min(right - width).max(i64::from(area.x))),
        clamp(y.min(bottom - height).max(i64::from(area.y))),
    )
}

/// The work area of the monitor holding the point, so the Loupe clamps
/// against the display under the cursor instead of always the primary one.
#[cfg(windows)]
fn work_area_at(point: Point) -> WorkArea {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let monitor = MonitorFromPoint(
            POINT {
                x: point.x,
                y: point.y,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            return WorkArea {
                x: info.rcWork.left,
                y: info.rcWork.top,
                width: (info.rcWork.right - info.rcWork.left) as u32,
                height: (info.rcWork.bottom - info.rcWork.top) as u32,
            };
        }
    }
    primary_work_area()
}

#[cfg(not(windows))]
fn work_area_at(_point: Point) -> WorkArea {
    primary_work_area()
}

#[cfg(test)]
mod anchored_position_tests {
    use super::anchored_position_in;
    use crate::selection::Point;
    use crate::WorkArea;

    fn area(x: i32, y: i32, width: u32, height: u32) -> WorkArea {
        WorkArea {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn anchored_inside_the_work_area_sits_down_right_of_the_anchor() {
        let primary = area(0, 0, 1920, 1080);
        assert_eq!(
            anchored_position_in(Point { x: 500, y: 400 }, 200, 100, primary),
            (516, 416)
        );
    }

    #[test]
    fn anchored_flips_to_the_other_side_of_the_anchor_at_the_right_and_bottom_edges() {
        let primary = area(0, 0, 1920, 1080);
        assert_eq!(
            anchored_position_in(Point { x: 1850, y: 400 }, 200, 100, primary),
            (1634, 416),
            "right edge flips left of the anchor"
        );
        assert_eq!(
            anchored_position_in(Point { x: 500, y: 1030 }, 200, 100, primary),
            (516, 914),
            "bottom edge flips above the anchor"
        );
        assert_eq!(
            anchored_position_in(Point { x: 1850, y: 1030 }, 200, 100, primary),
            (1634, 914),
            "bottom-right corner flips both axes"
        );
    }

    #[test]
    fn anchored_stays_inside_the_non_primary_monitor_holding_the_anchor() {
        let right_monitor = area(1920, 0, 1920, 1080);
        assert_eq!(
            anchored_position_in(Point { x: 3000, y: 200 }, 200, 100, right_monitor),
            (3016, 216),
            "interior of the second monitor, not clamped to the primary"
        );
        assert_eq!(
            anchored_position_in(Point { x: 3700, y: 1000 }, 200, 100, right_monitor),
            (3484, 884),
            "flipped inside the second monitor at its bottom-right corner"
        );

        let left_monitor = area(-1920, 0, 1920, 1080);
        assert_eq!(
            anchored_position_in(Point { x: -100, y: 200 }, 200, 100, left_monitor),
            (-316, 216),
            "flipped inside the monitor at negative coordinates"
        );
    }

    #[test]
    fn anchored_does_not_overflow_at_the_coordinate_extremes() {
        let primary = area(0, 0, 1920, 1080);
        assert_eq!(
            anchored_position_in(
                Point {
                    x: i32::MAX,
                    y: i32::MIN
                },
                200,
                100,
                primary
            ),
            (1720, 0),
            "extreme coordinates clamp inside the work area"
        );
    }

    #[test]
    fn anchored_clamps_a_window_larger_than_the_work_area_to_its_origin() {
        let primary = area(0, 0, 1920, 1080);
        assert_eq!(
            anchored_position_in(Point { x: 100, y: 100 }, 3000, 2000, primary),
            (0, 0)
        );
    }
}

#[cfg(all(test, windows))]
mod tests {
    use crate::routing::IconSource;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::KEYEVENTF_UNICODE;

    #[test]
    fn a_system_library_yields_a_visible_icon() {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
        let path = std::path::PathBuf::from(windir).join("System32\\shell32.dll");
        let image = super::shell_icon(&IconSource::File(path)).expect("a shell icon");

        assert!(image.size().width > 0 && image.size().height > 0);
    }

    #[test]
    fn long_text_is_inserted_by_paste_and_short_text_by_unicode() {
        assert!(!super::insert_via_paste("hello"));
        assert!(
            !super::insert_via_paste(&"x".repeat(120)),
            "at the threshold"
        );
        assert!(
            super::insert_via_paste(&"x".repeat(121)),
            "past the threshold"
        );
        assert!(
            super::insert_via_paste(&"\u{1f600}".repeat(121)),
            "the threshold counts characters, not bytes"
        );
    }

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
