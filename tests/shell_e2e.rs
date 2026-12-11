use std::path::PathBuf;

use toolkit::library::DownloadCandidate;
use toolkit::programs::Program;
use toolkit::routing::{LaunchTarget, Row, RowKind};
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
    settings_keywords: Option<Keywords>,
    programs: Vec<Program>,
    downloads: Vec<DownloadCandidate>,
    opened: Vec<LaunchTarget>,
    foreground: Option<PathBuf>,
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
            settings_keywords: None,
            programs: Vec::new(),
            downloads: Vec::new(),
            opened: Vec::new(),
            foreground: None,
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
fn an_empty_bar_lists_favorites_then_fresh_downloads_then_ask_ai() {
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
