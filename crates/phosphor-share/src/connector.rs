// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What a local AI may ask of Share (D16, D17). Sending always goes to the window, where a
//! person reads the warning, the device and the files, and decides. What other devices
//! sent is never handed over: it could be written to mislead a model.

use crate::bus::{err, ok};
use crate::settings::{self, Settings};
use crate::{bus, window};
use device_trust::Friend;
use serde_json::{json, Value};
use share_engine::text::{files, tame, tame_lines, when};
use share_engine::{collect, journal, Found};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

pub const OFF: &str = "Phosphor Link is switched off. Only the user can switch it on: in Share under Settings, or with: phosphor-share link on";
const MOST: usize = 200;

pub fn schema() -> Value {
    let f = |name: &str, about: &str, props: Value, need: Value| json!({ "type": "function", "function": { "name": name, "description": about, "parameters": { "type": "object", "properties": props, "required": need, "additionalProperties": false } } });
    json!([
        f("devices", "The devices the user trusts, and which of them can be reached now. Only these can be sent to.", json!({}), json!([])),
        f(
            "send",
            "Ask the user to send files or a message to one of their trusted devices. Share shows the user the device and every file; nothing is sent unless they agree. Returns how it went. If the user says no, don't ask again. Use only files the user named; never guess a path or a device.",
            json!({
                "device": { "type": "string", "description": "A device's name, exactly as devices gave it" },
                "files": { "type": "array", "items": { "type": "string" }, "description": "Full paths of files or folders in the user's Documents, Downloads, Pictures, Music, Videos, Desktop, Public or Templates folder" },
                "text": { "type": "string", "description": "A message, instead of files" }
            }),
            json!(["device"])
        ),
        f("transfers", "The last transfers: when, which way, how many files, and whether they worked. File names are left out.", json!({}), json!([])),
    ])
}

/// Something a model asked for, checked, for a person to decide.
#[derive(Debug)]
pub struct Wish {
    pub to: Friend,
    pub files: Vec<Found>,
    /// What was named: the same files, as files and folders.
    pub chosen: Vec<PathBuf>,
    pub text: Option<String>,
}

pub fn wish(a: &Value, trusted: &[Friend], roots: &[PathBuf]) -> Result<Wish, String> {
    let name = a["device"].as_str().unwrap_or("").trim().to_lowercase();
    let mut hit = trusted.iter().filter(|f| f.name.to_lowercase() == name);
    let to = match (hit.next(), hit.next()) {
        (Some(f), None) => f.clone(),
        (Some(_), _) => return Err("Two trusted devices have that name. Ask the user to rename one in Share".into()),
        _ if trusted.is_empty() => return Err("The user doesn't trust any device yet. They can do that in Share".into()),
        _ => {
            return Err(format!(
                "There's no trusted device with that name. There is: {}",
                trusted.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ")
            ))
        }
    };
    let text = a["text"].as_str().map(str::trim).filter(|t| !t.is_empty());
    let list: Vec<&str> = match &a["files"] {
        Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
        // Small models often send one path instead of a list.
        Value::String(s) if !s.is_empty() => vec![s],
        _ => vec![],
    };
    match (text, list.is_empty()) {
        (Some(_), false) => return Err("Either files or text, not both".into()),
        (None, true) => return Err("Say which files, or give a text".into()),
        (Some(t), true) if t.len() > 32 << 10 => return Err("That text is too long for a message".into()),
        (Some(t), true) => return Ok(Wish { to, files: vec![], chosen: vec![], text: Some(tame_lines(t)) }),
        _ => {}
    }
    let chosen = list.iter().map(|p| allowed(p, roots)).collect::<Result<Vec<_>, _>>()?;
    let files = collect(&chosen)?;
    if files.len() > MOST {
        return Err(format!("That's {} files. Share takes {MOST} at most from a model; the user can send more by hand", files.len()));
    }
    // A chosen folder can hold hidden files too.
    if files.iter().any(|f| f.name.split('/').any(|p| p.starts_with('.'))) {
        return Err("There are hidden files in it, and those often hold passwords or keys. The user can send it by hand".into());
    }
    Ok(Wish { to, files, chosen, text: None })
}

/// Inside one of the usual folders, after following every link, and not hidden.
fn allowed(p: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
    let full = match p.strip_prefix("~/") {
        Some(r) => settings::home().join(r),
        None => PathBuf::from(p),
    };
    if !full.is_absolute() {
        return Err(format!("{} isn't a full path", tame(p)));
    }
    let real = full.canonicalize().map_err(|_| format!("There is no {}", tame(p)))?;
    let inside = roots.iter().filter_map(|r| r.canonicalize().ok()).find_map(|r| real.strip_prefix(&r).ok().map(Path::to_path_buf));
    match inside {
        None => {
            Err("That's outside the folders a model may ask for (Documents, Downloads, Pictures and the like). The user can send it by hand".into())
        }
        Some(i) if i.as_os_str().is_empty() => Err("That's a whole folder like Documents. Name what's meant inside it".into()),
        Some(i) if i.components().any(|c| matches!(c, Component::Normal(n) if n.to_string_lossy().starts_with('.'))) => {
            Err("That's hidden, and hidden files often hold passwords or keys. The user can send it by hand".into())
        }
        Some(_) => Ok(real),
    }
}

pub fn roots() -> Vec<PathBuf> {
    settings::folders().into_iter().map(|f| f.1).collect()
}

/// `here`: which can be reached; `None` when nobody is looking.
pub fn devices(trusted: &[Friend], here: Option<&dyn Fn(&Friend) -> bool>) -> Value {
    json!({
        "devices": trusted.iter().map(|f| json!({ "name": tame(&f.name), "can_be_reached": here.map(|h| h(f)) })).collect::<Vec<_>>(),
        "note": match here { Some(_) => "", None => "Share isn't open, so it's not known which can be reached. Asking to send opens it." },
    })
}

pub fn transfers() -> Value {
    let l: Vec<Value> = journal::read(&settings::history())
        .iter()
        .take(10)
        .map(|e| {
            json!({ "when": when(e.time), "way": if e.sent { "sent" } else { "received" }, "device": tame(&e.device),
                "what": files(e.count), "worked": e.trouble.is_empty() })
        })
        .collect();
    json!({ "transfers": l })
}

/// `phosphor-share call TOOL {...}`: one question, one answer.
pub fn call(tool: &str, args: Value) -> Value {
    if !Settings::load().link {
        return err(OFF);
    }
    if !["devices", "send", "transfers"].contains(&tool) {
        return err("Share has three tools: devices, send and transfers");
    }
    let wait = Duration::from_secs(if tool == "send" { 3600 } else { 10 });
    if let Some(a) = bus::ask(tool, &args, wait) {
        return a;
    }
    let trusted = match device_trust::Book::open(&settings::data_dir().join("trusted.json")) {
        Ok(b) => b.friends,
        Err(e) => return err(e),
    };
    match tool {
        "devices" => ok(devices(&trusted, None)),
        "transfers" => ok(transfers()),
        _ => {
            // Say what's wrong right away, before a window appears for nothing.
            if let Err(e) = wish(&args, &trusted, &roots()) {
                return err(e);
            }
            open_and_ask(&args, wait)
        }
    }
}

fn open_and_ask(args: &Value, wait: Duration) -> Value {
    let cant = || err("A person has to agree, and Share's window can't open here. Ask the user to send it by hand");
    let Some(w) = window() else { return cant() };
    let null = std::process::Stdio::null;
    let Ok(mut w) = std::process::Command::new(w).stdin(null()).stdout(null()).stderr(null()).spawn() else { return cant() };
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(150));
        if let Some(a) = bus::ask("send", args, wait) {
            return a;
        }
        // It ends by itself with 0 when it only woke up a window that was already open.
        if w.try_wait().is_ok_and(|s| s.is_some_and(|s| !s.success())) {
            break;
        }
    }
    cant()
}

#[cfg(test)]
mod tests {
    use super::*;
    use device_trust::Fp;

    #[test]
    fn a_model_can_only_ask_for_ordinary_files_and_trusted_devices() {
        let d = std::env::temp_dir().join(format!("share-fence-{}", std::process::id()));
        let docs = d.join("Documents");
        for (p, t) in [
            ("Documents/a.txt", "a"),
            ("Documents/.secret", "s"),
            ("Documents/deep/.git/config", "g"),
            ("Documents/ok/b.txt", "b"),
            (".ssh/id", "key"),
            ("Documents2/x", "x"),
        ] {
            let p = d.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        }
        std::os::unix::fs::symlink(d.join(".ssh/id"), docs.join("innocent.txt")).unwrap();
        let me = [Friend { key: Fp::of(b"1"), name: "Fold".into(), since: 0, without_asking: false }];
        let roots = [docs.clone()];
        let ask = |dev: &str, p: &str| wish(&json!({ "device": dev, "files": [p] }), &me, &roots);
        let at = |p: &str| d.join(p).display().to_string();
        assert_eq!(ask("fold", &at("Documents/a.txt")).unwrap().files.len(), 1);
        assert_eq!(ask("Fold", &at("Documents/ok")).unwrap().files[0].name, "ok/b.txt");
        for bad in [
            at("Documents/.secret"),
            at("Documents/deep"),
            at("Documents/innocent.txt"),
            at("Documents/../.ssh/id"),
            at("Documents2/x"),
            at("Documents"),
            at("Documents/none"),
            "/etc/passwd".into(),
            "a.txt".into(),
        ] {
            assert!(ask("Fold", &bad).is_err(), "{bad}");
        }
        assert!(ask("Stranger", &at("Documents/a.txt")).unwrap_err().contains("Fold"));
        assert!(wish(&json!({ "device": "Fold" }), &me, &roots).is_err());
        assert!(wish(&json!({ "device": "Fold", "text": "hi", "files": ["/x"] }), &me, &roots).is_err());
        assert_eq!(wish(&json!({ "device": "Fold", "text": "hi\u{202e}" }), &me, &roots).unwrap().text.unwrap(), "hi\u{fffd}");
        std::fs::remove_dir_all(d).unwrap();
    }
}
