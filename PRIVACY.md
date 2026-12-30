# Phosphor Share: Privacy

- **Telemetry:** none. No analytics, no crash reporter, no account.
- **Before you agree to the first notice:** no network at all.

## What everyone on the same network can see while Share is on

- The nickname, or the computer's real name if you chose that.
- That it's a desktop or a terminal, and that it runs "Phosphor Share".
- A fingerprint: a number that stays the same for this PC. Someone who meets it in two places knows it's the same PC, whatever the nickname. Deleting `~/.local/share/phosphor-share/identity/` makes a new one, and then your devices have to trust this PC again.
- Its network address and that port 53317 is open.

The announcement goes out when Share starts, every 45 seconds, and when you look for devices. It doesn't go into VPN tunnels.

## What a nickname doesn't hide

Share doesn't send the computer's name, but other parts of a PC may. Many tell the router their name when they join a network, and Avahi, if it runs, announces it as `name.local`. Share can't change that.

## What goes to another device

Only what you send, straight to it and encrypted: the files, their names and sizes, folder names inside a folder you chose, the type of each file, and the same facts as above. Not where the files were.

## What's kept on this PC

- History: when, which device, up to five file names, how many, how large. No contents, and never the text of a message. "Clear the list" deletes it.
- Trusted devices: name, key, since when.

## Local AI

Off until you allow it. Then Phosphor Local AI can read the names of devices you trust, whether they're here, and a list of recent transfers without file names. It can ask to send something, and you decide. It never gets what you received. If your model runs on another computer, those answers go there.

## Everything else that can touch the network

Clicking the version number has `dnf` look for an update in the Phosphor repository.

## Proof

CI runs the self-test, a whole transfer between two made-up devices, with no network but the PC's own loopback, and checks that nothing starts before the notice was agreed to.
