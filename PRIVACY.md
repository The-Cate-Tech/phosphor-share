# Phosphor Share: Privacy

- **Telemetry:** none. No analytics, no crash reporter, no update pings.
- **Network:** Core feature. Announces the device on the LAN (alias and port only) and talks to trusted peers over TLS. A first-run notice says exactly what's broadcast.
- **AI:** off by default. When on, it talks only to a model on this machine (loopback llama-server or a running Phosphor). Its output is labelled as AI.
- **Proof:** CI runs `phosphor-share --selftest` and the main flows inside `unshare -rn` (no network at all), so the offline claim is tested, not just stated.
- **Your data:** stays in the paths listed in [ARCHITECTURE.md](ARCHITECTURE.md). Deleting those folders removes everything the app stored.
