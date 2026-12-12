//! Linux desktop portals: the pure seams plus the ashpd calls behind them.
//!
//! Clipboard note: ashpd 0.14's Clipboard portal exists, but every method
//! needs a session implementing IsClipboardSession - ashpd registers only
//! InputCapture and RemoteDesktop, whose sessions need a device grant.
//! That is not a standalone Clipboard reader, so the selected-text flow
//! here is copy-first everywhere: the user copies, the hotkey reads the
//! Clipboard. Nothing on this path ever simulates Ctrl+C.

use std::path::Path;

use crate::capture::Capture;
use crate::hotkeys::{Chord, Hotkeys};
use crate::settings::Sequences;
use crate::ShellEvent;

/// The shortcut ids bound through the GlobalShortcuts portal.
pub const BAR_SHORTCUT_ID: &str = "bar";
pub const SELECTED_TEXT_SHORTCUT_ID: &str = "selected-text";
pub const DOUBLE_PRESS_SHORTCUT_ID: &str = "double-press";
/// The platform-neutral ids the portal shortcuts answer to.
pub const BAR_PORTAL_ID: u32 = 1;
pub const SELECTED_TEXT_PORTAL_ID: u32 = 2;
pub const DOUBLE_PRESS_PORTAL_ID: u32 = 3;

/// The portal trigger for a chord, e.g. ALT+space for Alt+Space.
pub fn portal_trigger(chord: &Chord) -> String {
    let mut parts = Vec::new();
    if chord.ctrl {
        parts.push("CTRL");
    }
    if chord.alt {
        parts.push("ALT");
    }
    if chord.shift {
        parts.push("SHIFT");
    }
    if chord.win {
        parts.push("LOGO");
    }
    let key = match chord.key.as_str() {
        "SPACE" => "space".to_string(),
        "ENTER" => "Return".to_string(),
        "TAB" => "Tab".to_string(),
        key if key.len() == 1 => key.to_ascii_lowercase(),
        key => key.to_string(),
    };
    parts.push(&key);
    parts.join("+")
}

/// Ctrl+C is never a portal binding: it must keep copying everywhere.
pub fn is_ctrl_c(chord: &Chord) -> bool {
    chord.ctrl && !chord.alt && !chord.shift && !chord.win && chord.key == "C"
}

/// One portal shortcut to bind: its id and preferred trigger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutPlan {
    pub id: &'static str,
    pub trigger: String,
}

/// The shortcuts to bind for the configured chords, plus one refusal
/// notice per chord that cannot be bound. The configured Bar chord
/// always binds; the dedicated double-press chord binds only while the Popup
/// sequence is enabled, is never Ctrl+C, and never duplicates another.
pub fn shortcut_plan(hotkeys: &Hotkeys, sequences: &Sequences) -> (Vec<ShortcutPlan>, Vec<String>) {
    let bar_chord = hotkeys.bar.clone();
    let mut plan = vec![ShortcutPlan {
        id: BAR_SHORTCUT_ID,
        trigger: portal_trigger(&bar_chord),
    }];
    let mut refusals = Vec::new();
    if hotkeys.selected_text != bar_chord {
        plan.push(ShortcutPlan {
            id: SELECTED_TEXT_SHORTCUT_ID,
            trigger: portal_trigger(&hotkeys.selected_text),
        });
    }
    if sequences.enabled {
        let chord = &hotkeys.double_press;
        if is_ctrl_c(chord) {
            refusals.push(
                "The double-press chord cannot be Ctrl+C, so it is not bound. Ctrl+C keeps copying; choose another chord in Settings."
                    .to_string(),
            );
        } else if *chord != bar_chord && *chord != hotkeys.selected_text {
            plan.push(ShortcutPlan {
                id: DOUBLE_PRESS_SHORTCUT_ID,
                trigger: portal_trigger(chord),
            });
        }
    }
    (plan, refusals)
}

/// The shell event a portal shortcut id stands for, if any. The
/// double-press id has none: the pressing thread counts it first.
pub fn event_for_shortcut(id: &str) -> Option<ShellEvent> {
    match id {
        BAR_SHORTCUT_ID => Some(ShellEvent::Hotkey),
        SELECTED_TEXT_SHORTCUT_ID => Some(ShellEvent::SelectedTextHotkey),
        _ => None,
    }
}
pub fn event_for_portal_id(id: u32) -> Option<ShellEvent> {
    match id {
        BAR_PORTAL_ID => Some(ShellEvent::Hotkey),
        SELECTED_TEXT_PORTAL_ID => Some(ShellEvent::SelectedTextHotkey),
        _ => None,
    }
}

/// The notice shown where a capability cannot work on this desktop.
pub fn unavailable_notice(capability: &str) -> String {
    format!("{capability} is unavailable on this desktop")
}

/// The notice shown when the Bar hotkey registration failed.
pub fn registration_notice(detail: &str) -> String {
    format!("The Bar hotkey could not be registered ({detail}). The Bar still opens from the tray icon.")
}

/// The notice shown when the copy-first Clipboard holds no text.
pub fn copy_first_notice() -> String {
    "No copied text to act on. Copy some text first, then press the hotkey again: the Popup works on the copied text.".to_string()
}

/// The notice shown when no StatusNotifierWatcher owns the session bus,
/// so the tray icon has nowhere to appear (GNOME without the extension).
pub fn tray_watcher_notice() -> String {
    "The tray icon is not shown: this desktop has no StatusNotifierWatcher. On GNOME, enable the AppIndicator and KStatusNotifierItem Support extension; on KDE the icon appears in the system tray.".to_string()
}

/// Outcome of one dedicated-chord press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressOutcome {
    /// First press: the single binding is deferred until the window ends.
    FirstPending,
    /// Second press inside the window: the double binding fires now.
    DoubleFired,
}

/// Counts presses of the dedicated chord against the configurable window.
/// Timestamps are injected (milliseconds) so the logic is tested without
/// a clock. Tradeoff: a single press is delayed by the whole window so a
/// second press can still be recognised; a double press fires at once.
pub struct PressCounter {
    window_ms: u64,
    pending_since: Option<u64>,
}

impl PressCounter {
    pub fn new(window_ms: u64) -> Self {
        Self {
            window_ms,
            pending_since: None,
        }
    }

    pub fn on_press(&mut self, at_ms: u64) -> PressOutcome {
        if let Some(since) = self.pending_since {
            if at_ms >= since && at_ms - since <= self.window_ms {
                self.pending_since = None;
                return PressOutcome::DoubleFired;
            }
        }
        self.pending_since = Some(at_ms);
        PressOutcome::FirstPending
    }

    /// True once a pending single press has outlived the window; the
    /// caller then fires the single binding and the press is consumed.
    pub fn poll_expiry(&mut self, at_ms: u64) -> bool {
        if let Some(since) = self.pending_since {
            if at_ms >= since && at_ms - since > self.window_ms {
                self.pending_since = None;
                return true;
            }
        }
        false
    }
}

/// Decodes a portal Capture image (PNG bytes) into the shared Capture form.
pub fn capture_from_png(bytes: &[u8]) -> Option<Capture> {
    let image = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let (width, height) = (image.width(), image.height());
    Some(Capture {
        width,
        height,
        rgba: image.into_rgba8().into_raw(),
    })
}

/// Reads and decodes the Capture image file the Screenshot portal returns.
pub fn capture_from_file(path: &Path) -> Option<Capture> {
    capture_from_png(&std::fs::read(path).ok()?)
}

/// The path of the first picked file URI, if any.
pub fn svg_path_from_uris(uris: &[&str]) -> Option<std::path::PathBuf> {
    uris.first().and_then(|uri| file_path_of_uri(uri))
}

/// The local path of a file:// portal URI, percent-decoded.
pub fn file_path_of_uri(uri: &str) -> Option<std::path::PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(value) = u8::from_str_radix(&rest[index + 1..index + 3], 16) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    Some(std::path::PathBuf::from(
        String::from_utf8_lossy(&out).into_owned(),
    ))
}

#[cfg(target_os = "linux")]
fn spawn_portal_thread(work: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new()
        .name("toolkit-portal".into())
        .spawn(work)
        .is_ok()
}

/// Registers every planned shortcut through the GlobalShortcuts portal on
/// a background thread. The generation supersedes the previous thread:
/// when it changes, the old session is dropped and its bindings go away.
#[cfg(target_os = "linux")]
pub fn spawn_portal_shortcuts(
    events: std::sync::mpsc::Sender<ShellEvent>,
    plan: Vec<ShortcutPlan>,
    refusals: Vec<String>,
    window_ms: u16,
    generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
) -> Result<(), String> {
    let failure_events = events.clone();
    let started = spawn_portal_thread(move || {
        for refusal in &refusals {
            let _ = failure_events.send(ShellEvent::Notice(refusal.clone()));
        }
        let mine = generation.load(std::sync::atomic::Ordering::SeqCst);
        let runtime = match tokio::runtime::Runtime::new() {
            Ok(runtime) => runtime,
            Err(error) => {
                let _ = failure_events
                    .send(ShellEvent::Notice(registration_notice(&error.to_string())));
                return;
            }
        };
        if let Err(detail) = runtime.block_on(run_portal_shortcuts(
            events,
            &plan,
            u64::from(window_ms),
            &generation,
            mine,
        )) {
            if generation.load(std::sync::atomic::Ordering::SeqCst) == mine {
                let _ = failure_events.send(ShellEvent::Notice(registration_notice(&detail)));
            }
        }
    });
    if started {
        Ok(())
    } else {
        Err("could not start the portal thread".to_string())
    }
}

#[cfg(target_os = "linux")]
fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(target_os = "linux")]
async fn run_portal_shortcuts(
    events: std::sync::mpsc::Sender<ShellEvent>,
    plan: &[ShortcutPlan],
    window_ms: u64,
    generation: &std::sync::Arc<std::sync::atomic::AtomicU64>,
    mine: u64,
) -> Result<(), String> {
    use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
    use ashpd::desktop::CreateSessionOptions;
    use futures_util::StreamExt;

    let describe = |error: ashpd::Error| error.to_string();
    let proxy = GlobalShortcuts::new().await.map_err(describe)?;
    let session = proxy
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(describe)?;
    let descriptions = [
        (BAR_SHORTCUT_ID, "Open the Bar"),
        (
            SELECTED_TEXT_SHORTCUT_ID,
            "Open the Popup for the copied text",
        ),
        (
            DOUBLE_PRESS_SHORTCUT_ID,
            "Open the Popup for the copied text (double press)",
        ),
    ];
    let shortcuts: Vec<NewShortcut> = plan
        .iter()
        .map(|planned| {
            let description = descriptions
                .iter()
                .find(|(id, _)| *id == planned.id)
                .map(|(_, description)| *description)
                .unwrap_or("Toolkit shortcut");
            NewShortcut::new(planned.id, description).preferred_trigger(planned.trigger.as_str())
        })
        .collect();
    let bound = proxy
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await
        .map_err(describe)?
        .response()
        .map_err(describe)?;
    if !bound
        .shortcuts()
        .iter()
        .any(|shortcut| shortcut.id() == BAR_SHORTCUT_ID)
    {
        return Err("the desktop did not bind the Bar shortcut".to_string());
    }
    let mut activated = proxy.receive_activated().await.map_err(describe)?;
    let mut counter = PressCounter::new(window_ms);
    loop {
        if generation.load(std::sync::atomic::Ordering::SeqCst) != mine {
            return Ok(());
        }
        let tick = tokio::time::sleep(std::time::Duration::from_millis(25));
        tokio::pin!(tick);
        tokio::select! {
            next = activated.next() => {
                let Some(activated) = next else {
                    return Err("the shortcut portal stream ended".to_string());
                };
                if generation.load(std::sync::atomic::Ordering::SeqCst) != mine {
                    return Ok(());
                }
                let event = if activated.shortcut_id() == DOUBLE_PRESS_SHORTCUT_ID {
                    match counter.on_press(now_ms()) {
                        PressOutcome::DoubleFired => Some(ShellEvent::DoubleChordHotkey),
                        PressOutcome::FirstPending => None,
                    }
                } else {
                    event_for_shortcut(activated.shortcut_id())
                };
                if let Some(event) = event {
                    if events.send(event).is_err() {
                        return Ok(());
                    }
                }
            }
            _ = &mut tick => {
                if counter.poll_expiry(now_ms()) {
                    if events.send(ShellEvent::SelectedTextHotkey).is_err() {
                        return Ok(());
                    }
                }
            }
        }
    }
}

/// Asks the Screenshot portal to let the user delimit a Capture on a
/// background thread; the Capture (or a notice) arrives as a shell event.
#[cfg(target_os = "linux")]
pub fn spawn_capture_request(events: std::sync::mpsc::Sender<ShellEvent>) -> bool {
    spawn_portal_thread(move || {
        let Ok(runtime) = tokio::runtime::Runtime::new() else {
            let _ = events.send(ShellEvent::Notice(format!(
                "{} (no async runtime)",
                unavailable_notice("Capture")
            )));
            return;
        };
        runtime.block_on(run_capture_request(events));
    })
}

#[cfg(target_os = "linux")]
async fn run_capture_request(events: std::sync::mpsc::Sender<ShellEvent>) {
    use ashpd::desktop::screenshot::Screenshot;

    let describe = |error: ashpd::Error| error.to_string();
    let capture = async {
        let shot = Screenshot::request()
            .interactive(true)
            .send()
            .await
            .map_err(describe)?
            .response()
            .map_err(describe)?;
        let path = file_path_of_uri(shot.uri().as_str())
            .ok_or_else(|| "the portal returned no file path".to_string())?;
        capture_from_file(&path).ok_or_else(|| "the portal image could not be read".to_string())
    }
    .await;
    let event = match capture {
        Ok(capture) => ShellEvent::CaptureDelimited {
            capture,
            at: crate::selection::Point { x: 0, y: 0 },
        },
        Err(detail) => ShellEvent::Notice(format!("{} ({detail})", unavailable_notice("Capture"))),
    };
    let _ = events.send(event);
}

/// Asks the FileChooser portal for one SVG file, on a background
/// thread like the Capture request, and waits for the user's choice:
/// the Windows picker blocks the same way while its dialog is open.
#[cfg(target_os = "linux")]
pub fn pick_svg_file_blocking() -> Option<std::path::PathBuf> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let started = spawn_portal_thread(move || {
        let picked = (|| {
            let runtime = tokio::runtime::Runtime::new().ok()?;
            runtime.block_on(run_pick_svg())
        })();
        let _ = sender.send(picked);
    });
    if !started {
        return None;
    }
    receiver.recv().ok().flatten()
}

#[cfg(target_os = "linux")]
async fn run_pick_svg() -> Option<std::path::PathBuf> {
    use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};

    let picked = SelectedFiles::open_file()
        .title("Choose an SVG icon")
        .filter(
            FileFilter::new("SVG images")
                .mimetype("image/svg+xml")
                .glob("*.svg"),
        )
        .send()
        .await
        .ok()?
        .response()
        .ok()?;
    let uris: Vec<&str> = picked.uris().iter().map(|uri| uri.as_str()).collect();
    svg_path_from_uris(&uris)
}

/// Whether a StatusNotifierWatcher owns the session bus. Goes through
/// ashpd's re-exported zbus, so no new dependency is needed.
#[cfg(target_os = "linux")]
async fn tray_watcher_present() -> bool {
    let Ok(connection) = ashpd::zbus::Connection::session().await else {
        return false;
    };
    let Ok(message) = connection
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &"org.kde.StatusNotifierWatcher",
        )
        .await
    else {
        return false;
    };
    message.body().deserialize::<bool>().unwrap_or(false)
}

/// Checks once, on a background thread, whether the tray watcher exists;
/// its absence arrives as a one-time notice.
#[cfg(target_os = "linux")]
pub fn spawn_tray_watcher_check(events: std::sync::mpsc::Sender<ShellEvent>) -> bool {
    spawn_portal_thread(move || {
        let Ok(runtime) = tokio::runtime::Runtime::new() else {
            return;
        };
        if !runtime.block_on(tray_watcher_present()) {
            let _ = events.send(ShellEvent::Notice(tray_watcher_notice()));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{
        capture_from_png, copy_first_notice, event_for_portal_id, event_for_shortcut,
        file_path_of_uri, is_ctrl_c, portal_trigger, registration_notice, shortcut_plan,
        tray_watcher_notice, unavailable_notice, PressCounter, PressOutcome, BAR_PORTAL_ID,
        SELECTED_TEXT_PORTAL_ID,
    };
    use crate::hotkeys::{Chord, Hotkeys};
    use crate::settings::Sequences;
    use std::io::Cursor;

    #[test]
    fn the_plan_binds_bar_selected_text_and_the_dedicated_chord() {
        let (plan, refusals) = shortcut_plan(&Hotkeys::default(), &Sequences::default());
        let ids: Vec<&str> = plan.iter().map(|planned| planned.id).collect();
        assert_eq!(ids, ["bar", "selected-text", "double-press"]);
        assert_eq!(plan[0].trigger, "ALT+space");
        assert_eq!(plan[1].trigger, "CTRL+ALT+w");
        assert_eq!(plan[2].trigger, "CTRL+ALT+c");
        assert!(refusals.is_empty());
        assert!(matches!(
            event_for_shortcut("bar"),
            Some(crate::ShellEvent::Hotkey)
        ));
        assert!(matches!(
            event_for_shortcut("selected-text"),
            Some(crate::ShellEvent::SelectedTextHotkey)
        ));
        assert!(matches!(
            event_for_portal_id(BAR_PORTAL_ID),
            Some(crate::ShellEvent::Hotkey)
        ));
        assert!(matches!(
            event_for_portal_id(SELECTED_TEXT_PORTAL_ID),
            Some(crate::ShellEvent::SelectedTextHotkey)
        ));
        assert!(event_for_shortcut("ctrl-c").is_none());
        assert!(event_for_shortcut("double-press").is_none());
        assert!(event_for_portal_id(99).is_none());
    }

    #[test]
    fn the_plan_binds_the_configured_bar_chord() {
        let hotkeys = Hotkeys {
            bar: Chord::parse("Ctrl+Alt+B").expect("chord"),
            ..Hotkeys::default()
        };
        let (plan, _) = shortcut_plan(&hotkeys, &Sequences::default());
        assert_eq!(plan[0].id, "bar");
        assert_eq!(plan[0].trigger, "CTRL+ALT+b");
    }

    #[test]
    fn ctrl_c_is_never_bound_and_a_disabled_sequence_binds_no_double_press() {
        let hotkeys = Hotkeys {
            double_press: Chord::parse("Ctrl+C").expect("chord"),
            ..Hotkeys::default()
        };
        let (plan, refusals) = shortcut_plan(&hotkeys, &Sequences::default());
        assert!(plan.iter().all(|planned| planned.id != "double-press"));
        assert_eq!(refusals.len(), 1);
        assert!(refusals[0].contains("Ctrl+C"));
        let (plan, refusals) = shortcut_plan(
            &Hotkeys::default(),
            &Sequences {
                enabled: false,
                ..Sequences::default()
            },
        );
        assert!(plan.iter().all(|planned| planned.id != "double-press"));
        assert!(refusals.is_empty());
        assert!(is_ctrl_c(&Chord::parse("Ctrl+C").expect("chord")));
        assert!(!is_ctrl_c(&Chord::parse("Ctrl+Alt+C").expect("chord")));
    }

    #[test]
    fn a_chord_maps_to_its_portal_trigger() {
        assert_eq!(
            portal_trigger(&Chord::parse("Alt+Space").expect("chord")),
            "ALT+space"
        );
        assert_eq!(
            portal_trigger(&Chord::parse("Ctrl+Shift+L").expect("chord")),
            "CTRL+SHIFT+l"
        );
        assert_eq!(
            portal_trigger(&Chord::parse("Ctrl+Alt+F5").expect("chord")),
            "CTRL+ALT+F5"
        );
    }

    #[test]
    fn notices_name_the_copy_first_flow_and_the_missing_watcher() {
        assert_eq!(
            unavailable_notice("the Loupe"),
            "the Loupe is unavailable on this desktop"
        );
        assert!(registration_notice("no portal").contains("no portal"));
        assert!(copy_first_notice().contains("Copy some text first"));
        assert!(tray_watcher_notice().contains("StatusNotifierWatcher"));
        assert!(tray_watcher_notice().contains("AppIndicator"));
    }

    #[test]
    fn two_presses_inside_the_window_fire_once_and_a_late_press_starts_over() {
        let mut counter = PressCounter::new(300);
        assert_eq!(counter.on_press(1_000), PressOutcome::FirstPending);
        assert!(!counter.poll_expiry(1_300), "the window edge is still open");
        assert_eq!(counter.on_press(1_300), PressOutcome::DoubleFired);
        assert!(
            !counter.poll_expiry(5_000),
            "a double press consumes the first press"
        );
        assert_eq!(counter.on_press(2_000), PressOutcome::FirstPending);
        assert_eq!(counter.on_press(2_301), PressOutcome::FirstPending);
        assert!(
            counter.poll_expiry(2_602),
            "the second single expires on its own window"
        );
    }

    #[test]
    fn a_single_press_fires_only_after_the_window() {
        let mut counter = PressCounter::new(300);
        assert_eq!(counter.on_press(0), PressOutcome::FirstPending);
        assert!(!counter.poll_expiry(299));
        assert!(!counter.poll_expiry(300));
        assert!(counter.poll_expiry(301));
        assert!(!counter.poll_expiry(1_000), "expiry fires once");
    }

    #[test]
    fn a_fake_portal_image_becomes_a_capture() {
        let image = image::RgbaImage::from_pixel(2, 1, image::Rgba([255, 0, 0, 255]));
        let mut png = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("png");
        let capture = capture_from_png(&png).expect("a Capture");
        assert_eq!((capture.width, capture.height), (2, 1));
        assert_eq!(capture.rgba, vec![255, 0, 0, 255, 255, 0, 0, 255]);
        assert_eq!(capture_from_png(b"not an image"), None);
    }

    #[test]
    fn the_picked_svg_is_the_first_file_uri_or_nothing() {
        use super::svg_path_from_uris;
        assert_eq!(
            svg_path_from_uris(&["file:///tmp/icon.svg", "file:///tmp/other.svg"]),
            Some(std::path::PathBuf::from("/tmp/icon.svg"))
        );
        assert_eq!(svg_path_from_uris(&[]), None);
        assert_eq!(svg_path_from_uris(&["https://example.com/icon.svg"]), None);
    }

    #[test]
    fn a_portal_file_uri_becomes_a_path() {
        assert_eq!(
            file_path_of_uri("file:///tmp/my%20capture.png"),
            Some(std::path::PathBuf::from("/tmp/my capture.png"))
        );
        assert_eq!(file_path_of_uri("https://example.com/x.png"), None);
    }
}
