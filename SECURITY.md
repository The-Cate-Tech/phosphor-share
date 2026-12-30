# Security

## Reporting

Please report security problems privately: open the [Security tab](https://github.com/The-Cate-Tech/phosphor-share/security) and choose **Report a vulnerability**. If that button isn't there, open an issue that only asks for a private contact, and leave the details out of it.

## What it protects against

- **Someone on the same network who listens.** Everything but the announcement is encrypted (TLS 1.2 or 1.3).
- **Someone who uses your phone's name or fingerprint.** Trust needs the key, proved in the handshake (D24).
- **Someone in between, at the moment you trust a device.** Between two copies of Share: compare the words (D20).
- **File names and sizes that lie.** No way out of the folder, nothing overwritten, nothing executable, no more than was agreed to, 1 GB always left free.
- **A model that's wrong or misled.** It can only ask, and only for ordinary files and trusted devices (D16, D17).

## What it doesn't protect against

- Someone in between when you first trust a **LocalSend** device. It can't show words.
- A trusted device that someone else has in their hands, or that has malware. What it sends arrives; it isn't scanned.
- Other programs running as you. They can read Share's key and your files.
- Someone who records an encrypted transfer now and has a quantum computer one day (D21).
- Being noticed. While Share is on, the network can see it.

## How it's built

- No part runs as root, and the window refuses to. The firewall is changed by `firewall-cmd`, which asks for the password itself.
- Rust. Unsafe code only for small questions to the system: the time, network cards, free space, the user's number, and how to treat a broken pipe.
- 64 connections at most, 12 from one address; slow ones are dropped.

## How this is checked

37 tests, among them a device that lies about its name, key, file names, sizes and tokens, or hangs up. A weekly scan looks for leaked secrets (gitleaks) and dependencies with known vulnerabilities (OSV-Scanner). This app has had no outside security review.

## Supported versions

Only the newest release gets fixes.
