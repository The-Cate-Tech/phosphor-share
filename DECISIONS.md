# Phosphor Share: Decisions

Numbered, never renumbered. A changed decision gets a new entry that says which one it replaces and why. D1–D9 are suite-wide and identical in every Phosphor repo.

### D1. Licence: GPL-3.0-or-later

Copyright held by Dennis Walter Godowsky personally, not the LLC. Names and icons are trademarks (see TRADEMARKS.md); forks rename. Matches every Phosphor app.

### D2. Docs before code

This repo starts as plans only, so the goals, paths and decisions are written down before development and don't get lost.

### D3. Zero telemetry, offline by default

No crash reporters, no analytics, no network code unless a feature needs it. Network features are off by default and announced first. CI proves it with `--selftest` under `unshare -rn`.

### D4. Main target: RHEL/Rocky 10+

It must work first and best there. Fedora, Debian and Arch are tested too.

### D5. Packages

AppImage, RPM (el10, `rpmbuild -ta` on clean Rocky, the reference build), .deb (Debian stable), Arch PKGBUILD, Flatpak (Flathub-shaped, not submitted yet), source tarball with vendored deps, SHA256SUMS.

### D6. Propose, preview, apply, journal, undo

Phosphor and local models only ever propose. A person approves every change in a preview. Applied changes are journaled and undoable where the job allows. There is no auto-apply switch.

### D7. Facts from code, words from the model

A deterministic engine computes, reads and checks. A model only explains, names, summarises and drafts, and its output is always labelled as AI. The app works fully with no model loaded.

### D8. Never run the GUI as root

Privileged steps go through a small helper with narrow polkit actions, one action per job.

### D9. Phosphor Modern look

Dark theme, thin white structure lines, phosphor green for meaning. Tokens copied from Phosphor Mic. Word icon per the suite design guide (https://github.com/The-Cate-Tech/phosphor-suite/blob/main/DESIGN-GUIDE.md).

### D10. Stack

Rust + GTK4/libadwaita.

### D11. A command-line front end, as a program of its own

`phosphor-share` has a plain-text CLI on the same engine as the window, for scripting, SSH and headless use. It links no GTK, and the RPM only recommends the window's libraries, so Share also works on a server.

### D12. No network before a person has read what it shows (2026-12-30)

The suite's rule is that network features are off at first and say what they do. Share is a network feature from end to end, so the whole app is off until the first notice is agreed to. The notice says who can see this PC, what they see, and what can arrive. After that Share is on while its window is open. Off closes the port and stops all announcements. The terminal asks the same question, and only a person at a keyboard can answer it.

### D13. A nickname, not the computer's name (Dennis, 2026-12-30)

Answers open question 2. Other devices see a made-up nickname such as "Quiet Lantern". The computer's real name is an option, off, marked "Not recommended", and switching it on first explains what happens:

- everyone on the same network sees it, also in a café, a hotel or at work;
- computer names often hold a person's name, a company's or the PC's model, which helps a stranger guess whose it is and what to try;
- the same name in two places shows it's the same PC.

The nickname stays the default answer in that question. A nickname somebody types that contains the computer's or their own name gets a warning too. LocalSend's terminal program announces the hostname unless told otherwise, so this is a real difference.

What a nickname doesn't hide is written down in PRIVACY.md.

### D14. Compatible with LocalSend (Dennis, 2026-12-30)

Answers open question 1. Phones can take part today, without a new app and without waiting for Phosphor Link. Share speaks protocol 2.2, written from its published description. Between two copies of Share it's the same protocol; Share only adds words to compare (D20).

### D15. Nothing that arrives is ever opened, run or overwritten

Received files are saved without the executable bit, readable only by you, and shown in the file manager on request. There is no "Open" button. Names are cleaned of anything that leads out of the folder, hides, or turns the reading direction around (`gpj.exe` shown as `exe.jpg`). A name that's taken gets a number. An unfinished file never gets its real name, and is deleted.

### D16. A local AI may ask, and a person decides, every time (Dennis, 2026-12-30)

Phosphor Local AI can use Share, with warnings:

- once, before Phosphor Link is switched on: models make mistakes, they can pick the wrong file or device or be led on by something they read, and what's sent can't be called back;
- again at every request, above the device and the full path of every file;
- both point to Local AI's how-to page, CH7 MANUAL.

"Don't send" is what Enter, Escape and closing mean. The Send button can't be pressed for the first moment, so a question that pops up while someone is typing can't answer itself. There is no "always allow". A trusted device doesn't change that: trust is about who receives, not about who asks. The history notes what a model asked for.

### D17. What a model can't do

- See what arrived: not the files, not their names, not messages. Text from another device could be written to mislead it.
- Ask for hidden files, or anything outside Documents, Downloads, Pictures, Music, Videos, Desktop, Public and Templates, checked after following links. Keys and passwords live in hidden files.
- Send to a device the person hasn't trusted, add a device, change a setting, or switch Share or Phosphor Link on.
- Ask twice at once, or for more than 200 files.

### D18. The local network only

Share answers and calls private addresses, the PC's own network, and Tailscale's range. Never an address on the internet, even when someone types one. It doesn't announce itself into a VPN tunnel, because whoever runs the VPN would see it.

### D19. The firewall is asked, not worked around

Rocky's firewall blocks the port, and without it no device can be found. Share says so, shows the exact `firewall-cmd` command, and runs it on a click. The system asks for the password; Share has no part that runs as root. Until the next restart is the first choice, because the opening counts for every network of that kind and not only for home. Two ports, no service file, so the firewall doesn't have to be reloaded.

### D20. Six words, and why they're slow

Two people compare words to be sure nobody is in between. The plan had three. With 256 words three are 24 bits, and someone could make keys until one shows the same three words in seconds. Six are 48 bits, and each try costs 200,000 rounds of hashing, which adds about 17 bits. The same key gives the same words in every Phosphor app, forever.

LocalSend can't show words. For its devices Share asks the person to check that it's really theirs, and says plainly that this is weaker. From then on the key counts.

### D21. TLS from rustls with ring, for now

rustls marks ring as outdated because it has no key exchange that resists future quantum computers. LocalSend uses ring too, so there would be nobody to agree on one with, and the alternative (aws-lc-rs) needs a much larger C build. Someone who records a transfer today could in theory read it if such computers ever exist. Worth another look when LocalSend moves.

### D22. Who a device is, in a crate of its own

`device-trust` holds keys, words, the trusted list and the TLS rules, and knows nothing about files. Phosphor Help will pair people the same way and can use it as it is.

### D23. RPM only for 0.1

Replaces D5 for now. Dennis's order for the whole suite (2026-12-30): RPM first, the other packages when all RPMs are tested.

### D24. A name proves nothing, and neither does a claimed key

LocalSend's messages contain the sender's name and fingerprint. Both are announced to the whole network, so anyone can repeat them. Share counts a device as trusted only when it proved in the TLS handshake that it holds the key. Current LocalSend versions do that. Older ones can't, and then every file needs a yes. A device that uses a trusted one's name or fingerprint without its key gets a red warning.

The other way round, Share opens a line only to the exact key that was chosen. If another device answers at that address, it doesn't even learn the file names.

### D25. Trusting a device means its files arrive without asking

As planned from the start. It's said before trusting, and each device has a switch to be asked anyway.

### D26. Limits, so a stranger can't be a nuisance

One sender at a time. A question ends by itself after two minutes. After three refusals or unanswered questions, an address is refused for ten minutes without asking. Share stops before the drive has less than 1 GB free, and refuses more than was agreed to.

### D27. Messages aren't kept

They're shown once, with a Copy button, and never put on the clipboard by themselves. The history says "a message", without its text.

### D28. JSON files, and a socket only for the AI link

Replaces the planned `trusted.toml`: the suite's other apps use JSON, and it saves a dependency. A trusted list that can't be read is an error, never quietly an empty list.

### D29. Other apps hand files over and decide nothing

`phosphor-share open FILE...` fills the window. The person picks the device. So any app can offer "Send to a device" without a permission of its own. See docs/INTEGRATION.md.

### D30. Left out on purpose

- LocalSend's "share via link", which serves files over unencrypted HTTP. Share refuses unencrypted devices altogether.
- IPv6, for now. The published protocol finds devices over IPv4.
- Running in the background. Someone who closes the window should be gone from the network.

### D31. Share ships a guide that Local AI can read (Dennis, 2026-12-30)

Dennis wants Local AI's models to know how every Phosphor app works. Share is the first to bring its own text: `/usr/share/phosphor/guides/phosphor-share.md`, questions and answers in the layout of Local AI's manual. It lives with the app, so it's never older or newer than the app. Local AI's side is on its roadmap.

### D32. Check for updates asks PackageKit first (2026-12-30)

The suite's rule since 2026-12-30; the evidence and the options that were turned down are in SOFTWARE-MANAGERS.md in The-Cate-Tech/phosphor-packages. Found with Phosphor Mic on Rocky 10.3: `dnf check-update` run by an ordinary account skips a signed repository (the key isn't in that account's dnf cache and `--assumeno` declines it) and still exits with 0, so the button said "the newest" with an update waiting. PackageKit, the service behind GNOME Software and KDE Discover, holds the key and answers correctly for any account, whichever repository the package came from. So: `pkcon -p get-updates` first; dnf only where that can't be asked, and a repository dnf skipped is reported as "couldn't check". Never `-y`, never a key accepted, nothing installed, no forced refresh (it can ask for a password). The answer is as fresh as PackageKit's cache. To install, the button opens Discover on KDE and GNOME Software elsewhere. Known gap: Fedora Workstation 44 and later, where GNOME Software no longer uses PackageKit; nothing was tested on Fedora.

### D33. Check for updates reads the words, not the exit code (2027-01-01)

The suite's rule as first written believed PackageKit's exit code. Phosphor Local AI 0.21.0 measured both programs on Rocky 10.3 and Fedora 45: `pkcon` ends with 0 when its service is gone, and with 5 both for "no updates" and for a repository it couldn't read; `dnf -q` doesn't print "Ignoring repositories"; dnf 5 marks trouble with `>>>` and names no repository. So the words are read too, `-q` is gone, and anything that isn't a clear answer is "couldn't check". The recorded answers are in the tests.
