//! The checker's own small settings file. It remembers the folder chosen for
//! source code. Apart from the results folder, this is the only thing an
//! ordinary check writes.

use crate::system::System;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub source_folder: Option<String>,
}

/// Read the settings. A missing or unreadable file gives empty settings.
pub fn load(sys: &dyn System) -> Settings {
    crate::platform::settings_path(sys)
        .and_then(|p| sys.read_file(&p))
        .and_then(|t| toml::from_str::<Settings>(&t).ok())
        .map(|s| Settings {
            // A remembered folder is used only if it is still a plain full path.
            source_folder: s.source_folder.filter(|f| {
                !f.chars().any(|c| c.is_control())
                    && !(sys.os() == crate::system::OsKind::Windows && f.contains('"'))
                    && crate::platform::is_absolute(sys.os(), f)
            }),
        })
        .unwrap_or_default()
}

/// Save the settings. Returns where they were saved, or `None` if they could not be.
pub fn save(sys: &dyn System, settings: &Settings) -> Option<String> {
    let path = crate::platform::settings_path(sys)?;
    let text = toml::to_string(settings).ok()?;
    let text = format!("# Settings for setupcheck. Safe to delete.\n{text}");
    sys.write_file(&path, &text).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::healthy;
    use crate::system::OsKind;

    #[test]
    fn saved_folder_is_read_back_on_each_system() {
        for os in [OsKind::Linux, OsKind::Macos, OsKind::Windows] {
            let mut s = healthy(os);
            for folder in if os == OsKind::Windows {
                ["D:\\Code", "C:\\Users\\sam\\Sam's Projects & more"]
            } else {
                ["/data/code", "/home/sam/Sam's \"Projects\" & more"]
            } {
                let path = save(
                    &s,
                    &Settings {
                        source_folder: Some(folder.into()),
                    },
                )
                .unwrap();
                let text = s.written.borrow().get(&path).cloned().unwrap();
                s.files.insert(path, text);
                assert_eq!(load(&s).source_folder.as_deref(), Some(folder), "{os:?}");
            }
        }
    }

    #[test]
    fn a_damaged_settings_file_is_ignored() {
        let mut s = healthy(OsKind::Linux);
        s.files.insert(
            "/home/sam/.config/setupcheck/settings.toml".into(),
            "source_folder = [".into(),
        );
        assert_eq!(load(&s), Settings::default());
        s.files.insert(
            "/home/sam/.config/setupcheck/settings.toml".into(),
            "source_folder = \"relative/x\"".into(),
        );
        assert_eq!(load(&s).source_folder, None);
        // A control character, written in by hand, is not used.
        s.files.insert(
            "/home/sam/.config/setupcheck/settings.toml".into(),
            "source_folder = \"/x\\u0007y\"".into(),
        );
        assert_eq!(load(&s).source_folder, None);
        // Nor a double quote mark on Windows, where a folder cannot have one.
        let mut w = healthy(OsKind::Windows);
        w.files.insert(
            "C:\\Users\\sam\\AppData\\Roaming\\setupcheck\\settings.toml".into(),
            "source_folder = 'C:\\a b'".into(),
        );
        assert_eq!(load(&w).source_folder.as_deref(), Some("C:\\a b"));
        w.files.insert(
            "C:\\Users\\sam\\AppData\\Roaming\\setupcheck\\settings.toml".into(),
            "source_folder = 'C:\\a\"b'".into(),
        );
        assert_eq!(load(&w).source_folder, None);
    }
}
