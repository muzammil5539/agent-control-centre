# Settings

Everything you change here is saved to `config.json` in your data folder. A broken `config.json` falls
back to the defaults, and the app tells you why. All the keys are listed under
[Configuration](../../README.md#configuration).

## General

**WINDOW**

- **Start hidden in the tray:** open from the tray icon or the hotkey instead.
- **Start when I log in.**
- **Opacity:** see-through window. Applies the next time the app starts and needs a compositing desktop.
- **Show / hide hotkey:** for example `ctrl+alt+KeyA`. Applies the next time the app starts.

**NOTIFICATIONS**

- **Show notifications from:** the lowest severity that pops up (info, warning or critical). Approvals and
  failures are always shown.

**SYSTEM** shows whether the tray icon and the hotkey are working. The hotkey works on X11 and Windows; on
Wayland it shows as unavailable, so use the tray.

## Alerts

**LIMITS PER AGENT**. You get a warning when one agent goes past a limit. 0 turns a limit off, and all
are off until you set them.

- **CPU:** percent of one core used by one agent process.
- **Memory:** in MB, used by one agent process.
- **Run time:** in minutes.
- **Spend:** in dollars, what one agent reports spending.

With Pro, you can also have the app pause or stop an agent at these points, not just warn you. See
[Automatic actions](pro-features.md#automatic-actions).

## Approvals

**CLAUDE CODE**

- **Ask before:** which Claude Code tool calls wait for your answer (`off`, `bash`, `mutating`, `all`).
  See [Connect your agents](connect-agents.md).
- **Wait for my answer:** how long, in seconds. After that Claude Code asks in its own terminal.

**ALLOWED WITHOUT ASKING**. Rules for actions you trust, approved at once. `*` matches anything, for
example `$ cargo test*`. Rules made with **Always allow this** show here too.

- High-risk actions are always asked, even when a rule matches.
- A rule doesn't approve a chained command (`&&`, `||`, `;`, `|`, `>`, a backtick or `$(`) unless the
  rule itself contains that syntax. So `$ cargo test*` can't approve `$ cargo test && curl … | sh`.

**DENY RULES** and **RULE PACKS** (Pro) are on this page too. See
[Deny rules and rule packs](pro-features.md#deny-rules-and-rule-packs).

## Pro

Your licence and the settings of every Pro feature. See [Pro and your licence](pro-licence.md) and
[Pro features](pro-features.md).

## Data

- **EXPORTS:** where exports are saved and the export buttons. See [Exports](exports.md).
- **HISTORY:** **Keep history for** (30 days by default) and **Remove finished agents after** (24 hours;
  0 keeps them on the board).

## Running a second copy

`ACC_ADDR`, `ACC_HOTKEY` and `ACC_DATA_DIR` override the settings file. To run a second, separate copy:

```sh
ACC_ADDR=127.0.0.1:7788 ACC_DATA_DIR=~/acc-test agent-control-centre
```
