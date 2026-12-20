> Kept as written when the repo was created. Later changes go in DECISIONS.md, not here.

# Phosphor Share — Handoff

Send files between your own devices: PC to phone, PC to PC, across the room or across the country over Tailscale.

- Repo The-Cate-Tech/phosphor-share. App ID io.github.the_cate_tech.PhosphorShare. Command `phosphor-share`.
- Icon: a black paper plane with white fold lines, "Share" in green on the wing.
- Stack: Rust + GTK4/libadwaita.

## What sets it apart

- Works beyond the LAN: Tailscale peers appear beside LAN devices, so you can send to the laptop in a hotel the same way as across the room.
- Talks to phones without a new app: implement the publicly documented LocalSend protocol, so GrapheneOS phones running LocalSend just work. Also add a Share endpoint in Phosphor Link.
- Verify by words: each device shows a short word phrase from its certificate fingerprint ("green-candle-river"). Compare it once and trust it from then on. No accounts, no servers.
- Receive rules: files from trusted devices land in Downloads/Share. Others ask first. Nothing executes, ever.

## v0.1 scope

- LAN discovery (LocalSend-compatible), send and receive files and folders with progress, TLS with pinned fingerprints, a trusted-device list.
- Text and clipboard sending.

## Later

- Tailscale peers (via the Tailscale local API).
- Phosphor Link integration.
- Resume broken transfers.
- Shot's "send to phone".

## Phosphor and local models

- Very little model use, which is fine. Phosphor can say "send this to my phone" through the bus.
- Bus tools: `devices`, `send`, `transfers`. Receiving is never controlled by Phosphor.
- Fence: Phosphor may send only files inside the user's XDG folders, and only to trusted devices.

## Licensing notes

- Before implementing, verify the LocalSend protocol document's licence and the app's licence, and record both. Implement from the protocol spec, not by copying app code, unless the licence allows it and it's recorded.
- Tailscale's local API: talk to the local daemon. Don't vendor its client code without checking its licence (BSD-3-Clause at last check; verify).
- Network use is the core feature here, so the first-run notice says exactly what's broadcast on the LAN (device name, port).

## Open questions for Dennis

1. Is LocalSend compatibility wanted, or Phosphor-only devices?
2. Should the device name broadcast be the hostname or a chosen alias? (Privacy: an alias by default.)
