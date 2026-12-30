# Phosphor Share: Architecture

## Parts

| Part | What it is |
|---|---|
| `crates/device-trust` | Who a device is: key and certificate, six words, the trusted list, TLS where both sides prove their key. Knows nothing about files (D22) |
| `crates/share-engine` | LocalSend protocol 2.2, finding devices, sending, receiving, safe file names, history, firewall. Tells what happens through events and decides nothing for a stranger |
| `crates/phosphor-share`, `phosphor-share` | The terminal program. No GTK |
| `crates/phosphor-share`, `phosphor-share-window` | The window: GTK 4 and libadwaita. In `/usr/libexec` |

`notices.rs` holds every warning once, for the window and the terminal.

## A transfer

1. Each side announces itself by multicast (UDP, 224.0.0.167, port 53317) and answers others over TLS. The key from the handshake is the device, whatever its message says.
2. The sender opens TLS to the chosen key and sends the list of files. Any other key ends the handshake.
3. The receiver checks key, sizes and free space, then asks its person, unless the key is trusted.
4. Each file gets a one-time token, and is taken only from the same address and key. It's written to a hidden `.share-*.part` file and renamed when it's complete.
5. Both write a line in their history.

## Where things live

| What | Where |
|---|---|
| Settings | `~/.config/phosphor-share/settings.json` |
| This PC's key | `~/.local/share/phosphor-share/identity/` |
| Trusted devices | `~/.local/share/phosphor-share/trusted.json` |
| History, at most about 600 entries | `~/.local/share/phosphor-share/history.jsonl` |
| Received files | `~/Downloads/Share/` |
| AI link, only while it's allowed and the window is open | `$XDG_RUNTIME_DIR/phosphor-share.sock` (mode 0600) |

## Suite connections

- **Local AI:** `docs/INTEGRATION.md`. Tools `devices`, `send`, `transfers`.
- **Other apps:** `phosphor-share open FILE...`
- **Phosphor Help (planned):** `device-trust` for pairing.
