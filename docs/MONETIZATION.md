# Making money from Agent Control Centre

A plan, not a promise. Decided on 2026-12-11: FSL-1.1-MIT for new versions, Pro at $39 one-time.

## Who pays

1. **Solo developers running several coding agents at once** (Claude Code, Codex, Gemini CLI, Aider)
   on Linux or Windows. Their pain: missing an approval prompt and coming back to an agent that sat
   idle for an hour, or one that ran something risky. They pay for "I can walk away".
2. **Small teams and agencies** who need to show what agents were allowed to do (audit export)
   and route alerts into a shared Slack channel.

Not the target yet: enterprises (need SSO, central policy, macOS, a support contract).

## Where it stands against others (December 2026)

| Product | Price | Platforms | Note |
|---|---|---|---|
| Crystl | free tier, Guild $170/year | macOS | orchestration, phone access, 3 devices |
| Conductor | not listed | macOS | cloud workspaces |
| Agent Cockpit, Opcode, CodexMonitor, Agentmonitor | free, open source | mostly web or macOS | monitoring only |
| **Agent Control Centre** | free + Pro | **Linux, Windows** | native, approval harness with risk levels, cost per agent, audit export |

The opening: paid tools are macOS-first. Linux and Windows developers have free monitors but no
polished, native control panel that answers approvals and tracks spend.

## Pricing (suggested)

| Plan | Price | What |
|---|---|---|
| Free | $0 | Everything except the two below. Keeps word of mouth going. |
| Pro | **$39 one-time** (decided), updates within the major version | webhooks to Slack/Discord/phone, audit export, priority issues |
| Team | $15 per seat per month, 3 seat minimum (hidden until Pro sells) | Pro for everyone, one invoice, help setting up hooks |

Why this level: below Crystl's $170/year, high enough that 50 sales cover a month of work.
A one-time price fits developers who dislike subscriptions. A paid upgrade for each major version funds further work.
Launch offer (decided 2026-12-12): $29 for the first 100 buyers, then $39. It is a Paddle discount, code LAUNCH29, flat $10 off in USD, restricted to the Pro product, usage limit 100. Paddle counts a use when a payment completes, so checkouts open at the same moment can go a little past 100.
The Team plan stays off the site and the terms until Pro sells.

## Launch channels, in order

1. **GitHub Releases + README** with the demo GIF: the repo is the storefront.
2. **Show HN**: "Native Linux/Windows control panel for Claude Code, Codex and friends".
3. **Reddit**: r/ClaudeAI, r/LocalLLaMA, r/rust (the egui angle), r/linux.
4. **Claude Code community**: Discord, the hooks discussion threads, awesome-claude-code lists.
5. **Product Hunt** once there are 20+ stars and two testimonials.
6. Short screen recordings on X / LinkedIn: "my agent asked to `rm -rf`, my phone buzzed".

Storefront: **Paddle** as merchant of record (handles VAT and sales tax worldwide; Stripe is not
available to sellers in Pakistan). Paddle pays out to Payoneer, which the maintainer already uses.
Lemon Squeezy is out: it stopped new sign-ups on 16 November 2026 and shuts down on 31 March 2027.
Gumroad pays Pakistan only to a local PKR bank account, not Payoneer. Fallback if Paddle declines
the account: Freemius (3.8% + $0.50 plus gateway fees, also pays to Payoneer).

## The licence question

The code is MIT today. MIT lets anyone sell or rebrand it, and the community edition in this repo
already has Pro on. Options:

| Option | Effect |
|---|---|
| Stay MIT | most goodwill and contributors; revenue relies on convenience (signed builds, updates, support) |
| Source-available (FSL or BSL, converting to MIT after 2 years) | still public, but competitors cannot resell it; common for indie dev tools |
| Closed Pro module | strongest protection; more work, less trust |

**Decided: FSL-1.1-MIT for 0.4.0 onward** (LICENSE.md). 0.3.0 and earlier stay MIT (LICENSE-MIT). FSL lets anyone use and modify the app but not sell a competing copy, and each version becomes MIT after two years.

## What is still missing before charging

- **Signed, installable releases.** Windows code signing (otherwise SmartScreen warns), an `.msi`
  or `winget` package, AppImage or Flatpak for Linux. CI is blocked by the Actions billing lock today.
- **macOS build.** Biggest market for these tools; eframe supports it, the tray and process control need porting.
- Done: **a landing page** with live Paddle checkout (`site/index.html`, published with GitHub Pages).
- **Phone approvals**, not only alerts: answer an approval from your phone. The most requested feature
  in this category and a strong reason to pay.
- **Privacy note and terms** for the storefront.
- **Two or three testimonials** from early users.
