# To do

Work planned for later. Nothing here changes how the app behaves today.

## When sales cover the cost

These two come first, once Pro sales bring in enough to pay for a small server.

1. **Make the Pro trial harder to reset.** Today the 14-day trial start date lives in one file,
   `trial`, in the app's data folder, and deleting it starts a new trial
   (see [docs/LICENSING.md](docs/LICENSING.md)). That stays as it is for now. Later, keep the start
   date in a second place as well, or check it against the licence server below, so deleting one
   file is not enough.
2. **Send licence keys automatically.** Add a small server that receives Paddle's
   `transaction.completed` and `customer.created` events, makes the Ed25519 key for the buyer's
   email with the existing signing tool, and emails it to them. Until then, keys are made by hand
   from Paddle's sale notification emails, as described in docs/LICENSING.md. The signing key must
   live only on that server, never in this repository or in CI.
