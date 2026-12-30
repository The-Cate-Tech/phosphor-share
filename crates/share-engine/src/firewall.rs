// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Rocky's firewall keeps other devices out until its owner says otherwise. Share asks
//! `firewall-cmd`, which asks for the password itself; Share has no root part (D19).

use crate::PORT;
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wall {
    /// Other devices can reach Share.
    Open,
    Closed,
    /// No firewalld here. Something else may still be in the way.
    None,
}

fn ask(args: &[&str]) -> Option<(bool, String)> {
    let o = Command::new("firewall-cmd").args(args).env("LC_ALL", "C").stdin(std::process::Stdio::null()).output().ok()?;
    Some((o.status.success(), String::from_utf8_lossy(&o.stdout).trim().into()))
}

/// The network card that leads to the rest of the network.
fn main_card() -> Option<String> {
    let t = std::fs::read_to_string("/proc/net/route").ok()?;
    t.lines()
        .skip(1)
        .map(|l| l.split_whitespace().collect::<Vec<_>>())
        .find(|f| f.get(1) == Some(&"00000000") && f.get(7) == Some(&"00000000"))
        .map(|f| f[0].to_string())
}

/// The firewall's name for the network this PC is on, like "public".
pub fn zone() -> Option<String> {
    let of = main_card().and_then(|c| ask(&[&format!("--get-zone-of-interface={c}")])).filter(|r| r.0).map(|r| r.1);
    of.or_else(|| ask(&["--get-default-zone"]).filter(|r| r.0).map(|r| r.1))
        .filter(|z| !z.is_empty() && z.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)))
}

pub fn look() -> Wall {
    if !ask(&["--state"]).is_some_and(|r| r.0) {
        return Wall::None;
    }
    let Some(z) = zone() else { return Wall::Closed };
    let open = |kind| ask(&[&format!("--zone={z}"), &format!("--query-port={PORT}/{kind}")]).is_some_and(|r| r.0);
    if ask(&[&format!("--zone={z}"), "--get-target"]).is_some_and(|r| r.1 == "ACCEPT") || (open("tcp") && open("udp")) {
        Wall::Open
    } else {
        Wall::Closed
    }
}

/// The commands, to show before they run.
pub fn commands(open: bool, for_good: bool) -> Vec<Vec<String>> {
    let z = zone().unwrap_or("public".into());
    let what = if open { "add" } else { "remove" };
    let mut c = vec!["firewall-cmd".to_string(), format!("--zone={z}"), format!("--{what}-port={PORT}/tcp"), format!("--{what}-port={PORT}/udp")];
    let mut v = vec![c.clone()];
    if for_good {
        c.push("--permanent".into());
        v.push(c);
    }
    v
}

pub fn change(open: bool, for_good: bool) -> Result<(), String> {
    for c in commands(open, for_good) {
        let o = Command::new(&c[0]).args(&c[1..]).env("LC_ALL", "C").output().map_err(|e| format!("firewall-cmd didn't start: {e}"))?;
        if !o.status.success() {
            let t = String::from_utf8_lossy(&o.stderr).trim().to_string();
            return Err(if t.contains("Authoriz") || t.contains("authoriz") {
                "The firewall wasn't changed: no permission.".into()
            } else {
                format!("The firewall wasn't changed. It said: {}", crate::text::tame(&t))
            });
        }
    }
    Ok(())
}
