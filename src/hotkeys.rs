//! Global hotkey chords: parsed from the Settings text, rendered back to it.

/// One global chord: modifiers plus a supported key, kept independent of any
/// platform crate so Settings and the shell logic stay testable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Canonical uppercase key token: `Q`, `1`, `F5`, `SPACE`.
    pub key: String,
}

impl Chord {
    /// `Ctrl+Shift+F5`, tolerant of case and spaces. A chord always needs at
    /// least one modifier, so a bare key can never hijack typing.
    pub fn parse(text: &str) -> Option<Self> {
        let tokens: Vec<&str> = text.split('+').map(str::trim).collect();
        let (key_token, modifier_tokens) = tokens.split_last()?;
        let key = normalize_key(key_token)?;
        if modifier_tokens.is_empty() {
            return None;
        }

        let mut chord = Self {
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            key,
        };
        for token in modifier_tokens {
            let slot = match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => &mut chord.ctrl,
                "alt" => &mut chord.alt,
                "shift" => &mut chord.shift,
                "win" | "super" | "meta" => &mut chord.win,
                _ => return None,
            };
            if std::mem::replace(slot, true) {
                return None;
            }
        }

        Some(chord)
    }

    pub fn to_text(&self) -> String {
        // Display form only; the stored key stays the uppercase token.
        let display_key = match self.key.as_str() {
            "SPACE" => "Space",
            "ENTER" => "Enter",
            "TAB" => "Tab",
            key => key,
        };
        let mut parts = Vec::new();
        for (set, name) in [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.win, "Win"),
        ] {
            if set {
                parts.push(name);
            }
        }
        parts.push(display_key);
        parts.join("+")
    }
}

fn normalize_key(token: &str) -> Option<String> {
    let token = token.to_ascii_uppercase();
    match token.as_str() {
        "SPACE" | "ENTER" | "TAB" => return Some(token),
        _ => {}
    }
    let mut chars = token.chars();
    if matches!((chars.next(), chars.next()), (Some(letter), None) if letter.is_ascii_alphanumeric())
    {
        return Some(token);
    }
    let digits = token.strip_prefix('F')?;
    let number: u8 = digits.parse().ok()?;
    (1..=12).contains(&number).then_some(token)
}

/// The global hotkeys for the Bar, the two Popup paths, the Capture
/// and the standalone Loupe. The Bar defaults to Alt+Space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hotkeys {
    /// Opens and closes the Bar.
    pub bar: Chord,
    pub selection_mode: Chord,
    pub selected_text: Chord,
    pub capture: Chord,
    pub loupe: Chord,
    /// The dedicated chord whose double press is counted on Linux; a
    /// single press fires after the window. Never Ctrl+C there.
    pub double_press: Chord,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            bar: chord(false, true, false, false, "SPACE"),
            selection_mode: chord(true, true, false, false, "Q"),
            selected_text: chord(true, true, false, false, "W"),
            capture: chord(true, true, false, false, "X"),
            loupe: chord(true, false, true, false, "L"),
            double_press: chord(true, true, false, false, "C"),
        }
    }
}

fn chord(ctrl: bool, alt: bool, shift: bool, win: bool, key: &str) -> Chord {
    Chord {
        ctrl,
        alt,
        shift,
        win,
        key: key.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Chord, Hotkeys};

    #[test]
    fn a_chord_parses_to_modifiers_and_a_key_and_round_trips() {
        for (text, ctrl, alt, shift, win, key) in [
            ("Ctrl+Alt+Q", true, true, false, false, "Q"),
            (" ctrl + shift + space ", true, false, true, false, "SPACE"),
            ("Win+F5", false, false, false, true, "F5"),
            ("Alt+Shift+1", false, true, true, false, "1"),
        ] {
            let chord = Chord::parse(text).expect(text);
            assert_eq!(
                chord,
                Chord {
                    ctrl,
                    alt,
                    shift,
                    win,
                    key: key.to_string()
                },
                "{text}"
            );
            assert_eq!(
                chord.to_text(),
                canonical(ctrl, alt, shift, win, key),
                "{text}"
            );
        }
    }

    fn canonical(ctrl: bool, alt: bool, shift: bool, win: bool, key: &str) -> String {
        let mut parts = Vec::new();
        if ctrl {
            parts.push("Ctrl");
        }
        if alt {
            parts.push("Alt");
        }
        if shift {
            parts.push("Shift");
        }
        if win {
            parts.push("Win");
        }
        parts.push(match key {
            "SPACE" => "Space",
            "ENTER" => "Enter",
            "TAB" => "Tab",
            key => key,
        });
        parts.join("+")
    }

    #[test]
    fn a_chord_needs_a_modifier_and_a_supported_key() {
        for text in [
            "Q",
            "Ctrl",
            "Ctrl+",
            "+Q",
            "Ctrl+Alt+F13",
            "Ctrl+Alt+Escape",
            "Ctrl+Alt+PrintScreen",
            "Ctrl+Alt",
            "Ctrl+Alt+Alt",
            "Ctrl+Alt+OO",
        ] {
            assert_eq!(Chord::parse(text), None, "{text}");
        }
    }

    #[test]
    fn punctuation_keys_are_not_supported() {
        assert_eq!(Chord::parse("Ctrl+Alt+;"), None);
    }

    #[test]
    fn the_defaults_are_comfortable_and_do_not_collide_with_alt_space() {
        let hotkeys = Hotkeys::default();
        assert_eq!(hotkeys.selection_mode.to_text(), "Ctrl+Alt+Q");
        assert_eq!(hotkeys.selected_text.to_text(), "Ctrl+Alt+W");
        assert_eq!(hotkeys.capture.to_text(), "Ctrl+Alt+X");
        assert_eq!(hotkeys.loupe.to_text(), "Ctrl+Shift+L");
        assert_eq!(hotkeys.double_press.to_text(), "Ctrl+Alt+C");
        assert_eq!(hotkeys.bar.to_text(), "Alt+Space");
        for chord in [
            &hotkeys.selection_mode,
            &hotkeys.selected_text,
            &hotkeys.capture,
            &hotkeys.loupe,
            &hotkeys.double_press,
        ] {
            assert_ne!(chord.to_text(), "Alt+Space");
        }
        assert_ne!(hotkeys.selection_mode, hotkeys.selected_text);
        assert_ne!(hotkeys.selection_mode, hotkeys.capture);
        assert_ne!(hotkeys.selected_text, hotkeys.capture);
        assert_ne!(hotkeys.selection_mode, hotkeys.loupe);
        assert_ne!(hotkeys.selected_text, hotkeys.loupe);
        assert_ne!(hotkeys.capture, hotkeys.loupe);
        assert_ne!(hotkeys.selection_mode, hotkeys.double_press);
        assert_ne!(hotkeys.selected_text, hotkeys.double_press);
        assert_ne!(hotkeys.capture, hotkeys.double_press);
        assert_ne!(hotkeys.loupe, hotkeys.double_press);
    }
}
