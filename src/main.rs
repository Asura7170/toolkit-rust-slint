use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use toolkit::desktop::Desktop;
use toolkit::settings::Settings;
use toolkit::{Shell, ShellEvent};

fn main() -> Result<(), slint::PlatformError> {
    let desktop = Desktop::new()?;
    let settings_path = Settings::default_path();
    let settings = Settings::load(&settings_path);
    let shell = Rc::new(RefCell::new(Shell::with_settings(
        desktop,
        settings,
        Some(settings_path),
    )));
    shell.borrow().platform().wire(Rc::downgrade(&shell));

    let receiver = GlobalHotKeyEvent::receiver().clone();
    let weak = Rc::downgrade(&shell);
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(25),
        move || {
            while let Ok(event) = receiver.try_recv() {
                if event.state == HotKeyState::Pressed {
                    if let Some(shell) = weak.upgrade() {
                        shell.borrow_mut().handle(ShellEvent::Hotkey);
                    }
                }
            }
        },
    );

    slint::run_event_loop()
}
