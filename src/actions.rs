//! Popup Actions: a name, an icon and the instruction sent to the LLM.
//! Actions persist in an actions file beside the settings, like Favorites.

use std::fs;
use std::path::{Path, PathBuf};

/// The built-in icon set the Action editor offers; the keys match the SVG
/// assets in `ui/icons`.
pub const BUILTIN_ICONS: [&str; 6] = [
    "listen",
    "summarize",
    "translate",
    "sparkles",
    "star",
    "bolt",
];

const MAX_SVG_BYTES: u64 = 1_048_576;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionIcon {
    Builtin(String),
    Svg(PathBuf),
}

/// Listen speaks the selected text directly; it never calls the LLM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Llm,
    Listen,
}

/// The two steps of creating an Action: choose its icon, then its instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorStep {
    ChooseIcon,
    WriteInstruction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub name: String,
    pub kind: ActionKind,
    pub icon: ActionIcon,
    pub instruction: String,
}

impl Action {
    /// The instruction followed by the selected text, one blank line apart.
    pub fn prompt(&self, text: &str) -> String {
        format!("{}\n\n{}", self.instruction.trim(), text.trim())
    }
}

pub fn is_builtin_icon(key: &str) -> bool {
    BUILTIN_ICONS.contains(&key)
}

/// First-run defaults: Listen, then the two instructions ticket 06 shipped.
pub fn shipped_actions() -> Vec<Action> {
    vec![
        Action {
            name: "Listen".to_string(),
            kind: ActionKind::Listen,
            icon: ActionIcon::Builtin("listen".to_string()),
            instruction: "Read the following text aloud.".to_string(),
        },
        Action {
            name: "Summarize".to_string(),
            kind: ActionKind::Llm,
            icon: ActionIcon::Builtin("summarize".to_string()),
            instruction: "Summarize the following text in at most three sentences. Reply with the summary only."
                .to_string(),
        },
        Action {
            name: "Translate".to_string(),
            kind: ActionKind::Llm,
            icon: ActionIcon::Builtin("translate".to_string()),
            instruction: "Translate the following text into English. Reply with the translation only."
                .to_string(),
        },
    ]
}

/// Catalog index of the configured Direct shortcut Action, matched
/// case-insensitively: the one resolution both Settings and the chord
/// use. None when the configured Action no longer exists; callers must
/// not silently substitute another Action for it.
pub fn direct_action_index(actions: &[Action], configured: &str) -> Option<usize> {
    actions
        .iter()
        .position(|action| action.name.eq_ignore_ascii_case(configured))
}

pub fn from_text(text: &str) -> Vec<Action> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let kind = fields.next()?;
            let icon = fields.next()?;
            let name = fields.next()?.trim();
            let instruction = fields.next()?.trim();
            if name.is_empty() || instruction.is_empty() || fields.next().is_some() {
                return None;
            }
            let kind = match kind {
                "listen" => ActionKind::Listen,
                "llm" => ActionKind::Llm,
                _ => return None,
            };
            let icon = match icon.split_once(':')? {
                ("builtin", key) if is_builtin_icon(key) => ActionIcon::Builtin(key.to_string()),
                ("svg", file) if !file.is_empty() => ActionIcon::Svg(PathBuf::from(file)),
                _ => return None,
            };
            Some(Action {
                name: name.to_string(),
                kind,
                icon,
                instruction: instruction.to_string(),
            })
        })
        .collect()
}

pub fn to_text(actions: &[Action]) -> String {
    let mut text = String::new();
    for action in actions {
        let kind = match action.kind {
            ActionKind::Llm => "llm",
            ActionKind::Listen => "listen",
        };
        let icon = match &action.icon {
            ActionIcon::Builtin(key) => format!("builtin:{key}"),
            ActionIcon::Svg(file) => format!("svg:{}", file.to_string_lossy()),
        };
        text.push_str(&format!(
            "{kind}\t{icon}\t{}\t{}\n",
            single_line(&action.name),
            single_line(&action.instruction)
        ));
    }
    text
}

fn single_line(text: &str) -> String {
    text.replace(['\t', '\r', '\n'], " ")
}

pub fn load(path: &Path) -> Vec<Action> {
    fs::read_to_string(path)
        .map(|text| from_text(&text))
        .unwrap_or_default()
}

pub fn save(path: &Path, actions: &[Action]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("actions folder: {error}"))?;
    }
    fs::write(path, to_text(actions)).map_err(|error| format!("actions file: {error}"))
}

/// Seeds the shipped defaults only when the file does not exist yet, so a
/// deliberately emptied list stays empty across restarts.
pub fn load_or_seed(path: &Path) -> Vec<Action> {
    if path.exists() {
        load(path)
    } else {
        let actions = shipped_actions();
        if let Err(error) = save(path, &actions) {
            eprintln!("could not save the shipped Actions: {error}");
        }
        actions
    }
}

/// Accepts only an existing .svg file that both looks like an SVG document and
/// decodes through the same SVG parser the UI uses.
pub fn validate_svg(path: &Path) -> Result<(), String> {
    let is_svg_extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    if !is_svg_extension {
        return Err("Choose a file with the .svg extension.".to_string());
    }

    let metadata = fs::metadata(path).map_err(|_| "The file could not be read.".to_string())?;
    if metadata.len() > MAX_SVG_BYTES {
        return Err("The SVG file is larger than 1 MB.".to_string());
    }
    let bytes = fs::read(path).map_err(|_| "The file could not be read.".to_string())?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| "The file is not a text SVG document.".to_string())?;
    let start = text
        .trim_start_matches(|character: char| character.is_whitespace() || character == '\u{feff}');
    if !(start.starts_with("<svg") || start.starts_with("<?xml")) || !text.contains("<svg") {
        return Err("The file is not an SVG image.".to_string());
    }

    slint::Image::load_from_path(path)
        .map(|_| ())
        .map_err(|_| "The SVG file could not be parsed.".to_string())
}

#[cfg(test)]
mod tests {
    use super::{
        direct_action_index, is_builtin_icon, load_or_seed, save, shipped_actions, validate_svg,
        Action, ActionIcon, ActionKind, BUILTIN_ICONS,
    };
    use std::fs;
    use std::path::PathBuf;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("toolkit-actions-{name}-{}.tsv", std::process::id()))
    }

    fn temp_svg_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("toolkit-actions-{name}-{}.svg", std::process::id()))
    }

    fn icon_key(icon: &ActionIcon) -> &str {
        match icon {
            ActionIcon::Builtin(key) => key,
            ActionIcon::Svg(_) => "",
        }
    }

    #[test]
    fn the_direct_action_resolves_case_insensitively_and_never_falls_back() {
        let actions = shipped_actions();

        assert_eq!(direct_action_index(&actions, "Listen"), Some(0));
        assert_eq!(direct_action_index(&actions, "summarize"), Some(1));
        assert_eq!(direct_action_index(&actions, "TRANSLATE"), Some(2));
        assert_eq!(
            direct_action_index(&actions, "Renamed away"),
            None,
            "an unknown configured name resolves to nothing, not to Translate"
        );
    }

    #[test]
    fn the_shipped_actions_are_listen_summarize_and_translate_with_their_ticket_six_instructions() {
        let actions = shipped_actions();

        assert_eq!(actions.len(), 3);
        assert_eq!(actions[0].name, "Listen");
        assert_eq!(actions[0].kind, ActionKind::Listen);
        assert_eq!(actions[1].name, "Summarize");
        assert_eq!(
            actions[1].instruction,
            "Summarize the following text in at most three sentences. Reply with the summary only."
        );
        assert_eq!(actions[2].name, "Translate");
        assert_eq!(
            actions[2].instruction,
            "Translate the following text into English. Reply with the translation only."
        );
        assert!(actions
            .iter()
            .all(|action| is_builtin_icon(icon_key(&action.icon))));
    }

    #[test]
    fn an_action_prompt_carries_its_instruction_and_the_selected_text() {
        let summarize = &shipped_actions()[1];

        let prompt = summarize.prompt("  A long selected paragraph.  ");

        assert!(prompt.starts_with(&summarize.instruction), "{prompt}");
        assert!(prompt.contains("A long selected paragraph."), "{prompt}");
        assert!(!prompt.contains("  A long"), "the text is trimmed");
    }

    #[test]
    fn actions_round_trip_through_the_actions_file() {
        let path = temp_path("round-trip");
        fs::remove_file(&path).ok();
        let actions = vec![
            Action {
                name: "Rewrite".to_string(),
                kind: ActionKind::Llm,
                icon: ActionIcon::Builtin("sparkles".to_string()),
                instruction: "Rewrite the following text formally.".to_string(),
            },
            Action {
                name: "Listen".to_string(),
                kind: ActionKind::Listen,
                icon: ActionIcon::Svg(PathBuf::from("C:/Users/kevin/icons/voice.svg")),
                instruction: "Read the following text aloud.".to_string(),
            },
        ];

        save(&path, &actions).expect("actions save");

        assert_eq!(super::load(&path), actions);
        fs::remove_file(&path).ok();
    }

    #[test]
    fn a_missing_actions_file_is_seeded_once_and_an_empty_one_is_not_reseeded() {
        let path = temp_path("seed");
        fs::remove_file(&path).ok();

        let seeded = load_or_seed(&path);
        assert_eq!(seeded, shipped_actions());
        assert!(path.exists(), "the defaults are written on first run");

        fs::write(&path, "").expect("empty actions file");
        assert_eq!(
            load_or_seed(&path),
            Vec::new(),
            "an emptied list stays empty"
        );
        fs::remove_file(&path).ok();
    }

    #[test]
    fn malformed_lines_are_skipped_and_a_blank_line_keeps_the_list_empty() {
        let path = temp_path("malformed");
        fs::remove_file(&path).ok();
        fs::write(
            &path,
            "llm\tbuiltin:star\tRewrite\tRewrite this.\nnot a real line\nllm\tbuiltin:bolt\t\t\n",
        )
        .expect("malformed actions file");

        let actions = super::load(&path);

        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].name, "Rewrite");
        fs::remove_file(&path).ok();
    }

    #[test]
    fn the_builtin_icon_set_is_small_and_known() {
        assert_eq!(BUILTIN_ICONS.len(), 6);
        assert!(BUILTIN_ICONS.contains(&"listen"));
        assert!(!is_builtin_icon("not-an-icon"));
    }

    #[test]
    fn a_valid_svg_file_is_accepted() {
        let path = temp_svg_path("valid-icon");
        fs::write(
            &path,
            r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M0 0h24v24H0z" fill="#000"/></svg>"##,
        )
        .expect("valid svg");

        validate_svg(&path).expect("a well formed SVG is accepted");
        fs::remove_file(&path).ok();
    }

    #[test]
    fn invalid_svg_files_are_rejected_with_a_clear_message_and_never_panic() {
        let text_path = temp_svg_path("invalid");
        fs::write(&text_path, "this is not an svg").expect("invalid svg");
        let text_error = validate_svg(&text_path).expect_err("plain text is rejected");
        assert!(text_error.to_lowercase().contains("svg"), "{text_error}");

        let png_path = temp_svg_path("png-renamed");
        let mut png = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
        png.extend([0u8; 16]);
        fs::write(&png_path, png).expect("png bytes");
        validate_svg(&png_path).expect_err("a PNG renamed .svg is rejected");

        let missing = temp_svg_path("missing");
        fs::remove_file(&missing).ok();
        validate_svg(&missing).expect_err("a missing file is rejected");

        fs::remove_file(&text_path).ok();
        fs::remove_file(&png_path).ok();
    }
}
