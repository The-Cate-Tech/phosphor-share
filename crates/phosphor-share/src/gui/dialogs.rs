// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! One device, names, words, settings, and the small print.

use crate::theme::LOOKS;
use crate::window::{button, buttons, roomy, sheet, text, Row, Window};
use crate::{demo, work};
use adw::prelude::*;
use device_trust::{words as words_of, Friend};
use gtk::{gio, glib};
use phosphor_share::settings::{self, Settings};
use phosphor_share::{notices, APP_ID, BYLINE, HOME_PAGE, VERSION};
use serde_json::Value;
use share_engine::text::{now, tame, when};
use share_engine::{firewall, Device, Item};
use std::cell::Cell;
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc;

/// A dialog with a header bar; returns the box to fill.
pub fn sheet_dialog(title: &str, width: i32) -> (adw::Dialog, gtk::Box) {
    let inside = gtk::Box::new(gtk::Orientation::Vertical, 14);
    for f in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_bottom] {
        f(&inside, 20);
    }
    let v = adw::ToolbarView::new();
    v.add_top_bar(&adw::HeaderBar::new());
    v.set_content(Some(
        &gtk::ScrolledWindow::builder().child(&inside).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).build(),
    ));
    (adw::Dialog::builder().title(title).child(&v).content_width(width).build(), inside)
}
fn rows() -> gtk::ListBox {
    let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
    l.add_css_class("boxed-list");
    l
}

fn alert(w: &Window, title: &str, inside: &gtk::Box, no: &str, yes: &str, how: adw::ResponseAppearance) -> adw::AlertDialog {
    roomy(inside, w);
    let d = adw::AlertDialog::builder().heading(title).extra_child(inside).close_response("no").default_response("no").content_width(460).build();
    d.add_responses(&[("no", no), ("yes", yes)]);
    d.set_response_appearance("yes", how);
    d
}
/// A command stays on one line.
pub fn unbroken(t: &str) -> String {
    t.replace("/manual tools", "/\u{2060}manual\u{a0}tools")
}
fn paragraphs(t: &[&str]) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 12);
    t.iter().for_each(|t| b.append(&text(t, "")));
    b
}

// ---------------------------------------------------------------- one device

pub fn device(w: &Rc<Window>, r: &Row) {
    let (d, b) = sheet_dialog(&r.name(), 520);
    let is_share = r.here.as_ref().is_some_and(|d| d.is_share);
    let title = if is_share || r.here.is_none() { "ITS WORDS" } else { "ITS KEY, AS WORDS" };
    match &r.friend {
        Some(f) => {
            b.append(&text(&format!("You trust this device since {}.", when(f.since)), ""));
            if let Some(h) = r.here.as_ref().filter(|h| h.name != f.name) {
                b.append(&text(&format!("It calls itself \u{201c}{}\u{201d} now.", h.name), "dim-label"));
            }
            let l = rows();
            let s = adw::SwitchRow::builder()
                .title("Take its files without asking")
                .subtitle("Only when it proves with its key that it's this device. Files are saved, never opened.")
                .active(f.without_asking)
                .build();
            let (w1, f1) = (w.clone(), f.clone());
            s.connect_active_notify(move |s| {
                w1.trust(Friend { without_asking: s.is_active(), ..f1.clone() });
            });
            l.append(&s);
            b.append(&l);
            b.append(&text(title, "section"));
            b.append(&word_box(&words_of(&r.key)));
        }
        None if is_share => {
            b.append(&text("Compare the words before you trust it", "big"));
            b.append(&text("On the other device, open the menu in Share and choose \u{201c}This PC's words\u{201d}. Both must show the same words here and there. If they differ, another device is in between, so don't trust it.", ""));
            b.append(&text(title, "section"));
            b.append(&word_box(&words_of(&r.key)));
            if let Some(e) = &*w.engine.borrow() {
                b.append(&text("THIS PC'S WORDS", "section"));
                b.append(&word_box(&words_of(&e.key())));
            }
        }
        None => {
            b.append(&text("Is this your device?", "big"));
            b.append(&text("LocalSend can't show words to compare. Look at the other device: is LocalSend open there right now, with exactly this name? If you're not sure, close it and see whether it goes away here.", ""));
            b.append(&text("Once you trust it, Share knows it by its key, and no other device can take its place.", "dim-label"));
        }
    }
    let mut l = vec![];
    if let Some(h) = r.here.clone() {
        let (w1, d1) = (w.clone(), d.clone());
        l.push(button("Write a message", "", move || {
            d1.close();
            message(&w1, Some(h.clone()));
        }));
    }
    let (w1, d1, r1) = (w.clone(), d.clone(), r.clone());
    l.push(match &r.friend {
        Some(f) => {
            let f = f.clone();
            button("Forget this device", "", move || {
                w1.forget(&f);
                d1.close();
            })
        }
        None => button(if is_share { "The words match. Trust it" } else { "Yes, trust it" }, "suggested-action", move || {
            w1.trust(Friend { key: r1.key, name: r1.name(), since: now(), without_asking: true });
            w1.say(&format!("{} is trusted. Its files arrive without asking.", r1.name()));
            d1.close();
        }),
    });
    b.append(&buttons(&l));
    if r.friend.is_none() {
        b.append(&text("Files from a trusted device arrive without asking. You can switch that off here afterwards.", "caption dim-label"));
    }
    d.present(Some(&w.win));
}

fn word_box(t: &str) -> gtk::Label {
    let l = text(&t.replace('-', "  "), "block words");
    l.set_selectable(true);
    l
}

impl Window {
    fn trust(self: &Rc<Self>, f: Friend) {
        if let Some(e) = &*self.engine.borrow() {
            if let Err(e) = e.trust(f) {
                self.say(&e);
            }
        }
        self.fill_list();
    }
    fn forget(self: &Rc<Self>, f: &Friend) {
        let r = match &*self.engine.borrow() {
            Some(e) => e.forget(&f.key),
            None => Ok(()),
        };
        self.say(&r.map_or_else(|e| e, |_| format!("{} isn't trusted any more. It has to ask from now on.", f.name)));
        self.fill_list();
    }
}

pub fn words(w: &Rc<Window>) {
    let (d, b) = sheet_dialog("This PC's words", 460);
    let key = if demo::on() { Some(device_trust::Fp([7; 32])) } else { w.engine.borrow().as_ref().map(|e| e.key()) };
    match key {
        Some(k) => {
            b.append(&word_box(&words_of(&k)));
            b.append(&text("They stand for this PC's key. When another device with Share is about to trust this PC, it shows words too. If they're the same as these, there's nobody in between.", ""));
            b.append(&text("They aren't a secret, and they aren't a password.", "dim-label"));
        }
        None => b.append(&text("Switch Share on first.", "")),
    }
    d.present(Some(&w.win));
}

pub fn address(w: &Rc<Window>) {
    let (d, b) = sheet_dialog("Can't see your device?", 500);
    for t in [
        "Open Share or LocalSend on it, and leave it open.",
        "Both must be on the same network. Guest networks and some routers keep devices apart.",
        "A VPN on either one can hide it.",
    ] {
        b.append(&text(&format!("\u{2022} {t}"), ""));
    }
    let l = rows();
    let e = adw::EntryRow::builder().title("Or type its address, like 192.168.1.20").show_apply_button(true).build();
    l.append(&e);
    b.append(&l);
    b.append(&text("LocalSend shows the address on its Receive page, behind the (i). A Tailscale address works too.", "caption dim-label"));
    let say = text("", "");
    b.append(&say);
    let (w1, d1) = (w.clone(), d.clone());
    e.connect_apply(move |e| {
        let t = e.text().to_string();
        say.set_label("Asking\u{2026}");
        let (say, w2, d2) = (say.clone(), w1.clone(), d1.clone());
        w1.reach(t, move |r| match r {
            Ok(x) => {
                w2.say(&format!("Found {}", x.name));
                w2.fill_list();
                d2.close();
            }
            Err(e) => say.set_label(&tame(&e)),
        });
    });
    d.present(Some(&w.win));
}

impl Window {
    fn reach(self: &Rc<Self>, a: String, done: impl FnOnce(Result<Device, String>) + 'static) {
        // The engine belongs to the window's thread, so it's handed over as a short job.
        let job = self.engine.borrow().as_ref().map(|e| e.reacher());
        match job {
            Some(j) => work(move || j.reach(&a), done),
            None => done(Err("Share is off.".into())),
        }
    }
}

pub fn message(w: &Rc<Window>, to: Option<Device>) {
    let here: Vec<(String, Device)> = w.rows().into_iter().filter_map(|r| Some((r.name(), r.here?))).collect();
    if here.is_empty() {
        return w.say("No device is here to write to.");
    }
    let (d, b) = sheet_dialog("Write a message", 480);
    let l = rows();
    let names: Vec<&str> = here.iter().map(|h| h.0.as_str()).collect();
    let who = adw::ComboRow::builder().title("To").model(&gtk::StringList::new(&names)).build();
    who.set_selected(to.and_then(|t| here.iter().position(|h| h.1.key == t.key)).unwrap_or(0) as u32);
    l.append(&who);
    b.append(&l);
    let t = gtk::TextView::builder()
        .wrap_mode(gtk::WrapMode::WordChar)
        .top_margin(10)
        .bottom_margin(10)
        .left_margin(10)
        .right_margin(10)
        .accepts_tab(false)
        .build();
    t.update_property(&[gtk::accessible::Property::Label("Message")]);
    let s = gtk::ScrolledWindow::builder().child(&t).min_content_height(140).has_frame(true).build();
    b.append(&s);
    let (w1, d1, t1) = (w.clone(), d.clone(), t.clone());
    let go = button("Send", "suggested-action", move || {
        let b = t1.buffer();
        let text = b.text(&b.start_iter(), &b.end_iter(), false).to_string();
        if text.trim().is_empty() {
            return;
        }
        if text.len() > 64 << 10 {
            return w1.say("That's too long for a message. Send it as a file.");
        }
        w1.send(&here[(who.selected() as usize).min(here.len() - 1)].1, Item::Text(text), None, false);
        d1.close();
        w1.stack.set_visible_child_name("transfers");
    });
    go.set_halign(gtk::Align::End);
    b.append(&go);
    d.present(Some(&w.win));
    t.grab_focus();
}

pub fn pin(w: &Rc<Window>, to: Device, what: Item, ai: bool, waiting: Option<mpsc::Sender<Value>>) {
    let b = paragraphs(&["The other device wants a PIN before it takes anything. It was set there, in LocalSend."]);
    let e = gtk::Entry::builder().input_purpose(gtk::InputPurpose::Pin).activates_default(true).placeholder_text("PIN").build();
    b.append(&e);
    let d = alert(w, "PIN needed", &b, "Cancel", "Send", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("yes"));
    let (w1, state) = (w.clone(), Cell::new(Some((to, what, waiting))));
    d.connect_response(None, move |_, r| {
        let Some((to, what, waiting)) = state.take() else { return };
        if r != "yes" {
            if let Some(s) = waiting {
                let _ = s.send(phosphor_share::bus::err("The other device wants a PIN, and the user didn't type one"));
            }
            return;
        }
        if let (Some(id), Some(s)) = (w1.send(&to, what, Some(e.text().trim().to_string()), ai), waiting) {
            w1.model_waits.borrow_mut().insert(id, s);
        }
    });
    d.present(Some(&w.win));
}

pub fn still_running(w: &Rc<Window>) {
    let d = alert(
        w,
        "Stop the transfer?",
        &paragraphs(&["Something is still being sent or received. Closing Share stops it."]),
        "Keep going",
        "Stop and close",
        adw::ResponseAppearance::Destructive,
    );
    let w1 = w.clone();
    d.connect_response(None, move |_, r| {
        if r == "yes" {
            w1.switch_off();
            w1.win.close();
        }
    });
    d.present(Some(&w.win));
}

// ---------------------------------------------------------------- the name others see

pub fn name(w: &Rc<Window>) {
    let (d, b) = sheet_dialog("What other devices see", 500);
    b.append(&text("Everyone on the same network sees this name while Share is on. A nickname says nothing about you or this PC.", ""));
    let l = rows();
    let e = adw::EntryRow::builder().title("Nickname").text(&w.settings.borrow().nickname).show_apply_button(true).build();
    l.append(&e);
    let real =
        adw::SwitchRow::builder().title("Show this PC's real name instead").subtitle("Not recommended").active(w.settings.borrow().real_name).build();
    l.append(&real);
    b.append(&l);
    let warn = text("", "level careful");
    warn.set_visible(false);
    b.append(&warn);

    let (w1, e1) = (w.clone(), e.clone());
    b.append(&button("Make up another one", "", move || {
        let n = settings::new_nickname();
        e1.set_text(&n);
        w1.rename(&n);
    }));
    let warn1 = warn.clone();
    let check = move |t: &str| {
        let g = settings::gives_away(t);
        warn1.set_visible(g.is_some());
        warn1.set_label(&g.map(notices::own_name).unwrap_or_default());
    };
    check(&e.text());
    e.connect_changed(move |e| check(&e.text()));
    let w1 = w.clone();
    e.connect_apply(move |e| {
        if !e.text().trim().is_empty() {
            w1.rename(e.text().trim());
        }
    });
    let (w1, quiet) = (w.clone(), Rc::new(Cell::new(false)));
    real.connect_active_notify(move |s| {
        if quiet.get() {
            return;
        }
        if !s.is_active() {
            return w1.use_real_name(false);
        }
        let Some(h) = settings::host() else { return w1.say("This PC has no name of its own.") };
        let (w2, s, quiet) = (w1.clone(), s.clone(), quiet.clone());
        ask_real_name(&w1, &h, move |yes| {
            if yes {
                w2.use_real_name(true);
            } else {
                quiet.set(true);
                s.set_active(false);
                quiet.set(false);
            }
        });
    });
    d.present(Some(&w.win));
}

fn ask_real_name(w: &Rc<Window>, host: &str, done: impl Fn(bool) + 'static) {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let s = sheet("careful");
    s.append(&text("WHAT THIS GIVES AWAY", "level careful"));
    let t = notices::real_name(host);
    t[..3].iter().for_each(|t| s.append(&text(t, "")));
    b.append(&s);
    b.append(&text(&t[3], ""));
    let d = alert(w, notices::REAL_NAME_TITLE, &b, "Keep the nickname", "Show the real name", adw::ResponseAppearance::Destructive);
    d.connect_response(None, move |_, r| done(r == "yes"));
    d.present(Some(&w.win));
}
pub fn real_name(w: &Rc<Window>, host: &str) {
    ask_real_name(w, host, |_| {})
}

impl Window {
    fn rename(self: &Rc<Self>, n: &str) {
        {
            let mut s = self.settings.borrow_mut();
            s.nickname = share_engine::text::device_name(n);
        }
        self.name_changed();
    }
    fn use_real_name(self: &Rc<Self>, yes: bool) {
        self.settings.borrow_mut().real_name = yes;
        self.name_changed();
    }
    fn name_changed(self: &Rc<Self>) {
        self.save();
        let n = self.settings.borrow().name();
        if let Some(e) = &*self.engine.borrow() {
            e.rename(&n);
        }
        self.say(&format!("Other devices see \u{201c}{n}\u{201d} now"));
        self.refresh();
    }
}

// ---------------------------------------------------------------- the firewall

pub fn wall(w: &Rc<Window>) {
    let zone = if demo::on() { "public".into() } else { firewall::zone().unwrap_or("public".into()) };
    let (d, b) = sheet_dialog("Let other devices reach this PC", 540);
    b.append(&text(&notices::firewall(&zone), ""));
    let lines = |good| {
        if demo::on() {
            "firewall-cmd --zone=public --add-port=53317/tcp --add-port=53317/udp".to_string()
        } else {
            firewall::commands(true, good).iter().map(|c| c.join(" ")).collect::<Vec<_>>().join("\n")
        }
    };
    let l = rows();
    let keep = adw::SwitchRow::builder()
        .title("Keep it open after a restart")
        .subtitle("Off: the firewall forgets it when this PC restarts, and Share asks again.")
        .build();
    l.append(&keep);
    b.append(&l);
    b.append(&text("THIS RUNS", "section"));
    let c = text(&lines(false), "block code");
    c.set_selectable(true);
    b.append(&c);
    keep.connect_active_notify(move |k| c.set_label(&lines(k.is_active())));
    let (w1, d1) = (w.clone(), d.clone());
    let k = keep.clone();
    b.append(&button("Open it", "suggested-action", move || {
        let (w2, d2, good) = (w1.clone(), d1.clone(), k.is_active());
        work(
            move || firewall::change(true, good),
            move |r| {
                match r {
                    Ok(()) => {
                        d2.close();
                        w2.say("Other devices can reach this PC now.");
                        if let Some(e) = &*w2.engine.borrow() {
                            e.look();
                        }
                    }
                    Err(e) => w2.say(&e),
                }
                w2.look_at_wall();
            },
        );
    }));
    b.append(&text("Needs an administrator's password. To close it again: phosphor-share firewall close", "caption dim-label"));
    d.present(Some(&w.win));
}

// ---------------------------------------------------------------- settings

/// The warning before a local AI may ask for anything.
pub fn allow_ai(w: &Rc<Window>, done: impl Fn(bool) + 'static) {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let s = sheet("careful");
    s.append(&text("USE IT WITH CARE", "level careful"));
    s.append(&text(notices::AI_LINK[0], "big"));
    s.append(&text(notices::AI_LINK[1], ""));
    b.append(&s);
    b.append(&text(notices::AI_LINK[2], ""));
    b.append(&text(&unbroken(notices::AI_LINK[3]), ""));
    let d = alert(w, notices::AI_TITLE, &b, "Leave it off", "Allow it", adw::ResponseAppearance::Default);
    d.connect_response(None, move |_, r| done(r == "yes"));
    d.present(Some(&w.win));
}

pub fn settings(w: &Rc<Window>) {
    let (d, b) = sheet_dialog("Settings", 540);
    let l = rows();
    let names: Vec<&str> = LOOKS.iter().map(|l| l.1).collect();
    let look = adw::ComboRow::builder().title("Look").model(&gtk::StringList::new(&names)).build();
    look.set_selected(LOOKS.iter().position(|l| l.0 == w.settings.borrow().look).unwrap_or(0) as u32);
    let w1 = w.clone();
    look.connect_selected_notify(move |r| {
        let id = LOOKS[(r.selected() as usize).min(3)].0;
        w1.settings.borrow_mut().look = id.into();
        w1.save();
        w1.themer.apply(id);
    });
    l.append(&look);

    let show = |s: &Settings| s.receive_folder().display().to_string();
    let folder = adw::ActionRow::builder().title("Received files go to").subtitle(glib::markup_escape_text(&show(&w.settings.borrow()))).build();
    let (w1, f1) = (w.clone(), folder.clone());
    folder.add_suffix(&button("Change", "", move || {
        let (w2, f2) = (w1.clone(), f1.clone());
        gtk::FileDialog::builder().title("Where should received files go?").modal(true).build().select_folder(
            Some(&w1.win),
            gio::Cancellable::NONE,
            move |r| {
                if let Some(p) = r.ok().and_then(|f| f.path()) {
                    w2.settings.borrow_mut().folder = Some(p.clone());
                    w2.save();
                    if let Some(e) = &*w2.engine.borrow() {
                        e.set_folder(p);
                    }
                    f2.set_subtitle(&glib::markup_escape_text(&show(&w2.settings.borrow())));
                    w2.fill_past();
                }
            },
        );
    }));
    l.append(&folder);

    let link = adw::SwitchRow::builder()
        .title("Phosphor Link")
        .subtitle("Lets Phosphor Local AI ask for something to be sent to a device you trust. Nothing goes until you've looked and pressed Send, every time.")
        .active(w.settings.borrow().link)
        .build();
    let (w1, quiet) = (w.clone(), Rc::new(Cell::new(false)));
    link.connect_active_notify(move |r| {
        if quiet.get() {
            return;
        }
        let set = |w: &Rc<Window>, on| {
            w.settings.borrow_mut().link = on;
            w.save();
            w.set_link(on);
        };
        if !r.is_active() {
            return set(&w1, false);
        }
        let (w2, r, quiet) = (w1.clone(), r.clone(), quiet.clone());
        allow_ai(&w1, move |yes| {
            if yes {
                set(&w2, true);
            } else {
                quiet.set(true);
                r.set_active(false);
                quiet.set(false);
            }
        });
    });
    l.append(&link);
    b.append(&l);
    b.append(&text("No telemetry, no account, no crash reports. Share uses the network only while it's on.", "caption dim-label"));
    d.present(Some(&w.win));
}

pub fn keys(w: &Rc<Window>) {
    let (d, b) = sheet_dialog("Keyboard shortcuts", 420);
    let l = rows();
    for (k, t) in [
        ("Ctrl+O", "Add files"),
        ("Ctrl+M", "Write a message"),
        ("Ctrl+R", "Look for devices again"),
        ("Ctrl+L", "Add a device by its address"),
        ("Alt+1, 2", "Devices, Transfers"),
        ("Ctrl+,", "Settings"),
        ("Ctrl+Q", "Close"),
    ] {
        let r = adw::ActionRow::builder().title(t).build();
        r.add_suffix(&text(k, "dim-label code"));
        l.append(&r);
    }
    b.append(&l);
    d.present(Some(&w.win));
}

pub fn about(w: &Rc<Window>) {
    adw::AboutDialog::builder()
        .application_name("Phosphor Share")
        .application_icon(APP_ID)
        .developer_name(BYLINE)
        .version(VERSION)
        .comments("Send files between your own devices, without an account or a cloud. Speaks LocalSend's open protocol; not made by or connected with the LocalSend project. No telemetry.")
        .website(HOME_PAGE)
        .issue_url(format!("{HOME_PAGE}/issues"))
        .copyright("\u{a9} 2026 Dennis Walter Godowsky")
        .license_type(gtk::License::Gpl30)
        .build()
        .present(Some(&w.win));
}

/// The suite's rule: the button agrees with GNOME Software, because both ask the Phosphor
/// repository. It installs nothing and needs no password.
pub fn update_button(b: &gtk::Button) {
    let ready = Rc::new(Cell::new(false));
    b.connect_clicked(move |b| {
        if ready.get() {
            if !open_software() {
                b.set_label("In a terminal: sudo dnf upgrade phosphor-share");
            }
            return;
        }
        b.set_sensitive(false);
        b.set_label("Asking the Phosphor repository\u{2026}");
        let (b, ready) = (b.clone(), ready.clone());
        work(check_updates, move |r| {
            b.set_sensitive(true);
            match r {
                Ok(None) => b.set_label(&format!("Phosphor Share {VERSION}: the newest")),
                Ok(Some(v)) => {
                    b.set_label(&format!("{v} is ready. Open Software"));
                    ready.set(true);
                }
                Err(e) => b.set_label(&format!("Phosphor Share {VERSION}: {e}")),
            }
        });
    });
}

/// The suite's rule for update checks (SOFTWARE-MANAGERS.md in The-Cate-Tech/phosphor-packages).
/// PackageKit is the service behind GNOME Software and KDE Discover: it holds the repository's
/// key, so an ordinary account gets a real answer from it. `pkcon -p get-updates` exits with 5
/// when nothing is waiting and lists "Kind  name-version-release.arch (repository)" otherwise.
/// `None`: it couldn't be asked, so dnf gets the question.
fn read_packagekit(pkg: &str, code: Option<i32>, out: &str) -> Option<Option<String>> {
    match code {
        Some(5) => Some(None),
        Some(0) => Some(out.split_whitespace().find_map(|t| {
            let v = t.strip_prefix(pkg)?.strip_prefix('-')?;
            if !v.starts_with(|c: char| c.is_ascii_digit()) {
                return None;
            }
            let v = v.rsplit(':').next().unwrap_or(v);
            Some(v.split('-').next().unwrap_or(v).to_string())
        })),
        _ => None,
    }
}

fn packagekit_update(pkg: &str) -> Option<Option<String>> {
    let o = std::process::Command::new("pkcon").args(["-p", "get-updates"]).env("LC_ALL", "C").stdin(std::process::Stdio::null()).output().ok()?;
    read_packagekit(pkg, o.status.code(), &String::from_utf8_lossy(&o.stdout))
}

/// dnf run by an ordinary account skips a signed repository whose key isn't in that account's
/// cache, and still exits with 0. That must never read as "the newest".
fn dnf_skipped(err: &str) -> bool {
    err.contains("GPG") || err.contains("Ignoring repositories")
}

/// The software manager's updates page: Discover on KDE, GNOME Software elsewhere, whichever
/// of the two is installed.
fn open_software() -> bool {
    let gnome: (&str, &[&str]) = ("gnome-software", &["--mode=updates"]);
    let kde: (&str, &[&str]) = ("plasma-discover", &["--mode", "update"]);
    let on_kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_uppercase().contains("KDE"));
    let order = if on_kde { [kde, gnome] } else { [gnome, kde] };
    order.iter().any(|(app, args)| std::process::Command::new(app).args(*args).spawn().is_ok())
}

fn check_updates() -> Result<Option<String>, String> {
    if !Command::new("rpm").args(["-q", "phosphor-share"]).output().is_ok_and(|o| o.status.success()) {
        return Err("not installed from the Phosphor repository".into());
    }
    if let Some(answer) = packagekit_update("phosphor-share") {
        return Ok(answer);
    }
    let run = |more: &[&str]| {
        Command::new("dnf").args(["-q", "--assumeno", "check-update", "--refresh"]).env("LC_ALL", "C").args(more).arg("phosphor-share").output()
    };
    let mut o = run(&["--disablerepo=*", "--enablerepo=phosphor"]).map_err(|e| format!("dnf didn't start: {e}"))?;
    if !matches!(o.status.code(), Some(0 | 100)) {
        o = run(&[]).map_err(|e| format!("dnf didn't start: {e}"))?;
    }
    if dnf_skipped(&String::from_utf8_lossy(&o.stderr)) {
        return Err("couldn\u{2019}t check from this account. Your software app shows any update".into());
    }
    match o.status.code() {
        Some(0) => Ok(None),
        Some(100) => {
            let t = String::from_utf8_lossy(&o.stdout);
            let v = t.lines().find(|l| l.starts_with("phosphor-share")).and_then(|l| l.split_whitespace().nth(1)).unwrap_or("A newer version");
            Ok(Some(v.split('-').next().unwrap_or(v).into()))
        }
        _ => Err("dnf couldn't look".into()),
    }
}

#[cfg(test)]
mod update_check_tests {
    use super::{dnf_skipped, read_packagekit};

    #[test]
    fn packagekits_answers_are_understood() {
        let pk = |code, out| read_packagekit("phosphor-share", code, out);
        assert_eq!(pk(Some(5), "There are no updates available at this time.\n"), Some(None));
        assert_eq!(pk(Some(0), "Results:\nAvailable    phosphor-share-0.9.1-1.el10.x86_64 (phosphor)\n"), Some(Some("0.9.1".into())));
        assert_eq!(pk(Some(0), "Available phosphor-share-1:0.9.2-3.el10.x86_64 (phosphor)"), Some(Some("0.9.2".into())));
        // Other packages' updates, and one that only starts with our name, aren't ours.
        assert_eq!(pk(Some(0), "Security bash-5.2-1.el10.x86_64 (baseos)\nAvailable phosphor-share-extras-1.0-1.noarch (x)\n"), Some(None));
        // PackageKit not running: dnf gets the question.
        assert_eq!(pk(Some(7), ""), None);
        assert_eq!(pk(None, ""), None);
    }

    #[test]
    fn a_repository_dnf_skipped_is_never_the_newest() {
        assert!(dnf_skipped("Importing GPG key 0xA53D7305:\n From : /etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor\n"));
        assert!(dnf_skipped("Ignoring repositories: phosphor"));
        assert!(!dnf_skipped(""));
    }
}
