# Troubleshooting and FAQ

## Troubleshooting

**Claude Code doesn't show up on the board.**
Run `acc install-hooks` again and start a new Claude Code session (running ones keep their old settings).
Check that `acc` is on your path: `acc status` should print JSON. If it says the app isn't running, open it.

**No approval pops up for Claude Code.**
The gate may be `off`. Set *Settings > Approvals > Ask before* to `mutating`, or reinstall with
`acc install-hooks --gate mutating`. A matching allow rule also approves without asking: check
*ALLOWED WITHOUT ASKING*.

**Claude Code asked in its own terminal instead.**
You didn't answer within *Wait for my answer* (2 minutes by default), or the app was closed. Raise the time
in *Settings > Approvals*.

**`acc ask` returns 2 straight away.**
The app isn't running, or `acc` can't find the token. Open the app; if you use `ACC_DATA_DIR` or `ACC_ADDR`
for the app, set the same values for `acc`.

**Closing the window quits the app.**
Your desktop has no system tray. On GNOME, install the AppIndicator extension. *Settings > General* shows the
tray state.

**The hotkey does nothing.**
Global hotkeys work on X11 and Windows, not on Wayland. Use the tray icon. Another app may also be using
the same keys: change it in *Settings > General* and restart the app.

**Pause is missing or does nothing on Windows.**
Windows supports Stop only for now.

**Pause is missing for an agent.**
The app can pause agents it launched, and reporting agents that send their `pid`. Add `--pid` to
`acc emit`, or `"pid"` to your events.

**Windows says the app is unsafe.**
The app isn't code-signed yet. Click **More info**, then **Run anyway**. You can check the download against
`SHA256SUMS.txt` on the release page.

**A second copy won't start ("cannot listen on 127.0.0.1:7777 (already running?)").**
Only one copy can use `127.0.0.1:7777`. Quit the other one, or start the second with its own `ACC_ADDR` and
`ACC_DATA_DIR` (see [Settings](settings.md#running-a-second-copy)).

**A Pro card says it's paused.**
Your trial ended or the key isn't active. Check *Settings > Pro > LICENCE*. Your Pro settings are kept.

**My licence key won't activate.**
Paste the whole line, starting with `ACC1-`, with no spaces or line breaks. If it says the key was cancelled
or refunded, reply to your order email.

**Webhook alerts don't arrive.**
Click **Send test** on that webhook, or run `acc webhook-test URL --kind slack`. Check the webhook's
**Send from** severity: info alerts aren't sent by a webhook set to warning. Alerts only go out while the app
is running.

**Telegram doesn't link.**
Turn on phone approvals and paste the token before clicking **Link my phone**, send the code in a private
chat with your bot (not a group), and send it within 10 minutes. If the token is wrong, make a new one with
`/token` in @BotFather.

**A remote machine shows an error instead of Connected.**

- Run `ssh NAME` yourself. It must sign in without asking for a password; the app can't type one.
- "remote port forwarding failed": something on that machine already uses port 7777, often a copy of the app
  running there. Quit it.
- "Install acc there": install `acc` on that machine, then run `acc install-hooks` there.
- After changing SSH keys, click **Set up again**.

**Undo points don't appear.**
Turn them on in *Settings > Pro > UNDO POINTS*. The workspace must be a git repository, and snapshots are
taken before a Claude Code prompt or a launch from the app, so start a new prompt to see the first one.

**Something else.** *Settings > Data > Diagnostic report > Export* makes a JSON file with what the app knows,
credentials taken out. The log is `acc.log` in your data folder. Send either with your question.

## FAQ

**Does it send my code or commands anywhere?**
No. It runs on your computer and listens only on `127.0.0.1`. Webhooks and Telegram get only what you set
up, with commands and paths left out unless you turn on **Include details**. The licence check is offline.

**Does it work with my Claude subscription?**
Yes. The hooks work with any Claude Code login. The cost shown is what the same tokens would cost on the
API, so you can see how much each session uses.

**Which agents does it support?**
Claude Code fully, through hooks (approvals, tool calls, cost). Any other CLI agent through `acc run`
(start, alive, finish, fail). Your own agents and scripts through `acc ask`, `acc emit` or HTTP.

**Can it answer the approval prompts in VS Code, Cursor or Codex?**
Not unless that tool offers a hook or API. The app never clicks other apps' windows.

**Is anything ever approved automatically?**
Only by rules you add (allow rules and rule packs), and never a high-risk action. A request you don't
answer expires; it's never approved by a timeout.

**Is there a macOS version?**
Not yet. Linux and Windows today; a Mac can be a [remote machine](pro-features.md#remote-machines-over-ssh).

**How many computers can I use my key on?**
All of your own. The key is for one person, not one device.

**What happens after the trial?**
The free features keep working forever. Pro features pause until you activate a key.

**Is Pro a subscription?**
No. $39 once, for every 0.x release.

**Where is my data?**
`~/.local/share/agent-control-centre/` on Linux, `%APPDATA%\agent-control-centre\` on Windows: settings,
history, notifications, the token and the log. Delete the folder to start fresh.
