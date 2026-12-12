//! Outgoing webhooks: the same notices the desktop shows, sent to Slack, Discord, ntfy (phone
//! push) or any URL that takes JSON. Fire-and-forget on a background thread; a slow or broken
//! endpoint never delays the HUD. Only notices go out, so nothing that arrives back can approve
//! anything (decision 0005). Answering from a phone is `phone.rs` (decision 0006).
use crate::config::Severity;
use crate::store::Notice;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Slack,
    Discord,
    /// ntfy.sh or a self-hosted ntfy server: push notifications on a phone.
    Ntfy,
    /// `{"source","agent_id","title","body","severity","ts"}`: Zapier, Make, n8n, your own server.
    #[default]
    Json,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Slack, Kind::Discord, Kind::Ntfy, Kind::Json];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Slack => "Slack",
            Kind::Discord => "Discord",
            Kind::Ntfy => "ntfy (phone push)",
            Kind::Json => "JSON",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Webhook {
    pub url: String,
    pub kind: Kind,
    /// Notices below this severity are not sent.
    pub min_severity: Severity,
    /// Send the notice text (which can hold a command or a file path). Off: the title only.
    pub include_details: bool,
    pub enabled: bool,
}

impl Default for Webhook {
    fn default() -> Self {
        Webhook {
            url: String::new(),
            kind: Kind::Json,
            min_severity: Severity::Warning,
            include_details: false,
            enabled: true,
        }
    }
}

/// https only, except plain http to this machine (local relays and tests).
pub fn valid_url(url: &str) -> bool {
    let u = url.trim();
    let host = |rest: &str| {
        rest.split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .rsplit('@')
            .next()
            .unwrap_or("")
            .to_string()
    };
    if let Some(rest) = u.strip_prefix("https://") {
        return !host(rest).is_empty() && !u.contains(char::is_whitespace);
    }
    if let Some(rest) = u.strip_prefix("http://") {
        let h = host(rest);
        let name = h.rsplit_once(':').map_or(h.as_str(), |x| x.0);
        return matches!(name, "127.0.0.1" | "localhost" | "[::1]");
    }
    false
}

/// What goes over the wire: content type, extra headers and body.
pub fn render(
    w: &Webhook,
    n: &Notice,
    ts: u64,
) -> (&'static str, Vec<(&'static str, String)>, String) {
    let body = if w.include_details {
        n.body.as_str()
    } else {
        ""
    };
    match w.kind {
        Kind::Slack => {
            let text = if body.is_empty() {
                format!("*{}*", n.title)
            } else {
                format!("*{}*\n{body}", n.title)
            };
            (
                "application/json",
                vec![],
                json!({ "text": text }).to_string(),
            )
        }
        Kind::Discord => {
            let text = if body.is_empty() {
                format!("**{}**", n.title)
            } else {
                format!("**{}**\n{body}", n.title)
            };
            let text: String = text.chars().take(1900).collect(); // Discord's limit is 2000
            (
                "application/json",
                vec![],
                json!({ "content": text }).to_string(),
            )
        }
        Kind::Ntfy => {
            let (prio, tag) = match n.severity {
                Severity::Info => ("3", "information_source"),
                Severity::Warning => ("4", "warning"),
                Severity::Critical => ("5", "rotating_light"),
            };
            // ntfy takes the title in a header: keep it to one plain line
            let title: String = n
                .title
                .chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .filter(char::is_ascii)
                .take(200)
                .collect();
            let msg = if body.is_empty() {
                n.title.clone()
            } else {
                body.to_string()
            };
            (
                "text/plain; charset=utf-8",
                vec![
                    ("Title", title),
                    ("Priority", prio.into()),
                    ("Tags", tag.into()),
                ],
                msg,
            )
        }
        Kind::Json => (
            "application/json",
            vec![],
            json!({
                "source": "agent-control-centre",
                "agent_id": n.agent_id,
                "title": n.title,
                "body": body,
                "severity": n.severity.label(),
                "ts": ts,
            })
            .to_string(),
        ),
    }
}

/// Send one notice to one endpoint and wait for the answer. Err carries a short reason.
/// A harmless alert for "send test" buttons.
pub fn sample() -> Notice {
    Notice {
        agent_id: "acc-test".into(),
        title: "Agent Control Centre test alert".into(),
        body: "If you can read this, alerts reach this webhook.".into(),
        severity: crate::store::Severity::Warning,
    }
}

pub fn send(w: &Webhook, n: &Notice) -> Result<(), String> {
    if !valid_url(&w.url) {
        return Err("the URL must start with https://".into());
    }
    let (ctype, headers, body) = render(w, n, crate::store::now_secs());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut req = agent
        .post(w.url.trim())
        .header("Content-Type", ctype)
        .header(
            "User-Agent",
            concat!("agent-control-centre/", env!("CARGO_PKG_VERSION")),
        );
    for (k, v) in headers {
        req = req.header(k, v);
    }
    match req.send(body) {
        Ok(r) if r.status().is_success() => Ok(()),
        Ok(r) => Err(format!(
            "the endpoint answered HTTP {}",
            r.status().as_u16()
        )),
        Err(e) => Err(e.to_string()),
    }
}

/// The endpoints that want this notice.
pub fn targets<'a>(hooks: &'a [Webhook], n: &Notice) -> Vec<&'a Webhook> {
    hooks
        .iter()
        .filter(|w| w.enabled && n.severity >= w.min_severity && valid_url(&w.url))
        .collect()
}

/// Send notices in the background. Failures are logged, never retried in a loop.
pub fn dispatch(hooks: Vec<Webhook>, notices: Vec<Notice>) {
    if hooks.is_empty() || notices.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for n in &notices {
            for w in targets(&hooks, n) {
                if let Err(e) = send(w, n) {
                    crate::log::warn(
                        "webhook failed",
                        json!({"kind": w.kind, "error": e, "host": host_of(&w.url)}),
                    );
                }
            }
        }
    });
}

/// The host part of a URL, for logs (the path of a webhook URL is often its secret).
pub fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or("")
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('@')
        .next()
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(sev: Severity) -> Notice {
        Notice {
            agent_id: "a".into(),
            title: "Deploy bot needs approval".into(),
            body: "$ kubectl delete ns staging".into(),
            severity: sev,
        }
    }

    #[test]
    fn urls_and_targets() {
        assert!(valid_url("https://hooks.slack.com/services/T/B/x"));
        assert!(valid_url("http://127.0.0.1:9000/x") && valid_url("http://localhost/x"));
        assert!(!valid_url("http://example.com/x")); // no plain http off this machine
        assert!(!valid_url("http://127.0.0.1.evil.com/x"));
        assert!(!valid_url("http://localhost@evil.com/x"));
        assert!(!valid_url("ftp://x") && !valid_url("https://") && !valid_url(""));
        assert_eq!(
            host_of("https://user:pw@hooks.slack.com/services/SECRET"),
            "hooks.slack.com"
        );
        let hooks = vec![
            Webhook {
                url: "https://a.test/1".into(),
                ..Default::default()
            }, // warning and up
            Webhook {
                url: "https://a.test/2".into(),
                min_severity: Severity::Info,
                ..Default::default()
            },
            Webhook {
                url: "https://a.test/3".into(),
                min_severity: Severity::Info,
                enabled: false,
                ..Default::default()
            },
        ];
        assert_eq!(targets(&hooks, &notice(Severity::Info)).len(), 1);
        assert_eq!(targets(&hooks, &notice(Severity::Critical)).len(), 2);
    }

    #[test]
    fn details_stay_home_unless_asked() {
        let mut w = Webhook {
            kind: Kind::Slack,
            ..Default::default()
        };
        let (_, _, b) = render(&w, &notice(Severity::Critical), 1);
        assert!(!b.contains("kubectl") && b.contains("needs approval"));
        w.include_details = true;
        assert!(
            render(&w, &notice(Severity::Critical), 1)
                .2
                .contains("kubectl")
        );
        w.kind = Kind::Ntfy;
        let (ct, h, b) = render(&w, &notice(Severity::Critical), 1);
        assert!(ct.starts_with("text/plain") && b.contains("kubectl"));
        assert!(h.contains(&("Priority", "5".into())));
        w.kind = Kind::Json;
        let v: serde_json::Value =
            serde_json::from_str(&render(&w, &notice(Severity::Warning), 7).2).unwrap();
        assert_eq!(
            (v["severity"].as_str(), v["ts"].as_u64()),
            (Some("warning"), Some(7))
        );
        w.kind = Kind::Discord;
        assert!(
            render(&w, &notice(Severity::Warning), 1)
                .2
                .contains("\"content\"")
        );
    }

    #[test]
    fn sends_to_a_real_endpoint() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let got = std::thread::spawn(move || {
            let mut r = server.recv().unwrap();
            let mut body = String::new();
            r.as_reader().read_to_string(&mut body).unwrap();
            let ctype = r
                .headers()
                .iter()
                .find(|h| h.field.equiv("Content-Type"))
                .map(|h| h.value.to_string());
            r.respond(tiny_http::Response::empty(204)).unwrap();
            let r2 = server.recv().unwrap();
            r2.respond(tiny_http::Response::empty(500)).unwrap();
            (body, ctype)
        });
        let w = Webhook {
            url: format!("http://127.0.0.1:{port}/hook"),
            ..Default::default()
        };
        assert_eq!(send(&w, &notice(Severity::Critical)), Ok(()));
        assert!(
            send(&w, &notice(Severity::Critical))
                .unwrap_err()
                .contains("500")
        );
        let (body, ctype) = got.join().unwrap();
        assert!(body.contains("\"source\":\"agent-control-centre\""));
        assert_eq!(ctype.as_deref(), Some("application/json"));
    }
}
