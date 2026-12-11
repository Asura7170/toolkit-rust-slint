slint::include_modules!();

pub mod calculator;
pub mod colors;
pub mod desktop;
pub mod emoji;
pub mod llm;
pub mod routing;
pub mod settings;
pub mod timer;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use llm::{ChatClient, CredentialStore, LlmConfig, LlmError};
use routing::{Router, Row, RowAction, RowKind};
use settings::Keywords;

/// A rectangle of the primary monitor that is free for windows, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Top-centre placement for a window of `window_width` physical pixels.
pub fn top_center_position(work_area: WorkArea, window_width: u32) -> (i32, i32) {
    (
        work_area.x + (work_area.width as i32 - window_width as i32) / 2,
        work_area.y,
    )
}

/// The LLM services the shell uses: HTTP client, key store and the key loaded at start.
pub struct LlmServices {
    pub client: Arc<dyn ChatClient>,
    pub credentials: Box<dyn CredentialStore>,
    pub api_key: Option<String>,
}

impl Default for LlmServices {
    fn default() -> Self {
        Self {
            client: Arc::new(llm::UnconfiguredClient),
            credentials: Box::new(llm::NoCredentials),
            api_key: None,
        }
    }
}

/// The platform services the resident shell needs; tests replace them with fakes.
pub trait ShellPlatform {
    fn register_hotkey(&mut self) -> Result<(), String>;
    fn show_bar(&mut self);
    fn hide_bar(&mut self);
    fn bar_visible(&self) -> bool;
    /// Physical size of the Bar, valid after it has been shown.
    fn bar_size(&self) -> (u32, u32);
    fn move_bar(&mut self, position: (i32, i32));
    /// Replaces the rows shown in the Bar and selects the given index.
    fn display_results(&mut self, rows: &[Row], selected: usize);
    /// Copies the text to the Clipboard.
    fn copy_text(&mut self, text: &str);
    /// Inserts text into the foreground app; false when the platform cannot.
    fn insert_text(&mut self, text: &str) -> bool;
    /// Shows an on-screen alert when a Timer finishes.
    fn show_timer_alert(&mut self, message: &str);
    fn show_settings(&mut self, settings: &settings::Settings);
    fn show_llm_status(&mut self, text: &str);
    fn hide_settings(&mut self);
    fn settings_visible(&self) -> bool;
    fn work_area(&self) -> WorkArea;
    fn quit(&mut self);
}

pub enum ShellEvent {
    /// The Alt+Space hotkey fired.
    Hotkey,
    /// Escape was pressed inside the Bar.
    Escape,
    /// The Bar lost the foreground.
    FocusLost,
    /// Settings was requested from the tray.
    Settings,
    /// The Settings window was closed.
    SettingsClosed,
    /// The text in the Bar changed.
    QueryEdited(String),
    /// Enter was pressed on a row of the current results.
    Activate(usize),
    /// A keyword was edited in Settings.
    KeywordsChanged(Keywords),
    /// The LLM endpoint, model and key were saved from Settings.
    LlmSaved {
        endpoint: String,
        model: String,
        api_key: String,
    },
    /// The Test button was pressed in Settings.
    LlmTest,
    /// The background chat request finished.
    AiAnswered(Result<String, LlmError>),
    /// The background Test request finished.
    LlmTested(Result<String, LlmError>),
    /// Quit was requested from the tray.
    Quit,
}

/// Resident state machine: the public surface the end-to-end harness drives.
pub struct Shell<P: ShellPlatform> {
    platform: P,
    router: Router,
    settings: settings::Settings,
    settings_path: Option<PathBuf>,
    rows: Vec<Row>,
    timer: Option<crate::timer::Countdown>,
    last_query: String,
    api_key: Option<String>,
    client: Arc<dyn ChatClient>,
    credentials: Box<dyn CredentialStore>,
    pending_ask: Option<Receiver<Result<String, LlmError>>>,
    pending_test: Option<Receiver<Result<String, LlmError>>>,
}

impl<P: ShellPlatform> Shell<P> {
    pub fn new(platform: P) -> Self {
        Self::with_settings(platform, settings::Settings::default(), None)
    }

    pub fn with_settings(
        platform: P,
        settings: settings::Settings,
        settings_path: Option<PathBuf>,
    ) -> Self {
        Self::with_llm(platform, settings, settings_path, LlmServices::default())
    }

    pub fn with_llm(
        mut platform: P,
        settings: settings::Settings,
        settings_path: Option<PathBuf>,
        llm: LlmServices,
    ) -> Self {
        if let Err(error) = platform.register_hotkey() {
            eprintln!("the Alt+Space hotkey is unavailable: {error}");
        }
        let router = Router::new(settings.keywords.clone());
        Self {
            platform,
            router,
            settings,
            settings_path,
            rows: Vec::new(),
            timer: None,
            last_query: String::new(),
            api_key: llm.api_key,
            client: llm.client,
            credentials: llm.credentials,
            pending_ask: None,
            pending_test: None,
        }
    }

    pub fn handle(&mut self, event: ShellEvent) {
        match event {
            ShellEvent::Hotkey => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                } else {
                    self.platform.show_bar();
                    let (width, _) = self.platform.bar_size();
                    let position = top_center_position(self.platform.work_area(), width);
                    self.platform.move_bar(position);
                }
            }
            ShellEvent::Escape | ShellEvent::FocusLost => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                }
            }
            ShellEvent::Settings => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                }
                self.platform.show_settings(&self.settings);
            }
            ShellEvent::SettingsClosed => self.platform.hide_settings(),
            ShellEvent::QueryEdited(text) => {
                self.last_query = text.trim().to_string();
                let routed = self.router.route(&text);
                self.rows = routed.rows;
                self.platform.display_results(&self.rows, routed.selected);
            }
            ShellEvent::Activate(index) => {
                if let Some(row) = self.rows.get(index) {
                    match &row.action {
                        RowAction::Copy(text) => self.platform.copy_text(text),
                        RowAction::Insert(text) => {
                            if !self.platform.insert_text(text) {
                                self.platform.copy_text(text);
                            }
                        }
                        RowAction::StartTimer(seconds) => {
                            self.timer = crate::timer::Countdown::new(Instant::now(), *seconds);
                        }
                        RowAction::Stub => {
                            if row.kind == RowKind::AskAi {
                                self.ask_ai();
                            }
                        }
                    }
                }
            }
            ShellEvent::KeywordsChanged(keywords) => {
                let Some(keywords) = keywords.normalized() else {
                    eprintln!("ignored Bar keywords containing whitespace or duplicates");
                    return;
                };
                self.settings.keywords = keywords;
                self.router.set_keywords(self.settings.keywords.clone());
                if let Some(path) = &self.settings_path {
                    if let Err(error) = self.settings.save(path) {
                        eprintln!("could not save the settings: {error}");
                    }
                }
            }
            ShellEvent::LlmSaved {
                endpoint,
                model,
                api_key,
            } => {
                self.settings.llm = LlmConfig {
                    endpoint: endpoint.trim().to_string(),
                    model: model.trim().to_string(),
                };
                if let Some(path) = &self.settings_path {
                    if let Err(error) = self.settings.save(path) {
                        self.platform
                            .show_llm_status(&format!("The settings could not be saved: {error}."));
                        return;
                    }
                }
                let key = api_key.trim();
                let status = if key.is_empty() {
                    "Saved. The API key was left unchanged.".to_string()
                } else {
                    match self.credentials.set(key) {
                        Ok(()) => {
                            self.api_key = Some(key.to_string());
                            "Saved. The API key is stored in Windows Credential Manager."
                                .to_string()
                        }
                        Err(error) => format!("The API key was not saved: {error}."),
                    }
                };
                self.platform.show_llm_status(&status);
            }
            ShellEvent::LlmTest => self.test_llm(),
            ShellEvent::AiAnswered(result) => {
                let row = match result {
                    Ok(answer) => {
                        let answer = answer.trim().to_string();
                        if answer.is_empty() {
                            Row::new(
                                RowKind::AskAi,
                                LlmError::Failed("empty answer".to_string()).message(),
                                "Ask AI",
                                RowAction::Stub,
                            )
                        } else {
                            Row::new(
                                RowKind::AskAi,
                                answer.clone(),
                                "Copy answer",
                                RowAction::Copy(answer),
                            )
                        }
                    }
                    Err(error) => {
                        Row::new(RowKind::AskAi, error.message(), "Ask AI", RowAction::Stub)
                    }
                };
                self.rows = vec![row];
                self.platform.display_results(&self.rows, 0);
            }
            ShellEvent::LlmTested(result) => {
                let status = match result {
                    Ok(_) => "The endpoint answered. The API key works.".to_string(),
                    Err(error) => error.message(),
                };
                self.platform.show_llm_status(&status);
            }
            ShellEvent::Quit => self.platform.quit(),
        }
    }

    /// Advances the resident clock; a finished Timer alerts once.
    pub fn tick(&mut self, now: Instant) {
        if self.timer.is_some_and(|countdown| countdown.expired(now)) {
            self.timer = None;
            self.platform.show_timer_alert("Timer finished");
        }
    }

    /// Drains background request results; call from the event loop timer.
    pub fn poll(&mut self) {
        if let Some(receiver) = self.pending_ask.take() {
            match receiver.try_recv() {
                Ok(result) => self.handle(ShellEvent::AiAnswered(result)),
                Err(TryRecvError::Empty) => self.pending_ask = Some(receiver),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if let Some(receiver) = self.pending_test.take() {
            match receiver.try_recv() {
                Ok(result) => self.handle(ShellEvent::LlmTested(result)),
                Err(TryRecvError::Empty) => self.pending_test = Some(receiver),
                Err(TryRecvError::Disconnected) => {}
            }
        }
    }

    fn ask_ai(&mut self) {
        let question = self.last_query.trim().to_string();
        if question.is_empty() {
            return;
        }
        if let Some(issue) = self.setup_issue() {
            self.rows = vec![Row::new(
                RowKind::AskAi,
                "Ask AI is not set up",
                &issue,
                RowAction::Stub,
            )];
            self.platform.display_results(&self.rows, 0);
            return;
        }

        let config = self.settings.llm.clone();
        let key = self.api_key.clone().expect("setup checked a key");
        let client = Arc::clone(&self.client);
        self.rows = vec![Row::new(
            RowKind::AskAi,
            "Asking...",
            "Waiting for the endpoint",
            RowAction::Stub,
        )];
        self.platform.display_results(&self.rows, 0);

        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(client.chat(&config, &key, &question));
        });
        self.pending_ask = Some(receiver);
    }

    fn test_llm(&mut self) {
        if let Some(issue) = self.setup_issue() {
            self.platform.show_llm_status(&issue);
            return;
        }

        let config = self.settings.llm.clone();
        let key = self.api_key.clone().expect("setup checked a key");
        let client = Arc::clone(&self.client);
        self.platform.show_llm_status("Testing the endpoint...");

        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(client.chat(&config, &key, "Hello"));
        });
        self.pending_test = Some(receiver);
    }

    fn setup_issue(&self) -> Option<String> {
        if !self.settings.llm.is_configured() {
            Some("Add the endpoint URL and model in Settings.".to_string())
        } else if self.api_key.is_none() {
            Some("Add the API key in Settings.".to_string())
        } else {
            None
        }
    }

    pub fn bar_visible(&self) -> bool {
        self.platform.bar_visible()
    }

    pub fn settings_visible(&self) -> bool {
        self.platform.settings_visible()
    }

    pub fn platform(&self) -> &P {
        &self.platform
    }

    pub fn settings(&self) -> &settings::Settings {
        &self.settings
    }
}
