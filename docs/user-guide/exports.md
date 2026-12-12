# Exports

## What you can export

| Export | What's in it | Where |
|---|---|---|
| Diagnostic report | Agents, approvals, history and notifications as one JSON file. Credentials are taken out. | *Settings > Data*, or `acc export --out report.json` |
| Audit log (Pro) | Every approval, denial, automatic approval, answer and control, with its risk level, as CSV or JSON | *Settings > Data*, or `acc audit --since 30 --format csv --out audit.csv` |
| Cost report (Pro) | Spend by project, model, agent and day, as CSV | *Settings > Pro > Cost report*, or `acc report --format csv --out costs.csv` |

## Choose where exports go

In *Settings > Data > EXPORTS*:

1. **Save exports to:** pick **Default folder** (`exports` in your data folder) or **Your folder**. Choose it
   with the folder button, or type or paste a path.
2. **Ask where to save each time** (on by default): every export opens your system's **Save as** box,
   starting in that folder, so you can name the file and pick another place.
3. Turn it off to save straight into the folder, named with the date and time.

![Settings > Data](../settings-data.png)

From a terminal, `--out` writes wherever you say, and missing folders are created.

History, notifications, launched-agent output and exports are scrubbed of obvious passwords and keys. It's a
best-effort filter, not a guarantee, so look before you share an export.
