use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use toolkit::desktop::Desktop;
use toolkit::llm::{CredentialStore, UreqChatClient, WindowsCredentials};
use toolkit::settings::Settings;
use toolkit::{LlmServices, Shell, ShellEvent, ShellPlatform};

fn main() -> Result<(), slint::PlatformError> {
    let desktop = Desktop::new()?;
    let settings_path = Settings::default_path();
    let first_run = !settings_path.exists();
    let settings = Settings::load(&settings_path);
    let credentials = WindowsCredentials::new();
    let api_key = credentials.get().unwrap_or_else(|error| {
        eprintln!("could not read the API key: {error}");
        None
    });
    let shell = Rc::new(RefCell::new(Shell::with_llm(
        desktop,
        settings,
        Some(settings_path),
        LlmServices {
            client: Arc::new(UreqChatClient::new(Duration::from_secs(15))),
            credentials: Box::new(credentials),
            api_key,
        },
    )));
    shell.borrow().platform().wire(Rc::downgrade(&shell));
    if first_run {
        // Settings carries the warning the keyboard hook must show once.
        shell.borrow_mut().handle(ShellEvent::Settings);
    }

    let receiver = GlobalHotKeyEvent::receiver().clone();
    let weak = Rc::downgrade(&shell);
    let mut ticks = 0u32;
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(25),
        move || {
            let Some(shell) = weak.upgrade() else {
                return;
            };
            let mut shell = shell.borrow_mut();
            while let Ok(event) = receiver.try_recv() {
                if event.state == HotKeyState::Pressed {
                    if let Some(shell_event) = shell.platform().shell_event_for_hotkey(event.id()) {
                        shell.handle(shell_event);
                    }
                }
            }
            ticks += 1;
            if ticks >= 40 {
                ticks = 0;
                if let Some(shell) = weak.upgrade() {
                    shell.borrow_mut().handle(ShellEvent::Tick);
                }
            }
            if let Some(shell) = weak.upgrade() {
                shell.borrow_mut().poll();
            }
            if let Some(shell) = weak.upgrade() {
                shell.borrow_mut().tick(Instant::now());
            }
        },
    );

    slint::run_event_loop()
}
