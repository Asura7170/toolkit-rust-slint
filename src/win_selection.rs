//! Windows selection reading and the mouse hook behind Selection mode.
//!
//! The mouse hook callback does only atomic stores, never reads text and never
//! logs. Text is only read when the Popup is about to open, in this order:
//! UI Automation TextPattern, classic Edit/RichEdit messages, and finally a
//! simulated Ctrl+C whose prior Clipboard text or image is put back.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use arboard::{Clipboard, ImageData};
use windows::Win32::Foundation::POINT as WPOINT;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Ole::{
    SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
    SafeArrayUnaccessData,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, UIA_TextPatternId,
};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::DataExchange::{
    GetClipboardSequenceNumber, IsClipboardFormatAvailable,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Controls::EM_GETSEL;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetDoubleClickTime, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, VK_C, VK_CONTROL, VK_ESCAPE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetGUIThreadInfo, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindow, SendMessageW,
    SetForegroundWindow, SetWindowsHookExW, UnhookWindowsHookEx, WindowFromPoint, ES_PASSWORD,
    GA_ROOT, GUITHREADINFO, GWL_STYLE, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_GETTEXT, WM_GETTEXTLENGTH,
    WM_LBUTTONDOWN, WM_LBUTTONUP,
};

use crate::selection::{
    ClipboardPayload, CurrentSelection, Point, SelectionProbe, Surface, Target, UiaRead,
};

/// The window classes and programs where Ctrl+C is an interrupt, not a copy.
const TERMINAL_CLASS_HINTS: &[&str] = &[
    "console",
    "terminal",
    "termcontrol",
    "mintty",
    "cascadia",
    "putty",
];
const TERMINAL_EXES: &[&str] = &[
    "conhost.exe",
    "openconsole.exe",
    "windowsterminal.exe",
    "mintty.exe",
    "putty.exe",
    "alacritty.exe",
    "wezterm.exe",
    "wezterm-gui.exe",
    "kitty.exe",
    "ribbon.exe",
    "tabby.exe",
    "hyper.exe",
    "warp.exe",
    "rio.exe",
];

// The hook callback only touches these atomics: no allocation, no text, no log.
static DRAGGING: AtomicBool = AtomicBool::new(false);
static DOWN_X: AtomicI32 = AtomicI32::new(0);
static DOWN_Y: AtomicI32 = AtomicI32::new(0);
static RELEASED: AtomicBool = AtomicBool::new(false);
static RELEASE_X: AtomicI32 = AtomicI32::new(0);
static RELEASE_Y: AtomicI32 = AtomicI32::new(0);
static DOUBLE_CLICKED: AtomicBool = AtomicBool::new(false);
static DOUBLE_X: AtomicI32 = AtomicI32::new(0);
static DOUBLE_Y: AtomicI32 = AtomicI32::new(0);
static PRESSED: AtomicBool = AtomicBool::new(false);
static PRESS_X: AtomicI32 = AtomicI32::new(0);
static PRESS_Y: AtomicI32 = AtomicI32::new(0);
static DOUBLE_DOWN: AtomicBool = AtomicBool::new(false);
static LAST_DOWN_TICK: AtomicU64 = AtomicU64::new(0);
static PICKER: AtomicBool = AtomicBool::new(false);
static PICKED: AtomicBool = AtomicBool::new(false);
static PICK_X: AtomicI32 = AtomicI32::new(0);
static PICK_Y: AtomicI32 = AtomicI32::new(0);

/// The real Windows SelectionProbe, owned by the Desktop adapter.
pub struct WindowsSelection {
    mouse_hook: Option<windows_sys::Win32::UI::WindowsAndMessaging::HHOOK>,
    selection_mode: bool,
    picker: bool,
    watch: bool,
}

impl WindowsSelection {
    pub fn new() -> Self {
        Self {
            mouse_hook: None,
            selection_mode: false,
            picker: false,
            watch: false,
        }
    }

    /// Installs or removes the low-level mouse hook used while Selection mode
    /// is armed. The Slint event loop pumps the messages the hook needs.
    pub fn set_mode(&mut self, active: bool) {
        self.selection_mode = active;
        if !active {
            DRAGGING.store(false, Ordering::Release);
        }
        self.sync_hook();
    }

    /// Keeps the mouse hook installed so finished drags anywhere can raise
    /// the automatic Popup; the callback still only stores atomics.
    pub fn set_watch(&mut self, active: bool) {
        self.watch = active;
        if !active {
            DRAGGING.store(false, Ordering::Release);
            RELEASED.store(false, Ordering::Release);
            DOUBLE_CLICKED.store(false, Ordering::Release);
            PRESSED.store(false, Ordering::Release);
        }
        self.sync_hook();
    }

    /// The color picker needs the same low-level hook to know where the click
    /// landed, without taking the click away from the app underneath.
    pub fn set_picker(&mut self, active: bool) {
        self.picker = active;
        PICKER.store(active, Ordering::Release);
        if !active {
            PICKED.store(false, Ordering::Release);
        }
        self.sync_hook();
    }

    /// The focused element's live selection, read-only: text plus the end
    /// of its last line. Walks a few ancestors because some apps focus an
    /// inner element while the TextPattern lives on its container.
    pub fn focused_selection(&self) -> Option<CurrentSelection> {
        with_uia(|uia| unsafe { focused_probe(uia) }).flatten()
    }

    pub fn take_double_click(&mut self) -> Option<Point> {
        if DOUBLE_CLICKED.swap(false, Ordering::AcqRel) {
            Some(Point {
                x: DOUBLE_X.load(Ordering::Acquire),
                y: DOUBLE_Y.load(Ordering::Acquire),
            })
        } else {
            None
        }
    }

    pub fn take_pick_click(&mut self) -> Option<Point> {
        if PICKED.swap(false, Ordering::AcqRel) {
            Some(Point {
                x: PICK_X.load(Ordering::Acquire),
                y: PICK_Y.load(Ordering::Acquire),
            })
        } else {
            None
        }
    }

    fn sync_hook(&mut self) {
        let wanted = self.selection_mode || self.picker || self.watch;
        if wanted {
            if self.mouse_hook.is_some() {
                return;
            }
            DRAGGING.store(false, Ordering::Release);
            RELEASED.store(false, Ordering::Release);
            DOUBLE_CLICKED.store(false, Ordering::Release);
            PRESSED.store(false, Ordering::Release);
            let hook = unsafe {
                SetWindowsHookExW(
                    WH_MOUSE_LL,
                    Some(mouse_hook),
                    GetModuleHandleW(std::ptr::null()),
                    0,
                )
            };
            if hook.is_null() {
                eprintln!("could not install the Selection mode mouse hook");
            } else {
                self.mouse_hook = Some(hook);
            }
        } else if let Some(hook) = self.mouse_hook.take() {
            unsafe {
                UnhookWindowsHookEx(hook);
            }
        }
    }
}

impl Default for WindowsSelection {
    fn default() -> Self {
        Self::new()
    }
}

impl SelectionProbe for WindowsSelection {
    fn uia_selection(&self, point: Point) -> UiaRead {
        uia_probe(point)
    }

    fn current_selection(&self) -> Option<CurrentSelection> {
        self.focused_selection()
    }

    fn classic_selection(&self, point: Point) -> Option<String> {
        let control = control_at(point).or_else(focused_control)?;
        read_edit_selection(control)
    }

    fn surface(&self, point: Point) -> Surface {
        surface_of_point(point)
    }

    fn clipboard_payload(&self) -> ClipboardPayload {
        clipboard_payload()
    }

    fn simulate_copy(&mut self) -> Option<String> {
        let before = unsafe { GetClipboardSequenceNumber() };
        if !send_ctrl_c() {
            return None;
        }
        let deadline = Instant::now() + Duration::from_millis(400);
        loop {
            if unsafe { GetClipboardSequenceNumber() } != before {
                break;
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        // Let the source app finish writing before the text is read.
        std::thread::sleep(Duration::from_millis(10));
        Clipboard::new()
            .and_then(|mut clipboard| clipboard.get_text())
            .ok()
    }

    fn restore_clipboard(&mut self, prior: &ClipboardPayload) {
        match prior {
            ClipboardPayload::Text(text) => {
                if let Ok(mut clipboard) = Clipboard::new() {
                    let _ = clipboard.set_text(text.clone());
                }
            }
            ClipboardPayload::Image {
                width,
                height,
                bytes,
            } => {
                if let Ok(mut clipboard) = Clipboard::new() {
                    let image = ImageData {
                        width: *width,
                        height: *height,
                        bytes: bytes.as_slice().into(),
                    };
                    let _ = clipboard.set_image(image);
                }
            }
            // Files and Other never reach a simulated copy (the pipeline
            // guards them); an empty prior Clipboard is left as the copy.
            ClipboardPayload::Empty | ClipboardPayload::Files | ClipboardPayload::Other => {}
        }
    }

    fn selection_target(&self, _point: Point) -> Option<Target> {
        let foreground = unsafe { GetForegroundWindow() };
        if foreground.is_null() {
            return None;
        }
        let root = root_window(foreground);
        Some(Target(root as isize))
    }

    fn selection_still_there(&self, target: Target, point: Point, text: &str) -> bool {
        let target = target.0 as HWND;
        if unsafe { IsWindow(target) } == 0 {
            return false;
        }
        let Some(window) = control_at(point) else {
            return false;
        };
        if process_id(target) == 0 || process_id(target) != process_id(window) {
            return false;
        }
        current_text(point).is_some_and(|current| current.trim() == text.trim())
    }

    fn insert_into(&mut self, target: Target, text: &str) -> bool {
        let target = target.0 as HWND;
        if unsafe { IsWindow(target) } == 0 {
            return false;
        }
        unsafe {
            SetForegroundWindow(target);
        }
        // The foreground switch is applied asynchronously by the shell.
        std::thread::sleep(Duration::from_millis(30));
        if unsafe { GetForegroundWindow() } != target {
            return false;
        }
        if crate::desktop::insert_via_paste(text) {
            // Long replacement: clipboard paste like the emoji path, prior
            // Clipboard restored best-effort afterwards.
            let prior = clipboard_payload();
            if Clipboard::new()
                .and_then(|mut clipboard| clipboard.set_text(text.to_string()))
                .is_err()
            {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
            let pasted = crate::desktop::send_paste();
            // Give the target a moment to read the paste before restoring.
            std::thread::sleep(Duration::from_millis(50));
            self.restore_clipboard(&prior);
            pasted
        } else {
            crate::desktop::send_unicode(text)
        }
    }

    fn take_double_click(&mut self) -> Option<Point> {
        self.take_double_click()
    }

    fn take_mouse_press(&mut self) -> Option<Point> {
        if PRESSED.swap(false, Ordering::AcqRel) {
            Some(Point {
                x: PRESS_X.load(Ordering::Acquire),
                y: PRESS_Y.load(Ordering::Acquire),
            })
        } else {
            None
        }
    }

    fn take_selection_release(&mut self) -> Option<Point> {
        if RELEASED.swap(false, Ordering::AcqRel) {
            Some(Point {
                x: RELEASE_X.load(Ordering::Acquire),
                y: RELEASE_Y.load(Ordering::Acquire),
            })
        } else {
            None
        }
    }

    fn escape_pressed(&self) -> bool {
        // High bit: down now. Low bit: pressed since the last call, so a
        // tap shorter than the 25 ms poll is not lost.
        let state = unsafe { GetAsyncKeyState(VK_ESCAPE as i32) };
        state < 0 || state & 1 != 0
    }

    fn cursor(&self) -> Point {
        let mut point: POINT = unsafe { std::mem::zeroed() };
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return Point { x: 0, y: 0 };
        }
        Point {
            x: point.x,
            y: point.y,
        }
    }

    fn dragging(&self) -> bool {
        DRAGGING.load(Ordering::Acquire)
    }
}

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        let message = wparam as u32;
        if message == WM_LBUTTONDOWN {
            let now = GetTickCount64();
            let previous = LAST_DOWN_TICK.swap(now, Ordering::AcqRel);
            let near = (info.pt.x - DOWN_X.load(Ordering::Acquire)).abs()
                + (info.pt.y - DOWN_Y.load(Ordering::Acquire)).abs()
                <= 4;
            DOUBLE_DOWN.store(
                previous != 0 && now - previous <= u64::from(GetDoubleClickTime().max(1)) && near,
                Ordering::Release,
            );
            DOWN_X.store(info.pt.x, Ordering::Release);
            DOWN_Y.store(info.pt.y, Ordering::Release);
            PRESS_X.store(info.pt.x, Ordering::Release);
            PRESS_Y.store(info.pt.y, Ordering::Release);
            PRESSED.store(true, Ordering::Release);
            DRAGGING.store(true, Ordering::Release);
        } else if message == WM_LBUTTONUP {
            if DRAGGING.swap(false, Ordering::AcqRel) {
                let moved = (info.pt.x - DOWN_X.load(Ordering::Acquire)).abs()
                    + (info.pt.y - DOWN_Y.load(Ordering::Acquire)).abs();
                if moved >= 3 {
                    RELEASE_X.store(info.pt.x, Ordering::Release);
                    RELEASE_Y.store(info.pt.y, Ordering::Release);
                    RELEASED.store(true, Ordering::Release);
                } else if DOUBLE_DOWN.swap(false, Ordering::AcqRel) {
                    DOUBLE_X.store(info.pt.x, Ordering::Release);
                    DOUBLE_Y.store(info.pt.y, Ordering::Release);
                    DOUBLE_CLICKED.store(true, Ordering::Release);
                }
            }
            if PICKER.load(Ordering::Acquire) {
                PICK_X.store(info.pt.x, Ordering::Release);
                PICK_Y.store(info.pt.y, Ordering::Release);
                PICKED.store(true, Ordering::Release);
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

thread_local! {
    static UIA: RefCell<Option<IUIAutomation>> = const { RefCell::new(None) };
}

fn with_uia<R>(run: impl FnOnce(&IUIAutomation) -> R) -> Option<R> {
    UIA.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = create_uia();
        }
        slot.as_ref().map(run)
    })
}

/// One UI Automation pass: password guard, terminal hint and selected text.
fn uia_probe(point: Point) -> UiaRead {
    with_uia(|uia| unsafe { probe_element(uia, point) }).unwrap_or(UiaRead::NoSelection)
}

fn create_uia() -> Option<IUIAutomation> {
    unsafe {
        // RPC_E_CHANGED_MODE only means COM was already initialized elsewhere.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        CoCreateInstance(
            &CUIAutomation as *const _,
            None::<&windows::core::IUnknown>,
            CLSCTX_INPROC_SERVER,
        )
        .ok()
    }
}

/// Must run inside the UIA thread-local borrow.
unsafe fn probe_element(uia: &IUIAutomation, point: Point) -> UiaRead {
    let element = match uia.ElementFromPoint(WPOINT {
        x: point.x,
        y: point.y,
    }) {
        Ok(element) => element,
        Err(_) => return UiaRead::NoSelection,
    };

    let password = element
        .CurrentIsPassword()
        .map(|value| value.as_bool())
        .unwrap_or(false);
    if password {
        return UiaRead::Password;
    }
    if let Ok(focused) = uia.GetFocusedElement() {
        if focused
            .CurrentIsPassword()
            .map(|value| value.as_bool())
            .unwrap_or(false)
        {
            return UiaRead::Password;
        }
    }

    let terminal_hint = element
        .CurrentClassName()
        .map(|class| is_terminal_class(&class.to_string()))
        .unwrap_or(false);

    let Ok(pattern) = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
    else {
        return if terminal_hint {
            UiaRead::Terminal
        } else {
            UiaRead::NoSelection
        };
    };
    let Ok(ranges) = pattern.GetSelection() else {
        return if terminal_hint {
            UiaRead::Terminal
        } else {
            UiaRead::NoSelection
        };
    };

    let mut text = String::new();
    for index in 0..ranges.Length().unwrap_or(0) {
        let Ok(range) = ranges.GetElement(index) else {
            continue;
        };
        let Ok(value) = range.GetText(-1) else {
            continue;
        };
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&value.to_string());
    }

    if terminal_hint && text.trim().is_empty() {
        UiaRead::Terminal
    } else {
        UiaRead::Text(text)
    }
}

/// Must run inside the UIA thread-local borrow. The focused element is the
/// query: a selection left behind in some other window must never count.
unsafe fn focused_probe(uia: &IUIAutomation) -> Option<CurrentSelection> {
    let Ok(mut element) = uia.GetFocusedElement() else {
        return None;
    };
    let walker = uia.ControlViewWalker().ok();
    for _ in 0..6 {
        if element
            .CurrentIsPassword()
            .map(|value| value.as_bool())
            .unwrap_or(false)
        {
            return Some(CurrentSelection {
                text: String::new(),
                end: None,
                password: true,
                own_window: is_own_window(&element),
            });
        }
        if let Ok(pattern) =
            element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
        {
            return selection_from_pattern(&pattern, is_own_window(&element));
        }
        let Some(walker) = walker.as_ref() else {
            break;
        };
        match walker.GetParentElement(&element) {
            Ok(parent) => element = parent,
            Err(_) => break,
        }
    }
    None
}

/// True when the element's window belongs to this process (Bar, Settings).
unsafe fn is_own_window(element: &IUIAutomationElement) -> bool {
    let Ok(handle) = element.CurrentNativeWindowHandle() else {
        return false;
    };
    if handle.0.is_null() {
        return false;
    }
    let mut process = 0u32;
    GetWindowThreadProcessId(handle.0 as HWND, &mut process);
    process == std::process::id()
}

unsafe fn selection_from_pattern(
    pattern: &IUIAutomationTextPattern,
    own_window: bool,
) -> Option<CurrentSelection> {
    let ranges = pattern.GetSelection().ok()?;
    let mut text = String::new();
    let mut last: Option<IUIAutomationTextRange> = None;
    for index in 0..ranges.Length().unwrap_or(0) {
        let Ok(range) = ranges.GetElement(index) else {
            continue;
        };
        if let Ok(value) = range.GetText(-1) {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&value.to_string());
        }
        last = Some(range);
    }
    let end = last.as_ref().and_then(|range| bounding_end(range));
    Some(CurrentSelection {
        text,
        end,
        password: false,
        own_window,
    })
}

/// Bottom-right of the last line of the range; None when the app exposes no
/// rectangles, leaving the caller to anchor at the cursor instead.
unsafe fn bounding_end(range: &IUIAutomationTextRange) -> Option<Point> {
    let array = range.GetBoundingRectangles().ok()?;
    if array.is_null() {
        return None;
    }
    selection_end(&safe_array_f64(array))
}

/// Copies a 1-D SAFEARRAY of doubles and frees it; empty on any failure.
unsafe fn safe_array_f64(array: *mut SAFEARRAY) -> Vec<f64> {
    let mut data: *mut core::ffi::c_void = std::ptr::null_mut();
    if SafeArrayAccessData(array, &mut data).is_err() || data.is_null() {
        let _ = SafeArrayDestroy(array);
        return Vec::new();
    }
    let values = match (SafeArrayGetLBound(array, 1), SafeArrayGetUBound(array, 1)) {
        (Ok(low), Ok(high)) if high >= low => {
            let count = (high - low + 1) as usize;
            std::slice::from_raw_parts(data as *const f64, count).to_vec()
        }
        _ => Vec::new(),
    };
    let _ = SafeArrayUnaccessData(array);
    let _ = SafeArrayDestroy(array);
    values
}

/// The end of a selection from its rectangle quadruples (x, y, width,
/// height per line): the bottom-right corner of the last one.
fn selection_end(rects: &[f64]) -> Option<Point> {
    let quad = rects.as_chunks::<4>().0.last()?;
    Some(Point {
        x: (quad[0] + quad[2]).round() as i32,
        y: (quad[1] + quad[3]).round() as i32,
    })
}

fn clipboard_payload() -> ClipboardPayload {
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP as u32) != 0 {
            return ClipboardPayload::Files;
        }
    }
    let Ok(mut clipboard) = Clipboard::new() else {
        return ClipboardPayload::Other;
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
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT as u32) != 0
            || IsClipboardFormatAvailable(CF_DIB as u32) != 0
        {
            return ClipboardPayload::Other;
        }
    }
    ClipboardPayload::Empty
}

fn send_ctrl_c() -> bool {
    let inputs = [
        key_input(VK_CONTROL, false),
        key_input(VK_C, false),
        key_input(VK_C, true),
        key_input(VK_CONTROL, true),
    ];
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
    sent == inputs.len() as u32
}

fn key_input(virtual_key: u16, up: bool) -> INPUT {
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
}

fn control_at(point: Point) -> Option<HWND> {
    let window = unsafe {
        WindowFromPoint(POINT {
            x: point.x,
            y: point.y,
        })
    };
    (!window.is_null()).then_some(window)
}

fn focused_control() -> Option<HWND> {
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_null() {
        return None;
    }
    let mut process = 0u32;
    let thread = unsafe { GetWindowThreadProcessId(foreground, &mut process) };
    let mut info: GUITHREADINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
    if unsafe { GetGUIThreadInfo(thread, &mut info) } == 0 || info.hwndFocus.is_null() {
        return None;
    }
    Some(info.hwndFocus)
}

fn class_name(window: HWND) -> String {
    let mut buffer = [0u16; 256];
    let length = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    if length <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..length as usize])
}

fn root_window(window: HWND) -> HWND {
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    if root.is_null() {
        window
    } else {
        root
    }
}

fn is_edit_class(class: &str) -> bool {
    let class = class.to_ascii_lowercase();
    class == "edit" || class.starts_with("richedit")
}

fn edit_has_password_style(window: HWND) -> bool {
    let style = unsafe { GetWindowLongPtrW(window, GWL_STYLE) };
    (style as u32) & ES_PASSWORD as u32 != 0
}

fn is_terminal_class(class: &str) -> bool {
    let class = class.to_ascii_lowercase();
    TERMINAL_CLASS_HINTS.iter().any(|hint| class.contains(hint))
}

fn terminal_process_name(window: HWND) -> Option<String> {
    let mut process = 0u32;
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    if process == 0 {
        return None;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process) };
    if handle.is_null() {
        return None;
    }
    let mut buffer = [0u16; 512];
    let mut size = buffer.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size) };
    unsafe { CloseHandle(handle) };
    if ok == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buffer[..size as usize]);
    let name = path.rsplit('\\').next()?.to_ascii_lowercase();
    TERMINAL_EXES.contains(&name.as_str()).then_some(name)
}

fn read_edit_selection(window: HWND) -> Option<String> {
    let class = class_name(window);
    if !is_edit_class(&class) || edit_has_password_style(window) {
        return None;
    }
    // shortcut: the classic Edit read uses SendMessage without a timeout; a
    // hung app can stall the read, upgrade to SendMessageTimeoutW if seen.
    let length = unsafe { SendMessageW(window, WM_GETTEXTLENGTH, 0, 0) } as usize;
    if length == 0 {
        return None;
    }
    let mut text = vec![0u16; length + 1];
    let copied = unsafe { SendMessageW(window, WM_GETTEXT, text.len(), text.as_mut_ptr() as isize) }
        as usize;
    if copied == 0 {
        return None;
    }
    // EM_GETSEL with two null pointers returns the offsets packed in the
    // result, which stays safe across processes.
    // shortcut: the packed offsets cap at 65535 characters; longer selections
    // need UI Automation, which runs first.
    let packed = unsafe { SendMessageW(window, EM_GETSEL, 0, 0) };
    let start = (packed as u32 & 0xffff) as usize;
    let end = ((packed as u32 >> 16) & 0xffff) as usize;
    if start >= end || end > copied {
        return None;
    }
    Some(String::from_utf16_lossy(&text[start..end]))
}

fn current_text(point: Point) -> Option<String> {
    match uia_probe(point) {
        UiaRead::Password => return None,
        UiaRead::Text(text) if !text.trim().is_empty() => return Some(text),
        _ => {}
    }
    if matches!(surface_of_point(point), Surface::Password) {
        return None;
    }
    control_at(point).and_then(read_edit_selection)
}

fn surface_of_point(point: Point) -> Surface {
    let Some(window) = control_at(point) else {
        return Surface::Other;
    };
    let class = class_name(window);
    if is_edit_class(&class) {
        return if edit_has_password_style(window) {
            Surface::Password
        } else {
            Surface::ClassicEdit
        };
    }
    let root = root_window(window);
    if is_terminal_class(&class_name(root)) || terminal_process_name(root).is_some() {
        Surface::Terminal
    } else {
        Surface::Other
    }
}

fn process_id(window: HWND) -> u32 {
    let mut process = 0u32;
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    process
}

#[cfg(test)]
mod tests {
    use super::{is_edit_class, is_terminal_class, selection_end};
    use crate::selection::Point;

    fn is_terminal_process(name: &str) -> bool {
        super::TERMINAL_EXES.contains(&name.to_ascii_lowercase().as_str())
    }

    #[test]
    fn edit_classes_are_recognized_and_other_controls_are_not() {
        for class in ["Edit", "RichEdit20W", "RICHEDIT60W", "RichEdit"] {
            assert!(is_edit_class(class), "{class}");
        }
        for class in ["Button", "Static", "EditBoxes", "Chrome_WidgetWin_1"] {
            assert!(!is_edit_class(class), "{class}");
        }
    }

    #[test]
    fn selection_end_is_the_bottom_right_of_the_last_line() {
        // Two lines: (10, 20, 100x15) then (10, 35, 40x15).
        let rects = [10.0, 20.0, 100.0, 15.0, 10.0, 35.0, 40.0, 15.0];
        assert_eq!(selection_end(&rects), Some(Point { x: 50, y: 50 }));
        assert_eq!(selection_end(&[]), None);
        assert_eq!(
            selection_end(&[1.0, 2.0, 3.0]),
            None,
            "partial quadruples read nothing"
        );
    }

    #[test]
    fn terminal_classes_and_programs_are_recognized() {
        for class in [
            "ConsoleWindowClass",
            "CASCADIA_HOSTING_WINDOW_CLASS",
            "mintty",
            "TermControl",
        ] {
            assert!(is_terminal_class(class), "{class}");
        }
        for class in ["Notepad", "Chrome_WidgetWin_1", "Edit"] {
            assert!(!is_terminal_class(class), "{class}");
        }
        assert!(is_terminal_process("WindowsTerminal.exe"));
        assert!(is_terminal_process("conhost.exe"));
        assert!(!is_terminal_process("notepad.exe"));
    }
}
