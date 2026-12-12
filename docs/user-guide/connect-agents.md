# Connect your agents

The app only sees an agent that reports to it. There are four ways, from least to most work.

## 1. Claude Code: install the hooks (recommended)

```sh
acc install-hooks
```

This adds entries to `~/.claude/settings.json`. It keeps your other hooks and writes a backup first.
From then on, every Claude Code session:

- appears on the board with its prompt, tool calls and file changes;
- asks the app before running a command or changing a file, and waits for your Approve or Deny;
- reports its token use and an API-equivalent cost when it stops.

**Choose what needs your answer** with `--gate` (or later in *Settings > Approvals > Ask before*):

| Gate | What waits for you |
|---|---|
| `off` | Nothing. The app only watches. |
| `bash` | Shell commands. |
| `mutating` (default) | Shell commands and file edits (`Bash`, `Write`, `Edit`, `MultiEdit`, `NotebookEdit`). |
| `all` | Every tool call. |

```sh
acc install-hooks --gate off       # watch only
acc install-hooks --gate bash
acc install-hooks --uninstall      # remove the hooks again
```

If you don't answer in time (2 minutes by default, set with *Wait for my answer*), Claude Code shows
its own normal prompt in the terminal. Nothing is ever approved by a timeout.

## 2. Your own scripts: `acc ask`

Put `acc ask` in front of any risky step. It waits for your answer in the app.

```sh
acc ask deploy-bot --name "Deploy bot" --detail "kubectl delete ns staging" --timeout 120 \
  && kubectl delete ns staging
```

Exit codes: `0` approved, `1` denied, `2` no answer, expired or app not running (treat it as no).

To ask a question with choices, add `--options`. The choice you click is printed:

```sh
choice=$(acc ask writer --detail "Which tone for the release notes?" --options "formal|friendly|short")
```

## 3. Any other agent CLI: `acc run`

```sh
acc run --name "Codex" -- codex
```

It runs the command as usual and tells the app when it starts, while it's alive, and when it finishes or
fails (with the exit code). It can't show each tool call, because that needs a hook from the tool itself.

## 4. Anything that can send HTTP: the event API

Agents in any language can post events to `http://127.0.0.1:7777/api/v1/event` with the token from
`acc token`. For example:

```sh
acc emit agent.started my-agent --name "My Agent" --task "Refactoring auth" --progress 10
acc emit agent.progress my-agent --progress 60
acc emit agent.completed my-agent
```

Full reference: [event API](../protocol.md). Ready-made adapters: [Python](../../examples/python_agent.py),
[Node](../../examples/node_agent.mjs), [Rust](../../core/examples/rust_agent.rs).

## Agents the app finds by itself

The board also lists agent programs that are already running and haven't reported, under
**DETECTED ON THIS MACHINE**: Claude Code, Codex, Gemini CLI, Aider, OpenCode, Goose, Cursor Agent,
LangGraph and CrewAI, with their CPU and memory. Detection goes by process name, so it can miss or mislabel
unusual setups.

## What the app can't answer

Popups that an editor or agent draws in its own window (VS Code, Cursor, Codex and others) can't be
answered from outside unless that tool offers a hook or API. The app never clicks other apps' windows.

Next: [Agents and approvals](agents-and-approvals.md).
