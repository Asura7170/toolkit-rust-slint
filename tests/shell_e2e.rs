use std::cell::Cell;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use toolkit::capture::Capture;
use toolkit::hotkeys::{Chord, Hotkeys};
use toolkit::library::{DownloadCandidate, Favorite};
use toolkit::llm::{ChatClient, CredentialStore, LlmConfig, LlmError};
use toolkit::ocr::{Models, OcrEngine, OcrError, OcrModel};
use toolkit::programs::Program;
use toolkit::routing::{LaunchTarget, Row, RowAction, RowKind};
use toolkit::selection::{
    ClipboardPayload, CurrentSelection, Point, ScreenRect, SelectionProbe, Surface, Target, UiaRead,
};
use toolkit::settings::{Keywords, Settings};
use toolkit::speech::{ProviderKind, Speaker, SpeechBackend, SpeechEngine, SpeechSettings, Voice};
use toolkit::{
    top_center_position, LlmServices, Shell, ShellEvent, ShellPlatform, SpeechServices, WorkArea,
};

/// Fake platform adapters: no Slint, no OS, only the contract the shell needs.
struct FakePlatform {
    bar_visible: bool,
    bar_size: (u32, u32),
    bar_positions: Vec<(i32, i32)>,
    settings_visible: bool,
    settings_shown: Option<Settings>,
    llm_status: Vec<String>,
    speech_voices: Vec<String>,
    speech_selected: Option<String>,
    speech_status: String,
    favorite_error: String,
    work_area: WorkArea,
    hotkey_error: Option<String>,
    hotkey_registered: bool,
    sequences: Option<toolkit::settings::Sequences>,
    sequence_error: Option<String>,
    sequence_fired: bool,
    quit_requested: bool,
    rows: Vec<Row>,
    selected: usize,
    copied: Vec<String>,
    inserted: Vec<String>,
    insertion_works: bool,
    alerts: Vec<String>,
    hotkeys: Option<Hotkeys>,
    selection_mode: bool,
    popup_visible: bool,
    popup_actions: Vec<String>,
    popup_enabled: Vec<bool>,
    popup_point: Option<Point>,
    popup_hide_calls: usize,
    popup_activate_calls: Vec<bool>,
    capture_started: bool,
    capture_available: bool,
    copied_images: Vec<Capture>,
    image_copy_works: bool,
    ocr_shown: Vec<(Models, String)>,
    action_editor_visible: bool,
    action_editor_step: Option<toolkit::actions::EditorStep>,
    action_editor_icon: Option<toolkit::actions::ActionIcon>,
    action_editor_errors: Vec<String>,
    actions_shown: Vec<toolkit::actions::Action>,
    picked_svg: Option<PathBuf>,
    loupe_visible: bool,
    loupe_positions: Vec<Point>,
    loupe_readout: bool,
    loupe_suppressed: bool,
    picker: bool,
    click: Option<Point>,
    pixel: (u8, u8, u8),
    dragging: bool,
    result_visible: bool,
    result_text: Option<String>,
    result_can_replace: bool,
    result_anchor: Option<Point>,
    result_status: String,
    release: Option<Point>,
    double_click: Option<Point>,
    escape: bool,
    escape_tap: Cell<bool>,
    cursor: Point,
    uia: UiaRead,
    classic: Option<String>,
    surface: Surface,
    clipboard: ClipboardPayload,
    still_there: bool,
    target: Option<Target>,
    inserted_into: Vec<(Target, String)>,
    insert_works: bool,
    programs: Vec<Program>,
    downloads: Vec<DownloadCandidate>,
    opened: Vec<LaunchTarget>,
    foreground: Option<PathBuf>,
    fullscreen: bool,
    favorites: Vec<Favorite>,
    clipboard_changes: std::collections::VecDeque<toolkit::lists::ClipboardObservation>,
    clipboard_seq: u32,
    loopback_clipboard: bool,
    monitoring: bool,
    autostart_calls: Vec<bool>,
    autostart_error: Option<String>,
    autostart: Option<bool>,
    current: Option<CurrentSelection>,
    current_calls: Cell<usize>,
    auto_watch: Vec<bool>,
    press: Option<Point>,
    popup_bounds: Option<ScreenRect>,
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
            favorite_error: String::new(),
            speech_voices: Vec::new(),
            speech_selected: None,
            speech_status: String::new(),
            work_area: WorkArea {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            },
            hotkey_error: None,
            hotkey_registered: false,
            sequences: None,
            sequence_error: None,
            sequence_fired: false,
            quit_requested: false,
            rows: Vec::new(),
            selected: 0,
            copied: Vec::new(),
            inserted: Vec::new(),
            insertion_works: true,
            alerts: Vec::new(),
            hotkeys: None,
            selection_mode: false,
            popup_visible: false,
            popup_actions: Vec::new(),
            popup_enabled: Vec::new(),
            popup_point: None,
            popup_hide_calls: 0,
            popup_activate_calls: Vec::new(),
            capture_started: false,
            capture_available: true,
            copied_images: Vec::new(),
            image_copy_works: true,
            ocr_shown: Vec::new(),
            action_editor_visible: false,
            action_editor_step: None,
            action_editor_icon: None,
            action_editor_errors: Vec::new(),
            actions_shown: Vec::new(),
            picked_svg: None,
            loupe_visible: false,
            loupe_positions: Vec::new(),
            loupe_readout: false,
            loupe_suppressed: false,
            picker: false,
            click: None,
            pixel: (0, 0, 0),
            dragging: false,
            result_visible: false,
            result_text: None,
            result_can_replace: false,
            result_anchor: None,
            result_status: String::new(),
            release: None,
            double_click: None,
            escape: false,
            escape_tap: Cell::new(false),
            cursor: Point { x: 0, y: 0 },
            uia: UiaRead::NoSelection,
            classic: None,
            surface: Surface::Other,
            clipboard: ClipboardPayload::Text("prior clipboard".to_string()),
            still_there: false,
            target: None,
            inserted_into: Vec::new(),
            insert_works: true,
            programs: Vec::new(),
            downloads: Vec::new(),
            opened: Vec::new(),
            foreground: None,
            fullscreen: false,
            favorites: Vec::new(),
            clipboard_changes: std::collections::VecDeque::new(),
            clipboard_seq: 0,
            loopback_clipboard: false,
            monitoring: true,
            autostart_calls: Vec::new(),
            autostart_error: None,
            autostart: None,
            current: None,
            current_calls: Cell::new(0),
            auto_watch: Vec::new(),
            press: None,
            popup_bounds: None,
        }
    }

    fn with_hotkey_error(error: &str) -> Self {
        Self {
            hotkey_error: Some(error.to_string()),
            ..Self::new()
        }
    }

    fn last_ocr_status(&self) -> &str {
        self.ocr_shown
            .last()
            .map(|(_, status)| status.as_str())
            .unwrap_or("")
    }

    /// Records one Escape tap, as a press shorter than a poll would:
    /// read-once, separate from the held-key level.
    fn tap_escape(&self) {
        self.escape_tap.set(true);
    }

    /// Queues an external Clipboard change as the listener would deliver it.
    fn push_clipboard_change(&mut self, payload: ClipboardPayload, sensitive: bool) {
        self.clipboard_seq += 1;
        self.clipboard_changes
            .push_back(toolkit::lists::ClipboardObservation {
                sequence: self.clipboard_seq,
                sensitive,
                payload,
            });
    }

    fn last_llm_status(&self) -> &str {
        self.llm_status.last().map(String::as_str).unwrap_or("")
    }
}

impl ShellPlatform for FakePlatform {
    fn register_hotkeys(&mut self, hotkeys: &Hotkeys) -> Result<(), String> {
        if let Some(error) = &self.hotkey_error {
            return Err(error.clone());
        }
        self.hotkey_registered = true;
        self.hotkeys = Some(hotkeys.clone());
        Ok(())
    }

    fn shell_event_for_hotkey(&self, _id: u32) -> Option<ShellEvent> {
        None
    }

    fn set_sequences(&mut self, sequences: &toolkit::settings::Sequences) -> Result<(), String> {
        if let Some(error) = &self.sequence_error {
            return Err(error.clone());
        }
        self.sequences = Some(sequences.clone());
        Ok(())
    }

    fn take_sequence_fired(&mut self) -> bool {
        std::mem::take(&mut self.sequence_fired)
    }

    fn set_auto_popup_watch(&mut self, active: bool) {
        self.auto_watch.push(active);
    }

    fn set_selection_mode(&mut self, active: bool) {
        self.selection_mode = active;
        if !active {
            self.release = None;
        }
    }

    fn show_popup(
        &mut self,
        entries: &[toolkit::PopupItem],
        _new_action: bool,
        at: Point,
        activate: bool,
    ) {
        self.popup_visible = true;
        self.popup_activate_calls.push(activate);
        self.popup_actions = entries.iter().map(|entry| entry.name.clone()).collect();
        self.popup_enabled = entries.iter().map(|entry| entry.enabled).collect();
        self.popup_point = Some(at);
    }

    fn show_actions(&mut self, actions: &[toolkit::actions::Action]) {
        self.actions_shown = actions.to_vec();
    }

    fn show_action_editor(
        &mut self,
        step: toolkit::actions::EditorStep,
        icon: Option<&toolkit::actions::ActionIcon>,
    ) {
        self.action_editor_visible = true;
        self.action_editor_step = Some(step);
        self.action_editor_icon = icon.cloned();
    }

    fn show_action_editor_error(&mut self, text: &str) {
        self.action_editor_errors.push(text.to_string());
    }

    fn hide_action_editor(&mut self) {
        self.action_editor_visible = false;
    }

    fn action_editor_visible(&self) -> bool {
        self.action_editor_visible
    }

    fn pick_svg_file(&mut self) -> Option<PathBuf> {
        self.picked_svg.take()
    }

    fn hide_popup(&mut self) {
        self.popup_visible = false;
        self.popup_hide_calls += 1;
    }

    fn popup_visible(&self) -> bool {
        self.popup_visible
    }

    fn popup_bounds(&self) -> Option<ScreenRect> {
        self.popup_bounds
    }

    fn show_loupe(&mut self, at: Point, readout: bool) -> bool {
        if self.loupe_suppressed {
            return false;
        }
        self.loupe_visible = true;
        self.loupe_positions.push(at);
        self.loupe_readout = readout;
        true
    }

    fn hide_loupe(&mut self) {
        self.loupe_visible = false;
    }

    fn set_picker(&mut self, active: bool) {
        self.picker = active;
        if !active {
            self.click = None;
        }
    }

    fn take_pick_click(&mut self) -> Option<Point> {
        self.click.take()
    }

    fn pick_pixel(&self, _point: Point) -> Option<(u8, u8, u8)> {
        Some(self.pixel)
    }

    fn show_result(&mut self, text: &str, can_replace: bool) {
        self.result_visible = true;
        self.result_text = Some(text.to_string());
        self.result_can_replace = can_replace;
        self.result_anchor = None;
    }

    fn show_result_at(&mut self, text: &str, can_replace: bool, at: Point) {
        self.show_result(text, can_replace);
        self.result_anchor = Some(at);
    }

    fn set_result_status(&mut self, text: &str) {
        self.result_status = text.to_string();
    }

    fn hide_result(&mut self) {
        self.result_visible = false;
    }

    fn result_visible(&self) -> bool {
        self.result_visible
    }

    fn begin_capture(&mut self) -> bool {
        self.capture_started = true;
        self.capture_available
    }

    fn copy_image(&mut self, capture: &Capture) -> bool {
        if !self.image_copy_works {
            return false;
        }
        self.copied_images.push(capture.clone());
        if self.loopback_clipboard {
            self.push_clipboard_change(
                ClipboardPayload::Image {
                    width: capture.width as usize,
                    height: capture.height as usize,
                    bytes: capture.rgba.clone(),
                },
                false,
            );
        }
        true
    }

    fn clipboard_change(&mut self) -> Option<toolkit::lists::ClipboardObservation> {
        self.clipboard_changes.pop_front()
    }

    fn clipboard_sequence(&self) -> u32 {
        self.clipboard_seq
    }

    fn clipboard_monitoring(&self) -> bool {
        self.monitoring
    }

    fn set_autostart(&mut self, enabled: bool) -> Result<(), String> {
        self.autostart_calls.push(enabled);
        if let Some(error) = &self.autostart_error {
            return Err(error.clone());
        }
        self.autostart = Some(enabled);
        Ok(())
    }

    fn autostart_state(&self) -> Option<bool> {
        self.autostart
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

    fn show_favorite_error(&mut self, text: &str) {
        self.favorite_error = text.to_string();
    }

    fn show_favorites(&mut self, favorites: &[Favorite]) {
        self.favorites = favorites.to_vec();
    }

    fn show_llm_status(&mut self, text: &str) {
        self.llm_status.push(text.to_string());
    }

    fn show_speech_voices(&mut self, voices: &[String], selected: Option<&str>, status: &str) {
        self.speech_voices = voices.to_vec();
        self.speech_selected = selected.map(str::to_string);
        self.speech_status = status.to_string();
    }

    fn show_speech_status(&mut self, text: &str) {
        self.speech_status = text.to_string();
    }

    fn show_ocr_models(&mut self, models: &Models, status: &str) {
        self.ocr_shown.push((models.clone(), status.to_string()));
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
        if self.loopback_clipboard {
            self.push_clipboard_change(ClipboardPayload::Text(text.to_string()), false);
        }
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

    fn foreground_fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn clear_query(&mut self) {}

    fn quit(&mut self) {
        self.quit_requested = true;
        self.bar_visible = false;
        self.settings_visible = false;
    }
}

impl SelectionProbe for FakePlatform {
    fn uia_selection(&self, _point: Point) -> UiaRead {
        self.uia.clone()
    }

    fn current_selection(&self) -> Option<CurrentSelection> {
        self.current_calls.set(self.current_calls.get() + 1);
        self.current.clone()
    }

    fn classic_selection(&self, _point: Point) -> Option<String> {
        self.classic.clone()
    }

    fn surface(&self, _point: Point) -> Surface {
        self.surface
    }

    fn clipboard_payload(&self) -> ClipboardPayload {
        self.clipboard.clone()
    }

    fn selection_target(&self, _point: Point) -> Option<Target> {
        self.target
    }

    fn selection_still_there(&self, target: Target, _point: Point, _text: &str) -> bool {
        self.still_there && Some(target) == self.target
    }

    fn insert_into(&mut self, target: Target, text: &str) -> bool {
        if !self.insert_works {
            return false;
        }
        self.inserted_into.push((target, text.to_string()));
        true
    }

    fn take_selection_release(&mut self) -> Option<Point> {
        self.release.take()
    }

    fn take_double_click(&mut self) -> Option<Point> {
        self.double_click.take()
    }

    fn take_mouse_press(&mut self) -> Option<Point> {
        self.press.take()
    }

    fn escape_pressed(&self) -> bool {
        // Like GetAsyncKeyState: the tap bit is read-once, while the
        // held-key level keeps reporting until the key is released.
        self.escape || self.escape_tap.take()
    }

    fn cursor(&self) -> Point {
        self.cursor
    }

    fn dragging(&self) -> bool {
        self.dragging
    }
}

#[derive(Clone, Copy)]
enum FakeAnswer {
    Reply(&'static str),
    Rejected,
    Unreachable,
    Panics,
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
            FakeAnswer::Panics => panic!("the endpoint thread died"),
        }
    }
}

/// A chat client whose replies wait for the gate to open, so a test
/// can hold an LLM answer in flight across another chord.
struct SlowChat {
    gate: Arc<(Mutex<bool>, Condvar)>,
    calls: Mutex<Vec<String>>,
    returned: Mutex<usize>,
}

impl SlowChat {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            gate: Arc::new((Mutex::new(false), Condvar::new())),
            calls: Mutex::new(Vec::new()),
            returned: Mutex::new(0),
        })
    }

    fn open(&self) {
        let (lock, ready) = &*self.gate;
        *lock.lock().expect("slow chat gate") = true;
        ready.notify_all();
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("slow chat calls").clone()
    }

    fn returned(&self) -> usize {
        *self.returned.lock().expect("slow chat returned")
    }
}

impl ChatClient for SlowChat {
    fn chat(&self, _config: &LlmConfig, _api_key: &str, prompt: &str) -> Result<String, LlmError> {
        self.calls
            .lock()
            .expect("slow chat calls")
            .push(prompt.to_string());
        let (lock, ready) = &*self.gate;
        let mut open = lock.lock().expect("slow chat gate");
        while !*open {
            open = ready.wait(open).expect("slow chat gate");
        }
        *self.returned.lock().expect("slow chat returned") += 1;
        Ok("Hola".to_string())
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

struct FakeOcr {
    text: Result<String, OcrError>,
    download: Result<(), String>,
    calls: Mutex<Vec<(OcrModel, Capture)>>,
    downloads: Mutex<Vec<OcrModel>>,
}

impl FakeOcr {
    fn new(text: &str) -> Arc<Self> {
        Arc::new(Self {
            text: Ok(text.to_string()),
            download: Ok(()),
            calls: Mutex::new(Vec::new()),
            downloads: Mutex::new(Vec::new()),
        })
    }

    fn failing(error: OcrError) -> Arc<Self> {
        Arc::new(Self {
            text: Err(error),
            download: Ok(()),
            calls: Mutex::new(Vec::new()),
            downloads: Mutex::new(Vec::new()),
        })
    }

    fn with_download_failure(message: &str) -> Arc<Self> {
        Arc::new(Self {
            text: Ok("unused".to_string()),
            download: Err(message.to_string()),
            calls: Mutex::new(Vec::new()),
            downloads: Mutex::new(Vec::new()),
        })
    }

    fn calls(&self) -> Vec<(OcrModel, Capture)> {
        self.calls.lock().expect("fake ocr").clone()
    }

    fn downloads(&self) -> Vec<OcrModel> {
        self.downloads.lock().expect("fake downloads").clone()
    }
}

impl OcrEngine for FakeOcr {
    fn recognize(&self, capture: &Capture, model: OcrModel) -> Result<String, OcrError> {
        self.calls
            .lock()
            .expect("fake ocr")
            .push((model, capture.clone()));
        self.text.clone()
    }

    fn download(&self, model: OcrModel) -> Result<(), String> {
        self.downloads.lock().expect("fake downloads").push(model);
        self.download.clone()
    }
}

fn sample_capture() -> Capture {
    Capture {
        width: 2,
        height: 2,
        rgba: vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ],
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
    shell_with_llm_on(FakePlatform::new(), chat, api_key, credentials)
}

fn shell_with_llm_on(
    platform: FakePlatform,
    chat: Arc<FakeChat>,
    api_key: Option<&str>,
    credentials: FakeCredentials,
) -> Shell<FakePlatform> {
    Shell::with_llm(
        platform,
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

#[test]
fn an_endpoint_failure_opens_the_result_without_replace() {
    let chat = FakeChat::new(FakeAnswer::Unreachable);
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Original.".to_string());
    platform.cursor = Point { x: 180, y: 110 };
    platform.target = Some(Target(4));
    platform.still_there = true;
    let mut shell = shell_with_llm_on(platform, chat, Some("sk-test"), FakeCredentials::default());

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));
    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 180, y: 110 }),
        "the waiting window opens anchored at the Popup"
    );
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Waiting for the endpoint...")
    });

    let text = shell.platform().result_text.clone().expect("error");
    assert!(text.contains("did not answer"), "{text}");
    assert!(
        !shell.platform().result_can_replace,
        "an error message is never offered as a replacement"
    );
    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 180, y: 110 }),
        "the explained failure replaces the waiting window in place"
    );
}

#[test]
fn the_action_result_opens_anchored_where_the_automatic_popup_was() {
    let chat = FakeChat::new(FakeAnswer::Reply("Short summary."));
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection(
        "A long selected paragraph.",
        Point { x: 320, y: 260 },
    ));
    platform.release = Some(Point { x: 300, y: 240 });
    platform.target = Some(Target(3));
    platform.still_there = true;
    let mut shell = shell_with_llm_on(platform, chat, Some("sk-test"), FakeCredentials::default());

    shell.poll();
    assert!(shell.platform().popup_visible);
    assert_eq!(shell.platform().popup_point, Some(Point { x: 320, y: 260 }));

    shell.handle(ShellEvent::PopupAction(1));
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Waiting for the endpoint...")
    );
    assert_eq!(
        shell.platform().result_anchor,
        shell.platform().popup_point,
        "the waiting window opens where the Popup was"
    );

    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Short summary.")
    });

    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 320, y: 260 }),
        "the answer does not jump across the screen"
    );
    assert!(
        shell.platform().result_can_replace,
        "Replace stays offered at the anchored result"
    );

    shell.handle(ShellEvent::ResultCopy);
    assert_eq!(
        shell.platform().copied.last().map(String::as_str),
        Some("Short summary.")
    );
}

#[test]
fn the_direct_shortcut_result_opens_anchored_at_the_selection_end() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut shell = direct_chord_shell("Fresh copy", "Fresh copy", chat);
    shell.platform_mut().current = Some(auto_selection("Fresh copy", Point { x: 320, y: 260 }));

    shell.poll();

    assert!(
        !shell.platform().popup_visible,
        "no Popup on the Direct shortcut"
    );
    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 320, y: 260 }),
        "the waiting window opens at the end of the selection, not the cursor"
    );
    shell.platform_mut().current = None;
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Hola")
    });

    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 320, y: 260 }),
        "the answer stays at the selection end"
    );
}

#[test]
fn the_direct_shortcut_result_opens_anchored_at_the_cursor_without_a_selection_end() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut shell = direct_chord_shell("Fresh copy", "Fresh copy", chat);

    shell.poll();

    assert!(
        !shell.platform().popup_visible,
        "no Popup on the Direct shortcut"
    );
    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 70, y: 80 }),
        "the waiting window opens at the cursor when no rectangle is exposed"
    );
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Hola")
    });

    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 70, y: 80 }),
        "the answer stays at the cursor"
    );
}

#[test]
fn an_unconfigured_llm_explains_itself_in_the_anchored_result_window() {
    let chat = FakeChat::new(FakeAnswer::Reply("never sent"));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("A long selected paragraph.".to_string());
    platform.cursor = Point { x: 150, y: 90 };
    let mut shell = shell_with_llm_on(platform, chat.clone(), None, FakeCredentials::default());

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));

    let text = shell
        .platform()
        .result_text
        .clone()
        .expect("explained notice");
    assert!(text.contains("API key"), "{text}");
    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 150, y: 90 }),
        "the notice opens where the Popup was"
    );
    assert!(
        !shell.platform().result_can_replace,
        "a setup notice is never offered as a replacement"
    );
    assert!(chat.calls().is_empty(), "no endpoint call without setup");
}

#[test]
fn a_request_that_never_answers_replaces_the_waiting_window_instead_of_hanging() {
    let chat = FakeChat::new(FakeAnswer::Panics);
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Original.".to_string());
    platform.cursor = Point { x: 210, y: 120 };
    platform.target = Some(Target(4));
    platform.still_there = true;
    let mut shell = shell_with_llm_on(platform, chat, Some("sk-test"), FakeCredentials::default());

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Waiting for the endpoint...")
    );
    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 210, y: 120 })
    );

    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Waiting for the endpoint...")
    });

    let text = shell.platform().result_text.clone().expect("error");
    assert!(text.contains("did not answer"), "{text}");
    assert!(
        !shell.platform().result_can_replace,
        "a lost request is never offered as a replacement"
    );
    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 210, y: 120 }),
        "the explained failure replaces the waiting window in place"
    );
}

#[test]
fn unavailable_voice_explains_itself_in_the_anchored_result_window() {
    let speaker = Arc::new(FakeSpeaker {
        spoken: Arc::new(Mutex::new(Vec::new())),
        failure: Some("Speech is unavailable: no voices are installed.".to_string()),
        voices: Vec::new(),
    });
    let recorded = Arc::clone(&speaker.spoken);
    let mut platform = selected_text_platform();
    platform.cursor = Point { x: 90, y: 60 };
    let mut shell = shell_with_speaker_on(platform, speaker);

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(0));

    assert!(
        !shell.platform().result_visible,
        "Listen itself opens no window"
    );
    poll_until(&mut shell, |platform| platform.result_visible);

    assert_eq!(recorded.lock().expect("spoken").as_slice(), ["Read me."]);
    let text = shell
        .platform()
        .result_text
        .clone()
        .expect("explained notice");
    assert!(text.contains("Speech is unavailable"), "{text}");
    assert_eq!(
        shell.platform().result_anchor,
        Some(Point { x: 90, y: 60 }),
        "the notice opens where the Popup was"
    );
}

#[test]
fn a_stale_voice_failure_does_not_overwrite_a_newer_direct_result() {
    let speaker = GatedSpeaker::failing("Speech is unavailable: no voices are installed.");
    let spoken = Arc::clone(&speaker.spoken);
    let returned = Arc::clone(&speaker.returned);
    let gate = Arc::clone(&speaker);
    let mut shell = shell_with_speaker_on(selected_text_platform(), speaker);

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(0));
    let started = Instant::now();
    while spoken.lock().expect("spoken").is_empty() {
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "Listen never started"
        );
        shell.poll();
        std::thread::sleep(Duration::from_millis(5));
    }

    // A Direct shortcut completes a newer result while the voice
    // failure is still in flight.
    shell
        .platform_mut()
        .push_clipboard_change(ClipboardPayload::Text("Read me.".to_string()), false);
    shell.platform_mut().sequence_fired = true;
    shell.poll();
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Selected text.")
    });

    // The stale failure lands: the newer result stays.
    gate.open();
    let started = Instant::now();
    while *returned.lock().expect("returned") < 1 {
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "the voice failure never returned"
        );
        shell.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..20 {
        shell.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Selected text."),
        "the stale voice error does not overwrite the Direct result"
    );
}

fn direct_chord_shell(live: &str, copied: &str, chat: Arc<FakeChat>) -> Shell<FakePlatform> {
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text(live.to_string());
    platform.cursor = Point { x: 70, y: 80 };
    platform.target = Some(Target(11));
    platform.still_there = true;
    platform.push_clipboard_change(ClipboardPayload::Text(copied.to_string()), false);
    platform.sequence_fired = true;
    shell_with_llm_on(platform, chat, Some("sk-test"), FakeCredentials::default())
}

#[test]
fn two_identical_copies_run_the_configured_action_without_a_popup() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut shell = direct_chord_shell("Fresh copy", "Fresh copy", chat.clone());

    shell.poll();

    assert!(
        !shell.platform().popup_visible,
        "no Popup on the Direct shortcut"
    );
    assert!(!shell.platform().sequence_fired, "the firing is consumed");
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Hola")
    });

    let calls = chat.calls();
    assert_eq!(calls.len(), 1);
    assert!(
        calls[0].2.contains("Translate the following text"),
        "{}",
        calls[0].2
    );
    assert!(calls[0].2.contains("Fresh copy"), "{}", calls[0].2);
    assert!(
        shell.platform().result_can_replace,
        "the copied text keeps its target, so Replace stays available"
    );
    assert!(!shell.platform().popup_visible);
}

#[test]
fn two_different_copies_trigger_nothing() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut shell = direct_chord_shell("second fragment", "first fragment", chat.clone());

    shell.poll();

    assert!(!shell.platform().popup_visible);
    assert_eq!(shell.platform().result_text, None);
    assert!(chat.calls().is_empty(), "no Action runs");
}

#[test]
fn a_swallowed_second_copy_never_reaches_the_clipboard_to_compare() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("second fragment".to_string());
    platform.cursor = Point { x: 70, y: 80 };
    platform.target = Some(Target(11));
    platform.still_there = true;
    // Faithful to the hook: the first Ctrl+C copies A and reaches the
    // Clipboard; the second Ctrl+C is swallowed by the hook, so B is
    // never an observable drained copy to compare the live read against.
    platform.push_clipboard_change(ClipboardPayload::Text("first fragment".to_string()), false);
    platform.sequence_fired = true;
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    shell.poll();

    assert!(!shell.platform().popup_visible);
    assert_eq!(shell.platform().result_text, None, "A then B never fires");
    assert!(chat.calls().is_empty(), "no Action runs");
}

#[test]
fn a_first_copy_drained_in_an_earlier_poll_is_the_one_compared() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut platform = FakePlatform::new();
    platform.cursor = Point { x: 70, y: 80 };
    platform.target = Some(Target(11));
    platform.still_there = true;
    platform.push_clipboard_change(ClipboardPayload::Text("first fragment".to_string()), false);
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );
    shell.poll();

    // The live selection is now B; the second Ctrl+C is swallowed by
    // the hook and never reaches the Clipboard, so only the first copy
    // drained earlier is comparable.
    shell.platform_mut().uia = UiaRead::Text("second fragment".to_string());
    shell.platform_mut().sequence_fired = true;
    shell.poll();

    assert_eq!(shell.platform().result_text, None, "A then B never fires");
    assert!(chat.calls().is_empty(), "no Action runs");
}

#[test]
fn two_identical_copies_drained_in_one_poll_run_the_action() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Fresh copy".to_string());
    platform.cursor = Point { x: 70, y: 80 };
    platform.target = Some(Target(11));
    platform.still_there = true;
    platform.push_clipboard_change(ClipboardPayload::Text("Fresh copy".to_string()), false);
    platform.push_clipboard_change(ClipboardPayload::Text("Fresh copy".to_string()), false);
    platform.sequence_fired = true;
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    shell.poll();
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Hola")
    });

    let calls = chat.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].2.contains("Fresh copy"), "{}", calls[0].2);
}

#[test]
fn two_equal_copies_before_one_poll_run_the_fresh_copy_over_a_stale_one() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut platform = FakePlatform::new();
    platform.cursor = Point { x: 70, y: 80 };
    platform.target = Some(Target(11));
    platform.still_there = true;
    // A stale copy drains in an earlier poll and becomes the last seen.
    platform.push_clipboard_change(ClipboardPayload::Text("stale words".to_string()), false);
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );
    shell.poll();

    // B+B complete before one poll: the first B reaches the Clipboard
    // and drains now, the second is swallowed by the hook. The fresh
    // drained B, not the stale snapshot, is the compared copy.
    shell.platform_mut().uia = UiaRead::Text("fresh words".to_string());
    shell
        .platform_mut()
        .push_clipboard_change(ClipboardPayload::Text("fresh words".to_string()), false);
    shell.platform_mut().sequence_fired = true;
    shell.poll();
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Hola")
    });

    let calls = chat.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].2.contains("fresh words"), "{}", calls[0].2);
    assert!(!calls[0].2.contains("stale words"), "{}", calls[0].2);
}

#[test]
fn the_direct_shortcut_does_not_run_when_no_live_selection_reads() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut platform = FakePlatform::new();
    // No live selection reads back: neither the focused query nor UIA
    // nor classic exposes one, even though the app copied twice. Timing
    // alone never verifies the empty second Ctrl+C was the chord.
    platform.cursor = Point { x: 70, y: 80 };
    platform.target = Some(Target(11));
    platform.still_there = true;
    platform.push_clipboard_change(ClipboardPayload::Text("copied words".to_string()), false);
    platform.sequence_fired = true;
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    shell.poll();

    assert!(
        !shell.platform().popup_visible,
        "no Popup on the Direct shortcut"
    );
    assert_eq!(shell.platform().result_text, None);
    assert!(
        chat.calls().is_empty(),
        "no identity-verifying read means no Action run"
    );
}

#[test]
fn a_focused_selection_equal_to_the_copy_runs_it_even_when_the_point_read_differs() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut platform = FakePlatform::new();
    // The focused selection is the copy the chord copied; the point
    // read under the cursor exposes a different text and must not win.
    platform.current = Some(auto_selection("focused words", Point { x: 320, y: 260 }));
    platform.uia = UiaRead::Text("point words".to_string());
    platform.cursor = Point { x: 70, y: 80 };
    platform.target = Some(Target(11));
    platform.still_there = true;
    platform.push_clipboard_change(ClipboardPayload::Text("focused words".to_string()), false);
    platform.sequence_fired = true;
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    shell.poll();
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Hola")
    });

    let calls = chat.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].2.contains("focused words"), "{}", calls[0].2);
    assert!(!calls[0].2.contains("point words"), "{}", calls[0].2);
}

#[test]
fn the_copied_payload_fallback_never_runs_over_a_password_or_own_window_selection() {
    for current in [
        CurrentSelection {
            text: "copied words".to_string(),
            end: Some(Point { x: 320, y: 260 }),
            password: true,
            own_window: false,
        },
        CurrentSelection {
            text: "copied words".to_string(),
            end: Some(Point { x: 320, y: 260 }),
            password: false,
            own_window: true,
        },
    ] {
        let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
        let mut platform = FakePlatform::new();
        platform.current = Some(current);
        platform.cursor = Point { x: 70, y: 80 };
        platform.push_clipboard_change(ClipboardPayload::Text("copied words".to_string()), false);
        platform.sequence_fired = true;
        let mut shell = shell_with_llm_on(
            platform,
            chat.clone(),
            Some("sk-test"),
            FakeCredentials::default(),
        );

        shell.poll();

        assert_eq!(shell.platform().result_text, None);
        assert!(chat.calls().is_empty(), "no Action runs");
    }
}

#[test]
fn the_copied_payload_fallback_never_runs_when_the_focused_selection_differs() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("other words", Point { x: 320, y: 260 }));
    platform.cursor = Point { x: 70, y: 80 };
    platform.push_clipboard_change(ClipboardPayload::Text("copied words".to_string()), false);
    platform.sequence_fired = true;
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    shell.poll();

    assert_eq!(shell.platform().result_text, None);
    assert!(chat.calls().is_empty(), "no Action runs");
}

#[test]
fn the_copied_payload_fallback_never_runs_on_a_sensitive_copy() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut platform = FakePlatform::new();
    platform.cursor = Point { x: 70, y: 80 };
    platform.push_clipboard_change(ClipboardPayload::Text("copied words".to_string()), true);
    platform.sequence_fired = true;
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    shell.poll();

    assert_eq!(shell.platform().result_text, None);
    assert!(chat.calls().is_empty(), "the drain filter still drops it");
}

#[test]
fn the_master_toggle_gates_the_direct_shortcut() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut shell = direct_chord_shell("Fresh copy", "Fresh copy", chat.clone());
    shell.handle(ShellEvent::AutoPopupChanged(false));

    shell.poll();

    assert!(!shell.platform().popup_visible);
    assert_eq!(shell.platform().result_text, None);
    assert!(
        chat.calls().is_empty(),
        "no Action runs while the toggle is off"
    );
}

#[test]
fn the_direct_shortcut_stays_silent_while_fullscreen_is_in_front() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut shell = direct_chord_shell("Fresh copy", "Fresh copy", chat.clone());
    shell.platform_mut().fullscreen = true;

    shell.poll();

    assert!(!shell.platform().popup_visible);
    assert_eq!(shell.platform().result_text, None);
    assert!(chat.calls().is_empty(), "no Action runs over fullscreen");
}

#[test]
fn the_direct_shortcut_runs_the_configured_action() {
    let chat = FakeChat::new(FakeAnswer::Reply("Short version"));
    let mut shell = direct_chord_shell("Fresh copy", "Fresh copy", chat.clone());
    shell.handle(ShellEvent::SequencesChanged {
        enabled: true,
        window_ms: 300,
        action: "Summarize".to_string(),
    });
    assert_eq!(shell.settings().sequences.direct_action, "Summarize");

    shell.poll();
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Short version")
    });

    let calls = chat.calls();
    assert_eq!(calls.len(), 1);
    assert!(
        calls[0].2.contains("Summarize the following text"),
        "{}",
        calls[0].2
    );
    assert!(!shell.platform().popup_visible);
}

#[test]
fn an_unknown_direct_action_notices_instead_of_running_another_action() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut shell = direct_chord_shell("Fresh copy", "Fresh copy", chat.clone());
    shell.handle(ShellEvent::SequencesChanged {
        enabled: true,
        window_ms: 300,
        action: "Renamed away".to_string(),
    });

    shell.poll();

    let text = shell
        .platform()
        .result_text
        .clone()
        .expect("the missing Action is explained");
    assert!(text.contains("Renamed away"), "{text}");
    assert!(text.contains("no longer exists"), "{text}");
    assert!(chat.calls().is_empty(), "no other Action runs in silence");
    assert!(!shell.platform().popup_visible);
}

#[test]
fn a_missing_direct_action_supersedes_an_in_flight_answer_before_it_notices() {
    let chat = SlowChat::new();
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Fresh copy".to_string());
    platform.cursor = Point { x: 70, y: 80 };
    platform.target = Some(Target(11));
    platform.still_there = true;
    platform.push_clipboard_change(ClipboardPayload::Text("Fresh copy".to_string()), false);
    platform.sequence_fired = true;
    let mut shell = Shell::with_llm(
        platform,
        configured_settings(),
        None,
        LlmServices {
            client: chat.clone(),
            credentials: Box::new(FakeCredentials::default()),
            api_key: Some("sk-test".to_string()),
        },
    );
    shell.poll();
    let started = Instant::now();
    while chat.calls().is_empty() {
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "the LLM call never started"
        );
        shell.poll();
        std::thread::sleep(Duration::from_millis(5));
    }

    // The configured Action is renamed away while its answer is in
    // flight, then the chord fires again.
    shell.handle(ShellEvent::SequencesChanged {
        enabled: true,
        window_ms: 300,
        action: "Renamed away".to_string(),
    });
    shell
        .platform_mut()
        .push_clipboard_change(ClipboardPayload::Text("Fresh copy".to_string()), false);
    shell.platform_mut().sequence_fired = true;
    shell.poll();
    let notice = shell
        .platform()
        .result_text
        .clone()
        .expect("the missing Action is explained");
    assert!(notice.contains("Renamed away"), "{notice}");

    // The stale answer arrives: it must not overwrite the notice.
    chat.open();
    let started = Instant::now();
    while chat.returned() < 1 {
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "the stale reply never returned"
        );
        shell.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..20 {
        shell.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some(notice.as_str()),
        "the notice survives the stale reply"
    );
    assert_eq!(chat.calls().len(), 1, "no other Action ran");

    // A chord with a valid Action completes normally afterwards.
    shell.handle(ShellEvent::SequencesChanged {
        enabled: true,
        window_ms: 300,
        action: "Translate".to_string(),
    });
    shell
        .platform_mut()
        .push_clipboard_change(ClipboardPayload::Text("Fresh copy".to_string()), false);
    shell.platform_mut().sequence_fired = true;
    shell.poll();
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Hola")
    });
    assert_eq!(chat.calls().len(), 2);
}

#[test]
fn an_unknown_direct_action_stays_silent_while_fullscreen_is_in_front() {
    let chat = FakeChat::new(FakeAnswer::Reply("Hola"));
    let mut shell = direct_chord_shell("Fresh copy", "Fresh copy", chat.clone());
    shell.handle(ShellEvent::SequencesChanged {
        enabled: true,
        window_ms: 300,
        action: "Renamed away".to_string(),
    });
    shell.platform_mut().fullscreen = true;

    shell.poll();

    assert_eq!(
        shell.platform().result_text,
        None,
        "no notice over fullscreen"
    );
    assert!(chat.calls().is_empty(), "no Action runs");
}

#[test]
fn starting_installs_the_default_popup_sequence() {
    let shell = Shell::new(FakePlatform::new());

    assert_eq!(
        shell.platform().sequences,
        Some(toolkit::settings::Sequences::default())
    );
}

#[test]
fn the_master_toggle_gates_the_installed_sequence_without_changing_the_preference() {
    let mut shell = Shell::new(FakePlatform::new());
    assert!(
        shell
            .platform()
            .sequences
            .as_ref()
            .expect("sequences")
            .enabled,
        "master on at startup installs the raw preference"
    );

    shell.handle(ShellEvent::AutoPopupChanged(false));
    assert!(
        !shell
            .platform()
            .sequences
            .as_ref()
            .expect("sequences")
            .enabled,
        "master off uninstalls the hook so no second Ctrl+C is lost"
    );
    assert!(
        shell.settings().sequences.enabled,
        "the raw sequence preference persists unchanged"
    );
    assert!(!shell.settings().auto_popup_enabled);

    shell.handle(ShellEvent::SequencesChanged {
        enabled: true,
        window_ms: 300,
        action: "Translate".to_string(),
    });
    assert!(
        shell.settings().sequences.enabled,
        "the raw preference is still enabled"
    );
    assert!(
        !shell
            .platform()
            .sequences
            .as_ref()
            .expect("sequences")
            .enabled,
        "a sequence change while the master is off stays uninstalled"
    );

    shell.handle(ShellEvent::AutoPopupChanged(true));
    assert!(
        shell
            .platform()
            .sequences
            .as_ref()
            .expect("sequences")
            .enabled,
        "master back on reinstalls the raw preference"
    );

    let settings = Settings {
        auto_popup_enabled: false,
        ..Settings::default()
    };
    let shell = Shell::with_settings(FakePlatform::new(), settings, None);
    assert!(
        !shell
            .platform()
            .sequences
            .as_ref()
            .expect("sequences")
            .enabled,
        "startup with the master off never installs the hook"
    );
    assert!(shell.settings().sequences.enabled);
}

#[test]
fn changing_the_sequence_applies_immediately_and_clamps_the_window() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::SequencesChanged {
        enabled: false,
        window_ms: 150,
        action: "Translate".to_string(),
    });
    let sequences = shell.platform().sequences.clone().expect("sequences");
    assert!(!sequences.enabled);
    assert_eq!(sequences.window_ms, 200, "150 is clamped to the minimum");
    assert!(!shell.settings().sequences.enabled);
    assert_eq!(shell.settings().sequences.window_ms, 200);

    shell.handle(ShellEvent::SequencesChanged {
        enabled: true,
        window_ms: 900,
        action: String::new(),
    });
    assert!(
        shell
            .platform()
            .sequences
            .as_ref()
            .expect("sequences")
            .enabled
    );
    assert_eq!(
        shell
            .platform()
            .sequences
            .as_ref()
            .expect("sequences")
            .window_ms,
        500,
        "900 is clamped to the maximum"
    );
    assert_eq!(
        shell.settings().sequences.direct_action,
        "Translate",
        "an empty Action name keeps the previous target"
    );
}

#[test]
fn a_sequence_that_cannot_be_installed_keeps_the_previous_one() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.platform_mut().sequence_error = Some("the hook was removed".to_string());

    shell.handle(ShellEvent::SequencesChanged {
        enabled: false,
        window_ms: 220,
        action: "Summarize".to_string(),
    });

    assert_eq!(
        shell.settings().sequences,
        toolkit::settings::Sequences::default(),
        "the failed change is not persisted"
    );
    assert_eq!(
        shell.platform().sequences,
        Some(toolkit::settings::Sequences::default()),
        "the previous sequence stays installed"
    );
}

#[test]
fn starting_registers_the_bar_and_selection_mode_hotkeys() {
    let shell = Shell::new(FakePlatform::new());

    let hotkeys = shell
        .platform()
        .hotkeys
        .as_ref()
        .expect("registered hotkeys");
    assert_eq!(hotkeys.selection_mode.to_text(), "Ctrl+Alt+F9");
}

#[test]
fn selection_mode_arms_the_hook_and_escape_cancels_it() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::SelectionModeHotkey);
    assert!(shell.selection_mode());
    assert!(shell.platform().selection_mode);

    shell.platform_mut().escape = true;
    shell.poll();

    assert!(!shell.selection_mode(), "Escape cancels Selection mode");
    assert!(
        !shell.platform().selection_mode,
        "the mouse hook is removed"
    );
}

#[test]
fn escape_cancels_selection_mode_from_the_keyboard_path() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::SelectionModeHotkey);
    shell.handle(ShellEvent::Escape);

    assert!(!shell.selection_mode());
    assert!(!shell.platform().selection_mode);
}

#[test]
fn the_popup_appears_only_after_the_mouse_release_with_the_shipped_actions() {
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("A selected paragraph.".to_string());
    platform.target = Some(Target(7));
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::SelectionModeHotkey);
    assert!(!shell.platform().popup_visible, "never mid-drag");

    shell.platform_mut().release = Some(Point { x: 300, y: 240 });
    shell.poll();

    assert!(shell.platform().popup_visible, "the Popup opens on release");
    assert_eq!(
        shell.platform().popup_actions,
        ["Listen", "Summarize", "Translate"]
    );
    assert_eq!(shell.platform().popup_point, Some(Point { x: 300, y: 240 }));
    assert!(!shell.selection_mode(), "one drag ends Selection mode");
}

#[test]
fn automatic_popup_opens_on_mouse_release_at_the_selection_end_without_a_copy() {
    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        text: "selected words".to_string(),
        end: Some(Point { x: 320, y: 260 }),
        password: false,
        own_window: false,
    });
    platform.target = Some(Target(7));
    let mut shell = Shell::new(platform);
    shell.platform_mut().release = Some(Point { x: 300, y: 240 });

    shell.poll();

    assert!(shell.platform().popup_visible, "the Popup opens on release");
    assert_eq!(
        shell.platform().popup_actions,
        ["Listen", "Summarize", "Translate"]
    );
    assert_eq!(
        shell.platform().popup_point,
        Some(Point { x: 320, y: 260 }),
        "anchored at the bottom-right of the selection end"
    );
    assert_eq!(shell.platform().current_calls.get(), 1);
}

#[test]
fn automatic_popup_never_appears_mid_drag() {
    let mut platform = FakePlatform::new();
    platform.dragging = true;
    platform.current = Some(CurrentSelection {
        text: "still dragging".to_string(),
        end: Some(Point { x: 320, y: 260 }),
        password: false,
        own_window: false,
    });
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);

    shell.poll();

    assert!(
        !shell.platform().popup_visible,
        "never while the button is held"
    );
    assert_eq!(shell.platform().current_calls.get(), 0, "no read mid-drag");
}

#[test]
fn automatic_popup_never_appears_for_an_empty_selection() {
    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        text: "  ".to_string(),
        end: Some(Point { x: 320, y: 260 }),
        password: false,
        own_window: false,
    });
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);

    shell.poll();

    assert!(
        !shell.platform().popup_visible,
        "an empty caret raises nothing"
    );
}

#[test]
fn automatic_popup_falls_back_to_the_release_point_without_a_selection_end() {
    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        text: "no rectangle here".to_string(),
        end: None,
        password: false,
        own_window: false,
    });
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);

    shell.poll();

    assert!(shell.platform().popup_visible);
    assert_eq!(
        shell.platform().popup_point,
        Some(Point { x: 300, y: 240 }),
        "the cursor is the fallback anchor"
    );
}

#[test]
fn automatic_popup_never_appears_in_a_password_field() {
    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        text: "hunter2".to_string(),
        end: Some(Point { x: 320, y: 260 }),
        password: true,
        own_window: false,
    });
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);

    shell.poll();

    assert!(!shell.platform().popup_visible);
}

#[test]
fn automatic_popup_stays_silent_while_a_fullscreen_window_is_in_front() {
    let mut platform = FakePlatform::new();
    platform.fullscreen = true;
    platform.current = Some(CurrentSelection {
        text: "selected words".to_string(),
        end: Some(Point { x: 320, y: 260 }),
        password: false,
        own_window: false,
    });
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);

    shell.poll();

    assert!(!shell.platform().popup_visible, "no Popup over fullscreen");
    assert_eq!(
        shell.platform().current_calls.get(),
        0,
        "the selection is not even read"
    );

    shell.platform_mut().fullscreen = false;
    shell.poll();
    assert!(
        !shell.platform().popup_visible,
        "the silenced release is dropped, not replayed"
    );
}

#[test]
fn no_result_window_appears_while_fullscreen_is_in_front() {
    let chat = FakeChat::new(FakeAnswer::Reply("Short summary."));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("A long selected paragraph.".to_string());
    platform.target = Some(Target(3));
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    open_popup_via_selection_mode(&mut shell);
    shell.platform_mut().fullscreen = true;
    shell.handle(ShellEvent::PopupAction(1));
    assert!(
        !shell.platform().result_visible,
        "no result window over fullscreen"
    );
    assert!(chat.calls().is_empty(), "the Action does not even run");

    shell.platform_mut().fullscreen = false;
    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));
    assert!(
        shell.platform().result_visible,
        "waiting shows off fullscreen"
    );
    shell.platform_mut().fullscreen = true;
    poll_until(&mut shell, |platform| !platform.result_visible);
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Waiting for the endpoint..."),
        "the late answer is dropped, not shown"
    );
}

#[test]
fn notices_show_no_result_window_while_fullscreen_is_in_front() {
    let mut platform = FakePlatform::new();
    platform.fullscreen = true;
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::Notice("A notice.".to_string()));

    assert!(
        !shell.platform().result_visible,
        "no notice over fullscreen"
    );

    shell.platform_mut().fullscreen = false;
    shell.handle(ShellEvent::Notice("A notice.".to_string()));
    assert!(shell.platform().result_visible);
    assert_eq!(shell.platform().result_text.as_deref(), Some("A notice."));
}

#[test]
fn a_failed_listen_notices_except_while_fullscreen_is_in_front() {
    // Deterministic phases driven through handle(), with no speech
    // worker in between: the same failure notices without fullscreen
    // and stays silent with it.
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::SelectionSpeechFinished(Err(
        "Speech is unavailable: no provider could speak.".to_string(),
    )));
    assert!(shell.platform().result_visible, "the failure is noticed");
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Speech is unavailable: no provider could speak.")
    );

    shell.handle(ShellEvent::ResultClosed);
    shell.platform_mut().fullscreen = true;
    shell.handle(ShellEvent::SelectionSpeechFinished(Err(
        "Speech is unavailable: a different failure.".to_string(),
    )));
    assert!(
        !shell.platform().result_visible,
        "no notice over fullscreen"
    );
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Speech is unavailable: no provider could speak."),
        "the fullscreen failure replaced nothing"
    );
    assert_eq!(
        shell.platform().result_anchor,
        None,
        "not even an anchored notice appears over fullscreen"
    );
}

#[test]
fn selection_mode_opens_no_popup_while_fullscreen_is_in_front() {
    let mut platform = FakePlatform::new();
    platform.fullscreen = true;
    let mut shell = Shell::new(platform);

    open_popup_via_selection_mode(&mut shell);
    assert!(
        !shell.platform().popup_visible,
        "the selection layer stays silent over fullscreen"
    );
}

#[test]
fn dragging_a_window_never_raises_the_popup_without_a_selection() {
    // A window drag (a video player included) reports no selection: the
    // focused element has no text selection to read back.
    let mut platform = FakePlatform::new();
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);

    shell.poll();

    assert!(
        !shell.platform().popup_visible,
        "a window drag is not a text selection"
    );
    assert_eq!(
        shell.platform().current_calls.get(),
        1,
        "the real selection was asked and came back empty"
    );
}

#[test]
fn the_master_toggle_defaults_on_and_suppresses_the_automatic_popup() {
    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        text: "selected words".to_string(),
        end: Some(Point { x: 320, y: 260 }),
        password: false,
        own_window: false,
    });
    let mut shell = Shell::new(platform);
    assert!(shell.settings().auto_popup_enabled, "on by default");
    assert_eq!(shell.platform().auto_watch, [true], "watching from startup");

    shell.handle(ShellEvent::AutoPopupChanged(false));
    assert!(!shell.settings().auto_popup_enabled);
    assert_eq!(shell.platform().auto_watch, [true, false]);
    shell.platform_mut().release = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(!shell.platform().popup_visible, "off suppresses the Popup");

    shell.handle(ShellEvent::AutoPopupChanged(true));
    shell.platform_mut().release = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(shell.platform().popup_visible, "back on raises it again");
}

fn auto_selection(text: &str, end: Point) -> CurrentSelection {
    CurrentSelection {
        text: text.to_string(),
        end: Some(end),
        password: false,
        own_window: false,
    }
}

#[test]
fn a_keyboard_selection_raises_the_popup_after_it_settles() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("keyboard words", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);

    // The selection settles within the 150 ms budget: 5 polls of 25 ms.
    for _ in 0..4 {
        shell.poll();
        assert!(!shell.platform().popup_visible, "not before the settle");
    }
    shell.poll();

    assert!(shell.platform().popup_visible, "the Popup opens on settle");
    assert_eq!(
        shell.platform().popup_point,
        Some(Point { x: 320, y: 260 }),
        "anchored at the bottom-right of the selection end"
    );
}

#[test]
fn a_changing_keyboard_selection_restarts_the_settle() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("first", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);
    for _ in 0..4 {
        shell.poll();
    }
    assert!(!shell.platform().popup_visible);

    shell.platform_mut().current = Some(auto_selection("first draft", Point { x: 340, y: 260 }));
    for _ in 0..4 {
        shell.poll();
        assert!(!shell.platform().popup_visible, "still settling");
    }
    shell.poll();

    assert!(shell.platform().popup_visible);
    assert_eq!(shell.platform().popup_point, Some(Point { x: 340, y: 260 }));
}

#[test]
fn a_keyboard_selection_in_an_own_window_never_raises_the_popup() {
    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        own_window: true,
        ..auto_selection("typed in the Bar", Point { x: 320, y: 260 })
    });
    let mut shell = Shell::new(platform);

    for _ in 0..10 {
        shell.poll();
    }

    assert!(
        !shell.platform().popup_visible,
        "the toolkit's own windows stay silent"
    );
}

#[test]
fn a_keyboard_selection_in_a_password_field_never_raises_the_popup() {
    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        password: true,
        ..auto_selection("hunter2", Point { x: 320, y: 260 })
    });
    let mut shell = Shell::new(platform);

    for _ in 0..10 {
        shell.poll();
    }

    assert!(!shell.platform().popup_visible, "secrets raise nothing");
}

#[test]
fn an_empty_keyboard_selection_never_raises_the_popup() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("   ", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);

    for _ in 0..10 {
        shell.poll();
    }

    assert!(
        !shell.platform().popup_visible,
        "an empty caret raises nothing"
    );
}

#[test]
fn a_double_clicked_word_raises_the_popup_immediately() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("word", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);
    shell.platform_mut().double_click = Some(Point { x: 300, y: 240 });

    shell.poll();

    assert!(
        shell.platform().popup_visible,
        "no settle for a double-click"
    );
    assert_eq!(shell.platform().popup_point, Some(Point { x: 320, y: 260 }));
    assert_eq!(shell.platform().current_calls.get(), 1);
}

#[test]
fn a_double_click_in_a_password_field_or_own_window_stays_silent() {
    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        password: true,
        ..auto_selection("hunter2", Point { x: 320, y: 260 })
    });
    let mut shell = Shell::new(platform);
    shell.platform_mut().double_click = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(!shell.platform().popup_visible, "a password raises nothing");

    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        own_window: true,
        ..auto_selection("typed in the Bar", Point { x: 320, y: 260 })
    });
    let mut shell = Shell::new(platform);
    shell.platform_mut().double_click = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(!shell.platform().popup_visible, "own windows stay silent");
}

#[test]
fn a_new_selection_reanchors_an_open_popup_without_hiding_it() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("first words", Point { x: 320, y: 260 }));
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);
    shell.poll();
    assert!(shell.platform().popup_visible);
    assert_eq!(shell.platform().popup_hide_calls, 0);

    shell.platform_mut().current = Some(auto_selection("second words", Point { x: 380, y: 300 }));
    for _ in 0..8 {
        shell.poll();
    }

    assert!(shell.platform().popup_visible, "still open, never closed");
    assert_eq!(
        shell.platform().popup_point,
        Some(Point { x: 380, y: 300 }),
        "anchored at the new selection"
    );
    assert_eq!(shell.platform().popup_hide_calls, 0, "re-anchored in place");
}

#[test]
fn escape_pressed_before_the_popup_opens_does_not_dismiss_it() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("some words", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);

    // Escape with no Popup open: its press went in before any Popup.
    shell.platform_mut().escape = true;
    shell.poll();
    assert!(!shell.platform().popup_visible);

    shell.platform_mut().double_click = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(shell.platform().popup_visible, "the Popup opens");
    shell.poll();
    assert!(
        shell.platform().popup_visible,
        "the stale Escape seen at opening does not dismiss it"
    );

    shell.platform_mut().escape = false;
    shell.poll();
    assert!(
        shell.platform().popup_visible,
        "still open after the release"
    );

    shell.platform_mut().escape = true;
    shell.poll();
    assert!(
        !shell.platform().popup_visible,
        "a new Escape pressed after opening dismisses it"
    );
    shell.platform_mut().escape = false;
}

#[test]
fn an_escape_tap_before_the_popup_opens_does_not_dismiss_it_but_a_new_one_does() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("some words", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);

    // A tap lands before any Popup exists, then the Popup opens.
    shell.platform().tap_escape();
    shell.poll();
    shell.platform_mut().double_click = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(shell.platform().popup_visible, "the Popup opens");
    shell.poll();
    assert!(
        shell.platform().popup_visible,
        "the tap from before opening does not dismiss it"
    );

    // A fresh tap after opening dismisses it.
    shell.platform().tap_escape();
    shell.poll();
    assert!(!shell.platform().popup_visible, "the new tap dismisses it");
}

#[test]
fn a_short_escape_tap_after_the_popup_opens_still_dismisses_it() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("some words", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);
    shell.platform_mut().double_click = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(shell.platform().popup_visible);

    // One poll of Escape: a tap shorter than the 25 ms poll interval,
    // carried by the pressed-since-last-read bit on the real platform.
    shell.platform_mut().escape = true;
    shell.poll();
    assert!(!shell.platform().popup_visible, "the tap dismisses it");
    shell.platform_mut().escape = false;
}

#[test]
fn escape_by_polling_dismisses_the_automatic_popup() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("some words", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);
    shell.platform_mut().double_click = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(shell.platform().popup_visible);

    shell.platform_mut().escape = true;
    shell.poll();
    assert!(
        !shell.platform().popup_visible,
        "Escape dismisses a Popup that never took focus"
    );

    shell.platform_mut().escape = false;
    for _ in 0..10 {
        shell.poll();
    }
    assert!(
        !shell.platform().popup_visible,
        "the same selection does not raise it again"
    );

    shell.platform_mut().current = Some(auto_selection("other words", Point { x: 360, y: 280 }));
    for _ in 0..8 {
        shell.poll();
    }
    assert!(shell.platform().popup_visible, "a new selection raises it");
    assert_eq!(shell.platform().popup_point, Some(Point { x: 360, y: 280 }));
}

#[test]
fn leaving_fullscreen_seeds_the_preexisting_selection_as_baseline_without_opening() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("hidden words", Point { x: 320, y: 260 }));
    platform.fullscreen = true;
    let mut shell = Shell::new(platform);

    for _ in 0..8 {
        shell.poll();
    }
    assert!(!shell.platform().popup_visible, "silent over fullscreen");
    assert_eq!(
        shell.platform().current_calls.get(),
        0,
        "the selection is never read during fullscreen"
    );

    shell.platform_mut().fullscreen = false;
    for _ in 0..8 {
        shell.poll();
    }
    assert!(
        !shell.platform().popup_visible,
        "the pre-existing selection does not open on exit"
    );

    shell.platform_mut().current = Some(auto_selection("after exit", Point { x: 360, y: 280 }));
    for _ in 0..5 {
        shell.poll();
    }
    assert!(shell.platform().popup_visible, "a later change opens");
    assert_eq!(shell.platform().popup_point, Some(Point { x: 360, y: 280 }));
}

#[test]
fn a_genuinely_empty_selection_clears_the_served_signature() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);
    for _ in 0..5 {
        shell.poll();
    }
    assert!(shell.platform().popup_visible);

    shell.platform_mut().escape = true;
    shell.poll();
    shell.platform_mut().escape = false;
    shell.poll();
    assert!(!shell.platform().popup_visible);

    // The selection collapses completely, outside any exclusion.
    shell.platform_mut().current = Some(CurrentSelection {
        text: String::new(),
        end: None,
        password: false,
        own_window: false,
    });
    for _ in 0..3 {
        shell.poll();
    }
    assert!(!shell.platform().popup_visible);

    // Re-selecting the same text by keyboard opens again.
    shell.platform_mut().current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    for _ in 0..5 {
        shell.poll();
    }
    assert!(shell.platform().popup_visible, "the same text opens afresh");
}

#[test]
fn emptying_the_selection_dismisses_the_open_automatic_popup() {
    // Typing into the app collapses the selection: the Popup belongs
    // to that selection, so it goes away with it.
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);
    shell.poll();
    assert!(shell.platform().popup_visible);

    shell.platform_mut().current = Some(CurrentSelection {
        text: String::new(),
        end: None,
        password: false,
        own_window: false,
    });
    for _ in 0..3 {
        shell.poll();
    }
    assert!(
        !shell.platform().popup_visible,
        "the Popup dismisses when the selection is typed away"
    );
}

#[test]
fn a_real_change_invalidates_the_served_signature_before_it_settles() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("first words", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);
    for _ in 0..5 {
        shell.poll();
    }
    assert!(shell.platform().popup_visible);

    shell.platform_mut().escape = true;
    shell.poll();
    shell.platform_mut().escape = false;
    shell.poll();
    assert!(!shell.platform().popup_visible);

    // One poll of a different selection is enough to invalidate.
    shell.platform_mut().current = Some(auto_selection("other words", Point { x: 360, y: 280 }));
    shell.poll();

    shell.platform_mut().current = Some(auto_selection("first words", Point { x: 320, y: 260 }));
    for _ in 0..4 {
        shell.poll();
        assert!(!shell.platform().popup_visible, "still settling");
    }
    shell.poll();
    assert!(
        shell.platform().popup_visible,
        "the first text opens again once stable"
    );
}

#[test]
fn entering_fullscreen_dismisses_the_automatic_popup_and_keeps_it_closed_on_exit() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);
    shell.poll();
    assert!(shell.platform().popup_visible);

    shell.platform_mut().fullscreen = true;
    shell.poll();
    assert!(!shell.platform().popup_visible, "hidden over fullscreen");

    shell.platform_mut().fullscreen = false;
    for _ in 0..8 {
        shell.poll();
    }
    assert!(!shell.platform().popup_visible, "still closed after exit");

    shell.platform_mut().current = Some(auto_selection("new words", Point { x: 380, y: 300 }));
    for _ in 0..5 {
        shell.poll();
    }
    assert!(shell.platform().popup_visible, "a new selection opens");
}

#[test]
fn a_release_with_the_served_selection_does_not_reopen_the_popup() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);
    shell.poll();
    assert!(shell.platform().popup_visible);

    shell.platform_mut().escape = true;
    shell.poll();
    shell.platform_mut().escape = false;
    shell.poll();
    assert!(!shell.platform().popup_visible);

    // Dragging a window or title over the retained selection releases
    // with the served signature: it must not resurrect the Popup.
    shell.platform_mut().release = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(!shell.platform().popup_visible, "same signature, no reopen");

    shell.platform_mut().current = Some(auto_selection("other words", Point { x: 380, y: 300 }));
    shell.platform_mut().release = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(shell.platform().popup_visible, "a new selection opens");
    assert_eq!(shell.platform().popup_point, Some(Point { x: 380, y: 300 }));
}

#[test]
fn a_double_click_on_the_served_word_still_opens_the_popup() {
    // Ticket 02 behaviour, kept on purpose: a double-click is an
    // unequivocal gesture on that word, unlike a release that merely
    // ends over a retained selection. Same signature still opens.
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);
    shell.poll();
    assert!(shell.platform().popup_visible);

    shell.platform_mut().escape = true;
    shell.poll();
    shell.platform_mut().escape = false;
    shell.poll();
    assert!(!shell.platform().popup_visible);

    shell.platform_mut().double_click = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(shell.platform().popup_visible, "the double-click reopens");
}

#[test]
fn closing_the_action_result_does_not_resurrect_the_popup_for_the_same_selection() {
    let chat = FakeChat::new(FakeAnswer::Reply("Short summary."));
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    platform.release = Some(Point { x: 300, y: 240 });
    platform.target = Some(Target(3));
    platform.still_there = true;
    let mut shell = shell_with_llm_on(platform, chat, Some("sk-test"), FakeCredentials::default());
    shell.poll();
    assert!(shell.platform().popup_visible);

    shell.handle(ShellEvent::PopupAction(1));
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Short summary.")
    });
    assert!(!shell.platform().popup_visible);

    // While the result window has focus its own text is what reads back.
    shell.platform_mut().current = Some(CurrentSelection {
        own_window: true,
        ..auto_selection("selected words", Point { x: 320, y: 260 })
    });
    for _ in 0..10 {
        shell.poll();
    }

    shell.handle(ShellEvent::ResultClosed);
    shell.platform_mut().current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    for _ in 0..10 {
        shell.poll();
        assert!(
            !shell.platform().popup_visible,
            "the same selection does not raise the Popup again"
        );
    }

    shell.platform_mut().current = Some(auto_selection("other words", Point { x: 380, y: 300 }));
    for _ in 0..5 {
        shell.poll();
    }
    assert!(shell.platform().popup_visible, "a new selection raises it");
    assert_eq!(shell.platform().popup_point, Some(Point { x: 380, y: 300 }));
}

#[test]
fn leaving_fullscreen_does_not_resurrect_a_selection_already_served() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);
    shell.poll();
    assert!(shell.platform().popup_visible);

    shell.platform_mut().escape = true;
    shell.poll();
    assert!(
        !shell.platform().popup_visible,
        "dismissed before fullscreen"
    );
    shell.platform_mut().escape = false;

    // Unreadable, then own-window readings while the selection is served.
    shell.platform_mut().current = None;
    for _ in 0..3 {
        shell.poll();
    }
    shell.platform_mut().current = Some(CurrentSelection {
        own_window: true,
        ..auto_selection("selected words", Point { x: 320, y: 260 })
    });
    for _ in 0..3 {
        shell.poll();
    }

    shell.platform_mut().fullscreen = true;
    for _ in 0..3 {
        shell.poll();
    }
    shell.platform_mut().fullscreen = false;
    shell.platform_mut().current = Some(auto_selection("selected words", Point { x: 320, y: 260 }));
    for _ in 0..10 {
        shell.poll();
        assert!(
            !shell.platform().popup_visible,
            "exit from fullscreen does not resurrect the same selection"
        );
    }

    shell.platform_mut().current = Some(auto_selection("other words", Point { x: 380, y: 300 }));
    for _ in 0..5 {
        shell.poll();
    }
    assert!(shell.platform().popup_visible, "a new selection raises it");
    assert_eq!(shell.platform().popup_point, Some(Point { x: 380, y: 300 }));
}

#[test]
fn clicking_outside_the_automatic_popup_dismisses_it() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("some words", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);
    shell.platform_mut().double_click = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(shell.platform().popup_visible);
    shell.platform_mut().popup_bounds = Some(ScreenRect {
        x: 320,
        y: 260,
        width: 200,
        height: 48,
    });

    shell.platform_mut().press = Some(Point { x: 400, y: 280 });
    shell.poll();
    assert!(
        shell.platform().popup_visible,
        "a press inside the Popup leaves it open for its own click"
    );

    shell.platform_mut().press = Some(Point { x: 100, y: 100 });
    shell.poll();
    assert!(
        !shell.platform().popup_visible,
        "a press outside dismisses the automatic Popup"
    );
    assert_eq!(
        shell.platform().popup_activate_calls,
        [false],
        "dismissal never takes focus"
    );

    for _ in 0..10 {
        shell.poll();
    }
    assert!(
        !shell.platform().popup_visible,
        "the same selection does not raise it again"
    );
}

#[test]
fn clicking_outside_the_selection_mode_popup_keeps_its_focus_loss_dismissal() {
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Selected.".to_string());
    let mut shell = Shell::new(platform);
    open_popup_via_selection_mode(&mut shell);
    assert!(shell.platform().popup_visible);
    assert_eq!(shell.platform().popup_activate_calls, [true]);
    shell.platform_mut().popup_bounds = Some(ScreenRect {
        x: 320,
        y: 260,
        width: 200,
        height: 48,
    });

    shell.platform_mut().press = Some(Point { x: 100, y: 100 });
    shell.poll();
    assert!(
        shell.platform().popup_visible,
        "polling never dismisses the focused Popup on a press"
    );

    shell.handle(ShellEvent::PopupDismissed);
    assert!(
        !shell.platform().popup_visible,
        "focus loss still dismisses it"
    );
}

#[test]
fn a_press_before_the_automatic_popup_opens_does_not_dismiss_it() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("some words", Point { x: 320, y: 260 }));
    let mut shell = Shell::new(platform);
    shell.platform_mut().popup_bounds = Some(ScreenRect {
        x: 320,
        y: 260,
        width: 200,
        height: 48,
    });
    // The press that started the selection drag, delivered with its release.
    shell.platform_mut().press = Some(Point { x: 100, y: 100 });
    shell.platform_mut().release = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(shell.platform().popup_visible, "the Popup opens on release");

    shell.poll();
    assert!(
        shell.platform().popup_visible,
        "the drag's own press was drained before the Popup opened"
    );
}

#[test]
fn the_automatic_popup_never_activates_but_the_selection_mode_popup_does() {
    let mut platform = FakePlatform::new();
    platform.current = Some(auto_selection("some words", Point { x: 320, y: 260 }));
    platform.release = Some(Point { x: 300, y: 240 });
    let mut shell = Shell::new(platform);
    shell.poll();
    assert_eq!(
        shell.platform().popup_activate_calls,
        [false],
        "the automatic Popup never steals focus"
    );

    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Selected.".to_string());
    let mut shell = Shell::new(platform);
    open_popup_via_selection_mode(&mut shell);
    assert_eq!(
        shell.platform().popup_activate_calls,
        [true],
        "the Selection mode Popup keeps its focus"
    );
}

#[test]
fn automatic_popup_stays_silent_while_the_color_picker_runs() {
    let mut platform = FakePlatform::new();
    platform.current = Some(CurrentSelection {
        text: "selected words".to_string(),
        end: Some(Point { x: 320, y: 260 }),
        password: false,
        own_window: false,
    });
    let mut shell = Shell::new(platform);
    shell.handle(ShellEvent::QueryEdited("c ".to_string()));
    shell.handle(ShellEvent::Activate(0));
    assert!(shell.platform().picker, "the color picker is armed");

    shell.platform_mut().release = Some(Point { x: 300, y: 240 });
    shell.poll();
    assert!(!shell.platform().popup_visible, "no Popup over the picker");

    shell.platform_mut().click = Some(Point { x: 700, y: 420 });
    shell.poll();
    assert!(!shell.platform().picker, "the click ends the picker");
    shell.poll();
    assert!(
        !shell.platform().popup_visible,
        "the picker click never replays as a selection"
    );
}

#[test]
fn a_password_selection_yields_nothing_and_no_popup() {
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Password;
    platform.classic = Some("hunter2".to_string());
    platform.target = Some(Target(7));
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::SelectionModeHotkey);
    shell.platform_mut().release = Some(Point { x: 10, y: 10 });
    shell.poll();

    assert!(!shell.platform().popup_visible);
}

#[test]
fn a_terminal_selection_without_ui_text_gets_no_popup() {
    let mut platform = FakePlatform::new();
    platform.surface = Surface::Terminal;
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::SelectionModeHotkey);
    shell.platform_mut().release = Some(Point { x: 12, y: 12 });
    shell.poll();

    assert!(!shell.platform().popup_visible);
}

#[test]
fn a_drag_without_a_readable_selection_gets_no_popup() {
    let mut platform = FakePlatform::new();
    platform.clipboard = ClipboardPayload::Files;
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::SelectionModeHotkey);
    shell.platform_mut().release = Some(Point { x: 5, y: 5 });
    shell.poll();

    assert!(!shell.platform().popup_visible);
}

#[test]
fn a_summarize_action_returns_the_answer_in_the_result_window_and_copy_copies_it() {
    let chat = FakeChat::new(FakeAnswer::Reply("Short summary."));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("A long selected paragraph.".to_string());
    platform.target = Some(Target(3));
    platform.still_there = true;
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));

    assert!(
        !shell.platform().popup_visible,
        "the Popup closes on the action"
    );
    assert!(shell.platform().result_visible);
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Waiting for the endpoint...")
    );

    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Waiting for the endpoint...")
    });

    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Short summary.")
    );
    assert!(
        shell.platform().result_can_replace,
        "the target still holds the selection"
    );
    let calls = chat.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].2.contains("Summarize"), "{:?}", calls[0].2);
    assert!(
        calls[0].2.contains("A long selected paragraph."),
        "the selected text reached the instruction: {:?}",
        calls[0].2
    );

    shell.handle(ShellEvent::ResultCopy);

    assert_eq!(
        shell.platform().copied.last().map(String::as_str),
        Some("Short summary.")
    );
    assert_eq!(shell.platform().result_status, "Copied.");
}

#[test]
fn the_translate_action_uses_its_own_instruction() {
    let chat = FakeChat::new(FakeAnswer::Reply("Traducción."));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Hola.".to_string());
    let mut shell = shell_with_llm_on(
        platform,
        chat.clone(),
        Some("sk-test"),
        FakeCredentials::default(),
    );

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(2));
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Waiting for the endpoint...")
    });

    let calls = chat.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].2.contains("Translate"), "{:?}", calls[0].2);
    assert!(calls[0].2.contains("Hola."), "{:?}", calls[0].2);
}

#[test]
fn replace_is_offered_only_when_the_selection_is_still_held() {
    for still_there in [true, false] {
        let chat = FakeChat::new(FakeAnswer::Reply("Answer."));
        let mut platform = FakePlatform::new();
        platform.uia = UiaRead::Text("Original.".to_string());
        platform.target = Some(Target(4));
        platform.still_there = still_there;
        let mut shell =
            shell_with_llm_on(platform, chat, Some("sk-test"), FakeCredentials::default());

        open_popup_via_selection_mode(&mut shell);
        shell.handle(ShellEvent::PopupAction(1));
        poll_until(&mut shell, |platform| {
            platform.result_text.as_deref() != Some("Waiting for the endpoint...")
        });

        assert_eq!(
            shell.platform().result_can_replace,
            still_there,
            "Replace is offered exactly when the selection is still held"
        );
    }
}

#[test]
fn replace_inserts_the_answer_into_the_target_and_hides_the_windows() {
    let chat = FakeChat::new(FakeAnswer::Reply("Replacement text."));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Old text.".to_string());
    platform.target = Some(Target(11));
    platform.still_there = true;
    let mut shell = shell_with_llm_on(platform, chat, Some("sk-test"), FakeCredentials::default());

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Waiting for the endpoint...")
    });

    shell.handle(ShellEvent::ResultReplace);

    assert_eq!(
        shell.platform().inserted_into,
        [(Target(11), "Replacement text.".to_string())]
    );
    assert!(!shell.platform().popup_visible);
    assert!(!shell.platform().result_visible);
}

#[test]
fn a_failed_replacement_copies_the_text_and_says_so() {
    let chat = FakeChat::new(FakeAnswer::Reply("Answer."));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Original.".to_string());
    platform.target = Some(Target(4));
    platform.still_there = true;
    platform.insert_works = false;
    let mut shell = shell_with_llm_on(platform, chat, Some("sk-test"), FakeCredentials::default());

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Waiting for the endpoint...")
    });

    shell.handle(ShellEvent::ResultReplace);

    assert!(shell.platform().result_visible);
    assert_eq!(
        shell.platform().copied.last().map(String::as_str),
        Some("Answer.")
    );
    assert!(shell.platform().result_status.contains("copied"));
}

#[test]
fn escape_dismisses_the_popup() {
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Selected.".to_string());
    let mut shell = Shell::new(platform);

    open_popup_via_selection_mode(&mut shell);
    assert!(shell.platform().popup_visible);

    shell.handle(ShellEvent::Escape);

    assert!(!shell.platform().popup_visible);
    assert!(!shell.selection_mode());
}

#[test]
fn the_autostart_toggle_applies_and_persists_and_failures_notice() {
    let path = temp_settings_path("autostart");
    fs_remove(&path);
    let mut shell =
        Shell::with_settings(FakePlatform::new(), Settings::default(), Some(path.clone()));

    shell.handle(ShellEvent::AutostartChanged(false));
    assert_eq!(shell.platform().autostart_calls, [false]);
    assert!(!Settings::load(&path).autostart_enabled);

    shell.handle(ShellEvent::AutostartChanged(true));
    assert_eq!(shell.platform().autostart_calls, [false, true]);
    assert!(Settings::load(&path).autostart_enabled);
    fs_remove(&path);
}

#[test]
fn a_failed_autostart_toggle_notices_and_keeps_the_setting() {
    let mut platform = FakePlatform::new();
    platform.autostart_error = Some("autostart folder: denied".to_string());
    let mut shell = Shell::with_settings(platform, Settings::default(), None);

    shell.handle(ShellEvent::AutostartChanged(false));

    assert!(shell.platform().result_visible, "the failure is a notice");
    assert!(
        shell
            .platform()
            .result_text
            .as_deref()
            .unwrap_or("")
            .contains("denied"),
        "the notice carries the failure"
    );
}

#[test]
fn the_selection_hotkeys_persist_and_apply_without_a_restart() {
    let path = temp_settings_path("hotkeys");
    fs_remove(&path);
    let mut shell =
        Shell::with_settings(FakePlatform::new(), Settings::default(), Some(path.clone()));

    shell.handle(ShellEvent::HotkeysChanged {
        bar: "Ctrl+Alt+Space".to_string(),
        selection_mode: "Ctrl+Shift+F5".to_string(),
        capture: "Ctrl+Shift+8".to_string(),
        loupe: "Ctrl+Shift+F7".to_string(),
        double_press: "Ctrl+Alt+F9".to_string(),
    });

    let expected = Hotkeys {
        bar: Chord::parse("Ctrl+Alt+Space").expect("chord"),
        selection_mode: Chord::parse("Ctrl+Shift+F5").expect("chord"),
        capture: Chord::parse("Ctrl+Shift+8").expect("chord"),
        loupe: Chord::parse("Ctrl+Shift+F7").expect("chord"),
        double_press: Chord::parse("Ctrl+Alt+F9").expect("chord"),
    };
    assert_eq!(shell.platform().hotkeys.as_ref(), Some(&expected));
    assert_eq!(Settings::load(&path).hotkeys, expected);

    shell.handle(ShellEvent::HotkeysChanged {
        bar: "Alt+Space".to_string(),
        selection_mode: "Q".to_string(),
        capture: "Ctrl+Alt+X".to_string(),
        loupe: "Ctrl+Alt+L".to_string(),
        double_press: "Ctrl+Alt+C".to_string(),
    });
    assert_eq!(
        shell.platform().hotkeys.as_ref(),
        Some(&expected),
        "an invalid chord changes nothing"
    );

    fs_remove(&path);
}

#[test]
fn an_action_without_an_llm_shows_the_setup_notice_in_the_result_window() {
    let chat = FakeChat::new(FakeAnswer::Reply("never sent"));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Selected.".to_string());
    let mut shell = shell_with_llm_on(platform, chat.clone(), None, FakeCredentials::default());

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));

    assert!(!shell.platform().popup_visible);
    assert!(shell.platform().result_visible);
    let notice = shell.platform().result_text.clone().expect("notice");
    assert!(notice.contains("API key"), "{notice}");
    assert!(!shell.platform().result_can_replace);
    assert!(chat.calls().is_empty(), "nothing is sent without a key");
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

struct FakeSpeaker {
    spoken: Arc<Mutex<Vec<String>>>,
    failure: Option<String>,
    voices: Vec<Voice>,
}

impl FakeSpeaker {
    fn speaking() -> Arc<Self> {
        Arc::new(Self {
            spoken: Arc::new(Mutex::new(Vec::new())),
            failure: None,
            voices: Vec::new(),
        })
    }
}

impl Speaker for FakeSpeaker {
    fn speak(&self, _settings: &SpeechSettings, text: &str) -> Result<(), String> {
        self.spoken.lock().expect("spoken").push(text.to_string());
        match &self.failure {
            Some(message) => Err(message.clone()),
            None => Ok(()),
        }
    }

    fn voices(
        &self,
        _settings: &SpeechSettings,
        _provider: ProviderKind,
    ) -> Result<Vec<Voice>, String> {
        Ok(self.voices.clone())
    }
}

/// A speaker whose failure waits for the gate, so a test can land a
/// newer Direct result before the stale voice error arrives.
struct GatedSpeaker {
    gate: Arc<(Mutex<bool>, Condvar)>,
    spoken: Arc<Mutex<Vec<String>>>,
    returned: Arc<Mutex<usize>>,
    failure: String,
}

impl GatedSpeaker {
    fn failing(failure: &str) -> Arc<Self> {
        Arc::new(Self {
            gate: Arc::new((Mutex::new(false), Condvar::new())),
            spoken: Arc::new(Mutex::new(Vec::new())),
            returned: Arc::new(Mutex::new(0)),
            failure: failure.to_string(),
        })
    }

    fn open(&self) {
        let (lock, ready) = &*self.gate;
        *lock.lock().expect("gated speaker gate") = true;
        ready.notify_all();
    }
}

impl Speaker for GatedSpeaker {
    fn speak(&self, _settings: &SpeechSettings, text: &str) -> Result<(), String> {
        self.spoken
            .lock()
            .expect("gated speaker")
            .push(text.to_string());
        let (lock, ready) = &*self.gate;
        let mut open = lock.lock().expect("gated speaker gate");
        while !*open {
            open = ready.wait(open).expect("gated speaker gate");
        }
        *self.returned.lock().expect("gated speaker returned") += 1;
        Err(self.failure.clone())
    }

    fn voices(
        &self,
        _settings: &SpeechSettings,
        _provider: ProviderKind,
    ) -> Result<Vec<Voice>, String> {
        Ok(Vec::new())
    }
}

struct UnavailableBackend(&'static str);

impl SpeechBackend for UnavailableBackend {
    fn voices(&self) -> Result<Vec<Voice>, String> {
        Err(self.0.to_string())
    }

    fn speak(&self, _voice: &str, _text: &str) -> Result<(), String> {
        Err(self.0.to_string())
    }
}

fn shell_with_capture_speaker(ocr: Arc<FakeOcr>, speaker: Arc<FakeSpeaker>) -> Shell<FakePlatform> {
    shell_with_speaker_on(FakePlatform::new(), speaker).with_ocr_engine(ocr)
}

struct ProviderSpeaker;

impl Speaker for ProviderSpeaker {
    fn speak(&self, _settings: &SpeechSettings, _text: &str) -> Result<(), String> {
        Ok(())
    }

    fn voices(
        &self,
        _settings: &SpeechSettings,
        provider: ProviderKind,
    ) -> Result<Vec<Voice>, String> {
        let name = match provider {
            ProviderKind::Sapi => "System voice",
            _ => "Online voice",
        };
        Ok(vec![Voice {
            id: name.to_string(),
            name: name.to_string(),
        }])
    }
}

fn shell_with_speaker_on(platform: FakePlatform, speaker: Arc<dyn Speaker>) -> Shell<FakePlatform> {
    Shell::with_services(
        platform,
        configured_settings(),
        None,
        LlmServices {
            client: FakeChat::new(FakeAnswer::Reply("Selected text.")),
            credentials: Box::new(FakeCredentials::default()),
            api_key: Some("sk-test".to_string()),
        },
        SpeechServices { speaker },
    )
}

fn open_popup_via_selection_mode(shell: &mut Shell<FakePlatform>) {
    let point = shell.platform().cursor;
    shell.handle(ShellEvent::SelectionModeHotkey);
    shell.platform_mut().release = Some(point);
    shell.poll();
}

fn open_action_result(shell: &mut Shell<FakePlatform>) {
    open_popup_via_selection_mode(shell);
    shell.handle(ShellEvent::PopupAction(1));
    poll_until(shell, |platform| {
        platform.result_text.as_deref() != Some("Waiting for the endpoint...")
    });
}

fn selected_text_platform() -> FakePlatform {
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Read me.".to_string());
    platform.target = Some(Target(3));
    platform.still_there = true;
    platform
}

#[test]
fn listen_in_the_result_window_speaks_the_result_and_reports_when_done() {
    let speaker = FakeSpeaker::speaking();
    let recorded = Arc::clone(&speaker.spoken);
    let mut shell = shell_with_speaker_on(selected_text_platform(), speaker);

    open_action_result(&mut shell);
    shell.handle(ShellEvent::ResultListen);
    poll_until(&mut shell, |platform| {
        platform.result_status != "Reading aloud..."
    });

    assert_eq!(
        recorded.lock().expect("spoken").as_slice(),
        ["Selected text."]
    );
    assert_eq!(shell.platform().result_status, "Finished reading aloud.");
}

#[test]
fn listen_with_every_provider_unavailable_shows_a_notice_naming_them() {
    let speaker: Arc<dyn Speaker> = Arc::new(SpeechEngine::new(vec![
        (
            ProviderKind::Sapi,
            Arc::new(UnavailableBackend("no voices are installed")),
        ),
        (
            ProviderKind::Online,
            Arc::new(UnavailableBackend("the service did not answer")),
        ),
    ]));
    let mut shell = shell_with_speaker_on(selected_text_platform(), speaker);

    open_action_result(&mut shell);
    shell.handle(ShellEvent::ResultListen);
    poll_until(&mut shell, |platform| {
        platform.result_status != "Reading aloud..."
    });

    let notice = &shell.platform().result_status;
    assert!(notice.contains("Speech is unavailable"), "{notice}");
    assert!(notice.contains("Microsoft SAPI"), "{notice}");
    assert!(notice.contains("Online (Edge)"), "{notice}");
}

#[test]
fn settings_lists_the_active_provider_voices_and_the_selected_one() {
    let speaker = Arc::new(FakeSpeaker {
        spoken: Arc::new(Mutex::new(Vec::new())),
        failure: None,
        voices: vec![
            Voice {
                id: "sapi-id".to_string(),
                name: "Microsoft Zira Desktop".to_string(),
            },
            Voice {
                id: "online-id".to_string(),
                name: "Microsoft Elvira Online (Natural)".to_string(),
            },
        ],
    });
    let speaker: Arc<dyn Speaker> = speaker;
    let mut shell = shell_with_speaker_on(FakePlatform::new(), speaker);

    shell.handle(ShellEvent::Settings);
    poll_until(&mut shell, |platform| !platform.speech_voices.is_empty());

    assert_eq!(
        shell.platform().speech_voices,
        [
            "Microsoft Zira Desktop",
            "Microsoft Elvira Online (Natural)"
        ]
    );
    assert_eq!(
        shell.platform().speech_selected,
        None,
        "no stored voice is saved until the user picks one"
    );

    shell.handle(ShellEvent::SpeechVoiceSelected(1));
    assert_eq!(shell.settings().speech.sapi_voice, "online-id");

    shell.handle(ShellEvent::SpeechProviderSelected(1));
    assert_eq!(shell.settings().speech.provider, ProviderKind::Online);
}

#[test]
fn switching_back_to_a_cached_provider_drops_the_other_providers_fetch() {
    let speaker: Arc<dyn Speaker> = Arc::new(ProviderSpeaker);
    let mut shell = shell_with_speaker_on(FakePlatform::new(), speaker);

    shell.handle(ShellEvent::Settings);
    poll_until(&mut shell, |platform| !platform.speech_voices.is_empty());
    assert_eq!(shell.platform().speech_voices, ["System voice"]);

    shell.handle(ShellEvent::SpeechProviderSelected(1));
    shell.handle(ShellEvent::SpeechProviderSelected(0));
    for _ in 0..50 {
        shell.poll();
        std::thread::sleep(Duration::from_millis(2));
    }

    assert_eq!(
        shell.platform().speech_voices,
        ["System voice"],
        "the in-flight Online reply must not overwrite the cached System list"
    );
}

#[test]
fn the_capture_hotkey_grabs_the_screen_and_clears_the_bar_and_popup() {
    let mut platform = FakePlatform::new();
    platform.bar_visible = true;
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::CaptureHotkey);

    assert!(
        !shell.platform().bar_visible,
        "the Bar steps out of the way"
    );
    assert!(shell.platform().capture_started);
    assert!(!shell.platform().popup_visible);
    assert!(
        !shell.selection_mode(),
        "Selection mode waits for the Capture surface"
    );
}

#[test]
fn a_screen_that_cannot_be_captured_reports_its_failure() {
    let mut platform = FakePlatform::new();
    platform.capture_available = false;
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::CaptureHotkey);

    assert!(shell.platform().result_visible);
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("The screen could not be captured.")
    );
}

#[test]
fn a_finished_capture_opens_the_popup_with_listen_enabled() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 12, y: 34 },
    });

    assert!(shell.platform().popup_visible);
    assert_eq!(
        shell.platform().popup_actions,
        ["OCR", "Translate", "Copy image", "Listen"]
    );
    assert_eq!(
        shell.platform().popup_enabled,
        [true, true, true, true],
        "Listen is available once speech exists"
    );
    assert_eq!(shell.platform().popup_point, Some(Point { x: 12, y: 34 }));
}

#[test]
fn ocr_reads_the_capture_on_a_background_thread_and_shows_the_text() {
    let ocr = FakeOcr::new("Captured line one.\nCaptured line two.");
    let mut shell = Shell::new(FakePlatform::new()).with_ocr_engine(ocr.clone());
    let capture = sample_capture();

    shell.handle(ShellEvent::CaptureDelimited {
        capture: capture.clone(),
        at: Point { x: 10, y: 10 },
    });
    shell.handle(ShellEvent::PopupAction(0));

    assert!(
        !shell.platform().popup_visible,
        "the Popup closes on the action"
    );
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Reading the Capture...")
    );
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Reading the Capture...")
    });

    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Captured line one.\nCaptured line two.")
    );
    assert!(
        !shell.platform().result_can_replace,
        "a Capture result has no Replace"
    );
    let calls = ocr.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].0,
        OcrModel::Small,
        "the bundled model is the default"
    );
    assert_eq!(calls[0].1, capture, "the exact crop reaches OCR");
}

#[test]
fn listen_on_a_capture_reads_it_with_ocr_then_speaks_the_text() {
    let ocr = FakeOcr::new("Captured line one.\nCaptured line two.");
    let speaker = FakeSpeaker::speaking();
    let recorded = Arc::clone(&speaker.spoken);
    let mut shell = shell_with_capture_speaker(ocr.clone(), speaker);

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(3));
    poll_until(&mut shell, |_| !recorded.lock().expect("spoken").is_empty());

    assert!(
        !shell.platform().result_visible,
        "a successful Listen needs no result window"
    );
    assert_eq!(
        recorded.lock().expect("spoken").as_slice(),
        ["Captured line one.\nCaptured line two."]
    );
    assert_eq!(ocr.calls().len(), 1, "the Capture is read once");
}

#[test]
fn listen_after_ocr_speaks_the_cached_text_without_reading_the_capture_again() {
    let ocr = FakeOcr::new("Cached Capture text.");
    let speaker = FakeSpeaker::speaking();
    let recorded = Arc::clone(&speaker.spoken);
    let mut shell = shell_with_capture_speaker(ocr.clone(), speaker);
    let capture = sample_capture();

    shell.handle(ShellEvent::CaptureDelimited {
        capture: capture.clone(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(0));
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Cached Capture text.")
    });

    shell.handle(ShellEvent::CaptureDelimited {
        capture,
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(3));
    poll_until(&mut shell, |_| !recorded.lock().expect("spoken").is_empty());

    assert_eq!(
        recorded.lock().expect("spoken").as_slice(),
        ["Cached Capture text."]
    );
    assert_eq!(
        ocr.calls().len(),
        1,
        "Listen reuses the text OCR already returned"
    );
}

#[test]
fn listen_with_no_text_in_the_capture_shows_the_notice_and_says_nothing() {
    let ocr = FakeOcr::new("");
    let speaker = FakeSpeaker::speaking();
    let recorded = Arc::clone(&speaker.spoken);
    let mut shell = shell_with_capture_speaker(ocr, speaker);

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(3));
    poll_until(&mut shell, |platform| platform.result_text.is_some());

    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("No text was found in the Capture.")
    );
    assert!(shell.platform().result_visible);
    assert!(
        recorded.lock().expect("spoken").is_empty(),
        "nothing is read aloud when OCR found no text"
    );
}

#[test]
fn listen_when_ocr_fails_shows_the_notice_and_says_nothing() {
    let ocr = FakeOcr::failing(OcrError::Engine("the models are missing".to_string()));
    let speaker = FakeSpeaker::speaking();
    let recorded = Arc::clone(&speaker.spoken);
    let mut shell = shell_with_capture_speaker(ocr, speaker);

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(3));
    poll_until(&mut shell, |platform| platform.result_text.is_some());

    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("OCR could not read the Capture: the models are missing")
    );
    assert!(shell.platform().result_visible);
    assert!(
        recorded.lock().expect("spoken").is_empty(),
        "nothing is read aloud when OCR failed"
    );
}

#[test]
fn a_capture_listen_whose_speech_fails_shows_the_notice() {
    let ocr = FakeOcr::new("Cannot be spoken.");
    let speaker = Arc::new(FakeSpeaker {
        spoken: Arc::new(Mutex::new(Vec::new())),
        failure: Some("Speech is unavailable: no provider could speak.".to_string()),
        voices: Vec::new(),
    });
    let mut shell = shell_with_capture_speaker(ocr, speaker);

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(3));
    poll_until(&mut shell, |platform| platform.result_text.is_some());

    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Speech is unavailable: no provider could speak.")
    );
    assert!(
        shell.platform().result_visible,
        "the notice must be visible"
    );
}

#[test]
fn translate_reads_the_capture_then_uses_the_llm_action() {
    let ocr = FakeOcr::new("Hola desde la Capture.");
    let chat = FakeChat::new(FakeAnswer::Reply("Hello from the Capture."));
    let mut shell = shell_with_llm(chat.clone(), Some("sk-test"), FakeCredentials::default())
        .with_ocr_engine(ocr.clone());

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(1));

    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Reading the Capture, then translating...")
    );
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Reading the Capture, then translating...")
    });

    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("Hello from the Capture.")
    );
    let calls = chat.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].2,
        "Translate the following text into English. Reply with the translation only.\n\nHola desde la Capture."
    );
}

#[test]
fn translate_without_a_key_explains_before_reading_the_capture() {
    let ocr = FakeOcr::new("unused");
    let chat = FakeChat::new(FakeAnswer::Reply("ignored"));
    let mut shell =
        shell_with_llm(chat.clone(), None, FakeCredentials::default()).with_ocr_engine(ocr.clone());

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(1));

    let notice = shell.platform().result_text.clone().expect("notice");
    assert!(notice.contains("API key"), "{notice}");
    assert!(!shell.platform().result_can_replace);
    assert!(ocr.calls().is_empty(), "nothing is read without a key");
    assert!(chat.calls().is_empty());
}

#[test]
fn an_empty_capture_says_no_text_was_found() {
    let ocr = FakeOcr::failing(OcrError::NoText);
    let mut shell = Shell::new(FakePlatform::new()).with_ocr_engine(ocr);

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(0));
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Reading the Capture...")
    });

    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("No text was found in the Capture.")
    );
}

#[test]
fn copy_image_puts_the_delimited_capture_on_the_clipboard() {
    let mut shell = Shell::new(FakePlatform::new());
    let capture = sample_capture();

    shell.handle(ShellEvent::CaptureDelimited {
        capture: capture.clone(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(2));

    assert!(!shell.platform().popup_visible);
    assert_eq!(shell.platform().copied_images, [capture]);
    assert!(
        !shell.platform().result_visible,
        "no Result window for an image copy"
    );
}

#[test]
fn a_clipboard_that_refuses_the_image_says_so() {
    let mut platform = FakePlatform::new();
    platform.image_copy_works = false;
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::PopupAction(2));

    assert!(shell.platform().result_visible);
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("The Capture could not be copied.")
    );
}

#[test]
fn escape_closes_the_capture_popup() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    assert!(shell.platform().popup_visible);

    shell.handle(ShellEvent::Escape);

    assert!(!shell.platform().popup_visible);
}

#[test]
fn settings_opens_with_the_bundled_ocr_model_selected() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::Settings);

    assert!(shell.platform().settings_visible);
    let (models, status) = shell.platform().ocr_shown.last().expect("models shown");
    assert_eq!(models.active, OcrModel::Small);
    assert!(!models.tiny && !models.medium);
    assert_eq!(status, "");
}

#[test]
fn downloading_tiny_verifies_it_and_marks_it_available_without_switching() {
    let ocr = FakeOcr::new("unused");
    let mut shell = Shell::new(FakePlatform::new()).with_ocr_engine(ocr.clone());

    shell.handle(ShellEvent::OcrDownload(OcrModel::Tiny));

    poll_until(&mut shell, |platform| {
        platform.last_ocr_status().contains("verified")
    });
    assert_eq!(ocr.downloads(), [OcrModel::Tiny]);
    assert!(shell.models().tiny);
    assert_eq!(
        shell.models().active,
        OcrModel::Small,
        "a download does not switch by itself"
    );
    assert_eq!(
        shell.platform().last_ocr_status(),
        "The tiny model is downloaded and verified."
    );
}

#[test]
fn a_failed_download_keeps_the_bundled_model_and_explains_why() {
    let ocr = FakeOcr::with_download_failure(
        "The medium model could not be downloaded or verified: network unreachable.",
    );
    let mut shell = Shell::new(FakePlatform::new()).with_ocr_engine(ocr.clone());

    shell.handle(ShellEvent::OcrDownload(OcrModel::Medium));

    poll_until(&mut shell, |platform| {
        platform
            .last_ocr_status()
            .contains("could not be downloaded")
    });
    assert!(!shell.models().medium);
    assert_eq!(shell.models().active, OcrModel::Small);
}

#[test]
fn a_downloaded_model_becomes_active_without_a_reinstall() {
    let mut shell = Shell::new(FakePlatform::new()).with_models(Models {
        active: OcrModel::Small,
        tiny: true,
        medium: false,
    });

    shell.handle(ShellEvent::OcrModelChanged(OcrModel::Tiny));

    assert_eq!(shell.models().active, OcrModel::Tiny);
    assert_eq!(shell.settings().ocr_model, OcrModel::Tiny);
    assert_eq!(
        shell.platform().last_ocr_status(),
        "The tiny model is now active."
    );
}

#[test]
fn switching_to_a_missing_model_is_refused_and_keeps_small() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::OcrModelChanged(OcrModel::Medium));

    assert_eq!(shell.models().active, OcrModel::Small);
    assert_eq!(shell.settings().ocr_model, OcrModel::Small);
    assert_eq!(
        shell.platform().last_ocr_status(),
        "Download the medium model in Settings before switching to it."
    );
}

fn action_shell(
    platform: FakePlatform,
    chat: Arc<FakeChat>,
    settings_path: std::path::PathBuf,
) -> Shell<FakePlatform> {
    Shell::with_llm(
        platform,
        configured_settings(),
        Some(settings_path),
        LlmServices {
            client: chat,
            credentials: Box::new(FakeCredentials::default()),
            api_key: Some("sk-test".to_string()),
        },
    )
}

fn action_temp_folder(name: &str) -> std::path::PathBuf {
    let folder =
        std::env::temp_dir().join(format!("toolkit-e2e-actions-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn an_uploaded_svg_is_accepted_and_an_invalid_file_is_rejected_with_a_message() {
    let folder = action_temp_folder("svg");
    let settings_path = folder.join("settings.conf");
    let icon_path = folder.join("custom-icon.svg");
    std::fs::write(
        &icon_path,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M2 12h20" stroke="#000" stroke-width="2"/></svg>"##,
    )
    .unwrap();
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Selected.".to_string());
    platform.picked_svg = Some(icon_path.clone());
    let mut shell = action_shell(
        platform,
        FakeChat::new(FakeAnswer::Reply("done")),
        settings_path.clone(),
    );
    let actions_path = folder.join("actions.tsv");

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::NewAction);
    shell.handle(ShellEvent::ActionSvgUpload);

    assert_eq!(
        shell.platform().action_editor_step,
        Some(toolkit::actions::EditorStep::WriteInstruction)
    );
    assert_eq!(
        shell.platform().action_editor_icon,
        Some(toolkit::actions::ActionIcon::Svg(icon_path.clone()))
    );

    shell.handle(ShellEvent::ActionCreated {
        name: "Line".to_string(),
        instruction: "Explain the following text.".to_string(),
    });
    assert!(shell.platform().popup_visible);
    assert_eq!(
        shell.platform().popup_actions.last().map(String::as_str),
        Some("Line")
    );
    let text = std::fs::read_to_string(&actions_path).expect("actions file");
    assert!(
        text.contains(&format!("svg:{}\tLine", icon_path.to_string_lossy())),
        "{text}"
    );

    let invalid_path = folder.join("broken.svg");
    std::fs::write(&invalid_path, "not an svg").unwrap();
    shell.handle(ShellEvent::NewAction);
    shell.platform_mut().picked_svg = Some(invalid_path);
    shell.handle(ShellEvent::ActionSvgUpload);

    assert!(
        shell.platform().action_editor_visible,
        "an invalid file keeps the editor open"
    );
    assert_eq!(
        shell.platform().action_editor_step,
        Some(toolkit::actions::EditorStep::ChooseIcon),
        "an invalid file never advances to step 2"
    );
    let error = shell
        .platform()
        .action_editor_errors
        .last()
        .expect("a clear rejection message");
    assert!(error.to_lowercase().contains("svg"), "{error}");
    assert_eq!(
        std::fs::read_to_string(&actions_path)
            .expect("actions file")
            .lines()
            .count(),
        4,
        "the invalid file created nothing"
    );

    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn creating_an_action_from_the_popup_takes_two_steps_and_it_appears_in_the_popup() {
    let folder = action_temp_folder("create");
    let settings_path = folder.join("settings.conf");
    let actions_path = folder.join("actions.tsv");
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Selected.".to_string());
    let mut shell = action_shell(
        platform,
        FakeChat::new(FakeAnswer::Reply("done")),
        settings_path,
    );

    assert!(actions_path.exists(), "the first run seeds the Actions");
    let seeded = std::fs::read_to_string(&actions_path).expect("actions file");
    assert!(seeded.contains("Listen"), "{seeded}");
    assert!(seeded.contains("Summarize"), "{seeded}");
    assert!(seeded.contains("Translate"), "{seeded}");

    open_popup_via_selection_mode(&mut shell);
    assert_eq!(
        shell.platform().popup_actions,
        ["Listen", "Summarize", "Translate"]
    );

    shell.handle(ShellEvent::NewAction);

    assert!(
        !shell.platform().popup_visible,
        "the editor replaces the Popup"
    );
    assert!(shell.platform().action_editor_visible);
    assert_eq!(
        shell.platform().action_editor_step,
        Some(toolkit::actions::EditorStep::ChooseIcon),
        "step 1 is the icon choice"
    );

    shell.handle(ShellEvent::ActionIconChosen("sparkles".to_string()));

    assert_eq!(
        shell.platform().action_editor_step,
        Some(toolkit::actions::EditorStep::WriteInstruction),
        "step 2 writes the instruction"
    );
    assert_eq!(
        shell.platform().action_editor_icon,
        Some(toolkit::actions::ActionIcon::Builtin(
            "sparkles".to_string()
        ))
    );

    shell.handle(ShellEvent::ActionCreated {
        name: "Rewrite".to_string(),
        instruction: "Rewrite the following text formally.".to_string(),
    });

    assert!(!shell.platform().action_editor_visible);
    assert!(
        shell.platform().popup_visible,
        "the Popup reopens so the new Action can be used"
    );
    assert_eq!(
        shell.platform().popup_actions,
        ["Listen", "Summarize", "Translate", "Rewrite"]
    );
    let text = std::fs::read_to_string(&actions_path).expect("actions file");
    assert!(
        text.contains("llm\tbuiltin:sparkles\tRewrite\tRewrite the following text formally."),
        "{text}"
    );

    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn editing_and_deleting_actions_in_settings_applies_immediately_and_survives_restart() {
    let folder = action_temp_folder("edit-delete");
    let settings_path = folder.join("settings.conf");
    let actions_path = folder.join("actions.tsv");
    let chat = FakeChat::new(FakeAnswer::Reply("One sentence."));
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("A selected paragraph.".to_string());
    let mut shell = action_shell(platform, chat.clone(), settings_path.clone());

    shell.handle(ShellEvent::Settings);
    assert_eq!(
        shell.platform().actions_shown,
        toolkit::actions::shipped_actions()
    );

    shell.handle(ShellEvent::ActionInstructionEdited {
        index: 1,
        instruction: "Summarize in one sentence.".to_string(),
    });
    let text = std::fs::read_to_string(&actions_path).expect("actions file");
    assert!(text.contains("Summarize in one sentence."), "{text}");

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() != Some("Waiting for the endpoint...")
    });
    let calls = chat.calls();
    assert!(
        calls
            .last()
            .expect("a call")
            .2
            .contains("Summarize in one sentence."),
        "the edited instruction is used without a restart: {:?}",
        calls.last().unwrap().2
    );

    shell.handle(ShellEvent::ActionRemoved(0));

    let shown = &shell.platform().actions_shown;
    assert_eq!(
        shown.len(),
        2,
        "a built-in Action is removable like a user Action"
    );
    assert_eq!(shown[0].name, "Summarize");
    assert_eq!(shown[0].instruction, "Summarize in one sentence.");
    assert_eq!(shown[1].name, "Translate");
    let text = std::fs::read_to_string(&actions_path).expect("actions file");
    assert!(
        !text.contains("Listen"),
        "the deletion is persisted: {text}"
    );
    assert!(text.contains("Summarize in one sentence."), "{text}");

    open_popup_via_selection_mode(&mut shell);
    assert_eq!(shell.platform().popup_actions, ["Summarize", "Translate"]);

    let mut restarted_platform = FakePlatform::new();
    restarted_platform.uia = UiaRead::Text("Selected.".to_string());
    let mut restarted = action_shell(
        restarted_platform,
        FakeChat::new(FakeAnswer::Reply("Still edited.")),
        settings_path,
    );
    open_popup_via_selection_mode(&mut restarted);
    assert_eq!(
        restarted.platform().popup_actions,
        ["Summarize", "Translate"],
        "the edited and pruned list survives a restart"
    );

    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn opening_settings_dismisses_the_popup_so_action_lists_cannot_go_stale() {
    let folder = action_temp_folder("settings-dismiss");
    let settings_path = folder.join("settings.conf");
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Selected.".to_string());
    let mut shell = action_shell(
        platform,
        FakeChat::new(FakeAnswer::Reply("done")),
        settings_path,
    );

    open_popup_via_selection_mode(&mut shell);
    assert!(shell.platform().popup_visible);

    shell.handle(ShellEvent::Settings);
    assert!(
        !shell.platform().popup_visible,
        "Settings and the Popup are separate surfaces"
    );

    shell.handle(ShellEvent::ActionRemoved(0));
    assert!(
        !shell.platform().popup_visible,
        "removing an Action never re-opens a stale Popup"
    );
    assert_eq!(shell.platform().actions_shown.len(), 2);

    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn listen_superseding_an_llm_action_closes_the_waiting_result() {
    let chat = FakeChat::new(FakeAnswer::Reply("late answer"));
    let speaker = FakeSpeaker::speaking();
    let mut shell = Shell::with_services(
        selected_text_platform(),
        configured_settings(),
        None,
        LlmServices {
            client: chat.clone(),
            credentials: Box::new(FakeCredentials::default()),
            api_key: Some("sk-test".to_string()),
        },
        SpeechServices { speaker },
    );

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(1));
    assert!(
        shell.platform().result_visible,
        "the LLM action shows its waiting result"
    );

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(0));
    assert!(
        !shell.platform().result_visible,
        "Listen closes the superseded waiting window"
    );

    for _ in 0..50 {
        shell.poll();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        !shell.platform().result_visible,
        "the late LLM reply stays dropped"
    );
}

#[test]
fn listen_on_selected_text_speaks_it_and_never_calls_the_llm() {
    let chat = FakeChat::new(FakeAnswer::Reply("never sent"));
    let speaker = FakeSpeaker::speaking();
    let recorded = Arc::clone(&speaker.spoken);
    let mut shell = Shell::with_services(
        selected_text_platform(),
        configured_settings(),
        None,
        LlmServices {
            client: chat.clone(),
            credentials: Box::new(FakeCredentials::default()),
            api_key: Some("sk-test".to_string()),
        },
        SpeechServices { speaker },
    );

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(0));
    poll_until(&mut shell, |_| !recorded.lock().expect("spoken").is_empty());

    assert!(
        !shell.platform().popup_visible,
        "the Popup closes on Listen"
    );
    assert!(
        !shell.platform().result_visible,
        "successful speech needs no result window"
    );
    assert!(chat.calls().is_empty(), "Listen is not an LLM Action");
    assert_eq!(recorded.lock().expect("spoken").as_slice(), ["Read me."]);
}

#[test]
fn listen_on_selected_text_with_every_provider_unavailable_shows_the_notice() {
    let speaker: Arc<dyn Speaker> = Arc::new(SpeechEngine::new(vec![
        (
            ProviderKind::Sapi,
            Arc::new(UnavailableBackend("no voices are installed")),
        ),
        (
            ProviderKind::Online,
            Arc::new(UnavailableBackend("the service did not answer")),
        ),
    ]));
    let mut shell = shell_with_speaker_on(selected_text_platform(), speaker);

    open_popup_via_selection_mode(&mut shell);
    shell.handle(ShellEvent::PopupAction(0));
    poll_until(&mut shell, |platform| platform.result_text.is_some());

    let notice = shell.platform().result_text.clone().expect("the notice");
    assert!(notice.contains("Speech is unavailable"), "{notice}");
    assert!(notice.contains("Microsoft SAPI"), "{notice}");
    assert!(notice.contains("Online (Edge)"), "{notice}");
    assert!(
        shell.platform().result_visible,
        "the notice must be visible, never silent"
    );
}

#[test]
fn dragging_over_selectable_text_shows_the_loupe_at_the_cursor() {
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::Text("Some selectable text".to_string());
    platform.dragging = true;
    platform.cursor = Point { x: 240, y: 180 };
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::SelectionModeHotkey);
    shell.poll();

    assert!(
        shell.platform().loupe_visible,
        "the Loupe follows a text drag"
    );
    assert_eq!(
        shell.platform().loupe_positions.last(),
        Some(&Point { x: 240, y: 180 })
    );

    shell.platform_mut().cursor = Point { x: 310, y: 205 };
    shell.poll();

    assert_eq!(
        shell.platform().loupe_positions.last(),
        Some(&Point { x: 310, y: 205 }),
        "the magnified view follows the cursor"
    );
}

#[test]
fn dragging_files_or_in_a_game_shows_no_loupe() {
    let mut platform = FakePlatform::new();
    platform.uia = UiaRead::NoSelection;
    platform.cursor = Point { x: 240, y: 180 };
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::SelectionModeHotkey);
    shell.poll();
    assert!(
        !shell.platform().loupe_visible,
        "Selection mode armed but no drag yet"
    );

    shell.platform_mut().dragging = true;
    shell.poll();
    assert!(
        !shell.platform().loupe_visible,
        "a file or game drag has no selectable text"
    );
}

#[test]
fn the_loupe_hotkey_toggles_the_loupe_and_escape_turns_it_off() {
    let mut platform = FakePlatform::new();
    platform.cursor = Point { x: 100, y: 200 };
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::LoupeHotkey);
    shell.poll();
    assert!(shell.platform().loupe_visible, "the hotkey turns it on");
    assert_eq!(
        shell.platform().loupe_positions.last(),
        Some(&Point { x: 100, y: 200 })
    );

    shell.handle(ShellEvent::LoupeHotkey);
    assert!(
        !shell.platform().loupe_visible,
        "the same hotkey turns it off"
    );

    shell.handle(ShellEvent::LoupeHotkey);
    shell.poll();
    assert!(shell.platform().loupe_visible);

    shell.platform_mut().escape = true;
    shell.poll();
    assert!(!shell.platform().loupe_visible, "Escape turns it off");
}

#[test]
fn a_suppressed_loupe_shows_once_it_can_without_a_cursor_move() {
    let mut platform = FakePlatform::new();
    platform.cursor = Point { x: 100, y: 200 };
    platform.loupe_suppressed = true;
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::LoupeHotkey);
    shell.poll();
    assert!(
        !shell.platform().loupe_visible,
        "hidden over a toolkit window"
    );

    shell.platform_mut().loupe_suppressed = false;
    shell.poll();
    assert!(
        shell.platform().loupe_visible,
        "shows again with no cursor move once allowed"
    );
}

#[test]
fn picking_a_color_copies_the_pixel_hex_and_hides_the_loupe() {
    let mut platform = FakePlatform::new();
    platform.pixel = (0x12, 0x34, 0x56);
    platform.cursor = Point { x: 500, y: 500 };
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::QueryEdited("c ".to_string()));
    assert_eq!(
        shell.platform().rows[0].title,
        "Pick a color from the screen"
    );
    assert_eq!(shell.platform().rows[0].action, RowAction::PickColor);

    shell.handle(ShellEvent::Activate(0));
    shell.poll();

    assert!(shell.platform().picker, "the color picker is armed");
    assert!(
        shell.platform().loupe_visible,
        "the picker reuses the magnified area"
    );
    assert!(
        shell.platform().loupe_readout,
        "the crosshair readout is shown"
    );
    assert!(!shell.platform().bar_visible, "the Bar closes to pick");

    shell.platform_mut().cursor = Point { x: 501, y: 500 };
    shell.poll();
    assert_eq!(
        shell.platform().loupe_positions.last(),
        Some(&Point { x: 501, y: 500 }),
        "a 1px move still refreshes the readout"
    );

    shell.platform_mut().click = Some(Point { x: 700, y: 420 });
    shell.poll();

    assert_eq!(
        shell.platform().copied,
        ["#123456"],
        "the exact pixel HEX is copied"
    );
    assert!(!shell.platform().loupe_visible);
    assert!(!shell.platform().picker);
}

#[test]
fn copying_text_and_images_lists_them_newest_first_in_clipboard_mode() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.platform_mut().push_clipboard_change(
        ClipboardPayload::Text("first copy\nsecond line".to_string()),
        false,
    );
    shell.platform_mut().push_clipboard_change(
        ClipboardPayload::Image {
            width: 1,
            height: 1,
            bytes: vec![255, 0, 0, 255],
        },
        false,
    );
    shell.poll();

    shell.handle(ShellEvent::QueryEdited("p ".to_string()));

    let rows = &shell.platform().rows;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].title, "Image 1x1");
    assert_eq!(rows[0].action, RowAction::RecopyClipboard(0));
    assert_eq!(
        rows[1].title, "first copy",
        "text previews take the first line"
    );
    assert_eq!(rows[1].action, RowAction::RecopyClipboard(1));
}

#[test]
fn selecting_a_clipboard_entry_recopies_it_without_duplicating() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.platform_mut().loopback_clipboard = true;
    shell
        .platform_mut()
        .push_clipboard_change(ClipboardPayload::Text("one".to_string()), false);
    shell
        .platform_mut()
        .push_clipboard_change(ClipboardPayload::Text("two".to_string()), false);
    shell.poll();
    shell.handle(ShellEvent::QueryEdited("p ".to_string()));

    shell.handle(ShellEvent::Activate(1));
    shell.poll();

    assert_eq!(
        shell.platform().copied,
        ["one"],
        "the entry is copied again"
    );
    shell.handle(ShellEvent::QueryEdited("p ".to_string()));
    let rows = &shell.platform().rows;
    assert_eq!(
        rows.len(),
        2,
        "our own re-copy must not enter the lists twice"
    );
    assert_eq!(
        rows[0].title, "one",
        "the re-copied entry moved to the front"
    );
}

#[test]
fn selecting_an_image_entry_recopies_the_image() {
    let mut shell = Shell::new(FakePlatform::new());
    let rgba = vec![10, 20, 30, 255, 40, 50, 60, 255];
    shell.platform_mut().push_clipboard_change(
        ClipboardPayload::Image {
            width: 2,
            height: 1,
            bytes: rgba.clone(),
        },
        false,
    );
    shell.poll();
    shell.handle(ShellEvent::QueryEdited("p ".to_string()));

    shell.handle(ShellEvent::Activate(0));

    assert_eq!(
        shell.platform().copied_images,
        [Capture {
            width: 2,
            height: 1,
            rgba
        }]
    );
}

#[test]
fn producer_marked_sensitive_content_never_appears() {
    let mut shell = Shell::new(FakePlatform::new());
    shell
        .platform_mut()
        .push_clipboard_change(ClipboardPayload::Text("secret".to_string()), true);
    shell.poll();

    shell.handle(ShellEvent::QueryEdited("p ".to_string()));

    assert_eq!(shell.platform().rows[0].title, "No copies yet");
}

#[test]
fn text_copied_from_a_password_field_is_skipped() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.platform_mut().uia = UiaRead::Password;
    shell
        .platform_mut()
        .push_clipboard_change(ClipboardPayload::Text("hunter2".to_string()), false);
    shell.poll();

    shell.handle(ShellEvent::QueryEdited("p ".to_string()));

    assert_eq!(shell.platform().rows[0].title, "No copies yet");
}

#[test]
fn caps_are_adjustable_from_settings_and_zero_disables_a_list() {
    let mut shell = Shell::new(FakePlatform::new());
    for text in ["one", "two", "three"] {
        shell
            .platform_mut()
            .push_clipboard_change(ClipboardPayload::Text(text.to_string()), false);
    }
    shell.poll();

    shell.handle(ShellEvent::ListsCapsChanged {
        clipboard: "2".to_string(),
        capture: "0".to_string(),
    });
    assert_eq!(shell.settings().clipboard_cap, 2);
    assert_eq!(shell.settings().capture_cap, 0);

    shell.handle(ShellEvent::QueryEdited("p ".to_string()));
    let titles: Vec<&str> = shell
        .platform()
        .rows
        .iter()
        .map(|row| row.title.as_str())
        .collect();
    assert_eq!(titles, ["three", "two"], "the oldest copy was evicted");

    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    shell.handle(ShellEvent::QueryEdited("x ".to_string()));
    assert_eq!(
        shell.platform().rows[0].title,
        "No Captures yet",
        "a zero cap disables the Captures list"
    );

    shell.handle(ShellEvent::ListsCapsChanged {
        clipboard: "junk".to_string(),
        capture: "junk".to_string(),
    });
    assert_eq!(shell.settings().clipboard_cap, 2, "junk keeps the cap");
}

#[test]
fn a_completed_capture_is_listed_and_reopens_its_popup() {
    let mut shell = Shell::new(FakePlatform::new());
    shell.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 10, y: 10 },
    });
    shell.handle(ShellEvent::PopupDismissed);
    shell.handle(ShellEvent::Hotkey);
    shell.handle(ShellEvent::QueryEdited("x ".to_string()));

    let rows = &shell.platform().rows;
    assert_eq!(rows[0].title, "Capture 2x2");
    assert_eq!(rows[0].action, RowAction::ReopenCapture(0));

    shell.handle(ShellEvent::Activate(0));

    assert!(
        !shell.platform().bar_visible,
        "the Bar hands over to the Popup"
    );
    assert!(shell.platform().popup_visible);
    assert_eq!(
        shell.platform().popup_actions,
        toolkit::CAPTURE_ACTIONS
            .map(|name| name.to_string())
            .to_vec(),
        "the reopened Popup offers the Capture actions"
    );

    shell.handle(ShellEvent::PopupAction(2));
    assert_eq!(
        shell.platform().copied_images,
        [sample_capture()],
        "Copy image on the reopened Capture copies the stored image"
    );
}

#[test]
fn restarting_starts_with_empty_lists_because_nothing_is_persisted() {
    let mut first = Shell::new(FakePlatform::new());
    first
        .platform_mut()
        .push_clipboard_change(ClipboardPayload::Text("kept".to_string()), false);
    first.poll();
    first.handle(ShellEvent::CaptureDelimited {
        capture: sample_capture(),
        at: Point { x: 0, y: 0 },
    });
    drop(first);

    let mut restarted = Shell::new(FakePlatform::new());
    restarted.handle(ShellEvent::QueryEdited("p ".to_string()));
    assert_eq!(restarted.platform().rows[0].title, "No copies yet");
    restarted.handle(ShellEvent::QueryEdited("x ".to_string()));
    assert_eq!(restarted.platform().rows[0].title, "No Captures yet");
}

#[test]
fn unavailable_monitoring_shows_a_notice_instead_of_a_dead_list() {
    let mut platform = FakePlatform::new();
    platform.monitoring = false;
    let mut shell = Shell::new(platform);

    shell.handle(ShellEvent::QueryEdited("p ".to_string()));

    assert_eq!(
        shell.platform().rows[0].title,
        "Clipboard monitoring is unavailable"
    );
}
#[test]
fn escape_cancels_color_picking_without_copying() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::QueryEdited("c ".to_string()));
    shell.handle(ShellEvent::Activate(0));
    shell.poll();
    assert!(shell.platform().picker);

    shell.platform_mut().escape = true;
    shell.poll();

    assert!(shell.platform().copied.is_empty(), "Escape copies nothing");
    assert!(!shell.platform().picker);
    assert!(!shell.platform().loupe_visible);
}
#[test]
fn a_portal_capture_image_flows_through_ocr_to_the_result() {
    let image = image::RgbaImage::from_pixel(2, 1, image::Rgba([9, 8, 7, 255]));
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("png");
    let capture = toolkit::linux_portal::capture_from_png(&png).expect("a Capture");
    let ocr = FakeOcr::new("Portal line.");
    let mut shell = Shell::new(FakePlatform::new()).with_ocr_engine(ocr.clone());

    shell.handle(ShellEvent::CaptureDelimited {
        capture: capture.clone(),
        at: Point { x: 0, y: 0 },
    });
    assert_eq!(
        shell.platform().popup_actions,
        ["OCR", "Translate", "Copy image", "Listen"]
    );

    shell.handle(ShellEvent::PopupAction(0));
    poll_until(&mut shell, |platform| {
        platform.result_text.as_deref() == Some("Portal line.")
    });

    assert_eq!(ocr.calls()[0].1, capture, "the portal Capture reaches OCR");
}

#[test]
fn a_portal_notice_is_shown_in_the_result_window() {
    let mut shell = Shell::new(FakePlatform::new());

    shell.handle(ShellEvent::Notice(
        toolkit::linux_portal::unavailable_notice("the Loupe"),
    ));

    assert!(shell.platform().result_visible);
    assert_eq!(
        shell.platform().result_text.as_deref(),
        Some("the Loupe is unavailable on this desktop")
    );
}
