//! Linux autostart: the ~/.config/autostart/toolkit.desktop entry.
//! Pure rendering/parsing here; the filesystem calls are thin wrappers
//! the tests drive against a temporary folder.

use std::fs;
use std::path::{Path, PathBuf};

/// The autostart entry for the given executable path.
pub fn render_entry(exec: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Toolkit\nComment=Resident desktop toolkit: the Bar, Popup and Actions\nExec={}\nIcon=toolkit\nCategories=Utility;\nTerminal=false\nStartupNotify=false\n",
        exec_value(exec)
    )
}

/// The Exec value for a path, quoted when it holds characters a desktop
/// entry would split on.
fn exec_value(exec: &Path) -> String {
    let plain = exec.to_string_lossy().into_owned();
    let needs_quote = plain
        .chars()
        .any(|ch| ch.is_whitespace() || "\"'`$;&|<>*?~=#%()[]{}!".contains(ch));
    if !needs_quote {
        return plain;
    }
    let mut quoted = String::from("\"");
    for ch in plain.chars() {
        if matches!(ch, '"' | '\\' | '$' | '`') {
            quoted.push('\\');
        }
        quoted.push(ch);
    }
    quoted.push('"');
    quoted
}

/// Whether an autostart entry is enabled: Hidden=true or
/// X-GNOME-Autostart-enabled=false disable it; absence means enabled.
pub fn enabled_in(text: &str) -> bool {
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        let value = value.trim().to_ascii_lowercase();
        match key.trim() {
            "Hidden" if value == "true" => return false,
            "X-GNOME-Autostart-enabled" if value == "false" => return false,
            _ => {}
        }
    }
    true
}

/// The entry text with its Hidden flag set, other lines preserved.
pub fn with_hidden(text: &str, hidden: bool) -> String {
    let flag = if hidden { "true" } else { "false" };
    let mut out = String::new();
    let mut done = false;
    for line in text.lines() {
        if line.trim().starts_with("Hidden=") {
            if !done {
                out.push_str(&format!("Hidden={flag}\n"));
                done = true;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
        if !done && line.trim() == "[Desktop Entry]" {
            out.push_str(&format!("Hidden={flag}\n"));
            done = true;
        }
    }
    if !done {
        out.push_str(&format!("[Desktop Entry]\nHidden={flag}\n"));
    }
    out
}

/// What first-run registration may do with an existing entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstRunDecision {
    /// No entry yet: write ours.
    WriteNew,
    /// The user already has an entry: keep it and adopt its enabled state.
    RespectExisting(bool),
}

pub fn first_run_decision(existing: Option<&str>) -> FirstRunDecision {
    match existing {
        None => FirstRunDecision::WriteNew,
        Some(text) => FirstRunDecision::RespectExisting(enabled_in(text)),
    }
}

/// ~/.config/autostart/toolkit.desktop, honouring XDG_CONFIG_HOME.
pub fn autostart_path() -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"));
    config.join("autostart").join("toolkit.desktop")
}

fn write_entry(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("autostart folder: {error}"))?;
    }
    fs::write(path, text).map_err(|error| format!("autostart entry: {error}"))
}

fn register_first_run_at(path: &Path, exec: &Path) -> Result<bool, String> {
    let existing = fs::read_to_string(path).ok();
    match first_run_decision(existing.as_deref()) {
        FirstRunDecision::WriteNew => {
            write_entry(path, &render_entry(exec))?;
            Ok(true)
        }
        FirstRunDecision::RespectExisting(enabled) => Ok(enabled),
    }
}

fn set_enabled_at(path: &Path, exec: &Path, enabled: bool) -> Result<(), String> {
    if enabled {
        return write_entry(path, &render_entry(exec));
    }
    match fs::read_to_string(path) {
        Ok(text) => write_entry(path, &with_hidden(&text, true)),
        Err(_) => write_entry(path, &with_hidden(&render_entry(exec), true)),
    }
}

/// First-run registration: writes the entry only when none exists and
/// returns the enabled state the entry carries.
pub fn register_first_run() -> Result<bool, String> {
    let exec = std::env::current_exe().map_err(|error| format!("current executable: {error}"))?;
    register_first_run_at(&autostart_path(), &exec)
}

/// Enables (writes our entry) or disables (Hidden=true, lines preserved).
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let exec = std::env::current_exe().map_err(|error| format!("current executable: {error}"))?;
    set_enabled_at(&autostart_path(), &exec, enabled)
}

/// The enabled state of the existing entry, if there is one.
pub fn current_state() -> Option<bool> {
    fs::read_to_string(autostart_path())
        .ok()
        .map(|text| enabled_in(&text))
}

#[cfg(test)]
mod tests {
    use super::{enabled_in, first_run_decision, render_entry, with_hidden, FirstRunDecision};
    use std::path::{Path, PathBuf};

    #[test]
    fn the_rendered_entry_names_toolkit_and_the_executable() {
        let entry = render_entry(Path::new("/opt/Toolkit/toolkit"));
        assert!(entry.contains("[Desktop Entry]"));
        assert!(entry.contains("Name=Toolkit"));
        assert!(entry.contains("Exec=/opt/Toolkit/toolkit"));
        assert!(entry.contains("Icon=toolkit"));
        assert!(entry.contains("Categories=Utility;"));
    }

    #[test]
    fn an_executable_with_spaces_is_quoted() {
        let entry = render_entry(Path::new("/home/user/My Apps/toolkit"));
        assert!(entry.contains("Exec=\"/home/user/My Apps/toolkit\""));
    }

    #[test]
    fn enabled_state_defaults_on_and_honours_both_disable_keys() {
        assert!(enabled_in("[Desktop Entry]\nName=Toolkit\n"));
        assert!(!enabled_in("[Desktop Entry]\nHidden=true\n"));
        assert!(enabled_in("[Desktop Entry]\nHidden=false\n"));
        assert!(!enabled_in(
            "[Desktop Entry]\nX-GNOME-Autostart-enabled=false\n"
        ));
    }

    #[test]
    fn hiding_an_entry_preserves_its_other_lines() {
        let text = "[Desktop Entry]\nName=Mine\nExec=/custom/run\n";
        let hidden = with_hidden(text, true);
        assert!(hidden.contains("Hidden=true"));
        assert!(hidden.contains("Exec=/custom/run"));
        assert!(!enabled_in(&hidden));
        let shown = with_hidden(&hidden, false);
        assert!(shown.contains("Hidden=false"));
        assert!(enabled_in(&shown));
        assert_eq!(
            shown.matches("Hidden=").count(),
            1,
            "replaced, not duplicated"
        );
    }

    #[test]
    fn first_run_writes_only_when_no_entry_exists() {
        assert_eq!(first_run_decision(None), FirstRunDecision::WriteNew);
        assert_eq!(
            first_run_decision(Some("[Desktop Entry]\nHidden=true\n")),
            FirstRunDecision::RespectExisting(false)
        );
    }

    fn temp_entry(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("toolkit-autostart-{name}-{}", std::process::id()))
    }

    #[test]
    fn registration_never_overwrites_an_existing_entry_but_the_toggle_may() {
        let path = temp_entry("respect");
        let hand_edited = "[Desktop Entry]\nName=Mine\nExec=/custom/run\nHidden=true\n";
        std::fs::write(&path, hand_edited).expect("seed");
        let enabled =
            super::register_first_run_at(&path, Path::new("/opt/toolkit")).expect("register");
        assert!(!enabled, "the existing disabled state is adopted");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), hand_edited);

        super::set_enabled_at(&path, Path::new("/opt/toolkit"), true).expect("enable");
        let enabled_text = std::fs::read_to_string(&path).expect("read");
        assert!(enabled_in(&enabled_text));
        assert!(enabled_text.contains("Exec=/opt/toolkit"));

        super::set_enabled_at(&path, Path::new("/opt/toolkit"), false).expect("disable");
        let disabled_text = std::fs::read_to_string(&path).expect("read");
        assert!(!enabled_in(&disabled_text));
        assert!(
            disabled_text.contains("Exec=/opt/toolkit"),
            "disable keeps our entry"
        );
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn first_run_on_a_missing_entry_writes_an_enabled_one() {
        let path = temp_entry("fresh");
        std::fs::remove_file(&path).ok();
        let enabled =
            super::register_first_run_at(&path, Path::new("/opt/toolkit")).expect("register");
        assert!(enabled);
        assert!(enabled_in(&std::fs::read_to_string(&path).expect("read")));
        std::fs::remove_file(&path).ok();
    }
}
