// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! LocalSend protocol 2.2, written from its published description.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: &str = "2.2";
/// How two copies of Share recognise each other, so they can offer words to compare.
pub const MODEL: &str = "Phosphor Share";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Info {
    pub alias: String,
    pub version: String,
    pub device_model: Option<String>,
    pub device_type: Option<String>,
    pub fingerprint: String,
    pub port: u16,
    pub protocol: String,
    pub download: bool,
    /// Newer LocalSend versions leave it out, and then it's an announcement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub announce: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub id: String,
    pub file_name: String,
    pub size: u64,
    #[serde(default)]
    pub file_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// For a text message, the text itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Prepare {
    pub info: Info,
    pub files: BTreeMap<String, FileInfo>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prepared {
    pub session_id: String,
    pub files: BTreeMap<String, String>,
}

/// `?a=1&b=two`, percent-decoded.
pub fn query(q: Option<&str>) -> BTreeMap<String, String> {
    q.unwrap_or("").split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (decode(k), decode(v))).collect()
}

fn decode(t: &str) -> String {
    let (b, mut o, mut i) = (t.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                o.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
            (b'+', ..) => o.push(b' '),
            (c, ..) => o.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

pub fn encode(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// What phones need to know to put a picture in the gallery. Everything else is just a file.
pub fn kind(name: &str) -> &'static str {
    let e = name.rsplit_once('.').map(|e| e.1.to_ascii_lowercase()).unwrap_or_default();
    match e.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "svg" => "image/svg+xml",
        "dng" => "image/x-adobe-dng",
        "rw2" => "image/x-panasonic-rw2",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "apk" => "application/vnd.android.package-archive",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "html" | "htm" => "text/html",
        "csv" => "text/csv",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries() {
        let q = query(Some("sessionId=a%20b&token=x+y&bad&z=%zz%4"));
        assert_eq!((&q["sessionId"][..], &q["token"][..], &q["z"][..]), ("a b", "x y", "%zz%4"));
        assert_eq!(query(Some(&format!("a={}", encode("ü &=%"))))["a"], "ü &=%");
    }

    #[test]
    fn what_other_versions_leave_out() {
        let i: Info =
            serde_json::from_str(r#"{"alias":"X","version":"2.0","fingerprint":"f","port":53317,"protocol":"https","announce":true,"new":1}"#)
                .unwrap();
        assert_eq!((i.announce, i.device_model), (Some(true), None));
        let f: FileInfo = serde_json::from_str(
            r#"{"id":"1","fileName":"a","size":3,"fileType":"image/png","sha256":null,"preview":null,"metadata":{"modified":"x"}}"#,
        )
        .unwrap();
        assert_eq!(f.size, 3);
        assert!(serde_json::from_str::<FileInfo>(r#"{"id":"1","fileName":"a","size":-3}"#).is_err());
    }
}
