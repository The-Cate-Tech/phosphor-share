# Phosphor Share: Architecture

Planned design. Nothing here is built yet; update this file as code lands.

## Stack

Rust + GTK4/libadwaita.

## Parts

- **Window** (`phosphor-share`): GTK4/libadwaita in the Phosphor Modern look.
- **CLI** (`phosphor-share <command>`): plain text on the same engine. `--selftest`, `--tool-schema`, `--version` always exist.
- **Engine**: the deterministic core. Everything the app knows comes from here, never from a model.
- **Bus** (off by default): JSON lines over `$XDG_RUNTIME_DIR/phosphor-share.sock`. `phosphor-share --tool-schema` prints OpenAI-style function definitions so Phosphor or any local model runner can find the tools.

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

## Phosphor and local models

- Very little model use, which is fine. Phosphor can say "send this to my phone" through the bus.
- Bus tools: `devices`, `send`, `transfers`. Receiving is never controlled by Phosphor.
- Fence: Phosphor may send only files inside the user's XDG folders, and only to trusted devices.

Planned bus tools: `devices`, `send`, `transfers`.

**Fence:** Phosphor may send only files inside the user's XDG folders, and only to trusted devices.

The model transport is a loopback llama-server or a running Phosphor, both off by default. Models are user-loaded GGUFs and never bundled.

## Suite connections

- Phosphor Link (phone endpoint)
- Shot (send to phone)
- Tailscale (peers)
