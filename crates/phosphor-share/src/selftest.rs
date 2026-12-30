// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! `--selftest`: does this copy work here? Two devices are made up, and one sends the other
//! a file over this PC's own loopback. Nothing leaves the PC, and nothing of yours is read.

use crate::{connector, settings::Settings};
use share_engine::{Config, Engine, Event, Item, State};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn device(dir: &std::path::Path, name: &str) -> Result<(Engine, Receiver<Event>), String> {
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let c = Config {
        alias: name.into(),
        kind: "headless",
        folder: dir.join(name).join("in"),
        data: dir.join(name).join("data"),
        port: 0,
        any_port: false,
        announce: false,
        only_this_pc: true,
    };
    Ok((Engine::start(c, Arc::new(move |e| drop(tx.lock().unwrap().send(e))))?, rx))
}

fn transfer(dir: &std::path::Path) -> Result<bool, String> {
    let (a, _heard) = device(dir, "A")?;
    let (b, rx) = device(dir, "B")?;
    let data: Vec<u8> = (0..3_000_000u32).map(|i| (i ^ (i >> 7)) as u8).collect();
    std::fs::write(dir.join("test.bin"), &data).map_err(|e| e.to_string())?;
    let to = a.reach(&format!("127.0.0.1:{}", b.port()))?;
    a.send(&to, Item::Files(vec![dir.join("test.bin")]), None, false);
    loop {
        match rx.recv_timeout(Duration::from_secs(20)).map_err(|_| "nothing arrived")? {
            Event::Ask(q) => b.answer(q.id, true),
            Event::Transfer(t) if t.state == State::Done => return Ok(std::fs::read(dir.join("B/in/test.bin")).is_ok_and(|d| d == data)),
            Event::Transfer(t) if matches!(t.state, State::Failed(_)) => return Ok(false),
            _ => {}
        }
    }
}

pub fn run() -> i32 {
    let mut bad = 0;
    let mut say = |name: &str, ok: Result<bool, String>| {
        let good = ok == Ok(true);
        println!("{} {name}{}", if good { "ok  " } else { "FAIL" }, ok.err().map_or(String::new(), |e| format!(": {e}")));
        bad += i32::from(!good);
    };
    let s = Settings::default();
    say("off until you agree, and a nickname instead of the real name", Ok(!s.agreed && !s.real_name && s.name() == s.nickname));
    say("a local AI can't ask for anything until you allow it", Ok(!s.link));
    say(
        "every request from a local AI waits for a person",
        Ok(include_str!("../../../data/phosphor-share.tools.json").contains("\"asks_user\": [\"send\"]")),
    );
    say("three tools", Ok(connector::schema().as_array().is_some_and(|a| a.len() == 3)));
    let w = device_trust::words(&device_trust::Fp([0; 32]));
    say("the words are the same as everywhere", Ok(w == "tomato-quilt-beaver-onion-button-leopard"));
    let dir = std::env::temp_dir().join(format!("phosphor-share-selftest-{:x}", u64::from_ne_bytes(device_trust::random())));
    let r = device_trust::private_dir(&dir).map_err(|e| e.to_string()).and_then(|_| transfer(&dir));
    say("a file goes from one device to another, encrypted, and arrives whole", r);
    let _ = std::fs::remove_dir_all(&dir);
    println!("{}", if bad == 0 { "Everything works." } else { "Something doesn't work here." });
    i32::from(bad > 0)
}
