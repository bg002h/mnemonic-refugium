//! Errata E92: `mr` takes seeds only as `--seeds -`, the seeds typed at
//! their prompt on stdin. The test files still write `--seeds <values>`; the
//! runners that spawn `mr` pass their argv through [`seeds_to_stdin`], which
//! moves the values to stdin as a holder would type them. A row that tests
//! the argv form itself (the refusal) spawns through [`run_raw`].
#![allow(dead_code)]

use std::io::Write;
use std::process::{Command, Output, Stdio};

/// True for a value that ends a `--seeds` value list: another flag, or a
/// card string (`mr1…`, `md1…`, either case).
fn ends_values(v: &str) -> bool {
    let l = v.to_ascii_lowercase();
    v.starts_with("--") || l.starts_with("mr1") || l.starts_with("md1")
}

/// Each `--seeds` (or `--seeds=V`) and the values after it up to the next
/// value starting `--` or `mr1`/`md1` become one `--seeds -`, and those
/// values, one per line, then an empty line, are put before `stdin`. A
/// `--seeds` already followed by the one value `-` or by none stays.
pub fn seeds_to_stdin(args: &[String], stdin: &str) -> (Vec<String>, String) {
    let mut out: Vec<String> = Vec::with_capacity(args.len());
    let mut lines: Vec<String> = Vec::new();
    let mut seen = false;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let mut vals: Vec<String> = Vec::new();
        if a == "--seeds" {
            i += 1;
            while i < args.len() && !ends_values(&args[i]) {
                vals.push(args[i].clone());
                i += 1;
            }
            if vals.is_empty() || vals == ["-"] {
                out.push("--seeds".into());
                out.extend(vals);
                continue;
            }
        } else if let Some(v) = a.strip_prefix("--seeds=") {
            i += 1;
            if v == "-" {
                out.push(a.clone());
                continue;
            }
            vals.push(v.to_owned());
        } else {
            out.push(a.clone());
            i += 1;
            continue;
        }
        // A value's own lines (a quoted list with commas stays one line).
        lines.extend(vals);
        if !seen {
            seen = true;
            out.push("--seeds".into());
            out.push("-".into());
        }
    }
    if !seen {
        return (out, stdin.to_owned());
    }
    let mut s = lines.join("\n");
    s.push_str("\n\n");
    s.push_str(stdin);
    (out, s)
}

/// Runs `mr` with `args` and `stdin` as given, no conversion.
pub fn run_raw(args: &[String], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run mr");
    {
        let mut i = child.stdin.take().expect("stdin");
        // `mr` may exit before reading everything.
        let _ = i.write_all(stdin.as_bytes());
    }
    child.wait_with_output().expect("wait for mr")
}

/// The seeds prompt as a piped run's stderr holds it: the question, a
/// space, the newline `ask_until_empty` ends its line with.
pub const PROMPT_LINE: &str = "seeds: type each seed's words or its ms1 plate, one seed per line, seed 1 first, then an empty line to end: \n";

/// [`run`] in the directory `dir`.
pub fn run_in_dir(args: &[String], stdin: &str, dir: &std::path::Path) -> Output {
    let (a, s) = seeds_to_stdin(args, stdin);
    let mut child = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(&a)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run mr");
    {
        let mut i = child.stdin.take().expect("stdin");
        let _ = i.write_all(s.as_bytes());
    }
    let mut o = child.wait_with_output().expect("wait for mr");
    if a != args {
        let e = String::from_utf8_lossy(&o.stderr).replacen(PROMPT_LINE, "", 1);
        o.stderr = e.into_bytes();
    }
    o
}

/// Runs `mr` with `args`, the seeds moved to stdin ([`seeds_to_stdin`]). A
/// run that was converted had no seeds prompt before errata E92, so its
/// stderr is returned without the prompt's line: the rows that read stderr
/// read what they read when the seeds were on argv. A row that tests the
/// prompt itself gives `--seeds -` (never converted) or runs [`run_raw`].
pub fn run(args: &[String], stdin: &str) -> Output {
    let (a, s) = seeds_to_stdin(args, stdin);
    let converted = a != args;
    let mut o = run_raw(&a, &s);
    if converted {
        let e = String::from_utf8_lossy(&o.stderr).replacen(PROMPT_LINE, "", 1);
        o.stderr = e.into_bytes();
    }
    o
}

/// The `GIVEN_SEED_n` names an `export` spend line's header says it takes,
/// in the header's order ("GIVEN_SEED_1 is seed 1 (letter A, fp …); …").
pub fn given_names(header: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut rest = header;
    while let Some(i) = rest.find("GIVEN_SEED_") {
        let tail = &rest[i..];
        let end = tail
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(tail.len());
        let name = &tail[..end];
        if tail[end..].starts_with(" is seed ") {
            v.push(name.to_owned());
        }
        rest = &tail[end..];
    }
    v
}

/// A spend line's `--seeds -` with the names its header gives, as the line
/// read before errata E92: `--seeds "GIVEN_SEED_1,GIVEN_SEED_2"`. The rows
/// that fill the names in (`run_spend`) work on that view; a line without
/// `--seeds -` is returned as it is.
pub fn restore_given(cmd: &str, header: &str) -> String {
    let names = given_names(header);
    if names.is_empty() {
        return cmd.to_owned();
    }
    cmd.replacen("--seeds -", &format!("--seeds \"{}\"", names.join(",")), 1)
}

/// A printed text with each `--seeds -` command put back as it read before
/// errata E92: `--seeds "NAME"`, NAME the placeholder its closing "(at its
/// seeds prompt, NAME)" names, which is dropped. The rows that fill a
/// printed command's placeholders in and run it work on this view, and
/// `mr` takes the filled seeds at its prompt through the runners.
pub fn old_form(text: &str) -> String {
    const AT: &str = " (at its seeds prompt, ";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("--seeds -") {
        let after_dash = i + "--seeds -".len();
        // `--seeds -` must end a word.
        let ends = rest[after_dash..]
            .chars()
            .next()
            .is_none_or(|c| c == ' ' || c == '`' || c == '\n');
        let close = rest[after_dash..].find('`').map(|k| after_dash + k);
        let named = close.and_then(|c| {
            let tail = &rest[c + 1..];
            // "`…`, X, typed at its seeds prompt, …": the gloss form.
            if let Some((name, _)) = tail
                .strip_prefix(", ")
                .and_then(|r| r.split_once(", typed at its seeds prompt"))
                .filter(|(n, _)| {
                    n.chars()
                        .all(|ch| ch.is_ascii_uppercase() || ch == '_' || ch.is_ascii_digit())
                })
            {
                return Some((c, name.to_owned(), 0));
            }
            // "`…` now (at its seeds prompt, …)": the older-epoch line
            // (errata E194), whose "now" stays.
            let (kept, tail) = match tail.strip_prefix(" now") {
                Some(t) => (" now".len(), t),
                None => (0, tail),
            };
            tail.strip_prefix(AT).and_then(|r| {
                r.split_once(')').map(|(inside, _)| {
                    // The unchecked-seat line says in the same parenthesis
                    // how a seed with a passphrase is given (errata E195):
                    // the placeholder ends at the ";".
                    let name = inside
                        .split_once("; a seed with a passphrase ")
                        .map_or(inside, |(name, _)| name);
                    (c + kept, name.to_owned(), AT.len() + inside.len() + 1)
                })
            })
        });
        match (ends, named) {
            (true, Some((c, name, drop))) => {
                out.push_str(&rest[..i]);
                out.push_str(&format!("--seeds \"{name}\""));
                out.push_str(&rest[after_dash..=c]);
                rest = &rest[c + 1 + drop..];
            }
            _ => {
                out.push_str(&rest[..after_dash]);
                rest = &rest[after_dash..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The gloss phrases errata E92 reworded (rule T3), new text then the base's.
const BASE_GLOSS: &[(&str, &str)] = &[
    (
        "leaving `--seeds -` out when",
        "leaving `--seeds \"KIT_SEEDS\"` out when",
    ),
    (
        "(words or ms1 plates, one seed per line",
        "(words or ms1 plates, one quoted value each",
    ),
    (
        "or its ms1 plate on one line",
        "or its ms1 plate in one quoted value",
    ),
    (
        "its ms1 plate or its words, one seed per line, and KEY_1",
        "its ms1 plate or its words, comma-separated inside the one pair of quotes, or one pair of quotes each, and KEY_1",
    ),
    (
        "one seed per line (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)",
        "comma-separated inside the one pair of quotes, or one pair of quotes each (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)",
    ),
];

/// (new, base) pairs [`base_form`] applies before [`old_form`]: the export
/// texts whose seeds placeholder shares one parenthesis with their gloss,
/// and the spend-line explanation (errata E92).
const BASE_PRE: [(&str, &str); 5] = [
    // Errata E128: the window of a spend line, and an open slot's flag.
    (
        "; to spend what window k finds, add `--next k` to the spend line",
        "",
    ),
    (
        " prints the spend's recipe (for a member of an open slot it asks for `--open-slot`: add that to the line); ",
        " prints the spend's recipe; ",
    ),
    (
        "(at its seeds prompt, THEIR_OWN_SEED; `member`",
        "(at its seeds prompt, THEIR_OWN_SEED) (`member`",
    ),
    (
        "(at its seeds prompt, KIT_SEEDS; HEIR_RECORD",
        "(at its seeds prompt, KIT_SEEDS) (HEIR_RECORD",
    ),
    (
        "(`blocks` and `mediantime` in your node's `getblockchaininfo`) and a PLATE_N by the Nth plate given to `--keys`, and type at its seeds prompt the seeds its header names, in the header's order, one seed per line (GIVEN_SEED_N is the Nth seed given to `--seeds` in this export): `mr member",
        "(`blocks` and `mediantime` in your node's `getblockchaininfo`), each GIVEN_SEED_N by the Nth seed given to `--seeds` in this export (the header says which seed that is), inside the quotes as printed, and a PLATE_N by the Nth plate given to `--keys`: `mr member",
    ),
];

/// Errata E128: the re-mint lines of a kit without the hot child's parent
/// seed. Each base line that this erratum rewords becomes the head's line of
/// the same place, where that line is the reworded one.
pub fn same_wallet_lines(base: &mut [String], head: &[&str]) {
    for (b, h) in base.iter_mut().zip(head) {
        let new = h.contains("the card this sheet makes replaces only the card: ")
            && b.contains("a re-mint replaces only the card: ")
            || h.contains("if this card is lost: every other copy of it is the same card ")
                && b.contains("to re-mint this card if it is lost (")
            || h.ends_with("): mk1 plate") && b.ends_with("): the hot child's own key");
        if new {
            *b = (*h).to_owned();
        }
    }
}

/// [`old_form`] and the reworded glosses put back, for the guard rows that
/// compare a run with the output captured at the base.
pub fn base_form(text: &str) -> String {
    // The texts E92 rewords beyond `--seeds -` and its placeholder, put
    // back first (the merged parentheses would hide the placeholder's end
    // from `old_form`).
    let mut t = text.to_owned();
    for (new, old) in BASE_PRE {
        t = t.replace(new, old);
    }
    // Errata E128 adds this line to a spend recipe.
    if t.contains("  the JSON covers indexes ") {
        t = t
            .split('\n')
            .filter(|l| !l.starts_with("  the JSON covers indexes "))
            .collect::<Vec<_>>()
            .join("\n");
    }
    let mut t = old_form(&t);
    for (new, old) in BASE_GLOSS {
        t = t.replace(new, old);
    }
    // The heir plate check names its seeds in its own gloss.
    t = t
        .split('\n')
        .map(|l| {
            let named = l.split_once("`, ").and_then(|(_, r)| {
                r.split_once(", typed at its seeds prompt, that bag's ms1 plates")
                    .map(|(n, _)| n.to_owned())
            });
            match named {
                Some(n) if l.contains("before sealing ") => {
                    l.replacen("--seeds -", &format!("--seeds \"{n}\""), 1)
                }
                _ => l.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    // A spend line (no backquote) names its seeds in the output's header.
    if t.contains("--seeds -") && !given_names(&t).is_empty() {
        let mut header = String::new();
        t = t
            .split('\n')
            .map(|l| {
                if l.contains(" is seed ") && l.contains("GIVEN_SEED_") {
                    header = l.to_owned();
                }
                restore_given(l, &header)
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    t
}
