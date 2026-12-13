use std::fs;
use std::path::{Path, PathBuf};

use crate::hotkeys::{Chord, Hotkeys};
use crate::llm::LlmConfig;
use crate::ocr::OcrModel;
use crate::speech::{ProviderKind, SpeechSettings};

/// The Bar mode keywords. Each is matched exactly as the first token followed
/// by a space; an empty keyword disables its mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keywords {
    pub calculator: String,
    pub emoji: String,
    pub color: String,
    pub clipboard: String,
    pub timer: String,
    pub capture: String,
}

impl Default for Keywords {
    fn default() -> Self {
        Self {
            calculator: "1".to_string(),
            emoji: "e".to_string(),
            color: "c".to_string(),
            clipboard: "p".to_string(),
            timer: "t".to_string(),
            capture: "x".to_string(),
        }
    }
}

impl Keywords {
    /// Trims each keyword and rejects internal whitespace or duplicates.
    pub fn normalized(mut self) -> Option<Self> {
        for keyword in [
            &mut self.calculator,
            &mut self.emoji,
            &mut self.color,
            &mut self.clipboard,
            &mut self.timer,
            &mut self.capture,
        ] {
            *keyword = keyword.trim().to_string();
            if keyword.chars().any(char::is_whitespace) {
                return None;
            }
        }

        let used = [
            self.calculator.as_str(),
            self.emoji.as_str(),
            self.color.as_str(),
            self.clipboard.as_str(),
            self.timer.as_str(),
            self.capture.as_str(),
        ];
        for (index, keyword) in used.iter().enumerate() {
            if !keyword.is_empty() && used[index + 1..].contains(keyword) {
                return None;
            }
        }

        Some(self)
    }
}

/// The Ctrl+C C Direct shortcut: two identical copies run the target
/// Action on the fresh copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sequences {
    pub chord: Chord,
    pub enabled: bool,
    pub window_ms: u16,
    /// Name of the Action the Direct shortcut runs; resolved against the
    /// catalog at fire time, so a renamed or deleted Action is reported
    /// instead of silently running another one.
    pub direct_action: String,
}

impl Sequences {
    pub const MIN_WINDOW_MS: u16 = 200;
    pub const MAX_WINDOW_MS: u16 = 500;
}

impl Default for Sequences {
    fn default() -> Self {
        Self {
            chord: Chord::parse("Ctrl+C").expect("the default chord parses"),
            enabled: true,
            window_ms: 300,
            direct_action: "Translate".to_string(),
        }
    }
}

/// The persisted settings, minimal and extensible: one `key=value` line per
/// setting, unknown keys ignored on load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub keywords: Keywords,
    pub hotkeys: Hotkeys,
    pub sequences: Sequences,
    pub llm: LlmConfig,
    pub speech: SpeechSettings,
    pub ocr_model: OcrModel,
    /// Clipboard entries kept in memory; 0 disables the list.
    pub clipboard_cap: u16,
    /// Captures kept in memory; 0 disables the list.
    pub capture_cap: u16,
    /// Start at login (Linux autostart entry); ignored on other platforms.
    pub autostart_enabled: bool,
    /// The Popup appears by itself when a mouse selection ends.
    pub auto_popup_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keywords: Keywords::default(),
            hotkeys: Hotkeys::default(),
            sequences: Sequences::default(),
            llm: LlmConfig::default(),
            speech: SpeechSettings::default(),
            ocr_model: OcrModel::default(),
            clipboard_cap: Self::DEFAULT_CLIPBOARD_CAP,
            capture_cap: Self::DEFAULT_CAPTURE_CAP,
            autostart_enabled: true,
            auto_popup_enabled: true,
        }
    }
}

impl Settings {
    pub const MAX_CAP: u16 = 200;
    pub const DEFAULT_CLIPBOARD_CAP: u16 = 20;
    pub const DEFAULT_CAPTURE_CAP: u16 = 10;

    /// A cap from Settings text: parsed values clamp to 0..=200, junk keeps
    /// the fallback.
    pub fn cap_from(value: &str, fallback: u16) -> u16 {
        value
            .parse::<u16>()
            .map(|cap| cap.min(Self::MAX_CAP))
            .unwrap_or(fallback)
    }
}

impl Settings {
    pub fn from_text(text: &str) -> Self {
        let mut settings = Self::default();
        // Files written before settings_version existed may carry the
        // retired AltGr default; only versioned files may keep an
        // explicit Ctrl+Alt+X choice.
        let versioned = text.lines().any(|line| {
            line.split_once('=').is_some_and(|(key, value)| {
                key.trim() == "settings_version"
                    && value.trim().parse::<u32>().is_ok_and(|v| v >= 2)
            })
        });
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "bar_hotkey" => {
                    if let Some(chord) = Chord::parse(value) {
                        settings.hotkeys.bar = chord;
                    }
                    continue;
                }
                "speech_provider" => {
                    if let Some(provider) = ProviderKind::from_key(value) {
                        settings.speech.provider = provider;
                    }
                    continue;
                }
                "sapi_voice" => {
                    settings.speech.sapi_voice = value.to_string();
                    continue;
                }
                "online_voice" => {
                    settings.speech.online_voice = value.to_string();
                    continue;
                }
                "local_voice" => {
                    settings.speech.local_voice = value.to_string();
                    continue;
                }
                "capture_hotkey" => {
                    if let Some(chord) = Chord::parse(value) {
                        // Ctrl+Alt+X retired with the AltGr defaults;
                        // versioned files keep an explicit choice.
                        if versioned || chord.to_text() != "Ctrl+Alt+X" {
                            settings.hotkeys.capture = chord;
                        }
                    }
                    continue;
                }
                "loupe_hotkey" => {
                    if let Some(chord) = Chord::parse(value) {
                        settings.hotkeys.loupe = chord;
                    }
                    continue;
                }
                "double_press_hotkey" => {
                    if let Some(chord) = Chord::parse(value) {
                        settings.hotkeys.double_press = chord;
                    }
                    continue;
                }
                "auto_popup_enabled" => {
                    if let Ok(enabled) = value.parse::<bool>() {
                        settings.auto_popup_enabled = enabled;
                    }
                    continue;
                }
                "autostart_enabled" => {
                    if let Ok(enabled) = value.parse::<bool>() {
                        settings.autostart_enabled = enabled;
                    }
                    continue;
                }
                "ocr_model" => {
                    if let Some(model) = OcrModel::parse(value) {
                        settings.ocr_model = model;
                    }
                    continue;
                }
                "popup_sequence_enabled" => {
                    if let Ok(enabled) = value.parse::<bool>() {
                        settings.sequences.enabled = enabled;
                    }
                    continue;
                }
                "clipboard_cap" => {
                    settings.clipboard_cap = Self::cap_from(value, Self::DEFAULT_CLIPBOARD_CAP);
                    continue;
                }
                "capture_cap" => {
                    settings.capture_cap = Self::cap_from(value, Self::DEFAULT_CAPTURE_CAP);
                    continue;
                }
                "popup_sequence_action" => {
                    if !value.is_empty() {
                        settings.sequences.direct_action = value.to_string();
                    }
                    continue;
                }
                "popup_sequence_window_ms" => {
                    if let Ok(window_ms) = value.parse::<u16>() {
                        settings.sequences.window_ms =
                            window_ms.clamp(Sequences::MIN_WINDOW_MS, Sequences::MAX_WINDOW_MS);
                    }
                    continue;
                }
                _ => {}
            }
            let target = match key.trim() {
                "calculator" => &mut settings.keywords.calculator,
                "emoji" => &mut settings.keywords.emoji,
                "color" => &mut settings.keywords.color,
                "clipboard" => &mut settings.keywords.clipboard,
                "timer" => &mut settings.keywords.timer,
                "capture" => &mut settings.keywords.capture,
                "endpoint" => &mut settings.llm.endpoint,
                "model" => &mut settings.llm.model,
                _ => continue,
            };
            if !value.chars().any(char::is_whitespace) {
                *target = value.to_string();
            }
        }
        settings
    }

    pub fn to_text(&self) -> String {
        let keywords = &self.keywords;
        format!(
            "settings_version=2\ncalculator={}\nemoji={}\ncolor={}\nclipboard={}\ntimer={}\ncapture={}\ncapture_hotkey={}\nloupe_hotkey={}\npopup_sequence_enabled={}\npopup_sequence_window_ms={}\nendpoint={}\nmodel={}\nspeech_provider={}\nsapi_voice={}\nonline_voice={}\nlocal_voice={}\nocr_model={}\nclipboard_cap={}\ncapture_cap={}\ndouble_press_hotkey={}\nautostart_enabled={}\nbar_hotkey={}\nauto_popup_enabled={}\npopup_sequence_action={}\n",
            keywords.calculator,
            keywords.emoji,
            keywords.color,
            keywords.clipboard,
            keywords.timer,
            keywords.capture,
            self.hotkeys.capture.to_text(),
            self.hotkeys.loupe.to_text(),
            self.sequences.enabled,
            self.sequences.window_ms,
            self.llm.endpoint,
            self.llm.model,
            self.speech.provider.key(),
            self.speech.sapi_voice,
            self.speech.online_voice,
            self.speech.local_voice,
            self.ocr_model.as_str(),
            self.clipboard_cap,
            self.capture_cap,
            self.hotkeys.double_press.to_text(),
            self.autostart_enabled,
            self.hotkeys.bar.to_text(),
            self.auto_popup_enabled,
            self.sequences.direct_action,
        )
    }

    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|text| Self::from_text(&text))
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("settings folder: {error}"))?;
        }
        fs::write(path, self.to_text()).map_err(|error| format!("settings file: {error}"))
    }

    /// `%APPDATA%\Toolkit\settings.conf` on Windows, `$HOME/.config/toolkit` elsewhere.
    pub fn default_path() -> PathBuf {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            PathBuf::from(appdata).join("Toolkit").join("settings.conf")
        } else if let Some(home) = std::env::var_os("HOME") {
            PathBuf::from(home)
                .join(".config")
                .join("toolkit")
                .join("settings.conf")
        } else {
            PathBuf::from("settings.conf")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Keywords, Settings};
    use std::fs;

    fn temp_path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("toolkit-settings-{}.conf", std::process::id()))
    }

    #[test]
    fn defaults_are_the_researched_keywords() {
        let keywords = Keywords::default();
        assert_eq!(keywords.calculator, "1");
        assert_eq!(keywords.emoji, "e");
        assert_eq!(keywords.color, "c");
        assert_eq!(keywords.clipboard, "p");
        assert_eq!(keywords.timer, "t");
        assert_eq!(keywords.capture, "x");
    }

    #[test]
    fn a_keyword_change_round_trips_through_the_settings_text() {
        let settings = Settings {
            keywords: Keywords {
                calculator: "calc".to_string(),
                ..Keywords::default()
            },
            ..Settings::default()
        };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
    }

    #[test]
    fn unknown_keys_are_ignored_and_missing_keys_keep_defaults() {
        let settings = Settings::from_text("emoji=smile\nunknown=future\ncalculator=\n");

        assert_eq!(settings.keywords.emoji, "smile");
        assert_eq!(settings.keywords.calculator, "");
        assert_eq!(settings.keywords.color, "c");
    }

    #[test]
    fn keywords_are_trimmed_and_must_be_whitespace_free() {
        let keywords = Keywords {
            calculator: "  calc  ".to_string(),
            ..Keywords::default()
        }
        .normalized()
        .expect("a padded keyword is valid");

        assert_eq!(keywords.calculator, "calc");

        let invalid = Keywords {
            calculator: "one two".to_string(),
            ..Keywords::default()
        };
        assert_eq!(invalid.normalized(), None);
    }

    #[test]
    fn duplicate_keywords_are_rejected() {
        let invalid = Keywords {
            calculator: "x".to_string(),
            capture: "x".to_string(),
            ..Keywords::default()
        };

        assert_eq!(invalid.normalized(), None);
    }

    #[test]
    fn settings_persist_to_a_file_and_load_back() {
        let path = temp_path();
        let settings = Settings {
            keywords: Keywords {
                timer: "countdown".to_string(),
                ..Keywords::default()
            },
            ..Settings::default()
        };

        settings.save(&path).expect("settings save");
        assert_eq!(Settings::load(&path), settings);

        fs::remove_file(&path).ok();
    }

    #[test]
    fn hotkey_chords_round_trip_through_the_settings_text() {
        let settings = Settings {
            hotkeys: crate::hotkeys::Hotkeys {
                bar: crate::hotkeys::Chord::parse("Ctrl+Alt+Space").expect("chord"),
                capture: crate::hotkeys::Chord::parse("Ctrl+Shift+8").expect("chord"),
                loupe: crate::hotkeys::Chord::parse("Ctrl+Shift+F7").expect("chord"),
                double_press: crate::hotkeys::Chord::parse("Ctrl+Alt+F9").expect("chord"),
            },
            ..Settings::default()
        };

        let text = settings.to_text();
        assert!(text.contains("capture_hotkey=Ctrl+Shift+8"), "{text}");
        assert_eq!(Settings::from_text(&text), settings);
    }

    #[test]
    fn default_hotkeys_are_persisted_and_loaded_when_the_file_says_nothing() {
        let settings = Settings::default();
        let text = settings.to_text();

        assert!(text.contains("capture_hotkey=Ctrl+Alt+F10"), "{text}");
        assert_eq!(Settings::from_text(&text).hotkeys, settings.hotkeys);
        assert_eq!(
            Settings::from_text("emoji=e\n").hotkeys,
            Settings::default().hotkeys
        );
    }

    #[test]
    fn an_unparseable_hotkey_line_falls_back_to_its_default() {
        let settings = Settings::from_text("capture_hotkey=not a chord\nloupe_hotkey=\n");

        assert_eq!(
            settings.hotkeys,
            Settings::default().hotkeys,
            "an invalid chord never replaces the default"
        );
    }

    #[test]
    fn the_retired_altgr_hotkey_defaults_fall_back_to_the_new_ones() {
        let settings = Settings::from_text("capture_hotkey=Ctrl+Alt+X\n");
        assert_eq!(settings.hotkeys.capture.to_text(), "Ctrl+Alt+F10");

        let settings = Settings::from_text("capture_hotkey=Ctrl+Alt+F5\n");
        assert_eq!(settings.hotkeys.capture.to_text(), "Ctrl+Alt+F5");
    }

    #[test]
    fn an_explicit_ctrl_alt_x_choice_survives_regardless_of_line_order() {
        let settings = Settings::from_text("settings_version=2\ncapture_hotkey=Ctrl+Alt+X\n");
        assert_eq!(settings.hotkeys.capture.to_text(), "Ctrl+Alt+X");

        let settings = Settings::from_text("capture_hotkey=Ctrl+Alt+X\nsettings_version=2\n");
        assert_eq!(settings.hotkeys.capture.to_text(), "Ctrl+Alt+X");

        let round_tripped = Settings::from_text(&settings.to_text());
        assert_eq!(round_tripped.hotkeys.capture.to_text(), "Ctrl+Alt+X");
    }

    #[test]
    fn a_retired_selected_text_key_is_ignored_on_load() {
        let settings = Settings::from_text("selected_text_hotkey=Ctrl+Alt+W\n");

        assert_eq!(settings.hotkeys, Settings::default().hotkeys);
        assert!(
            !settings.to_text().contains("selected_text_hotkey="),
            "the retired key is not written back"
        );
    }

    #[test]
    fn the_loupe_hotkey_round_trips_and_defaults_to_ctrl_shift_l() {
        let settings = Settings {
            hotkeys: crate::hotkeys::Hotkeys {
                bar: crate::hotkeys::Chord::parse("Ctrl+Alt+Space").expect("chord"),
                capture: crate::hotkeys::Chord::parse("Ctrl+Alt+F6").expect("chord"),
                loupe: crate::hotkeys::Chord::parse("Ctrl+Shift+F7").expect("chord"),
                double_press: crate::hotkeys::Chord::parse("Ctrl+Alt+F9").expect("chord"),
            },
            ..Settings::default()
        };

        let text = settings.to_text();
        assert!(text.contains("loupe_hotkey=Ctrl+Shift+F7"), "{text}");
        assert_eq!(Settings::from_text(&text), settings);
        assert!(
            Settings::default()
                .to_text()
                .contains("loupe_hotkey=Ctrl+Shift+L"),
            "the standalone Loupe starts at Ctrl+Shift+L"
        );
    }

    #[test]
    fn the_bar_hotkey_defaults_to_alt_space_and_round_trips() {
        assert_eq!(Settings::default().hotkeys.bar.to_text(), "Alt+Space");
        assert!(
            Settings::default()
                .to_text()
                .contains("bar_hotkey=Alt+Space"),
            "the default Bar hotkey is persisted"
        );
        let settings = Settings::from_text("bar_hotkey=Ctrl+Alt+B\n");
        assert_eq!(settings.hotkeys.bar.to_text(), "Ctrl+Alt+B");
        assert_eq!(
            Settings::from_text("bar_hotkey=not a chord\n")
                .hotkeys
                .bar
                .to_text(),
            "Alt+Space",
            "an unparseable Bar hotkey keeps the default"
        );
    }

    #[test]
    fn the_popup_sequence_defaults_to_ctrl_c_twice_within_300_ms() {
        let sequences = super::Sequences::default();

        assert_eq!(sequences.chord.to_text(), "Ctrl+C");
        assert!(sequences.enabled);
        assert_eq!(sequences.window_ms, 300);
    }

    #[test]
    fn the_sequence_window_round_trips_and_is_clamped_to_200_500_ms() {
        let settings = Settings {
            sequences: super::Sequences {
                enabled: false,
                window_ms: 500,
                ..super::Sequences::default()
            },
            ..Settings::default()
        };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
        assert!(!settings.to_text().contains("Ctrl+C"));

        for (given, expected) in [
            ("popup_sequence_window_ms=150", 200),
            ("popup_sequence_window_ms=900", 500),
            ("popup_sequence_window_ms=350", 350),
            ("popup_sequence_window_ms=soon", 300),
        ] {
            let settings = Settings::from_text(given);
            assert_eq!(settings.sequences.window_ms, expected, "{given}");
        }
    }

    #[test]
    fn the_automatic_popup_toggle_defaults_on_and_round_trips() {
        assert!(Settings::default().auto_popup_enabled);
        let settings = Settings::from_text("auto_popup_enabled=false\n");
        assert!(!settings.auto_popup_enabled);
        let settings = Settings::from_text("auto_popup_enabled=maybe\n");
        assert!(settings.auto_popup_enabled, "a bad value keeps the default");
        let settings = Settings {
            auto_popup_enabled: false,
            ..Settings::default()
        };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
    }

    #[test]
    fn the_direct_action_defaults_to_translate_and_round_trips() {
        assert_eq!(Settings::default().sequences.direct_action, "Translate");
        let settings = Settings::from_text("popup_sequence_action=Summarize\n");
        assert_eq!(settings.sequences.direct_action, "Summarize");
        let settings = Settings::from_text("popup_sequence_action=\n");
        assert_eq!(
            settings.sequences.direct_action, "Translate",
            "an empty value keeps the default"
        );
        let settings = Settings {
            sequences: super::Sequences {
                direct_action: "Listen".to_string(),
                ..super::Sequences::default()
            },
            ..Settings::default()
        };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
    }

    #[test]
    fn the_sequence_switch_is_persisted_and_read_back() {
        let settings =
            Settings::from_text("popup_sequence_enabled=false\npopup_sequence_window_ms=200\n");

        assert!(!settings.sequences.enabled);
        assert_eq!(settings.sequences.window_ms, 200);

        let settings = Settings::from_text("popup_sequence_enabled=maybe\n");
        assert!(settings.sequences.enabled, "a bad value keeps the default");
    }

    #[test]
    fn llm_endpoint_and_model_round_trip_through_the_settings_text() {
        let settings = Settings {
            llm: super::LlmConfig {
                endpoint: "http://127.0.0.1:8080/v1".to_string(),
                model: "test-model".to_string(),
            },
            ..Settings::default()
        };

        assert_eq!(Settings::from_text(&settings.to_text()), settings);
    }

    #[test]
    fn speech_provider_and_voice_names_round_trip_through_the_settings_text() {
        let settings = Settings {
            speech: crate::speech::SpeechSettings {
                provider: crate::speech::ProviderKind::Online,
                sapi_voice: "Microsoft Zira Desktop - English (United States)".to_string(),
                online_voice: "Microsoft Elvira Online (Natural) - Spanish (Spain)".to_string(),
                local_voice: "female1".to_string(),
            },
            ..Settings::default()
        };

        assert_eq!(Settings::from_text(&settings.to_text()), settings);
    }

    #[test]
    fn an_unknown_speech_provider_keeps_the_default() {
        let settings = Settings::from_text("speech_provider=nonsense\n");

        assert_eq!(
            settings.speech.provider,
            crate::speech::SpeechSettings::default().provider
        );
    }

    #[test]
    fn the_ocr_model_round_trips_and_an_unknown_name_keeps_small() {
        let settings = Settings {
            ocr_model: crate::ocr::OcrModel::Medium,
            ..Settings::default()
        };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
        assert_eq!(
            Settings::from_text("ocr_model=huge\n").ocr_model,
            crate::ocr::OcrModel::Small
        );
    }

    #[test]
    fn caps_default_to_20_and_10_clamp_to_200_and_round_trip() {
        let settings = Settings::default();
        assert_eq!(settings.clipboard_cap, 20);
        assert_eq!(settings.capture_cap, 10);

        let settings = Settings {
            clipboard_cap: 0,
            capture_cap: 200,
            ..Settings::default()
        };
        assert_eq!(Settings::from_text(&settings.to_text()), settings);

        let clamped = Settings::from_text("clipboard_cap=999\ncapture_cap=soon\n");
        assert_eq!(clamped.clipboard_cap, 200);
        assert_eq!(clamped.capture_cap, 10, "junk keeps the default");
    }

    #[test]
    fn an_api_key_line_is_never_written_nor_read() {
        let settings =
            Settings::from_text("endpoint=https://example.com/v1\nmodel=test\napi_key=sk-secret\n");

        assert_eq!(settings.llm.endpoint, "https://example.com/v1");
        assert_eq!(settings.llm.model, "test");
        assert!(!settings.to_text().contains("sk-secret"));
        assert!(!settings.to_text().contains("api_key"));
    }
}
