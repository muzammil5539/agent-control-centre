# Launch and queue

You can start any command from the app and watch it like any other agent.

## Start an agent (*Run > Launch*)

1. Under **NEW AGENT**, give it a **Name** (for example "Nightly research").
2. Type the **Command**, for example `claude -p "fix the failing tests"` or `python agent.py --task refactor`.
3. Optionally set a **Working directory**. Empty means the folder the app was started from.
4. Click **Start agent** to run it now, or **Add to queue** to run it when a slot is free.

The command runs in your shell. Its output streams into the agent's card. Inside the command,
`$ACC_AGENT_ID` holds its id, so it can report progress or ask before risky steps:

```sh
acc emit agent.progress $ACC_AGENT_ID --progress 40 --task "Running tests"
acc ask $ACC_AGENT_ID --detail "git push origin main"
```

## The queue (*Run > Queue*)

Queued tasks start in order as slots free up. **Run at the same time** sets how many queued tasks run at
once (2 by default). The page shows how many slots are in use, and **Remove** takes a task out of the queue.

With Pro, the Launch page also has **Queue options**: run a task after another one, retry if it fails, and
wait for an idle CPU. See [Smarter queue](pro-features.md#smarter-queue).

## Watching a command you start yourself

If you'd rather start it in your own terminal:

```sh
acc run --name "Codex" -- codex
```

Next: [Activity, alerts and system](activity-and-system.md).
