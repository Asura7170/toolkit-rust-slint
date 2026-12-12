//! Selection reading shared by drag selections and the already-selected
//! hotkey: UI Automation first, classic edit messages second, a simulated
//! copy only as the last resort. The platform primitives sit behind
//! `SelectionProbe` so the whole guard pipeline is tested with fakes.

use std::fmt;

/// A physical screen position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// A rectangle in physical screen pixels: the Popup window's bounds,
/// against which an outside press is judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl ScreenRect {
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x
            && point.x < self.x.saturating_add(self.width as i32)
            && point.y >= self.y
            && point.y < self.y.saturating_add(self.height as i32)
    }
}

/// An opaque handle to the window that owns a selection, for Replace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target(pub isize);

/// What the UI Automation pass found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiaRead {
    /// The element under the pointer is a password field: read nothing.
    Password,
    /// The element exposes selectable text; the text may be blank.
    Text(String),
    /// The element is a terminal: never simulate a copy there.
    Terminal,
    /// No text pattern and no guard hit; fall through to the next pass.
    NoSelection,
}

/// The control under the pointer, checked before any fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    ClassicEdit,
    Password,
    Terminal,
    Other,
}

/// A snapshot of the Clipboard taken before a simulated copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardPayload {
    Empty,
    Text(String),
    Image {
        width: usize,
        height: usize,
        bytes: Vec<u8>,
    },
    /// File lists are never overwritten by a simulated copy.
    Files,
    /// Anything the toolkit cannot restore byte for byte.
    Other,
}

impl ClipboardPayload {
    /// Only payloads the toolkit can put back justify a simulated copy.
    pub fn is_restorable(&self) -> bool {
        matches!(self, Self::Empty | Self::Text(_) | Self::Image { .. })
    }
}

/// Which pass produced the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    UiAutomation,
    ClassicEdit,
    SimulatedCopy,
}

impl fmt::Display for Source {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UiAutomation => write!(formatter, "UI Automation"),
            Self::ClassicEdit => write!(formatter, "edit control"),
            Self::SimulatedCopy => write!(formatter, "simulated copy"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub text: String,
    pub source: Source,
}

/// The live selection reported by the read-only platform query behind the
/// automatic Popup: its text, the end of its last line when the app exposes
/// rectangles, and whether it lives in a password field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentSelection {
    pub text: String,
    pub end: Option<Point>,
    pub password: bool,
    /// True when the selection lives in one of the toolkit's own windows.
    pub own_window: bool,
}

/// The raw platform operations the selection pipeline needs. The real
/// implementation is `win_selection`; tests use a scripted fake.
pub trait SelectionProbe {
    fn uia_selection(&self, point: Point) -> UiaRead;
    fn classic_selection(&self, point: Point) -> Option<String>;
    fn surface(&self, point: Point) -> Surface;
    fn clipboard_payload(&self) -> ClipboardPayload;
    fn simulate_copy(&mut self) -> Option<String>;
    fn restore_clipboard(&mut self, prior: &ClipboardPayload);

    /// The window at the point, for Replace gating.
    fn selection_target(&self, _point: Point) -> Option<Target> {
        None
    }
    /// True when the target still shows the same selected text at the point.
    fn selection_still_there(&self, _target: Target, _point: Point, _text: &str) -> bool {
        false
    }
    /// Focuses the target and types the replacement over the live selection.
    fn insert_into(&mut self, _target: Target, _text: &str) -> bool {
        false
    }

    /// The current text selection of the focused element, read without
    /// touching the Clipboard. None when the platform cannot report one.
    fn current_selection(&self) -> Option<CurrentSelection> {
        None
    }

    /// One finished mouse drag in Selection mode, if any.
    fn take_selection_release(&mut self) -> Option<Point> {
        None
    }
    /// One finished double-click, if any: a double-clicked word raises
    /// the automatic Popup at once, without the keyboard settle.
    fn take_double_click(&mut self) -> Option<Point> {
        None
    }
    /// One left press since the last poll, if any: the automatic Popup
    /// dismisses on a press outside its bounds (it never takes focus, so
    /// focus loss cannot dismiss it). The focused legacy Popup ignores it.
    fn take_mouse_press(&mut self) -> Option<Point> {
        None
    }
    fn escape_pressed(&self) -> bool {
        false
    }
    fn cursor(&self) -> Point {
        Point { x: 0, y: 0 }
    }
    /// True between the mouse-down and the release of a Selection mode drag.
    fn dragging(&self) -> bool {
        false
    }
}

/// Reads a selection with the documented order and hard guards:
/// UI Automation TextPattern, classic edit messages, then a simulated copy
/// whose prior Clipboard text or image is restored.
pub fn read_selection(probe: &mut impl SelectionProbe, point: Point) -> Option<Selection> {
    let mut terminal = false;
    match probe.uia_selection(point) {
        UiaRead::Password => return None,
        UiaRead::Text(text) => {
            if let Some(selection) = normalized(text, Source::UiAutomation) {
                return Some(selection);
            }
        }
        UiaRead::Terminal => terminal = true,
        UiaRead::NoSelection => {}
    }

    let surface = probe.surface(point);
    if surface == Surface::Password {
        return None;
    }
    terminal |= surface == Surface::Terminal;

    if let Some(text) = probe.classic_selection(point) {
        if let Some(selection) = normalized(text, Source::ClassicEdit) {
            return Some(selection);
        }
    }

    if terminal {
        return None;
    }

    let prior = probe.clipboard_payload();
    if !prior.is_restorable() {
        return None;
    }
    let copied = probe.simulate_copy();
    probe.restore_clipboard(&prior);
    copied.and_then(|text| normalized(text, Source::SimulatedCopy))
}

fn normalized(text: String, source: Source) -> Option<Selection> {
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(Selection { text, source })
}

#[cfg(test)]
mod tests {
    use super::{
        read_selection, ClipboardPayload, Point, SelectionProbe, Source, Surface, Target, UiaRead,
    };

    struct Probe {
        uia: UiaRead,
        classic: Option<String>,
        surface: Surface,
        clipboard: ClipboardPayload,
        copied: Option<String>,
        target: Option<Target>,
        simulate_calls: usize,
        restored: Vec<ClipboardPayload>,
    }

    impl Probe {
        fn with_clipboard(clipboard: ClipboardPayload) -> Self {
            Self {
                uia: UiaRead::NoSelection,
                classic: None,
                surface: Surface::Other,
                clipboard,
                copied: Some("copied text".to_string()),
                target: Some(Target(7)),
                simulate_calls: 0,
                restored: Vec::new(),
            }
        }
    }

    impl SelectionProbe for Probe {
        fn uia_selection(&self, _point: Point) -> UiaRead {
            self.uia.clone()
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

        fn simulate_copy(&mut self) -> Option<String> {
            self.simulate_calls += 1;
            self.copied.clone()
        }

        fn restore_clipboard(&mut self, prior: &ClipboardPayload) {
            self.restored.push(prior.clone());
        }

        fn selection_target(&self, _point: Point) -> Option<Target> {
            self.target
        }
    }

    fn point() -> Point {
        Point { x: 100, y: 200 }
    }

    #[test]
    fn a_password_element_reads_nothing_even_when_other_passes_have_text() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Text("prior".to_string()));
        probe.uia = UiaRead::Password;
        probe.classic = Some("secret".to_string());
        probe.copied = Some("also secret".to_string());

        let selection = read_selection(&mut probe, point());

        assert_eq!(selection, None);
        assert_eq!(
            probe.simulate_calls, 0,
            "a password never falls back to a copy"
        );
        assert!(probe.restored.is_empty());
    }

    #[test]
    fn a_classic_password_surface_reads_nothing() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Text("prior".to_string()));
        probe.surface = Surface::Password;
        probe.classic = Some("hunter2".to_string());

        assert_eq!(read_selection(&mut probe, point()), None);
        assert_eq!(probe.simulate_calls, 0);
    }

    #[test]
    fn a_terminal_never_gets_a_simulated_copy() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Text("prior".to_string()));
        probe.surface = Surface::Terminal;

        assert_eq!(read_selection(&mut probe, point()), None);
        assert_eq!(
            probe.simulate_calls, 0,
            "Ctrl+C in a terminal is an interrupt"
        );
        assert!(probe.restored.is_empty());
    }

    #[test]
    fn terminal_text_exposed_by_ui_automation_is_read_without_a_copy() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Text("prior".to_string()));
        probe.uia = UiaRead::Text("terminal selection".to_string());
        probe.surface = Surface::Terminal;

        let selection = read_selection(&mut probe, point()).expect("text");

        assert_eq!(selection.text, "terminal selection");
        assert_eq!(selection.source, Source::UiAutomation);
        assert_eq!(probe.simulate_calls, 0);
    }

    #[test]
    fn a_file_clipboard_blocks_the_simulated_copy() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Files);

        assert_eq!(read_selection(&mut probe, point()), None);
        assert_eq!(probe.simulate_calls, 0, "a file list is never overwritten");
        assert!(probe.restored.is_empty());
    }

    #[test]
    fn an_unrestorable_clipboard_payload_blocks_the_simulated_copy() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Other);

        assert_eq!(read_selection(&mut probe, point()), None);
        assert_eq!(probe.simulate_calls, 0);
    }

    #[test]
    fn uia_text_wins_over_the_other_passes_and_is_trimmed() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Text("prior".to_string()));
        probe.uia = UiaRead::Text("  from uia  ".to_string());
        probe.classic = Some("from the edit".to_string());

        let selection = read_selection(&mut probe, point()).expect("text");

        assert_eq!(selection.text, "from uia");
        assert_eq!(selection.source, Source::UiAutomation);
        assert_eq!(probe.simulate_calls, 0);
    }

    #[test]
    fn a_classic_edit_selection_is_used_second() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Text("prior".to_string()));
        probe.surface = Surface::ClassicEdit;
        probe.classic = Some("from the edit".to_string());

        let selection = read_selection(&mut probe, point()).expect("text");

        assert_eq!(selection.text, "from the edit");
        assert_eq!(selection.source, Source::ClassicEdit);
        assert_eq!(probe.simulate_calls, 0);
    }

    #[test]
    fn the_simulated_copy_is_the_last_resort_and_the_prior_text_is_restored() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Text("prior text".to_string()));
        probe.copied = Some(" copied by Ctrl+C ".to_string());

        let selection = read_selection(&mut probe, point()).expect("text");

        assert_eq!(selection.text, "copied by Ctrl+C");
        assert_eq!(selection.source, Source::SimulatedCopy);
        assert_eq!(probe.simulate_calls, 1);
        assert_eq!(
            probe.restored,
            [ClipboardPayload::Text("prior text".to_string())]
        );
    }

    #[test]
    fn an_image_clipboard_is_restored_after_the_simulated_copy() {
        let image = ClipboardPayload::Image {
            width: 2,
            height: 1,
            bytes: vec![1, 2, 3, 4, 5, 6, 7, 8],
        };
        let mut probe = Probe::with_clipboard(image.clone());

        let selection = read_selection(&mut probe, point()).expect("text");

        assert_eq!(selection.source, Source::SimulatedCopy);
        assert_eq!(probe.restored, [image]);
    }

    #[test]
    fn an_empty_clipboard_allows_the_simulated_copy() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Empty);

        let selection = read_selection(&mut probe, point()).expect("text");

        assert_eq!(selection.text, "copied text");
        assert_eq!(probe.restored, [ClipboardPayload::Empty]);
    }

    #[test]
    fn blank_selections_are_ignored_at_every_pass() {
        let mut probe = Probe::with_clipboard(ClipboardPayload::Text("prior".to_string()));
        probe.uia = UiaRead::Text("   \n".to_string());
        probe.classic = Some("\t".to_string());
        probe.copied = Some(" ".to_string());

        assert_eq!(read_selection(&mut probe, point()), None);
        assert_eq!(
            probe.simulate_calls, 1,
            "the copy ran, but its text was blank"
        );
    }
}
