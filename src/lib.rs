slint::include_modules!();

pub mod actions;
pub mod calculator;
pub mod capture;
pub mod colors;
pub mod desktop;
pub mod double_chord;
pub mod emoji;
pub mod hotkeys;
pub mod library;
pub mod linux_autostart;
pub mod linux_instance;
pub mod linux_portal;
pub mod linux_programs;
pub mod lists;
pub mod llm;
pub mod loupe;
pub mod ocr;
pub mod programs;
pub mod routing;
pub mod selection;
pub mod settings;
pub mod speech;
pub mod timer;
#[cfg(windows)]
pub mod win_clipboard;
#[cfg(windows)]
pub mod win_double_chord;
#[cfg(windows)]
pub mod win_selection;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use actions::{Action, ActionIcon, ActionKind, EditorStep};
use capture::Capture;
use hotkeys::{Chord, Hotkeys};
use library::{Favorite, Favorites, Library, LibraryItem};
use llm::{ChatClient, CredentialStore, LlmConfig, LlmError};
use ocr::{Models, OcrEngine, OcrModel};
use routing::{LaunchTarget, Router, Row, RowAction, RowKind};
use selection::{
    ClipboardPayload, CurrentSelection, Point, ScreenRect, SelectionProbe, Target, UiaRead,
};
use settings::{Keywords, Sequences};
use speech::{Speaker, Voice};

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

/// The speech service the shell uses; tests replace the providers.
pub struct SpeechServices {
    pub speaker: Arc<dyn Speaker>,
}

impl SpeechServices {
    /// The real providers: SAPI first on Windows, online Edge voices as fallback.
    pub fn platform(settings_path: Option<&Path>) -> Self {
        Self {
            speaker: Arc::new(speech::SpeechEngine::platform(settings_path)),
        }
    }
}

impl Default for SpeechServices {
    fn default() -> Self {
        Self::platform(None)
    }
}

/// The platform services the resident shell needs; tests replace them with fakes.
pub trait ShellPlatform: SelectionProbe {
    /// Registers the Bar hotkey and the two Popup hotkeys, replacing any
    /// previous registration. Returns the first failure for the log.
    fn register_hotkeys(&mut self, hotkeys: &Hotkeys) -> Result<(), String>;
    /// The shell event a registered hotkey id stands for, if any.
    fn shell_event_for_hotkey(&self, id: u32) -> Option<ShellEvent>;
    /// Installs or replaces the Ctrl+C C Popup sequence: the low-level
    /// keyboard hook while enabled, nothing while disabled.
    fn set_sequences(&mut self, sequences: &Sequences) -> Result<(), String>;
    /// True when the sequence fired since the last poll.
    fn take_sequence_fired(&mut self) -> bool;
    /// Installs or removes the mouse hook that tracks a drag in Selection mode.
    fn set_selection_mode(&mut self, active: bool);
    /// Watches for finished mouse drags so the Popup can appear by itself.
    /// Platforms without a mouse hook keep the default no-op.
    fn set_auto_popup_watch(&mut self, _active: bool) {}
    /// Shows the Popup with these entries near the point; disabled entries
    /// stay visible but cannot fire. New Action shows only for selections.
    /// activate=false keeps keyboard focus in the app being read from:
    /// the automatic Popup never steals it (Escape is polled instead).
    fn show_popup(&mut self, entries: &[PopupItem], new_action: bool, at: Point, activate: bool);
    fn hide_popup(&mut self);
    fn popup_visible(&self) -> bool;
    /// Physical bounds of the Popup window for outside-press dismissal.
    /// None when the platform reports none: a press then never dismisses.
    fn popup_bounds(&self) -> Option<ScreenRect> {
        None
    }
    /// Shows the Action editor at the given step, previewing the chosen icon.
    fn show_action_editor(&mut self, step: EditorStep, icon: Option<&ActionIcon>);
    fn show_action_editor_error(&mut self, text: &str);
    fn hide_action_editor(&mut self);
    fn action_editor_visible(&self) -> bool;
    /// Opens the native file picker; None when the user cancels.
    fn pick_svg_file(&mut self) -> Option<PathBuf>;
    /// Shows the saved Actions in Settings.
    fn show_actions(&mut self, actions: &[Action]);
    /// Shows the Loupe at the point, capturing the screen around the cursor;
    /// false when it stays hidden (cursor over a toolkit window).
    fn show_loupe(&mut self, at: Point, readout: bool) -> bool;
    fn hide_loupe(&mut self);
    /// Arms the left click the color picker reads.
    fn set_picker(&mut self, active: bool);
    fn take_pick_click(&mut self) -> Option<Point>;
    /// The exact screen pixel at the point; never over the toolkit's own windows.
    fn pick_pixel(&self, point: Point) -> Option<(u8, u8, u8)>;
    /// Shows the result window; Replace is visible only when `can_replace`.
    fn show_result(&mut self, text: &str, can_replace: bool);
    /// Shows the result window anchored at the point where the Popup (or
    /// the Direct shortcut chord) fired, clamped on-screen like the
    /// Popup, so the waiting and final texts of one Action share one
    /// spot. The default keeps wherever the platform puts the window.
    fn show_result_at(&mut self, text: &str, can_replace: bool, _at: Point) {
        self.show_result(text, can_replace);
    }
    fn set_result_status(&mut self, text: &str);
    fn hide_result(&mut self);
    fn result_visible(&self) -> bool;
    /// Grabs the virtual screen and shows the full-screen Selection mode
    /// surface; false when the screen could not be captured.
    fn begin_capture(&mut self) -> bool;
    /// Copies the delimited Capture image to the Clipboard.
    fn copy_image(&mut self, capture: &Capture) -> bool;
    /// The next Clipboard change since the last poll, if any. The Windows
    /// adapter drains its listener flag here; 25 ms polling on the Slint
    /// event loop keeps one consumer and coalesces bursts to the latest
    /// content, which is all a list needs.
    fn clipboard_change(&mut self) -> Option<lists::ClipboardObservation> {
        None
    }
    /// The current platform clipboard sequence number, 0 when unknown.
    fn clipboard_sequence(&self) -> u32 {
        0
    }
    /// Whether Clipboard monitoring registered successfully.
    fn clipboard_monitoring(&self) -> bool {
        true
    }
    /// Enables or disables starting at login; Ok(()) where unsupported.
    fn set_autostart(&mut self, _enabled: bool) -> Result<(), String> {
        Ok(())
    }
    /// The platform autostart state, when the platform manages it.
    fn autostart_state(&self) -> Option<bool> {
        None
    }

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
    fn show_favorite_error(&mut self, text: &str);
    fn show_settings(&mut self, settings: &settings::Settings);
    /// Replaces the Speech voice list in Settings; `selected` is a voice name.
    fn show_speech_voices(&mut self, voices: &[String], selected: Option<&str>, status: &str);
    /// Shows a one-line status under the Speech settings.
    fn show_speech_status(&mut self, text: &str);
    /// Shows the saved Favorites in Settings.
    fn show_favorites(&mut self, favorites: &[library::Favorite]);
    fn show_llm_status(&mut self, text: &str);
    /// Updates the OCR section: the active size, the downloaded sizes and a status line.
    fn show_ocr_models(&mut self, models: &Models, status: &str);
    fn hide_settings(&mut self);
    fn settings_visible(&self) -> bool;
    fn work_area(&self) -> WorkArea;
    /// Rescans the platform program inventory; the Bar calls it on every open.
    fn refresh_programs(&mut self) -> Vec<programs::Program>;
    /// The current files in the Downloads folder, partial artifacts included.
    fn download_candidates(&mut self) -> Vec<library::DownloadCandidate>;
    /// Opens a program, file or website through the shell.
    fn open_item(&mut self, target: &LaunchTarget);
    /// The process behind the current foreground window, when Windows exposes it.
    fn foreground_app(&mut self) -> Option<PathBuf>;
    /// True when the foreground window covers its whole monitor
    /// (fullscreen): the selection layer stays silent. Platforms
    /// without detection keep the default false.
    fn foreground_fullscreen(&self) -> bool {
        false
    }
    /// Clears the text in the Bar after an item opens.
    fn clear_query(&mut self);
    fn quit(&mut self);
}

pub enum ShellEvent {
    /// The Bar hotkey fired.
    Hotkey,
    /// The Selection mode hotkey fired.
    SelectionModeHotkey,
    /// The Capture hotkey fired: grab the screen and start Selection mode.
    CaptureHotkey,
    /// The user finished delimiting a Capture; where the Popup opens.
    CaptureDelimited { capture: Capture, at: Point },
    /// The standalone Loupe hotkey fired.
    LoupeHotkey,
    /// The Ctrl+C C sequence fired.
    DoubleChordHotkey,
    /// Escape was pressed inside the Bar or the Popup.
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
    /// The global hotkeys were edited in Settings.
    HotkeysChanged {
        bar: String,
        selection_mode: String,
        capture: String,
        loupe: String,
        double_press: String,
    },
    /// The start-at-login toggle changed in Settings.
    AutostartChanged(bool),
    /// The automatic Popup toggle changed in Settings.
    AutoPopupChanged(bool),
    /// The Popup sequence was enabled, disabled or retimed in Settings.
    SequencesChanged {
        enabled: bool,
        window_ms: i32,
        /// Name of the Action the Direct shortcut runs.
        action: String,
    },
    /// The Clipboard/Capture caps were edited in Settings (raw text fields).
    ListsCapsChanged { clipboard: String, capture: String },
    /// A Favorite was added in Settings.
    FavoriteAdded { name: String, target: String },
    /// A Favorite was removed in Settings.
    FavoriteRemoved(usize),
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
    /// An Action button was pressed in the Popup.
    PopupAction(usize),
    /// New Action was pressed in the Popup.
    NewAction,
    /// A built-in icon was chosen as step 1 of the Action editor.
    ActionIconChosen(String),
    /// Upload SVG was pressed as step 1 of the Action editor.
    ActionSvgUpload,
    /// Back to the icon choice from step 2.
    ActionEditorBack,
    /// The Action editor was closed without creating an Action.
    ActionEditorCancelled,
    /// Step 2 was confirmed.
    ActionCreated { name: String, instruction: String },
    /// An instruction was edited in Settings.
    ActionInstructionEdited { index: usize, instruction: String },
    /// An Action was removed in Settings.
    ActionRemoved(usize),
    /// The Popup was dismissed with Escape or by losing focus.
    PopupDismissed,
    /// The background Action request finished.
    ActionAnswered(Result<String, LlmError>),
    /// A speech provider was chosen in Settings, by its listed index.
    SpeechProviderSelected(usize),
    /// A voice was chosen in Settings, by its listed index.
    SpeechVoiceSelected(usize),
    /// The Settings voice list was requested or should be refreshed.
    SpeechVoicesRequested,
    /// The background Listen request in the result window finished.
    SpeechFinished(Result<(), String>),
    /// The background Listen on the selected text finished.
    SelectionSpeechFinished(Result<(), String>),
    /// The background voice-list request finished.
    SpeechVoicesLoaded(Result<Vec<Voice>, String>),
    /// The background Capture OCR (and optional translation) finished.
    CaptureAnswered(Result<String, String>),
    /// A model download was requested in Settings.
    OcrDownload(OcrModel),
    /// The background model download finished.
    OcrDownloaded {
        model: OcrModel,
        result: Result<(), String>,
    },
    /// The active OCR model was chosen in Settings.
    OcrModelChanged(OcrModel),
    /// Copy was pressed in the result window.
    ResultCopy,
    /// Listen was pressed in the result window.
    ResultListen,
    /// Replace was pressed in the result window.
    ResultReplace,
    /// The result window was closed.
    ResultClosed,
    /// A platform notice shown in the result window.
    Notice(String),
    /// The resident tick: foreground-window tracking and download refreshes.
    Tick,
    /// Quit was requested from the tray.
    Quit,
}

/// Polls at which a keyboard selection must stay unchanged before the
/// Popup opens: the poll runs every 25 ms, so 5 polls settle for ~125 ms,
/// inside the 150 ms budget from the selection settling to the Popup.
const AUTO_SETTLE_POLLS: u32 = 5;

/// A keyboard selection seen unchanged across consecutive polls.
struct AutoCandidate {
    text: String,
    end: Option<Point>,
    seen: u32,
}

#[derive(Clone)]
struct PendingSelection {
    text: String,
    target: Option<Target>,
    point: Point,
}

struct ActionResult {
    answer: String,
    selection: Option<PendingSelection>,
}

/// Resident state machine: the public surface the end-to-end harness drives.
pub struct Shell<P: ShellPlatform> {
    platform: P,
    router: Router,
    settings: settings::Settings,
    settings_path: Option<PathBuf>,
    rows: Vec<Row>,
    library: Rc<RefCell<Library>>,
    query: String,
    last_foreground: Option<PathBuf>,
    timer: Option<crate::timer::Countdown>,
    last_query: String,
    api_key: Option<String>,
    client: Arc<dyn ChatClient>,
    credentials: Box<dyn CredentialStore>,
    pending_ask: Option<PendingResult<Result<String, LlmError>>>,
    pending_test: Option<Receiver<Result<String, LlmError>>>,
    selection_mode: bool,
    loupe_standalone: bool,
    color_picker: bool,
    loupe_probe: Option<Point>,
    loupe_text: bool,
    pending: Option<PendingSelection>,
    auto_candidate: Option<AutoCandidate>,
    /// The selection the automatic Popup currently belongs to; a settled
    /// keyboard candidate equal to it never re-raises the Popup. This
    /// served signature survives unreadable, own-window, and password
    /// readings (and with them Action results and fullscreen) until
    /// a real non-excluded change replaces it or the selection is
    /// genuinely emptied from outside.
    auto_shown: Option<(String, Option<Point>)>,
    /// Set while fullscreen covers the foreground; the first eligible
    /// reading after exit seeds `auto_shown` as the baseline instead
    /// of opening, so a pre-existing selection never pops up on exit.
    auto_baseline_pending: bool,
    /// True while the shown Popup is the automatic, never-focused one:
    /// only then does an outside press dismiss it by polling.
    auto_popup_open: bool,
    /// Escape state recorded when the Popup opened and on each poll
    /// while it is visible: only a press edge after opening dismisses
    /// it, never a tap that landed before it appeared.
    escape_was_down: bool,
    inflight: Option<PendingSelection>,
    actions: Vec<Action>,
    editor_icon: Option<ActionIcon>,
    pending_action: Option<PendingResult<Result<String, LlmError>>>,
    result: Option<ActionResult>,
    speaker: Arc<dyn Speaker>,
    pending_speech: Option<Receiver<Result<(), String>>>,
    pending_selection_speech: Option<PendingResult<Result<(), String>>>,
    /// Bumped when a newer result supersedes Listen, so its late voice
    /// failure cannot overwrite that result.
    selection_speech_generation: u64,
    /// Where the Popup was when Listen started speaking the selection:
    /// a voice failure explains itself there.
    selection_speech_anchor: Option<Point>,
    pending_voices: Option<PendingResult<Result<Vec<Voice>, String>>>,
    /// Monotonic tokens so a slow background answer cannot overwrite a newer
    /// one (or apply after the query it answered for is gone).
    ask_generation: u64,
    action_generation: u64,
    voices_generation: u64,
    capture_ocr_generation: u64,
    voices_fetched_for: Option<speech::ProviderKind>,
    download_refresh_ticks: u32,
    loupe_shown_at: Option<Point>,
    speech_voices: Vec<Voice>,
    ocr: Arc<dyn OcrEngine>,
    models: Models,
    pending_capture: Option<Capture>,
    pending_capture_ocr: Option<PendingCaptureOcr>,
    capture_text: Option<(Capture, String)>,
    pending_download: Option<(OcrModel, Receiver<Result<(), String>>)>,
    lists: Rc<RefCell<lists::StoredLists>>,
    suppress_clipboard_through: u32,
    last_clipboard_sequence: u32,
    /// Text of the last drained Clipboard observation, for the identical
    /// guard behind the Direct shortcut.
    last_clipboard_text: Option<String>,
}

/// A background result tagged with the generation that launched it, so a
/// slow older reply can be discarded instead of overwriting a newer one.
struct PendingResult<T> {
    generation: u64,
    receiver: Receiver<T>,
}

struct PendingCaptureOcr {
    capture: Capture,
    mode: CaptureOcrMode,
    generation: u64,
    receiver: Receiver<Result<String, String>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaptureOcrMode {
    Ocr,
    Translate,
    Listen,
}

/// The Popup captions a finished Capture shows, in action order.
pub const CAPTURE_ACTIONS: [&str; 4] = ["OCR", "Translate", "Copy image", "Listen"];

/// One entry in the Popup, whatever opened it. Selection entries wrap a
/// persisted Action; capture entries are the fixed commands without an
/// instruction of their own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopupItem {
    pub name: String,
    pub kind: PopupKind,
    pub icon: ActionIcon,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupKind {
    Action,
    Ocr,
    Translate,
    CopyImage,
    Listen,
}

impl PopupItem {
    fn from_action(action: &Action) -> Self {
        Self {
            name: action.name.clone(),
            kind: match action.kind {
                ActionKind::Listen => PopupKind::Listen,
                ActionKind::Llm => PopupKind::Action,
            },
            icon: action.icon.clone(),
            enabled: true,
        }
    }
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
        platform: P,
        settings: settings::Settings,
        settings_path: Option<PathBuf>,
        llm: LlmServices,
    ) -> Self {
        let speech = SpeechServices::platform(settings_path.as_deref());
        Self::with_services(platform, settings, settings_path, llm, speech)
    }

    pub fn with_services(
        mut platform: P,
        settings: settings::Settings,
        settings_path: Option<PathBuf>,
        llm: LlmServices,
        speech: SpeechServices,
    ) -> Self {
        if let Err(error) = platform.register_hotkeys(&settings.hotkeys) {
            eprintln!("the global hotkeys are unavailable: {error}");
        }
        let installed = Self::installed_sequences(&settings.sequences, settings.auto_popup_enabled);
        if let Err(error) = platform.set_sequences(&installed) {
            eprintln!("the Popup sequence is unavailable: {error}");
        }
        platform.set_auto_popup_watch(settings.auto_popup_enabled);
        let favorites = settings_path
            .as_deref()
            .map(|path| Favorites::load(&favorites_path(path)))
            .unwrap_or_default();
        let library = Rc::new(RefCell::new(Library::new(favorites)));
        let lists = Rc::new(RefCell::new(lists::StoredLists::new(
            usize::from(settings.clipboard_cap),
            usize::from(settings.capture_cap),
        )));
        lists
            .borrow_mut()
            .set_monitoring(platform.clipboard_monitoring());
        let router =
            Router::with_library(settings.keywords.clone(), library.clone(), lists.clone());
        let actions = settings_path
            .as_deref()
            .map(|path| actions::load_or_seed(&actions_path(path)))
            .unwrap_or_else(actions::shipped_actions);
        Self {
            platform,
            router,
            library,
            settings,
            settings_path,
            rows: Vec::new(),
            query: String::new(),
            last_foreground: None,
            timer: None,
            last_query: String::new(),
            api_key: llm.api_key,
            client: llm.client,
            credentials: llm.credentials,
            pending_ask: None,
            pending_test: None,
            selection_mode: false,
            loupe_standalone: false,
            color_picker: false,
            loupe_probe: None,
            loupe_text: false,
            pending: None,
            auto_candidate: None,
            auto_shown: None,
            auto_baseline_pending: false,
            auto_popup_open: false,
            escape_was_down: false,
            inflight: None,
            actions,
            editor_icon: None,
            pending_action: None,
            result: None,
            speaker: speech.speaker,
            pending_speech: None,
            pending_selection_speech: None,
            selection_speech_generation: 0,
            selection_speech_anchor: None,
            pending_voices: None,
            speech_voices: Vec::new(),
            ocr: Arc::new(ocr::UnavailableOcr),
            models: Models::default(),
            pending_capture: None,
            pending_capture_ocr: None,
            capture_text: None,
            pending_download: None,
            lists,
            suppress_clipboard_through: 0,
            last_clipboard_sequence: 0,
            last_clipboard_text: None,
            ask_generation: 0,
            action_generation: 0,
            voices_generation: 0,
            capture_ocr_generation: 0,
            voices_fetched_for: None,
            download_refresh_ticks: 0,
            loupe_shown_at: None,
        }
    }

    /// Replaces the OCR engine; main wires the oar-ocr one, tests a fake.
    pub fn with_ocr_engine(mut self, engine: Arc<dyn OcrEngine>) -> Self {
        self.ocr = engine;
        self
    }

    /// Replaces the detected model availability; main reads the user cache.
    pub fn with_models(mut self, models: Models) -> Self {
        self.models = models;
        self
    }

    pub fn handle(&mut self, event: ShellEvent) {
        match event {
            ShellEvent::Hotkey => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                } else {
                    self.query.clear();
                    self.last_query.clear();
                    self.platform.clear_query();
                    self.platform.show_bar();
                    let (width, _) = self.platform.bar_size();
                    let position = top_center_position(self.platform.work_area(), width);
                    self.platform.move_bar(position);
                    self.refresh_programs();
                    self.refresh_downloads();
                    self.display_current();
                }
            }
            ShellEvent::SelectionModeHotkey => {
                if self.platform.popup_visible() {
                    self.dismiss_popup();
                    return;
                }
                self.selection_mode = !self.selection_mode;
                self.platform.set_selection_mode(self.selection_mode);
            }
            ShellEvent::DoubleChordHotkey => {
                self.run_direct_shortcut(self.last_clipboard_text.clone())
            }
            ShellEvent::CaptureHotkey => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                }
                self.dismiss_popup();
                self.exit_selection_mode();
                self.pending_capture_ocr = None;
                if !self.platform.begin_capture() {
                    self.result = Some(ActionResult {
                        answer: "The screen could not be captured.".to_string(),
                        selection: None,
                    });
                    self.platform.set_result_status("");
                    self.platform
                        .show_result("The screen could not be captured.", false);
                }
            }
            ShellEvent::CaptureDelimited { capture, at } => {
                self.lists.borrow_mut().record_capture(&capture);
                self.pending = None;
                if self
                    .capture_text
                    .as_ref()
                    .is_some_and(|(cached, _)| cached != &capture)
                {
                    self.capture_text = None;
                }
                self.pending_capture = Some(capture);
                let entries = self.capture_popup_entries();
                self.auto_popup_open = false;
                self.platform.show_popup(&entries, false, at, true);
            }
            ShellEvent::LoupeHotkey => self.toggle_standalone_loupe(),
            ShellEvent::Escape => {
                if self.color_picker {
                    self.stop_color_picker();
                } else if self.loupe_standalone {
                    self.set_standalone_loupe(false);
                }
                if self.platform.popup_visible() {
                    self.dismiss_popup();
                } else if self.platform.bar_visible() {
                    self.platform.hide_bar();
                }
                self.exit_selection_mode();
            }
            ShellEvent::FocusLost => {
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                }
            }
            ShellEvent::Settings => {
                if self.platform.popup_visible() {
                    self.dismiss_popup();
                }
                if self.platform.bar_visible() {
                    self.platform.hide_bar();
                }
                self.platform.show_settings(&self.settings);
                self.show_favorites();
                self.platform.show_actions(&self.actions);
                self.request_speech_voices(false);
                self.show_ocr_models("");
            }
            ShellEvent::SettingsClosed => self.platform.hide_settings(),
            ShellEvent::QueryEdited(text) => {
                self.query = text;
                // An answer for the previous query must not replace these rows.
                self.ask_generation = self.ask_generation.wrapping_add(1);
                self.last_query = self.query.trim().to_string();
                self.display_current();
            }
            ShellEvent::Activate(index) => {
                if let Some(row) = self.rows.get(index) {
                    match &row.action {
                        RowAction::Copy(text) => self.platform.copy_text(text),
                        RowAction::Open(target) => {
                            let item = LibraryItem {
                                kind: row.kind,
                                title: row.title.clone(),
                                subtitle: row.subtitle.clone(),
                                target: target.clone(),
                                icon: row.icon.clone(),
                            };
                            self.library.borrow_mut().record(item);
                            self.platform.open_item(target);
                            self.platform.hide_bar();
                            self.query.clear();
                            self.platform.clear_query();
                        }
                        RowAction::Insert(text) => {
                            if self.platform.insert_text(text) {
                                // Long inserts paste through the Clipboard;
                                // suppress our own writes so neither the
                                // inserted text nor the restored prior text
                                // enters the Clipboard list.
                                self.suppress_own_clipboard_write();
                            } else {
                                self.platform.copy_text(text);
                            }
                        }
                        RowAction::StartTimer(seconds) => {
                            if let Some(countdown) =
                                crate::timer::Countdown::new(Instant::now(), *seconds)
                            {
                                self.timer = Some(countdown);
                            }
                        }
                        RowAction::PickColor => self.start_color_picker(),
                        RowAction::RecopyClipboard(index) => self.recopy_clipboard(*index),
                        RowAction::ReopenCapture(index) => self.reopen_capture(*index),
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
                self.save_settings();
            }
            ShellEvent::HotkeysChanged {
                bar,
                selection_mode,
                capture,
                loupe,
                double_press,
            } => {
                let (
                    Some(bar),
                    Some(selection_mode),
                    Some(capture),
                    Some(loupe),
                    Some(double_press),
                ) = (
                    Chord::parse(&bar),
                    Chord::parse(&selection_mode),
                    Chord::parse(&capture),
                    Chord::parse(&loupe),
                    Chord::parse(&double_press),
                )
                else {
                    eprintln!("ignored hotkey chords that are not supported");
                    return;
                };
                let hotkeys = Hotkeys {
                    bar,
                    selection_mode,
                    capture,
                    loupe,
                    double_press,
                };
                let previous = self.settings.hotkeys.clone();
                if let Err(error) = self.platform.register_hotkeys(&hotkeys) {
                    eprintln!("could not register the hotkeys: {error}");
                    if let Err(restore) = self.platform.register_hotkeys(&previous) {
                        eprintln!("could not restore the previous hotkeys: {restore}");
                    }
                    return;
                }
                self.settings.hotkeys = hotkeys;
                self.save_settings();
            }
            ShellEvent::SequencesChanged {
                enabled,
                window_ms,
                action,
            } => {
                let action = action.trim().to_string();
                let sequences = Sequences {
                    enabled,
                    window_ms: window_ms.clamp(
                        i32::from(Sequences::MIN_WINDOW_MS),
                        i32::from(Sequences::MAX_WINDOW_MS),
                    ) as u16,
                    direct_action: if action.is_empty() {
                        self.settings.sequences.direct_action.clone()
                    } else {
                        action
                    },
                    ..self.settings.sequences.clone()
                };
                let previous = self.settings.sequences.clone();
                let installed =
                    Self::installed_sequences(&sequences, self.settings.auto_popup_enabled);
                if let Err(error) = self.platform.set_sequences(&installed) {
                    eprintln!("could not install the Popup sequence: {error}");
                    let restored =
                        Self::installed_sequences(&previous, self.settings.auto_popup_enabled);
                    if let Err(restore) = self.platform.set_sequences(&restored) {
                        eprintln!("could not restore the previous Popup sequence: {restore}");
                    }
                    return;
                }
                self.settings.sequences = sequences;
                self.save_settings();
            }
            ShellEvent::AutoPopupChanged(enabled) => {
                self.settings.auto_popup_enabled = enabled;
                self.platform.set_auto_popup_watch(enabled);
                let installed = Self::installed_sequences(&self.settings.sequences, enabled);
                if let Err(error) = self.platform.set_sequences(&installed) {
                    eprintln!("could not install the Popup sequence: {error}");
                }
                self.save_settings();
            }
            ShellEvent::AutostartChanged(enabled) => match self.platform.set_autostart(enabled) {
                Ok(()) => {
                    self.settings.autostart_enabled = enabled;
                    self.save_settings();
                }
                Err(error) => {
                    self.handle(ShellEvent::Notice(format!(
                        "Starting at login could not be updated: {error}"
                    )));
                }
            },
            ShellEvent::ListsCapsChanged { clipboard, capture } => {
                self.settings.clipboard_cap =
                    settings::Settings::cap_from(&clipboard, self.settings.clipboard_cap);
                self.settings.capture_cap =
                    settings::Settings::cap_from(&capture, self.settings.capture_cap);
                self.lists.borrow_mut().set_caps(
                    usize::from(self.settings.clipboard_cap),
                    usize::from(self.settings.capture_cap),
                );
                self.save_settings();
                if self.platform.bar_visible() && self.query_in_lists_mode() {
                    self.display_current();
                }
            }
            ShellEvent::FavoriteAdded { name, target } => {
                let (name, target) = (name.trim(), target.trim());
                if name.is_empty() || target.is_empty() {
                    self.platform
                        .show_favorite_error("Enter a name and a target first.");
                    return;
                }
                let target = if target.starts_with("http://") || target.starts_with("https://") {
                    LaunchTarget::Url(target.to_string())
                } else {
                    LaunchTarget::Path(PathBuf::from(target))
                };
                let added = self.library.borrow_mut().add_favorite(Favorite {
                    name: name.to_string(),
                    target,
                });
                if added {
                    self.platform.show_favorite_error("");
                    self.favorites_changed();
                } else {
                    self.platform
                        .show_favorite_error("A Favorite with that name or target already exists.");
                }
            }
            ShellEvent::FavoriteRemoved(index) => {
                let removed = self.library.borrow_mut().remove_favorite(index);
                if removed {
                    self.favorites_changed();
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
            ShellEvent::PopupAction(index) => {
                if self.pending_capture.is_some() {
                    self.run_capture_action(index);
                } else {
                    self.run_action(index);
                }
            }
            ShellEvent::NewAction => self.new_action(),
            ShellEvent::ActionIconChosen(key) => self.action_icon_chosen(&key),
            ShellEvent::ActionSvgUpload => self.action_svg_upload(),
            ShellEvent::ActionEditorBack => self.new_action(),
            ShellEvent::ActionEditorCancelled => self.action_editor_cancelled(),
            ShellEvent::ActionCreated { name, instruction } => {
                self.create_action(&name, &instruction)
            }
            ShellEvent::ActionInstructionEdited { index, instruction } => {
                self.edit_action_instruction(index, &instruction)
            }
            ShellEvent::ActionRemoved(index) => self.remove_action(index),
            ShellEvent::PopupDismissed => self.dismiss_popup(),
            ShellEvent::ActionAnswered(result) => self.show_action_result(result),
            ShellEvent::CaptureAnswered(result) => self.show_capture_answer(result),
            ShellEvent::OcrDownload(model) => self.start_download(model),
            ShellEvent::OcrDownloaded { model, result } => match result {
                Ok(()) => {
                    self.models.mark_downloaded(model);
                    self.show_ocr_models(&format!(
                        "The {} model is downloaded and verified.",
                        model.as_str()
                    ));
                }
                Err(error) => self.show_ocr_models(&error),
            },
            ShellEvent::OcrModelChanged(model) => match self.models.switch(model) {
                Ok(()) => {
                    self.settings.ocr_model = model;
                    self.save_settings();
                    self.show_ocr_models(&format!("The {} model is now active.", model.as_str()));
                }
                Err(error) => self.show_ocr_models(&error),
            },
            ShellEvent::ResultCopy => {
                if let Some(result) = &self.result {
                    self.platform.copy_text(&result.answer);
                    self.platform.set_result_status("Copied.");
                }
            }
            ShellEvent::ResultListen => self.listen_to_result(),
            ShellEvent::SpeechProviderSelected(index) => {
                let provider = speech::ProviderKind::from_index(index);
                if provider != self.settings.speech.provider {
                    self.settings.speech.provider = provider;
                    self.save_settings();
                    self.request_speech_voices(false);
                }
            }
            ShellEvent::SpeechVoiceSelected(index) => {
                if let Some(voice) = self.speech_voices.get(index).cloned() {
                    let provider = self.settings.speech.provider;
                    self.settings.speech.set_voice(provider, voice.id);
                    self.save_settings();
                }
            }
            ShellEvent::SpeechVoicesRequested => self.request_speech_voices(true),
            ShellEvent::SpeechFinished(result) => {
                let status = match result {
                    Ok(()) => "Finished reading aloud.".to_string(),
                    Err(notice) => notice,
                };
                self.platform.set_result_status(&status);
            }
            ShellEvent::SelectionSpeechFinished(result) => {
                if let Err(notice) = result {
                    self.result = None;
                    self.platform.set_result_status("");
                    if !self.foreground_fullscreen() {
                        match self.selection_speech_anchor {
                            Some(at) => self.platform.show_result_at(&notice, false, at),
                            None => self.platform.show_result(&notice, false),
                        }
                    }
                }
                self.selection_speech_anchor = None;
            }
            ShellEvent::SpeechVoicesLoaded(result) => self.show_speech_voices(result),
            ShellEvent::ResultReplace => self.replace_selection(),
            ShellEvent::ResultClosed => {
                self.platform.hide_result();
                self.result = None;
            }
            ShellEvent::Notice(text) => {
                if self.foreground_fullscreen() {
                    return;
                }
                self.result = Some(ActionResult {
                    answer: text.clone(),
                    selection: None,
                });
                self.platform.set_result_status("");
                self.platform.show_result(&text, false);
            }
            ShellEvent::Tick => {
                self.poll_foreground();
                // Tick arrives once a second; rescanning Downloads on every
                // Tick is wasted IO while the Bar sits open. Opening the Bar
                // already refreshes, so every 5 s is plenty here.
                self.download_refresh_ticks += 1;
                if self.download_refresh_ticks >= 5 {
                    self.download_refresh_ticks = 0;
                    if self.platform.bar_visible()
                        && self.query.is_empty()
                        && self.refresh_downloads()
                    {
                        self.display_current();
                    }
                }
            }
            ShellEvent::Quit => self.platform.quit(),
        }
    }

    /// The fixed Popup entries a finished Capture shows, shared by a fresh
    /// Capture and a Capture reopened from the Capture Bar mode.
    fn capture_popup_entries(&self) -> Vec<PopupItem> {
        let translate_icon = self
            .actions
            .iter()
            .find(|action| action.name == "Translate")
            .map(|action| action.icon.clone())
            .unwrap_or_else(|| ActionIcon::Builtin("translate".to_string()));
        vec![
            PopupItem {
                name: CAPTURE_ACTIONS[0].to_string(),
                kind: PopupKind::Ocr,
                icon: ActionIcon::Builtin("bolt".to_string()),
                enabled: true,
            },
            PopupItem {
                name: CAPTURE_ACTIONS[1].to_string(),
                kind: PopupKind::Translate,
                icon: translate_icon,
                enabled: true,
            },
            PopupItem {
                name: CAPTURE_ACTIONS[2].to_string(),
                kind: PopupKind::CopyImage,
                icon: ActionIcon::Builtin("star".to_string()),
                enabled: true,
            },
            PopupItem {
                name: CAPTURE_ACTIONS[3].to_string(),
                kind: PopupKind::Listen,
                icon: ActionIcon::Builtin("listen".to_string()),
                enabled: true,
            },
        ]
    }

    /// Re-copies a Clipboard entry through the clipboard seam. The write is
    /// ours, so its sequence is suppressed; the entry moves to the front
    /// instead of duplicating. The Bar stays open like other Copy rows.
    fn recopy_clipboard(&mut self, index: usize) {
        let entry = self.lists.borrow_mut().touch_clipboard(index);
        match entry {
            Some(lists::ClipboardEntry::Text(text)) => self.platform.copy_text(&text),
            Some(lists::ClipboardEntry::Image { png, .. }) => {
                if let Some(capture) = lists::decode_png(&png) {
                    self.platform.copy_image(&capture);
                }
            }
            None => return,
        }
        self.suppress_own_clipboard_write();
    }

    /// Reopens a stored Capture's Popup. The Bar hides and the Popup flow
    /// takes over exactly like a fresh Capture; it never dead-ends.
    fn reopen_capture(&mut self, index: usize) {
        let Some(capture) = self.lists.borrow().capture_at(index) else {
            return;
        };
        self.platform.hide_bar();
        self.pending = None;
        self.pending_capture = Some(capture);
        let entries = self.capture_popup_entries();
        let at = self.platform.cursor();
        self.platform.show_popup(&entries, false, at, true);
    }

    /// Marks the platform clipboard sequence after our own write so the poll
    /// drain skips the change it causes. Unknown sequences (0) cannot be
    /// guarded this way and are left to de-duplication.
    fn suppress_own_clipboard_write(&mut self) {
        let sequence = self.platform.clipboard_sequence();
        if sequence != 0 {
            self.suppress_clipboard_through = sequence;
        }
    }

    fn query_in_lists_mode(&self) -> bool {
        // Mode detection only: routing the whole query here would rerun every
        // provider just to learn which mode is active.
        matches!(
            self.router.active_mode(&self.query).map(|(mode, _)| mode),
            Some(routing::Mode::Clipboard | routing::Mode::Capture)
        )
    }

    fn refresh_programs(&mut self) {
        let programs = self.platform.refresh_programs();
        self.library.borrow_mut().set_programs(programs);
    }

    fn show_favorites(&mut self) {
        let favorites = self.library.borrow().favorites().to_vec();
        self.platform.show_favorites(&favorites);
    }

    fn favorites_changed(&mut self) {
        let Some(settings_path) = &self.settings_path else {
            self.show_favorites();
            return;
        };
        let path = favorites_path(settings_path);
        if let Err(error) = self.library.borrow().save_favorites(&path) {
            eprintln!("could not save the Favorites: {error}");
        }
        self.show_favorites();
        if self.platform.bar_visible() && self.query.is_empty() {
            self.display_current();
        }
    }

    /// Returns whether new downloads were recorded.
    fn refresh_downloads(&mut self) -> bool {
        let candidates = self.platform.download_candidates();
        self.library
            .borrow_mut()
            .refresh_downloads(candidates, unix_millis())
    }

    fn poll_foreground(&mut self) {
        let Some(path) = self.platform.foreground_app() else {
            return;
        };
        if self.last_foreground.as_deref() == Some(path.as_path()) {
            return;
        }
        self.library.borrow_mut().record_foreground(&path);
        self.last_foreground = Some(path);
    }

    fn display_current(&mut self) {
        let routed = self.router.route(&self.query);
        self.rows = routed.rows;
        self.platform.display_results(&self.rows, routed.selected);
    }

    fn listen_to_selection(&mut self, text: String, at: Option<Point>) {
        if self.pending_selection_speech.is_some() {
            self.platform.set_result_status("Already reading aloud.");
            return;
        }
        if text.trim().is_empty() {
            self.platform
                .set_result_status("There is no text to read aloud.");
            return;
        }

        let speaker = Arc::clone(&self.speaker);
        let settings = self.settings.speech.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(speaker.speak(&settings, &text));
        });
        self.selection_speech_generation = self.selection_speech_generation.wrapping_add(1);
        let generation = self.selection_speech_generation;
        self.pending_selection_speech = Some(PendingResult {
            generation,
            receiver,
        });
        self.selection_speech_anchor = at;
    }

    fn listen_to_result(&mut self) {
        let Some(result) = &self.result else {
            return;
        };
        let text = result.answer.clone();
        if text.trim().is_empty() {
            self.platform
                .set_result_status("There is no text to read aloud.");
            return;
        }

        let speaker = Arc::clone(&self.speaker);
        let settings = self.settings.speech.clone();
        if self.pending_speech.is_some() {
            self.platform.set_result_status("Already reading aloud.");
            return;
        }
        self.platform.set_result_status("Reading aloud...");
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(speaker.speak(&settings, &text));
        });
        self.pending_speech = Some(receiver);
    }

    /// Loads the active provider's voices off the UI thread; the online list
    /// needs the network, so the last list is cached by the provider.
    fn request_speech_voices(&mut self, force: bool) {
        let provider = self.settings.speech.provider;
        if !force && self.voices_fetched_for == Some(provider) && !self.speech_voices.is_empty() {
            // This provider's voices are already loaded: repopulate the
            // reopened Settings form from the cache, not a thread per open.
            let selected_id = self.settings.speech.voice_for(provider).to_string();
            let names: Vec<String> = self
                .speech_voices
                .iter()
                .map(|voice| voice.name.clone())
                .collect();
            let selected = self
                .speech_voices
                .iter()
                .find(|voice| voice.id == selected_id)
                .map(|voice| voice.name.clone());
            self.platform
                .show_speech_voices(&names, selected.as_deref(), "");
            // Drop any in-flight fetch for the other provider.
            self.voices_generation = self.voices_generation.wrapping_add(1);
            return;
        }
        let settings = self.settings.speech.clone();
        let speaker = Arc::clone(&self.speaker);
        self.platform.show_speech_status("Loading voices...");

        self.voices_generation = self.voices_generation.wrapping_add(1);
        let generation = self.voices_generation;
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(speaker.voices(&settings, provider));
        });
        self.pending_voices = Some(PendingResult {
            generation,
            receiver,
        });
    }

    fn show_speech_voices(&mut self, result: Result<Vec<Voice>, String>) {
        let provider = self.settings.speech.provider;
        match result {
            Ok(voices) => {
                let selected_id = self.settings.speech.voice_for(provider).to_string();
                let selected = voices
                    .iter()
                    .find(|voice| voice.id == selected_id)
                    .map(|voice| voice.name.clone());
                let names: Vec<String> = voices.iter().map(|voice| voice.name.clone()).collect();
                self.speech_voices = voices;
                self.voices_fetched_for = Some(provider);
                self.platform
                    .show_speech_voices(&names, selected.as_deref(), "");
            }
            Err(error) => {
                self.speech_voices.clear();
                self.platform.show_speech_voices(&[], None, &error);
            }
        }
    }

    /// Advances the resident clock; a finished Timer alerts once.
    pub fn tick(&mut self, now: Instant) {
        if self.timer.is_some_and(|countdown| countdown.expired(now)) {
            self.timer = None;
            self.platform.show_timer_alert("Timer finished");
        }
    }

    /// Drains background results and polls Selection mode; call from the event loop timer.
    pub fn poll(&mut self) {
        let sequence_fired = self.platform.take_sequence_fired();
        let first_copy = self.last_clipboard_text.clone();
        let first_drained = self.drain_clipboard_changes();
        if sequence_fired {
            // The fresh drained copy wins over the stale snapshot: the
            // hook swallows the second Ctrl+C, so a copy drained in this
            // poll is the chord's first copy, never a divergent second
            // one. The snapshot only covers a chord whose copy drained
            // in an earlier poll.
            self.run_direct_shortcut(first_drained.or(first_copy));
        }
        if let Some(pending) = self.pending_ask.take() {
            match pending.receiver.try_recv() {
                Ok(result) => {
                    if pending.generation == self.ask_generation {
                        self.handle(ShellEvent::AiAnswered(result));
                    }
                }
                Err(TryRecvError::Empty) => self.pending_ask = Some(pending),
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
        if let Some(pending) = self.pending_action.take() {
            match pending.receiver.try_recv() {
                Ok(result) => {
                    if pending.generation == self.action_generation {
                        self.handle(ShellEvent::ActionAnswered(result));
                    }
                }
                Err(TryRecvError::Empty) => self.pending_action = Some(pending),
                // The request thread died without answering: explain it
                // like an unreachable endpoint instead of leaving the
                // waiting window up forever. A superseded action stays
                // silent, exactly as its late reply would.
                Err(TryRecvError::Disconnected) => {
                    if pending.generation == self.action_generation {
                        self.handle(ShellEvent::ActionAnswered(Err(LlmError::Unreachable)));
                    }
                }
            }
        }
        if let Some(receiver) = self.pending_speech.take() {
            match receiver.try_recv() {
                Ok(result) => self.handle(ShellEvent::SpeechFinished(result)),
                Err(TryRecvError::Empty) => self.pending_speech = Some(receiver),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if let Some(pending) = self.pending_selection_speech.take() {
            match pending.receiver.try_recv() {
                Ok(result) => {
                    if pending.generation == self.selection_speech_generation {
                        self.handle(ShellEvent::SelectionSpeechFinished(result));
                    }
                }
                Err(TryRecvError::Empty) => self.pending_selection_speech = Some(pending),
                Err(TryRecvError::Disconnected) => {
                    if pending.generation == self.selection_speech_generation {
                        self.selection_speech_anchor = None;
                    }
                }
            }
        }
        if let Some(pending) = self.pending_voices.take() {
            match pending.receiver.try_recv() {
                Ok(result) => {
                    if pending.generation == self.voices_generation {
                        self.handle(ShellEvent::SpeechVoicesLoaded(result));
                    }
                }
                Err(TryRecvError::Empty) => self.pending_voices = Some(pending),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if let Some(pending) = self.pending_capture_ocr.take() {
            match pending.receiver.try_recv() {
                Ok(result) => self.capture_ocr_finished(pending, result),
                Err(TryRecvError::Empty) => self.pending_capture_ocr = Some(pending),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if let Some((model, receiver)) = self.pending_download.take() {
            match receiver.try_recv() {
                Ok(result) => self.handle(ShellEvent::OcrDownloaded { model, result }),
                Err(TryRecvError::Empty) => self.pending_download = Some((model, receiver)),
                Err(TryRecvError::Disconnected) => {}
            }
        }

        if self.selection_mode {
            if let Some(point) = self.platform.take_selection_release() {
                self.open_popup_at(point);
            }
            if self.selection_mode && self.platform.escape_pressed() {
                self.exit_selection_mode();
            }
        }
        self.poll_auto_popup();
        self.refresh_loupe();
    }

    /// True while a fullscreen window is in front: the selection layer
    /// stays silent there. The one query every gate shares (Popup,
    /// result windows, and the chord the Direct shortcut will reuse).
    fn foreground_fullscreen(&self) -> bool {
        self.platform.foreground_fullscreen()
    }

    /// Raises the Popup when a text selection completes, when the master
    /// toggle is on: a mouse selection on button release, or a keyboard
    /// selection that stopped changing for the settle interval. The
    /// platform query is read-only — never mid-drag, never a copy.
    fn poll_auto_popup(&mut self) {
        // A press outside the automatic Popup dismisses it: the Popup never
        // took focus, so focus loss (the legacy path) can never fire for it.
        // Every press is drained here, Popup or not, so the press that
        // started a selection drag cannot dismiss the Popup it raises.
        let press = self.platform.take_mouse_press();
        if self.auto_popup_open
            && self.platform.popup_visible()
            && press.is_some_and(|point| {
                self.platform
                    .popup_bounds()
                    .is_some_and(|bounds| !bounds.contains(point))
            })
        {
            self.dismiss_popup();
            return;
        }
        if self.platform.popup_visible() {
            let escape_now = self.platform.escape_pressed();
            let escape_edge = escape_now && !self.escape_was_down;
            self.escape_was_down = escape_now;
            if escape_edge {
                self.dismiss_popup();
                return;
            }
        }
        if self.selection_mode {
            return;
        }
        if self.color_picker {
            // The picker's own click must not replay as a selection later.
            self.drop_auto_completion_events();
            return;
        }
        if !self.settings.auto_popup_enabled {
            // Drop stale releases so re-enabling cannot replay an old drag.
            self.drop_auto_completion_events();
            return;
        }
        if self.platform.dragging() {
            self.auto_candidate = None;
            return;
        }
        if self.foreground_fullscreen() {
            // Both completion events are dropped: leaving fullscreen
            // cannot replay them, and the selection is never read —
            // the keyboard settle poll below stays silent too. An open
            // automatic Popup hides here; its served signature survives.
            self.auto_baseline_pending = true;
            if self.auto_popup_open && self.platform.popup_visible() {
                self.dismiss_popup();
            }
            self.drop_auto_completion_events();
            return;
        }
        if let Some(click) = self.platform.take_double_click() {
            if let Some(current) = self.platform.current_selection() {
                self.raise_auto_popup(current, click);
            }
            return;
        }
        if let Some(release) = self.platform.take_selection_release() {
            if let Some(current) = self.platform.current_selection() {
                // A release ending over the served selection (a window
                // or title dragged across it, a retained selection)
                // must not resurrect the Popup. A double-click is an
                // unequivocal gesture and still opens above.
                let text = current.text.trim().to_string();
                let served = !Self::selection_excluded(&current, &text)
                    && self
                        .auto_shown
                        .as_ref()
                        .is_some_and(|(shown_text, shown_end)| {
                            *shown_text == text && *shown_end == current.end
                        });
                if served {
                    self.auto_baseline_pending = false;
                    self.clear_auto_candidate();
                } else {
                    self.raise_auto_popup(current, release);
                }
            }
            return;
        }
        self.poll_keyboard_selection();
    }

    /// Drops both completion events and any settle progress, so a
    /// silenced drag or double-click can never replay later.
    fn drop_auto_completion_events(&mut self) {
        self.platform.take_selection_release();
        self.platform.take_double_click();
        self.auto_candidate = None;
    }

    /// Shows the automatic Popup for a completed selection, unless an
    /// absolute exclusion applies: empty text, a password field, or one
    /// of the toolkit's own windows. A new selection re-anchors an open
    /// Popup in place; it is never hidden first.
    fn raise_auto_popup(&mut self, current: CurrentSelection, fallback: Point) {
        let text = current.text.trim().to_string();
        if Self::selection_excluded(&current, &text) {
            self.clear_auto_candidate();
            return;
        }
        let point = current.end.unwrap_or(fallback);
        let target = self.platform.selection_target(point);
        self.pending = Some(PendingSelection {
            text: text.clone(),
            target,
            point,
        });
        self.pending_capture = None;
        self.auto_candidate = Some(AutoCandidate {
            text: text.clone(),
            end: current.end,
            seen: AUTO_SETTLE_POLLS,
        });
        self.auto_shown = Some((text, current.end));
        self.auto_baseline_pending = false;
        self.auto_popup_open = true;
        // Baseline: reading Escape here also consumes any press that
        // landed before the Popup appeared, so it cannot dismiss it.
        self.escape_was_down = self.platform.escape_pressed();
        let entries: Vec<PopupItem> = self.actions.iter().map(PopupItem::from_action).collect();
        self.platform.show_popup(&entries, true, point, false);
    }

    /// Counts a keyboard selection across polls and raises the Popup once
    /// it stops changing. The selection the Popup already belongs to
    /// never re-raises it.
    fn poll_keyboard_selection(&mut self) {
        let Some(current) = self.platform.current_selection() else {
            self.clear_auto_candidate();
            return;
        };
        let text = current.text.trim().to_string();
        if current.password || current.own_window {
            // Excluded readings preserve the served signature.
            self.clear_auto_candidate();
            return;
        }
        if text.is_empty() {
            self.clear_auto_candidate();
            if current.text.is_empty() {
                // A genuinely empty external selection (the user typed
                // the selection away): the served selection is gone,
                // so re-selecting it later can open, and an open
                // automatic Popup goes with it.
                self.auto_shown = None;
                self.auto_baseline_pending = false;
                if self.auto_popup_open && self.platform.popup_visible() {
                    self.dismiss_popup();
                }
            }
            return;
        }
        if self.auto_baseline_pending {
            // First eligible reading after fullscreen seeds the
            // baseline instead of opening.
            self.auto_shown = Some((text, current.end));
            self.auto_candidate = None;
            self.auto_baseline_pending = false;
            return;
        }
        // A real, non-excluded change invalidates the served signature
        // immediately, before any settle: drifting away for one poll
        // and back makes the returned selection new again.
        if self
            .auto_shown
            .as_ref()
            .is_some_and(|(shown_text, shown_end)| *shown_text != text || *shown_end != current.end)
        {
            self.auto_shown = None;
        }
        let shown = self
            .auto_shown
            .as_ref()
            .is_some_and(|(shown_text, shown_end)| {
                *shown_text == text && *shown_end == current.end
            });
        match &mut self.auto_candidate {
            Some(candidate) if candidate.text == text && candidate.end == current.end => {
                candidate.seen = candidate.seen.saturating_add(1);
            }
            _ => {
                self.auto_candidate = Some(AutoCandidate {
                    text,
                    end: current.end,
                    seen: 1,
                });
            }
        }
        if shown {
            return;
        }
        if self
            .auto_candidate
            .as_ref()
            .is_some_and(|candidate| candidate.seen >= AUTO_SETTLE_POLLS)
        {
            let fallback = self.platform.cursor();
            self.raise_auto_popup(current, fallback);
        }
    }

    /// Absolute exclusions for the automatic Popup: a password field,
    /// one of the toolkit's own windows, or an empty selection.
    fn selection_excluded(current: &CurrentSelection, text: &str) -> bool {
        current.password || current.own_window || text.is_empty()
    }

    /// Drops settle progress only. The served signature (auto_shown)
    /// deliberately survives unreadable, own-window, and password
    /// readings: focus passing through a result window or fullscreen
    /// must not raise the same selection again as if it were new. A
    /// real change or a genuine external empty clears it in the poll.
    fn clear_auto_candidate(&mut self) {
        self.auto_candidate = None;
    }

    /// Drains Clipboard changes from the platform listener. Skips, in
    /// order: already-seen sequences, our own suppressed writes
    /// (re-copies), producer-excluded content, and text copied while a
    /// password field has focus.
    /// Returns the first accepted text drained in this pass, if any.
    fn drain_clipboard_changes(&mut self) -> Option<String> {
        let mut changed = false;
        let mut first_text: Option<String> = None;
        while let Some(observation) = self.platform.clipboard_change() {
            if observation.sequence != 0 {
                if observation.sequence == self.last_clipboard_sequence {
                    continue;
                }
                self.last_clipboard_sequence = observation.sequence;
                if observation.sequence <= self.suppress_clipboard_through {
                    continue;
                }
            }
            if observation.sensitive {
                continue;
            }
            // Best effort: the probe asks UI Automation about the focused
            // element (and the element under the cursor); apps that do not
            // expose a password element can still slip past, which is
            // why the producer opt-outs above remain the hard guard.
            if matches!(observation.payload, ClipboardPayload::Text(_))
                && self.platform.uia_selection(self.platform.cursor()) == UiaRead::Password
            {
                continue;
            }
            match &observation.payload {
                ClipboardPayload::Text(text) => {
                    if first_text.is_none() {
                        first_text = Some(text.clone());
                    }
                    self.last_clipboard_text = Some(text.clone());
                }
                _ => self.last_clipboard_text = None,
            }
            if let Some(entry) = lists::StoredLists::entry_from_payload(&observation.payload) {
                changed |= self.lists.borrow_mut().record_clipboard(entry);
            }
        }
        if changed && self.platform.bar_visible() && self.query_in_lists_mode() {
            self.display_current();
        }
        first_text
    }

    /// Reads the selection at the point with the documented passes and opens
    /// the Popup when text came back. Selection mode ends after one drag.
    fn open_popup_at(&mut self, point: Point) {
        self.exit_selection_mode();
        if self.foreground_fullscreen() {
            return;
        }
        let Some(selection) = selection::read_selection(&mut self.platform, point) else {
            return;
        };
        let target = self.platform.selection_target(point);
        self.pending = Some(PendingSelection {
            text: selection.text,
            target,
            point,
        });
        self.pending_capture = None;
        self.auto_candidate = None;
        self.auto_shown = None;
        self.auto_popup_open = false;
        self.escape_was_down = self.platform.escape_pressed();
        let entries: Vec<PopupItem> = self.actions.iter().map(PopupItem::from_action).collect();
        self.platform.show_popup(&entries, true, point, true);
    }

    /// Runs the Direct shortcut: the configured Action on the copied text,
    /// with no Popup. The hook carries no payload, so the text comes from
    /// the copy drained for this chord. Identity is verified against a
    /// live read, focused selection first: a readable focused selection
    /// equal to the copy runs it, a different one rejects it; without a
    /// readable focused selection the UIA-first point read at the cursor
    /// must confirm the copy. With no verifying read the chord does not
    /// run: the swallowed second Ctrl+C leaves no proof on timing alone.
    fn run_direct_shortcut(&mut self, first_copy: Option<String>) {
        if !self.settings.auto_popup_enabled {
            return;
        }
        if self.foreground_fullscreen() {
            self.last_clipboard_text = None;
            return;
        }
        let Some(copied) = first_copy else {
            return;
        };
        let copied = copied.trim().to_string();
        if copied.is_empty() {
            return;
        }
        let point = self.platform.cursor();
        let current = self.platform.current_selection();
        if current
            .as_ref()
            .is_some_and(|current| current.password || current.own_window)
        {
            return;
        }
        let focused = current.as_ref().and_then(|current| {
            let text = current.text.trim();
            (!text.is_empty()).then(|| text.to_string())
        });
        let copied = match focused {
            Some(focused) => {
                if focused != copied {
                    return;
                }
                copied
            }
            None => match selection::read_selection(&mut self.platform, point) {
                Some(selection) if selection.text == copied => copied,
                _ => return,
            },
        };
        // A keyboard copy leaves the cursor anywhere; anchor at the end
        // of the live selection when it exposes its rectangle.
        let anchor = current
            .as_ref()
            .and_then(|current| current.end)
            .unwrap_or(point);
        let Some(index) = self.direct_action_index() else {
            // Supersede first: an in-flight answer for the old Action
            // must not overwrite this notice when it lands.
            self.supersede_action();
            let notice = format!(
                "The Direct shortcut Action \"{}\" no longer exists. Choose another Action in Settings.",
                self.settings.sequences.direct_action
            );
            self.result = Some(ActionResult {
                answer: notice.clone(),
                selection: None,
            });
            self.platform.set_result_status("");
            self.platform.show_result_at(&notice, false, anchor);
            return;
        };
        self.exit_selection_mode();
        let target = self.platform.selection_target(anchor);
        self.pending = Some(PendingSelection {
            text: copied,
            target,
            point: anchor,
        });
        self.pending_capture = None;
        self.run_action(index);
    }

    /// The sequences actually installed on the platform: the raw
    /// preference gated by the master toggle, so with the feature off
    /// the hook is never installed and no second Ctrl+C is swallowed.
    /// The persisted settings keep the raw preference.
    fn installed_sequences(sequences: &Sequences, auto_popup_enabled: bool) -> Sequences {
        let mut installed = sequences.clone();
        installed.enabled = sequences.enabled && auto_popup_enabled;
        installed
    }

    /// Catalog index of the configured Direct shortcut Action: the
    /// shared catalog resolution, with no fallback Action.
    fn direct_action_index(&self) -> Option<usize> {
        actions::direct_action_index(&self.actions, &self.settings.sequences.direct_action)
    }

    fn dismiss_popup(&mut self) {
        self.auto_popup_open = false;
        self.platform.hide_popup();
        self.auto_candidate = None;
        self.pending = None;
        self.pending_capture = None;
        self.exit_selection_mode();
    }

    fn new_action(&mut self) {
        self.platform.hide_popup();
        self.editor_icon = None;
        self.platform
            .show_action_editor(EditorStep::ChooseIcon, None);
    }

    fn action_icon_chosen(&mut self, key: &str) {
        if !actions::is_builtin_icon(key) {
            self.platform.show_action_editor_error(
                "Choose one of the built-in icons or upload an SVG file.",
            );
            return;
        }
        let icon = ActionIcon::Builtin(key.to_string());
        self.editor_icon = Some(icon.clone());
        self.platform
            .show_action_editor(EditorStep::WriteInstruction, Some(&icon));
    }

    fn action_svg_upload(&mut self) {
        let Some(path) = self.platform.pick_svg_file() else {
            return;
        };
        match actions::validate_svg(&path) {
            Ok(()) => {
                let icon = ActionIcon::Svg(path);
                self.editor_icon = Some(icon.clone());
                self.platform
                    .show_action_editor(EditorStep::WriteInstruction, Some(&icon));
            }
            Err(message) => self.platform.show_action_editor_error(&message),
        }
    }

    fn create_action(&mut self, name: &str, instruction: &str) {
        let (name, instruction) = (name.trim(), instruction.trim());
        if name.is_empty() {
            self.platform
                .show_action_editor_error("Give the Action a name.");
            return;
        }
        if instruction.is_empty() {
            self.platform
                .show_action_editor_error("Write an instruction for the Action.");
            return;
        }
        if self
            .actions
            .iter()
            .any(|action| action.name.eq_ignore_ascii_case(name))
        {
            self.platform
                .show_action_editor_error(&format!("An Action named \"{name}\" already exists."));
            return;
        }
        let Some(icon) = self.editor_icon.clone() else {
            self.platform
                .show_action_editor_error("Choose an icon first.");
            return;
        };
        self.actions.push(Action {
            name: name.to_string(),
            kind: ActionKind::Llm,
            icon,
            instruction: instruction.to_string(),
        });
        self.save_actions();
        self.editor_icon = None;
        self.platform.hide_action_editor();
        self.platform.show_actions(&self.actions);
        self.reopen_popup();
    }

    fn edit_action_instruction(&mut self, index: usize, instruction: &str) {
        let instruction = instruction.trim();
        if instruction.is_empty() {
            return;
        }
        let Some(action) = self.actions.get_mut(index) else {
            return;
        };
        if action.instruction == instruction {
            return;
        }
        action.instruction = instruction.to_string();
        self.save_actions();
    }

    fn remove_action(&mut self, index: usize) {
        if index >= self.actions.len() {
            return;
        }
        self.actions.remove(index);
        self.save_actions();
        self.platform.show_actions(&self.actions);
    }

    fn action_editor_cancelled(&mut self) {
        self.editor_icon = None;
        self.platform.hide_action_editor();
        self.reopen_popup();
    }

    fn reopen_popup(&mut self) {
        if let Some(pending) = &self.pending {
            let entries: Vec<PopupItem> = self.actions.iter().map(PopupItem::from_action).collect();
            self.auto_popup_open = false;
            self.platform
                .show_popup(&entries, true, pending.point, true);
        }
    }

    fn save_actions(&self) {
        let Some(path) = self.settings_path.as_deref().map(actions_path) else {
            return;
        };
        if let Err(error) = actions::save(&path, &self.actions) {
            eprintln!("could not save the Actions: {error}");
        }
    }

    fn exit_selection_mode(&mut self) {
        if self.selection_mode {
            self.selection_mode = false;
            self.loupe_probe = None;
            self.platform.set_selection_mode(false);
        }
    }

    /// The standalone Loupe: fixed 3x following the cursor, dismissed by the
    /// same hotkey or Escape.
    fn toggle_standalone_loupe(&mut self) {
        if self.color_picker {
            self.stop_color_picker();
        }
        self.set_standalone_loupe(!self.loupe_standalone);
    }

    fn set_standalone_loupe(&mut self, active: bool) {
        self.loupe_standalone = active;
        if active {
            self.exit_selection_mode();
            let point = self.platform.cursor();
            self.platform.show_loupe(point, false);
        } else {
            self.platform.hide_loupe();
        }
    }

    /// The color picker reuses the magnified area with a crosshair readout;
    /// one click copies the exact pixel HEX and ends the picker.
    fn start_color_picker(&mut self) {
        if self.loupe_standalone {
            self.set_standalone_loupe(false);
        }
        self.exit_selection_mode();
        self.platform.hide_bar();
        self.query.clear();
        self.platform.clear_query();
        self.color_picker = true;
        self.platform.set_picker(true);
        let point = self.platform.cursor();
        self.platform.show_loupe(point, true);
    }

    fn stop_color_picker(&mut self) {
        self.color_picker = false;
        self.platform.set_picker(false);
        self.platform.hide_loupe();
    }

    /// Keeps the Loupe in step with the cursor once per poll. In Selection
    /// mode the text probe runs only when the cursor moved, because UI
    /// Automation is slower than the 25 ms event-loop tick.
    /// True when the cursor moved far enough from the last Loupe shown to
    /// warrant recapturing; the 25 ms poll otherwise re-BitBlts in place.
    fn loupe_should_show(&mut self, point: Point) -> bool {
        let moved = match self.loupe_shown_at {
            None => true,
            Some(last) => (last.x - point.x).abs() + (last.y - point.y).abs() >= 2,
        };
        if moved {
            self.loupe_shown_at = Some(point);
        }
        moved
    }

    fn refresh_loupe(&mut self) {
        if self.color_picker {
            if self.platform.escape_pressed() {
                self.stop_color_picker();
                self.loupe_shown_at = None;
            } else if let Some(point) = self.platform.take_pick_click() {
                if let Some(pixel) = self.platform.pick_pixel(point) {
                    self.platform.copy_text(&loupe::hex(pixel));
                }
                self.stop_color_picker();
                self.loupe_shown_at = None;
            } else {
                let point = self.platform.cursor();
                if self.loupe_shown_at != Some(point) {
                    self.loupe_shown_at = self.platform.show_loupe(point, true).then_some(point);
                }
            }
            return;
        }

        if self.loupe_standalone {
            if self.platform.escape_pressed() {
                self.set_standalone_loupe(false);
                self.loupe_shown_at = None;
            } else {
                let point = self.platform.cursor();
                if self.loupe_should_show(point) && !self.platform.show_loupe(point, false) {
                    self.loupe_shown_at = None;
                }
            }
            return;
        }

        if self.selection_mode && self.platform.dragging() {
            let point = self.platform.cursor();
            let moved = match self.loupe_probe {
                None => true,
                Some(last) => (last.x - point.x).abs() + (last.y - point.y).abs() >= 6,
            };
            if moved {
                self.loupe_probe = Some(point);
                self.loupe_text = loupe::text_confirmed(&self.platform.uia_selection(point));
            }
            if self.loupe_text {
                self.platform.show_loupe(point, false);
            } else {
                self.platform.hide_loupe();
            }
            return;
        }

        self.loupe_shown_at = None;
        self.platform.hide_loupe();
    }

    /// Drops any in-flight LLM action: its late reply is discarded by
    /// generation, and the "Waiting..." result window closes with it.
    fn supersede_action(&mut self) {
        self.action_generation = self.action_generation.wrapping_add(1);
        if self.inflight.take().is_some() {
            self.platform.set_result_status("");
            self.platform.hide_result();
        }
    }

    fn run_action(&mut self, index: usize) {
        let Some(action) = self.actions.get(index).cloned() else {
            return;
        };
        let Some(selection) = self.pending.take() else {
            return;
        };
        self.platform.hide_popup();
        if self.foreground_fullscreen() {
            return;
        }

        if action.kind == ActionKind::Listen {
            self.supersede_action();
            self.listen_to_selection(selection.text, Some(selection.point));
            return;
        }
        // A newer Action result supersedes any Listen still in flight:
        // its stale voice failure must not overwrite this result.
        self.selection_speech_generation = self.selection_speech_generation.wrapping_add(1);

        self.inflight = Some(selection.clone());

        if let Some(issue) = self.setup_issue() {
            self.inflight = None;
            self.result = Some(ActionResult {
                answer: issue.clone(),
                selection: None,
            });
            self.platform.set_result_status("");
            self.platform.show_result_at(&issue, false, selection.point);
            return;
        }

        let prompt = action.prompt(&selection.text);
        let config = self.settings.llm.clone();
        let key = self.api_key.clone().expect("setup checked a key");
        let client = Arc::clone(&self.client);
        self.platform.set_result_status("");
        self.platform
            .show_result_at("Waiting for the endpoint...", false, selection.point);

        self.action_generation = self.action_generation.wrapping_add(1);
        let generation = self.action_generation;
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(client.chat(&config, &key, &prompt));
        });
        self.pending_action = Some(PendingResult {
            generation,
            receiver,
        });
    }

    fn show_action_result(&mut self, result: Result<String, LlmError>) {
        if self.foreground_fullscreen() {
            // Total silence: drop the answer and the waiting window.
            self.inflight = None;
            self.platform.hide_result();
            return;
        }
        // Only a real answer may replace the selection; an error or an empty
        // reply is shown and copied, never typed into the document.
        let (answer, replaceable) = match result {
            Ok(answer) if !answer.trim().is_empty() => (answer.trim().to_string(), true),
            Ok(_) => ("The endpoint returned an empty answer.".to_string(), false),
            Err(error) => (error.message(), false),
        };
        let anchor = self.inflight.as_ref().map(|selection| selection.point);
        let selection = self.inflight.take().filter(|_| replaceable);
        let can_replace = selection.as_ref().is_some_and(|selection| {
            selection.target.is_some_and(|target| {
                self.platform
                    .selection_still_there(target, selection.point, &selection.text)
            })
        });
        self.result = Some(ActionResult {
            answer: answer.clone(),
            selection,
        });
        self.platform.set_result_status("");
        match anchor {
            Some(at) => self.platform.show_result_at(&answer, can_replace, at),
            None => self.platform.show_result(&answer, can_replace),
        }
    }

    fn replace_selection(&mut self) {
        let Some(result) = &self.result else {
            return;
        };
        let Some(selection) = &result.selection else {
            self.platform
                .set_result_status("This selection cannot be replaced in this app.");
            return;
        };
        let Some(target) = selection.target else {
            self.platform
                .set_result_status("This selection cannot be replaced in this app.");
            return;
        };
        if !self
            .platform
            .selection_still_there(target, selection.point, &selection.text)
        {
            self.platform
                .set_result_status("The selection changed. Replace is not available.");
            return;
        }
        let answer = result.answer.clone();
        let at = selection.point;

        self.platform.hide_popup();
        self.platform.hide_result();
        if self.platform.insert_into(target, &answer) {
            // Long replacements paste through the Clipboard; suppress our
            // own writes like the re-copies above.
            self.suppress_own_clipboard_write();
            self.result = None;
            self.pending = None;
        } else {
            self.platform.copy_text(&answer);
            self.platform.show_result_at(&answer, true, at);
            self.platform
                .set_result_status("The selection could not be replaced. The text was copied.");
        }
    }

    fn show_ocr_models(&mut self, status: &str) {
        self.platform.show_ocr_models(&self.models, status);
    }

    fn start_download(&mut self, model: OcrModel) {
        if model.is_bundled() {
            self.show_ocr_models("The small model is already bundled.");
            return;
        }
        if self.pending_download.is_some() {
            return;
        }
        self.show_ocr_models(&format!("Downloading the {} model...", model.as_str()));
        let engine = Arc::clone(&self.ocr);
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(engine.download(model));
        });
        self.pending_download = Some((model, receiver));
    }

    fn run_capture_action(&mut self, index: usize) {
        let Some(capture) = self.pending_capture.take() else {
            return;
        };
        self.supersede_action();
        self.platform.hide_popup();
        match index {
            0 => self.start_capture_ocr(capture, CaptureOcrMode::Ocr),
            1 => self.start_capture_ocr(capture, CaptureOcrMode::Translate),
            2 if !self.platform.copy_image(&capture) => {
                let answer = "The Capture could not be copied.".to_string();
                self.result = Some(ActionResult {
                    answer: answer.clone(),
                    selection: None,
                });
                self.platform.set_result_status("");
                self.platform.show_result(&answer, false);
            }
            2 => {}
            3 => self.start_capture_listen(capture),
            _ => {}
        }
    }

    /// Speaks the Capture's OCR text, reusing the text when OCR already ran.
    fn start_capture_listen(&mut self, capture: Capture) {
        let cached = self
            .capture_text
            .as_ref()
            .filter(|(cached, _)| cached == &capture)
            .map(|(_, text)| text.clone());
        if let Some(text) = cached {
            self.listen_to_selection(text, None);
            return;
        }
        self.start_capture_ocr(capture, CaptureOcrMode::Listen);
    }

    /// OCR runs on a background thread; Translate then sends the OCR text
    /// through the configured LLM, exactly like a text selection Action.
    fn start_capture_ocr(&mut self, capture: Capture, mode: CaptureOcrMode) {
        let translate = mode == CaptureOcrMode::Translate;
        let translate_action = if translate {
            if let Some(issue) = self.setup_issue() {
                self.result = Some(ActionResult {
                    answer: issue.clone(),
                    selection: None,
                });
                self.platform.set_result_status("");
                self.platform.show_result(&issue, false);
                return;
            }
            self.actions
                .iter()
                .find(|action| action.name == "Translate")
                .cloned()
        } else {
            None
        };
        if translate && translate_action.is_none() {
            self.platform
                .show_result("The Translate Action is not available.", false);
            return;
        }

        let model = self.models.active;
        let ocr = Arc::clone(&self.ocr);
        let client = Arc::clone(&self.client);
        let config = self.settings.llm.clone();
        let key = self.api_key.clone().unwrap_or_default();
        self.platform.set_result_status("");
        if mode != CaptureOcrMode::Listen {
            self.platform.show_result(
                if translate {
                    "Reading the Capture, then translating..."
                } else {
                    "Reading the Capture..."
                },
                false,
            );
        }

        self.capture_ocr_generation = self.capture_ocr_generation.wrapping_add(1);
        let generation = self.capture_ocr_generation;
        let job_capture = capture.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let text = match ocr.recognize(&capture, model) {
                Ok(text) => text,
                Err(error) => {
                    let _ = sender.send(Err(error.message()));
                    return;
                }
            };
            let answer = match translate_action {
                Some(action) => client
                    .chat(&config, &key, &action.prompt(&text))
                    .map_err(|error| error.message()),
                None => Ok(text),
            };
            let _ = sender.send(answer);
        });
        self.pending_capture_ocr = Some(PendingCaptureOcr {
            capture: job_capture,
            mode,
            generation,
            receiver,
        });
    }

    /// Completes the background OCR: the result window for OCR and Translate,
    /// speech for Listen, and the existing notice path when either fails.
    fn capture_ocr_finished(&mut self, pending: PendingCaptureOcr, result: Result<String, String>) {
        let PendingCaptureOcr {
            capture,
            mode,
            generation,
            ..
        } = pending;
        if generation != self.capture_ocr_generation {
            return;
        }
        match result {
            Ok(text) => {
                let trimmed = text.trim().to_string();
                if trimmed.is_empty() {
                    self.show_capture_answer(Ok(text));
                    return;
                }
                if mode != CaptureOcrMode::Translate {
                    self.capture_text = Some((capture, trimmed.clone()));
                }
                if mode == CaptureOcrMode::Listen {
                    self.listen_to_selection(trimmed, None);
                } else {
                    self.show_capture_answer(Ok(trimmed));
                }
            }
            Err(message) => self.show_capture_answer(Err(message)),
        }
    }

    fn show_capture_answer(&mut self, result: Result<String, String>) {
        let answer = match result {
            Ok(text) if !text.trim().is_empty() => text.trim().to_string(),
            Ok(_) => "No text was found in the Capture.".to_string(),
            Err(message) => message,
        };
        self.result = Some(ActionResult {
            answer: answer.clone(),
            selection: None,
        });
        self.platform.set_result_status("");
        self.platform.show_result(&answer, false);
    }

    fn save_settings(&self) {
        if let Some(path) = &self.settings_path {
            if let Err(error) = self.settings.save(path) {
                eprintln!("could not save the settings: {error}");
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

        self.ask_generation = self.ask_generation.wrapping_add(1);
        let generation = self.ask_generation;
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(client.chat(&config, &key, &question));
        });
        self.pending_ask = Some(PendingResult {
            generation,
            receiver,
        });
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

    pub fn selection_mode(&self) -> bool {
        self.selection_mode
    }

    pub fn platform(&self) -> &P {
        &self.platform
    }

    /// Test and diagnostics seam: the fake platform is configured here.
    pub fn platform_mut(&mut self) -> &mut P {
        &mut self.platform
    }

    pub fn settings(&self) -> &settings::Settings {
        &self.settings
    }

    pub fn models(&self) -> &Models {
        &self.models
    }
}

fn favorites_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name("favorites.tsv")
}

fn actions_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name("actions.tsv")
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}
