//! The in-memory Clipboard and Captures lists: caps, eviction, previews and
//! PNG storage. Nothing here touches disk; a new Shell starts empty.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::Cursor;
use std::rc::Rc;

use crate::capture::Capture;
use crate::routing::{Mode, ResultProvider, Row, RowAction, RowKind};
use crate::selection::ClipboardPayload;

/// One Clipboard change handed from the platform to the Shell, in poll order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardObservation {
    /// The platform clipboard sequence number; 0 means "no sequence known".
    pub sequence: u32,
    /// The producer marked the content excluded from history/cloud copies.
    pub sensitive: bool,
    pub payload: ClipboardPayload,
}

/// One kept Clipboard copy. Images are PNG-encoded at capture time so many
/// screenshots cannot balloon memory as raw pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardEntry {
    Text(String),
    Image {
        png: Vec<u8>,
        width: u32,
        height: u32,
    },
}

/// One kept Capture, PNG-encoded like a Clipboard image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredCapture {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

const MAX_CAP: usize = 200;

/// The two memory-only lists behind the Clipboard and Capture Bar modes.
#[derive(Clone, Debug)]
pub struct History {
    clipboard: VecDeque<ClipboardEntry>,
    captures: VecDeque<StoredCapture>,
    clipboard_cap: usize,
    capture_cap: usize,
    monitoring: bool,
}

impl Default for History {
    fn default() -> Self {
        Self::new(20, 10)
    }
}

impl History {
    pub fn new(clipboard_cap: usize, capture_cap: usize) -> Self {
        Self {
            clipboard: VecDeque::new(),
            captures: VecDeque::new(),
            clipboard_cap: clipboard_cap.min(MAX_CAP),
            capture_cap: capture_cap.min(MAX_CAP),
            monitoring: true,
        }
    }

    pub fn monitoring(&self) -> bool {
        self.monitoring
    }

    pub fn set_monitoring(&mut self, monitoring: bool) {
        self.monitoring = monitoring;
    }

    pub fn caps(&self) -> (usize, usize) {
        (self.clipboard_cap, self.capture_cap)
    }

    /// Applies new caps, evicting the oldest entries beyond them. 0 disables.
    pub fn set_caps(&mut self, clipboard_cap: usize, capture_cap: usize) {
        self.clipboard_cap = clipboard_cap.min(MAX_CAP);
        self.capture_cap = capture_cap.min(MAX_CAP);
        truncate(&mut self.clipboard, self.clipboard_cap);
        truncate(&mut self.captures, self.capture_cap);
    }

    /// Records a copy newest-first; an identical older copy moves to the
    /// front instead of duplicating, so re-copying never grows the list.
    pub fn record_clipboard(&mut self, entry: ClipboardEntry) -> bool {
        if self.clipboard_cap == 0 {
            return false;
        }
        if let Some(index) = self.clipboard.iter().position(|kept| kept == &entry) {
            let entry = self.clipboard.remove(index).expect("position found");
            self.clipboard.push_front(entry);
            return true;
        }
        self.clipboard.push_front(entry);
        truncate(&mut self.clipboard, self.clipboard_cap);
        true
    }

    /// Converts a platform payload into a stored entry, if it is keepable.
    pub fn entry_from_payload(payload: &ClipboardPayload) -> Option<ClipboardEntry> {
        match payload {
            ClipboardPayload::Text(text) if !text.is_empty() => {
                Some(ClipboardEntry::Text(text.clone()))
            }
            ClipboardPayload::Image {
                width,
                height,
                bytes,
            } => {
                let (width, height) = (u32::try_from(*width).ok()?, u32::try_from(*height).ok()?);
                let png = encode_png(width, height, bytes)?;
                Some(ClipboardEntry::Image { png, width, height })
            }
            _ => None,
        }
    }

    pub fn record_capture(&mut self, capture: &Capture) -> bool {
        if self.capture_cap == 0 {
            return false;
        }
        let Some(png) = encode_png(capture.width, capture.height, &capture.rgba) else {
            return false;
        };
        self.captures.push_front(StoredCapture {
            png,
            width: capture.width,
            height: capture.height,
        });
        truncate(&mut self.captures, self.capture_cap);
        true
    }

    pub fn clipboard_len(&self) -> usize {
        self.clipboard.len()
    }

    pub fn captures_len(&self) -> usize {
        self.captures.len()
    }

    pub fn clipboard_at(&self, index: usize) -> Option<ClipboardEntry> {
        self.clipboard.get(index).cloned()
    }

    /// Moves the entry at `index` (newest-first) to the front, for a re-copy.
    pub fn touch_clipboard(&mut self, index: usize) -> Option<ClipboardEntry> {
        let entry = self.clipboard.remove(index)?;
        self.clipboard.push_front(entry.clone());
        Some(entry)
    }

    /// The Capture at `index` (newest-first), decoded for its Popup actions.
    pub fn capture_at(&self, index: usize) -> Option<Capture> {
        self.captures
            .get(index)
            .and_then(|stored| decode_png(&stored.png))
    }

    pub fn clipboard_rows(&self) -> Vec<Row> {
        if !self.monitoring {
            return vec![Row::new(
                RowKind::Clipboard,
                "Clipboard monitoring is unavailable",
                "Copies cannot be listed on this system",
                RowAction::Stub,
            )];
        }
        if self.clipboard.is_empty() {
            return vec![Row::new(
                RowKind::Clipboard,
                "No copies yet",
                "Copy something and it appears here",
                RowAction::Stub,
            )];
        }
        self.clipboard
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry {
                ClipboardEntry::Text(text) => Row::new(
                    RowKind::Clipboard,
                    preview(text),
                    "Copy again",
                    RowAction::RecopyClipboard(index),
                ),
                ClipboardEntry::Image { width, height, .. } => Row::new(
                    RowKind::Clipboard,
                    format!("Image {width}x{height}"),
                    "Copy image again",
                    RowAction::RecopyClipboard(index),
                ),
            })
            .collect()
    }

    pub fn capture_rows(&self) -> Vec<Row> {
        if self.captures.is_empty() {
            return vec![Row::new(
                RowKind::Capture,
                "No Captures yet",
                "Captured areas appear here",
                RowAction::Stub,
            )];
        }
        self.captures
            .iter()
            .enumerate()
            .map(|(index, stored)| {
                Row::new(
                    RowKind::Capture,
                    format!("Capture {}x{}", stored.width, stored.height),
                    "Open actions",
                    RowAction::ReopenCapture(index),
                )
            })
            .collect()
    }
}

fn truncate<T>(list: &mut VecDeque<T>, cap: usize) {
    while list.len() > cap {
        list.pop_back();
    }
}

/// First line of the text, elided past 60 characters.
pub fn preview(text: &str) -> String {
    let first = text.lines().next().unwrap_or("").trim();
    if first.is_empty() {
        return "(empty text)".to_string();
    }
    const LIMIT: usize = 60;
    if first.chars().count() > LIMIT {
        let elided: String = first.chars().take(LIMIT).collect();
        format!("{elided}\u{2026}")
    } else {
        first.to_string()
    }
}

/// The producer opt-outs: a format value of 0 excludes the content. Absent
/// formats (None) exclude nothing.
pub fn producer_excluded(can_include_in_history: Option<i32>, can_upload: Option<i32>) -> bool {
    can_include_in_history == Some(0) || can_upload == Some(0)
}

/// PNG-encodes top-down RGBA; None when the buffer is not exactly w*h*4.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    if rgba.len() != width as usize * height as usize * 4 {
        return None;
    }
    let image = image::RgbaImage::from_raw(width, height, rgba.to_vec())?;
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(png)
}

/// Decodes a stored PNG back to a Capture in RGBA pixels.
pub fn decode_png(png: &[u8]) -> Option<Capture> {
    let decoded = image::load_from_memory(png).ok()?.to_rgba8();
    let (width, height) = (decoded.width(), decoded.height());
    Some(Capture {
        width,
        height,
        rgba: decoded.into_raw(),
    })
}

/// Clipboard Bar mode (p + space) over the shared memory-only History.
pub struct ClipboardProvider(pub Rc<RefCell<History>>);

impl ResultProvider for ClipboardProvider {
    fn mode(&self) -> Option<Mode> {
        Some(Mode::Clipboard)
    }

    fn leading(&self, _query: &str) -> Option<Row> {
        None
    }

    fn mode_rows(&self, _query: &str) -> Vec<Row> {
        self.0.borrow().clipboard_rows()
    }
}

/// Capture Bar mode (x + space) over the same History.
pub struct CaptureProvider(pub Rc<RefCell<History>>);

impl ResultProvider for CaptureProvider {
    fn mode(&self) -> Option<Mode> {
        Some(Mode::Capture)
    }

    fn leading(&self, _query: &str) -> Option<Row> {
        None
    }

    fn mode_rows(&self, _query: &str) -> Vec<Row> {
        self.0.borrow().capture_rows()
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_png, encode_png, producer_excluded, History};
    use crate::capture::Capture;
    use crate::routing::RowAction;
    use crate::selection::ClipboardPayload;

    fn text_entry(text: &str) -> crate::history::ClipboardEntry {
        crate::history::ClipboardEntry::Text(text.to_string())
    }

    fn solid(width: u32, height: u32, pixel: [u8; 4]) -> Capture {
        Capture {
            width,
            height,
            rgba: pixel.repeat(width as usize * height as usize),
        }
    }

    #[test]
    fn clipboard_evicts_oldest_first_at_the_cap() {
        let mut history = History::new(2, 10);
        history.record_clipboard(text_entry("one"));
        history.record_clipboard(text_entry("two"));
        history.record_clipboard(text_entry("three"));

        assert_eq!(history.clipboard_len(), 2);
        assert_eq!(history.clipboard_at(0), Some(text_entry("three")));
        assert_eq!(history.clipboard_at(1), Some(text_entry("two")));
    }

    #[test]
    fn a_zero_cap_disables_the_list_and_lowering_a_cap_evicts() {
        let mut history = History::new(0, 0);
        assert!(!history.record_clipboard(text_entry("one")));
        assert!(!history.record_capture(&solid(1, 1, [0, 0, 0, 255])));

        let mut history = History::new(5, 5);
        for index in 0..4 {
            history.record_clipboard(text_entry(&index.to_string()));
        }
        history.set_caps(2, 5);
        assert_eq!(history.clipboard_len(), 2);
        assert_eq!(history.clipboard_at(1), Some(text_entry("2")));
    }

    #[test]
    fn recopying_again_moves_to_front_without_duplicating() {
        let mut history = History::new(20, 10);
        history.record_clipboard(text_entry("one"));
        history.record_clipboard(text_entry("two"));

        assert_eq!(history.touch_clipboard(1), Some(text_entry("one")));
        assert_eq!(history.clipboard_len(), 2);
        assert_eq!(history.clipboard_at(0), Some(text_entry("one")));

        history.record_clipboard(text_entry("two"));
        assert_eq!(history.clipboard_len(), 2, "an identical copy dedupes");
        assert_eq!(history.clipboard_at(0), Some(text_entry("two")));
    }

    #[test]
    fn captures_evict_oldest_first_and_round_trip_through_png() {
        let mut history = History::new(20, 2);
        let first = solid(2, 1, [255, 0, 0, 255]);
        history.record_capture(&first);
        history.record_capture(&solid(1, 1, [0, 255, 0, 255]));
        history.record_capture(&solid(3, 1, [0, 0, 255, 255]));

        assert_eq!(history.captures_len(), 2);
        assert_eq!(history.capture_at(0).expect("newest").width, 3);
        let second = solid(1, 1, [0, 255, 0, 255]);
        assert_eq!(history.capture_at(1).expect("kept"), second);
    }

    #[test]
    fn producer_opt_out_values_exclude_the_content() {
        assert!(producer_excluded(Some(0), None));
        assert!(producer_excluded(None, Some(0)));
        assert!(!producer_excluded(Some(1), Some(1)));
        assert!(!producer_excluded(None, None));
    }

    #[test]
    fn payloads_convert_to_entries_and_files_convert_to_nothing() {
        let entry =
            History::entry_from_payload(&ClipboardPayload::Text("hi".to_string())).expect("text");
        assert_eq!(entry, text_entry("hi"));
        assert_eq!(History::entry_from_payload(&ClipboardPayload::Files), None);
        assert_eq!(History::entry_from_payload(&ClipboardPayload::Empty), None);

        let image = History::entry_from_payload(&ClipboardPayload::Image {
            width: 1,
            height: 1,
            bytes: vec![9, 8, 7, 255],
        })
        .expect("image");
        let crate::history::ClipboardEntry::Image { png, width, height } = image else {
            panic!("image entry");
        };
        assert_eq!((width, height), (1, 1));
        assert_eq!(decode_png(&png).expect("decode").rgba, vec![9, 8, 7, 255]);
    }

    #[test]
    fn previews_take_the_first_line_and_elide_long_text() {
        let mut history = History::new(20, 10);
        history.record_clipboard(text_entry("first line\nsecond"));
        history.record_clipboard(text_entry(&"x".repeat(90)));

        let rows = history.clipboard_rows();
        assert_eq!(rows[1].title, "first line");
        assert_eq!(rows[1].subtitle, "Copy again");
        assert_eq!(rows[1].action, RowAction::RecopyClipboard(1));
        assert_eq!(
            rows[0].title.chars().count(),
            61,
            "60 chars plus the ellipsis"
        );
        assert!(rows[0].title.ends_with('\u{2026}'));
    }

    #[test]
    fn an_unavailable_monitor_says_so_instead_of_an_empty_list() {
        let mut history = History::default();
        history.set_monitoring(false);

        let rows = history.clipboard_rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "Clipboard monitoring is unavailable");
    }

    #[test]
    fn png_encoding_refuses_a_truncated_buffer() {
        assert_eq!(encode_png(2, 2, &[0, 0, 0, 255]), None);
        assert!(encode_png(1, 1, &[0, 0, 0, 255]).is_some());
    }
}
