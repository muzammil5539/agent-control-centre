# Licence keys (maintainer guide)

Pro features (webhooks, audit export) are unlocked by a signed licence key. Keys are checked
offline with an Ed25519 public key that is compiled into official builds. There is no server,
no account and no network call.

## Editions

| Build | How | Pro features |
|---|---|---|
| Community | `cargo build` with no `ACC_LICENSE_PUBKEY` | always on |
| Official | CI with the `ACC_LICENSE_PUBKEY` repository secret set | 14-day trial from first run, then Free until a key is activated |

The community edition exists because the code is open: anyone can remove a check from source.
The paid product is the signed, ready-to-run release, updates and support, not the bits.

## One-time setup

```sh
# on a computer you trust; the secret key never goes into git, CI or chat
cargo run -p acc-core --example license_tool -- keygen ~/acc-license.secret
# prints ACC_LICENSE_PUBKEY=<64 hex chars>
```

1. Back up `~/acc-license.secret` offline (password manager or encrypted USB). Losing it means
   every existing key keeps working but you cannot issue new ones for this public key.
2. In GitHub: Settings > Secrets and variables > Actions > New repository secret,
   name `ACC_LICENSE_PUBKEY`, value the 64 hex characters. The public key is not secret,
   a repository secret just keeps it out of forks' builds.

## Issuing a key after a sale

```sh
cargo run -p acc-core --example license_tool -- issue ~/acc-license.secret buyer@example.com pro 0    # Pro, $39 one-time: never expires
cargo run -p acc-core --example license_tool -- issue ~/acc-license.secret team@corp.com team 31 10  # Team, monthly: 10 seats, renew each month
```

The output is one line, `ACC1-<payload>.<signature>`. Email it to the buyer. They paste it into
Settings > Licence or run `acc license activate <key>`. Check any key with
`license_tool -- check <public hex> <key>`.

The storefront is Paddle (merchant of record, pays out to Payoneer). Paddle does not know about
`ACC1-` keys, so for the first sales issue each key by hand from the order email, then add a small
webhook script that runs `issue` on each `transaction.completed` event and emails the key.

## What a key holds

`{"email", "plan": "pro"|"team", "seats", "issued", "expires"}` (Unix seconds; `expires` 0 means
perpetual). Seats are informational: nothing counts machines, so a key is not tied to one device.

## Limits, on purpose

- No activation server, so a shared key cannot be revoked. If a key leaks widely, ship a new public
  key in the next major version (paid upgrade anyway) and reissue keys to buyers.
- A user can reset the trial by deleting `trial` from the data directory. That is acceptable for
  a developer tool; the trial is a courtesy, not protection.
