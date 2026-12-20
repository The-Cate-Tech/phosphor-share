# Phosphor Share: Licensing

## This project

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. The names "Phosphor" and "Phosphor Share" and the icon are trademarks; see [TRADEMARKS.md](TRADEMARKS.md).

## Rules every Phosphor app follows

- Third-party tools are called as separate programs where possible, never linked unless their licence is compatible and recorded here.
- GPL-2.0-only tools are only ever called as separate programs.
- Nothing proprietary is bundled or redistributed. Where a proprietary component is needed, the app points to the vendor or distro source and shows its licence before install.
- Model weights are never bundled; users load their own.

## Dependencies and notes (from planning; verify each before use)

- Before implementing, verify the LocalSend protocol document's licence and the app's licence, and record both. Implement from the protocol spec, not by copying app code, unless the licence allows it and it's recorded.
- Tailscale's local API: talk to the local daemon. Don't vendor its client code without checking its licence (BSD-3-Clause at last check; verify).
- Network use is the core feature here, so the first-run notice says exactly what's broadcast on the LAN (device name, port).

## To verify before code

- [ ] Every item above checked against its current upstream licence file, with the date checked.
- [ ] Every Rust crate or Python package added gets a row here: name, licence, how it's used.
- [ ] Bundled fonts: Inter (OFL) and any others, with their licence files.
