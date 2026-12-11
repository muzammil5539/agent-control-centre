//! Licensing for the paid tier, checked offline.
//!
//! A key is `ACC1-<payload>.<signature>`: base64url JSON (`email`, `plan`, `seats`, `issued`,
//! `expires`) signed with Ed25519. Release builds carry the seller's public key, given at build
//! time as `ACC_LICENSE_PUBKEY` (64 hex characters); `core/examples/license_tool.rs` makes the key
//! pair and issues keys. A build without that variable is the community build: every feature is
//! on and nothing is checked, so building from source stays fully free.
//!
//! No network call is ever made: a key works on a machine that is offline forever.
//! Refunded or leaked keys are listed by id in `core/revoked-keys.txt`, which every release
//! carries, so they stop unlocking Pro once the buyer updates.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// The seller's public key, fixed at build time. None = community build.
pub const PUBLIC_KEY: Option<&str> = match option_env!("ACC_LICENSE_PUBKEY") {
    // CI passes an empty value when the secret is not set: that is a community build
    Some(k) if !k.is_empty() => Some(k),
    _ => None,
};
pub const TRIAL_DAYS: u64 = 14;
/// Ids of keys that no longer unlock Pro, one per line (`#` starts a comment).
pub const REVOKED: &str = include_str!("../revoked-keys.txt");
const DAY: u64 = 86_400;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct License {
    pub email: String,
    /// "pro" or "team".
    pub plan: String,
    #[serde(default = "one")]
    pub seats: u32,
    pub issued: u64,
    /// Unix time the key stops working; 0 = never (perpetual licence).
    #[serde(default)]
    pub expires: u64,
}

fn one() -> u32 {
    1
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Built without a public key: everything unlocked.
    Community,
    Licensed(License),
    Trial {
        days_left: u64,
    },
    /// Trial over and no key: the free features keep working.
    Free,
    Expired(License),
    /// The key is on the revoked list (refunded or leaked): the free features keep working.
    Revoked(License),
}

impl Status {
    /// Whether paid features are on.
    pub fn pro(&self) -> bool {
        matches!(
            self,
            Status::Community | Status::Licensed(_) | Status::Trial { .. }
        )
    }

    pub fn label(&self) -> String {
        match self {
            Status::Community => "Community build: all features".into(),
            Status::Licensed(l) => format!(
                "{}: licensed to {}{}",
                if l.plan == "team" { "Team" } else { "Pro" },
                l.email,
                if l.expires == 0 {
                    String::new()
                } else {
                    format!(
                        ", valid for {} more days",
                        l.expires.saturating_sub(crate::store::now_secs()) / DAY
                    )
                }
            ),
            Status::Trial { days_left } => format!("Pro trial: {days_left} days left"),
            Status::Free => "Free plan: webhooks and audit export need Pro".into(),
            Status::Expired(l) => format!(
                "Licence for {} has expired: webhooks and audit export are paused",
                l.email
            ),
            Status::Revoked(l) => format!(
                "The licence for {} was cancelled or refunded: webhooks and audit export are paused",
                l.email
            ),
        }
    }
}

/// A short id for a key, safe to publish: the first 22 characters of its signature.
/// It names the key on the revoked list without giving the key away.
pub fn key_id(key: &str) -> Option<String> {
    let sig = key.trim().split_once('.')?.1;
    (sig.len() >= 22 && sig.is_ascii()).then(|| sig[..22].to_string())
}

/// Whether a key is on a revoked list (one id per line, `#` comments).
pub fn revoked_in(list: &str, key: &str) -> bool {
    let Some(id) = key_id(key) else { return false };
    list.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .any(|l| l == id)
}

fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        } as u32)
    };
    let bytes: Vec<u8> = s.bytes().filter(|&c| c != b'=').collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            n |= val(c)? << (18 - 6 * i);
        }
        let take = match chunk.len() {
            4 => 3,
            3 => 2,
            2 => 1,
            _ => return None,
        };
        out.extend_from_slice(&n.to_be_bytes()[1..1 + take]);
    }
    Some(out)
}

pub fn b64url_encode(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let mut n = 0u32;
        for (i, &b) in chunk.iter().enumerate() {
            n |= (b as u32) << (16 - 8 * i);
        }
        for i in 0..chunk.len() + 1 {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

pub fn hex_decode<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
    if s.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// Check a key against a public key (64 hex characters). Expiry is not checked here.
pub fn verify(key: &str, public_key_hex: &str) -> Result<License, String> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let pk = hex_decode::<32>(public_key_hex)
        .and_then(|b| VerifyingKey::from_bytes(&b).ok())
        .ok_or("this build has a malformed public key")?;
    let body = key
        .trim()
        .strip_prefix("ACC1-")
        .ok_or("not an Agent Control Centre licence key")?;
    let (payload, sig) = body.split_once('.').ok_or("the key is incomplete")?;
    let sig: [u8; 64] = b64url_decode(sig)
        .and_then(|v| v.try_into().ok())
        .ok_or("the key is incomplete")?;
    pk.verify_strict(payload.as_bytes(), &Signature::from_bytes(&sig))
        .map_err(|_| "the key's signature doesn't match (typo, or a key for another product)")?;
    let json = b64url_decode(payload).ok_or("the key is damaged")?;
    serde_json::from_slice(&json).map_err(|_| "the key is damaged".into())
}

/// Sign a licence (seller side). `secret` is the 32-byte Ed25519 seed.
pub fn issue(l: &License, secret: &[u8; 32]) -> String {
    use ed25519_dalek::{Signer, SigningKey};
    let payload = b64url_encode(serde_json::to_string(l).unwrap_or_default().as_bytes());
    let sig = SigningKey::from_bytes(secret).sign(payload.as_bytes());
    format!("ACC1-{payload}.{}", b64url_encode(&sig.to_bytes()))
}

/// The public key (hex) for a secret seed.
pub fn public_hex(secret: &[u8; 32]) -> String {
    ed25519_dalek::SigningKey::from_bytes(secret)
        .verifying_key()
        .to_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Work out the status from a key (if any), the first-run time and now.
pub fn evaluate(public_key: Option<&str>, key: Option<&str>, first_run: u64, now: u64) -> Status {
    evaluate_with(REVOKED, public_key, key, first_run, now)
}

fn evaluate_with(
    revoked: &str,
    public_key: Option<&str>,
    key: Option<&str>,
    first_run: u64,
    now: u64,
) -> Status {
    let Some(pk) = public_key else {
        return Status::Community;
    };
    if let Some((k, Ok(l))) = key.map(|k| (k, verify(k, pk))) {
        return if revoked_in(revoked, k) {
            Status::Revoked(l)
        } else if l.expires != 0 && now > l.expires {
            Status::Expired(l)
        } else {
            Status::Licensed(l)
        };
    }
    let ends = first_run + TRIAL_DAYS * DAY;
    if now < ends {
        Status::Trial {
            days_left: (ends - now).div_ceil(DAY),
        }
    } else {
        Status::Free
    }
}

fn file(name: &str) -> Option<std::path::PathBuf> {
    Some(crate::config::data_dir()?.join(name))
}

fn first_run() -> u64 {
    let now = crate::store::now_secs();
    let Some(p) = file("trial") else { return now };
    if let Some(t) = std::fs::read_to_string(&p)
        .ok()
        .and_then(|t| t.trim().parse().ok())
    {
        return t;
    }
    let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
    let _ = std::fs::write(&p, now.to_string());
    now
}

fn load() -> Status {
    let key = file("license.key").and_then(|p| std::fs::read_to_string(p).ok());
    let first = if PUBLIC_KEY.is_some() { first_run() } else { 0 };
    evaluate(PUBLIC_KEY, key.as_deref(), first, crate::store::now_secs())
}

static CURRENT: Mutex<Option<(u64, Status)>> = Mutex::new(None);

/// The licence status, re-read at most once a minute.
pub fn current() -> Status {
    let now = crate::store::now_secs();
    let mut c = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    match &*c {
        Some((t, s)) if now.saturating_sub(*t) < 60 => s.clone(),
        _ => {
            let s = load();
            *c = Some((now, s.clone()));
            s
        }
    }
}

/// Check a key and, if it is valid for this build, save it. Returns the new status.
pub fn activate(key: &str) -> Result<Status, String> {
    let pk = PUBLIC_KEY.ok_or("this is the community build: every feature is already on")?;
    let l = verify(key, pk)?;
    if revoked_in(REVOKED, key) {
        return Err(format!(
            "this key was cancelled or refunded and no longer unlocks Pro ({})",
            l.email
        ));
    }
    if l.expires != 0 && crate::store::now_secs() > l.expires {
        return Err(format!(
            "this key expired; renew it to keep using paid features ({})",
            l.email
        ));
    }
    let p = file("license.key").ok_or("no data directory")?;
    let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
    std::fs::write(&p, key.trim()).map_err(|e| format!("cannot save the key: {e}"))?;
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(current())
}

/// Remove the saved key (moving to another machine).
pub fn deactivate() -> Result<(), String> {
    if let Some(p) = file("license.key")
        && p.exists()
    {
        std::fs::remove_file(&p).map_err(|e| e.to_string())?;
    }
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: [u8; 32] = [7; 32];

    #[test]
    fn base64_round_trip() {
        for n in 0..40 {
            let data: Vec<u8> = (0..n).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(b64url_decode(&b64url_encode(&data)).unwrap(), data);
        }
        assert!(b64url_decode("a").is_none() && b64url_decode("@@@@").is_none());
        assert_eq!(hex_decode::<2>("0aFF"), Some([10, 255]));
        assert_eq!(hex_decode::<2>("0aF"), None);
    }

    #[test]
    fn keys_verify_and_cannot_be_edited() {
        let pk = public_hex(&SEED);
        let l = License {
            email: "dev@example.com".into(),
            plan: "pro".into(),
            seats: 1,
            issued: 10,
            expires: 0,
        };
        let key = issue(&l, &SEED);
        assert_eq!(verify(&key, &pk), Ok(l.clone()));
        assert_eq!(verify(&format!("  {key}\n"), &pk), Ok(l.clone())); // pasted with whitespace
        // change the payload (e.g. plan or seats) and keep the signature: refused
        let forged = issue(
            &License {
                seats: 50,
                ..l.clone()
            },
            &SEED,
        );
        let (p2, _) = forged.split_once('.').unwrap();
        let (_, s1) = key.split_once('.').unwrap();
        assert!(verify(&format!("{p2}.{s1}"), &pk).is_err());
        // a key from another seller's key pair: refused
        assert!(verify(&issue(&l, &[8; 32]), &pk).is_err());
        assert!(verify("hello", &pk).is_err() && verify("ACC1-abc", &pk).is_err());
    }

    #[test]
    fn trial_licence_expiry_and_community() {
        let pk = public_hex(&SEED);
        let day = DAY;
        assert_eq!(evaluate(None, None, 0, 999 * day), Status::Community);
        assert!(evaluate(None, None, 0, 0).pro());
        assert_eq!(
            evaluate(Some(&pk), None, 100 * day, 100 * day),
            Status::Trial { days_left: 14 }
        );
        assert_eq!(
            evaluate(Some(&pk), None, 100 * day, 113 * day + 1),
            Status::Trial { days_left: 1 }
        );
        assert_eq!(
            evaluate(Some(&pk), None, 100 * day, 114 * day),
            Status::Free
        );
        assert!(!Status::Free.pro());
        let l = License {
            email: "a@b.c".into(),
            plan: "team".into(),
            seats: 5,
            issued: 0,
            expires: 200 * day,
        };
        let key = issue(&l, &SEED);
        assert_eq!(
            evaluate(Some(&pk), Some(&key), 0, 150 * day),
            Status::Licensed(l.clone())
        );
        assert_eq!(
            evaluate(Some(&pk), Some(&key), 0, 201 * day),
            Status::Expired(l.clone())
        );
        assert!(!Status::Expired(l).pro());
        // a bad key doesn't end a running trial
        assert!(evaluate(Some(&pk), Some("junk"), 100 * day, 101 * day).pro());
    }

    #[test]
    fn revoked_keys_stop_unlocking_pro() {
        let pk = public_hex(&SEED);
        let l = License {
            email: "refund@example.com".into(),
            plan: "pro".into(),
            seats: 1,
            issued: 0,
            expires: 0,
        };
        let key = issue(&l, &SEED);
        let other = issue(
            &License {
                email: "keep@example.com".into(),
                ..l.clone()
            },
            &SEED,
        );
        let id = key_id(&key).unwrap();
        assert_eq!(id.len(), 22);
        assert!(!key.contains(&format!("{id}.")) && !id.contains('.')); // only part of the signature
        let list = format!("# refunds\n{id}  # order 123\n\n");
        assert!(revoked_in(&list, &key) && revoked_in(&list, &format!(" {key}\n")));
        assert!(!revoked_in(&list, &other) && !revoked_in("", &key) && !revoked_in(&list, "junk"));
        let st = evaluate_with(&list, Some(&pk), Some(&key), 0, 1);
        assert_eq!(st, Status::Revoked(l.clone()));
        assert!(!st.pro() && st.label().contains("refund@example.com"));
        assert_eq!(
            evaluate_with(&list, Some(&pk), Some(&other), 0, 1),
            Status::Licensed(License {
                email: "keep@example.com".into(),
                ..l
            })
        );
        // the shipped list is well formed: ids only, no whole keys
        for line in REVOKED.lines().map(|l| l.split('#').next().unwrap().trim()) {
            assert!(
                line.is_empty() || (line.len() == 22 && !line.contains('.')),
                "{line}"
            );
        }
    }
}
