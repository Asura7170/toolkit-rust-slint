use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Weak;
use std::time::{Duration, UNIX_EPOCH};

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{
    CloseRequestResponse, Color, ComponentHandle, ModelRc, PhysicalPosition, PlatformError,
    VecModel,
};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, ILFree, SHGetFileInfoW, SHParseDisplayName, ShellExecuteW, SHFILEINFOW,
    SHGFI_ICON, SHGFI_LARGEICON, SHGFI_PIDL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetIconInfo, HICON, ICONINFO, SW_SHOWNORMAL,
};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IsWindow, SetForegroundWindow,
};

use crate::library::{DownloadCandidate, Favorite};
use crate::programs::{self, Program};
use crate::routing::Row as RoutedRow;
use crate::routing::{IconSource, LaunchTarget};
use crate::settings::{Keywords, Settings as SettingsData};
use crate::{
    Bar, FavoriteEntry, ResultRow, Settings, Shell, ShellEvent, ShellPlatform, TimerAlert, Tray,
    WorkArea,
};

/// Slint-backed platform: the Bar, Settings and tray windows plus Alt+Space.
pub struct Desktop {
    bar: Bar,
    settings: Settings,
    tray: Tray,
    alert: TimerAlert,
    hotkey_manager: Option<GlobalHotKeyManager>,
    previous_foreground: Option<HWND>,
    icons: HashMap<IconSource, slint::Image>,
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
            icons: HashMap::new(),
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

    fn icon(&mut self, source: Option<&IconSource>) -> slint::Image {
        let Some(source) = source else {
            return slint::Image::default();
        };
        if let Some(image) = self.icons.get(source) {
            return image.clone();
        }
        let image = shell_icon(source).unwrap_or_default();
        self.icons.insert(source.clone(), image.clone());
        image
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

    fn refresh_programs(&mut self) -> Vec<Program> {
        programs::scan()
    }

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

    fn clear_query(&mut self) {
        self.bar.set_query_text("".into());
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

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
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
