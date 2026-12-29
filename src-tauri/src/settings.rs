use crate::{family, words::Language};
use kraplia_core::hub::random_token;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// What the interface shows and changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    /// Where received files go.
    pub folder: String,
    pub autostart: bool,
    pub background: bool,
    pub notify: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: String::new(),
            folder: String::new(),
            autostart: false,
            background: true,
            notify: true,
        }
    }
}

/// What the program keeps to itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// Stays the same between runs, so an icon on the phone keeps working.
    pub token: String,
    pub host: String,
    pub port: u16,
    /// The adapter picked by hand; empty when the choice is automatic.
    pub network: String,
    /// The "still running next to the clock" notice is shown once.
    pub background_told: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    #[serde(flatten)]
    pub settings: Settings,
    #[serde(flatten)]
    pub memory: Memory,
}

impl Saved {
    pub fn load(file: &Path, downloads: &Path) -> Self {
        let mut s: Self =
            std::fs::read(file).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default();
        if s.settings.folder.is_empty() {
            s.settings.folder = downloads.to_string_lossy().into_owned();
        }
        s.settings.language = family::language(&["DROPPER", "FLIQ"], Some(&s.settings.language));
        s.settings.tidy();
        let m = &mut s.memory;
        if m.token.len() < 20 || !m.token.bytes().all(|b| b.is_ascii_alphanumeric()) {
            m.token = random_token();
        }
        if !m.host.ends_with(".local") {
            m.host = format!("dropper-{}.local", &random_token()[..4]);
        }
        if m.port < 1024 {
            m.port = 48100;
        }
        s
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let temporary = file.with_extension("tmp");
        std::fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(temporary, file)
    }
}

impl Settings {
    pub fn tidy(&mut self) {
        self.language = Language::of(&self.language).code().into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        let mut first = Saved::load(&file, Path::new("/home/me/Downloads"));
        assert_eq!((first.settings.folder.as_str(), first.memory.port), ("/home/me/Downloads", 48100));
        assert!(first.memory.token.len() == 26 && first.memory.host.len() == "dropper-abcd.local".len());
        first.settings.notify = false;
        first.memory.network = "Wi-Fi".into();
        first.save(&file).unwrap();
        assert_eq!(Saved::load(&file, Path::new("/elsewhere")), first);
        std::fs::write(&file, "{broken").unwrap();
        assert_ne!(Saved::load(&file, Path::new("/x")).memory.token, first.memory.token);
    }
}
