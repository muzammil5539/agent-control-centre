//! Approve from your phone (Pro), through a Telegram bot that you make. The HUD itself asks
//! Telegram for news every few seconds, so there is no server and nothing to host. Only taps from
//! the one chat linked to the bot count, each request carries a one-time code that never leaves
//! this process, and a tap on a request that changed, expired or was already answered does
//! nothing. High-risk requests are answered at the computer unless `phone_high_risk` is on. The
//! local API still has no route that answers an approval (decision 0006 sets out the rest).
use crate::store::{Risk, Store, now_secs, redact};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A Telegram Bot API caller. `call` returns the `result` field of a successful answer.
pub trait Bot {
    fn call(&self, method: &str, body: Value, wait: Duration) -> Result<Value, String>;
}

/// The real Bot API, over HTTPS.
pub struct Telegram {
    pub token: String,
}

impl Bot for Telegram {
    fn call(&self, method: &str, body: Value, wait: Duration) -> Result<Value, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(wait + Duration::from_secs(10)))
            .http_status_as_error(false)
            .build()
            .into();
        let url = format!("https://api.telegram.org/bot{}/{method}", self.token.trim());
        // the token is part of the address, so it is taken out of every error
        let hide = |e: String| e.replace(self.token.trim(), "<token>");
        let mut r = agent
            .post(&url)
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .map_err(|e| hide(e.to_string()))?;
        let text = r
            .body_mut()
            .read_to_string()
            .map_err(|e| hide(e.to_string()))?;
        let v: Value =
            serde_json::from_str(&text).map_err(|_| "Telegram sent no JSON".to_string())?;
        if v["ok"].as_bool() == Some(true) {
            Ok(v["result"].clone())
        } else {
            Err(format!(
                "Telegram: {}",
                v["description"].as_str().unwrap_or("request refused")
            ))
        }
    }
}

/// What a sent request needs to be answered or tidied up later.
struct Sent {
    nonce: String,
    hash: String,
    message_id: i64,
}

/// The phone link's state between polls.
#[derive(Default)]
pub struct Phone {
    offset: i64,
    sent: HashMap<String, Sent>, // approval id -> sent message
}

fn nonce() -> String {
    let mut b = [0u8; 12];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A six-digit code the user sends to the bot to link their chat. Good for ten minutes.
pub fn link_code() -> (String, u64) {
    let mut b = [0u8; 4];
    let _ = getrandom::fill(&mut b);
    (
        format!("{:06}", u32::from_le_bytes(b) % 1_000_000),
        now_secs() + 600,
    )
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect::<String>() + "…"
    }
}

/// The text of a request on the phone, and whether it gets Approve and Deny buttons.
pub fn message(
    agent: &str,
    detail: &str,
    risk: Risk,
    question: bool,
    high_ok: bool,
) -> (String, bool) {
    let mut text = format!(
        "{agent} asks ({}):\n{}",
        risk.label(),
        clip(&redact(detail), 600)
    );
    let buttons = !question && (risk != Risk::High || high_ok);
    if question {
        text.push_str("\n\nThis one has choices. Answer it at your computer.");
    } else if !buttons {
        text.push_str("\n\nHigh-risk requests are answered at your computer.");
    }
    (text, buttons)
}

impl Phone {
    /// One round: send new requests, tidy answered ones, then wait up to `wait` for taps and
    /// link codes. Does nothing unless the feature is on and a Pro licence is active.
    pub fn step(
        &mut self,
        store: &Arc<Mutex<Store>>,
        bot: &dyn Bot,
        wait: Duration,
    ) -> Result<(), String> {
        let (chat, high_ok, link, pending, done) = {
            let s = store.lock().unwrap();
            let on = s.cfg.phone_approvals && crate::license::current().pro();
            if !on {
                return Ok(());
            }
            let pending: Vec<_> = s
                .pending_approvals()
                .filter(|a| a.blocked.is_none() && !a.auto)
                .map(|a| {
                    (
                        a.id.clone(),
                        a.agent.clone(),
                        a.detail.clone(),
                        a.risk,
                        !a.options.is_empty(),
                        a.hash.clone(),
                    )
                })
                .collect();
            let done: Vec<(String, String)> = self
                .sent
                .keys()
                .filter_map(|id| match s.approvals.iter().find(|a| &a.id == id) {
                    Some(a) if a.pending() => None,
                    Some(a) => Some((id.clone(), a.status().to_string())),
                    None => Some((id.clone(), "gone".into())),
                })
                .collect();
            (
                s.cfg.telegram_chat,
                s.cfg.phone_high_risk,
                s.phone_link
                    .clone()
                    .filter(|(_, until)| *until > now_secs()),
                pending,
                done,
            )
        };
        if chat != 0 {
            for (id, agent, detail, risk, question, hash) in pending {
                if self.sent.contains_key(&id) {
                    continue;
                }
                let (text, buttons) = message(&agent, &detail, risk, question, high_ok);
                let n = nonce();
                let mut body = json!({"chat_id": chat, "text": text});
                if buttons {
                    body["reply_markup"] = json!({"inline_keyboard": [[
                        {"text": "Approve", "callback_data": format!("a:{n}")},
                        {"text": "Deny", "callback_data": format!("d:{n}")}
                    ]]});
                }
                let r = bot.call("sendMessage", body, Duration::from_secs(5))?;
                let message_id = r["message_id"].as_i64().unwrap_or(0);
                self.sent.insert(
                    id,
                    Sent {
                        nonce: if buttons { n } else { String::new() },
                        hash,
                        message_id,
                    },
                );
            }
            for (id, status) in done {
                if let Some(m) = self.sent.remove(&id) {
                    let what = match status.as_str() {
                        "approved" => "Approved.",
                        "denied" => "Denied.",
                        "expired" => "Expired without an answer.",
                        "answered" => "Answered at the computer.",
                        _ => "No longer waiting.",
                    };
                    // the buttons go with the old text
                    let _ = bot.call(
                        "editMessageText",
                        json!({"chat_id": chat, "message_id": m.message_id, "text": what}),
                        Duration::from_secs(5),
                    );
                }
            }
        }
        let updates = bot.call(
            "getUpdates",
            json!({"offset": self.offset, "timeout": wait.as_secs(),
                   "allowed_updates": ["message", "callback_query"]}),
            wait,
        )?;
        for u in updates.as_array().into_iter().flatten() {
            if let Some(id) = u["update_id"].as_i64() {
                self.offset = self.offset.max(id + 1);
            }
            if let Some((code, _)) = &link
                && let Some(chat_id) = linked(u, code)
            {
                let mut s = store.lock().unwrap();
                s.cfg.telegram_chat = chat_id;
                s.phone_link = None;
                if !cfg!(test) {
                    let _ = s.cfg.save();
                }
                s.record("", "Telegram", "phone.linked", "phone linked for approvals");
                s.touch();
                drop(s);
                let _ = bot.call(
                    "sendMessage",
                    json!({"chat_id": chat_id, "text": "Linked. Requests from Agent Control Centre will show here with Approve and Deny."}),
                    Duration::from_secs(5),
                );
                continue;
            }
            let Some((cb, ok, n)) = tap(u, chat) else {
                continue;
            };
            let found = self
                .sent
                .iter()
                .find(|(_, m)| !m.nonce.is_empty() && m.nonce == n)
                .map(|(id, m)| (id.clone(), m.hash.clone()));
            let reply = match found {
                Some((id, hash)) => {
                    let mut s = store.lock().unwrap();
                    let still = s
                        .approvals
                        .iter()
                        .find(|a| a.id == id)
                        .filter(|a| a.pending() && a.hash == hash)
                        .map(|a| (a.agent_id.clone(), a.agent.clone(), a.detail.clone()));
                    match still {
                        Some((agent_id, agent, detail)) => {
                            s.answer(&id, ok);
                            s.record(
                                &agent_id,
                                &agent,
                                "approval.phone",
                                &format!(
                                    "{} from the phone: {detail}",
                                    if ok { "approved" } else { "denied" }
                                ),
                            );
                            s.touch();
                            if ok { "Approved." } else { "Denied." }
                        }
                        None => "This request is no longer waiting.",
                    }
                }
                None => "This request is no longer waiting.",
            };
            let _ = bot.call(
                "answerCallbackQuery",
                json!({"callback_query_id": cb, "text": reply}),
                Duration::from_secs(5),
            );
        }
        Ok(())
    }
}

/// A link code sent in a private chat: that chat's id.
fn linked(u: &Value, code: &str) -> Option<i64> {
    let m = &u["message"];
    if m["chat"]["type"].as_str() != Some("private") {
        return None;
    }
    let text = m["text"].as_str()?.trim();
    let text = text.strip_prefix("/start").unwrap_or(text).trim();
    (text == code).then(|| m["chat"]["id"].as_i64()).flatten()
}

/// A button tap from the linked chat: (callback id, approve?, one-time code).
fn tap(u: &Value, chat: i64) -> Option<(String, bool, String)> {
    let c = &u["callback_query"];
    if chat == 0
        || c["from"]["id"].as_i64()? != chat
        || c["message"]["chat"]["id"].as_i64()? != chat
    {
        return None;
    }
    let data = c["data"].as_str()?;
    let (ok, n) = match data.split_once(':')? {
        ("a", n) => (true, n),
        ("d", n) => (false, n),
        _ => return None,
    };
    Some((c["id"].as_str()?.to_string(), ok, n.to_string()))
}

/// Runs for the life of the HUD: one round every few seconds while the feature is on.
pub fn run(store: Arc<Mutex<Store>>, wake: crate::procs::Wake) {
    let mut phone = Phone::default();
    let mut token = String::new();
    loop {
        let (on, t) = {
            let s = store.lock().unwrap();
            (
                s.cfg.phone_approvals && crate::license::current().pro(),
                s.cfg.telegram_token.trim().to_string(),
            )
        };
        if !on || t.is_empty() {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if t != token {
            phone = Phone::default(); // a new bot starts from scratch
            token = t.clone();
        }
        match phone.step(&store, &Telegram { token: t }, Duration::from_secs(5)) {
            Ok(()) => wake(),
            Err(e) => {
                crate::log::warn("phone approvals", json!({"error": e}));
                std::thread::sleep(Duration::from_secs(15));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A pretend Telegram: records calls and hands out queued updates.
    #[derive(Default)]
    struct Fake {
        calls: RefCell<Vec<(String, Value)>>,
        updates: RefCell<Vec<Value>>,
    }

    impl Bot for Fake {
        fn call(&self, method: &str, body: Value, _: Duration) -> Result<Value, String> {
            self.calls.borrow_mut().push((method.into(), body));
            Ok(match method {
                "sendMessage" => json!({"message_id": 7}),
                "getUpdates" => Value::Array(self.updates.borrow_mut().drain(..).collect()),
                _ => json!(true),
            })
        }
    }

    fn sent_code(f: &Fake) -> String {
        let calls = f.calls.borrow();
        let (_, body) = calls
            .iter()
            .rev()
            .find(|(m, _)| m == "sendMessage")
            .unwrap();
        body["reply_markup"]["inline_keyboard"][0][0]["callback_data"]
            .as_str()
            .unwrap()[2..]
            .to_string()
    }

    fn store() -> Arc<Mutex<Store>> {
        let mut s = Store::default();
        s.cfg.phone_approvals = true;
        s.cfg.telegram_chat = 42;
        s.apply(
            serde_json::from_value(
                json!({"event": "approval.required", "agent_id": "a1", "name": "Bot",
            "approval_id": "q1", "detail": "npm install left-pad"}),
            )
            .unwrap(),
        )
        .unwrap();
        Arc::new(Mutex::new(s))
    }

    fn tap_from(from: i64, data: &str) -> Value {
        json!({"update_id": 5, "callback_query": {"id": "cb1", "from": {"id": from},
            "message": {"message_id": 7, "chat": {"id": from}}, "data": data}})
    }

    #[test]
    fn a_tap_from_the_linked_chat_answers_once() {
        let (s, f, mut p) = (store(), Fake::default(), Phone::default());
        p.step(&s, &f, Duration::ZERO).unwrap();
        let code = sent_code(&f);
        // someone else's tap, and a made-up code, change nothing
        f.updates
            .borrow_mut()
            .push(tap_from(99, &format!("a:{code}")));
        f.updates.borrow_mut().push(tap_from(42, "a:0000"));
        p.step(&s, &f, Duration::ZERO).unwrap();
        assert!(s.lock().unwrap().approvals[0].pending());
        f.updates
            .borrow_mut()
            .push(tap_from(42, &format!("d:{code}")));
        p.step(&s, &f, Duration::ZERO).unwrap();
        assert_eq!(s.lock().unwrap().approvals[0].answer, Some(false));
        // a second tap can't flip it
        f.updates
            .borrow_mut()
            .push(tap_from(42, &format!("a:{code}")));
        p.step(&s, &f, Duration::ZERO).unwrap();
        assert_eq!(s.lock().unwrap().approvals[0].answer, Some(false));
        let calls = f.calls.borrow();
        assert!(
            calls
                .iter()
                .any(|(m, b)| m == "editMessageText" && b["text"] == "Denied.")
        );
        assert_eq!(calls.iter().filter(|(m, _)| m == "sendMessage").count(), 1);
    }

    #[test]
    fn high_risk_and_questions_get_no_buttons_unless_allowed() {
        assert!(!message("A", "rm -rf /", Risk::High, false, false).1);
        assert!(message("A", "rm -rf /", Risk::High, false, true).1);
        assert!(!message("A", "pick one", Risk::Low, true, true).1);
        let (text, b) = message("A", "ls", Risk::Low, false, false);
        assert!(b && text.contains("ls"));
    }

    #[test]
    fn a_link_code_links_only_a_private_chat() {
        let s = store();
        {
            let mut st = s.lock().unwrap();
            st.cfg.telegram_chat = 0;
            st.phone_link = Some(("123456".into(), now_secs() + 600));
        }
        let (f, mut p) = (Fake::default(), Phone::default());
        f.updates.borrow_mut().push(json!({"update_id": 1, "message": {"chat": {"id": -5, "type": "group"}, "text": "123456"}}));
        f.updates.borrow_mut().push(json!({"update_id": 2, "message": {"chat": {"id": 77, "type": "private"}, "text": "999999"}}));
        p.step(&s, &f, Duration::ZERO).unwrap();
        assert_eq!(s.lock().unwrap().cfg.telegram_chat, 0);
        // nothing is sent before a chat is linked
        assert!(!f.calls.borrow().iter().any(|(m, _)| m == "sendMessage"));
        f.updates.borrow_mut().push(json!({"update_id": 3, "message": {"chat": {"id": 77, "type": "private"}, "text": "/start 123456"}}));
        p.step(&s, &f, Duration::ZERO).unwrap();
        let st = s.lock().unwrap();
        assert_eq!(st.cfg.telegram_chat, 77);
        assert!(st.phone_link.is_none());
        assert_eq!(p.offset, 4);
    }
}
