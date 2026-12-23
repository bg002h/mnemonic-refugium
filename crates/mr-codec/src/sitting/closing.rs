//! I8 (closing input) and I9 (closing result), spec §7.

use super::FileError;
use super::text::{self, KeySpec, Ln};

/// I8: what mr-gui writes after `create` accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosingIn {
    /// `network`.
    pub network: String,
    /// `plan-id`, 8 lowercase hex.
    pub plan_id: String,
    /// `plan-sha256`, 64 lowercase hex.
    pub plan_sha256: String,
    /// `handback-sha256`, 64 lowercase hex (§T10.1, R10).
    pub handback_sha256: String,
    /// The `card` strings, in order.
    pub cards: Vec<String>,
    /// The `record` values (`@<j>=[<fp>/<path>]<xpub>`), in order.
    pub records: Vec<String>,
    /// The `arg` words, in order.
    pub args: Vec<String>,
}

/// I9: what `sit` writes after the closing check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosingOut {
    /// `network`.
    pub network: String,
    /// `plan-id`, 8 lowercase hex.
    pub plan_id: String,
    /// `plan-sha256`, 64 lowercase hex.
    pub plan_sha256: String,
    /// `closing-in-sha256`, 64 lowercase hex: SHA-256 of the I8 bytes this
    /// result checked (W1T §T10.6).
    pub closing_in_sha256: String,
    /// `result pass` is true.
    pub pass: bool,
}

const RULE_NETWORK: &str = "network is main, signet, testnet or regtest";
const RULE_PLAN_ID: &str = "plan-id is 8 lowercase hex digits";
const RULE_PLAN_SHA256: &str = "plan-sha256 is 64 lowercase hex digits";
const RULE_ARG: &str = "arg is one word";
const RULE_HANDBACK_SHA256: &str = "handback-sha256 is 64 lowercase hex digits";
const RULE_CARD: &str = "card is one mr1 string";
const RULE_RECORD: &str = "record is @<j>=[<fp>/<path>]<xpub>";
const RULE_RESULT: &str = "result is pass or fail";
const RULE_CLOSING_IN_SHA256: &str = "closing-in-sha256 is 64 lowercase hex digits";

const fn k(key: &'static str, repeats: bool, required: bool) -> KeySpec {
    KeySpec {
        key,
        repeats,
        required,
    }
}

const IN: [KeySpec; 7] = [
    k("network", false, true),
    k("plan-id", false, true),
    k("plan-sha256", false, true),
    k("handback-sha256", false, true),
    k("card", true, true),
    k("record", true, false),
    k("arg", true, false),
];
const OUT: [KeySpec; 5] = [
    k("network", false, true),
    k("plan-id", false, true),
    k("plan-sha256", false, true),
    k("closing-in-sha256", false, true),
    k("result", false, true),
];

struct Head {
    network: String,
    plan_id: String,
    plan_sha256: String,
}

/// The one block after the magic line, walked against `spec`.
fn block<'a>(
    bytes: &'a [u8],
    magic: &str,
    spec: &[KeySpec],
) -> Result<(Head, Vec<(usize, Ln<'a>)>), FileError> {
    let all = text::lines(bytes)?;
    if all[0] != format!("{magic} 1") {
        let newer = all[0]
            .strip_prefix(magic)
            .and_then(|r| r.strip_prefix(' '))
            .filter(|v| text::decimal(v, u64::MAX).is_some_and(|n| n > 1));
        return Err(match newer {
            Some(v) => text::newer_version(v),
            None => text::bad_magic(magic),
        });
    }
    let mut blocks: Vec<Vec<Ln<'_>>> = vec![Vec::new()];
    for (i, t) in all.iter().enumerate() {
        if t.is_empty() {
            blocks.push(Vec::new());
        } else {
            blocks
                .last_mut()
                .expect("a block")
                .push(Ln { no: i + 1, text: t });
        }
    }
    let mut it = blocks.into_iter();
    let head = it.next().expect("the one block");
    if let Some(extra) = it.next() {
        let (w, _) = extra[0].split();
        return Err(text::unknown_block(extra[0].no, w));
    }
    let seen = text::walk_block(&head[1..], spec, 1)?;
    let get = |i: usize| {
        seen.iter()
            .find(|(j, _)| *j == i)
            .map(|(_, l)| *l)
            .expect("a required key")
    };
    fn v<'a>(l: &Ln<'a>) -> &'a str {
        l.split().1.unwrap_or("")
    }
    let (net, id, sha) = (get(0), get(1), get(2));
    if !matches!(v(&net), "main" | "signet" | "testnet" | "regtest") {
        return Err(text::bad_value(&net, RULE_NETWORK));
    }
    if !text::lower_hex(v(&id), 8) {
        return Err(text::bad_value(&id, RULE_PLAN_ID));
    }
    if !text::lower_hex(v(&sha), 64) {
        return Err(text::bad_value(&sha, RULE_PLAN_SHA256));
    }
    Ok((
        Head {
            network: v(&net).to_owned(),
            plan_id: v(&id).to_owned(),
            plan_sha256: v(&sha).to_owned(),
        },
        seen,
    ))
}

/// Reads an I8.
pub fn parse_i8(bytes: &[u8]) -> Result<ClosingIn, FileError> {
    let (h, seen) = block(bytes, "refugium-closing-in", &IN)?;
    let mut handback_sha256 = String::new();
    let (mut cards, mut records, mut args) = (Vec::new(), Vec::new(), Vec::new());
    for (i, ln) in &seen {
        let val = ln.split().1;
        match *i {
            3 => match val {
                Some(w) if text::lower_hex(w, 64) => handback_sha256 = w.to_owned(),
                _ => return Err(text::bad_value(ln, RULE_HANDBACK_SHA256)),
            },
            4 => match val {
                Some(w) if !w.is_empty() && !w.contains(' ') => cards.push(w.to_owned()),
                _ => return Err(text::bad_value(ln, RULE_CARD)),
            },
            5 => match val {
                Some(w) if !w.is_empty() => records.push(w.to_owned()),
                _ => return Err(text::bad_value(ln, RULE_RECORD)),
            },
            6 => match val {
                Some(w) if !w.is_empty() => args.push(w.to_owned()),
                _ => return Err(text::bad_value(ln, RULE_ARG)),
            },
            _ => {}
        }
    }
    Ok(ClosingIn {
        network: h.network,
        plan_id: h.plan_id,
        plan_sha256: h.plan_sha256,
        handback_sha256,
        cards,
        records,
        args,
    })
}

/// Writes an I8.
pub fn write_i8(c: &ClosingIn) -> Vec<u8> {
    let mut s = format!(
        "refugium-closing-in 1\nnetwork {}\nplan-id {}\nplan-sha256 {}\nhandback-sha256 {}\n",
        c.network, c.plan_id, c.plan_sha256, c.handback_sha256
    );
    for (key, vals) in [("card", &c.cards), ("record", &c.records), ("arg", &c.args)] {
        for v in vals {
            s.push_str(key);
            s.push(' ');
            s.push_str(v);
            s.push('\n');
        }
    }
    s.into_bytes()
}

/// Reads an I9.
pub fn parse_i9(bytes: &[u8]) -> Result<ClosingOut, FileError> {
    let (h, seen) = block(bytes, "refugium-closing-out", &OUT)?;
    let get = |i: usize| {
        seen.iter()
            .find(|(j, _)| *j == i)
            .map(|(_, l)| *l)
            .expect("a required key")
    };
    let cin = get(3);
    let closing_in_sha256 = match cin.split().1 {
        Some(w) if text::lower_hex(w, 64) => w.to_owned(),
        _ => return Err(text::bad_value(&cin, RULE_CLOSING_IN_SHA256)),
    };
    let ln = get(4);
    let pass = match ln.split().1 {
        Some("pass") => true,
        Some("fail") => false,
        _ => return Err(text::bad_value(&ln, RULE_RESULT)),
    };
    Ok(ClosingOut {
        network: h.network,
        plan_id: h.plan_id,
        plan_sha256: h.plan_sha256,
        closing_in_sha256,
        pass,
    })
}

/// Writes an I9.
pub fn write_i9(c: &ClosingOut) -> Vec<u8> {
    format!(
        "refugium-closing-out 1\nnetwork {}\nplan-id {}\nplan-sha256 {}\nclosing-in-sha256 {}\nresult {}\n",
        c.network,
        c.plan_id,
        c.plan_sha256,
        c.closing_in_sha256,
        if c.pass { "pass" } else { "fail" }
    )
    .into_bytes()
}
