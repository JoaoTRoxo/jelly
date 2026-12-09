//! The saved sign-in and settings, in ~/.config/mote (on Windows,
//! %LOCALAPPDATA%\mote), readable only by the user.

use gtk::glib;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Session {
    pub server: String,
    pub user_id: String,
    pub user_name: String,
    pub token: String,
}

/// The Seerr sign-in, for requesting what isn't in the library
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeerrSession {
    pub url: String,
    /// Seerr's session cookie (not the password)
    pub cookie: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The last server signed in to, offered on the sign-in page
    pub last_server: String,
    pub volume: f64,
    /// Seerr's address, as last signed in to (else seerr::default_url)
    pub seerr_url: String,
    /// The tracks last picked in each show (by its Jellyfin id), to pick
    /// again in its other episodes
    pub show_tracks: HashMap<String, ShowTracks>,
    /// The version that last ran, to say what's new after an update
    pub last_version: String,
    /// Color scheme and theme palette
    pub appearance: Appearance,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub scheme: ColorScheme,
    pub theme: Theme,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorScheme {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Mote,
    System,
    Gold,
    Cobalt,
    Ember,
    Sage,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowTracks {
    pub audio: Option<Track>,
    pub subtitles: Option<Subtitles>,
    /// The second subtitles, shown on top (None: off)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second_subtitles: Option<Track>,
}

/// A track, as told apart from the others in an episode
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    /// As Jellyfin has it ("jpn")
    pub language: Option<String>,
    /// The track's own title ("Dialogue", "Signs/Songs")
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Subtitles {
    Off,
    On(Track),
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            last_server: String::new(),
            volume: 100.0,
            seerr_url: String::new(),
            show_tracks: HashMap::new(),
            last_version: String::new(),
            appearance: Appearance::default(),
        }
    }
}

impl Settings {
    /// Record the Jellyfin server signed in to. Returns true when switching
    /// from a different server, clearing the previous server's Seerr address.
    pub fn switch_server(&mut self, server: &str) -> bool {
        let server = crate::api::normalize_server(server);
        let changed = !self.last_server.is_empty()
            && crate::api::normalize_server(&self.last_server) != server;
        if changed {
            self.seerr_url.clear();
        }
        self.last_server = server;
        changed
    }
}

pub fn config_dir() -> PathBuf {
    glib::user_config_dir().join("mote")
}

/// Temporary for 0.8.0: move old Jelly config and cache directories to Mote
/// once so existing users stay signed in without leaving stale `jelly` folders
/// behind. Remove after the transition.
pub fn migrate_from_jelly() {
    move_dir_if_needed(
        &glib::user_config_dir().join("jelly"),
        &glib::user_config_dir().join("mote"),
    );
    move_dir_if_needed(
        &glib::user_cache_dir().join("jelly"),
        &glib::user_cache_dir().join("mote"),
    );
}

fn move_dir_if_needed(old: &std::path::Path, new: &std::path::Path) {
    if !new.exists() && old.is_dir() {
        let _ = fs::rename(old, new);
    }
}

fn write_private(name: &str, contents: &[u8]) -> std::io::Result<()> {
    let dir = config_dir();
    let mut folder = fs::DirBuilder::new();
    folder.recursive(true);
    let mut file = fs::OpenOptions::new();
    file.write(true).create(true).truncate(true);
    // On Windows, the user's profile folders are already theirs alone
    #[cfg(unix)]
    {
        folder.mode(0o700);
        file.mode(0o600);
    }
    folder.create(&dir)?;
    let tmp = dir.join(format!(".{name}.tmp"));
    let mut f = file.open(&tmp)?;
    f.write_all(contents)?;
    f.sync_all()?;
    fs::rename(tmp, dir.join(name))
}

fn read_json<T: for<'de> Deserialize<'de>>(name: &str) -> Option<T> {
    serde_json::from_slice(&fs::read(config_dir().join(name)).ok()?).ok()
}

pub fn load() -> Option<Session> {
    read_json::<Session>("session.json").filter(|s| !s.token.is_empty())
}

pub fn save(session: &Session) {
    if let Err(e) = write_private("session.json", &serde_json::to_vec_pretty(session).unwrap()) {
        eprintln!("couldn't save the session: {e}");
    }
}

pub fn clear() {
    let _ = fs::remove_file(config_dir().join("session.json"));
    clear_seerr();
}

pub fn load_seerr() -> Option<SeerrSession> {
    read_json::<SeerrSession>("seerr.json").filter(|s| !s.cookie.is_empty())
}

pub fn save_seerr(session: &SeerrSession) {
    if let Err(e) = write_private("seerr.json", &serde_json::to_vec_pretty(session).unwrap()) {
        eprintln!("couldn't save the Seerr session: {e}");
    }
}

pub fn clear_seerr() {
    let _ = fs::remove_file(config_dir().join("seerr.json"));
}

/// Whether there are settings saved: none on the first start
pub fn has_settings() -> bool {
    config_dir().join("settings.json").is_file()
}

pub fn settings() -> Settings {
    read_json("settings.json").unwrap_or_default()
}

pub fn save_settings(settings: &Settings) {
    if let Err(e) = write_private(
        "settings.json",
        &serde_json::to_vec_pretty(settings).unwrap(),
    ) {
        eprintln!("couldn't save settings: {e}");
    }
}

/// A random id for this install, which Jellyfin uses to tell devices apart
pub fn device_id() -> String {
    let path = config_dir().join("device-id");
    if let Ok(id) = fs::read_to_string(&path) {
        let id = id.trim();
        if !id.is_empty() {
            return id.to_string();
        }
    }
    let id = glib::uuid_string_random().replace('-', "");
    if let Err(e) = write_private("device-id", id.as_bytes()) {
        eprintln!("couldn't save the device id: {e}");
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_servers_clears_saved_seerr_url() {
        let mut settings = Settings {
            last_server: "https://one.example".into(),
            seerr_url: "https://requests.one.example".into(),
            ..Default::default()
        };
        assert!(settings.switch_server("https://two.example"));
        assert_eq!(settings.last_server, "https://two.example");
        assert!(settings.seerr_url.is_empty());
    }

    #[test]
    fn signing_back_into_the_same_server_keeps_seerr_url() {
        let mut settings = Settings {
            last_server: "https://one.example".into(),
            seerr_url: "https://requests.one.example".into(),
            ..Default::default()
        };
        assert!(!settings.switch_server("one.example/"));
        assert_eq!(settings.last_server, "https://one.example");
        assert_eq!(settings.seerr_url, "https://requests.one.example");
    }

    #[test]
    fn first_sign_in_records_server_without_clearing() {
        let mut settings = Settings::default();
        assert!(!settings.switch_server("https://one.example"));
        assert_eq!(settings.last_server, "https://one.example");
    }

    #[test]
    fn appearance_defaults_when_missing_from_settings_json() {
        let parsed: Settings = serde_json::from_str(r#"{"volume": 80.0}"#).unwrap();
        assert_eq!(parsed.appearance, Appearance::default());
        assert_eq!(parsed.appearance.scheme, ColorScheme::Dark);
        assert_eq!(parsed.appearance.theme, Theme::Mote);
    }

    #[test]
    fn migrates_old_directory_only_when_new_is_absent() {
        let base =
            std::env::temp_dir().join(format!("mote-migrate-test-{}", glib::uuid_string_random()));
        let old = base.join("jelly");
        let new = base.join("mote");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("settings.json"), "{}").unwrap();

        move_dir_if_needed(&old, &new);
        assert!(!old.exists());
        assert!(new.join("settings.json").is_file());

        // If both exist, leave the new directory untouched
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("other.json"), "{}").unwrap();
        move_dir_if_needed(&old, &new);
        assert!(old.exists());
        assert!(!new.join("other.json").exists());

        let _ = fs::remove_dir_all(&base);
    }
}
