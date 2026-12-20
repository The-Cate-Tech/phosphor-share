# Phosphor Share

Send files between your own devices: PC to phone, PC to PC, across the room or across the country over Tailscale.

> **Status: planning.** No code yet. This repo holds the goals, decisions and plans so the idea is fully written down before development starts. Part of the [Phosphor suite](https://github.com/The-Cate-Tech/phosphor-suite) by Cate-Tech.

## End goal

Send a file from any of your devices to any other, across the room or across the country, with no account, no cloud and no app needed on phones that already run LocalSend.

## What it will do

- Works beyond the LAN: Tailscale peers appear beside LAN devices, so you can send to the laptop in a hotel the same way as across the room.
- Talks to phones without a new app: implement the publicly documented LocalSend protocol, so GrapheneOS phones running LocalSend just work. Also add a Share endpoint in Phosphor Link.
- Verify by words: each device shows a short word phrase from its certificate fingerprint ("green-candle-river"). Compare it once and trust it from then on. No accounts, no servers.
- Receive rules: files from trusted devices land in Downloads/Share. Others ask first. Nothing executes, ever.

## First release (v0.1)

- LAN discovery (LocalSend-compatible), send and receive files and folders with progress, TLS with pinned fingerprints, a trusted-device list.
- Text and clipboard sending.

See [ROADMAP.md](ROADMAP.md) for what comes after.

## How it fits the suite

Group: **Everyday utilities**.

- Phosphor Link (phone endpoint)
- Shot (send to phone)
- Tailscale (peers)

Every Phosphor app follows the same rules: zero telemetry, works fully without AI, a local model may only propose and a person approves, GPL-3.0-or-later, RHEL/Rocky 10+ first.

## Where things will live

| What | Where |
|---|---|
| Settings | `~/.config/phosphor-share/` |
| App data and the change journal | `~/.local/share/phosphor-share/journal.jsonl` |
| Cache (safe to delete) | `~/.cache/phosphor-share/` |
| Phosphor bus socket (off by default) | `$XDG_RUNTIME_DIR/phosphor-share.sock` (mode 0600) |
| Received files | `~/Downloads/Share/` |
| Trusted devices | `~/.config/phosphor-share/trusted.toml` |
| Device certificate | `~/.local/share/phosphor-share/identity/` |

## Identity

- Command: `phosphor-share`
- App ID: `io.github.the_cate_tech.PhosphorShare`
- Repo: `The-Cate-Tech/phosphor-share`

## Docs

| File | What's in it |
|---|---|
| [ROADMAP.md](ROADMAP.md) | v0.1 scope, what comes later, milestones |
| [DECISIONS.md](DECISIONS.md) | Every decision so far, numbered, with the reason |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Stack, parts, paths, how Phosphor connects |
| [OPEN-QUESTIONS.md](OPEN-QUESTIONS.md) | What must be decided before code |
| [LICENSING.md](LICENSING.md) | Licence, every dependency and how it's used |
| [PRIVACY.md](PRIVACY.md) | Exactly what touches the network, and what never does |
| [TESTING.md](TESTING.md) | The manual and CI test plan |
| [docs/HANDOFF.md](docs/HANDOFF.md) | The original planning brief, kept as written |
| [docs/ICON.md](docs/ICON.md) | Icon spec |
| [CHANGELOG.md](CHANGELOG.md), [TRADEMARKS.md](TRADEMARKS.md) | History, name and icon rules |

## Licence

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. See [LICENSE](LICENSE) and [LICENSING.md](LICENSING.md).
