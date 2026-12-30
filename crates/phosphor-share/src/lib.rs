// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What the window and the terminal share.

pub mod bus;
pub mod connector;
pub mod notices;
pub mod selftest;
pub mod settings;

/// The window's program, when there is a desktop to show it on.
pub fn window() -> Option<std::path::PathBuf> {
    ["WAYLAND_DISPLAY", "DISPLAY"].iter().find(|v| std::env::var_os(v).is_some_and(|v| !v.is_empty()))?;
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("phosphor-share-window")));
    [Some("/usr/libexec/phosphor-share-window".into()), beside].into_iter().flatten().find(|p: &std::path::PathBuf| p.exists())
}

pub const APP_ID: &str = "io.github.the_cate_tech.PhosphorShare";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BYLINE: &str = "By Dennis Godowsky, a.k.a. Cate-Tech";
pub const HOME_PAGE: &str = "https://github.com/The-Cate-Tech/phosphor-share";
