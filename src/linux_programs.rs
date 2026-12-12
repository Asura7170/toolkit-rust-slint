//! The Linux program inventory: `.desktop` files parsed into Bar programs.

use std::path::{Path, PathBuf};

use crate::programs::{self, Program};
use crate::routing::{IconSource, LaunchTarget};

/// Parses one `.desktop` file's text into a Bar program, if it is a
/// launchable application the Bar should list.
pub fn parse_desktop_entry(text: &str, path: &Path) -> Option<Program> {
    let mut in_entry = false;
    let mut name = None;
    let mut exec = None;
    let mut icon = None;
    let mut kind = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(group) = line.strip_prefix('[').and_then(|g| g.strip_suffix(']')) {
            in_entry = group == "Desktop Entry";
            continue;
        }
        if !in_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if key.contains('[') {
            continue; // localized keys never win over the plain key
        }
        match key {
            "Type" => kind = Some(value.to_string()),
            "Name" => name = Some(value.to_string()),
            "Exec" => exec = Some(value.to_string()),
            "Icon" => icon = Some(value.to_string()),
            "NoDisplay" | "Hidden" if value.eq_ignore_ascii_case("true") => return None,
            _ => {}
        }
    }
    if kind.as_deref().is_some_and(|kind| kind != "Application") {
        return None;
    }
    if exec.as_deref().is_none_or(|exec| exec.is_empty()) {
        return None;
    }
    let name = name.filter(|name| !name.is_empty() && !programs::is_noise(name))?;
    // A themed icon name has no separator; anything with one is a file path.
    let icon = icon.and_then(|icon| {
        icon.contains('/')
            .then(|| IconSource::File(PathBuf::from(&icon)))
    });
    Some(Program {
        name,
        target: LaunchTarget::Path(path.to_path_buf()),
        icon,
    })
}

/// The launch command for an Exec value: field codes removed (`%%` stays).
// shortcut: whitespace is collapsed, so quoted Exec arguments containing
// spaces lose their grouping; upgrade when a real Exec needs it.
pub fn strip_field_codes(exec: &str) -> String {
    const CODES: &[char] = &[
        'f', 'F', 'u', 'U', 'd', 'D', 'n', 'N', 'i', 'c', 'k', 'v', 'm',
    ];
    let mut out = String::with_capacity(exec.len());
    let mut chars = exec.chars().peekable();
    while let Some(char) = chars.next() {
        if char == '%' {
            match chars.next() {
                Some('%') => out.push('%'),
                Some(code) if CODES.contains(&code) => {}
                Some(code) => {
                    out.push('%');
                    out.push(code);
                }
                None => out.push('%'),
            }
        } else {
            out.push(char);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The shell command that launches the `.desktop` file at `path`, if any.
pub fn launch_command(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let command = strip_field_codes(exec_of(&text)?);
    (!command.is_empty()).then_some(command)
}

fn exec_of(text: &str) -> Option<&str> {
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(group) = line.strip_prefix('[').and_then(|g| g.strip_suffix(']')) {
            in_entry = group == "Desktop Entry";
        } else if in_entry {
            if let Some(value) = line.strip_prefix("Exec=") {
                return Some(value.trim());
            }
        }
    }
    None
}

/// Scans the given applications directories, earliest dir winning name ties.
pub fn scan_in(directories: &[PathBuf]) -> Vec<Program> {
    let mut groups = Vec::new();
    for directory in directories {
        let mut programs = Vec::new();
        collect(directory, &mut programs);
        groups.push(programs);
    }
    programs::merge(groups)
}

fn collect(directory: &Path, programs: &mut Vec<Program>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, programs);
        } else if path.extension().is_some_and(|ext| ext == "desktop") {
            if let Ok(bytes) = std::fs::read(&path) {
                let text = String::from_utf8_lossy(&bytes);
                if let Some(program) = parse_desktop_entry(&text, &path) {
                    programs.push(program);
                }
            }
        }
    }
}

/// The system and user applications directories, user entries first.
pub fn scan() -> Vec<Program> {
    let mut directories = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        directories.push(PathBuf::from(home).join(".local/share/applications"));
    }
    if let Ok(data_home) = std::env::var("XDG_DATA_HOME") {
        if !data_home.is_empty() {
            directories.push(PathBuf::from(data_home).join("applications"));
        }
    }
    directories.push(PathBuf::from("/usr/local/share/applications"));
    directories.push(PathBuf::from("/usr/share/applications"));
    scan_in(&directories)
}

#[cfg(test)]
mod tests {
    use super::{parse_desktop_entry, scan_in, strip_field_codes};
    use crate::routing::{IconSource, LaunchTarget};
    use std::path::{Path, PathBuf};

    fn entry(lines: &[&str]) -> String {
        lines.join("\n")
    }

    #[test]
    fn a_desktop_entry_becomes_a_bar_program() {
        let text = entry(&[
            "[Desktop Entry]",
            "Type=Application",
            "Name=Firefox Web Browser",
            "Exec=firefox %u",
            "Icon=/usr/share/pixmaps/firefox.png",
        ]);
        let path = Path::new("/usr/share/applications/firefox.desktop");

        let program = parse_desktop_entry(&text, path).expect("a program");

        assert_eq!(program.name, "Firefox Web Browser");
        assert_eq!(program.target, LaunchTarget::Path(path.to_path_buf()));
        assert_eq!(
            program.icon,
            Some(IconSource::File(PathBuf::from(
                "/usr/share/pixmaps/firefox.png"
            )))
        );
    }

    #[test]
    fn hidden_entries_and_non_applications_are_not_bar_programs() {
        for text in [
            entry(&[
                "[Desktop Entry]",
                "Name=Hidden App",
                "Exec=hidden",
                "NoDisplay=true",
            ]),
            entry(&[
                "[Desktop Entry]",
                "Name=Hidden App",
                "Exec=hidden",
                "Hidden=true",
            ]),
            entry(&[
                "[Desktop Entry]",
                "Type=Link",
                "Name=Not An App",
                "Exec=nope",
            ]),
            entry(&["[Desktop Entry]", "Exec=no-name"]),
            entry(&["[Desktop Entry]", "Name=No Exec"]),
        ] {
            assert_eq!(
                parse_desktop_entry(&text, Path::new("x.desktop")),
                None,
                "{text}"
            );
        }
    }

    #[test]
    fn a_themed_icon_name_is_not_a_file_icon() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Terminal",
            "Exec=foot",
            "Icon=utilities-terminal",
        ]);

        let program = parse_desktop_entry(&text, Path::new("foot.desktop")).expect("a program");

        assert_eq!(program.icon, None);
    }

    #[test]
    fn exec_field_codes_are_removed_and_a_literal_percent_survives() {
        assert_eq!(strip_field_codes("firefox %u"), "firefox");
        assert_eq!(strip_field_codes("env FOO=1 app %f %F"), "env FOO=1 app");
        assert_eq!(strip_field_codes("app --label=100%%"), "app --label=100%");
    }

    #[test]
    fn scanning_a_directory_finds_desktop_files_only() {
        let dir =
            std::env::temp_dir().join(format!("toolkit-linux-programs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(
            dir.join("alpha.desktop"),
            entry(&["[Desktop Entry]", "Name=Alpha", "Exec=alpha"]),
        )
        .expect("write");
        std::fs::write(dir.join("notes.txt"), "Name=Not A Program\nExec=nope").expect("write");

        let programs = scan_in(std::slice::from_ref(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(programs.len(), 1);
        assert_eq!(programs[0].name, "Alpha");
    }
}
