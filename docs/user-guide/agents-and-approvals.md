# Agents and approvals

## The board (*Agents > Board*)

Each agent gets a card with its name, state, task, progress and how long ago it last reported.
Anything that needs you floats to the top, under **NEEDS YOUR DECISION**.

| State | Means |
|---|---|
| Running | Working and reporting. |
| Waiting | Paused by itself, or waiting on something. |
| Needs you | Asked for an approval or an answer. |
| Failed / lost | Failed, or stopped reporting ("lost contact"). |

On each card you can:

- open **History** to see that agent's tool calls, file changes and approvals;
- see **Output** for agents launched from the app, with the full log;
- **Pause**, **Resume** or **Stop** it (Stop asks for a second click: **Confirm stop**);
- **Restart** a finished agent you launched, or **Remove** it from the board;
- **Mute** it, so it stops sending notifications. Muted agents still alert you for approvals and failures.

**Pause all** and **Resume all** act on every agent at once. **Clear finished** tidies the board.

Pause and Resume work for agents launched from the app and for reporting agents that send their `pid`.
On Linux they really freeze the whole process group. On Windows, only Stop works for now.
Quitting the app stops the agents it launched.

The board is kept across restarts. An agent that was mid-run is marked "lost contact" until it reports again.

## Answering a request (*Agents > Approvals*)

When an agent asks before acting, you see:

- the **exact command or file** it wants to touch;
- a **risk level** (low, medium or high);
- when the request **expires**.

![An approval with its risk level](../approval.png)

Click **Approve** or **Deny**. Your answer is tied to that one request, so it can't be reused or flipped.
A request you don't answer expires. It is never approved by a timeout.

**Always allow this** approves and adds a rule, so the same exact action doesn't ask again. It's only
offered for low and medium risk actions, never high. Manage these rules in *Settings > Approvals*.

If an agent asked a question with choices (`acc ask --options`), you see a button per choice instead.

Past answers are listed under **DECISIONS**: approved, denied, allowed by rule, answered or expired.
With Pro, requests stopped by a protected file or a deny rule show there as blocked.

## How risk is judged

The risk level comes from the action text:

- **High:** things that are hard to undo, such as `rm -rf`, `sudo`, `--force`, `git push -f`,
  `git reset --hard`, `drop table`, piping a download into `sh` or `bash`, `shutdown`.
- **Medium:** things like `rm`, `mv`, `git push`, `chmod`, `kill`, `publish`.
- **Low:** everything else.

It's a quick check of the words, not a guarantee. Read what you approve.

## Notifications

You get a native desktop notification when an agent needs approval, finishes or fails. Approvals and
failures always get through, even when you snooze or mute. See
[Activity, alerts and system](activity-and-system.md) to tune them.

Next: [Launch and queue](launch-and-queue.md).
