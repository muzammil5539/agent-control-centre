# 7. Remote machines report over the user's own SSH, with a narrower token

**Status:** accepted · 2026-12-12

**Decision.** With machines in `remotes` (Pro), the HUD keeps one `ssh -T -R 127.0.0.1:7777:<HUD address>
HOST cat >/dev/null` running per machine. `acc` on that machine then reaches this HUD at its default address.
Nothing is hosted and no port is opened beyond loopback on either end. ssh runs with `BatchMode=yes`, so it
never asks for a password, and the host is checked (no leading `-`, no spaces or shell characters) and passed
after `--`. The remote command only reads the HUD's pipe, so the tunnel ends when the HUD exits.

Each machine has its own token, made by the HUD and copied by "Set up" over SSH on stdin into the machine's
data directory (owner-only). A machine token:

- can post events, register, claim file locks, read its own agents (to see a hold) and poll its own approvals;
- has every agent id put under `label:`, names tagged ` @label`, and workspaces and file paths under `label:`,
  so its agents, conflicts and locks never mix with this machine's;
- can't read this machine's agents, history, approvals list, notifications or export, or control any agent;
- stops working when the machine is turned off or removed, or Set up runs again.

**Why.** Giving a machine the local token would let anyone on it read this computer's history and stop its
managed agents. 0005 still holds: there is no route that answers an approval, so a machine can ask but only
the person at the HUD (or their linked phone, 0006) can answer.

**Not done.** Windows machines as the remote end (the setup script is POSIX sh). A machine's own Pro checks in
`acc hook`, such as protected files and undo points, use that machine's config and licence.
