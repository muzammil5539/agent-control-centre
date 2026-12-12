# Command line (`acc`)

`acc` talks to the running app. Most commands need the app open; `hook`, `digest`, `report`, `audit`,
`replay`, `undo` and `license` also work with it closed, because they read the data folder directly.

Pro commands are marked (Pro).

## Connect agents

| Command | What it does |
|---|---|
| `acc install-hooks [--gate off\|bash\|mutating\|all] [--timeout S]` | Add the Claude Code hooks to `~/.claude/settings.json` (backup made first) |
| `acc install-hooks --uninstall` | Remove them again |
| `acc install-hooks --settings FILE` | Use another settings file |
| `acc hook [--gate G] [--timeout S]` | What the hooks run; reads a Claude Code hook payload on stdin |
| `acc run [--name N] -- command args…` | Run any command as a watched agent |
| `acc register NAME [--capabilities a,b] [--workspace DIR]` | Register an agent and print the id the app gave it |

## Report and ask

```sh
acc emit EVENT AGENT_ID [--name N] [--task T] [--message M] [--progress P] [--pid PID] [--ttl S]
         [--workspace DIR] [--path FILE] [--tool T] [--tokens_in N] [--tokens_out N] [--cost_usd X]
acc ask AGENT_ID --detail TEXT [--name N] [--timeout S] [--options "a|b|c"]
```

- `emit` sends an event: `agent.started`, `agent.progress`, `agent.waiting`, `agent.completed`,
  `agent.failed`, `file.changed`, `resource.updated` and more. See the [event API](../protocol.md).
- `ask` waits for your answer. Exit code `0` approved, `1` denied, `2` no answer or app not running.
  With `--options`, the chosen option is printed.
- `--pid` lets you pause and stop the agent from the app. `--ttl` is how many quiet seconds before it's
  marked lost (30 by default).

## Look and export

| Command | What it does |
|---|---|
| `acc status` | Print the agents as JSON |
| `acc export [--out FILE]` | Diagnostic report as JSON |
| `acc token` | Print where the API token file is |
| `acc audit [--since DAYS] [--format csv\|json] [--out FILE]` | Audit log (Pro) |
| `acc report [--days N] [--format text\|csv\|json] [--out FILE]` | Cost report, 30 days by default (Pro) |
| `acc digest [--hours N] [--send]` | Summary of the last 24 hours; `--send` posts it to your webhooks (Pro) |
| `acc replay [--days N]` | List recent runs (Pro) |
| `acc replay RUN [--format text\|json]` | Print one run, step by step (Pro) |

## Undo points (Pro)

```sh
acc undo list [--dir PATH]            # undo points of this workspace
acc undo snapshot [--dir PATH]        # take one now
acc undo show ID                      # which files it would change
acc undo rollback ID --yes            # restore the files
```

## Licence and webhooks

| Command | What it does |
|---|---|
| `acc license status` | Show the licence state |
| `acc license activate KEY` | Activate a key (`ACC1-…`) |
| `acc license deactivate` | Remove the key from this computer |
| `acc webhook-test URL [--kind slack\|discord\|ntfy\|json]` | Send a sample alert and print `delivered` or the error |

## Environment variables

| Variable | What it does |
|---|---|
| `ACC_ADDR` | The app's address (default `127.0.0.1:7777`) |
| `ACC_DATA_DIR` | The data folder |
| `ACC_HOTKEY` | The show/hide hotkey |
| `ACC_GATE`, `ACC_GATE_TIMEOUT` | Defaults for `acc hook` |
| `ACC_AGENT_ID` | Set by the app for commands it launches |
