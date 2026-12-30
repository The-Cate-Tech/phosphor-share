// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Finds devices on the local network and moves files between them, using LocalSend's
//! published protocol (2.2). Knows nothing about windows: it tells what happened through
//! `Event`, and never accepts anything from a stranger without an answer to `Event::Ask`.

pub mod engine;
pub mod firewall;
pub mod journal;
pub mod names;
mod net;
mod proto;
mod receive;
mod send;
pub mod text;

pub use engine::{Ask, Config, Device, Engine, Event, State, Transfer, What};
pub use send::Item;

/// LocalSend's port, for finding devices (UDP) and for files (TCP).
pub const PORT: u16 = 53317;

pub use engine::{Hear, Known};
pub use send::{collect, Found};
