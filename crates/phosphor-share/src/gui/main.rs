// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The window. Everything it does goes through the same engine as the terminal.

mod asks;
mod demo;
mod dialogs;
mod theme;
mod update_check;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};
use phosphor_share::APP_ID;
use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    static WINDOW: RefCell<Option<Rc<window::Window>>> = const { RefCell::new(None) };
}

pub fn the_window() -> Option<Rc<window::Window>> {
    WINDOW.with(|w| w.borrow().clone())
}

/// From any thread: do this in the window, if it's still there.
pub fn in_window(f: impl FnOnce(&Rc<window::Window>) + Send + 'static) {
    glib::MainContext::default().invoke(move || {
        if let Some(w) = the_window() {
            f(&w)
        }
    });
}

/// Slow work off the window's thread, the result back on it.
pub fn work<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    glib::spawn_future_local(async move {
        match gio::spawn_blocking(job).await {
            Ok(v) => done(v),
            Err(_) => {
                if let Some(w) = the_window() {
                    w.say("Something went wrong inside Share. Please report it, and try again.");
                }
            }
        }
    });
}

fn main() -> glib::ExitCode {
    if unsafe { libc::geteuid() } == 0 && !demo::on() {
        eprintln!("Share's window doesn't run as root, and doesn't need to. Start it as yourself.");
        return glib::ExitCode::from(2);
    }
    // Window class = app ID, so the window, launcher and icon match.
    glib::set_prgname(Some(APP_ID));
    glib::set_application_name("Phosphor Share");
    let app = adw::Application::builder().application_id(APP_ID).flags(gio::ApplicationFlags::HANDLES_OPEN).build();
    app.connect_startup(|_| gtk::Window::set_default_icon_name(APP_ID));
    app.connect_activate(show);
    // `phosphor-share open FILE...`, and any other app over D-Bus (docs/INTEGRATION.md).
    app.connect_open(|a, files, _| {
        show(a);
        if let Some(w) = the_window() {
            w.add(files.iter().filter_map(|f| f.path()).collect());
        }
    });
    app.connect_shutdown(|_| drop(WINDOW.with(|w| w.borrow_mut().take())));
    app.run()
}

fn show(a: &adw::Application) {
    let w = the_window().unwrap_or_else(|| {
        let w = window::Window::new(a);
        WINDOW.with(|x| *x.borrow_mut() = Some(w.clone()));
        w.begin();
        w
    });
    w.win.present();
}
