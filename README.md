# Phosphor Share

<img src="data/icons/hicolor/128x128/apps/io.github.the_cate_tech.PhosphorShare.png" align="right" alt="">

**Get a photo off your phone, or a folder onto your laptop.** No account, no cable, no cloud. Share finds your devices on the same network and sends straight to them, encrypted. Works with other PCs that have Share, and with phones and PCs that have [LocalSend](https://localsend.org).

For Rocky and RHEL 10. Part of the [Phosphor suite](https://github.com/The-Cate-Tech/phosphor-suite) by Dennis Godowsky, a.k.a. Cate-Tech.

![Pick files, then a device](docs/screenshots/devices.png)

## Install

Add the Phosphor repository once. After that, Share installs and updates like everything else:

```bash
sudo dnf install https://the-cate-tech.github.io/phosphor-packages/phosphor-repo.rpm
sudo dnf install phosphor-share
```

On a server without a desktop, leave the window's libraries out:

```bash
sudo dnf install --setopt=install_weak_deps=False phosphor-share
```

On the phone, install LocalSend and open it.

## What it does

**A nickname, not your computer's name.** Other devices see something like "Quiet Lantern". You can show the real name, and Share tells you first what that gives away.

**Nothing arrives without your yes.** Except from devices you choose to trust. Those prove who they are with a key, so another device can't use their name. If one tries, you get a red warning.

![Another device wants to send files](docs/screenshots/ask.png)

**Off means off.** Nobody can see this PC, and Share uses no network. It's also off when the window is closed, and before you've agreed to the first notice.

**A local AI can ask, and you decide.** If you allow it, [Phosphor Local AI](https://github.com/The-Cate-Tech/phosphor) can ask to send a file to a device you trust. Models make mistakes, so Share shows a warning, the device and every file, each time, and nothing goes until you press Send. (Local AI's side comes with its next update.)

## What it doesn't do

- Send over the internet. Both devices must be on the same network, or have Tailscale; then type the Tailscale address.
- Open or run anything that arrives, or overwrite a file.
- Run in the background.
- Hide that you're there. Read [PRIVACY.md](PRIVACY.md) for what a nickname doesn't cover.

## In the terminal

```bash
phosphor-share devices
phosphor-share send "Pocket Fold" photo.jpg
phosphor-share receive
```

`phosphor-share --help` lists the rest.

## AI assistance

The code, documents and icon of 0.1.0 were written with Claude Opus 5.6 (Anthropic), to Dennis Godowsky's design and decisions. The tests in [TESTING.md](TESTING.md) were run by Claude in containers. The app itself contains no AI.

The policy for the whole suite: [AI-POLICY.md](AI-POLICY.md).

## More

[DECISIONS.md](DECISIONS.md) · [ARCHITECTURE.md](ARCHITECTURE.md) · [ROADMAP.md](ROADMAP.md) · [PRIVACY.md](PRIVACY.md) · [SECURITY.md](SECURITY.md) · [TESTING.md](TESTING.md) · [LICENSING.md](LICENSING.md) · [CONTRIBUTING.md](CONTRIBUTING.md) · [CHANGELOG.md](CHANGELOG.md) · [TRADEMARKS.md](TRADEMARKS.md) · [How it works, as questions](docs/guide.md) · [For other apps](docs/INTEGRATION.md)

Share speaks LocalSend's open protocol. It isn't made by or connected with the LocalSend project.

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky.
