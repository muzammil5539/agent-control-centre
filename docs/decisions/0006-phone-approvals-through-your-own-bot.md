# 6. Phone approvals go through the user's own Telegram bot

**Status:** accepted · 2026-12-12 · narrows 0005

**Decision.** With `phone_approvals` on (Pro), the HUD sends each waiting approval to a Telegram bot the
user made, and a tap on Approve or Deny there answers it. The HUD polls Telegram itself; nothing is
hosted and the local API still has no route that answers an approval. A tap counts only when:

- it comes from the one chat linked to the bot, and that chat was linked by sending a six-digit code
  shown in the HUD to the bot within ten minutes, from a private chat;
- it carries the one-time code made for that request, which lives only in the HUD's memory;
- the request is still waiting and its action hash is the one that was sent.

High-risk requests and questions with choices are shown on the phone but answered at the computer,
unless the user turns on `phone_high_risk`. Every phone answer is also written to history as
`approval.phone`.

**Why.** 0005 keeps any process running as the user from approving its own requests. Such a process can
read the bot token from the config file, but it can't make Telegram report a tap from the user's own
account, and it never sees the per-request code. The worst it can do with the token is read or swallow
the bot's updates, which stops phone answers but approves nothing.
