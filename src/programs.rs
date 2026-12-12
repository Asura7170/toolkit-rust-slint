use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;

use crate::routing::{IconSource, LaunchTarget};

/// A program discovered from the platform inventory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub name: String,
    pub target: LaunchTarget,
    pub icon: Option<IconSource>,
}

/// Merges inventory sources, keeping the first program for each name.
pub fn merge(groups: Vec<Vec<Program>>) -> Vec<Program> {
    let mut merged: Vec<Program> = Vec::new();
    for group in groups {
        for program in group {
            if merged
                .iter()
                .any(|existing| existing.name.eq_ignore_ascii_case(&program.name))
            {
                continue;
            }
            merged.push(program);
        }
    }
    merged.sort_by_key(|program| program.name.to_lowercase());
    merged
}

/// The display name of a Start Menu shortcut.
pub fn shortcut_name(path: &Path) -> Option<String> {
    if !path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"))
    {
        return None;
    }
    let name = path.file_stem()?.to_string_lossy().trim().to_string();
    (!name.is_empty() && !is_noise(&name)).then_some(name)
}

/// The display name of an App Paths registry key.
pub fn program_name_from_key(key: &str) -> Option<String> {
    let key = key.trim();
    if !key.to_ascii_lowercase().ends_with(".exe") {
        return None;
    }
    let name = key[..key.len() - 4].trim();
    (!name.is_empty() && !is_noise(name)).then_some(name.to_string())
}

/// Filters entries that are not programs worth opening from the Bar.
pub fn is_noise(name: &str) -> bool {
    let name = name.to_lowercase();
    if name == "administrative tools" || name.contains("uninstall") {
        return true;
    }
    [
        "readme",
        "read me",
        "release notes",
        "license",
        "help",
        "website",
        "documentation",
    ]
    .iter()
    .any(|word| name == *word || name.ends_with(&format!(" {word}")))
}

/// The Windows program inventory: Start Menu, App Paths and packaged apps.
#[cfg(windows)]
pub fn scan() -> Vec<Program> {
    let mut groups = Vec::new();
    for folder in [
        windows::Win32::UI::Shell::FOLDERID_StartMenu,
        windows::Win32::UI::Shell::FOLDERID_CommonStartMenu,
    ] {
        if let Some(path) = known_folder(&folder) {
            groups.push(scan_shortcuts(&path.join("Programs")));
        }
    }
    groups.push(app_paths());
    groups.push(packaged_apps());
    merge(groups)
}

#[cfg(target_os = "linux")]
pub fn scan() -> Vec<Program> {
    crate::linux_programs::scan()
}

#[cfg(all(not(windows), not(target_os = "linux")))]
pub fn scan() -> Vec<Program> {
    Vec::new()
}

#[cfg(windows)]
fn scan_shortcuts(directory: &Path) -> Vec<Program> {
    let mut programs = Vec::new();
    collect_shortcuts(directory, &mut programs);
    programs
}

#[cfg(windows)]
fn collect_shortcuts(directory: &Path, programs: &mut Vec<Program>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_shortcuts(&path, programs);
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"))
        {
            if let Some(name) = shortcut_name(&path) {
                programs.push(Program {
                    name,
                    target: LaunchTarget::Path(path.clone()),
                    icon: Some(IconSource::File(path)),
                });
            }
        }
    }
}

#[cfg(windows)]
pub fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};

    let path = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()? };
    let value = unsafe { path.to_string() }.ok()?;
    unsafe { CoTaskMemFree(Some(path.0 as *const _)) };
    Some(PathBuf::from(value))
}

#[cfg(windows)]
fn app_paths() -> Vec<Program> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_READ, REG_EXPAND_SZ, REG_SZ,
    };

    const APP_PATHS: windows::core::PCWSTR =
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths");

    let mut programs = Vec::new();
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let mut root = HKEY::default();
        let opened = unsafe { RegOpenKeyExW(hive, APP_PATHS, None, KEY_READ, &mut root) };
        if opened != ERROR_SUCCESS {
            continue;
        }
        let mut index = 0u32;
        loop {
            let mut buffer = [0u16; 256];
            let status = unsafe { RegEnumKeyW(root, index, Some(&mut buffer[..])) };
            if status != ERROR_SUCCESS {
                break;
            }
            index += 1;
            let Some(name) = program_name_from_key(&wide_text(&buffer)) else {
                continue;
            };
            let key_path: Vec<u16> = wide_text(&buffer).encode_utf16().collect();
            let mut subkey = HKEY::default();
            let opened = unsafe {
                RegOpenKeyExW(root, PCWSTR(key_path.as_ptr()), None, KEY_READ, &mut subkey)
            };
            if opened != ERROR_SUCCESS {
                continue;
            }
            let value = query_default_value(subkey);
            let _ = unsafe { RegCloseKey(subkey) };
            let Some(value) = value else {
                continue;
            };
            if (value.kind == REG_SZ || value.kind == REG_EXPAND_SZ)
                && Path::new(&value.text).is_file()
            {
                programs.push(Program {
                    name,
                    target: LaunchTarget::Path(PathBuf::from(&value.text)),
                    icon: Some(IconSource::File(PathBuf::from(&value.text))),
                });
            }
        }
        let _ = unsafe { RegCloseKey(root) };
    }
    programs
}

#[cfg(windows)]
struct RegistryText {
    kind: windows::Win32::System::Registry::REG_VALUE_TYPE,
    text: String,
}

#[cfg(windows)]
fn query_default_value(key: windows::Win32::System::Registry::HKEY) -> Option<RegistryText> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegQueryValueExW, REG_VALUE_TYPE};

    let mut kind = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR::null(),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS || size < 2 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR::null(),
            None,
            Some(&mut kind),
            Some(data.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let words: Vec<u16> = data[..size as usize]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|word| *word != 0)
        .collect();
    let text = String::from_utf16_lossy(&words);
    Some(RegistryText {
        kind,
        text: text.trim_matches('"').trim().to_string(),
    })
}

#[cfg(windows)]
fn packaged_apps() -> Vec<Program> {
    use windows::core::{w, GUID};
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantClear, PropVariantToStringAlloc,
    };
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, BHID_PropertyStore, IEnumShellItems, IShellItem,
        SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY,
    };

    const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid: 5,
    };

    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
    if !initialized {
        return Vec::new();
    }

    let programs = (|| -> windows::core::Result<Vec<Program>> {
        let folder: IShellItem =
            unsafe { SHCreateItemFromParsingName(w!("shell:appsFolder"), None)? };
        let items: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems)? };
        let mut apps = Vec::new();
        loop {
            let mut next = [None];
            let mut fetched = 0u32;
            if unsafe { items.Next(&mut next, Some(&mut fetched)) }.is_err() || fetched == 0 {
                break;
            }
            let Some(item) = next[0].take() else {
                continue;
            };
            let Some(name) = unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }
                .ok()
                .and_then(|name| {
                    let text = unsafe { name.to_string() }.ok();
                    unsafe { CoTaskMemFree(Some(name.0 as *const _)) };
                    text
                })
            else {
                continue;
            };
            let Ok(store) =
                (unsafe { item.BindToHandler::<_, IPropertyStore>(None, &BHID_PropertyStore) })
            else {
                continue;
            };
            let Ok(mut variant) = (unsafe { store.GetValue(&PKEY_APP_USER_MODEL_ID) }) else {
                continue;
            };
            let app_id = unsafe { PropVariantToStringAlloc(&variant) }
                .ok()
                .and_then(|text| {
                    let value = unsafe { text.to_string() }.ok();
                    unsafe { CoTaskMemFree(Some(text.0 as *const _)) };
                    value
                });
            let _ = unsafe { PropVariantClear(&mut variant) };
            let Some(app_id) = app_id.filter(|id| !id.is_empty() && id.contains('!')) else {
                continue;
            };
            let name = name.trim().to_string();
            if name.is_empty() || is_noise(&name) {
                continue;
            }
            apps.push(Program {
                name,
                target: LaunchTarget::AppId(app_id.clone()),
                icon: Some(IconSource::AppId(app_id)),
            });
        }
        Ok(apps)
    })()
    .unwrap_or_default();

    unsafe { CoUninitialize() };
    programs
}

#[cfg(windows)]
fn wide_text(buffer: &[u16]) -> String {
    let end = buffer
        .iter()
        .position(|&value| value == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

#[cfg(test)]
mod tests {
    use super::{is_noise, merge, program_name_from_key, shortcut_name, Program};
    use crate::routing::LaunchTarget;
    use std::path::{Path, PathBuf};

    fn program(name: &str, target: &str) -> Program {
        Program {
            name: name.to_string(),
            target: LaunchTarget::Path(PathBuf::from(target)),
            icon: None,
        }
    }

    #[test]
    fn shortcuts_keep_their_display_name_and_drop_system_noise() {
        assert_eq!(
            shortcut_name(Path::new("C:/Start Menu/Visual Studio Code.lnk")).as_deref(),
            Some("Visual Studio Code")
        );
        assert_eq!(
            shortcut_name(Path::new("C:/Start Menu/Uninstall Foo.lnk")),
            None
        );
        assert_eq!(shortcut_name(Path::new("C:/Start Menu/Read Me.lnk")), None);
        assert_eq!(shortcut_name(Path::new("C:/Start Menu/notes.txt")), None);
    }

    #[test]
    fn app_paths_keys_become_program_names() {
        assert_eq!(program_name_from_key("Code.exe").as_deref(), Some("Code"));
        assert_eq!(
            program_name_from_key("chrome.exe").as_deref(),
            Some("chrome")
        );
        assert_eq!(program_name_from_key("dfshim.dll"), None);
        assert_eq!(program_name_from_key("Uninstall.exe"), None);
    }

    #[test]
    fn noise_names_are_case_insensitive() {
        assert!(is_noise("Uninstall Editor"));
        assert!(is_noise("Release Notes"));
        assert!(is_noise("Help"));
        assert!(!is_noise("Visual Studio Code"));
    }

    #[test]
    fn merge_keeps_one_program_per_name_across_sources() {
        let merged = merge(vec![
            vec![program("Code", "/start-menu-code.lnk")],
            vec![
                program("code", "/app-paths-code.exe"),
                program("Editor", "/editor.exe"),
            ],
        ]);

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].name, "Code");
        assert_eq!(
            merged[0].target,
            LaunchTarget::Path(PathBuf::from("/start-menu-code.lnk"))
        );
        assert_eq!(merged[1].name, "Editor");
    }
}
