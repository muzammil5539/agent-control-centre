# Pro and your licence

## Free and Pro

The free app has everything you need to watch agents and answer them: the board, approvals with risk
levels, history, desktop notifications, launch and queue, costs per agent, workspaces, allow rules and
exports of the diagnostic report.

Pro adds features for running agents with less babysitting:

| Pro feature | What it does |
|---|---|
| [Alerts to Slack, Discord or your phone](pro-features.md#alerts-to-slack-discord-or-your-phone) | Notifications sent out through webhooks |
| [Protected files](pro-features.md#protected-files) | Agents can't touch secrets and keys, even after a mistaken Approve |
| [Automatic actions](pro-features.md#automatic-actions) | Pause, stop or restart an agent past its budget or when it looks stuck |
| [Deny rules and rule packs](pro-features.md#deny-rules-and-rule-packs) | Refuse dangerous commands before anyone is asked |
| [Diff in the approval](pro-features.md#diff-in-the-approval) | See the lines a file edit changes before you approve it |
| [Daily digest](pro-features.md#daily-digest) | One summary a day to your webhooks |
| [Scheduled agents](pro-features.md#scheduled-agents) | Start commands at set times or every N minutes |
| [Smarter queue](pro-features.md#smarter-queue) | Run after another task, retry on failure, wait for an idle CPU |
| [File locks](pro-features.md#file-locks) | Two agents can't edit the same file at once |
| [Undo points](pro-features.md#undo-points) | Snapshot a workspace before an agent runs, roll back in one click |
| [Phone approvals](pro-features.md#phone-approvals-telegram) | Approve or deny from Telegram, no server needed |
| [Session replay](pro-features.md#session-replay) | Step through what an agent did in a run |
| [Remote machines](pro-features.md#remote-machines-over-ssh) | Agents on your other computers, over your own SSH |
| [Cost reports](pro-features.md#cost-reports) | Spend by project, model and day, with a month forecast |
| [Audit log export](pro-features.md#audit-log-export) | Every decision as CSV or JSON |

## Price

Pro is **$39 once**, not a subscription. The first 100 buyers pay $29 with the launch code `LAUNCH29`.
A key works for you on as many of your own computers as you like, for every 0.x release.
Orders go through Paddle, which handles payment, invoices and tax. Refunds are explained on the
[refunds page](https://muzammil5539.github.io/agent-control-centre/refunds.html).

## The trial

Official release builds include a **14-day Pro trial** from the first run. No key and no sign-up needed.
When it ends, the free features keep working, Pro features pause, and your Pro settings are kept, so
everything comes back as soon as you activate a key.

## Activate your key

Your key arrives by email after you buy. It's one line that starts with `ACC1-`.

**In the app:**

1. Open *Settings > Pro*.
2. Under **LICENCE**, paste the key into the box ("Licence key, ACC1-…").
3. Click **Activate**. **Status** changes to "Pro: licensed to *your email*".

**From a terminal:**

```sh
acc license activate ACC1-xxxxxxxx.yyyyyyyy
acc license status
```

The key is checked on your computer. The app never phones home: no account, no activation server, and it
works offline.

![Settings > Pro](../settings-pro.png)

**Move to a new computer:** activate the same key there. To take it off a computer, click **Remove** in
*Settings > Pro*, or run `acc license deactivate`.

## Licence status messages

| Status | Means |
|---|---|
| Pro trial: N days left | Trial running. |
| Pro: licensed to *email* | Key active. |
| Free plan: Pro features are off | No trial left and no key. |
| Licence for *email* has expired | A time-limited key ran out. Pro pauses, free keeps working. |
| The licence for *email* was cancelled or refunded | The key was refunded or leaked and is listed as cancelled in this release. |

## Building from source

The source code is public under [FSL-1.1-MIT](../../LICENSE.md): free to use and modify, not to resell as
a competing product, and each version turns MIT two years after release. A build from source is the
community edition with every feature on. Buying Pro pays for the signed, ready-to-run releases, updates
and support.
