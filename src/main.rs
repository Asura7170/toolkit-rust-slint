use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(windows)]
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use toolkit::desktop::Desktop;
use toolkit::llm::{CredentialStore, UreqChatClient, WindowsCredentials};
use toolkit::ocr::{Models, OarOcrEngine};
use toolkit::settings::Settings;
#[cfg(windows)]
use toolkit::ShellPlatform;
use toolkit::{LlmServices, Shell, ShellEvent};

fn main() -> Result<(), slint::PlatformError> {
    #[cfg(target_os = "linux")]
    let (instance_sender, instance_events) = std::sync::mpsc::channel();
    #[cfg(target_os = "linux")]
    let _instance_guard = match toolkit::linux_instance::acquire(instance_sender) {
        toolkit::linux_instance::AcquireOutcome::Primary(guard) => guard,
        toolkit::linux_instance::AcquireOutcome::SecondInstance => {
            eprintln!("{}", toolkit::linux_instance::second_instance_notice());
            return Ok(());
        }
    };
    let desktop = Desktop::new()?;
    let settings_path = Settings::default_path();
    let first_run = !settings_path.exists();
    let settings = Settings::load(&settings_path);
    let models = Models::detect(settings.ocr_model, toolkit::ocr::cache_has);
    let credentials = WindowsCredentials::new();
    let api_key = credentials.get().unwrap_or_else(|error| {
        eprintln!("could not read the API key: {error}");
        None
    });
    let shell = Rc::new(RefCell::new(
        Shell::with_llm(
            desktop,
            settings,
            Some(settings_path),
            LlmServices {
                client: Arc::new(UreqChatClient::new(Duration::from_secs(15))),
                credentials: Box::new(credentials),
                api_key,
            },
        )
        .with_ocr_engine(Arc::new(OarOcrEngine::new()))
        .with_models(models),
    ));
    shell.borrow().platform().wire(Rc::downgrade(&shell));
    if first_run {
        // Settings carries the warning the keyboard hook must show once.
        shell.borrow_mut().handle(ShellEvent::Settings);
    }
    #[cfg(target_os = "linux")]
    if first_run {
        if let Err(error) = toolkit::linux_autostart::register_first_run() {
            shell.borrow_mut().handle(ShellEvent::Notice(format!(
                "Starting at login could not be set up: {error}"
            )));
        }
    }

    #[cfg(windows)]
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
            #[cfg(windows)]
            while let Ok(event) = receiver.try_recv() {
                if event.state == HotKeyState::Pressed {
                    if let Some(shell_event) = shell.platform().shell_event_for_hotkey(event.id()) {
                        shell.handle(shell_event);
                    }
                }
            }
            #[cfg(target_os = "linux")]
            while let Ok(event) = instance_events.try_recv() {
                shell.handle(event);
            }
            #[cfg(target_os = "linux")]
            loop {
                let Some(event) = shell.platform_mut().take_portal_event() else {
                    break;
                };
                shell.handle(event);
            }
            shell.tick(Instant::now());
            shell.poll();
            ticks += 1;
            if ticks >= 40 {
                ticks = 0;
                shell.handle(ShellEvent::Tick);
            }
        },
    );

    slint::run_event_loop()
}
