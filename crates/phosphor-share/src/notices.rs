// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The warnings. One text for the window and the terminal, so neither says less.

/// Before Share touches the network for the first time (D12).
pub fn first_run(name: &str) -> [(&'static str, String); 4] {
    [
        (
            "Everyone on the same network can see this PC in their list",
            format!("Only while Share is on. They see the nickname \u{201c}{name}\u{201d}, that it runs Phosphor Share, and a number that stays the same for this PC. Not your computer's real name."),
        ),
        ("Nothing arrives without your yes", "Except from devices you choose to trust. You can take that back at any time.".into()),
        ("Your files go straight to the other device, encrypted", "No account, no cloud, and nobody's server in between.".into()),
        ("LocalSend works too", "Phones and PCs with the LocalSend app show up here, and this PC shows up there.".into()),
    ]
}

pub const REAL_NAME_TITLE: &str = "Show this PC's real name?";
/// Before the hostname is used instead of the nickname (D13).
pub fn real_name(host: &str) -> [String; 4] {
    [
        format!("Everyone on the same network will see \u{201c}{host}\u{201d} while Share is on: at home, but also at a caf\u{e9}, a hotel, a school or work."),
        "Computer names often hold a person's name, a family's, a company's, or the model of the PC. A stranger can use that to guess whose it is, or what to try against it.".into(),
        "The same name in two places also shows that it's the same PC.".into(),
        "It's easier to recognise in a list, and that's the only thing you gain. A nickname of your own does that too.".into(),
    ]
}

pub fn own_name(what: &str) -> String {
    format!("That contains {what}. Everyone on the same network will see it while Share is on, also away from home.")
}

pub const AI_TITLE: &str = "Let Phosphor Local AI ask Share to send things?";
pub const AI_SHORT: &str =
    "Local AI models make mistakes. They can misread you, pick the wrong file or the wrong device, or be led on by something they read.";
/// Before Phosphor Link is switched on (D16).
pub const AI_LINK: [&str; 4] = [
    AI_SHORT,
    "So a model can only ask. Share shows you the device and every file, and nothing goes until you press Send. Look at both each time: what's sent can't be called back.",
    "It can only ask for files in your Documents, Downloads, Pictures, Music, Videos, Desktop, Public and Templates folders, never hidden ones, and only for devices you trust. It never sees what you receive.",
    AI_HOWTO,
];
pub const AI_HOWTO: &str = "New to this? Read the how-to page in Phosphor Local AI first: channel CH7, MANUAL. Typing /manual tools there goes straight to the part about tools.";

/// For the firewall (D19).
pub fn firewall(zone: &str) -> String {
    format!("This PC's firewall keeps other devices from reaching Share. Opening it lets devices on networks of the kind \u{201c}{zone}\u{201d} reach port 53317, and nothing else. Only Share listens there, and only while it's on.")
}
