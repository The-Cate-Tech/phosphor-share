// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Questions that wait for a person: another device wants to send something, or a local AI
//! asks for something to be sent. "No" is always what Enter, Escape and closing mean.

use crate::window::{button, roomy, sheet, text, Window};
use crate::{demo, dialogs, work};
use adw::prelude::*;
use gtk::glib;
use phosphor_share::bus::{err, ok, Request};
use phosphor_share::connector::{self, Wish};
use phosphor_share::{notices, settings};
use share_engine::text::{files, size, tame};
use share_engine::{Ask, Item, Known};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

#[derive(Default)]
pub struct Questions {
    open: RefCell<HashMap<u64, adw::AlertDialog>>,
    model: RefCell<Option<adw::AlertDialog>>,
    model_busy: Cell<bool>,
}

impl Questions {
    pub fn gone(&self, w: &Rc<Window>, id: u64) {
        let d = self.open.borrow_mut().remove(&id);
        if let Some(d) = d {
            d.force_close();
            w.say("It isn't being offered any more.");
        }
    }
    pub fn close_all(&self) {
        let all: Vec<_> = self.open.borrow_mut().drain().map(|d| d.1).chain(self.model.borrow_mut().take()).collect();
        all.iter().for_each(|d| {
            d.force_close();
        });
    }
}

/// `yes` can't be pressed at once: a question that pops up under the mouse or while you're
/// typing must not answer itself.
fn question(w: &Window, title: &str, no: &str, yes: &str, how: adw::ResponseAppearance, inside: &gtk::Box) -> adw::AlertDialog {
    roomy(inside, w);
    let scroll = gtk::ScrolledWindow::builder()
        .child(inside)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(560)
        .build();
    let d = adw::AlertDialog::builder().heading(title).extra_child(&scroll).close_response("no").default_response("no").content_width(460).build();
    d.add_responses(&[("no", no), ("yes", yes)]);
    d.set_response_appearance("yes", how);
    d.set_response_enabled("yes", false);
    let d1 = d.clone();
    glib::timeout_add_local_once(Duration::from_millis(900), move || d1.set_response_enabled("yes", true));
    d
}

fn names(list: &[(String, u64)]) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 4);
    b.add_css_class("block");
    for (n, s) in list.iter().take(60) {
        let r = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let l = text(&tame(n), "code");
        l.set_hexpand(true);
        r.append(&l);
        let z = text(&size(*s), "caption dim-label");
        z.set_wrap(false);
        r.append(&z);
        b.append(&r);
    }
    if list.len() > 60 {
        b.append(&text(&format!("and {} more", list.len() - 60), "dim-label"));
    }
    b
}

fn col() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, 12)
}

pub fn from_device(w: &Rc<Window>, q: Ask) {
    let b = col();
    let careful = q.known == Known::Pretender;
    match q.known {
        Known::Trusted => b.append(&text("A device you trust. It proved with its key that it's the one.", "")),
        Known::Stranger => {
            b.append(&text(&format!("You don't know this device (at {}). Take it only if you expect something from it right now.", q.from), ""))
        }
        Known::Pretender => {
            let s = sheet("danger");
            s.append(&text("THIS ISN'T YOUR DEVICE, OR CAN'T PROVE IT", "level danger"));
            s.append(&text(
                &format!(
                    "The device at {} uses the name of one you trust, but not its key. If you put LocalSend on it again, that's why: forget the old one and trust it anew. If not, someone may be passing for it.",
                    q.from
                ),
                "",
            ));
            b.append(&s);
        }
    }
    if !q.files.is_empty() {
        b.append(&text(&format!("{}, {}", files(q.files.len()), size(q.bytes)), "big"));
        b.append(&names(&q.files));
    }
    let title = if q.message { format!("{} wants to send you a message", q.name) } else { format!("{} wants to send you files", q.name) };
    let how = if careful { adw::ResponseAppearance::Destructive } else { adw::ResponseAppearance::Suggested };
    let d = question(w, &title, "Refuse", if careful { "Take it anyway" } else { "Take it" }, how, &b);
    let (w1, id) = (w.clone(), q.id);
    d.connect_response(None, move |_, r| {
        w1.questions.open.borrow_mut().remove(&id);
        if let Some(e) = &*w1.engine.borrow() {
            e.answer(id, r == "yes");
        }
    });
    w.questions.open.borrow_mut().insert(q.id, d.clone());
    d.present(Some(&w.win));
    w.notify(&title, "Open Share to answer.");
}

pub fn message(w: &Rc<Window>, from: &str, trusted: bool, t: &str) {
    let (d, b) = dialogs::sheet_dialog(&format!("Message from {from}"), 480);
    if !trusted {
        b.append(&text("From a device you don't trust. Be careful with links and with anything it asks you to do.", "dim-label"));
    }
    let l = text(t, "block");
    l.set_selectable(true);
    b.append(&l);
    let (w1, t1) = (w.clone(), t.to_string());
    b.append(&button("Copy", "", move || w1.copy(&t1)));
    b.append(&text("Messages aren't kept. Closing this deletes it.", "caption dim-label"));
    d.present(Some(&w.win));
    w.notify(&format!("Message from {from}"), "Open Share to read it.");
}

// ---------------------------------------------------------------- a local AI

pub fn from_model(w: &Rc<Window>, r: Request) {
    let answer = move |v| drop(r.reply.send(v));
    if !w.settings.borrow().link {
        return answer(err(connector::OFF));
    }
    match r.tool.as_str() {
        "devices" => {
            let rows = w.rows();
            let here = |f: &device_trust::Friend| rows.iter().any(|r| r.key == f.key && r.here.is_some());
            answer(ok(connector::devices(&w.trusted(), Some(&here))));
        }
        "transfers" => answer(ok(connector::transfers())),
        "send" => {
            if w.engine.borrow().is_none() {
                return answer(err("Share is switched off. Only the user can switch it on"));
            }
            if w.questions.model_busy.replace(true) {
                return answer(err("The user is still being asked about something else. Don't ask again until that's answered"));
            }
            let (a, trusted, roots) = (r.args.clone(), w.trusted(), connector::roots());
            let w = w.clone();
            work(
                move || connector::wish(&a, &trusted, &roots),
                move |x| match x {
                    Ok(x) => when_here(w, x, 0, Box::new(answer)),
                    Err(e) => {
                        w.questions.model_busy.set(false);
                        answer(err(e))
                    }
                },
            );
        }
        _ => answer(err("Share has three tools: devices, send and transfers")),
    }
}

type Answer = Box<dyn FnOnce(serde_json::Value)>;

/// Share may just have been opened for this, and the other device hasn't answered yet.
fn when_here(w: Rc<Window>, x: Wish, tries: u32, answer: Answer) {
    let there = w.rows().into_iter().find(|r| r.key == x.to.key).and_then(|r| r.here);
    match there {
        Some(d) => ask_for_model(&w, x, d, answer),
        None if tries < 16 => {
            glib::timeout_add_local_once(Duration::from_millis(500), move || when_here(w, x, tries + 1, answer));
        }
        None => {
            w.questions.model_busy.set(false);
            answer(err(format!("{} can't be reached now. Ask the user to open Share or LocalSend on it", x.to.name)))
        }
    }
}

fn model_box(x: &Wish) -> gtk::Box {
    let b = col();
    let s = sheet("careful");
    s.append(&text("A LOCAL AI MODEL ASKED FOR THIS", "level careful"));
    s.append(&text(notices::AI_SHORT, ""));
    s.append(&text("Is this the right device, and are these the right files? What's sent can't be called back.", "big"));
    b.append(&s);
    b.append(&text("TO", "section"));
    b.append(&text(&tame(&x.to.name), "big"));
    match &x.text {
        Some(t) => {
            b.append(&text("THIS MESSAGE", "section"));
            b.append(&text(t, "block"));
        }
        None => {
            let sum = x.files.iter().map(|f| f.size).sum();
            b.append(&text(&format!("{}, {}", files(x.files.len()), size(sum)).to_uppercase(), "section"));
            let l: Vec<(String, u64)> = x.files.iter().map(|f| (f.path.display().to_string(), f.size)).collect();
            b.append(&names(&l));
        }
    }
    b.append(&text(&dialogs::unbroken(notices::AI_HOWTO), "caption dim-label"));
    b
}

fn ask_for_model(w: &Rc<Window>, x: Wish, to: share_engine::Device, answer: Answer) {
    let d = question(w, "Send this?", "Don't send", "Send", adw::ResponseAppearance::Suggested, &model_box(&x));
    let (w1, state) = (w.clone(), Cell::new(Some((x, to, answer))));
    d.connect_response(None, move |_, r| {
        w1.questions.model.borrow_mut().take();
        w1.questions.model_busy.set(false);
        let Some((x, to, answer)) = state.take() else { return };
        if r != "yes" {
            return answer(ok(serde_json::json!({ "agreed": false, "sent": false, "say": "The user said no. Nothing was sent. Don't ask again." })));
        }
        let what = x.text.map_or(Item::Files(x.chosen), Item::Text);
        let (tx, rx) = std::sync::mpsc::channel();
        match w1.send(&to, what, None, true) {
            Some(id) => {
                w1.model_waits.borrow_mut().insert(id, tx);
                work(move || rx.recv().unwrap_or_else(|_| err("Share was switched off before it was done")), answer);
            }
            None => answer(err("Share is switched off")),
        }
    });
    *w.questions.model.borrow_mut() = Some(d.clone());
    d.present(Some(&w.win));
    w.notify("A local AI asks to send something", "Open Share to look at it and decide.");
}

/// For screenshots.
pub fn demo(w: &Rc<Window>) {
    match demo::show().as_str() {
        "ask" => from_device(w, demo::ask(Known::Stranger)),
        "careful" => from_device(w, demo::ask(Known::Pretender)),
        "ai" => {
            let f = |p: &str, size| share_engine::Found { path: p.into(), name: String::new(), size };
            let x = Wish {
                to: demo::trusted()[1].clone(),
                files: vec![f("/home/sam/Documents/Garden/planting plan.pdf", 412_000), f("/home/sam/Pictures/seedlings.jpg", 3_100_000)],
                chosen: vec![],
                text: None,
            };
            ask_for_model(w, x, demo::devices()[1].clone(), Box::new(|_| {}));
        }
        "link" => dialogs::allow_ai(w, |_| {}),
        "name" => dialogs::name(w),
        "real" => dialogs::real_name(w, "bluebird"),
        "device" => dialogs::device(w, &w.rows()[0]),
        "stranger" => dialogs::device(w, &w.rows()[3]),
        "settings" => dialogs::settings(w),
        "words" => dialogs::words(w),
        "address" => dialogs::address(w),
        "wall" => dialogs::wall(w),
        "message" => dialogs::message(w, None),
        "got" => message(w, "Pocket Fold", true, "Pick up eggs and flour on the way home."),
        "transfers" => w.stack.set_visible_child_name("transfers"),
        "ready" => w.add(vec![settings::home(), "/usr/share/dict".into(), "/etc/hosts".into()]),
        _ => {}
    }
}
