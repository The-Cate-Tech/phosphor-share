# Phosphor Share: Licensing

## This project

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. The names "Phosphor" and "Phosphor Share" and the icon are trademarks; see [TRADEMARKS.md](TRADEMARKS.md).

## LocalSend (checked 2026-12-30)

- **The app** ([localsend/localsend](https://github.com/localsend/localsend)) is Apache-2.0.
- **The protocol description** ([localsend/protocol](https://github.com/localsend/protocol), version 2.2) has **no licence file**. So nothing of its text is copied here. Share implements what it describes: addresses, field names and answer codes, which two programs need to understand each other.
- Share's code was written new. To check compatibility, parts of LocalSend's own source were read (how it shows and checks certificates, and its message formats) and its terminal program was built and used as a test partner. No code was copied from it.
- "LocalSend" is used only to say what Share works with. No logo, and the store page says that the projects aren't connected.

## Everything else

- GTK 4 and libadwaita (LGPL-2.1-or-later) come from the system, linked dynamically by the window only.
- `firewall-cmd`, `dnf`, `rpm` and `gnome-software` are called as separate programs.
- Rust crates compiled in: [THIRD-PARTY.md](THIRD-PARTY.md), with a script that stops at any licence that hasn't been checked.
- The outlines of five letters in the icon are from Inter (OFL-1.1). No font is bundled.
- The word list in `device-trust` was made for this project.
- The store listing is CC0-1.0. Its pictures show made-up names and files.
