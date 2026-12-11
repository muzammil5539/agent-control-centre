//! Token usage and API-equivalent cost of a Claude Code session, read from its transcript.
//!
//! Claude Code writes one JSON line per content block to `~/.claude/projects/<dir>/<session>.jsonl`;
//! assistant lines carry `message.id`, `message.model` and `message.usage`. A message spread over
//! several lines repeats the same usage, so totals count each message id once (the last line wins).
//!
//! Cost is an estimate at Anthropic's published first-party API rates. Users on a subscription
//! plan don't pay per token; for them it is "what this would have cost on the API".
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// USD per million tokens: input, output, cache write (5 minute), cache read.
/// Cache writes with a 1 hour lifetime are billed at twice the input price.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub input: f64,
    pub output: f64,
    pub cache_write: f64,
    pub cache_read: f64,
}

const fn p(input: f64, output: f64, cache_read: f64) -> Price {
    Price {
        input,
        output,
        cache_write: input * 1.25,
        cache_read,
    }
}

/// Published first-party rates (checked 2026-12). Matched by id prefix, longest first, so
/// dated or suffixed ids (`claude-opus-4-8-…`, `…[1m]`) still match. Override or extend with
/// `token_prices` in config.json.
pub const DEFAULT_PRICES: &[(&str, Price)] = &[
    ("claude-fable-5-2", p(8.0, 40.0, 0.20)),
    ("claude-mythos-5-2", p(8.0, 40.0, 0.20)),
    ("claude-fable-5-1", p(10.0, 50.0, 1.0)),
    ("claude-mythos-5-1", p(10.0, 50.0, 1.0)),
    ("claude-fable-5", p(10.0, 50.0, 1.0)),
    ("claude-opus-5-5", p(4.0, 20.0, 0.20)),
    ("claude-opus-5", p(5.0, 25.0, 0.50)),
    ("claude-opus-4-8", p(5.0, 25.0, 0.50)),
    ("claude-opus-4-7", p(5.0, 25.0, 0.50)),
    ("claude-opus-4-6", p(5.0, 25.0, 0.50)),
    ("claude-sonnet-5-5", p(2.0, 10.0, 0.10)),
    ("claude-sonnet-5", p(2.0, 10.0, 0.20)),
    ("claude-sonnet-4-6", p(3.0, 15.0, 0.30)),
    ("claude-haiku-5-5", p(0.10, 0.50, 0.01)),
    ("claude-haiku-4-5", p(1.0, 5.0, 0.10)),
];

/// The price for a model id, from the user's table first, then the defaults. None = unknown model.
pub fn price_for(model: &str, custom: &BTreeMap<String, Price>) -> Option<Price> {
    let model = model.to_ascii_lowercase();
    let best = |it: &mut dyn Iterator<Item = (&str, Price)>| {
        it.filter(|(k, _)| model.starts_with(&k.to_ascii_lowercase()))
            .max_by_key(|(k, _)| k.len())
            .map(|(_, v)| v)
    };
    best(&mut custom.iter().map(|(k, v)| (k.as_str(), *v)))
        .or_else(|| best(&mut DEFAULT_PRICES.iter().copied()))
}

/// Token counts for one model, summed over a session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_write_5m: u64,
    pub cache_write_1h: u64,
    pub cache_read: u64,
}

impl Tokens {
    /// Every input token the model processed (fresh, cached and cache writes).
    pub fn total_in(&self) -> u64 {
        self.input + self.cache_write_5m + self.cache_write_1h + self.cache_read
    }

    pub fn cost(&self, p: Price) -> f64 {
        (self.input as f64 * p.input
            + self.output as f64 * p.output
            + self.cache_write_5m as f64 * p.cache_write
            + self.cache_write_1h as f64 * p.input * 2.0
            + self.cache_read as f64 * p.cache_read)
            / 1_000_000.0
    }

    fn add(&mut self, o: &Tokens) {
        self.input += o.input;
        self.output += o.output;
        self.cache_write_5m += o.cache_write_5m;
        self.cache_write_1h += o.cache_write_1h;
        self.cache_read += o.cache_read;
    }

    fn from_usage(u: &Value) -> Tokens {
        let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
        let created = n("cache_creation_input_tokens");
        let split = u.get("cache_creation");
        let one_hour = split
            .and_then(|c| c.get("ephemeral_1h_input_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(created);
        Tokens {
            input: n("input_tokens"),
            output: n("output_tokens"),
            cache_write_5m: created - one_hour,
            cache_write_1h: one_hour,
            cache_read: n("cache_read_input_tokens"),
        }
    }
}

/// A session's totals, per model.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Summary {
    pub by_model: BTreeMap<String, Tokens>,
    pub cost_usd: f64,
    /// Models with no known price: their tokens count, their cost doesn't.
    pub unpriced: Vec<String>,
}

impl Summary {
    pub fn total(&self) -> Tokens {
        let mut t = Tokens::default();
        self.by_model.values().for_each(|x| t.add(x));
        t
    }
}

/// Sum a transcript (JSON lines). Lines that aren't assistant messages, or don't parse, are skipped.
pub fn summarize(transcript: &str, custom: &BTreeMap<String, Price>) -> Summary {
    let mut last: HashMap<String, (String, Tokens)> = HashMap::new(); // message id -> (model, usage)
    let mut anonymous: Vec<(String, Tokens)> = vec![];
    for line in transcript.lines() {
        if !line.contains("\"usage\"") {
            continue; // cheap skip: most lines are tool results and user turns
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let msg = v.get("message").unwrap_or(&v);
        let Some(u) = msg.get("usage") else { continue };
        let model = msg
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        if model == "<synthetic>" {
            continue; // locally generated messages (errors, interrupts) cost nothing
        }
        let t = Tokens::from_usage(u);
        match msg.get("id").and_then(Value::as_str) {
            Some(id) => {
                last.insert(id.to_string(), (model, t));
            }
            None => anonymous.push((model, t)),
        }
    }
    let mut s = Summary::default();
    for (model, t) in last.into_values().chain(anonymous) {
        s.by_model.entry(model).or_default().add(&t);
    }
    for (model, t) in &s.by_model {
        match price_for(model, custom) {
            Some(p) => s.cost_usd += t.cost(p),
            None => s.unpriced.push(model.clone()),
        }
    }
    s
}

/// Read and sum a transcript file. Files over 256 MiB are skipped rather than read into memory.
pub fn summarize_file(path: &std::path::Path, custom: &BTreeMap<String, Price>) -> Option<Summary> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 256 << 20 {
        return None;
    }
    Some(summarize(&std::fs::read_to_string(path).ok()?, custom))
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = r#"{"type":"user","message":{"role":"user","content":"hi"}}
{"type":"assistant","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":1000,"output_tokens":10,"cache_creation_input_tokens":2000,"cache_read_input_tokens":0}}}
{"type":"assistant","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":1000,"output_tokens":500,"cache_creation_input_tokens":2000,"cache_read_input_tokens":0}}}
{"type":"assistant","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":10,"output_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":3000}}}
{"type":"assistant","message":{"id":"m3","model":"claude-haiku-5-5-20261001","usage":{"input_tokens":1000000,"output_tokens":0}}}
{"type":"assistant","message":{"id":"m4","model":"<synthetic>","usage":{"input_tokens":5,"output_tokens":5}}}
{"type":"assistant","message":{"id":"m5","model":"some-local-model","usage":{"input_tokens":7,"output_tokens":7}}}
not json "usage"
"#;

    #[test]
    fn counts_each_message_once_and_prices_by_prefix() {
        let s = summarize(T, &BTreeMap::new());
        let opus = s.by_model["claude-opus-5-5"];
        // m1 counted once with its last (final) usage, m2 added
        assert_eq!(
            (
                opus.input,
                opus.output,
                opus.cache_write_5m,
                opus.cache_read
            ),
            (1010, 600, 2000, 3000)
        );
        assert_eq!(opus.total_in(), 6010);
        assert!(!s.by_model.contains_key("<synthetic>"));
        assert_eq!(s.unpriced, vec!["some-local-model".to_string()]);
        // opus: 1010*4 + 600*20 + 2000*5 + 3000*0.2 = 26640 per 1M; haiku: 1M * 0.10 = 0.10
        let want = 26640.0 / 1e6 + 0.10;
        assert!((s.cost_usd - want).abs() < 1e-9, "{}", s.cost_usd);
        assert_eq!(s.total().output, 607);
    }

    #[test]
    fn one_hour_cache_writes_and_custom_prices() {
        let line = r#"{"message":{"id":"x","model":"claude-sonnet-5-5","usage":{"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":1000000,"cache_creation":{"ephemeral_1h_input_tokens":400000,"ephemeral_5m_input_tokens":600000}}}}"#;
        let s = summarize(line, &BTreeMap::new());
        // 600k * 2.5 (1.25x of $2) + 400k * 4 (2x of $2) = 1.5 + 1.6
        assert!((s.cost_usd - 3.1).abs() < 1e-9, "{}", s.cost_usd);
        let mut custom = BTreeMap::new();
        custom.insert(
            "claude-sonnet".into(),
            Price {
                input: 1.0,
                output: 1.0,
                cache_write: 1.0,
                cache_read: 1.0,
            },
        );
        // the user's table wins over the defaults even with a shorter prefix
        assert_eq!(price_for("claude-sonnet-5-5", &custom).unwrap().input, 1.0);
        assert_eq!(
            price_for("CLAUDE-OPUS-5-5[1m]", &BTreeMap::new())
                .unwrap()
                .input,
            4.0
        );
        assert!(price_for("gpt-x", &BTreeMap::new()).is_none());
    }
}
