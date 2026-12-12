//! Linux desktop portals: the pure seams plus the ashpd calls behind them.

use std::path::Path;

use crate::capture::Capture;
use crate::hotkeys::Chord;
use crate::ShellEvent;

/// The one shortcut id bound through the GlobalShortcuts portal.
pub const BAR_SHORTCUT_ID: &str = "bar";
/// The platform-neutral id the Bar shortcut answers to.
pub const BAR_PORTAL_ID: u32 = 1;

/// The shortcut ids the portal registration binds: the Bar only. There are
/// no sequences on this path, and Ctrl+C is never bound.
pub fn shortcut_ids() -> [&'static str; 1] {
    [BAR_SHORTCUT_ID]
}

/// The portal trigger for a chord, e.g. `ALT+space` for Alt+Space.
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

/// The shell event a portal shortcut id stands for, if any.
pub fn event_for_shortcut(id: &str) -> Option<ShellEvent> {
    (id == BAR_SHORTCUT_ID).then_some(ShellEvent::Hotkey)
}
pub fn event_for_portal_id(id: u32) -> Option<ShellEvent> {
    (id == BAR_PORTAL_ID).then_some(ShellEvent::Hotkey)
}

/// The notice shown where a capability cannot work on this desktop.
pub fn unavailable_notice(capability: &str) -> String {
    format!("{capability} is unavailable on this desktop")
}

/// The notice shown when the Bar hotkey registration failed.
pub fn registration_notice(detail: &str) -> String {
    format!("The Bar hotkey could not be registered ({detail}). The Bar still opens from the tray icon.")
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

/// The local path of a `file://` portal URI, percent-decoded.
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

/// Registers the Bar shortcut through the GlobalShortcuts portal on a
/// background thread; activations and failures arrive as shell events.
#[cfg(target_os = "linux")]
pub fn spawn_bar_shortcut(events: std::sync::mpsc::Sender<ShellEvent>) -> Result<(), String> {
    let failure_events = events.clone();
    let started = spawn_portal_thread(move || {
        let runtime = match tokio::runtime::Runtime::new() {
            Ok(runtime) => runtime,
            Err(error) => {
                let _ = failure_events
                    .send(ShellEvent::Notice(registration_notice(&error.to_string())));
                return;
            }
        };
        if let Err(detail) = runtime.block_on(run_bar_shortcut(events)) {
            let _ = failure_events.send(ShellEvent::Notice(registration_notice(&detail)));
        }
    });
    if started {
        Ok(())
    } else {
        Err("could not start the portal thread".to_string())
    }
}

/// Asks the Screenshot portal to let the user delimit a Capture on a
/// background thread; the Capture (or a notice) arrives as a shell event.
#[cfg(target_os = "linux")]
pub fn spawn_screenshot(events: std::sync::mpsc::Sender<ShellEvent>) -> bool {
    spawn_portal_thread(move || {
        let Ok(runtime) = tokio::runtime::Runtime::new() else {
            let _ = events.send(ShellEvent::Notice(format!(
                "{} (no async runtime)",
                unavailable_notice("Capture")
            )));
            return;
        };
        runtime.block_on(run_screenshot(events));
    })
}

#[cfg(target_os = "linux")]
async fn run_bar_shortcut(events: std::sync::mpsc::Sender<ShellEvent>) -> Result<(), String> {
    use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
    use ashpd::desktop::CreateSessionOptions;
    use futures_util::StreamExt;

    let describe = |error: ashpd::Error| error.to_string();
    let proxy = GlobalShortcuts::new().await.map_err(describe)?;
    let session = proxy
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(describe)?;
    let trigger = portal_trigger(&Chord::parse("Alt+Space").expect("Alt+Space parses"));
    let shortcut =
        NewShortcut::new(BAR_SHORTCUT_ID, "Open the Bar").preferred_trigger(trigger.as_str());
    let bound = proxy
        .bind_shortcuts(&session, &[shortcut], None, Default::default())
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
    while let Some(activated) = activated.next().await {
        if let Some(event) = event_for_shortcut(activated.shortcut_id()) {
            if events.send(event).is_err() {
                break;
            }
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
async fn run_screenshot(events: std::sync::mpsc::Sender<ShellEvent>) {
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

#[cfg(test)]
mod tests {
    use super::{
        capture_from_png, event_for_portal_id, event_for_shortcut, file_path_of_uri,
        portal_trigger, registration_notice, shortcut_ids, unavailable_notice, BAR_PORTAL_ID,
    };
    use crate::hotkeys::Chord;
    use std::io::Cursor;

    #[test]
    fn only_the_bar_shortcut_is_bound_through_the_portal() {
        assert_eq!(shortcut_ids(), ["bar"]);
        assert!(matches!(
            event_for_shortcut("bar"),
            Some(crate::ShellEvent::Hotkey)
        ));
        assert!(matches!(
            event_for_portal_id(BAR_PORTAL_ID),
            Some(crate::ShellEvent::Hotkey)
        ));
        assert!(event_for_shortcut("ctrl-c").is_none());
        assert!(event_for_portal_id(99).is_none());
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
    fn an_unavailable_capability_says_so_by_name() {
        assert_eq!(
            unavailable_notice("the Loupe"),
            "the Loupe is unavailable on this desktop"
        );
        assert!(registration_notice("no portal").contains("no portal"));
    }

    #[test]
    fn a_fake_portal_image_becomes_a_capture() {
        let image = image::RgbaImage::from_pixel(2, 1, image::Rgba([255, 0, 0, 255]));
        let mut png = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("png");
        png.extend_from_slice(&[]);

        let capture = capture_from_png(&png).expect("a Capture");

        assert_eq!((capture.width, capture.height), (2, 1));
        assert_eq!(capture.rgba, vec![255, 0, 0, 255, 255, 0, 0, 255]);
        assert_eq!(capture_from_png(b"not an image"), None);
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
