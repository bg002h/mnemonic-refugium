//! R59 (`SPEC_versioning_v0_1.md`): every row of `testdata/version-rule.tsv`
//! to the `mr-sitting` readers of its format in `READERS`. (The kit-seed
//! screen has its own row, `versioning_kit_seed_unread_plate`.)
use crate::session::versioning_readers as screen;
use mr_codec::Network;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const VECTORS: &str = include_str!("../../../testdata/version-rule.tsv");

struct Row {
    id: &'static str,
    format: &'static str,
    result: &'static str,
    strings: Vec<&'static str>,
    sentence: &'static str,
    corrected: Vec<&'static str>,
}

fn rows() -> Vec<Row> {
    let split = |s: &'static str| s.split(',').filter(|x| !x.is_empty()).collect();
    VECTORS
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| {
            let mut f = l.split('\t');
            let mut next = || f.next().unwrap_or("");
            Row {
                id: next(),
                format: next(),
                result: next(),
                strings: split(next()),
                sentence: next(),
                corrected: split(next()),
            }
        })
        .collect()
}

/// `Ok`: what the reader shows on success; `Err`: its refusal.
type Shown = Result<String, String>;

struct Good {
    manifest: Value,
    cards: Vec<String>,
    seeds: Vec<String>,
}

fn holder(records: &[String], good: &Good) -> Shown {
    let info = json!({"holder":{"person":"helper","role":"executor"},"network":"signet","scope":"holder","plan_id":"abcdef01","seeds":[],"public_records":records});
    let frame = crate::sheet::scanner_batch(&good.cards.join("\n"))?;
    crate::holder_restore::verify(&info, &frame, Network::Signet, |_| Err("asked".to_owned()))
        .map(|_| String::new())
}

fn native(lines: &[String]) -> Shown {
    let s = crate::sheet::scanner_batch(&lines.join("\n"))?;
    crate::native_restore::recover(&s, Network::Signet, |_| Err("asked".to_owned()))
        .map(|_| String::new())
        .map_err(|e| e.to_string())
}

fn viewer(records: &[String]) -> Shown {
    let text = crate::kit::describe_card(records, Network::Signet);
    if text.starts_with("Cannot decode") {
        Err(text)
    } else {
        Ok(text)
    }
}

/// The good wallet's records with its card replaced by `card`.
fn manifest_with(card: &[String], good: &Good) -> Value {
    let mut m = good.manifest.clone();
    let mut public = card.to_vec();
    public.extend(
        serde_json::from_value::<Vec<String>>(m["public_records"].clone())
            .unwrap()
            .into_iter()
            .filter(|s| !s.starts_with("mr1")),
    );
    m["public_records"] = json!(public);
    m
}

/// The sheet of a photo of the good cards and `strings`.
fn photo(good: &Good, strings: &[String]) -> crate::sheet::Sheet {
    let lines: Vec<&str> = good
        .cards
        .iter()
        .chain(strings)
        .map(String::as_str)
        .collect();
    crate::sheet::photographed(&lines)
}

/// The recovery of a photographed sheet.
fn restore_photo(s: &[String], good: &Good) -> Shown {
    crate::native_restore::recover(
        &photo(good, s),
        Network::Signet,
        |_| Err("asked".to_owned()),
    )
    .map(|_| String::new())
    .map_err(|e| e.to_string())
}

type Reader = fn(&[String], &Good) -> Shown;

/// The scan screen and `check`: what it painted, or what the recovery of the
/// batch it accepted says.
fn scan_screen(lines: &[String], check: crate::tui::keys::Key) -> Shown {
    match screen::scan_typed(lines, check) {
        (_, Some(sheet)) => {
            crate::native_restore::recover(&sheet, Network::Signet, |_| Err("asked".to_owned()))
                .map(|_| String::new())
                .map_err(|e| e.to_string())
        }
        (painted, None) => Err(painted),
    }
}

/// Ctrl-G, "native wallet plates only", over the good cards and `s`.
fn scan_native(s: &[String], good: &Good) -> Shown {
    let mut lines = good.cards.clone();
    lines.extend_from_slice(s);
    scan_screen(&lines, crate::tui::keys::Key::CtrlG)
}

/// Ctrl-D over the good cards and `s`.
fn scan_cards(s: &[String], good: &Good) -> Shown {
    let mut lines = good.cards.clone();
    lines.extend_from_slice(s);
    scan_screen(&lines, crate::tui::keys::Key::CtrlD)
}

const READERS: [(&str, &str, Reader); 33] = [
    ("mk1", "scan screen", scan_cards),
    ("mr1", "scan screen", |s, _| {
        scan_screen(s, crate::tui::keys::Key::CtrlD)
    }),
    ("ms1", "scan screen, with sheet metadata", |s, good| {
        let meta = good.manifest.to_string();
        let digest = crate::session::sha256_hex(meta.as_bytes());
        // A sheet's metadata is scanned in parts of at most 512 bytes.
        let parts: Vec<_> = meta.as_bytes().chunks(500).collect();
        let mut lines = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            lines.push(format!(
                "refugium-sheet-v1 {digest} {}/{}",
                i + 1,
                parts.len()
            ));
            lines.push(String::from_utf8(part.to_vec()).unwrap());
        }
        lines.push(s[0].clone());
        scan_screen(&lines, crate::tui::keys::Key::CtrlD)
    }),
    ("ms1", "scan screen", |s, _| {
        scan_screen(s, crate::tui::keys::Key::CtrlD)
    }),
    ("ms1", "creator capture, scan screen", |s, _| {
        Err(screen::creator_capture(&s[..1]))
    }),
    ("ms1", "holder kit capture", |s, good| {
        let mut lines = good.cards.clone();
        lines.push(s[0].clone());
        Err(screen::holder_capture(&lines))
    }),
    ("mk1", "scan screen, native plates", scan_native),
    ("mr1", "scan screen, native plates", |s, _| {
        scan_screen(s, crate::tui::keys::Key::CtrlG)
    }),
    ("ms1", "holder kit capture, scan screen", |s, _| {
        Err(screen::holder_capture(&s[..1]))
    }),
    ("ms1", "steel read-back", |s, _| {
        Err(screen::steel_read_back(&s[0]))
    }),
    ("ms1", "plate check", |s, _| Err(screen::plate_check(&s[0]))),
    ("ms1", "second copy check", |s, _| {
        Err(screen::second_copy_check(&s[0]))
    }),
    ("ms1", "backup check", |s, _| {
        Err(screen::backup_check(&s[0]))
    }),
    ("ms1", "brought seed", |s, _| {
        Err(screen::brought_seed(&s[0]))
    }),
    ("ms1", "series typed", |s, _| {
        Err(screen::series_typed(&s[0]))
    }),
    ("ms1", "series photo", |s, _| {
        Err(screen::series_photo(&s[0]))
    }),
    ("ms1", "photo, native restore", restore_photo),
    ("ms1", "photo, creator sheet", |s, good| {
        let meta = good.manifest.to_string();
        let digest = crate::session::sha256_hex(meta.as_bytes());
        let part = format!("refugium-sheet-v1 {digest} 1/1\n{meta}");
        crate::sheet::photographed(&[&part, &s[0]])
            .creator_manifest()
            .map(|_| String::new())
            .map_err(|e| e.to_string())
    }),
    ("ms1", "photo, creator read-back", |s, good| {
        screen::creator_photo(&photo(good, s)).map(|()| String::new())
    }),
    ("mk1", "photo, native restore", restore_photo),
    ("ms1", "typed seed", |s, _| {
        crate::brought::parse(&s[0])
            .map(|_| String::new())
            .map_err(|r| r.text())
    }),
    ("ms1", "typed plate", |s, _| {
        crate::brought::parse(&s[0])
            .map(|_| String::new())
            .map_err(|r| r.plate_reason(24))
    }),
    ("ms1", "scanned seed", |s, good| {
        let mut lines = good.cards.clone();
        lines.extend_from_slice(s);
        native(&lines)
    }),
    ("mk1", "native restore", |s, good| {
        let mut lines = good.cards.clone();
        lines.extend_from_slice(s);
        native(&lines)
    }),
    ("mk1", "holder packet", |s, good| {
        let mut records = good.cards.clone();
        records.extend(s.iter().map(|s| format!("@1={s}")));
        holder(&records, good)
    }),
    ("mk1", "kit viewer", |s, _| viewer(s)),
    ("mr1", "native restore", |s, _| native(s)),
    ("mr1", "holder packet", |s, good| holder(s, good)),
    ("mr1", "creator sheet codes", |s, good| {
        crate::sheet::public_codes(&manifest_with(s, good))
            .map(|v| format!("{v:?}"))
            .map_err(|e| e.to_string())
    }),
    ("mr1", "creator public kit", |s, good| {
        crate::restore_sheet::public_kit(&manifest_with(s, good), Network::Signet)
    }),
    ("mr1", "creator verify", |s, good| {
        let mut lines = good.cards.clone();
        lines.extend(good.seeds.iter().cloned());
        let frame = crate::sheet::scanner_batch(&lines.join("\n"))?;
        crate::creator_verify::verify(&manifest_with(s, good), &frame, |_| Err("asked".to_owned()))
            .map(|_| String::new())
    }),
    ("mr1", "wallet records", |s, good| {
        let keys = serde_json::from_value::<Vec<String>>(good.manifest["public_records"].clone())
            .unwrap()
            .into_iter()
            .filter(|l| l.starts_with("@0=[") || l.starts_with("@1=["))
            .collect::<Vec<_>>();
        crate::session::wallet_sheet::wallet_records(Network::Signet, s, &keys)
            .map(|v| v.join("\n"))
    }),
    ("mr1", "kit viewer", |s, _| viewer(s)),
];

/// A version-rule text (T1 to T5) is in `shown`.
fn says_version(shown: &str) -> bool {
    shown.contains(" is not one this release reads")
        || shown.contains("the strings say version")
        || shown.contains("reserved bits are not 0")
}

/// No 8 characters of a string's data part are in `shown`.
fn echoes(shown: &str, strings: &[&str]) -> bool {
    let shown = shown.to_ascii_lowercase();
    strings.iter().any(|s| {
        let s = s.to_ascii_lowercase();
        let data = s.get(3..).unwrap_or("").as_bytes().to_vec();
        data.windows(8)
            .any(|w| shown.contains(std::str::from_utf8(w).unwrap()))
    })
}

fn judge(row: &Row, name: &str, read: Reader, good: &Good) -> Result<(), String> {
    let owned = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let one = |strings: &[&str], want: Option<&str>| -> Result<(), String> {
        let got = read(&owned(strings), good);
        let shown = match &got {
            Ok(s) | Err(s) => s.clone(),
        };
        if row.format == "ms1" && echoes(&shown, strings) {
            return Err(format!("echoes the string: {shown}"));
        }
        match want {
            Some(sentence) => match got {
                Ok(_) => Err("read".into()),
                Err(e) if sentence.is_empty() || e.contains(sentence) => Ok(()),
                Err(e) => Err(format!("says `{e}`")),
            },
            None if says_version(&shown) => Err(format!("says `{shown}`")),
            // A valid version does not imply the same wallet, or even seed
            // entropy. Require success where the fixture suffices on its own.
            None if got.is_err()
                && (name == "kit viewer"
                    || (matches!(name, "typed seed" | "typed plate")
                        && row.id == "ms1-ok-entropy")) =>
            {
                Err("valid standalone input refused".into())
            }
            None => Ok(()),
        }
    };
    match row.result {
        "ok" => one(&row.strings, None),
        "any" => one(&row.strings, Some("")),
        "version" | "mismatch" | "field" | "kind" | "reserved" | "tie" => {
            one(&row.strings, Some(row.sentence))
        }
        "repair" => {
            one(&row.strings, Some(""))?;
            one(&row.corrected, Some(row.sentence))
        }
        other => Err(format!("unknown result {other}")),
    }
}

#[test]
fn versioning_sitting_readers() {
    let (manifest, seeds) = crate::creator_verify::tests::fixture();
    let cards = serde_json::from_value::<Vec<String>>(manifest["public_records"].clone())
        .unwrap()
        .into_iter()
        .filter(|s| s.starts_with("mr1"))
        .collect();
    let good = Good {
        manifest,
        cards,
        seeds,
    };
    let rows = rows();
    let mut ran = BTreeMap::new();
    let mut wrong = Vec::new();
    for (format, name, read) in READERS {
        for row in rows.iter().filter(|r| r.format == format) {
            *ran.entry((format, name)).or_insert(0) += 1;
            if let Err(e) = judge(row, name, read, &good) {
                wrong.push(format!("{name} {}: {e}", row.id));
            }
        }
    }
    let total: usize = ran.values().sum();
    println!("{total} (row, reader) pairs ran: {ran:?}");
    // Every row of each format, to every reader of it.
    let want = BTreeMap::from([
        (("mk1", "holder packet"), 120),
        (("mk1", "kit viewer"), 120),
        (("mk1", "native restore"), 120),
        (("mk1", "photo, native restore"), 120),
        (("mr1", "creator public kit"), 114),
        (("mr1", "creator sheet codes"), 114),
        (("mr1", "creator verify"), 114),
        (("mr1", "holder packet"), 114),
        (("mr1", "kit viewer"), 114),
        (("mr1", "native restore"), 114),
        (("mr1", "wallet records"), 114),
        (("ms1", "scanned seed"), 57),
        (("ms1", "typed plate"), 57),
        (("ms1", "typed seed"), 57),
        (("ms1", "scan screen"), 57),
        (("ms1", "scan screen, with sheet metadata"), 57),
        (("mk1", "scan screen"), 120),
        (("mr1", "scan screen"), 114),
        (("ms1", "creator capture, scan screen"), 57),
        (("ms1", "holder kit capture"), 57),
        (("ms1", "holder kit capture, scan screen"), 57),
        (("mk1", "scan screen, native plates"), 120),
        (("mr1", "scan screen, native plates"), 114),
        (("ms1", "backup check"), 57),
        (("ms1", "brought seed"), 57),
        (("ms1", "photo, creator read-back"), 57),
        (("ms1", "photo, creator sheet"), 57),
        (("ms1", "photo, native restore"), 57),
        (("ms1", "plate check"), 57),
        (("ms1", "second copy check"), 57),
        (("ms1", "series photo"), 57),
        (("ms1", "series typed"), 57),
        (("ms1", "steel read-back"), 57),
    ]);
    assert_eq!(ran, want);
    assert!(
        wrong.is_empty(),
        "{} of {total} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
