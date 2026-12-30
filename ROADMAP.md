# Phosphor Share: Roadmap

## End goal

Send a file from any of your devices to any other, across the room or across the country, with no account, no cloud and no app needed on phones that already run LocalSend.

## 0.1.0, built 2026-12-30

Files, folders and messages between Share and LocalSend, nickname, trusted devices with words, first notice, firewall help, history, terminal mode, AI link with warnings, `open` for other apps, a guide for Local AI.

**Before calling it finished:** the hands-on list in [TESTING.md](TESTING.md), above all with a real phone.

## Next

1. **Tailscale devices in the list** by themselves, through the Tailscale program on this PC. Until then their address can be typed.
2. **Continue a broken transfer** instead of starting over. LocalSend's protocol can't, so this would be between two copies of Share.
3. **"Send to a device" in the other apps:** Shot, Files and Notes, with `phosphor-share open`.

## Later

- Take some files of an offer and leave others.
- IPv6.
- Newer key exchange, when LocalSend has it (D21).
- LocalSend's protocol 3, when it's published as finished.
- The other packages: AppImage, .deb, Arch, Flatpak (D23).

## Waiting for others

- **Phosphor Local AI's next update** connects the suite's apps. Share's side is built and tested with a stand-in. The same update should read every app's guide (D31).
- **Phosphor Help** can use `device-trust` for pairing.
