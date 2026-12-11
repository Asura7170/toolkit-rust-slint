use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use toolkit::library::{DownloadCandidate, Favorite};
use toolkit::llm::{ChatClient, CredentialStore, LlmConfig, LlmError};
use toolkit::programs::Program;
use toolkit::routing::{LaunchTarget, Row, RowAction, RowKind};
use toolkit::settings::{Keywords, Settings};
use toolkit::{top_center_position, LlmServices, Shell, ShellEvent, ShellPlatform, WorkArea};

/// Fake platform adapters: no Slint, no OS, only the contract the shell needs.
struct FakePlatform {
    bar_visible: bool,
    bar_size: (u32, u32),
    bar_positions: Vec<(i32, i32)>,
    settings_visible: bool,
    settings_shown: Option<Settings>,
    llm_status: Vec<String>,
    work_area: WorkArea,
    hotkey_error: Option<String>,
    hotkey_registered: bool,
    quit_requested: bool,
    rows: Vec<Row>,
    selected: usize,
    copied: Vec<String>,
    inserted: Vec<String>,
    insertion_works: bool,
    alerts: Vec<String>,
    programs: Vec<Program>,
    downloads: Vec<DownloadCandidate>,
    opened: Vec<LaunchTarget>,
    foreground: Option<PathBuf>,
    favorites: Vec<Favorite>,
}

impl FakePlatform {
    fn new() -> Self {
        Self {
            bar_visible: false,
            bar_size: (580, 132),
            bar_positions: Vec::new(),
            settings_visible: false,
            settings_shown: None,
            llm_status: Vec::new(),
            work_area: WorkArea {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            },
            hotkey_error: None,
            hotkey_registered: false,
            quit_requested: false,
            rows: Vec::new(),
            selected: 0,
            copied: Vec::new(),
            inserted: Vec::new(),
            insertion_works: true,
            alerts: Vec::new(),
            programs: Vec::new(),
            downloads: Vec::new(),
            opened: Vec::new(),
            foreground: None,
            favorites: Vec::new(),
        }
    }

    fn with_hotkey_error(error: &str) -> Self {
        Self {
            hotkey_error: Some(error.to_string()),
            ..Self::new()
        }
    }

    fn last_llm_status(&self) -> &str {
        self.llm_status.last().map(String::as_str).unwrap_or("")
    }
}

impl ShellPlatform for FakePlatform {
    fn register_hotkey(&mut self) -> Result<(), String> {
        if let Some(error) = &self.hotkey_error {
            return Err(error.clone());
        }
        self.hotkey_registered = true;
        Ok(())
    }

    fn show_bar(&mut self) {
        self.bar_visible = true;
    }

    fn hide_bar(&mut self) {
        self.bar_visible = false;
    }

    fn bar_visible(&self) -> bool {
        self.bar_visible
    }

    fn bar_size(&self) -> (u32, u32) {
        self.bar_size
    }

    fn move_bar(&mut self, position: (i32, i32)) {
        self.bar_positions.push(position);
    }

    fn show_settings(&mut self, settings: &Settings) {
        self.settings_shown = Some(settings.clone());
        self.settings_visible = true;
    }

    fn show_favorites(&mut self, favorites: &[Favorite]) {
        self.favorites = favorites.to_vec();
    }

    fn show_llm_status(&mut self, text: &str) {
        self.llm_status.push(text.to_string());
    }

    fn hide_settings(&mut self) {
        self.settings_visible = false;
    }

    fn settings_visible(&self) -> bool {
        self.settings_visible
    }

    fn display_results(&mut self, rows: &[Row], selected: usize) {
        self.rows = rows.to_vec();
        self.selected = selected;
    }

    fn copy_text(&mut self, text: &str) {
        self.copied.push(text.to_string());
    }

    fn insert_text(&mut self, text: &str) -> bool {
        if !self.insertion_works {
            return false;
        }
        self.inserted.push(text.to_string());
        true
    }

    fn show_timer_alert(&mut self, message: &str) {
        self.alerts.push(message.to_string());
    }

    fn work_area(&self) -> WorkArea {
        self.work_area
    }

    fn refresh_programs(&mut self) -> Vec<Program> {
        self.programs.clone()
    }

    fn download_candidates(&mut self) -> Vec<DownloadCandidate> {
        self.downloads.clone()
    }

    fn open_item(&mut self, target: &LaunchTarget) {
        self.opened.push(target.clone());
    }

    fn foreground_app(&mut self) -> Option<PathBuf> {
        self.foreground.clone()
    }

    fn clear_query(&mut self) {}

    fn quit(&mut self) {
        self.quit_requested = true;
        self.bar_visible = false;
        self.settings_visible = false;
    }
}

#[derive(Clone, Copy)]
enum FakeAnswer {
    Reply(&'static str),
    Rejected,
    Unreachable,
}

struct FakeChat {
    answer: FakeAnswer,
    calls: Mutex<Vec<(LlmConfig, String, String)>>,
}

impl FakeChat {
    fn new(answer: FakeAnswer) -> Arc<Self> {
        Arc::new(Self {
            answer,
            calls: Mutex::new(Vec::new()),
        })
    }

    fn calls(&self) -> Vec<(LlmConfig, String, String)> {
        self.calls.lock().expect("fake calls").clone()
    }
}

impl ChatClient for FakeChat {
    fn chat(&self, config: &LlmConfig, api_key: &str, prompt: &str) -> Result<String, LlmError> {
        self.calls.lock().expect("fake calls").push((
            config.clone(),
            api_key.to_string(),
            prompt.to_string(),
        ));
        match self.answer {
            FakeAnswer::Reply(text) => Ok(text.to_string()),
            FakeAnswer::Rejected => Err(LlmError::RejectedKey),
            FakeAnswer::Unreachable => Err(LlmError::Unreachable),
        }
    }
}

#[derive(Clone, Default)]
struct FakeCredentials(Arc<Mutex<Option<String>>>);

impl CredentialStore for FakeCredentials {
    fn get(&self) -> Result<Option<String>, String> {
        Ok(self.0.lock().expect("fake credentials").clone())
    }

    fn set(&self, secret: &str) -> Result<(), String> {
        *self.0.lock().expect("fake credentials") = Some(secret.to_string());
        Ok(())
    }
}

fn configured_settings() -> Settings {
    Settings {
        llm: LlmConfig {
            endpoint: "http://127.0.0.1:9/v1".to_string(),
            model: "fake-model".to_string(),
        },
        ..Settings::default()
    }
}

fn shell_with_llm(
    chat: Arc<FakeChat>,
    api_key: Option<&str>,
    credentials: FakeCredentials,
) -> Shell<FakePlatform> {
    Shell::with_llm(
        FakePlatform::new(),
        configured_settings(),
        None,
        LlmServices {
            client: chat,
            credentials: Box::new(credentials),
            api_key: api_key.map(str::to_string),
        },
    )
}

fn poll_until(shell: &mut Shell<FakePlatform>, done: impl Fn(&FakePlatform) -> bool) {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(2) {
        shell.poll();
        if done(shell.platform()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the background request did not finish in time");
}

fn temp_settings_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("toolkit-shell-{name}-{}.conf", std::process::id()))
}

#[test]
fn starting_registers_the_hotkey_and_shows_no_window() {
    let shell = Shell::new(FakePlatform::new());

    assert!(shell.platform().hotkey_registered);
    assert!(!shell.bar_visible());
    assert!(!shell.settings_visible());
}

#[test]
fn hotkey_opens_the_bar_at_the_top_centre_of_the_work_area() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::Hotkey);

    assert!(shell.bar_visible());
    assert_eq!(shell.platform().bar_positions, [(670, 0)]);
}

#[test]
fn hotkey_toggles_the_bar_closed() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::Hotkey);

    assert!(!shell.bar_visible());
}

#[test]
fn escape_hides_the_bar() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::Escape);

    assert!(!shell.bar_visible());
}

#[test]
fn focus_loss_hides_the_bar() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::FocusLost);

    assert!(!shell.bar_visible());
}

#[test]
fn settings_opens_separately_and_closing_it_keeps_the_toolkit_resident() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::Settings);

    assert!(shell.settings_visible());
    assert!(!shell.bar_visible());

    shell.handle(ShellEvent::SettingsClosed);

    assert!(!shell.settings_visible());
    assert!(!shell.platform().quit_requested);

    shell.handle(ShellEvent::Hotkey);
    assert!(
        shell.bar_visible(),
        "the resident process still answers the hotkey"
    );
}

#[test]
fn a_hotkey_registration_failure_is_logged_and_the_toolkit_stays_resident() {
    let mut shell = Shell::new(FakePlatform::with_hotkey_error(
        "Alt+Space is already taken",
    ));

    assert!(!shell.platform().hotkey_registered);
    assert!(!shell.bar_visible());

    shell.handle(ShellEvent::Hotkey);

    assert!(shell.bar_visible());
}

#[test]
fn quit_ends_the_resident_process() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::Quit);

    assert!(shell.platform().quit_requested);
}

#[test]
fn top_centre_uses_physical_pixels_from_any_work_area() {
    let work_area = WorkArea {
        x: 100,
        y: 40,
        width: 1000,
        height: 800,
    };

    assert_eq!(top_center_position(work_area, 580), (310, 40));
}

#[test]
fn typing_an_expression_shows_the_result_and_enter_copies_it_without_hiding_the_bar() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::QueryEdited("2+2".to_string()));

    assert!(shell.bar_visible());
    assert_eq!(shell.platform().rows[0].kind, RowKind::Calculator);
    assert_eq!(shell.platform().rows[0].title, "4");
    assert_eq!(shell.platform().selected, 0);

    shell.handle(ShellEvent::Activate(0));

    assert_eq!(shell.platform().copied, ["4"]);
    assert!(shell.bar_visible(), "Enter does not hide the Bar");
}

#[test]
fn enter_on_an_emoji_inserts_it_into_the_foreground_app() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.handle(ShellEvent::QueryEdited("e thumbs up".to_string()));

    assert_eq!(
        shell.platform().rows[0].action,
        RowAction::Insert("👍".to_string())
    );

    shell.handle(ShellEvent::Activate(0));

    assert_eq!(shell.platform().inserted, ["👍"]);
    assert!(
        shell.platform().copied.is_empty(),
        "a successful insertion does not copy"
    );
}

#[test]
fn a_failed_emoji_insertion_falls_back_to_the_clipboard() {
    let mut platform = FakePlatform::new();
    platform.insertion_works = false;
    let mut shell = Shell::new(platform);
    shell.handle(ShellEvent::QueryEdited("e thumbs up".to_string()));

    shell.handle(ShellEvent::Activate(0));

    assert!(shell.platform().inserted.is_empty());
    assert_eq!(shell.platform().copied, ["👍"]);
}

#[test]
fn selecting_a_color_copies_hex_only() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.handle(ShellEvent::QueryEdited("c light blue".to_string()));

    shell.handle(ShellEvent::Activate(0));

    assert_eq!(shell.platform().copied, ["#add8e6"]);
}

#[test]
fn a_timer_alerts_once_when_it_expires() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.handle(ShellEvent::QueryEdited("t 90s".to_string()));
    shell.handle(ShellEvent::Activate(0));

    shell.tick(Instant::now());
    assert!(shell.platform().alerts.is_empty(), "not expired yet");

    shell.tick(Instant::now() + Duration::from_secs(91));
    assert_eq!(shell.platform().alerts, ["Timer finished"]);

    shell.tick(Instant::now() + Duration::from_secs(200));
    assert_eq!(shell.platform().alerts.len(), 1, "the alert fires once");
}

#[test]
fn a_calculator_mode_query_suppresses_global_rows() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::QueryEdited("1 2+2".to_string()));
    assert_eq!(shell.platform().rows.len(), 1);

    shell.handle(ShellEvent::QueryEdited("1".to_string()));
    assert_eq!(shell.platform().rows[0].kind, RowKind::AskAi);
}

#[test]
fn a_keyword_change_in_settings_applies_without_restart() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.handle(ShellEvent::KeywordsChanged(Keywords {
        calculator: "calc".to_string(),
        ..Keywords::default()
    }));

    shell.handle(ShellEvent::Settings);
    assert_eq!(
        shell
            .platform()
            .settings_shown
            .as_ref()
            .unwrap()
            .keywords
            .calculator,
        "calc"
    );

    shell.handle(ShellEvent::QueryEdited("1 2+2".to_string()));
    assert_eq!(shell.platform().rows[0].kind, RowKind::AskAi);

    shell.handle(ShellEvent::QueryEdited("calc 2+2".to_string()));
    assert_eq!(shell.platform().rows[0].title, "4");
}

#[test]
fn an_invalid_keyword_change_is_ignored() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::KeywordsChanged(Keywords {
        calculator: "one two".to_string(),
        ..Keywords::default()
    }));
    shell.handle(ShellEvent::QueryEdited("1 2+2".to_string()));

    assert_eq!(shell.platform().rows[0].title, "4");
}

#[test]
fn a_keyword_change_is_persisted_to_the_settings_file() {
    let path = temp_settings_path("keywords");
    fs_remove(&path);
    let mut shell =
        Shell::with_settings(FakePlatform::new(), Settings::default(), Some(path.clone()));

    shell.handle(ShellEvent::KeywordsChanged(Keywords {
        timer: "countdown".to_string(),
        ..Keywords::default()
    }));

    assert_eq!(Settings::load(&path).keywords.timer, "countdown");
    fs_remove(&path);
}

#[test]
fn llm_settings_persist_the_url_and_model_and_keep_the_key_out_of_the_file() {
    let path = temp_settings_path("llm");
    fs_remove(&path);
    let credentials = FakeCredentials::default();
    let mut shell = Shell::with_llm(
        FakePlatform::new(),
        Settings::default(),
        Some(path.clone()),
        LlmServices {
            client: FakeChat::new(FakeAnswer::Reply("hi")),
            credentials: Box::new(credentials.clone()),
            api_key: None,
        },
    );

    shell.handle(ShellEvent::LlmSaved {
        endpoint: " http://127.0.0.1:9/v1 ".to_string(),
        model: " fake-model ".to_string(),
        api_key: "sk-secret".to_string(),
    });

    let text = std::fs::read_to_string(&path).expect("settings file");
    assert!(text.contains("endpoint=http://127.0.0.1:9/v1"), "{text}");
    assert!(text.contains("model=fake-model"), "{text}");
    assert!(
        !text.contains("sk-secret"),
        "the key must not reach the file"
    );
    assert!(!text.contains("api_key"), "the key must not reach the file");
    assert_eq!(shell.settings().llm.endpoint, "http://127.0.0.1:9/v1");
    assert_eq!(
        credentials.get().expect("fake credentials").as_deref(),
        Some("sk-secret")
    );
    assert!(shell.platform().last_llm_status().contains("Saved"));
    fs_remove(&path);
}

#[test]
fn the_test_button_reports_a_working_endpoint_and_key() {
    let mut shell = shell_with_llm(
        FakeChat::new(FakeAnswer::Reply("Hello! How can I help?")),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    shell.handle(ShellEvent::LlmTest);
    assert_eq!(
        shell.platform().last_llm_status(),
        "Testing the endpoint..."
    );

    poll_until(&mut shell, |platform| {
        platform.last_llm_status() != "Testing the endpoint..."
    });

    let status = shell.platform().last_llm_status();
    assert!(status.contains("answered"), "{status}");
    assert!(status.contains("key works"), "{status}");
}

#[test]
fn the_test_button_separates_an_unreachable_endpoint_from_a_rejected_key() {
    let mut shell = shell_with_llm(
        FakeChat::new(FakeAnswer::Rejected),
        Some("sk-wrong"),
        FakeCredentials::default(),
    );
    shell.handle(ShellEvent::LlmTest);
    poll_until(&mut shell, |platform| {
        platform.last_llm_status() != "Testing the endpoint..."
    });
    let rejected = shell.platform().last_llm_status().to_string();
    assert!(rejected.contains("rejected the API key"), "{rejected}");
    assert!(!rejected.contains("did not answer"), "{rejected}");

    let mut shell = shell_with_llm(
        FakeChat::new(FakeAnswer::Unreachable),
        Some("sk-test"),
        FakeCredentials::default(),
    );
    shell.handle(ShellEvent::LlmTest);
    poll_until(&mut shell, |platform| {
        platform.last_llm_status() != "Testing the endpoint..."
    });
    let unreachable = shell.platform().last_llm_status().to_string();
    assert!(unreachable.contains("did not answer"), "{unreachable}");
    assert!(
        !unreachable.contains("rejected the API key"),
        "{unreachable}"
    );
}

#[test]
fn ask_ai_without_a_key_shows_a_setup_notice_instead_of_calling_out() {
    let chat = FakeChat::new(FakeAnswer::Reply("never sent"));
    let mut shell = shell_with_llm(chat.clone(), None, FakeCredentials::default());

    shell.handle(ShellEvent::QueryEdited("hello".to_string()));
    shell.handle(ShellEvent::Activate(0));

    let row = &shell.platform().rows[0];
    assert_eq!(row.kind, RowKind::AskAi);
    assert!(row.title.contains("not set up"), "{row:?}");
    assert!(row.subtitle.contains("API key"), "{row:?}");
    assert!(chat.calls().is_empty(), "nothing is sent without a key");
}

#[test]
fn asking_shows_the_answer_in_the_bar_and_enter_on_it_copies_the_answer() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hello! How can I help?"));
    let mut shell = shell_with_llm(chat.clone(), Some("sk-test"), FakeCredentials::default());

    shell.handle(ShellEvent::QueryEdited("hello".to_string()));
    shell.handle(ShellEvent::Activate(0));
    assert_eq!(shell.platform().rows[0].title, "Asking...");

    poll_until(&mut shell, |platform| platform.rows[0].title != "Asking...");

    let answer = shell.platform().rows[0].title.clone();
    assert_eq!(answer, "Hello! How can I help?");
    assert_eq!(shell.platform().rows[0].subtitle, "Copy answer");
    assert_eq!(
        shell.platform().rows[0].action,
        RowAction::Copy(answer.clone())
    );

    shell.handle(ShellEvent::Activate(0));

    assert_eq!(shell.platform().copied, [answer]);
    let calls = chat.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0.model, "fake-model");
    assert_eq!(calls[0].1, "sk-test");
    assert_eq!(calls[0].2, "hello");
}

#[test]
fn a_rejected_key_on_ask_shows_the_reason_in_the_bar() {
    let mut shell = shell_with_llm(
        FakeChat::new(FakeAnswer::Rejected),
        Some("sk-wrong"),
        FakeCredentials::default(),
    );

    shell.handle(ShellEvent::QueryEdited("hello".to_string()));
    shell.handle(ShellEvent::Activate(0));
    poll_until(&mut shell, |platform| platform.rows[0].title != "Asking...");

    assert!(
        shell.platform().rows[0]
            .title
            .contains("rejected the API key"),
        "{:?}",
        shell.platform().rows[0]
    );
}

#[test]
fn favorites_added_and_removed_in_settings_update_the_bar_and_the_file() {
    let folder = std::env::temp_dir().join(format!("toolkit-e2e-favorites-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let settings_path = folder.join("settings.conf");
    let favorites_path = folder.join("favorites.tsv");
    let mut shell = Shell::with_settings(
        FakePlatform::new(),
        Settings::default(),
        Some(settings_path),
    );

    shell.handle(ShellEvent::Settings);
    shell.handle(ShellEvent::FavoriteAdded {
        name: "YouTube".to_string(),
        target: "https://www.youtube.com".to_string(),
    });
    shell.handle(ShellEvent::FavoriteAdded {
        name: "youtube".to_string(),
        target: "https://other.example".to_string(),
    });
    shell.handle(ShellEvent::FavoriteAdded {
        name: "Other".to_string(),
        target: "https://www.youtube.com".to_string(),
    });

    assert_eq!(
        shell.platform().favorites.len(),
        1,
        "name and target stay unique"
    );
    assert_eq!(
        std::fs::read_to_string(&favorites_path).expect("favorites file"),
        "url\tYouTube\thttps://www.youtube.com\n",
        "adding persists immediately"
    );

    shell.handle(ShellEvent::Hotkey);
    assert_eq!(shell.platform().rows[0].kind, RowKind::Favorite);
    assert_eq!(shell.platform().rows[0].title, "YouTube");

    shell.handle(ShellEvent::FavoriteRemoved(0));
    assert!(shell.platform().favorites.is_empty());
    assert_eq!(
        std::fs::read_to_string(&favorites_path).expect("favorites file"),
        "",
        "removing persists immediately"
    );

    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::Hotkey);
    assert!(shell
        .platform()
        .rows
        .iter()
        .all(|row| row.kind != RowKind::Favorite));

    std::fs::remove_file(&favorites_path).ok();
    std::fs::remove_file(folder.join("settings.conf")).ok();
    std::fs::remove_dir(&folder).ok();
}

fn fs_remove(path: &std::path::Path) {
    std::fs::remove_file(path).ok();
}

fn program(name: &str, target: &str) -> Program {
    Program {
        name: name.to_string(),
        target: LaunchTarget::Path(PathBuf::from(target)),
        icon: None,
    }
}

fn current_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

#[test]
fn an_empty_bar_lists_favorites_and_a_download_on_the_first_paint_without_a_tick() {
    let folder = std::env::temp_dir().join(format!("toolkit-e2e-empty-bar-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("settings.conf");
    let favorites = folder.join("favorites.tsv");
    std::fs::write(&favorites, "url\tYouTube\thttps://www.youtube.com\n").unwrap();

    let mut platform = FakePlatform::new();
    platform.downloads = vec![DownloadCandidate {
        path: PathBuf::from("C:/Users/kevin/Downloads/report.pdf"),
        size: 1_024,
        modified_ms: current_millis() - 60_000,
    }];
    let mut shell = Shell::with_settings(platform, Settings::default(), Some(path.clone()));

    shell.handle(ShellEvent::Hotkey);

    let rows = &shell.platform().rows;
    assert_eq!(rows[0].kind, RowKind::Favorite);
    assert_eq!(rows[0].title, "YouTube");
    assert_eq!(rows[1].kind, RowKind::Download);
    assert_eq!(rows[1].title, "report.pdf");
    assert!(rows[1].icon.is_some());
    assert_eq!(rows.last().unwrap().kind, RowKind::AskAi);
    assert_eq!(shell.platform().selected, 0);

    std::fs::remove_file(&favorites).ok();
    std::fs::remove_file(&path).ok();
    std::fs::remove_dir(&folder).ok();
}

#[test]
fn typing_a_program_opens_it_with_enter_and_it_appears_in_recents() {
    let mut platform = FakePlatform::new();
    platform.programs = vec![
        program("Visual Studio Code", "C:/Program Files/Code/Code.exe"),
        program("Editor", "C:/Editor/editor.exe"),
    ];
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::QueryEdited("visual".to_string()));

    assert_eq!(shell.platform().rows[0].kind, RowKind::Program);
    assert_eq!(shell.platform().rows[0].title, "Visual Studio Code");

    shell.handle(ShellEvent::Activate(0));

    assert_eq!(
        shell.platform().opened,
        [LaunchTarget::Path(PathBuf::from(
            "C:/Program Files/Code/Code.exe"
        ))]
    );
    assert!(!shell.bar_visible());

    shell.handle(ShellEvent::Hotkey);

    assert_eq!(shell.platform().rows[0].kind, RowKind::Program);
    assert_eq!(shell.platform().rows[0].title, "Visual Studio Code");
    assert_eq!(shell.platform().rows[0].subtitle, "Program");
}

#[test]
fn a_newly_installed_program_is_refreshed_without_reloading_the_toolkit() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::QueryEdited("editor".to_string()));
    assert_eq!(shell.platform().rows[0].kind, RowKind::AskAi);

    shell.handle(ShellEvent::Hotkey);
    shell
        .platform_mut()
        .programs
        .push(program("Editor", "C:/Editor/editor.exe"));
    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::QueryEdited("editor".to_string()));

    assert_eq!(shell.platform().rows[0].kind, RowKind::Program);
    assert_eq!(shell.platform().rows[0].title, "Editor");
}

#[test]
fn a_foreground_switch_adds_the_app_to_recents_in_memory() {
    let mut platform = FakePlatform::new();
    platform.foreground = Some(PathBuf::from("C:/Apps/Code.exe"));
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::Tick);
    shell.handle(ShellEvent::Hotkey);

    let rows = &shell.platform().rows;
    assert_eq!(rows[0].kind, RowKind::Program);
    assert_eq!(rows[0].title, "Code");
    assert_eq!(rows[0].subtitle, "Program");
    let row_count = rows.len();

    shell.handle(ShellEvent::Tick);
    assert_eq!(
        shell.platform().rows.len(),
        row_count,
        "the same app is not duplicated in Recents"
    );
}

#[test]
fn a_partial_download_never_reaches_the_empty_bar() {
    let mut platform = FakePlatform::new();
    platform.downloads = vec![
        DownloadCandidate {
            path: PathBuf::from("C:/Downloads/movie.mp4.crdownload"),
            size: 10,
            modified_ms: current_millis() - 60_000,
        },
        DownloadCandidate {
            path: PathBuf::from("C:/Downloads/movie.mp4"),
            size: 10,
            modified_ms: current_millis() - 60_000,
        },
    ];
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::Hotkey);

    assert!(shell
        .platform()
        .rows
        .iter()
        .all(|row| row.kind != RowKind::Download || row.title == "movie.mp4"));
    assert_eq!(shell.platform().rows[0].kind, RowKind::Download);
}

#[test]
fn enter_on_a_favorite_url_opens_it_and_keeps_it_first_in_the_empty_bar() {
    let folder = std::env::temp_dir().join(format!("toolkit-e2e-favorite-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("settings.conf");
    std::fs::write(
        folder.join("favorites.tsv"),
        "url\tYouTube\thttps://www.youtube.com\n",
    )
    .unwrap();
    let mut shell = Shell::with_settings(FakePlatform::new(), Settings::default(), Some(path));

    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::Activate(0));

    assert_eq!(
        shell.platform().opened,
        [LaunchTarget::Url("https://www.youtube.com".to_string())]
    );

    shell.handle(ShellEvent::Hotkey);
    assert_eq!(shell.platform().rows[0].kind, RowKind::Favorite);
    assert_eq!(shell.platform().rows[0].title, "YouTube");

    std::fs::remove_file(folder.join("favorites.tsv")).ok();
    std::fs::remove_file(folder.join("settings.conf")).ok();
    std::fs::remove_dir(&folder).ok();
}
