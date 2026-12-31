# Changelog

## Unreleased

- **Check for updates gives a real answer.** It asked `dnf`, which silently skips the signed Phosphor repository when an ordinary account runs it, and then said "the newest". It now asks the system's package service (PackageKit, the one behind GNOME Software and KDE Discover) first and dnf only where that isn't running, and it never calls a skipped repository "the newest". With an update waiting it opens Discover on KDE and GNOME Software elsewhere.

## 0.1.0 (2026-12-30)

First release, for Rocky and RHEL 10.

- Files, folders and messages between PCs with Share and anything with LocalSend
- Other devices see a nickname. The computer's real name is an option, after a warning
- Nothing arrives without a yes, except from devices you trust, which prove who they are with a key
- Six words to compare between two copies of Share
- Off until the first notice is agreed to, and whenever the window is closed
- Phosphor Local AI can ask to send something. A person sees a warning, the device and every file, and decides, every time
- `phosphor-share open FILE...` for other apps
- Terminal mode, also without a desktop

## 0.0.0 (2026-12-20)

- Planning repo created: end goal, roadmap, decisions, architecture, licensing, privacy, test plan and the original handoff. No code yet.
