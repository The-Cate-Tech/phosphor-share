# Using Share from other apps

For Phosphor Shot ("send to phone"), Phosphor Files, Notes and any other program.

## Hand files over

```bash
phosphor-share open FILE...
```

Opens the window, or uses the one that's open, with these files ready. **Nothing is sent**: the person picks the device and presses Send. No permission or setting is needed for that, because the calling app decides nothing.

- Full paths or relative ones, files or folders. Run it directly, not through a shell.
- Check for `/usr/bin/phosphor-share` first, and leave the button out when it isn't there.
- Over D-Bus it's the usual `org.freedesktop.Application.Open` on `io.github.the_cate_tech.PhosphorShare`, while the window is open.

A label that fits: "Send to a device". Don't promise "Send to phone": the person decides where it goes.

## Phosphor Local AI

The contract is the suite's: [CONNECTOR.md](https://github.com/The-Cate-Tech/phosphor-doctor/blob/main/docs/CONNECTOR.md) in phosphor-doctor. Share's entry is `/usr/share/phosphor/tools/phosphor-share.json`.

| Tool | Does |
|---|---|
| `devices` | The devices the person trusts, and which can be reached |
| `send` | Asks the person to send files or a message to one of them. Waits for the answer, then says how it went |
| `transfers` | The last ten: when, which way, how many files, whether it worked. No file names |

What Local AI has to do, on its side:

1. Show a warning when the person links Share: models make mistakes, nothing is sent without a yes in Share, check the device and the files. Point to CH7 MANUAL.
2. Put no time limit on `send` (it's in `asks_user`), and don't ask again after a no.
3. Say so when the model runs on another computer: names of trusted devices go there.

Share shows its own warning too, once when it's allowed and again at every request. It doesn't rely on the other side.

## The guide

New with Share: `/usr/share/phosphor/guides/phosphor-share.md`, named by `guide` in the tools file. It says how the app works, as questions and answers in the layout of Local AI's own manual (`##` a section, `###` a question). Local AI can show it on CH7 and give the matching answers to a model. Every Phosphor app should ship one. Local AI doesn't read these yet; it's the very next item on its [roadmap](https://github.com/The-Cate-Tech/phosphor/blob/main/docs/ROADMAP.md).

Each question names the app, and each answer stands alone, because a model may get only that one.
