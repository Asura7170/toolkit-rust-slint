//! The dedicated-thread low-level keyboard hook that detects double chords.
//! Its callback only feeds a pre-allocated `TapMachine`: no allocation, no
//! character is read, nothing is logged or stored, and the thread's message
//! loop does the reporting. A watchdog reinstalls the hook, because Windows
//! silently removes low-level hooks that stop being served.

use std::cell::{Cell, UnsafeCell};
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{GetLastError, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN,
    VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, MsgWaitForMultipleObjectsEx, PeekMessageW,
    PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HHOOK,
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

use crate::double_chord::{Binding, KeyEvent, Modifiers, TapMachine};

/// The hook is assumed dead after this much input activity it never saw.
const WATCHDOG_MS: u32 = 30_000;

struct HookState {
    machine: UnsafeCell<TapMachine>,
    /// The system tick of the last event the callback saw, for the watchdog.
    last_tick: Cell<u32>,
    fired: Cell<bool>,
}

/// Only one sequence hook exists at a time; it is installed and read on the
/// hook thread itself.
static STATE: AtomicPtr<HookState> = AtomicPtr::new(ptr::null_mut());

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let state = STATE.load(Ordering::Acquire);
    if code < 0 || state.is_null() {
        return CallNextHookEx(ptr::null_mut(), code, wparam, lparam);
    }
    let event = &*(lparam as *const KBDLLHOOKSTRUCT);
    let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    let state = &*state;
    state.last_tick.set(event.time);
    let machine = &mut *state.machine.get();
    let swallow = machine.on_event(KeyEvent {
        vk: event.vkCode as u16,
        down,
        injected: event.flags & LLKHF_INJECTED != 0,
        at_ms: u64::from(event.time),
    });
    if machine.take_fired() {
        state.fired.set(true);
    }
    if swallow {
        1
    } else {
        CallNextHookEx(ptr::null_mut(), code, wparam, lparam)
    }
}

/// The installed sequence hook. Dropping it stops the thread and removes the
/// hook.
pub struct SequenceHook {
    thread_id: u32,
    events: Receiver<()>,
    join: Option<JoinHandle<()>>,
}

impl SequenceHook {
    pub fn install(binding: Binding) -> Result<Self, String> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let (fire_tx, events) = mpsc::channel();
        let join = thread::Builder::new()
            .name("toolkit-double-chord".to_string())
            .spawn(move || run(binding, fire_tx, ready_tx))
            .map_err(|error| format!("double chord thread: {error}"))?;
        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread_id,
                events,
                join: Some(join),
            }),
            Ok(Err(error)) => Err(error),
            Err(_) => Err("double chord thread stopped before installing".to_string()),
        }
    }

    /// True when the binding fired since the last call.
    pub fn take_fired(&mut self) -> bool {
        let mut fired = false;
        while self.events.try_recv().is_ok() {
            fired = true;
        }
        fired
    }
}

impl Drop for SequenceHook {
    fn drop(&mut self) {
        let Some(join) = self.join.take() else {
            return;
        };
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }
        let _ = join.join();
    }
}

fn run(binding: Binding, fire: Sender<()>, ready: Sender<Result<u32, String>>) {
    unsafe {
        // Force a message queue before publishing the thread id, so the
        // WM_QUIT that stops the loop can always be posted.
        let mut message: MSG = std::mem::zeroed();
        PeekMessageW(&mut message, ptr::null_mut(), 0, 0, 0);
        let thread_id = GetCurrentThreadId();
        let last_tick = last_input();
        let state = Box::new(HookState {
            machine: UnsafeCell::new(TapMachine::new(binding, held_modifiers())),
            last_tick: Cell::new(last_tick),
            fired: Cell::new(false),
        });
        STATE.store(state.as_ref() as *const _ as *mut _, Ordering::Release);

        let mut hook = install_hook();
        if hook.is_null() {
            STATE.store(ptr::null_mut(), Ordering::Release);
            let error = format!("keyboard hook: error {}", GetLastError());
            let _ = ready.send(Err(error));
            return;
        }
        let _ = ready.send(Ok(thread_id));

        loop {
            MsgWaitForMultipleObjectsEx(0, ptr::null(), 1000, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut quit = false;
            loop {
                if PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) == 0 {
                    break;
                }
                if message.message == WM_QUIT {
                    quit = true;
                    break;
                }
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            if state.fired.take() {
                let _ = fire.send(());
            }
            if quit {
                break;
            }
            if watchdog_expired(state.last_tick.get(), last_input()) {
                UnhookWindowsHookEx(hook);
                hook = install_hook();
                if hook.is_null() {
                    eprintln!(
                        "could not reinstall the keyboard hook: error {}",
                        GetLastError()
                    );
                    break;
                }
                state.last_tick.set(last_input());
            }
        }

        STATE.store(ptr::null_mut(), Ordering::Release);
        if !hook.is_null() {
            UnhookWindowsHookEx(hook);
        }
    }
}

unsafe fn install_hook() -> HHOOK {
    SetWindowsHookExW(
        WH_KEYBOARD_LL,
        Some(keyboard_proc),
        GetModuleHandleW(ptr::null()),
        0,
    )
}

unsafe fn last_input() -> u32 {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if GetLastInputInfo(&mut info) == 0 {
        0
    } else {
        info.dwTime
    }
}

fn watchdog_expired(last_event: u32, now_input: u32) -> bool {
    now_input.wrapping_sub(last_event) >= WATCHDOG_MS
}

fn held_modifiers() -> Modifiers {
    unsafe fn held(key: u16) -> bool {
        GetAsyncKeyState(i32::from(key)) & (0x8000u16 as i16) != 0
    }
    unsafe {
        Modifiers {
            ctrl: held(VK_CONTROL),
            alt: held(VK_MENU),
            shift: held(VK_SHIFT),
            win: held(VK_LWIN) || held(VK_RWIN),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{watchdog_expired, SequenceHook};
    use crate::double_chord::{Binding, Modifiers};

    #[test]
    fn the_hook_thread_installs_and_stops_cleanly() {
        let hook = SequenceHook::install(Binding {
            vk: 0x43,
            modifiers: Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
            window_ms: 300,
        })
        .expect("the low-level keyboard hook installs on Windows");

        drop(hook);
    }

    #[test]
    fn the_watchdog_reinstalls_only_after_input_the_hook_never_saw() {
        assert!(!watchdog_expired(1000, 1000 + 29_999));
        assert!(watchdog_expired(1000, 1000 + 30_000));
        assert!(!watchdog_expired(1000, 1000), "silence is not a dead hook");
    }
}
