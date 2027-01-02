# Phosphor Share: Testing

Everything here was run by Claude on 2026-12-30, in Rocky 10 containers. **Nobody has tried 0.1.0 on a real PC, a real Wi-Fi network or a real phone yet.** The list at the end says what's open.

## Automatic

- 37 tests: `cargo test --workspace`. No warnings from `cargo clippy`. Fourteen of them run whole devices against each other, or against one that lies.
- `phosphor-share --selftest`: a whole transfer between two made-up devices. Also inside the RPM build, and with no network but loopback.
- GitHub runs all of it on every push.

The one that lies: a trusted device's name with another key; its fingerprint without its key; a copied certificate; another device with the right token; a wrong token; `../../../.bashrc`; more data than announced; a wrong checksum; hanging up in the middle; impossible sizes; nonsense.

## With LocalSend's own program

Its terminal program, version 1.19.2, built from its source, in a second container on a virtual network.

| What | Result |
|---|---|
| Each finds the other | works |
| Share to LocalSend: 40 MB, a name with a space and ü, an empty file, a message | works, same checksums |
| LocalSend to Share: a folder with 25 MB, a file, a message | works, same checksum, folder kept |
| Refusing, on either side | works |
| LocalSend can't save (its folder is missing) | Share says so |
| A trusted LocalSend sends to the window without a question | works |
| The announcement on the wire contains the nickname and not the computer's name | checked |

LocalSend's terminal program puts files from a folder side by side, without the folder. That's its choice; Share keeps folders.

## Two copies of Share

| What | Result |
|---|---|
| Trusting: both show the same six words | works |
| The words, computed by a second, independent program | the same |

## The window, on a virtual screen

| What | Result |
|---|---|
| All pages and questions, at 900 and 370 pixels wide | looked at, works |
| `open FILE...` with the window already open | works |
| Closing takes the AI link's socket away | works |

## Local AI's requests, with a stand-in that calls the same commands

| What | Result |
|---|---|
| Not allowed yet: refused. Allowing it without a person at a keyboard: refused | works |
| A hidden file: refused | works |
| A request with the window closed: it opens and asks | works |
| Enter: nothing is sent, and the model is told not to ask again | works |
| Send: the file arrives, and the history says that a local AI asked | works |
| A second request while the first is open: refused | works |

## The firewall, with real firewalld

Closed, opened until a restart, closed, opened for good, reloaded, closed: Share says the right thing each time, and only port 53317 is touched.

## Found and fixed while testing

- A connection that broke ended the terminal program without a word.
- The AI link's socket file stayed behind after closing.
- Buttons ran into the list below them.
- A test failed now and then. It hung up before Share had begun to read, and Share then waits 45 seconds for the sender by design. The test now hangs up in the middle, and passed 40 times in a row.

## Not tested

- **A real phone with LocalSend**, on Android or GrapheneOS, or an iPhone
- Real Wi-Fi, a router that blocks multicast, a guest network
- GNOME on Wayland, its password window for the firewall, notifications, dragging files from Files
- The choose-files windows, and a PIN set in LocalSend
- Older LocalSend versions that can't prove their key
- Real Phosphor Local AI: it can't connect to apps yet
- Files over 40 MB from end to end (30 GB were only started and stopped), and speed
- A Tailscale address
- A screen reader
- RHEL itself (only Rocky), SELinux enforcing

## By hand, on real devices

1. Start Share. The notice comes first. After "Turn on" a nickname shows, and not the PC's name.
2. If it says that the firewall is in the way: Open it. A password window comes, and the message goes away.
3. Open LocalSend on the phone. Each shows the other within a few seconds.
4. Phone to PC: a photo. Share asks. Take it, then "Show in Files".
5. PC to phone: a photo and a large video. The photo is in the phone's gallery.
6. Trust the phone. Send again: it arrives without a question.
7. Start a large file and stop it, once on each side. No half file is left in Downloads/Share.
8. Change, "Show this PC's real name": read the warning, press Keep the nickname. The phone still shows the nickname.
9. Drag a folder from Files onto the window.
10. Switch Share off. After a while the phone no longer finds it.
11. Two PCs with Share: compare the words on both screens, then trust each other.

## 0.1.1: the update check (2027-01-01)

By Claude, in a Rocky 10.3 container. Dennis has not tested this version.

- Tested: all 41 unit tests and the lint on Rocky 10.3.
- The check is tested against what PackageKit and dnf really said on Rocky 10.3 and Fedora 45, recorded with Phosphor Local AI 0.21.0: an update waiting, nothing waiting, the service gone, the signing key missing, the repository out of reach.
- The RPM was built without internet, then tested on a clean Rocky 10.3 (2027-01-02): the public version installed from the live repository, updated to this one through PackageKit, started, and removed. The same check code, run there as an ordinary account, said newest, then named this version when it was offered, then newest again. With PackageKit missing it said it couldn't check.
- Not tested: the button clicked in Phosphor Share's window, on GNOME or on KDE.
