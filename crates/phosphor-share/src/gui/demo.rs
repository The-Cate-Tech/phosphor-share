// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! `PHOSPHOR_SHARE_DEMO=1`: made-up devices for screenshots. No network, and none of your
//! settings are read or changed.

use device_trust::{Fp, Friend};
use share_engine::journal::Entry;
use share_engine::text::now;
use share_engine::{Ask, Device, Known, State, Transfer, What};
use std::time::Instant;

pub fn on() -> bool {
    std::env::var_os("PHOSPHOR_SHARE_DEMO").is_some()
}
pub fn show() -> String {
    std::env::var("PHOSPHOR_SHARE_DEMO").unwrap_or_default()
}

pub fn devices() -> Vec<Device> {
    let d = |n: &str, share, kind: &str, ip: &str| Device {
        key: Fp::of(n.as_bytes()),
        name: n.into(),
        is_share: share,
        kind: kind.into(),
        addr: format!("{ip}:53317").parse().unwrap(),
        seen: Instant::now(),
    };
    vec![
        d("Silver Otter", true, "desktop", "192.168.1.31"),
        d("Pocket Fold", false, "mobile", "192.168.1.24"),
        d("Nice Orange", false, "mobile", "192.168.1.57"),
    ]
}
pub fn trusted() -> Vec<Friend> {
    ["Silver Otter", "Pocket Fold", "Travel Laptop"]
        .iter()
        .map(|n| Friend { key: Fp::of(n.as_bytes()), name: n.to_string(), since: now() - 90000, without_asking: *n != "Travel Laptop" })
        .collect()
}
pub fn running() -> Transfer {
    let what = What { names: vec!["Barn Dance/reel 1.mov".into()], count: 14, bytes: 8_400_000_000, message: false };
    Transfer { id: 1, sent: true, device: "Silver Otter".into(), what, done: 5_300_000_000, state: State::Running, place: None, ai: false }
}
pub fn history() -> Vec<Entry> {
    let e = |ago: u64, sent, device: &str, name: &str, count, bytes, trouble: &str, ai| Entry {
        time: now() - ago * 60,
        sent,
        device: device.into(),
        names: if name.is_empty() { vec![] } else { vec![name.into()] },
        count,
        bytes,
        trouble: trouble.into(),
        place: (!sent && !name.is_empty()).then(|| "/tmp".into()),
        ai,
    };
    vec![
        e(12, false, "Pocket Fold", "IMG_2041.dng", 6, 148_000_000, "", false),
        e(40, true, "Pocket Fold", "Shopping list.pdf", 1, 84_000, "", true),
        e(65, false, "Pocket Fold", "", 1, 40, "", false),
        e(300, true, "Travel Laptop", "backup.tar.zst", 1, 2_100_000_000, "The other device said no.", false),
    ]
}
pub fn ask(known: Known) -> Ask {
    let name = if known == Known::Pretender { "Pocket Fold" } else { "Nice Orange" };
    let files = vec![("Holiday/beach.jpg".to_string(), 4_200_000), ("Holiday/boat.jpg".into(), 3_900_000), ("Holiday/map.pdf".into(), 810_000)];
    Ask { id: 9, name: name.into(), known, from: "192.168.1.57".parse().unwrap(), bytes: 8_910_000, files, message: false }
}
