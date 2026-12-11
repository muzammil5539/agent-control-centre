//! Seller-side licence tool. Never ship the secret key or commit it.
//!
//!   cargo run -p acc-core --example license_tool -- keygen ~/acc-secret.key
//!       writes a new secret key (owner-readable) and prints the public key to build releases with:
//!       ACC_LICENSE_PUBKEY=<public key> cargo build --release
//!   cargo run -p acc-core --example license_tool -- issue ~/acc-secret.key buyer@example.com pro 365 [seats]
//!       prints a key for the buyer (days 0 = perpetual)
//!   cargo run -p acc-core --example license_tool -- check <public key> <licence key>
//!   cargo run -p acc-core --example license_tool -- revoke <licence key>
//!       prints the line to add to core/revoked-keys.txt (refunds, leaked keys)
use acc_core::license::{self, License};

fn read_secret(path: &str) -> [u8; 32] {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| die(&format!("cannot read {path}: {e}")));
    license::hex_decode::<32>(&text)
        .unwrap_or_else(|| die("the secret key file is not 64 hex characters"))
}

fn die(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(1)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["keygen", path] => {
            if std::path::Path::new(path).exists() {
                die("refusing to overwrite an existing key file");
            }
            let mut seed = [0u8; 32];
            getrandom::fill(&mut seed).unwrap_or_else(|_| die("no randomness available"));
            let hex: String = seed.iter().map(|b| format!("{b:02x}")).collect();
            std::fs::write(path, hex + "\n").unwrap_or_else(|e| die(&e.to_string()));
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
            }
            println!("secret key written to {path} (keep it offline and backed up)");
            println!("ACC_LICENSE_PUBKEY={}", license::public_hex(&seed));
        }
        ["issue", path, email, plan, days, rest @ ..] => {
            if !matches!(*plan, "pro" | "team") {
                die("plan must be pro or team");
            }
            let days: u64 = days
                .parse()
                .unwrap_or_else(|_| die("days must be a number"));
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let l = License {
                email: email.to_string(),
                plan: plan.to_string(),
                seats: rest.first().and_then(|s| s.parse().ok()).unwrap_or(1),
                issued: now,
                expires: if days == 0 { 0 } else { now + days * 86_400 },
            };
            println!("{}", license::issue(&l, &read_secret(path)));
        }
        ["check", pk, key] => match license::verify(key, pk) {
            Ok(l) => println!("{}", serde_json::to_string_pretty(&l).unwrap_or_default()),
            Err(e) => die(&e),
        },
        ["revoke", key] => match license::key_id(key) {
            Some(id) => println!("{id}"),
            None => die("that doesn't look like a licence key"),
        },
        _ => die(
            "usage: license_tool keygen FILE | issue FILE EMAIL pro|team DAYS [SEATS] | check PUBKEY KEY | revoke KEY",
        ),
    }
}
