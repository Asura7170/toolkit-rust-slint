use std::time::{Duration, Instant};

use toolkit::routing::{Row, RowAction, RowKind};
use toolkit::settings::{Keywords, Settings};
use toolkit::{top_center_position, Shell, ShellEvent, ShellPlatform, WorkArea};

/// Fake platform adapters: no Slint, no OS, only the contract the shell needs.
struct FakePlatform {
    bar_visible: bool,
    bar_size: (u32, u32),
    bar_positions: Vec<(i32, i32)>,
    settings_visible: bool,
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
    settings_keywords: Option<Keywords>,
}

impl FakePlatform {
    fn new() -> Self {
        Self {
            bar_visible: false,
            bar_size: (580, 132),
            bar_positions: Vec::new(),
            settings_visible: false,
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
            settings_keywords: None,
        }
    }

    fn with_hotkey_error(error: &str) -> Self {
        Self {
            hotkey_error: Some(error.to_string()),
            ..Self::new()
        }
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

    fn show_settings(&mut self, keywords: &Keywords) {
        self.settings_keywords = Some(keywords.clone());
        self.settings_visible = true;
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

    fn quit(&mut self) {
        self.quit_requested = true;
        self.bar_visible = false;
        self.settings_visible = false;
    }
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
            .settings_keywords
            .as_ref()
            .unwrap()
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
    let path = std::env::temp_dir().join(format!(
        "toolkit-shell-settings-{}.conf",
        std::process::id()
    ));
    let mut shell =
        Shell::with_settings(FakePlatform::new(), Settings::default(), Some(path.clone()));

    shell.handle(ShellEvent::KeywordsChanged(Keywords {
        timer: "countdown".to_string(),
        ..Keywords::default()
    }));

    assert_eq!(Settings::load(&path).keywords.timer, "countdown");
    std::fs::remove_file(&path).ok();
}
