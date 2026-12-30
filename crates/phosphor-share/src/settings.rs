// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: String,
    /// The first notice was read and agreed to. Until then: no network at all.
    pub agreed: bool,
    /// What other devices see, made up on the first start.
    pub nickname: String,
    /// Show the computer's real name instead. Off, and only a person can switch it on.
    pub real_name: bool,
    /// Phosphor Link: let Phosphor Local AI ask for something to be sent.
    pub link: bool,
    /// Where received files go. None: Downloads/Share
    pub folder: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { look: "modern".into(), agreed: false, nickname: new_nickname(), real_name: false, link: false, folder: None }
    }
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").unwrap_or_else(|| "/root".into()).into()
}
fn base(var: &str, at_home: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(at_home))
}
pub fn data_dir() -> PathBuf {
    base("XDG_DATA_HOME", ".local/share").join("phosphor-share")
}
pub fn history() -> PathBuf {
    data_dir().join("history.jsonl")
}
fn file() -> PathBuf {
    base("XDG_CONFIG_HOME", ".config").join("phosphor-share/settings.json")
}

/// The usual folders, in this person's language: ("DOWNLOAD", /home/dan/Downloads)
pub fn folders() -> Vec<(String, PathBuf)> {
    let t = std::fs::read_to_string(base("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs")).unwrap_or_default();
    parse_folders(&t, &home())
}
fn parse_folders(t: &str, home: &std::path::Path) -> Vec<(String, PathBuf)> {
    let set: Vec<(String, PathBuf)> = t
        .lines()
        .filter_map(|l| {
            let (k, v) = l.trim().strip_prefix("XDG_")?.split_once("_DIR=")?;
            let v = v.trim().trim_matches('"');
            let p = match v.strip_prefix("$HOME") {
                Some(r) => home.join(r.trim_start_matches('/')),
                None => PathBuf::from(v),
            };
            p.is_absolute().then_some((k.to_string(), p))
        })
        .collect();
    let usual = [
        ("DESKTOP", "Desktop"),
        ("DOWNLOAD", "Downloads"),
        ("TEMPLATES", "Templates"),
        ("PUBLICSHARE", "Public"),
        ("DOCUMENTS", "Documents"),
        ("MUSIC", "Music"),
        ("PICTURES", "Pictures"),
        ("VIDEOS", "Videos"),
    ];
    usual
        .iter()
        .map(|(k, d)| (k.to_string(), set.iter().find(|s| s.0 == *k).map_or_else(|| home.join(d), |s| s.1.clone())))
        // A folder that's switched off points at the whole home folder. That's not one of them.
        .filter(|(_, p)| p.components().count() > home.components().count() || !home.starts_with(p))
        .collect()
}

impl Settings {
    pub fn load() -> Settings {
        let have = std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok());
        have.unwrap_or_else(|| {
            let s = Settings::default();
            let _ = s.save(); // so that the nickname stays
            s
        })
    }
    pub fn save(&self) -> Result<(), String> {
        let t = serde_json::to_string_pretty(self).unwrap_or_default();
        device_trust::write_private(&file(), t.as_bytes()).map_err(|e| format!("The settings can't be saved: {e}"))
    }
    /// The name other devices see.
    pub fn name(&self) -> String {
        match host() {
            Some(h) if self.real_name => h,
            _ => self.nickname.clone(),
        }
    }
    pub fn receive_folder(&self) -> PathBuf {
        self.folder.clone().unwrap_or_else(|| {
            let d = folders().into_iter().find(|f| f.0 == "DOWNLOAD").map_or_else(|| home().join("Downloads"), |f| f.1);
            d.join("Share")
        })
    }
}

/// This computer's own name, without the network's.
pub fn host() -> Option<String> {
    let t = std::fs::read_to_string("/proc/sys/kernel/hostname").ok()?;
    let h = t.trim().split('.').next().unwrap_or("").to_string();
    (!h.is_empty()).then_some(h)
}

/// What a nickname would give away, if anything.
pub fn gives_away(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    let user = std::env::var("USER").ok().or_else(|| home().file_name().map(|f| f.to_string_lossy().into_owned()));
    let real = real_user_name();
    let holds = |x: &Option<String>| x.as_ref().is_some_and(|x| x.len() >= 3 && x != "localhost" && x != "root" && n.contains(&x.to_lowercase()));
    if holds(&host()) {
        return Some("this computer's real name");
    }
    if holds(&user) || real.iter().any(|w| n.split(|c: char| !c.is_alphanumeric()).any(|x| x == w)) {
        return Some("your name");
    }
    None
}
fn real_user_name() -> Vec<String> {
    let me = unsafe { libc::getuid() }.to_string();
    let t = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let g =
        t.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f.get(2) == Some(&me.as_str())).and_then(|f| f.get(4).map(|g| g.to_string()));
    g.unwrap_or_default().split(',').next().unwrap_or("").split_whitespace().map(str::to_lowercase).filter(|w| w.len() >= 3 && w != "root").collect()
}

pub fn new_nickname() -> String {
    const A: [&str; 32] = [
        "Amber", "Bold", "Brave", "Bright", "Calm", "Clever", "Copper", "Cosmic", "Crisp", "Daring", "Eager", "Gentle", "Golden", "Happy", "Hidden",
        "Honest", "Jolly", "Kind", "Lucky", "Mellow", "Misty", "Nimble", "Patient", "Polite", "Quick", "Quiet", "Silver", "Steady", "Sunny", "Swift",
        "Warm", "Witty",
    ];
    const B: [&str; 32] = [
        "Acorn", "Anchor", "Badger", "Beacon", "Canoe", "Comet", "Compass", "Falcon", "Fern", "Harbor", "Heron", "Kettle", "Lantern", "Maple",
        "Meadow", "Otter", "Owl", "Pebble", "Pine", "Puffin", "Quill", "Raven", "River", "Robin", "Rocket", "Saddle", "Sparrow", "Teapot", "Thistle",
        "Tiger", "Walnut", "Willow",
    ];
    let [a, b] = device_trust::random::<2>();
    format!("{} {}", A[a as usize % 32], B[b as usize % 32])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nickname_and_not_the_real_name_at_first() {
        let s = Settings::default();
        assert!(!s.real_name && !s.agreed && !s.link);
        assert_eq!(s.name(), s.nickname);
        assert_eq!(s.nickname.split(' ').count(), 2);
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert!(!old.real_name && !old.nickname.is_empty());
    }

    #[test]
    fn folders_in_any_language_but_never_the_whole_home() {
        let h = std::path::Path::new("/home/dan");
        let f = parse_folders("# x\nXDG_DOWNLOAD_DIR=\"$HOME/T\u{e9}l\u{e9}chargements\"\nXDG_DESKTOP_DIR=\"$HOME/\"\nXDG_MUSIC_DIR=\"/mnt/music\"\nXDG_VIDEOS_DIR=\"/\"\n", h);
        let get = |k: &str| f.iter().find(|x| x.0 == k).map(|x| x.1.display().to_string());
        assert_eq!(get("DOWNLOAD").unwrap(), "/home/dan/T\u{e9}l\u{e9}chargements");
        assert_eq!(get("MUSIC").unwrap(), "/mnt/music");
        assert_eq!(get("PICTURES").unwrap(), "/home/dan/Pictures");
        assert_eq!((get("DESKTOP"), get("VIDEOS")), (None, None));
    }

    #[test]
    fn notices_that_a_nickname_is_the_real_name() {
        if let Some(h) = host().filter(|h| h.len() >= 3 && h != "localhost") {
            assert_eq!(gives_away(&format!("The {} box", h.to_uppercase())), Some("this computer's real name"));
        }
        assert_eq!(gives_away("Zz"), None);
    }
}
