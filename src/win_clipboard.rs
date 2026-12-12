//! Windows Clipboard monitoring: a message-only window on its own thread,
//! registered with `AddClipboardFormatListener`. `WM_CLIPBOARDUPDATE` only
//! sets a flag; the Shell's 25 ms poll drains it and reads the then-current
//! payload, which coalesces bursts to the latest copy — all a history list
//! needs, and one consumer on the Slint event loop.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    TranslateMessage, HWND_MESSAGE, MSG, WM_CLIPBOARDUPDATE, WNDCLASSW,
};

use crate::history::{producer_excluded, ClipboardObservation};
use crate::selection::ClipboardPayload;

static PENDING: AtomicBool = AtomicBool::new(false);

/// Owns the listener thread registration result and sequence de-duplication.
/// The thread itself lives for the process: the toolkit is resident, and a
/// `shortcut:` removal path exists only if a future quit-cleanup needs it.
pub struct ClipboardListener {
    available: bool,
    last_sequence: u32,
}

impl ClipboardListener {
    pub fn start() -> Self {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            run(sender);
        });
        let available = receiver
            .recv_timeout(Duration::from_secs(2))
            .unwrap_or(false);
        Self {
            available,
            last_sequence: 0,
        }
    }

    pub fn available(&self) -> bool {
        self.available
    }

    pub fn sequence(&self) -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    /// Consumes the update flag set by the listener window procedure.
    pub fn take_pending(&self) -> bool {
        PENDING.swap(false, Ordering::AcqRel)
    }

    /// Builds the observation for a payload read after a pending update,
    /// dropping one whose sequence was already delivered.
    pub fn observe(&mut self, payload: ClipboardPayload) -> Option<ClipboardObservation> {
        let sequence = self.sequence();
        if sequence != 0 && sequence == self.last_sequence {
            return None;
        }
        self.last_sequence = sequence;
        Some(ClipboardObservation {
            sequence,
            sensitive: producer_excluded(
                format_value("CanIncludeInClipboardHistory"),
                format_value("CanUploadToCloudClipboard"),
            ),
            payload,
        })
    }
}

/// The registered clipboard format's DWORD value, when the format is present.
fn format_value(name: &str) -> Option<i32> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let id = unsafe { RegisterClipboardFormatW(wide.as_ptr()) };
    if id == 0 || unsafe { IsClipboardFormatAvailable(id) } == 0 {
        return None;
    }
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let handle = GetClipboardData(id);
        let value = if handle.is_null() {
            None
        } else {
            let ptr = GlobalLock(handle);
            let value = (!ptr.is_null()).then(|| *(ptr as *const i32));
            if !ptr.is_null() {
                let _ = GlobalUnlock(handle);
            }
            value
        };
        let _ = CloseClipboard();
        value
    }
}

unsafe fn run(report: Sender<bool>) {
    let class_name: Vec<u16> = "ToolkitClipboardListener\0".encode_utf16().collect();
    let instance = GetModuleHandleW(std::ptr::null());
    let class = WNDCLASSW {
        style: Default::default(),
        lpfnWndProc: Some(window_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 {
        let _ = report.send(false);
        return;
    }
    let hwnd = CreateWindowExW(
        0,
        class_name.as_ptr(),
        std::ptr::null(),
        0,
        0,
        0,
        0,
        0,
        HWND_MESSAGE,
        std::ptr::null_mut(),
        instance,
        std::ptr::null(),
    );
    if hwnd.is_null() {
        let _ = report.send(false);
        return;
    }
    let _ = report.send(AddClipboardFormatListener(hwnd) != 0);
    let mut message: MSG = std::mem::zeroed();
    loop {
        if GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) <= 0 {
            break;
        }
        let _ = TranslateMessage(&message);
        DispatchMessageW(&message);
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_CLIPBOARDUPDATE {
        PENDING.store(true, Ordering::Release);
    }
    DefWindowProcW(hwnd, message, wparam, lparam)
}
#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use crate::selection::{ClipboardPayload, SelectionProbe};

    /// Live adapter smoke: registers the real listener, writes the real
    /// Clipboard and expects `WM_CLIPBOARDUPDATE` to deliver it. Ignored by
    /// default because it clobbers the user's Clipboard (restored after).
    #[test]
    #[ignore = "clobbers the real clipboard; run with --run-ignored"]
    fn the_live_listener_sees_a_real_copy() {
        let mut listener = super::ClipboardListener::start();
        assert!(
            listener.available(),
            "AddClipboardFormatListener registered"
        );

        let prior = arboard::Clipboard::new()
            .and_then(|mut clipboard| clipboard.get_text())
            .ok();
        let marker = format!("toolkit-listener-smoke-{}", listener.sequence());
        arboard::Clipboard::new()
            .expect("clipboard opens")
            .set_text(marker.clone())
            .expect("clipboard writes");

        let probe = crate::win_selection::WindowsSelection::new();
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut seen = None;
        while Instant::now() < deadline && seen.is_none() {
            if listener.take_pending() {
                seen = listener.observe(probe.clipboard_payload());
            } else {
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        if let Some(prior) = prior {
            let _ = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(prior));
        }
        let observation = seen.expect("WM_CLIPBOARDUPDATE delivered within 3 s");
        assert_eq!(observation.payload, ClipboardPayload::Text(marker));
        assert!(!observation.sensitive);
    }
}
