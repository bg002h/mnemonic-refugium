//! The one version rule (`SPEC_versioning_v0_1.md`), the `mr` program's rows.

use mr_codec::codex32;
use mr_codec::header;
use mr_codec::rows::CardRows;

use crate::m11_common::{err, mr, out};

const VECTORS: &str = include_str!("../../../testdata/version-rule.tsv");

struct Row {
    strings: Vec<&'static str>,
    sentence: &'static str,
    corrected: Vec<&'static str>,
}

fn row(id: &str) -> Row {
    let split = |s: &'static str| s.split(',').filter(|x| !x.is_empty()).collect();
    VECTORS
        .lines()
        .find_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.first() == Some(&id)).then(|| Row {
                strings: split(f.get(3).copied().unwrap_or("")),
                sentence: f.get(4).copied().unwrap_or(""),
                corrected: split(f.get(5).copied().unwrap_or("")),
            })
        })
        .expect(id)
}

/// `s` with its character at `at` changed, the checksum left as it was.
fn damage(s: &str, at: usize) -> String {
    let mut c: Vec<char> = s.chars().collect();
    c[at] = if c[at] == 'q' { 'p' } else { 'q' };
    c.into_iter().collect()
}

/// `card`'s strings as arguments.
fn card_args(card: &[String]) -> Vec<&str> {
    card.iter().map(String::as_str).collect()
}

/// `repair`'s exit code, stdout and `corrected, but` lines.
fn repair(strings: &[&str]) -> (Option<i32>, String, Vec<String>, String) {
    let mut args = vec!["repair"];
    args.extend_from_slice(strings);
    let o = mr(&args);
    let e = err(&o);
    let lines = e
        .lines()
        .filter(|l| l.contains("corrected, but"))
        .map(str::to_owned)
        .collect();
    (o.status.code(), out(&o), lines, e)
}

/// The strings among `printed`'s lines.
fn strings_of(printed: &str) -> Vec<&str> {
    printed.lines().filter(|l| l.starts_with("mr1")).collect()
}

#[test]
fn versioning_mr_repair_unread() {
    let r = row("mr1-repair-2");
    let (code, stdout, lines, stderr) = repair(&r.strings);
    assert_eq!(code, Some(22), "{stderr}");
    assert_eq!(strings_of(&stdout), r.corrected, "{stdout}");
    assert_eq!(
        lines,
        [format!("mr: repair: corrected, but {}", r.sentence)]
    );
    assert!(!stderr.contains("warning:"), "{stderr}");
    // R28: nothing corrected, the plain refusal and no advice.
    let (code, stdout, lines, stderr) = repair(&[r.corrected[0]]);
    assert_eq!((code, stdout.as_str()), (Some(2), ""), "{stderr}");
    assert!(lines.is_empty(), "{stderr}");
    assert!(stderr.contains(r.sentence), "{stderr}");
    assert!(!stderr.contains("passes the checksum"), "{stderr}");
    // Another fault keeps today's warning.
    let ok = row("mr1-ok-single").strings[0];
    let symbols = codex32::unwrap(ok).unwrap();
    let cut = codex32::wrap(&symbols[..10]).unwrap();
    let (code, stdout, lines, stderr) = repair(&[&damage(&cut, 6)]);
    assert_eq!(code, Some(22), "{stderr}");
    assert_eq!(strings_of(&stdout), [cut.as_str()], "{stdout}");
    assert!(lines.is_empty(), "{stderr}");
    assert!(
        stderr.contains("warning: the corrected string passes the checksum but is not a card ("),
        "{stderr}"
    );
}

#[test]
fn versioning_repair_unread_set() {
    let r = row("mr1-version-2-set");
    let damaged = damage(r.strings[0], 8);
    let (code, stdout, lines, stderr) = repair(&[&damaged, r.strings[1]]);
    assert_eq!(code, Some(22), "{stderr}");
    assert_eq!(strings_of(&stdout), r.strings, "{stdout}");
    assert_eq!(
        lines,
        [format!("mr: repair: corrected, but {}", r.sentence)]
    );
    // R28: nothing corrected, nothing on stdout.
    let (code, stdout, lines, stderr) = repair(&r.strings);
    assert_eq!((code, stdout.as_str()), (Some(2), ""), "{stderr}");
    assert!(lines.is_empty(), "{stderr}");
    assert!(stderr.contains(r.sentence), "{stderr}");
    // A string its checksum cannot correct is refused as today.
    let mut lost = r.strings[1].to_owned();
    for at in [6, 9, 12, 15, 18, 21] {
        lost = damage(&lost, at);
    }
    let (code, stdout, lines, stderr) = repair(&[&damaged, &lost]);
    assert_eq!((code, stdout.as_str()), (Some(2), ""), "{stderr}");
    assert!(lines.is_empty(), "{stderr}");
}

#[test]
fn versioning_repair_complete_group_still_checked() {
    let two = row("mr1-ok-two-chunks").strings;
    let unread = row("mr1-version-2-set");
    let damaged = damage(unread.strings[0], 8);
    let want = format!("mr: repair: corrected, but {}", unread.sentence);
    let (code, stdout, lines, stderr) = repair(&[two[0], two[1], &damaged]);
    assert_eq!(code, Some(22), "{stderr}");
    assert_eq!(
        strings_of(&stdout),
        [two[0], two[1], unread.strings[0]],
        "{stdout}"
    );
    assert_eq!(lines, [want]);
    // One symbol of a slice changed, the checksum made again, one more
    // error: the correction leaves the wrong symbol, which the set shows.
    let mut symbols = codex32::unwrap(two[1]).unwrap();
    symbols[12] ^= 1;
    let wrong = damage(&codex32::wrap(&symbols).unwrap(), 20);
    let alone = mr(&["repair", two[0], &wrong]);
    assert_eq!(alone.status.code(), Some(2), "{}", err(&alone));
    let (code, stdout, lines, stderr) = repair(&[two[0], &wrong, &damaged]);
    assert_eq!((code, stdout.as_str()), (Some(2), ""), "{stderr}");
    assert!(lines.is_empty(), "{stderr}");
    assert_eq!(stderr, err(&alone), "today's refusal of the set");
    // A whole set that passes the set rules and is no card (its content
    // changed, framed soundly) is refused beside an unread string too.
    let no_card = [
        "mr1pltrxqgqypggyq74anyqqy94lpwgp908ve",
        "mr1pltrxqgxp0llllllll7pgzfxhwwpx3x4",
    ];
    let (code, stdout, lines, stderr) = repair(&[no_card[0], no_card[1], &damaged]);
    assert_eq!((code, stdout.as_str()), (Some(2), ""), "{stderr}");
    assert!(lines.is_empty(), "{stderr}");
    assert!(
        stderr.contains("the strings pass the checksum but are not a card (")
            && stderr.contains("against the engraving"),
        "{stderr}"
    );
}

/// A new file holding `text`, on Unix read only by its owner; its path.
fn private_file(name: &str, text: &str) -> String {
    use std::io::Write;
    let p = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("versioning-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&p);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&p)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .expect("write a private file");
    p.to_string_lossy().into_owned()
}

/// `a` without `flag` and the values after it, up to the next flag.
fn without(a: &[String], flag: &str) -> Vec<String> {
    let mut keep = Vec::new();
    let mut skip = false;
    for x in a {
        if x.starts_with("--") {
            skip = x == flag;
        }
        if !skip {
            keep.push(x.clone());
        }
    }
    keep
}

/// `a` with `more` after it.
fn plus(mut a: Vec<String>, more: &[&str]) -> Vec<String> {
    a.extend(more.iter().map(|s| (*s).to_owned()));
    a
}

/// The card `strings` through the library entry `name`, on a thread with the
/// library's stack; `Err` holds its refusal.
fn library_read(name: &str, strings: &[&str], network: mr_codec::Network) -> Result<(), String> {
    use mr_codec::api::{self, ChainRequest, CurrentRequest, LeadValue, TipRequest};
    let card: Vec<String> = strings.iter().map(|s| (*s).to_owned()).collect();
    let tip = TipRequest {
        height: 800_000,
        time: 1_800_000_000,
        accept_tip: false,
    };
    let min_lead = LeadValue {
        seconds: 30 * 86_400,
        text: "30".to_owned(),
    };
    let current = name == "api::current";
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            if current {
                let req = CurrentRequest {
                    min_lead_given: false,
                    card,
                    chain: ChainRequest::default(),
                    shape: None,
                    tip,
                    lead: min_lead.clone(),
                    min_lead,
                    slot: None,
                    beyond_horizon: false,
                };
                api::current(req, network)
                    .map(|_| ())
                    .map_err(|f| f.message)
            } else {
                let req = api::FirstReceivableEpochRequest {
                    card,
                    chain: ChainRequest::default(),
                    shape: None,
                    tip,
                    min_lead: 30,
                };
                api::first_receivable_epoch(req, network, &mut api::ScriptedIo::new(""))
                    .result
                    .map(|_| ())
                    .map_err(|f| f.message)
            }
        })
        .unwrap()
        .join()
        .unwrap()
}

/// R59: every `ms1`, `mk1`, `md1` and `mr1` row of the vector file through
/// the `mr` readers of it listed here, the card beside it a good one.
/// (`repair` of `mr1` has its own rows.)
#[test]
fn versioning_mr_readers() {
    use crate::m11_common::{Fx, args, seeds_arg};
    use crate::m13a_common::{Cr, run_with_stdin};
    use crate::m13b_common::{OH, Up};

    let fx = Fx::new(OH);
    let owners: Vec<_> = fx.owners.iter().collect();
    let seeds = seeds_arg(&owners);
    let card = fx.strings();
    let network = fx.network.to_string();
    let verify = |rest: &[&str]| {
        let mut a = vec!["--network", network.as_str()];
        a.extend_from_slice(rest);
        args("verify", &card, &a)
    };
    let up = {
        let mut a = Up::new(OH).args();
        let k = a.iter().position(|x| x == "--witness-descriptor").unwrap();
        a.drain(k..k + 2);
        a
    };
    let upgrade = |md1: &str| {
        let mut a = up.clone();
        a.extend(["--witness-md1".to_owned(), md1.to_owned()]);
        a
    };
    let good = card.join(" ");
    let good = good.as_str();
    let create = Cr::new(OH).args();
    // `upgrade` with its witness, a key and no other card attested.
    let witnessed = Up::new(OH).args();
    let child_up = || without(&witnessed, "--no-other-cards-on-these-paths");
    let key = Up::new(OH).record(0);
    // Each reader of a format: the run of `strings`.
    type Reader<'a> = Box<dyn Fn(&str, &[&str]) -> Vec<String> + 'a>;
    let readers: [(&str, &str, Reader); 8] = [
        (
            "ms1",
            "verify --seeds-file",
            Box::new(|id, s| {
                let file = private_file(&format!("{id}.seeds"), &format!("{}\n", s[0]));
                verify(&["--seeds-file", &file])
            }),
        ),
        (
            "ms1",
            "verify --seeds",
            Box::new(|_, s| verify(&["--seeds", s[0]])),
        ),
        (
            "ms1",
            "child",
            // The root is typed: the arguments here, the string on stdin.
            Box::new(|_, _| vec!["child".to_owned()]),
        ),
        (
            "mk1",
            "verify --keys",
            Box::new(|_, s| verify(&["--seeds", &seeds, "--keys", &s.join(" ")])),
        ),
        (
            "mk1",
            "verify --keys-file",
            Box::new(|id, s| {
                let file = private_file(&format!("{id}.keys"), &format!("{}\n", s.join(" ")));
                verify(&["--seeds", &seeds, "--keys-file", &file])
            }),
        ),
        (
            "md1",
            "verify --against",
            Box::new(|_, s| verify(&["--against", &s.join(" ")])),
        ),
        (
            "md1",
            "upgrade --witness-md1",
            Box::new(|_, s| upgrade(&s.join(" "))),
        ),
        (
            "md1",
            "upgrade",
            Box::new(|_, s| {
                let mut a = up.clone();
                // The fixture's md1 replaced by the row's strings.
                let at = a.iter().position(|x| x == "--network").unwrap();
                a.splice(1..at, s.iter().map(|s| (*s).to_owned()));
                a.extend(["--witness-md1".to_owned(), Up::new(OH).md1().join(" ")]);
                a
            }),
        ),
    ];

    let mut readers = Vec::from(readers);

    // The other `mr1` readers: the card's strings as they are (`strings`,
    // each an argument) and as one flag value (`one`).
    let at = ["--epoch", "0", "--slot", "0"];
    let tip = ["--height", "800000", "--time", "1800000000"];
    let positional: [(&str, &str, Vec<&str>); 9] = [
        ("decode", "decode", vec![]),
        ("verify", "verify", vec!["--digest", "0000000000000000"]),
        ("member", "member", [at, tip].concat()),
        (
            "address",
            "address",
            [&at[..], &["--index", "0"], &tip].concat(),
        ),
        ("current", "current", [&tip[..], &["--lead", "1"]].concat()),
        ("units", "units", vec![]),
        ("export", "export", vec![]),
        ("child", "child", vec![]),
        (
            "lost-or-stolen",
            "lost-or-stolen",
            [&tip[..], &["root"]].concat(),
        ),
    ];
    for (name, command, options) in positional {
        readers.push((
            "mr1",
            name,
            Box::new(move |_, s| {
                let mut a = vec![command.to_owned()];
                a = plus(a, &options);
                plus(a, s)
            }),
        ));
    }
    let shapes = private_file(
        "shapes",
        "template wsh(and_v(v:pk(@0/<0;1>/*),after(A+delta)))\nslots 0\n",
    );
    let flags: [(&str, &str, Vec<String>); 10] = [
        (
            "verify --card",
            "--card",
            plus(vec!["verify".into()], &card_args(&card)),
        ),
        (
            "lost-or-stolen --card",
            "--card",
            plus(
                plus(vec!["lost-or-stolen".into()], &card_args(&card)),
                &[&tip[..], &["root"]].concat(),
            ),
        ),
        (
            "lost-or-stolen --sibling",
            "--sibling",
            plus(
                plus(vec!["lost-or-stolen".into()], &card_args(&card)),
                &[&tip[..], &["root"]].concat(),
            ),
        ),
        (
            "create --addendum-to",
            "--addendum-to",
            plus(
                {
                    // No template: the shapes are the file's.
                    let mut a = without(&without(&create, "--preset"), "--keys");
                    a.remove(1);
                    a
                },
                &["--shapes", &shapes],
            ),
        ),
        ("create --supersedes", "--supersedes", create.clone()),
        (
            "create --card",
            "--card",
            plus(create.clone(), &["--supersedes", good]),
        ),
        (
            "create --sibling",
            "--sibling",
            without(&create, "--no-other-cards-on-these-paths"),
        ),
        ("create --bundle-card", "--bundle-card", create.clone()),
        ("upgrade --sibling", "--sibling", child_up()),
        (
            "verify --sibling",
            "--sibling",
            plus(
                plus(vec!["verify".into()], &card_args(&card)),
                &[
                    "--hot-record",
                    "B/12/0",
                    "--hot-key",
                    &key,
                    "--hot-parent-passphrase",
                    "no",
                ],
            ),
        ),
    ];
    for (name, flag, base) in flags {
        // An `md1` card may stand where these take a history card.
        if [
            "create --sibling",
            "create --bundle-card",
            "upgrade --sibling",
        ]
        .contains(&name)
        {
            let base = base.clone();
            readers.push((
                "md1",
                name,
                Box::new(move |_, s| plus(base.clone(), &[flag, &s.join(" ")])),
            ));
        }
        readers.push((
            "mr1",
            name,
            Box::new(move |_, s| plus(base.clone(), &[flag, &s.join(" ")])),
        ));
    }
    readers.push((
        "md1",
        "units",
        Box::new(|_, s| plus(vec!["units".into()], s)),
    ));
    readers.push((
        "mk1",
        "create --keys",
        Box::new(|_, s| {
            let mut a = create.clone();
            let k = a.iter().position(|x| x == "--keys").unwrap();
            a[k + 1] = s.join(" ");
            a
        }),
    ));
    readers.push((
        "mk1",
        "create --keys-file",
        Box::new(|id, s| {
            let file = private_file(&format!("{id}.ckeys"), &format!("{}\n", s.join(" ")));
            plus(without(&create, "--keys"), &["--keys-file", &file])
        }),
    ));
    readers.push((
        "mk1",
        "upgrade --keys",
        Box::new(|_, s| plus(without(&witnessed, "--keys"), &["--keys", &s.join(" ")])),
    ));
    readers.push((
        "mk1",
        "upgrade --sibling-keys",
        Box::new(|_, s| {
            plus(
                child_up(),
                &["--sibling", good, "--sibling-keys", &s.join(" ")],
            )
        }),
    ));
    readers.push((
        "ms1",
        "create --seeds",
        Box::new(|_, s| plus(create.clone(), &["--seeds", s[0]])),
    ));
    readers.push((
        "ms1",
        "create --seeds-file",
        Box::new(|id, s| {
            let file = private_file(&format!("{id}.cseeds"), &format!("{}\n", s[0]));
            plus(create.clone(), &["--seeds-file", &file])
        }),
    ));
    readers.push((
        "ms1",
        "create --root",
        // Typed, as `child`'s is.
        Box::new(|_, _| plus(create.clone(), &["--root", "-", "--root-first-card"])),
    ));

    readers.push((
        "mr1",
        "child --chain",
        Box::new(|_, s| {
            let mut a = plus(vec!["child".into()], &card_args(&card));
            a = plus(a, &["--check", "--card", &s.join(" ")]);
            a
        }),
    ));
    readers.push((
        "md1",
        "verify --against, parentage form",
        Box::new(|_, s| {
            plus(
                plus(vec!["verify".into()], &card_args(&card)),
                &[
                    "--hot-record",
                    "B/12/0",
                    "--hot-key",
                    &key,
                    "--hot-parent-passphrase",
                    "no",
                    "--against",
                    &s.join(" "),
                ],
            )
        }),
    ));
    readers.push((
        "mk1",
        "create --no-fingerprints --keys",
        Box::new(|_, s| {
            let mut a = create.clone();
            let k = a.iter().position(|x| x == "--keys").unwrap();
            a[k + 1] = s.join(" ");
            plus(a, &["--no-fingerprints"])
        }),
    ));

    // A version-rule text (T1 to T5).
    let says_version = |t: &str| {
        t.contains(" is not one this release reads")
            || t.contains("the strings say version")
            || t.contains("reserved bits are not 0")
    };
    let mut ran = std::collections::BTreeMap::new();
    let mut wrong = Vec::new();
    for (format, name, reader) in &readers {
        for line in VECTORS.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.get(1) != Some(format) {
                continue;
            }
            let id = f[0];
            let r = row(id);
            *ran.entry((*format, *name)).or_insert(0) += 1;
            // `want`: `None`, no version text; `Some("")`, any refusal.
            let mut one = |strings: &[&str], want: Option<&str>| {
                let a = reader(id, strings);
                let o = if *format == "ms1" && (*name == "child" || *name == "create --root") {
                    run_with_stdin(&a, &format!("{}\n\n\n\n", strings[0]))
                } else {
                    mr(&a)
                };
                let text = format!("{}{}", out(&o), err(&o));
                if *format == "ms1" {
                    let data = strings[0][3..].as_bytes();
                    if data
                        .windows(8)
                        .any(|w| text.contains(std::str::from_utf8(w).unwrap()))
                    {
                        wrong.push(format!("{name} {id}: echoes the string: {}", err(&o)));
                    }
                }
                let bad = match want {
                    None => says_version(&text),
                    Some("") => o.status.success(),
                    Some(sentence) => o.status.code() != Some(2) || !err(&o).contains(sentence),
                };
                if bad {
                    wrong.push(format!(
                        "{name} {id}: {:?} {}",
                        o.status.code(),
                        err(&o).trim_end()
                    ));
                }
            };
            match f[2] {
                "ok" => one(&r.strings, None),
                "any" => one(&r.strings, Some("")),
                "version" | "mismatch" | "field" | "kind" | "reserved" | "tie" => {
                    one(&r.strings, Some(r.sentence))
                }
                "repair" => {
                    one(&r.strings, Some(""));
                    one(&r.corrected, Some(r.sentence));
                }
                other => panic!("{id}: unknown result {other}"),
            }
        }
    }
    // The two library entries that read a card and that `mr` does not call.
    for name in ["api::current", "api::first_receivable_epoch"] {
        for line in VECTORS.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.get(1) != Some(&"mr1") {
                continue;
            }
            let id = f[0];
            let r = row(id);
            *ran.entry(("mr1", name)).or_insert(0) += 1;
            let mut one = |strings: &[&str], want: Option<&str>| {
                let got = library_read(name, strings, fx.network);
                let bad = match (want, &got) {
                    (None, Ok(())) => false,
                    (None, Err(e)) => says_version(e),
                    (Some(_), Ok(())) => true,
                    (Some(sentence), Err(e)) => !e.contains(sentence),
                };
                if bad {
                    wrong.push(format!("{name} {id}: {got:?}"));
                }
            };
            match f[2] {
                "ok" => one(&r.strings, None),
                "any" => one(&r.strings, Some("")),
                "version" | "mismatch" | "field" | "kind" | "reserved" | "tie" => {
                    one(&r.strings, Some(r.sentence))
                }
                "repair" => {
                    one(&r.strings, Some(""));
                    one(&r.corrected, Some(r.sentence));
                }
                other => panic!("{id}: unknown result {other}"),
            }
        }
    }
    let total: usize = ran.values().sum();
    println!("{total} (row, reader) pairs ran: {ran:?}");
    // Every row of each format, to every reader of it.
    let rows = |format: &str| match format {
        "md1" => 122,
        "mk1" => 120,
        "ms1" => 57,
        _ => 114,
    };
    let mut want = std::collections::BTreeMap::new();
    for (format, names) in [
        (
            "md1",
            &[
                "create --bundle-card",
                "create --sibling",
                "units",
                "upgrade",
                "upgrade --sibling",
                "upgrade --witness-md1",
                "verify --against",
                "verify --against, parentage form",
            ][..],
        ),
        (
            "mk1",
            &[
                "create --keys",
                "create --keys-file",
                "create --no-fingerprints --keys",
                "upgrade --keys",
                "upgrade --sibling-keys",
                "verify --keys",
                "verify --keys-file",
            ],
        ),
        (
            "mr1",
            &[
                "address",
                "api::current",
                "api::first_receivable_epoch",
                "child",
                "child --chain",
                "create --addendum-to",
                "create --bundle-card",
                "create --card",
                "create --sibling",
                "create --supersedes",
                "current",
                "decode",
                "export",
                "lost-or-stolen",
                "lost-or-stolen --card",
                "lost-or-stolen --sibling",
                "member",
                "units",
                "upgrade --sibling",
                "verify",
                "verify --card",
                "verify --sibling",
            ],
        ),
        (
            "ms1",
            &[
                "child",
                "create --root",
                "create --seeds",
                "create --seeds-file",
                "verify --seeds",
                "verify --seeds-file",
            ],
        ),
    ] {
        for name in names {
            want.insert((format, *name), rows(format));
        }
    }
    assert_eq!(ran, want);
    assert!(
        wrong.is_empty(),
        "{} of {total} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// `mr1-ok-single`'s header, with the path convention off (so the md1 keeps
/// its own paths), over the md1 card `id`'s payload.
fn carrying(id: &str) -> String {
    let (bytes, n) = md_codec::codex32::unwrap_string(row(id).strings[0]).unwrap();
    let bits: Vec<bool> = (0..n)
        .map(|i| (bytes[i / 8] >> (7 - i % 8)) & 1 == 1)
        .collect();
    let symbols = codex32::unwrap(row("mr1-ok-single").strings[0]).unwrap();
    let mut h = header::decode(&symbols, &CardRows).unwrap().header;
    h.path_convention = false;
    let mut data = h.encode(&CardRows).unwrap().to_symbols();
    data.extend(
        bits.chunks(5)
            .map(|c| (0..5).fold(0u8, |a, i| (a << 1) | u8::from(c.get(i) == Some(&true)))),
    );
    codex32::wrap(&data).unwrap()
}

#[test]
fn versioning_mr_carried_md1() {
    use crate::m11_common::Fx;
    use crate::m13a_common::Cr;
    use crate::m13b_common::OH;
    let create = Cr::new(OH).args();
    let good = Fx::new(OH).strings().join(" ");
    let shapes = private_file(
        "carry-shapes",
        "template wsh(and_v(v:pk(@0/<0;1>/*),after(A+delta)))\nslots 0\n",
    );
    let mut add = without(&without(&create, "--preset"), "--keys");
    add.remove(1);
    for (id, sentence) in [
        (
            "md1-version-2-single",
            "md1 version 2 is not one this release reads (it reads 1)",
        ),
        (
            "md1-field-4-single",
            "md1 field 0x04 is not one this release reads",
        ),
    ] {
        let s = carrying(id);
        for (flag, base) in [
            ("--addendum-to", plus(add.clone(), &["--shapes", &shapes])),
            ("--supersedes", create.clone()),
            ("--card", plus(create.clone(), &["--supersedes", &good])),
            (
                "--sibling",
                without(&create, "--no-other-cards-on-these-paths"),
            ),
        ] {
            let o = mr(&plus(base, &[flag, &s]));
            assert_eq!(o.status.code(), Some(2), "{id} {flag}: {}", err(&o));
            assert!(err(&o).contains(sentence), "{id} {flag}: {}", err(&o));
        }
        let at = ["--epoch", "0", "--slot", "0"];
        let tip = ["--height", "800000", "--time", "1800000000"];
        let digest = ["--digest", "0000000000000000"];
        let commands: [(&str, Vec<&str>); 10] = [
            ("verify", digest.to_vec()),
            ("decode", vec![]),
            ("repair", vec![]),
            ("member", [at, tip].concat()),
            ("address", [&at[..], &["--index", "0"], &tip].concat()),
            ("current", [&tip[..], &["--lead", "1"]].concat()),
            ("units", vec![]),
            ("export", vec![]),
            ("child", vec![]),
            ("lost-or-stolen", [&tip[..], &["root"]].concat()),
        ];
        for (command, options) in commands {
            let mut args = vec![command];
            args.extend(options);
            args.push(&s);
            let o = mr(&args);
            assert_eq!(o.status.code(), Some(2), "{id} {command}: {}", err(&o));
            assert!(err(&o).contains(sentence), "{id} {command}: {}", err(&o));
            assert!(
                !err(&o).contains("--network"),
                "{id} {command}: {}",
                err(&o)
            );
        }
    }
}

#[test]
fn versioning_repair_mismatch_preserves_both_positions() {
    let damaged = damage(row("mr1-version-2-set").strings[0], 8);
    let two = row("mr1-ok-two-chunks").strings;
    let four = row("mr1-ok-four-chunks").strings;
    let (code, stdout, _, stderr) = repair(&[&damaged, two[0], four[1]]);
    assert_eq!((code, stdout.as_str()), (Some(2), ""));
    assert!(
        stderr.contains("string 2") && stderr.contains("but string 1 of the set"),
        "{stderr}"
    );
}

#[test]
fn versioning_repair_warns_about_incomplete_readable_group() {
    let damaged = damage(row("mr1-version-2-set").strings[0], 8);
    let four = row("mr1-ok-four-chunks").strings;
    for n in [1, 2] {
        let mut args = four[..n].to_vec();
        args.push(&damaged);
        let (code, _, _, stderr) = repair(&args);
        assert_eq!(code, Some(22), "{stderr}");
        assert!(
            stderr.contains("missing") && stderr.contains("4 chunks"),
            "{stderr}"
        );
    }
}

#[test]
fn versioning_repair_warns_about_invalid_readable_string() {
    let damaged = damage(row("mr1-version-2-set").strings[0], 8);
    let short = codex32::wrap(&[mr_codec::layout::VERSION]).unwrap();
    let (code, _, _, stderr) = repair(&[&short, &damaged]);
    assert_eq!(code, Some(22), "{stderr}");
    assert!(stderr.contains("not a card"), "{stderr}");
}

#[test]
fn split_key_values_report_unread_version() {
    let known = row("mk1-ok-set");
    let newer = row("mk1-version-2-set");
    let fx = crate::m11_common::Fx::new(crate::m13b_common::OH);
    for i in 0..2 {
        let mut parts = known.strings.clone();
        parts[i] = newer.strings[i];
        let mut rest = vec!["--network", "testnet", "--keys"];
        rest.extend(parts);
        let o = mr(&crate::m11_common::args("verify", &fx.strings(), &rest));
        assert_eq!(o.status.code(), Some(2), "{}", err(&o));
        assert!(err(&o).contains(newer.sentence), "{}", err(&o));
    }
}
