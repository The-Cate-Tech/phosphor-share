// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use crate::theme::Themer;
use crate::{asks, demo, dialogs, in_window, work};
use adw::prelude::*;
use device_trust::{Fp, Friend};
use gtk::{gdk, gio, glib};
use phosphor_share::bus::{self, Bus};
use phosphor_share::settings::{self, Settings};
use phosphor_share::{notices, BYLINE, VERSION};
use serde_json::Value;
use share_engine::firewall::{self, Wall};
use share_engine::journal::{self, Entry};
use share_engine::text::{size, tame, when};
use share_engine::{Config, Device, Engine, Event, Item, State, Transfer};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{mpsc, Arc};

/// A device you trust, one that's here, or both.
#[derive(Clone)]
pub struct Row {
    pub key: Fp,
    pub friend: Option<Friend>,
    pub here: Option<Device>,
}
impl Row {
    pub fn name(&self) -> String {
        self.friend.as_ref().map(|f| f.name.clone()).or(self.here.as_ref().map(|d| d.name.clone())).unwrap_or_default()
    }
}

struct Live {
    title: gtk::Label,
    bar: gtk::ProgressBar,
    sheet: gtk::Box,
}

pub struct Window {
    pub app: adw::Application,
    pub win: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    pub stack: adw::ViewStack,
    pub settings: RefCell<Settings>,
    pub themer: Themer,
    pub engine: RefCell<Option<Engine>>,
    /// Why Share isn't on, when it should be.
    trouble: RefCell<Option<String>>,
    on: gtk::Switch,
    setting_switch: Cell<bool>,
    basket: RefCell<Vec<PathBuf>>,
    top: gtk::Box,
    basket_box: gtk::Box,
    list: gtk::Box,
    pub transfers: gtk::Box,
    live_box: gtk::Box,
    past_box: gtk::Box,
    live: RefCell<BTreeMap<u64, Live>>,
    /// What was sent, to try again with a PIN.
    sent: RefCell<HashMap<u64, (Device, Item)>>,
    pub wall: Cell<Wall>,
    bus: RefCell<Option<Bus>>,
    /// A model waits for how these end.
    pub model_waits: RefCell<HashMap<u64, mpsc::Sender<Value>>>,
    pub questions: asks::Questions,
}

pub fn text(s: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(s).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).build();
    class.split(' ').filter(|c| !c.is_empty()).for_each(|c| l.add_css_class(c));
    l
}
pub fn button(label: &str, class: &str, f: impl Fn() + 'static) -> gtk::Button {
    let b = gtk::Button::builder().label(label).valign(gtk::Align::Center).build();
    if !class.is_empty() {
        b.add_css_class(class);
    }
    b.connect_clicked(move |_| f());
    b
}
pub fn sheet(class: &str) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 10);
    b.add_css_class("sheet");
    if !class.is_empty() {
        b.add_css_class(class);
    }
    b
}
/// Side by side. In a narrow window their labels give way.
pub fn buttons(l: &[gtk::Button]) -> gtk::Box {
    let r = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    for b in l {
        b.set_can_shrink(true);
        r.append(b);
    }
    r
}
/// An alert is only as wide as its text wants to be, and long warnings want more room.
pub fn roomy(b: &gtk::Box, w: &Window) {
    if w.win.width() > 540 {
        b.set_width_request(430);
    }
}
pub fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}
fn page(inside: &gtk::Box) -> gtk::ScrolledWindow {
    for f in [gtk::Box::set_margin_top, gtk::Box::set_margin_bottom, gtk::Box::set_margin_start, gtk::Box::set_margin_end] {
        f(inside, 18);
    }
    let c = adw::Clamp::builder().maximum_size(860).tightening_threshold(760).child(inside).build();
    gtk::ScrolledWindow::builder().child(&c).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build()
}

impl Window {
    pub fn new(app: &adw::Application) -> Rc<Window> {
        let settings = if demo::on() {
            Settings { agreed: demo::show() != "first", nickname: "Quiet Lantern".into(), ..Settings::default() }
        } else {
            Settings::load()
        };
        let themer = Themer::install();
        themer.apply(&settings.look);
        let win = adw::ApplicationWindow::builder()
            .application(app)
            .title("Phosphor Share")
            .default_width(900)
            .default_height(740)
            .width_request(360)
            .height_request(420)
            .build();

        let stack = adw::ViewStack::builder().vexpand(true).build();
        let col = |n| gtk::Box::new(gtk::Orientation::Vertical, n);
        let (main, top, basket_box, list) = (col(14), col(14), col(0), col(10));
        [&top, &basket_box, &list].iter().for_each(|b| main.append(*b));
        let (transfers, live_box, past_box) = (col(16), col(12), col(10));
        transfers.append(&live_box);
        transfers.append(&past_box);
        stack.add_titled_with_icon(&page(&main), Some("devices"), "Devices", "network-wireless-symbolic");
        stack.add_titled_with_icon(&page(&transfers), Some("transfers"), "Transfers", "document-send-symbolic");

        let menu = gio::Menu::new();
        for rows in [
            &[("Look for devices again", "win.again"), ("Add a device by its address", "win.address"), ("This PC's words", "win.words")][..],
            &[("Settings", "win.settings"), ("Keyboard shortcuts", "win.keys"), ("About Phosphor Share", "win.about")],
        ] {
            let m = gio::Menu::new();
            rows.iter().for_each(|(l, a)| m.append(Some(l), Some(a)));
            menu.append_section(None, &m);
        }
        let header = adw::HeaderBar::new();
        let on = gtk::Switch::builder()
            .valign(gtk::Align::Center)
            .tooltip_text("On: other devices can see this PC. Off: nobody can, and Share uses no network.")
            .build();
        on.update_property(&[gtk::accessible::Property::Label("Share is on")]);
        header.pack_start(&on);
        let on_label = text("", "dim-label");
        on_label.set_wrap(false);
        on.bind_property("active", &on_label, "label").transform_to(|_, on: bool| Some(if on { "On" } else { "Off" })).sync_create().build();
        header.pack_start(&on_label);
        let switch = adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build();
        header.set_title_widget(Some(&switch));
        header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).primary(true).tooltip_text("Menu").build());
        let low = adw::ViewSwitcherBar::builder().stack(&stack).build();

        let foot = gtk::Box::builder().spacing(8).margin_start(8).margin_end(12).margin_top(2).margin_bottom(3).build();
        let version = gtk::Button::builder().label(format!("Phosphor Share {VERSION}")).tooltip_text("Check for updates").build();
        version.add_css_class("flat");
        version.add_css_class("by-line");
        dialogs::update_button(&version);
        foot.append(&version);
        let by = text(BYLINE, "by-line");
        by.set_hexpand(true);
        by.set_halign(gtk::Align::End);
        by.set_wrap(false);
        by.set_ellipsize(gtk::pango::EllipsizeMode::End);
        foot.append(&by);

        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&stack));
        view.add_bottom_bar(&low);
        view.add_bottom_bar(&foot);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&view));
        win.set_content(Some(&toasts));

        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 560sp").unwrap());
        narrow.add_setter(&low, "reveal", Some(&true.to_value()));
        narrow.add_setter(&header, "title-widget", Some(&adw::WindowTitle::new("Phosphor Share", "").to_value()));
        win.add_breakpoint(narrow);

        let w = Rc::new(Window {
            app: app.clone(),
            win,
            toasts,
            stack,
            settings: RefCell::new(settings),
            themer,
            engine: RefCell::default(),
            trouble: RefCell::default(),
            on,
            setting_switch: Cell::new(false),
            basket: RefCell::default(),
            top,
            basket_box,
            list,
            transfers,
            live_box,
            past_box,
            live: RefCell::default(),
            sent: RefCell::default(),
            wall: Cell::new(Wall::Open),
            bus: RefCell::default(),
            model_waits: RefCell::default(),
            questions: Default::default(),
        });
        w.wire();
        w
    }

    fn wire(self: &Rc<Self>) {
        let act = |name: &str, keys: &[&str], f: fn(&Rc<Window>)| {
            let a = gio::SimpleAction::new(name, None);
            let w = Rc::downgrade(self);
            a.connect_activate(move |_, _| {
                // Shortcuts also fire behind an open dialog; there they'd do things nobody sees.
                if let Some(w) = w.upgrade().filter(|w| w.win.visible_dialog().is_none()) {
                    f(&w);
                }
            });
            self.win.add_action(&a);
            self.app.set_accels_for_action(&format!("win.{name}"), keys);
        };
        act("devices", &["<Alt>1"], |w| w.stack.set_visible_child_name("devices"));
        act("transfers", &["<Alt>2"], |w| w.stack.set_visible_child_name("transfers"));
        act("again", &["<Ctrl>r", "F5"], |w| {
            if let Some(e) = &*w.engine.borrow() {
                e.look();
                w.say("Looking for devices");
            }
            w.look_at_wall();
        });
        act("files", &["<Ctrl>o"], |w| w.choose(false));
        act("message", &["<Ctrl>m"], |w| dialogs::message(w, None));
        act("address", &["<Ctrl>l"], dialogs::address);
        act("words", &[], dialogs::words);
        act("settings", &["<Ctrl>comma"], dialogs::settings);
        act("keys", &["<Ctrl>question"], dialogs::keys);
        act("about", &["F1"], dialogs::about);
        act("close", &["<Ctrl>w", "<Ctrl>q"], |w| w.win.close());

        let w = Rc::downgrade(self);
        self.on.connect_active_notify(move |s| {
            let Some(w) = w.upgrade().filter(|w| !w.setting_switch.get()) else { return };
            if s.is_active() {
                if w.settings.borrow().agreed {
                    w.switch_on();
                } else {
                    w.show_switch(false);
                    w.stack.set_visible_child_name("devices");
                    w.say("Read the notice first, then press Turn on.");
                }
            } else {
                w.switch_off();
            }
        });

        let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let w = Rc::downgrade(self);
        drop.connect_drop(move |_, v, _, _| {
            let (Some(w), Ok(l)) = (w.upgrade(), v.get::<gdk::FileList>()) else { return false };
            w.add(l.files().iter().filter_map(|f| f.path()).collect());
            w.basket_box.remove_css_class("drop");
            true
        });
        self.win.add_controller(drop);

        let w = Rc::downgrade(self);
        self.win.connect_close_request(move |_| {
            let Some(w) = w.upgrade() else { return glib::Propagation::Proceed };
            if w.live.borrow().is_empty() || demo::on() {
                w.switch_off();
                *w.bus.borrow_mut() = None; // takes its socket away
                return glib::Propagation::Proceed;
            }
            dialogs::still_running(&w);
            glib::Propagation::Stop
        });
    }

    pub fn begin(self: &Rc<Self>) {
        if demo::on() {
            self.show_switch(self.settings.borrow().agreed);
            self.transfer(demo::running());
            self.refresh();
            asks::demo(self);
            return;
        }
        if self.settings.borrow().agreed {
            self.switch_on();
        } else {
            self.refresh();
        }
        self.set_link(self.settings.borrow().link);
    }

    pub fn say(&self, t: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(t)).timeout(6).build());
    }
    pub fn copy(&self, t: &str) {
        self.win.clipboard().set_text(t);
        self.say("Copied");
    }
    pub fn save(&self) {
        if demo::on() {
            return;
        }
        if let Err(e) = self.settings.borrow().save() {
            self.say(&e);
        }
    }

    // ------------------------------------------------------------ on and off

    fn show_switch(&self, on: bool) {
        self.setting_switch.set(true);
        self.on.set_active(on);
        self.setting_switch.set(false);
    }

    pub fn switch_on(self: &Rc<Self>) {
        if self.engine.borrow().is_some() || demo::on() {
            return;
        }
        let s = self.settings.borrow().clone();
        let c = Config {
            alias: s.name(),
            kind: "desktop",
            folder: s.receive_folder(),
            data: settings::data_dir(),
            port: share_engine::PORT,
            any_port: false,
            announce: true,
            only_this_pc: false,
        };
        match Engine::start(c, Arc::new(|e| in_window(move |w| w.heard(e)))) {
            Ok(e) => {
                *self.engine.borrow_mut() = Some(e);
                *self.trouble.borrow_mut() = None;
                self.show_switch(true);
            }
            Err(e) => {
                *self.trouble.borrow_mut() = Some(e);
                self.show_switch(false);
            }
        }
        self.refresh();
        self.look_at_wall();
    }

    pub fn switch_off(self: &Rc<Self>) {
        self.questions.close_all();
        let e = self.engine.borrow_mut().take();
        drop(e);
        for (_, l) in std::mem::take(&mut *self.live.borrow_mut()) {
            self.live_box.remove(&l.sheet);
        }
        self.model_waits.borrow_mut().clear();
        *self.trouble.borrow_mut() = None;
        self.show_switch(false);
        self.refresh();
    }

    pub fn restart(self: &Rc<Self>) {
        if self.engine.borrow().is_some() {
            self.switch_off();
            self.switch_on();
        }
    }

    pub fn look_at_wall(self: &Rc<Self>) {
        if demo::on() {
            return;
        }
        let w = self.clone();
        work(firewall::look, move |x| {
            if w.wall.replace(x) != x {
                w.refresh();
            }
        });
    }

    pub fn set_link(self: &Rc<Self>, on: bool) {
        *self.bus.borrow_mut() = None;
        if !on || demo::on() {
            return;
        }
        match Bus::start(|r| in_window(move |w| asks::from_model(w, r))) {
            Ok(b) => *self.bus.borrow_mut() = Some(b),
            Err(e) => self.say(&format!("Phosphor Link doesn't work now: {e}")),
        }
    }

    // ------------------------------------------------------------ what happened

    fn heard(self: &Rc<Self>, e: Event) {
        if self.engine.borrow().is_none() {
            return; // from before it was switched off
        }
        match e {
            Event::Devices => self.fill_list(),
            Event::Ask(q) => asks::from_device(self, q),
            Event::Gone(id) => self.questions.gone(self, id),
            Event::Transfer(t) => self.transfer(t),
            Event::Message { from, trusted, text } => asks::message(self, &from, trusted, &text),
            Event::Trouble(t) => self.say(&t),
        }
    }

    pub fn notify(&self, title: &str, body: &str) {
        if !self.win.is_active() {
            let n = gio::Notification::new(title);
            n.set_body(Some(body));
            self.app.send_notification(Some("share"), &n);
        }
    }

    fn transfer(self: &Rc<Self>, t: Transfer) {
        let over = matches!(t.state, State::Done | State::Failed(_));
        if !over {
            self.show_live(&t);
            return;
        }
        if let Some(l) = self.live.borrow_mut().remove(&t.id) {
            self.live_box.remove(&l.sheet);
        }
        let had = self.sent.borrow_mut().remove(&t.id);
        let waiting = self.model_waits.borrow_mut().remove(&t.id);
        if let (State::Failed(w), Some((d, i))) = (&t.state, had) {
            if w == "PIN" {
                dialogs::pin(self, d, i, t.ai, waiting);
                self.fill_past();
                return;
            }
        }
        if let Some(r) = waiting {
            let _ = r.send(bus::ok(match &t.state {
                State::Done => serde_json::json!({ "agreed": true, "sent": true }),
                State::Failed(w) => serde_json::json!({ "agreed": true, "sent": false, "say": w }),
                _ => Value::Null,
            }));
        }
        let what = t.what.title();
        let line = match (&t.state, t.sent) {
            (State::Done, true) => format!("{what} was sent to {}", t.device),
            (State::Done, false) => format!("{what} arrived from {}", t.device),
            (State::Failed(w), true) => format!("{what} wasn't sent to {}. {w}", t.device),
            (State::Failed(w), false) => format!("{what} didn't arrive from {}. {w}", t.device),
            _ => String::new(),
        };
        if !(t.what.message && !t.sent) {
            self.say(&tame(&line));
            self.notify("Phosphor Share", &tame(&line));
        }
        self.fill_past();
    }

    fn show_live(self: &Rc<Self>, t: &Transfer) {
        let say = match (&t.state, t.sent) {
            (State::Waiting, _) => format!("{}. Waiting for a yes on {}", t.what.title(), t.device),
            (_, true) => format!("Sending {} to {}. {} of {}", t.what.title(), t.device, size(t.done), size(t.what.bytes)),
            (_, false) => format!("Receiving {} from {}. {} of {}", t.what.title(), t.device, size(t.done), size(t.what.bytes)),
        };
        let part = t.done as f64 / t.what.bytes.max(1) as f64;
        let mut live = self.live.borrow_mut();
        let l = live.entry(t.id).or_insert_with(|| {
            let (title, bar, s) = (text("", ""), gtk::ProgressBar::builder().valign(gtk::Align::Center).hexpand(true).build(), sheet(""));
            bar.add_css_class("bar");
            s.append(&title);
            let r = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            r.append(&bar);
            let (w, id) = (Rc::downgrade(self), t.id);
            r.append(&button("Stop", "", move || {
                if let Some(w) = w.upgrade() {
                    if let Some(e) = &*w.engine.borrow() {
                        e.stop(id)
                    }
                }
            }));
            s.append(&r);
            self.live_box.append(&s);
            Live { title, bar, sheet: s }
        });
        l.title.set_label(&tame(&say));
        l.bar.set_fraction(part.clamp(0.0, 1.0));
    }

    // ------------------------------------------------------------ sending

    pub fn add(self: &Rc<Self>, p: Vec<PathBuf>) {
        let mut b = self.basket.borrow_mut();
        for p in p {
            if !b.contains(&p) {
                b.push(p);
            }
        }
        drop(b);
        self.stack.set_visible_child_name("devices");
        self.fill_basket();
        self.fill_list();
    }

    pub fn choose(self: &Rc<Self>, folder: bool) {
        let d = gtk::FileDialog::builder().title(if folder { "Folders to send" } else { "Files to send" }).modal(true).build();
        let w = self.clone();
        let done = move |r: Result<gio::ListModel, glib::Error>| {
            if let Ok(l) = r {
                w.add((0..l.n_items()).filter_map(|i| l.item(i).and_downcast::<gio::File>()?.path()).collect());
            }
        };
        if folder {
            d.select_multiple_folders(Some(&self.win), gio::Cancellable::NONE, done);
        } else {
            d.open_multiple(Some(&self.win), gio::Cancellable::NONE, done);
        }
    }

    pub fn send_basket(self: &Rc<Self>, to: &Device) {
        let p = std::mem::take(&mut *self.basket.borrow_mut());
        if p.is_empty() {
            return self.say("Choose files first.");
        }
        self.send(to, Item::Files(p), None, false);
        self.fill_basket();
        self.fill_list();
        self.stack.set_visible_child_name("transfers");
    }

    /// The transfer's number; `None` when Share is off.
    pub fn send(self: &Rc<Self>, to: &Device, what: Item, pin: Option<String>, ai: bool) -> Option<u64> {
        let e = self.engine.borrow();
        let Some(e) = &*e else {
            self.say("Share is off.");
            return None;
        };
        let id = e.send(to, what.clone(), pin, ai);
        self.sent.borrow_mut().insert(id, (to.clone(), what));
        Some(id)
    }

    pub fn trusted(&self) -> Vec<Friend> {
        if demo::on() {
            return demo::trusted();
        }
        match &*self.engine.borrow() {
            Some(e) => e.trusted(),
            None => device_trust::Book::open(&settings::data_dir().join("trusted.json")).map(|b| b.friends).unwrap_or_default(),
        }
    }

    pub fn rows(&self) -> Vec<Row> {
        let here = if demo::on() { demo::devices() } else { self.engine.borrow().as_ref().map(|e| e.devices()).unwrap_or_default() };
        let mut v: Vec<Row> =
            self.trusted().into_iter().map(|f| Row { key: f.key, here: here.iter().find(|d| d.key == f.key).cloned(), friend: Some(f) }).collect();
        v.sort_by_key(|r| r.here.is_none());
        let mut others: Vec<Row> =
            here.into_iter().filter(|d| !v.iter().any(|r| r.key == d.key)).map(|d| Row { key: d.key, friend: None, here: Some(d) }).collect();
        others.sort_by_key(|r| r.name().to_lowercase());
        v.extend(others);
        v
    }

    // ------------------------------------------------------------ what's shown

    pub fn refresh(self: &Rc<Self>) {
        self.fill_top();
        self.fill_basket();
        self.fill_list();
        self.fill_past();
    }

    fn running(&self) -> bool {
        self.engine.borrow().is_some() || (demo::on() && self.settings.borrow().agreed)
    }

    fn fill_top(self: &Rc<Self>) {
        clear(&self.top);
        let s = self.settings.borrow().clone();
        if !s.agreed {
            self.top.append(&text("Before you start", "title-2"));
            let b = sheet("");
            for (t, more) in notices::first_run(&s.name()) {
                b.append(&text(t, "big"));
                b.append(&text(&more, "dim-label"));
            }
            self.top.append(&b);
            let w = self.clone();
            let go = button("Turn on", "suggested-action", move || {
                w.settings.borrow_mut().agreed = true;
                w.save();
                w.switch_on();
            });
            go.add_css_class("pill");
            go.set_halign(gtk::Align::Center);
            self.top.append(&go);
            return;
        }
        if let Some(t) = &*self.trouble.borrow() {
            let b = sheet("careful");
            b.append(&text("Share couldn't be switched on", "big"));
            b.append(&text(t, ""));
            let w = self.clone();
            b.append(&buttons(&[button("Try again", "", move || w.switch_on())]));
            self.top.append(&b);
        }
        if self.running() && self.wall.get() == Wall::Closed {
            let b = sheet("careful");
            b.append(&text("Other devices can't reach this PC yet", "big"));
            b.append(&text("The firewall is in the way. You can still send to a device by its address.", ""));
            let w = self.clone();
            b.append(&buttons(&[button("Open it\u{2026}", "suggested-action", move || dialogs::wall(&w))]));
            self.top.append(&b);
        }
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        b.add_css_class("sheet");
        let d = gtk::Box::builder().valign(gtk::Align::Center).build();
        d.add_css_class("dot");
        d.add_css_class(if self.running() { "fine" } else { "absent" });
        b.append(&d);
        let v = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).hexpand(true).build();
        let say = if !self.running() {
            "Share is off. Nobody can see this PC."
        } else if s.real_name {
            "This PC's real name. Everyone on this network can see it."
        } else {
            "That's the nickname other devices see"
        };
        v.append(&text(&s.name(), "big"));
        v.append(&text(say, "dim-label"));
        b.append(&v);
        let w = self.clone();
        b.append(&button("Change", "", move || dialogs::name(&w)));
        self.top.append(&b);
    }

    fn fill_basket(self: &Rc<Self>) {
        clear(&self.basket_box);
        if !self.running() {
            return;
        }
        let b = sheet("");
        let p = self.basket.borrow().clone();
        let w = |f: fn(&Rc<Window>)| {
            let w = self.clone();
            move || f(&w)
        };
        if p.is_empty() {
            b.append(&text("What do you want to send?", "big"));
            b.append(&text("Drop files here, or choose them. Then pick a device below.", "dim-label"));
        } else {
            b.append(&text(&if p.len() == 1 { "Ready to send".into() } else { format!("{} things ready to send", p.len()) }, "big"));
            for x in p.iter().take(6) {
                let name = x.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let l = text(&tame(&if x.is_dir() { format!("{name} (folder)") } else { name }), "dim-label");
                l.set_tooltip_text(Some(&tame(&x.display().to_string())));
                b.append(&l);
            }
            if p.len() > 6 {
                b.append(&text(&format!("and {} more", p.len() - 6), "dim-label"));
            }
        }
        let mut l = vec![button("Files", "", w(|w| w.choose(false))), button("Folder", "", w(|w| w.choose(true)))];
        if p.is_empty() {
            l.push(button("Message", "", w(|w| dialogs::message(w, None))));
        } else {
            l.push(button(
                "Clear",
                "",
                w(|w| {
                    w.basket.borrow_mut().clear();
                    w.fill_basket();
                    w.fill_list();
                }),
            ));
        }
        b.append(&buttons(&l));
        self.basket_box.append(&b);
    }

    pub fn fill_list(self: &Rc<Self>) {
        clear(&self.list);
        if !self.running() {
            return;
        }
        let rows = self.rows();
        let t = text("DEVICES", "section");
        t.set_margin_top(6);
        self.list.append(&t);
        let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
        l.add_css_class("boxed-list");
        let ready = !self.basket.borrow().is_empty();
        for r in &rows {
            let from = r.here.as_ref().map(|d| if d.is_share { "Phosphor Share" } else { "LocalSend" });
            let about = match (&r.friend, &r.here) {
                (Some(_), Some(d)) => format!("Trusted. {}, {}", from.unwrap_or_default(), d.addr.ip()),
                (Some(_), None) => "Trusted. Not here right now".into(),
                (None, Some(d)) => format!("{}, {}", from.unwrap_or_default(), d.addr.ip()),
                _ => String::new(),
            };
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&r.name()))
                .subtitle(glib::markup_escape_text(&about))
                .activatable(true)
                .build();
            let icon = match r.here.as_ref().map(|d| d.kind.as_str()) {
                Some("mobile") => "phone-symbolic",
                Some("headless" | "server") => "network-server-symbolic",
                _ => "computer-symbolic",
            };
            row.add_prefix(&gtk::Image::from_icon_name(icon));
            if let Some(d) = r.here.clone() {
                let w = self.clone();
                let b = button("Send", if ready { "suggested-action" } else { "" }, move || w.send_basket(&d));
                b.set_sensitive(ready);
                if !ready {
                    b.set_tooltip_text(Some("Choose files first"));
                }
                row.add_suffix(&b);
            } else {
                row.add_css_class("dim-label");
            }
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let (w, r) = (self.clone(), r.clone());
            row.connect_activated(move |_| dialogs::device(&w, &r));
            l.append(&row);
        }
        if rows.is_empty() {
            let r = adw::ActionRow::builder()
                .title("Looking for devices\u{2026}")
                .subtitle("Open Share or LocalSend on the other device, on the same network.")
                .build();
            r.add_prefix(&gtk::Spinner::builder().spinning(true).build());
            l.append(&r);
        }
        self.list.append(&l);
        let w = self.clone();
        let b = button("Can't see your device?", "flat", move || dialogs::address(&w));
        b.set_halign(gtk::Align::Start);
        self.list.append(&b);
    }

    pub fn fill_past(self: &Rc<Self>) {
        clear(&self.past_box);
        let v: Vec<Entry> = if demo::on() { demo::history() } else { journal::read(&settings::history()) };
        if v.is_empty() {
            if self.live.borrow().is_empty() {
                self.past_box.append(
                    &adw::StatusPage::builder()
                        .title("Nothing yet")
                        .description("What you send and receive is listed here, only on this PC.")
                        .vexpand(true)
                        .build(),
                );
            }
            return;
        }
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let t = text("BEFORE", "section");
        t.set_hexpand(true);
        head.append(&t);
        let w = self.clone();
        head.append(&button("Clear the list", "flat", move || {
            if !demo::on() {
                if let Err(e) = journal::clear(&settings::history()) {
                    w.say(&e);
                }
            }
            w.fill_past();
        }));
        self.past_box.append(&head);
        let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
        l.add_css_class("boxed-list");
        for e in v.iter().take(100) {
            let what = match (&e.names[..], e.count) {
                ([], _) => "A message".into(),
                ([n, ..], 1) => n.clone(),
                ([n, ..], c) => format!("{n} and {} more", c - 1),
            };
            let mut sub = format!("{} {}, {}", if e.sent { "To" } else { "From" }, e.device, when(e.time));
            if !e.names.is_empty() {
                sub.push_str(&format!(", {}", size(e.bytes)));
            }
            if e.ai {
                sub.push_str(". Asked for by a local AI");
            }
            if !e.trouble.is_empty() {
                sub.push_str(&format!(". {}", e.trouble));
            }
            let r = adw::ActionRow::builder().title(glib::markup_escape_text(&tame(&what))).subtitle(glib::markup_escape_text(&tame(&sub))).build();
            let icon = if !e.trouble.is_empty() {
                "dialog-warning-symbolic"
            } else if e.sent {
                "go-up-symbolic"
            } else {
                "go-down-symbolic"
            };
            r.add_prefix(&gtk::Image::from_icon_name(icon));
            if let Some(p) = e.place.clone().filter(|p| !e.sent && p.exists()) {
                let w = self.clone();
                r.add_suffix(&button("Show in Files", "", move || {
                    let w1 = w.clone();
                    // Shows it. Nothing that was received is ever opened by Share (D15).
                    gtk::FileLauncher::new(Some(&gio::File::for_path(&p))).open_containing_folder(Some(&w.win), gio::Cancellable::NONE, move |r| {
                        if r.is_err() {
                            w1.say("The file manager didn't open.");
                        }
                    });
                }));
            }
            l.append(&r);
        }
        self.past_box.append(&l);
        self.past_box.append(&text(&format!("Received files are in {}", self.settings.borrow().receive_folder().display()), "caption dim-label"));
    }
}
