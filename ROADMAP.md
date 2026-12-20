# Phosphor Share: Roadmap

## End goal

Send a file from any of your devices to any other, across the room or across the country, with no account, no cloud and no app needed on phones that already run LocalSend.

## Milestones

| Version | Meaning |
|---|---|
| 0.0 (now) | Planning repo. Docs only. Open questions answered here first. |
| 0.1 | First usable release: the scope below, all packages, tested on Rocky 10 first. |
| 0.2+ | The "Later" list, one item at a time, each with its own decision entry. |
| 1.0 | Feature-complete for the end goal, tested on Petra and clean installs, docs current. |

## v0.1 scope

- LAN discovery (LocalSend-compatible), send and receive files and folders with progress, TLS with pinned fingerprints, a trusted-device list.
- Text and clipboard sending.

## Later

- Tailscale peers (via the Tailscale local API).
- Phosphor Link integration.
- Resume broken transfers.
- Shot's "send to phone".

## Before code starts

1. Answer [OPEN-QUESTIONS.md](OPEN-QUESTIONS.md) and move each answer into [DECISIONS.md](DECISIONS.md).
2. Verify and record every licence listed in [LICENSING.md](LICENSING.md).
3. Make the icon with `tools/make-icon.py` per [docs/ICON.md](docs/ICON.md).
4. Copy the design tokens from Phosphor Mic.
