# Agent Control Centre

A **native desktop app** (Rust + egui, no browser or web view) that keeps every AI
agent on your machine visible in one small always-on-top window. See what each
agent is doing, get a native notification when one needs approval, finishes or
fails, and **launch, pause, resume and stop** agents from one place.
Runs on **Linux** and **Windows**.

![walkthrough](docs/demo.gif)

| Approvals with risk level and questions | The agent board | Per-agent history |
|---|---|---|
| ![](docs/approval.png) | ![](docs/screenshot.png) | ![](docs/history.png) |

| Activity feed with filters | Notification history | Workspaces and conflicts |
|---|---|---|
| ![](docs/activity.png) | ![](docs/alerts.png) | ![](docs/workspaces.png) |

On a wider window the sections move into a sidebar:

![](docs/wide.png)

Compact mode, and an agent launched from the HUD with its output:

![](docs/compact.png)

![](docs/managed-agent.png)

**New here?** The [user guide](docs/user-guide/README.md) walks through install, set-up and every feature, free and Pro.

## What it does

- **A harness over your coding agents.** Agents ask the HUD for permission and wait for *your* answer:
  the HUD shows the **exact command/file** and Approve / Deny, with an expiry countdown. Answers are
  bound to that one request (can't be replayed or flipped) and **an unanswered request expires, it is never
  auto-approved**. See [Answering your coding agent's prompts](#answering-your-coding-agents-prompts).
- **Questions too.** An agent can offer choices (`acc ask … --options "a|b|c"`) and gets back the one you pick.
  Each request shows a **risk level**; "Always allow this" stops repeat prompts for low and medium risk
  actions, never for high risk ones.
- **Activity history for every agent**, persisted across restarts: each agent card has an expandable
  History (tool calls, approvals asked / granted / denied / expired), plus an Activity feed you can filter by
  agent, kind, severity, time, workspace and text. The agent list itself is restored after a restart, with
  anything that was mid-run marked "lost contact" until it reports again.
- **Live agent board**: status, task, progress, heartbeat age. Anything needing you floats to the top.
- **Five sections, each with its own pages**: *Agents* (Board, Approvals), *Activity* (Feed, Alerts),
  *Run* (Launch, Queue), *System* (Resources, Workspaces) and *Settings* (General, Alerts, Approvals, Pro,
  Data). A narrow window shows them as a tab bar with the pages underneath; from 600 px wide they move into a
  sidebar. Badges count waiting approvals and queued tasks. **Ctrl+1** to **Ctrl+5** open a section,
  **Ctrl+Tab** / **Ctrl+Shift+Tab** move between its pages.
- **System tray + global hotkey.** The HUD lives in your tray: closing the window hides it (agents,
  notifications and approvals keep working), **Ctrl+Alt+A** shows/hides it from anywhere (change it in
  Settings or with `ACC_HOTKEY`), the tray menu has Show/Hide, Pin on top and Quit,
  and on Linux the tray icon turns amber with a tooltip while approvals are waiting.
- **Native notifications** with severity (info / warning / critical), a notification history (*Activity > Alerts*),
  snooze, per-agent mute and a minimum severity. Approvals and failures always get through.
- **Compact mode**: one click shrinks the window to the four counters and the request that is waiting.
- **Workspaces and resources**: which agents share a directory, its git branch and uncommitted files,
  an alert when two agents change the same file, machine CPU / RAM, and tokens and cost that agents report.
- **Launch agents** from *Run > Launch* (any shell command), or queue them (*Run > Queue*) to run a few at a
  time. Output streams into the card, with a full scrollable log, and finished agents can be restarted;
  the child can report progress via `acc emit ... $ACC_AGENT_ID` or gate actions with `acc ask`.
- **Pause / Resume / Stop** managed agents and reporting agents that supply a `pid` (Linux: real
  SIGSTOP/SIGCONT on the whole process group; Windows: Stop only). Pause shows "pausing…" until the OS
  confirms it, Stop asks for a second click, and *Pause all* / *Resume all* act on everything at once.
  Quitting the HUD (or killing it) stops the agents it launched.
- **What your agents cost.** With the Claude Code hooks installed, each session's token use is read from its
  transcript when it stops and priced per model (input, output, cache writes and reads), so every card shows
  tokens and an API-equivalent cost. Prices are editable (`token_prices`); any agent can also report its own.
- **Alerts that reach you away from the desk** *(Pro)*. Notifications go to Slack, Discord, ntfy (push to your
  phone) or any JSON endpoint, filtered by severity. Commands and paths stay on your machine unless you tick
  "details" for that webhook. `acc webhook-test URL` checks one. Set-up steps are in
  [Alerts on your phone, Slack or Discord](#alerts-on-your-phone-slack-or-discord-pro).
- **Protected files** *(Pro)*. Agents can't read or change `~/.ssh`, cloud credentials, `.env` files, private
  keys or this app's own folder, even if you click Approve by mistake. A Claude Code tool call that names one is
  denied at once by `acc hook` (with any gate, even when the HUD is closed), and an approval request from any other
  agent is denied before it reaches you. Shell commands are checked word by word, so `cat .env` is caught but a
  path built at run time is not: treat it as a guard rail, not a sandbox. Edit the list in Settings > Pro > Protected files.
- **Budget caps and stuck agents that act** *(Pro)*. Past a dollar or token budget, or after a set number of
  minutes with no progress, an agent can be paused, stopped or (for agents you launched) restarted, not just
  alerted on. A held agent's tool calls and approval requests are denied, and its process is paused or stopped when
  the HUD can reach it, until you click **Let it continue** on its card or Resume. Claude Code reports cost at the
  end of each turn, so it is held from its next tool call. The alerts themselves are free.
- **Rules that answer for you** *(Pro)*. Deny rules refuse matching requests at once, without asking you, even when
  the gate is off or the HUD is closed, and win over allow rules. Rule packs add ready-made sets in one click:
  destructive commands, piping downloads into a shell, cloud and database teardown, publishing (deny), and
  read-only git, Rust, Node and Python checks (allow). Allow rules stay free.
- **Diff in the approval** *(Pro)*. When Claude Code asks to edit or write a file, the approval shows the lines it
  would add and remove, with a few lines around them, so you approve the change and not just a file name. The
  diff is shown only, never saved to history.
- **Daily digest** *(Pro)*. Once a day, at an hour you pick, one message to your webhooks with what ran, what
  failed, approvals and what it cost. Quiet days send nothing. Agent names and failure messages go only to webhooks
  with details on. `acc digest` prints the same summary in a terminal (`--send` posts it).
- **Scheduled agents** *(Pro)*. Start a command at a set time, on the days you pick, or every N minutes, from
  Settings > Pro > Scheduled agents. Runs go through the launch queue, so `max_parallel` still applies, and a run is
  skipped while the last one is still going. Times missed while the HUD was closed are skipped, not caught up.
- **Session replay** *(Pro)*. Activity > Replay lists each agent's runs from the last 14 days. Pick one and step
  through it with Previous, Next or the slider: each prompt, command, file change and approval in order, with
  the time since the run began. `acc replay` lists runs in a terminal and `acc replay RUN` prints one
  (`--format json`, `--days N`). It reads the history the HUD already keeps, so nothing extra is recorded.
- **Phone approvals** *(Pro)*. Answer approval requests from Telegram. Make a bot with @BotFather, paste its
  token in Settings > Pro > Phone approvals, press Link my phone and send the code it shows to your bot. Each
  request then arrives in that chat with Approve and Deny. The HUD checks the bot every few seconds itself, so
  there's no server. Only taps from the linked chat count, a request can be answered once, and one that changed
  or expired can't be approved. High-risk requests stay at the computer unless you turn on `phone_high_risk`.
  The request text goes to Telegram with keys and passwords taken out.
- **Remote machines** *(Pro)*. Watch and approve agents on your other Linux or macOS computers over your own
  SSH. Add the machine in Settings > Pro > Remote machines with the name you use after `ssh` (an alias from
  `~/.ssh/config`, `host` or `user@host`), press Set up, then run `acc install-hooks` on that machine once. The
  HUD keeps `ssh -R` open to each machine with your SSH key, so `acc` there reaches this HUD at its usual address;
  no server, no open port. Agents from a machine show with `@name` after them. Each machine gets its own token,
  which can report its own agents and wait for your answers but can't see this computer's agents, history or
  settings, and approvals are still answered here. Protected files and undo points on that machine follow its
  own settings.
- **Undo points** *(Pro)*. With `undo_points` on, the files of a git workspace are snapshotted before each
  Claude Code prompt and each launch from the HUD, untracked files included. Settings > Pro > Undo points lists the last few for each
  agent's workspace with a Roll back button, and `acc undo list` / `acc undo rollback ID --yes` do the same in a
  terminal. A rollback restores the files only: your branches, index and commits are left alone, commits the agent
  made stay in history, and the rollback takes its own snapshot first so it can be undone. The last 50 are kept,
  as refs under `refs/acc/undo/`.
- **Smarter queue** *(Pro)*. Queue options on the Launch tab: run a task after another one (it's skipped if that one
  fails), retry a task that fails on its own up to 10 times, and start a task only while the CPU is below a
  percent you pick. Tasks that are ready go ahead of ones still waiting; the Tasks tab says what each one waits for.
- **File locks** *(Pro)*. One agent at a time per file. When Claude Code goes to edit a file another agent is
  changing, the hook refuses the edit and tells it to work on something else for now. A lock lapses when its agent
  finishes, is lost, or leaves the file alone for `lock_mins`. Other agents hold a file by reporting `file.changed`
  or asking `POST /locks`.
- **Cost reports** *(Pro)*. What your agents spent by project, model, agent and day, and what this month is on
  pace to cost. Settings > Pro > Cost report shows the last 7, 30 or 90 days; its CSV export saves to your export
  folder or a Save as box, like the other exports; `acc report --days 30` prints it in a
  terminal (`--format csv|json`, `--out FILE`). Claude Code sessions are split by model through the hook.
- **Audit log export** *(Pro)*. Every approval, denial, automatic approval, answer and control as CSV or JSON with
  its risk level: `acc audit --since 30 --format csv --out audit.csv`, or one button in *Settings > Data*.
- **Exports go where you choose.** *Settings > Data* has the export folder (pick it with the folder button or
  type one) and, on by default, *Ask where to save each time*, which opens your system's Save as box in that
  folder. Turn it off to save straight to the folder. From a terminal: `acc export --out report.json` and
  `acc audit --out audit.csv` (missing folders are created).

  ![Settings > Data](docs/settings-data.png)
- **Auto-detect** agent CLIs already running (Claude Code, Codex, Gemini CLI, Aider, OpenCode, Goose,
  Cursor Agent, LangGraph, CrewAI) with CPU/memory, and control them too. Best-effort name matching.

## Answering your coding agent's prompts

The HUD can answer a prompt only when the agent hands the decision to it. Two real integrations:

**1. Claude Code (hooks).** Run `acc install-hooks` (add `--gate off` to only watch, `--uninstall` to remove).
It merges the entries into `~/.claude/settings.json`, leaves your other hooks alone and writes a backup first.
The same entries are in `integrations/claude-code-hooks.json` if you prefer to paste them. `PreToolUse` runs `acc hook --gate mutating`: for `Bash`, `Write`, `Edit`,
`MultiEdit` and `NotebookEdit` calls the hook blocks, the HUD pops the approval, and your click is
returned to Claude Code as `allow` / `deny`. If you don't answer in time the hook returns nothing and
Claude Code shows its own normal prompt. Gate modes: `--gate off|bash|mutating|all`.
Use `integrations/claude-code-hooks-observe-only.json` to just watch. Every session, prompt and tool
call lands in the agent's history either way.

**2. Anything else (`acc ask`).** Wrap any risky step in your own agent or script:

```sh
acc ask my-agent --name "Deploy bot" --detail "kubectl delete ns staging" --timeout 120 && kubectl delete ns staging
# exit 0 = approved, 1 = denied, 2 = unanswered/expired/HUD not running (treat as NO)
```

**3. Any other agent CLI (`acc run`).** `acc run --name "Codex" -- codex` runs the command as usual and
reports it to the HUD: started, still alive, finished or failed with its exit code. No per-tool detail,
because that needs a hook from the tool itself.

Limits: popups that an IDE or agent draws itself (VS Code, Cursor, Codex, ...) cannot be answered from
outside unless that tool exposes a hook or API for it. The HUD never clicks other apps' windows.

## Alerts on your phone, Slack or Discord (Pro)

You connect your own Slack, Discord or phone. Nothing goes through a server of ours: the HUD sends each
alert straight to the link you paste.

**1. Get a link**

- **Slack:** create an incoming webhook for the channel you want, following
  [Slack's guide](https://api.slack.com/messaging/webhooks), and copy its link (`https://hooks.slack.com/services/…`).
- **Discord:** in your server, open **Server Settings > Integrations > Webhooks**, click **New Webhook**, pick
  the channel, then **Copy Webhook URL** (`https://discord.com/api/webhooks/…`).
- **Phone push (ntfy):** install the free ntfy app (Android or iOS), tap **+** and subscribe to a topic. Pick a
  long, hard-to-guess name such as `acc-7f3k9q-alerts`, because anyone who knows the name can read it. Your link
  is `https://ntfy.sh/` plus the name.
- **Anything else** (Zapier, Make, n8n, your own server): any https address that accepts a JSON POST of
  `{"source","agent_id","title","body","severity","ts"}`.

**2. Add it in the HUD.** Open **Settings > Pro** and find **WEBHOOKS**. Pick the kind
(Slack, Discord, Ntfy or Json), paste the link, click **Send test** and check that the test alert arrives,
then click **Add webhook**. Addresses must start with `https://` (plain `http://` only to this computer).

Each webhook you add gets a row where you can:

- switch it off to pause it, or click the bin icon to remove it;
- choose the lowest severity it sends: `info`, `warning` (the default) or `critical`;
- tick **Include details** to include the action text. It is off by default, so commands and file paths stay on your
  computer and only the alert's title is sent.

**3. Test from a terminal** (optional). `acc webhook-test URL --kind slack` (or `discord`, `ntfy`, `json`;
default `json`) sends the same sample alert and prints `delivered` or the error.

**What sends an alert**

| Severity | When |
|---|---|
| `critical` | An agent needs your decision (approval), or an agent fails |
| `warning` | An agent is over budget, keeps failing (3 errors in a row), stops responding, runs longer than your limit, or reports that it needs attention; two agents change the same file; an agent process uses more CPU or memory than your limit; a queued task can't start |
| `info` | An agent finishes |

Set the budget, run-time, CPU and memory limits in **Settings > Alerts** (0 turns a limit off); each is off until
you set it. An alert that your notification settings keep quiet (below *Show notifications from*, snoozed, or
a muted agent) is not sent either; critical ones always are.

Good to know:

- Alerts go out only while the HUD is running.
- Real alerts need Pro (the trial counts). Without it the settings stay, the HUD shows "Webhooks are paused
  until a Pro licence is active", and **Send test** and `acc webhook-test` still work so you can set things up.
- Webhooks are stored in `config.json` (the `webhooks` key, see [Configuration](#configuration)). Treat that
  file like a password, because a Slack or Discord webhook link lets anyone post to that channel.

## Free and Pro

Everything above is free except the items marked *Pro*:

| Pro feature | What it does |
|---|---|
| Alerts | Slack, Discord, ntfy (phone push) or any JSON endpoint |
| Protected files | Agents can't touch secrets and keys, even after a mistaken Approve |
| Automatic actions | Pause, stop or restart an agent past its budget or when it looks stuck |
| Deny rules and rule packs | Refuse dangerous commands before anyone is asked; ready-made sets |
| Diff in the approval | See the lines a file edit changes before you approve it |
| Daily digest | One summary a day to Slack, Discord or your phone |
| Scheduled agents | Start commands at set times or every N minutes |
| Smarter queue | Run after another task, retry on failure, wait for an idle CPU |
| File locks | Two agents can't edit the same file at once |
| Undo points | Snapshot a workspace before an agent runs, roll back in one click |
| Phone approvals | Approve or deny from Telegram, no server needed |
| Session replay | Step through what an agent did in a run |
| Remote machines | Agents on your other computers, over your own SSH |
| Cost reports | Spend by project, model and day, with a month forecast |
| Audit log export | Every decision as CSV or JSON |

Official release builds include a 14-day Pro trial; after it, the app keeps working on the Free plan.
A licence key (`acc license activate ACC1-…` or Settings > Pro) is checked offline: nothing phones home.
Building from source gives the community edition with every feature on. See [docs/LICENSING.md](docs/LICENSING.md).

![Pro settings](docs/settings-pro.png)

## Install

Grab the archive for your OS from [Releases](../../releases) and run `agent-control-centre`
(`.exe` on Windows). Put `acc` (the small CLI) on your `PATH` if you want hooks/scripts.
On Debian or Ubuntu, `sudo apt install ./agent-control-centre_<version>_amd64.deb` installs both.

Windows shows a SmartScreen warning the first time, because the app is not code-signed yet.
Click **More info**, then **Run anyway**. Each release lists SHA256 checksums in `SHA256SUMS.txt`
if you want to check the download first.

Or build:

```sh
cargo build --release     # binaries in target/release: agent-control-centre, acc
cargo run --release       # opens the HUD; `cargo run --release --bin acc -- <command>` runs the CLI
cargo test --workspace    # unit tests plus an end-to-end test with three real agent processes
packaging/build-deb.sh    # optional: dist/agent-control-centre_<version>_amd64.deb
```

## Event API (`127.0.0.1:7777`, local only)

```sh
acc emit agent.started my-agent --name "My Agent" --task "Refactoring auth" --progress 10
# or plain HTTP from any language (the token is created by the HUD, see docs/protocol.md):
curl -X POST localhost:7777/api/v1/event -H "Authorization: Bearer $(cat "$(acc token)")" \
  -d '{"event":"agent.progress","agent_id":"my-agent","progress":40,"pid":1234,"ttl":120}'
```

Full reference: [docs/protocol.md](docs/protocol.md). Adapters: [Python](examples/python_agent.py),
[Node](examples/node_agent.mjs), [Rust](core/examples/rust_agent.rs).

| `event` | Effect |
|---|---|
| `agent.started` / `agent.progress` | running, updates task/progress/message |
| `agent.waiting` | waiting |
| `approval.required` | Approval card + notification; use `approval_id` + `detail`, poll `GET /approvals/<id>` |
| `agent.completed` / `agent.failed` | done / failed + notification |
| `agent.heartbeat` | refresh liveness (every event does) |
| `tool.*`, `file.changed`, `resource.updated`, `checkpoint.created` | tool calls, file changes (conflict detection), tokens and cost, checkpoints |

Optional fields: `name`, `task`, `message`, `progress` (0-100), `pid` (enables Pause/Stop),
`ttl` (seconds of silence before the agent is flagged **lost**, default 30), `notify` (force a notification),
and for approvals `approval_id` (unique per request), `detail` (the exact action) and `expires_in` (seconds, default 300).
Optional envelope: `protocol_version` (must be 1) and `event_id` (a repeated id is ignored, so retries are safe).
Read back: `GET /agents`, `GET /agents/<id>`, `GET /approvals` (pending) and
`GET /approvals/<id>` → `{"status": "pending|approved|denied|expired"}`. Only the HUD user can resolve an approval.

## Configuration

Everything is optional. Settings you change in *Settings* are written to `config.json` in the data
directory (`~/.local/share/agent-control-centre/` on Linux, `%APPDATA%\agent-control-centre\` on Windows),
next to the token, history, notification history, agent list, window state and `acc.log` (structured,
one JSON object per line). A broken `config.json` falls back to defaults and the HUD says why.

| Key | Default | Meaning |
|---|---|---|
| `addr` | `127.0.0.1:7777` | Listen address. Loopback only; anything else is refused. |
| `hotkey` | `ctrl+alt+KeyA` | Show / hide. |
| `gate`, `gate_timeout` | `off`, `120` | Default for `acc hook` when no `--gate` is given. |
| `start_hidden`, `compact`, `opacity` | `false`, `false`, `1.0` | Window behaviour. Opacity needs a compositing desktop. |
| `min_severity`, `muted_agents`, `snooze_until` | `info`, `[]`, `0` | Notification preferences. Critical is always shown. |
| `retention_days`, `stale_hours` | `30`, `24` | History kept; hours before finished agents leave the board. |
| `cpu_alert`, `mem_alert_mb`, `runaway_mins`, `budget_usd` | `0` (off) | Alert thresholds. |
| `budget_tokens` | `0` (off) | Alert when an agent uses more tokens (input + output) than this. |
| `budget_action` | `alert` | `alert`, `pause` or `stop` once an agent is past `budget_usd` or `budget_tokens`. Pause and stop need Pro. |
| `digest`, `digest_hour` | `false`, `18` | Pro: send a daily summary to your webhooks at or after this local hour. |
| `stuck_mins`, `stuck_action` | `0` (off), `alert` | Minutes without progress before a running agent counts as stuck, and then `alert`, `pause`, `stop` or `restart` (agents launched from the HUD). All but `alert` need Pro. |
| `allow_patterns` | `[]` | Actions approved without asking (`*` wildcard). Never high-risk ones, and never a command chained with `&&`, `;`, `\|` or `>` unless the rule spells that out. |
| `deny_patterns` | `[]` | Pro: actions refused before anyone is asked (`*` wildcard), whatever the gate. Win over allow rules. |
| `phone_approvals`, `telegram_token`, `telegram_chat`, `phone_high_risk` | `false`, `""`, `0`, `false` | Pro: send approval requests to your own Telegram bot and answer them there. The chat is set by the link code; high-risk requests stay at the computer unless `phone_high_risk` is on. |
| `remotes` | `[]` | Pro: other machines whose agents report here, each `{"host", "token", "enabled"}`. Add them in Settings > Pro > Remote machines; Set up makes the token and copies it over SSH. |
| `undo_points` | `false` | Pro: snapshot a git workspace before each Claude Code prompt and each launch, so its files can be rolled back. |
| `file_locks`, `lock_mins` | `false`, `10` | Pro: refuse an agent's edit to a file another agent is changing; a lock lapses after this many quiet minutes. |
| `protected_paths` | secrets and keys (see Settings > Pro) | Paths agents may never read or change. A pattern with `/` or `~` matches the full path, one without matches the file name in any folder, `!` makes an exception, `*` matches anything. Empty = off (the app's own folder stays protected). Pro. |
| `require_registration` | `false` | Only accept agents that called `POST /register`. |
| `schedules` | `[]` | Pro: commands to start at set times. Each has `name`, `cmd`, `dir`, `time` (`"HH:MM"`, local), `every_mins` (0 = once a day at `time`), `days` (0 = Monday … 6 = Sunday, empty = every day), `skip_if_running` and `enabled`. |
| `rate_limit`, `max_parallel` | `300`, `2` | API requests per second; queued launches running at once. |
| `export_dir`, `ask_export_path` | `""`, `true` | Export folder (empty: `exports` in the data directory) and whether a Save as box opens there for each export. |
| `token_prices` | `{}` | Per-model prices in USD per million tokens, overriding the built-in table: `{"claude-opus-5-5": {"input": 4, "output": 20, "cache_write": 5, "cache_read": 0.2}}`. Longest matching prefix wins. |
| `webhooks` | `[]` | `[{"url": "https://ntfy.sh/my-topic", "kind": "ntfy", "min_severity": "warning", "include_details": false, "enabled": true}]`. Kinds: `slack`, `discord`, `ntfy`, `json`. https only (http only to localhost). Pro. |

`ACC_ADDR`, `ACC_HOTKEY` and `ACC_DATA_DIR` override the file, which is how you run a second instance.

## Notes and limits

- The port is bound to `127.0.0.1` only, and every route except `/api/v1/health` needs the bearer token the HUD writes to
  your data directory (owner-readable). Don't expose the port.
  The API reports state; it never starts processes. Only you can, from the Launch tab.
- Tray: Linux needs a StatusNotifier host (KDE, Cinnamon, XFCE and others have one; GNOME needs the AppIndicator
  extension). If there is no tray, closing the window quits instead of hiding, and *Settings > General* says so.
- Global hotkey: X11 and Windows only. On Wayland it is reported as unavailable (use the tray).
  Windows tray tooltip/icon do not change for pending approvals yet.
- Detection is name-based and can miss or mislabel unusual setups.
- Not yet: WebSocket push (poll `/history?after=`), SQLite, macOS. Full list: [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md).
- Anything running as *you* can read the token, so it protects against other users and web pages, not against your own processes.
- History, notifications, launched-agent output, the log and exports are scrubbed of obvious credentials (heuristic, not a guarantee).
- The Windows build is cross-compiled; it has had less hands-on testing than Linux.

Design system: dark slate + green accent, Fira Sans / Fira Code (SIL OFL), chosen with the ui-ux-pro-max skill.
Licensed under [FSL-1.1-MIT](LICENSE.md) from 0.4.0: free to use and modify, not to resell as a competing product, and each version becomes MIT two years after release. 0.3.0 and earlier stay [MIT](LICENSE-MIT).
