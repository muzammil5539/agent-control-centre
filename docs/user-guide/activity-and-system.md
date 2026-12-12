# Activity, alerts and system

## Feed (*Activity > Feed*)

Everything every agent did, newest first, kept across restarts (30 days by default). Filter by:

- agent;
- kind: approvals, errors and alerts, tools and files, or lifecycle;
- severity;
- time: last hour, last 24 hours, and so on;
- workspace;
- any text, with **Search activity**.

![The activity feed with filters](../activity.png)

## Alerts (*Activity > Alerts*)

Every notification the app has shown you, with its severity (info, warning or critical).

- **Snooze 30 min** or **Snooze 2 h** to keep quiet for a while. **Resume alerts** ends it early.
- Snooze and mute never hide approvals or failures.

To get alerts outside the app (Slack, Discord, your phone), see
[Alerts to Slack, Discord or your phone](pro-features.md#alerts-to-slack-discord-or-your-phone).

## Replay (*Activity > Replay*, Pro)

Step through what an agent did in one run. See [Session replay](pro-features.md#session-replay).

## Resources (*System > Resources*)

- **THIS MACHINE:** CPU and memory.
- **AGENT PROCESSES, BUSIEST FIRST:** each agent process with its CPU and memory.
- **REPORTED USAGE, MOST EXPENSIVE FIRST:** tokens and cost per agent, the total, and your budget if you set one.

Claude Code sessions report tokens and cost by themselves through the hooks. Prices come from a built-in
table of Claude models. You can change them with `token_prices` in `config.json`.
The cost shown is what the same tokens would cost on the API, which is useful even on a subscription plan.

## Workspaces (*System > Workspaces*)

Each folder your agents work in, with:

- how many agents are active there;
- its git branch and number of uncommitted changes;
- **SAME FILE CHANGED BY TWO AGENTS**, when two agents edit one file. You also get a warning alert.

Claude Code hooks and launched agents report their folder by themselves. With Pro,
[file locks](pro-features.md#file-locks) stop that from happening in the first place.

## What sends an alert

| Severity | When |
|---|---|
| critical | An agent needs your decision, or fails |
| warning | An agent goes over budget, fails 3 times in a row, stops responding, runs longer than your limit, says it needs attention, or uses more CPU or memory than your limit; two agents change the same file; a queued task can't start |
| info | An agent finishes |

Set the limits in *Settings > Alerts*. See [Settings](settings.md).

Next: [Settings](settings.md).
