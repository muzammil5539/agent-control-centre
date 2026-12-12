# Pro features

Every Pro feature is set up from *Settings > Pro*, except deny rules and rule packs, which are on
*Settings > Approvals*. Without an active licence or trial the settings stay, and each card says the feature
is paused. See [Pro and your licence](pro-licence.md).

Nothing here needs a server or a monthly bill: the app does the work itself, on your computer.

- [Alerts to Slack, Discord or your phone](#alerts-to-slack-discord-or-your-phone)
- [Protected files](#protected-files)
- [Automatic actions](#automatic-actions)
- [Deny rules and rule packs](#deny-rules-and-rule-packs)
- [Diff in the approval](#diff-in-the-approval)
- [Daily digest](#daily-digest)
- [Scheduled agents](#scheduled-agents)
- [Smarter queue](#smarter-queue)
- [File locks](#file-locks)
- [Undo points](#undo-points)
- [Phone approvals (Telegram)](#phone-approvals-telegram)
- [Session replay](#session-replay)
- [Remote machines over SSH](#remote-machines-over-ssh)
- [Cost reports](#cost-reports)
- [Audit log export](#audit-log-export)

---

## Alerts to Slack, Discord or your phone

The app sends each alert straight to a link you paste (a webhook). Nothing goes through a server of ours.

**1. Get a link**

- **Slack:** create an incoming webhook for your channel with
  [Slack's guide](https://api.slack.com/messaging/webhooks) and copy it (`https://hooks.slack.com/services/…`).
- **Discord:** in your server, **Server Settings > Integrations > Webhooks > New Webhook**, pick the channel,
  then **Copy Webhook URL**.
- **Phone push with ntfy:** install the free ntfy app (Android or iOS), tap **+** and subscribe to a topic
  with a long, hard-to-guess name such as `acc-7f3k9q-alerts` (anyone who knows the name can read it).
  Your link is `https://ntfy.sh/` plus that name.
- **Anything else** (Zapier, Make, n8n, your own server): any https address that takes a JSON POST of
  `{"source","agent_id","title","body","severity","ts"}`.

**2. Add it.** In *Settings > Pro > WEBHOOKS*, pick the kind (Slack, Discord, Ntfy or Json), paste the link,
click **Send test** and check the test arrives, then click **Add webhook**.

**3. Tune each webhook** in its row:

- the switch pauses it; the bin removes it;
- **Send from** sets the lowest severity it sends (warning by default);
- **Include details** adds the command or file path. It's off by default, so only the alert title leaves
  your computer.

Test from a terminal with `acc webhook-test URL --kind slack` (or `discord`, `ntfy`, `json`).

Alerts go out only while the app is running. Webhook links are saved in `config.json`; treat that file like
a password, because a webhook link lets anyone post to your channel.

## Protected files

Agents can't read or change your secrets, even if you click Approve by mistake. Out of the box this covers
`~/.ssh`, `~/.gnupg`, cloud credentials (AWS, Azure, Google Cloud, Kubernetes, Docker, GitHub CLI),
`~/.netrc`, `~/.git-credentials`, `.env` files (but not `.env.example`), `*.pem`, `*.p12`, private SSH keys,
and the app's own folder.

- A Claude Code tool call that names one is refused at once by the hook, with any gate and even when the
  app is closed.
- A request from any other agent is refused before it reaches you.
- Refusals show as blocked in the history and the audit log.

**Edit the list** in *Settings > Pro > PROTECTED FILES*: type a pattern (for example `~/work/secrets/*`) and
click **Protect**, or **Remove** one. **Restore defaults** brings back the starting list.

How patterns work:

- with `/` or `~`, it matches the full path (`~/.aws/credentials`);
- without, it matches the file name in any folder (`*.pem`);
- `!` makes an exception (`!.env.example`);
- `*` matches anything.

Shell commands are checked word by word, so `cat .env` is caught but a path built while the command runs is
not. Treat it as a guard rail, not a sandbox.

## Automatic actions

Instead of only alerting you, the app can act when an agent goes over budget or gets stuck.

In *Settings > Pro > AUTOMATIC ACTIONS*:

- **Budget:** the dollar limit is **Spend** in *Settings > Alerts*. Set a token limit here too. Then pick
  what happens **Past its budget**: `alert`, `pause` or `stop`.
- **Stuck:** set the minutes without progress before an agent counts as stuck, then pick
  **When an agent is stuck**: `alert`, `pause`, `stop` or `restart` (restart works for agents launched
  from the app).

A held agent's tool calls and approval requests are refused, and its process is paused or stopped when the
app can reach it. To let it go on, click **Let it continue** on its card, or Resume.

Claude Code reports its cost at the end of each turn, so it's held from its next tool call. The alerts
themselves are free; the actions are Pro.

## Deny rules and rule packs

In *Settings > Approvals*:

- **DENY RULES:** actions refused at once, without asking you, even when the gate is off or the app is
  closed. Example: `*git push --force*`. Type it and click **Add deny rule**. Deny rules beat allow rules.
- **RULE PACKS:** ready-made sets, one click each with **Add**:
  - Deny: Destructive commands, Piping downloads into a shell, Cloud and database teardown, Publishing.
  - Allow: Git (read only), Rust, Node and Python checks such as tests and builds.

Allow rules themselves are free.

## Diff in the approval

When Claude Code asks to edit or write a file, the approval card shows the lines it would add and remove,
with a few lines around them. You approve the change, not just a file name. Nothing to set up. The diff is
shown only, never saved to history.

## Daily digest

One message a day to your webhooks: what ran, what failed, approvals and what it cost. Quiet days send nothing.

1. Add at least one webhook (see [alerts](#alerts-to-slack-discord-or-your-phone)).
2. In *Settings > Pro > DAILY DIGEST*, tick **Send a summary of the day to my webhooks at** and pick the hour.
3. **Send today's digest now** sends one straight away, to check it.

If the app is closed at that hour, the digest goes out when it next opens later that day. Agent names and failure messages go
only to webhooks with **Include details** on. In a terminal, `acc digest` prints the summary and
`acc digest --send` posts it.

## Scheduled agents

Start a command at a set time, on chosen days, or every N minutes.

In *Settings > Pro > SCHEDULED AGENTS*, click **Add a schedule** and fill in:

- **Name** and **Command** (for example `claude -p "update the changelog"`);
- **Working directory** (optional);
- the time, as `HH:MM` in your local time;
- **Every** N minutes (0 means once a day at that time);
- the days (none ticked means every day);
- **Skip a run if the last one is still going**.

Click **Add schedule**. Each schedule has a switch to turn it off and **Remove**.

Runs go through the launch queue, so **Run at the same time** still applies. Times missed while the app was
closed are skipped, not caught up.

## Smarter queue

On *Run > Launch*, open **Queue options** before you click **Add to queue**:

- **Run after:** the name of another queued task. This one waits for it, and is skipped if that one fails.
- **Retries if it fails:** up to 10.
- **% CPU:** start only while the machine's CPU is below this (0 means any time).

Tasks that are ready go ahead of ones still waiting. *Run > Queue* says what each one waits for.

## File locks

One agent at a time per file. When Claude Code goes to edit a file another agent is changing, the hook refuses
the edit and tells it to work on something else for now.

In *Settings > Pro > FILE LOCKS*, turn it on and set how many quiet minutes before a lock lapses (10 by
default). A lock also ends when its agent finishes or is lost. The card lists the files held right now.

Agents other than Claude Code hold a file by reporting `file.changed`, or by asking `POST /api/v1/locks`
first (see the [event API](../protocol.md)).

## Undo points

Before each Claude Code prompt and each launch from the app, the files of the workspace are snapshotted,
untracked files included. If an agent makes a mess, roll back in one click.

1. In *Settings > Pro > UNDO POINTS*, turn on **Snapshot the files before each Claude Code prompt and each launch**.
2. The card lists the last few undo points for each agent's workspace.
3. Click **Roll back N files**, then **Roll back** to confirm.

What a rollback does:

- restores the files only. Your branches, staged changes and commits are left alone, and commits the agent
  made stay in history;
- takes its own undo point first, so a rollback can be undone too.

The workspace must be a git repository. The last 50 undo points are kept, as refs under `refs/acc/undo/`.
In a terminal: `acc undo list`, `acc undo show ID`, `acc undo rollback ID --yes`.

## Phone approvals (Telegram)

Answer approval requests from your phone through your own Telegram bot. The app checks the bot every few
seconds itself, so there's no server.

**1. Make a bot (2 minutes)**

1. In Telegram, open a chat with **@BotFather** (the official bot, with the blue tick).
2. Send `/newbot`, then a display name (for example "My agents"), then a username that ends in `bot`.
3. BotFather replies with a token like `123456789:ABC…`. Copy it. Anyone with this token controls the bot,
   so keep it private.

**2. Connect it**

1. In *Settings > Pro > PHONE APPROVALS*, turn on **Send approval requests to Telegram and answer them there**.
2. Paste the token into **Bot token**.
3. Click **Link my phone**. The app shows a six-digit code.
4. In Telegram, open a private chat with your new bot, press **Start**, and send it that code within 10 minutes.
5. The card shows **Phone linked**.

From then on, each request arrives in that chat with **Approve** and **Deny** buttons.

**Good to know**

- Only taps from the linked chat count. Each request can be answered once, and one that changed or expired
  can't be approved.
- High-risk requests stay at the computer unless you tick **Allow high-risk requests to be approved from the phone**.
- The request text goes to Telegram with keys and passwords taken out.
- **Unlink** disconnects the phone. Link again any time.
- It works only while the app is running and online.

## Session replay

*Activity > Replay* lists each agent's runs from the last 14 days, newest first. Pick one and step through it
with **Previous**, **Next** or the slider: each prompt, command, file change and approval, in order, with the
time since the run began. **Back to runs** returns to the list.

It reads the history the app already keeps, so nothing extra is recorded. In a terminal: `acc replay` lists
runs and `acc replay RUN` prints one (`--format json`, `--days N`).

## Remote machines over SSH

Watch and approve agents on your other Linux or macOS computers, over your own SSH. No server, no open port.

**Before you start**

- On this computer, `ssh` must be installed (it comes with Linux, macOS and Windows 10 and later).
- You must be able to sign in to the machine with an SSH key, without typing a password:
  `ssh devbox` should open a shell straight away. If it asks for a password, set up a key first
  (`ssh-keygen`, then `ssh-copy-id devbox`).
- Install `acc` on the remote machine (see [Install](install.md)).

**Set it up**

1. In *Settings > Pro > REMOTE MACHINES*, type the name you use after `ssh`: an alias from
   `~/.ssh/config` such as `devbox`, a host name, or `user@host`. Click **Add machine**.
2. Click **Set up**. The app makes a token for that machine and copies it over SSH.
3. On the remote machine, run `acc install-hooks` once.
4. The machine shows **Connected**.

Agents from that machine appear on the board with `@devbox` after their name, and their approvals pop up
here like any other.

**How it works and what it can do.** The app keeps an `ssh -R` connection open to each machine, so `acc`
there reaches this app at its usual address. Each machine's token can report its own agents and wait for your
answers, but it can't see this computer's agents, history or settings. Approvals are answered here.
Protected files and undo points on that machine follow its own settings.

Each machine has a switch to turn it off, **Set up again** for a new token, and **Remove**.

## Cost reports

What your agents spent by project, model, agent and day, and what this month is on pace to cost.

*Settings > Pro > COST REPORT* shows the last 7, 30 or 90 days. **Export cost report (CSV)** saves it like
the other [exports](exports.md). Claude Code sessions are split by model through the hook.

In a terminal: `acc report --days 30`, with `--format csv|json` and `--out FILE`.

## Audit log export

Every approval, denial, automatic approval, answer and control, with its risk level. Useful for a team lead,
a client or your own records.

- In the app: *Settings > Data > Audit log > Export* (CSV).
- In a terminal: `acc audit --since 30 --format csv --out audit.csv` (or `--format json`).
