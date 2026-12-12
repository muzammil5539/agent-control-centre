# First run and the layout

## What happens the first time

1. The window opens. It starts empty: "No agents yet".
2. It creates its data folder, with a private token that agents use to talk to it:
   - Linux: `~/.local/share/agent-control-centre/`
   - Windows: `%APPDATA%\agent-control-centre\`
3. Official builds start a **14-day Pro trial**. *Settings > Pro* shows "Pro trial: N days left". When it
   ends, the app keeps working on the Free plan. See [Pro and your licence](pro-licence.md).
4. The app listens on `127.0.0.1:7777`, only on this computer. Nothing outside can reach it.

The quickest way to see it work is to connect Claude Code:

```sh
acc install-hooks
```

Then start a Claude Code session in any folder. It shows up on the board, and the first time it wants to
run a command or edit a file, an approval pops up. More in [Connect your agents](connect-agents.md).

## The five sections

The app has five sections. Each has a few pages.

| Section | Pages | What's there |
|---|---|---|
| **Agents** | Board, Approvals | Every agent and its state; requests waiting for you and past decisions |
| **Activity** | Feed, Alerts, Replay | Everything that happened; your notification history; step-by-step replay (Pro) |
| **Run** | Launch, Queue | Start a command as an agent; queued tasks and how many run at once |
| **System** | Resources, Workspaces | CPU, memory, tokens and cost; which agents share a folder |
| **Settings** | General, Alerts, Approvals, Pro, Data | All options, grouped in cards |

A narrow window shows the sections as a tab bar at the top, with the pages under it. From 600 pixels wide
they move into a sidebar on the left. Small badges count waiting approvals and queued tasks.

![The board in a wide window, with the sidebar](../wide.png)

**Keyboard:**

- **Ctrl+1** to **Ctrl+5** open a section.
- **Ctrl+Tab** and **Ctrl+Shift+Tab** move between the pages of a section.
- **Ctrl+Alt+A** shows or hides the window from anywhere (change it in *Settings > General*).

## The top bar

- The machine's CPU and memory use.
- **Pin** keeps the window above other windows.
- **Compact** shrinks the window to four counters (running, waiting, needs you, failed or lost) and the
  next request waiting for you. Click **Expand** to go back.

## The tray

Closing the window hides it to the system tray. Agents, notifications and approvals keep working.
The tray menu has Show/Hide, Pin on top and Quit. On Linux the tray icon turns amber while an approval
is waiting.

If your desktop has no tray, closing the window quits the app, and *Settings > General* says so.

## Start with your computer

*Settings > General > Start when I log in* starts the app when you log in. Pair it with
*Start hidden in the tray* so it waits quietly until an agent needs you.

Next: [Connect your agents](connect-agents.md).
