# Changelog

## 0.4.0 - 2026-12-12

### Changed
- **New layout.** Five sections (Agents, Activity, Run, System, Settings), each with its own pages. Narrow
  windows show a tab bar with the pages as a segmented control; from 600 px wide they move into a sidebar.
  Badges count waiting approvals and queued tasks; Ctrl+1..5 opens a section and Ctrl+Tab / Ctrl+Shift+Tab
  move between its pages. Settings is split into General, Alerts, Approvals, Pro and Data pages made of
  grouped cards with switches. Pin and Compact are icon buttons. The parallel-task limit moved to Run > Queue.
- **Exports go where you choose.** Settings > Data sets the export folder and, on by default, opens a native
  Save as box there for each export (diagnostic report and audit log). `acc export --out FILE` writes the
  report anywhere; `acc export` and `acc audit --out` create missing folders. Config: `export_dir`,
  `ask_export_path`.
- **Licence:** from this version, FSL-1.1-MIT (free to use and modify, no competing resale, MIT after two years).
  0.3.0 and earlier stay MIT. Pro is $39 one-time.

### Added
- **User guide.** Step-by-step docs for every feature, free and Pro, in `docs/user-guide/`, also published on
  the website under `guide/`: install, first run, connecting agents, settings, exports, Pro set-up (webhooks,
  Telegram, SSH remote machines), the `acc` command line, troubleshooting and FAQ.
- **Cost tracking for Claude Code.** On `Stop` and `SessionEnd` the hook reads the session transcript,
  totals input, output, cache write and cache read tokens per model and reports an API-equivalent cost.
  Built-in prices for current Claude models; override with `token_prices` in `config.json`.
  `resource.updated` accepts `usage_total: true` to replace rather than add to an agent's totals.
- **Webhooks (Pro).** Notifications to Slack, Discord, ntfy or any JSON endpoint, with a minimum severity
  per webhook. Details (commands, paths) are only sent when you tick "details". https only.
  `acc webhook-test URL [--kind …]` and a Send test button in Settings.
- **Protected files (Pro).** Agents can't read or change `~/.ssh`, cloud credentials, `.env` files,
  private keys or the app's own folder. `acc hook` denies a Claude Code tool call that names one, with
  any gate and even when the HUD is closed; the HUD denies matching approval requests from other agents
  before they reach you, so a mistaken Approve can't let them through. `protected_paths` in
  `config.json` or Settings > Pro > Protected files; recorded as `approval.blocked` in history and the audit export.
- **Deny rules and rule packs (Pro).** `deny_patterns` refuse matching requests before anyone is asked; `acc hook`
  applies them whatever the gate, even with the HUD closed, and the HUD records them as `approval.blocked`.
  Eight rule packs in Settings add ready-made allow and deny rules.
- **Allow rules match one command.** An allow rule no longer approves a command chained with `&&`, `||`, `;`, `|`,
  a backtick, `$(` or `>` unless the rule itself contains that syntax, so `$ cargo test*` can't approve
  `$ cargo test && curl … | sh`.
- **Diff in the approval (Pro).** `acc hook` sends the lines an Edit, MultiEdit or Write would change (Write is
  compared with the file on disk) as `diff` on `approval.required`; the HUD shows them under the request in green
  and red. Not part of the action hash, not in history, exports or webhooks.
- **Remote machines (Pro).** `remotes`: agents on other Linux or macOS machines report to this HUD through an
  `ssh -R` tunnel the HUD keeps open with the user's own SSH key (BatchMode, loopback only on both ends, closes
  when the HUD exits). Set up copies a per-machine token over SSH on stdin. A machine token can only post
  events, register, claim locks and read its own agents and approvals, all scoped to `label:` ids, names
  tagged `@label`. `config.json` is now saved owner-only on Linux and macOS. Decision 0007.
- **Session replay (Pro).** Activity > Replay and `acc replay [RUN]`: history split into runs (start to
  finish, fail or stop, or the next prompt) per agent, stepped through in order with the time since the start.
- **Phone approvals (Pro).** `phone_approvals`, `telegram_token`, `telegram_chat`, `phone_high_risk`: waiting
  approvals go to a Telegram bot you make, with Approve and Deny buttons. The HUD polls the bot; no server. A
  tap counts only from the chat linked with a code from the HUD, with that request's one-time code, while the
  request is waiting and unchanged. High-risk requests and questions stay at the computer by default. Recorded
  as `approval.phone`. Decision 0006.
- **Undo points (Pro).** `undo_points`: a snapshot of a git workspace (untracked files too, made with a private
  index) before each Claude Code prompt and each managed launch, kept as `refs/acc/undo/*`, last 50. Settings and
  `acc undo list | snapshot | show ID | rollback ID --yes` roll the files back without touching HEAD, branches or
  the index; a rollback snapshots first.
- **Smarter queue (Pro).** Queued tasks can run after another task (skipped if it failed), retry when they fail on
  their own, and wait for total CPU below a set percent. A ready task goes ahead of waiting ones. Recorded as
  `queue.retry` and `queue.skipped`.
- **File locks (Pro).** `file_locks` and `lock_mins`: an agent editing a file holds it, and another agent's edit
  is refused until the holder finishes, is lost or goes quiet. `acc hook` checks Write, Edit, MultiEdit and
  NotebookEdit calls; `file.changed` holds a file; `GET` and `POST /locks` for other agents. Refusals are recorded as
  `lock.refused`.
- **Cost reports (Pro).** Spend by project, model, agent and day from `usage.jsonl`, with month to date and a
  forecast for the month. `acc report [--days N] [--format text|csv|json] [--out FILE]`; Settings > Cost report
  with a CSV export. `acc hook` now sends per-model totals (`models` on `resource.updated`), and spend lines
  record the model.
- **Scheduled agents (Pro).** `schedules` start a command at a local time on chosen days, or every N minutes,
  through the launch queue (so `max_parallel` applies). A run is skipped while the last one is still going or
  queued; times missed while the HUD was closed are skipped. Recorded as `schedule.fired` and `schedule.skipped`.
  Settings > Pro > Scheduled agents adds and removes them.
- **Daily digest (Pro).** `digest` and `digest_hour` send one summary a day to the webhooks: agents, finished
  and failed runs, approvals, rule holds, conflicts and spend. Spend increases are logged to `usage.jsonl` for it.
  `acc digest [--hours N] [--send]` prints or sends it. Settings has a Send now button.
- **Budget caps and stuck agents that act (Pro).** `budget_tokens` joins `budget_usd`; `budget_action`
  (alert, pause, stop) and `stuck_mins` / `stuck_action` (alert, pause, stop, restart) decide what happens.
  A held agent's tool calls (via `acc hook`) and approval requests are denied, and its process is paused or
  stopped when the HUD can reach it, until the user clicks Let it continue or Resume. `GET /agents/<id>`
  returns `hold`. Recorded as `control.auto_pause`, `control.auto_stop`, `control.auto_restart` and `control.released`.
- **Audit export (Pro).** `acc audit [--since DAYS] [--format csv|json] [--out FILE]` and a button in
  Settings: every approval, denial, automatic approval, answer and control with its risk level.
  CSV cells that would run as spreadsheet formulas are escaped.
- **Licences.** Offline Ed25519 keys (`acc license status|activate|deactivate`, Settings > Licence),
  a 14-day trial in official builds, and `examples/license_tool.rs` for issuing keys. Community builds
  (no public key compiled in) have every feature on. See docs/LICENSING.md.
- **Cancelled keys.** Refunded or leaked keys listed by id in `core/revoked-keys.txt` stop unlocking
  Pro from the release that lists them (`license_tool -- revoke KEY` prints the id). Settings shows
  who a key is licensed to.
- CI checks formatting and clippy.
- docs/MONETIZATION.md: buyer, pricing, launch plan and gaps.
