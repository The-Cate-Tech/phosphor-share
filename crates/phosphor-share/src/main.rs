// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! `phosphor-share` in the terminal. Links no GTK, so it works on a server and over SSH.

use device_trust::{words, Friend};
use phosphor_share::settings::{self, Settings};
use phosphor_share::{connector, notices, selftest, window, VERSION};
use share_engine::text::{device_name, files, now, size, tame, tame_lines, when};
use share_engine::{firewall, journal, Config, Device, Engine, Event, Item, Known, State, Transfer};
use std::io::{IsTerminal, Read, Write};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const HELP: &str = "Phosphor Share: send files between your own devices. No account, no cloud.
Works with other PCs that have Share, and with anything that has LocalSend.

  phosphor-share                   open the window
  phosphor-share open FILE...      open the window with these ready to send
  phosphor-share devices           who's on this network
  phosphor-share send DEVICE FILE...   send files or folders (also: --pin 1234)
  phosphor-share text DEVICE MESSAGE   send a message (- reads it from a pipe)
  phosphor-share receive           wait for files; asks before taking any
  phosphor-share words             this PC's six words, to compare
  phosphor-share trust DEVICE      remember a device by its key
  phosphor-share trusted           the devices you trust
  phosphor-share forget NAME       stop trusting one
  phosphor-share name              what other devices see
  phosphor-share name new          make up another nickname
  phosphor-share name set NAME     choose your own
  phosphor-share name real         use this PC's real name (says first what that shows)
  phosphor-share history [clear]   what was sent and received
  phosphor-share firewall [open|always|close]   let other devices reach this PC
  phosphor-share link [on|off]     let Phosphor Local AI ask for something to be sent

DEVICE is a name from the list, or an address like 192.168.1.20.

  --selftest  --tool-schema  --version  --help

Exit code: 0 fine, 1 it didn't work, 2 not understood.";

type Code = Result<i32, String>;

fn main() {
    // `phosphor-share history | head` should end quietly.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    let os: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let a: Vec<String> = os.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let r = match &a[..] {
        [] => open(&[]),
        ["open", ..] => open(&os[1..]),
        ["devices"] => devices(),
        ["send", "--pin", pin, to, _, ..] => send(to, Item::Files(os[4..].iter().map(Into::into).collect()), Some(pin.to_string())),
        ["send", to, _, ..] if !to.starts_with('-') => send(to, Item::Files(os[2..].iter().map(Into::into).collect()), None),
        ["text", to, "-"] => {
            let mut t = String::new();
            match std::io::stdin().take(64 << 10).read_to_string(&mut t) {
                Ok(_) if !t.trim().is_empty() => send(to, Item::Text(t.trim_end().into()), None),
                _ => Err("There was no text to send.".into()),
            }
        }
        ["text", to, t, more @ ..] => send(to, Item::Text(std::iter::once(t).chain(more).copied().collect::<Vec<_>>().join(" ")), None),
        ["receive"] => receive(),
        ["words"] => my_words(),
        ["trust", d] => trust(d),
        ["trusted"] => trusted(),
        ["forget", n] => forget(n),
        ["name"] => {
            println!("{}", Settings::load().name());
            Ok(0)
        }
        ["name", "new"] => rename(settings::new_nickname()),
        ["name", "real"] => real_name(),
        ["name", "set", n @ ..] if !n.is_empty() => own_name(&n.join(" ")),
        ["history"] => history(),
        ["history", "clear"] => journal::clear(&settings::history()).map(|_| {
            println!("Deleted. The files themselves are still where they were.");
            0
        }),
        ["firewall"] => wall(),
        ["firewall", w @ ("open" | "always" | "close")] => change_wall(w),
        ["link"] => {
            println!("Phosphor Link is {}.", if Settings::load().link { "on" } else { "off" });
            Ok(0)
        }
        ["link", s @ ("on" | "off")] => link(*s == "on"),
        ["call", tool] => call(tool, "{}"),
        ["call", tool, args] => call(tool, args),
        ["--tool-schema"] => {
            println!("{}", serde_json::to_string_pretty(&connector::schema()).unwrap_or_default());
            Ok(0)
        }
        ["--selftest"] => Ok(selftest::run()),
        ["--version" | "-V"] => {
            println!("Phosphor Share {VERSION}");
            Ok(0)
        }
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            Ok(0)
        }
        _ => {
            eprintln!("That's not something Share knows. phosphor-share --help lists what it does.");
            Ok(2)
        }
    };
    std::process::exit(r.unwrap_or_else(|e| {
        eprintln!("{e}");
        1
    }));
}

fn open(f: &[std::ffi::OsString]) -> Code {
    use std::os::unix::process::CommandExt;
    match window() {
        // Files, never switches: a file may be called --help.
        Some(w) => Err(format!(
            "The window didn't start: {}",
            std::process::Command::new(w).args(f.iter().map(|f| std::path::absolute(f).unwrap_or(f.into()))).exec()
        )),
        None => Err("There's no desktop here to open a window on. phosphor-share --help shows what works in the terminal.".into()),
    }
}

/// Only a person at a keyboard can answer; a program that a model runs can't.
fn typed(question: &str, word: &str) -> Result<bool, String> {
    if !std::io::stdin().is_terminal() {
        return Err("This needs a person at a terminal, or Share's window.".into());
    }
    print!("{question}");
    let _ = std::io::stdout().flush();
    let mut t = String::new();
    let _ = std::io::stdin().read_line(&mut t);
    Ok(t.trim().eq_ignore_ascii_case(word))
}

fn para(t: &str) {
    let mut line = String::new();
    for w in t.split_whitespace() {
        if line.chars().count() + w.chars().count() > 76 {
            println!("{line}");
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    println!("{line}\n");
}

/// Nothing touches the network before this (D12).
fn agreed() -> Result<Settings, String> {
    let mut s = Settings::load();
    if s.agreed {
        return Ok(s);
    }
    println!("Before Share uses the network for the first time:\n");
    for (t, more) in notices::first_run(&s.name()) {
        para(&format!("{t}. {more}"));
    }
    if !typed("Type yes to go on: ", "yes")? {
        return Err("Share stays off.".into());
    }
    s.agreed = true;
    s.save()?;
    println!();
    Ok(s)
}

struct Share {
    e: Engine,
    rx: Receiver<Heard>,
    tx: std::sync::mpsc::Sender<Heard>,
}
enum Heard {
    Event(Event),
    Line(Option<String>),
}

fn start(any_port: bool) -> Result<Share, String> {
    // A connection that breaks is an error to report. With the setting from main() it would
    // end the program without a word.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    let s = agreed()?;
    let (tx, rx) = channel();
    let t = Mutex::new(tx.clone());
    let c = Config {
        alias: s.name(),
        kind: "headless",
        folder: s.receive_folder(),
        data: settings::data_dir(),
        port: share_engine::PORT,
        any_port,
        announce: true,
        only_this_pc: false,
    };
    let e = Engine::start(c, Arc::new(move |x| drop(t.lock().unwrap().send(Heard::Event(x)))))?;
    Ok(Share { e, rx, tx })
}

impl Share {
    fn trusted_name(&self, d: &Device) -> Option<String> {
        self.e.trusted().into_iter().find(|f| f.key == d.key).map(|f| f.name)
    }

    /// Wait until a device with this name answers. A name of a trusted device only ever
    /// means that device, never another one that calls itself the same.
    fn find(&self, who: &str) -> Result<Device, String> {
        if who.parse::<std::net::IpAddr>().is_ok() || who.parse::<std::net::SocketAddr>().is_ok() {
            return self.e.reach(who);
        }
        let w = who.to_lowercase();
        let friends: Vec<Friend> = self.e.trusted().into_iter().filter(|f| f.name.to_lowercase() == w).collect();
        let end = Instant::now() + Duration::from_secs(6);
        let mut seen: Vec<Device>;
        loop {
            seen = self.e.devices();
            let hit: Vec<&Device> = if friends.is_empty() {
                seen.iter().filter(|d| d.name.to_lowercase() == w).collect()
            } else {
                seen.iter().filter(|d| friends.iter().any(|f| f.key == d.key)).collect()
            };
            match hit[..] {
                [d] => return Ok(d.clone()),
                [_, _, ..] => {
                    return Err(format!(
                        "More than one device is called {}. Use its address: {}",
                        tame(who),
                        hit.iter().map(|d| d.addr.ip().to_string()).collect::<Vec<_>>().join(" or ")
                    ))
                }
                [] => {}
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() || matches!(self.rx.recv_timeout(left), Err(RecvTimeoutError::Disconnected)) {
                break;
            }
        }
        let others = if seen.is_empty() {
            "No other device answered".into()
        } else {
            format!("There is: {}", seen.iter().map(|d| self.trusted_name(d).unwrap_or(d.name.clone())).collect::<Vec<_>>().join(", "))
        };
        Err(format!("{} isn't here. {others}.{}", tame(who), closed_hint()))
    }
}

fn closed_hint() -> &'static str {
    if firewall::look() == firewall::Wall::Closed {
        "\nThis PC's firewall keeps other devices out, so they may be there and not seen. See: phosphor-share firewall"
    } else {
        ""
    }
}

fn devices() -> Code {
    let s = start(true)?;
    std::thread::sleep(Duration::from_secs(4));
    let l = s.e.devices();
    for d in &l {
        let t = s.trusted_name(d);
        let how = match (&t, d.is_share) {
            (Some(_), _) => "trusted",
            (_, true) => "Phosphor Share",
            _ => "LocalSend",
        };
        println!("{:<28} {:<16} {how}", t.as_ref().unwrap_or(&d.name), d.addr.ip());
    }
    if l.is_empty() {
        println!("No other device answered. Is LocalSend or Share open on it, on the same network?{}", closed_hint());
    }
    Ok(0)
}

fn send(to: &str, what: Item, pin: Option<String>) -> Code {
    let s = start(true)?;
    let d = s.find(to)?;
    let name = s.trusted_name(&d);
    println!(
        "Sending to {} ({}){}",
        name.as_ref().unwrap_or(&d.name),
        d.addr.ip(),
        if name.is_some() { "" } else { ". You haven't trusted this device, so check that it's the right one" }
    );
    let id = s.e.send(&d, what, pin, false);
    println!("Waiting for a yes on the other device...");
    follow(&s, |t| t.id == id)
}

fn progress(t: &Transfer) {
    if std::io::stdout().is_terminal() && t.what.bytes > 0 {
        print!("\r\x1b[K{} of {}", size(t.done), size(t.what.bytes));
        let _ = std::io::stdout().flush();
    }
}

fn follow(s: &Share, mine: impl Fn(&Transfer) -> bool) -> Code {
    for h in &s.rx {
        let Heard::Event(Event::Transfer(t)) = h else { continue };
        if !mine(&t) {
            continue;
        }
        match &t.state {
            State::Done => {
                println!(
                    "\r\x1b[KSent: {}",
                    if t.what.message { "the message".into() } else { format!("{}, {}", files(t.what.count), size(t.what.bytes)) }
                );
                return Ok(0);
            }
            State::Failed(w) if w == "PIN" => return Err("The other device wants a PIN: phosphor-share send --pin 1234 DEVICE FILE".into()),
            State::Failed(w) => return Err(format!("\nIt wasn't sent. {}", tame(w))),
            State::Running => progress(&t),
            State::Waiting => {}
        }
    }
    Err("Share stopped.".into())
}

fn receive() -> Code {
    let s = start(false)?;
    let set = Settings::load();
    println!("This PC is \u{201c}{}\u{201d}. Files go to {}", s.e.alias(), set.receive_folder().display());
    println!("Waiting. Ctrl+C ends it, and then nobody can see this PC any more.{}", closed_hint());
    let person = std::io::stdin().is_terminal();
    if person {
        let tx = s.tx.clone();
        std::thread::spawn(move || {
            for l in std::io::stdin().lines() {
                let _ = tx.send(Heard::Line(l.ok()));
            }
        });
    } else {
        println!("Nobody can answer questions here, so only trusted devices get through.");
    }
    let mut open: Option<u64> = None;
    for h in &s.rx {
        match h {
            Heard::Event(Event::Ask(q)) => {
                let who = match q.known {
                    Known::Trusted => format!("{} (trusted)", q.name),
                    Known::Stranger => format!("{} at {}, which you don't know", q.name, q.from),
                    Known::Pretender => format!(
                        "CAREFUL: a device at {} uses the name of one you trust, but isn't it, or can't prove it. It calls itself {}",
                        q.from, q.name
                    ),
                };
                println!("\n{who}");
                if q.message {
                    println!("wants to send you a message.");
                } else {
                    println!("wants to send {}, {}:", files(q.files.len()), size(q.bytes));
                    for (n, b) in q.files.iter().take(12) {
                        println!("  {n}  ({})", size(*b));
                    }
                    if q.files.len() > 12 {
                        println!("  and {} more", q.files.len() - 12);
                    }
                }
                if person {
                    print!("Take it? Type yes: ");
                    let _ = std::io::stdout().flush();
                    open = Some(q.id);
                } else {
                    s.e.answer(q.id, false);
                    println!("Refused.");
                }
            }
            Heard::Line(l) => {
                if let Some(q) = open.take() {
                    let yes = l.is_some_and(|l| l.trim().eq_ignore_ascii_case("yes"));
                    s.e.answer(q, yes);
                    println!("{}", if yes { "Taking it." } else { "Refused." });
                }
            }
            Heard::Event(Event::Gone(q)) if open == Some(q) => {
                open = None;
                println!("\nToo late: it isn't being offered any more.");
            }
            Heard::Event(Event::Message { from, trusted, text }) => {
                println!("\nMessage from {from}{}:\n{}\n", if trusted { "" } else { " (not a trusted device)" }, tame_lines(&text))
            }
            Heard::Event(Event::Trouble(t)) => println!("\n{}", tame(&t)),
            Heard::Event(Event::Transfer(t)) if !t.what.message => match &t.state {
                State::Done => println!(
                    "\r\x1b[KReceived {} from {}: {}",
                    files(t.what.count),
                    t.device,
                    t.place.as_ref().map_or(String::new(), |p| tame(&p.display().to_string()))
                ),
                State::Failed(w) => println!("\r\x1b[KFrom {}: {}", t.device, tame(w)),
                _ => progress(&t),
            },
            _ => {}
        }
    }
    Ok(0)
}

fn my_words() -> Code {
    let i = device_trust::Identity::load_or_new(&settings::data_dir().join("identity"), "Phosphor Share")?;
    println!("{}", words(&i.fp));
    Ok(0)
}

fn trust(who: &str) -> Code {
    let s = start(true)?;
    let d = s.find(who)?;
    println!("{} at {}", d.name, d.addr.ip());
    if d.is_share {
        println!("\n  Its words:      {}\n  This PC's:      {}\n", words(&d.key), words(&s.e.key()));
        para("Look at the other device, in Share under \u{201c}My words\u{201d}. Trust it only if it shows exactly its words there. If they differ, another device is in between.");
    } else {
        para("LocalSend can't show words to compare. Make sure that this is your device: is its LocalSend open right now, with this name? From now on Share knows it by its key, and no other device can take its place.");
    }
    para("Files from a trusted device arrive without asking. You can change that in Share's window.");
    if !typed("Type yes to trust it: ", "yes")? {
        println!("Not trusted.");
        return Ok(0);
    }
    s.e.trust(Friend { key: d.key, name: d.name.clone(), since: now(), without_asking: true })?;
    println!("{} is trusted. Do the same on the other device, if it has Share.", d.name);
    Ok(0)
}

fn book() -> Result<device_trust::Book, String> {
    device_trust::Book::open(&settings::data_dir().join("trusted.json"))
}

fn trusted() -> Code {
    let b = book()?;
    if b.friends.is_empty() {
        println!("None yet.");
    }
    for f in b.friends {
        println!("{:<28} since {}, {}", f.name, when(f.since), if f.without_asking { "its files arrive without asking" } else { "asks each time" });
    }
    Ok(0)
}

fn forget(n: &str) -> Code {
    let mut b = book()?;
    let k: Vec<Friend> = b.friends.iter().filter(|f| f.name.eq_ignore_ascii_case(n)).cloned().collect();
    if k.is_empty() {
        return Err(format!("You don't trust a device called {}.", tame(n)));
    }
    for f in k {
        b.remove(&f.key)?;
    }
    println!("Forgotten. If Share's window is open, close and open it.");
    Ok(0)
}

fn rename(n: String) -> Code {
    let mut s = Settings::load();
    s.nickname = device_name(&n);
    s.real_name = false;
    s.save()?;
    println!("Other devices see \u{201c}{}\u{201d}, from the next start of Share.", s.nickname);
    Ok(0)
}

fn own_name(n: &str) -> Code {
    if let Some(w) = settings::gives_away(n) {
        para(&notices::own_name(w));
        if !typed("Type yes to use it anyway: ", "yes")? {
            println!("Nothing was changed.");
            return Ok(0);
        }
    }
    rename(n.into())
}

fn real_name() -> Code {
    let h = settings::host().ok_or("This PC has no name of its own.")?;
    println!("{}\n", notices::REAL_NAME_TITLE);
    notices::real_name(&h).iter().for_each(|t| para(t));
    if !typed("Type yes to show it, or press Enter to keep the nickname: ", "yes")? {
        println!("Other devices still see \u{201c}{}\u{201d}.", Settings::load().name());
        return Ok(0);
    }
    let mut s = Settings::load();
    s.real_name = true;
    s.save()?;
    println!("Other devices see \u{201c}{h}\u{201d}, from the next start of Share. Back to a nickname: phosphor-share name new");
    Ok(0)
}

fn history() -> Code {
    let v = journal::read(&settings::history());
    if v.is_empty() {
        println!("Nothing yet.");
    }
    for e in v.iter().take(50) {
        let what = match (&e.names[..], e.count) {
            ([], _) => "a message".into(),
            ([n, ..], 1) => tame(n),
            ([n, ..], c) => format!("{} and {} more", tame(n), c - 1),
        };
        let ai = if e.ai { ", asked for by a local AI" } else { "" };
        println!(
            "{}  {} {}: {what}{ai}{}",
            when(e.time),
            if e.sent { "to" } else { "from" },
            tame(&e.device),
            if e.trouble.is_empty() { String::new() } else { format!(". {}", tame(&e.trouble)) }
        );
    }
    Ok(0)
}

fn wall() -> Code {
    match firewall::look() {
        firewall::Wall::Open => println!("Other devices can reach Share on this network."),
        firewall::Wall::None => println!("The usual firewall (firewalld) isn't running here."),
        firewall::Wall::Closed => {
            para(&notices::firewall(&firewall::zone().unwrap_or("public".into())));
            println!("Until the next restart:   phosphor-share firewall open");
            println!("For good:                 phosphor-share firewall always");
        }
    }
    Ok(0)
}

fn change_wall(w: &str) -> Code {
    let (open, good) = (w != "close", w != "open");
    println!("This runs:");
    for c in firewall::commands(open, good) {
        println!("  {}", c.join(" "));
    }
    firewall::change(open, good)?;
    println!(
        "{}",
        match w {
            "open" => "Open until the next restart. Close it sooner with: phosphor-share firewall close",
            "always" => "Open, also after a restart. Close it with: phosphor-share firewall close",
            _ => "Closed. Share can still send to devices by their address.",
        }
    );
    Ok(0)
}

fn link(on: bool) -> Code {
    if on {
        println!("{}\n", notices::AI_TITLE);
        notices::AI_LINK.iter().for_each(|t| para(t));
        // A program that a model runs has no terminal, so it can't switch this on for itself.
        if !typed("Type yes to allow it: ", "yes")? {
            println!("Phosphor Link stays as it was.");
            return Ok(0);
        }
    }
    let mut s = Settings::load();
    s.link = on;
    s.save()?;
    println!("Phosphor Link is {}. If Share's window is open, close and open it.", if on { "on" } else { "off" });
    Ok(0)
}

fn call(tool: &str, args: &str) -> Code {
    let a = match serde_json::from_str(args) {
        Ok(a) => connector::call(tool, a),
        Err(e) => phosphor_share::bus::err(format!("The arguments aren't JSON: {e}")),
    };
    println!("{a}");
    Ok(i32::from(a["ok"] != true))
}
