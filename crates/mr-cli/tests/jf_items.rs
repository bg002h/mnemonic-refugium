//! Journeys fix log, items 2-17 (phase JF, errata E51): the rows of the
//! Important and Minor items of the 2026-10-01 software journeys
//! (`/mnt/project-files/journeys/FIXLIST.md`). Each batch appends its rows.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m12_common::*;
use mr_codec::Network;
use mr_codec::export as ex;
use mr_codec::header::{ChildLength, Purpose};
use mr_codec::rows::Preset;

// ---- items 3, 4, 5: `export` (journeys J3 F1/F3, J4 F8, J6 F2, J7 F2/F11) ----

/// A fresh path for a heir file, under the test target dir.
fn heir_path(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("jf-items");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    p
}

/// A path as `export` writes it, from the master.
fn m_path(p: &bitcoin::bip32::DerivationPath) -> String {
    let s = p.to_string();
    if s.starts_with('m') {
        s
    } else {
        format!("m/{s}")
    }
}

/// What a run that scans nothing must not print: a scan call or the
/// "a scan that finds nothing" footer (item 3).
#[track_caller]
fn no_scan_printed(o: &std::process::Output) {
    lacks(o, "scantxoutset start");
    lacks(o, "a scan that finds nothing is not proof of absence");
}

#[test]
fn jf3_export_zero_descriptors_exit_1() {
    // Seat 1's plate lost (J7 F2, J4 F8): nothing to scan is a refusal,
    // exit 1, and the heir file is not written (J3 F3).
    let fx = Fx::new(OH);
    let path = heir_path("zero.txt");
    let ps = path.to_string_lossy().into_owned();
    let p0 = fx.plate(0);
    let o = export_tip(
        &fx,
        &["--keys", &p0, "--no-child-discovery", "--heir-file", &ps],
    );
    code(&o, 2);
    no_scan_printed(&o);
    assert!(!path.exists(), "no heir file is written");
    assert!(
        err(&o).contains("mr: nothing to export: no descriptor"),
        "{}",
        err(&o)
    );
    has(&o, "no heir file is written (`--heir-file`)");
    lacks(&o, "heir file written");
    // A seed without its plate: seat 0 from seed A, seat 1 missing.
    let s = seeds(&fx, &[0]);
    let o = export_tip(&fx, &["--seeds", &s, "--no-child-discovery"]);
    code(&o, 2);
    no_scan_printed(&o);
    // The undecided-only run scans nothing either (spec §7: it "emits
    // nothing and says so"): the same refusal, its remedies named.
    let mut sh = Fx::new(OLDER).no_fingerprints();
    sh.shared_path = true;
    let p = plates(&sh);
    let o = export(&sh, &["--keys", &p[0], &p[1]]);
    code(&o, 8);
    has(&o, "seats @0, @1 are undecided");
    has(&o, "rerun with `--try-seatings`");
    no_scan_printed(&o);
    // With every plate the run succeeds as before.
    code(&export_plates(&fx, &["--no-child-discovery"]), 0);
}

#[test]
fn jf3_export_missing_seat_named() {
    // Each missing seat is named with what fills it: its letter, its
    // fingerprint (a Fingerprints TLV card), its origin path, and the flags.
    let fx = Fx::new(OH);
    let p0 = fx.plate(0);
    let o = export_tip(&fx, &["--keys", &p0, "--no-child-discovery"]);
    code(&o, 2);
    let fp1 = fx.owners[1]
        .seed()
        .unwrap()
        .master_fingerprint()
        .to_string();
    let path1 = m_path(&fx.path(1));
    has(
        &o,
        &format!(
            "card 1: seat @1 (letter B, fingerprint {fp1}, origin {path1}) is missing: give its mk1 plate with `--keys`, or seed B with `--seeds`"
        ),
    );
    lacks(&o, "seat @0 (letter A");
    // Two seats missing: both named, one line each.
    let fx = Fx::new(MULTI).no_fingerprints();
    let p0 = fx.plate(0);
    let o = export(&fx, &["--keys", &p0]);
    code(&o, 2);
    for (i, l) in [(1, 'B'), (2, 'C')] {
        has(
            &o,
            &format!(
                "card 1: seat @{i} (letter {l}, origin {}) is missing: give its mk1 plate with `--keys`, or seed {l} with `--seeds`",
                m_path(&fx.path(i))
            ),
        );
    }
    // The hot seat names its parent and `--child` (§5c, §7 "Restoring the
    // cheap hot wallet").
    let fx = hot_fx();
    let p: Vec<String> = (0..3).map(|i| fx.plate(i)).collect();
    let o = export(&fx, &["--keys", &p[0], &p[1], &p[2]]);
    code(&o, 2);
    has(
        &o,
        "the hot child 24/0 of seed A: give seed A with `--seeds`, or the child's own words with `--seeds` and `--child N=A/24/0`",
    );
}

#[test]
fn jf3_export_wrong_network_plates_exit_1() {
    // Plates made for another network sit at another coin type: set aside,
    // the seats missing, and the refusal points at `--network` (J7 F11).
    let fx = Fx::new(OH);
    let main = Fx::new(OH).network(Network::Main);
    let k0 = main.plate(0);
    let k1 = main.plate(1);
    let o = export_tip(&fx, &["--keys", &k0, &k1, "--no-child-discovery"]);
    code(&o, 2);
    no_scan_printed(&o);
    has(&o, "card 1: seat @0 (letter A");
    has(&o, "card 1: seat @1 (letter B");
    // Spec PR 63 (9)(a): each plate's set-aside line is folded into its
    // seat's note, which names the network, so no plate is set aside above.
    has(
        &o,
        "these plates are for mainnet; rerun with `--network main`",
    );
    has(
        &o,
        "plate 1 at m/270028'/0'/0' is this seat's path on mainnet",
    );
    lacks(&o, "plates were set aside (above)");
}

/// The refusal's remedy for a user who wants only the bundle or discovery
/// accounts: an entry `--next` target narrows the run to it (spec §7
/// L10702-10731, "The child-entry form also names a discovery account").
const ACCOUNTS_ALONE: &str = "the bundle and discovery accounts are never used for seating, so they do not stand in for its members: to scan one of them alone, name it with `--next 0:ENTRY` (an entry as the checklist prints it, or a discovery account's `LETTER/LEN/I:P:0`)";

#[test]
fn jf3_export_unscanned_card_exit_1() {
    // Seeds given, the child discovery scan on (the default): the run has
    // discovery accounts, but the card's members are not among them. The
    // accounts are "never used for seating" (spec L10444-10445), so they do
    // not make the run a scan of the card: refused, exit 1, the missing
    // seat named, no call, no footer, no heir file (review r1-I-2).
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0]);
    let path = heir_path("unscanned.txt");
    let ps = path.to_string_lossy().into_owned();
    let o = export_tip(&fx, &["--seeds", &s, "--heir-file", &ps]);
    code(&o, 2);
    no_scan_printed(&o);
    assert!(!path.exists(), "no heir file is written");
    has(&o, "card 1: seat @1 (letter B");
    let e = err(&o);
    assert!(
        e.contains("mr: nothing to export for card 1: no member of it derives from the keys and seeds given (each missing seat is named above)"),
        "{e}"
    );
    assert!(e.contains(ACCOUNTS_ALONE), "{e}");
    assert!(e.contains("no heir file is written (`--heir-file`)"), "{e}");
    lacks(&o, "members are not scanned");
    // With `--heir-file` the remedy says to drop it: a `--next` target is
    // refused beside it, the file covering the whole run (review r2-M-1).
    assert!(
        e.contains(&format!(
            "{ACCOUNTS_ALONE}, without `--heir-file`, which covers the whole run"
        )),
        "{e}"
    );
    let o = export_tip(&fx, &["--seeds", &s]);
    code(&o, 2);
    assert!(err(&o).contains(ACCOUNTS_ALONE), "{}", err(&o));
    lacks(&o, "without `--heir-file`");
    // The remedy works: a discovery account named by `--next` is scanned
    // alone, exit 0, and no member of the card is emitted.
    let o = export_tip(&fx, &["--seeds", &s, "--next", "0:A/24/0:86:0"]);
    code(&o, 0);
    assert!(lines_with(&out(&o), "member (").is_empty());
    assert!(!json_args(&out(&o)).is_empty(), "{}", out(&o));
}

#[test]
fn jf3_export_history_discovery_only_exit_1() {
    // `--history` leaves the discovery accounts out (spec L10433): a run
    // whose only descriptors were those scans nothing under it and is
    // refused like any empty run (review r1-I-1), not reported as a scan.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0]);
    let o = export_tip(&fx, &["--seeds", &s, "--history"]);
    code(&o, 2);
    no_scan_printed(&o);
    lacks(&o, "importdescriptors");
    assert!(err(&o).contains("mr: nothing to export"), "{}", err(&o));
    // The refusal says why the discovery accounts are not scanned, and how
    // to scan one's history (review r2-N-2).
    assert!(
        err(&o).contains("; `--history` leaves the discovery accounts out: to scan one's history, name it with `--next 0:LETTER/LEN/I:P:0`"),
        "{}",
        err(&o)
    );
    // Without `--history` that sentence is not there.
    let o = export_tip(&fx, &["--seeds", &s]);
    code(&o, 2);
    lacks(&o, "`--history` leaves the discovery accounts out");
}

#[test]
fn jf3_export_history_next_heir_file_caveat() {
    // Review r3-N-3: with `--heir-file`, the `--history` sentence's
    // `--next 0:…` remedy says it runs without `--heir-file` (a `--next`
    // target is refused beside it), as the accounts sentence does.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0]);
    let path = heir_path("history-caveat.txt");
    let ps = path.to_string_lossy().into_owned();
    let o = export_tip(&fx, &["--seeds", &s, "--history", "--heir-file", &ps]);
    code(&o, 2);
    assert!(
        err(&o).contains("; `--history` leaves the discovery accounts out: to scan one's history, name it with `--next 0:LETTER/LEN/I:P:0`, without `--heir-file`, which covers the whole run"),
        "{}",
        err(&o)
    );
    assert!(!path.exists(), "no heir file");
}

#[test]
fn jf3_export_refused_no_discovery_count() {
    // A refused run prints no discovery count line: it would quote a scan
    // the run does not print (review r2-N-4). A run that scans prints it.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0]);
    let o = export_tip(&fx, &["--seeds", &s]);
    code(&o, 2);
    lacks(&o, "child discovery: ");
    let o = export_tip(&fx, &["--seeds", &seeds(&fx, &[0, 1])]);
    code(&o, 0);
    has(&o, "child discovery: ");
}

#[test]
fn jf3_export_zero_member_card_warned() {
    // Two cards: card 1's only `--next` target is a member past its slot's
    // last valid epoch (slot 1 ends at epoch 20), card 2's is valid. The
    // run scans card 2 and says why card 1 has no member, on stdout and as
    // a warning (review r2-M-2; r1-M-4 said so only for an empty run).
    let one = Fx::new(OH)
        .axis(mr_codec::eval::EpochAxis {
            delta_height: Some(16_384),
            ..HEIGHT
        })
        .rows(&["keep shift:+30420"]);
    let two = Fx::new(OH);
    let d1 = one.card().digest().to_hex()[..8].to_owned();
    let d2 = two.card().digest().to_hex()[..8].to_owned();
    let t1 = format!("0:{d1}:21/1");
    let t2 = format!("0:{d2}:0/0");
    let mut rest: Vec<String> = vec!["--card".into(), two.strings().join(" "), "--keys".into()];
    rest.extend(plates(&one));
    rest.extend(["--next".into(), t1, "--next".into(), t2]);
    let v: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&one, &v);
    code(&o, 0);
    let line = "card 1: no member the `--next` targets name is valid";
    assert!(out(&o).contains(line), "{}", out(&o));
    assert!(err(&o).contains(line), "a warning too: {}", err(&o));
    has(&o, &format!("member (0, 0) [card {d2}]"));
    lacks(&o, "card 2: no member");
}

#[test]
fn jf3_export_zero_members_named() {
    // Every member a run names is invalid (slot 1's last valid epoch is
    // 20, spec §5a's epoch-21 vector): the refusal says why (review
    // r1-M-4).
    let fx = Fx::new(OH)
        .axis(mr_codec::eval::EpochAxis {
            delta_height: Some(16_384),
            ..HEIGHT
        })
        .rows(&["keep shift:+30420"]);
    let o = export_plates(&fx, &["--next", "0:21/1"]);
    code(&o, 2);
    no_scan_printed(&o);
    has(&o, "card 1: no member the `--next` targets name is valid");
    assert!(
        err(&o).contains("(each card's cause is named above)"),
        "{}",
        err(&o)
    );
}

/// The JSON text of every printed call.
fn json_args(text: &str) -> Vec<String> {
    call_blocks(text).into_iter().map(|(_, j)| j).collect()
}

/// The printed call lines, in order: what a user copies.
fn call_lines(text: &str) -> Vec<String> {
    call_blocks(text)
        .into_iter()
        .map(|(c, j)| format!("{CALL_FEED}{j}' | {c}"))
        .collect()
}

/// Every printed call is the stdin form (errata E51 item 4, owner ruling
/// 2026-10-01; review r3-I-1): one line, `printf '%s\n' '<json>' |
/// bitcoin-cli [<wallet>] -stdin <command>`, its JSON array whole in the
/// single quotes, with no `'` or `\` in it (fish's only escapes there);
/// Core's `-stdin` appends each stdin line as one more argument
/// (`bitcoin-cli.cpp` `CommandLineRPC`), so the JSON is the call's last
/// argument. Returns the number of calls.
#[track_caller]
fn stdin_form(text: &str) -> usize {
    let mut n = 0;
    for (cmd, json) in call_blocks(text) {
        assert!(
            cmd == "bitcoin-cli -testnet -rpcclienttimeout=0 -stdin scantxoutset start"
                || cmd
                    == "bitcoin-cli -testnet -rpcclienttimeout=0 -rpcwallet=WALLET_NAME -stdin importdescriptors",
            "not the stdin form: {cmd}"
        );
        assert!(json.starts_with('[') && json.ends_with(']'));
        let v: serde_json::Value = serde_json::from_str(&json).expect("one JSON text");
        assert!(!v.as_array().unwrap().is_empty());
        n += 1;
    }
    assert!(n > 0, "no calls in:\n{text}");
    n
}

/// The spec's 3-of-5 with two heirs (corpus M3), under the classic preset
/// (S = 18): the J3 F1 card, its heir deadline `after(<after>)`.
fn three_of_five(after: u32) -> Fx {
    let mut fx = Fx::new(&format!(
        "wsh(or_d(thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),or_i(and_v(v:pkh(@5),older(65535)),and_v(v:pkh(@6),after({after})))))"
    ));
    fx.preset = Some(Preset::Classic);
    fx
}

/// The number in "this run: N descriptors".
fn run_descs(text: &str) -> usize {
    let l = lines_with(text, "this run: ");
    let n = l[0]["this run: ".len()..]
        .split(' ')
        .next()
        .unwrap()
        .replace(',', "");
    n.parse().unwrap()
}

#[test]
fn jf4_export_scan_call_stdin_form() {
    // J3 F1, owner ruling 2026-10-01: the default scan of the 3-of-5
    // preset printed 289,555-byte calls as one shell argument, which
    // `execve` refuses (E2BIG). The calls now read their JSON from stdin,
    // fed by the `printf` builtin (review r3-I-1), so a call keeps up to 1,000 descriptors
    // (1,000,000 scripts): this run's descriptors are one main call and one
    // probe call, on stdout and in the heir file alike.
    let fx = three_of_five(1_260_000);
    let path = heir_path("3of5.txt");
    let ps = path.to_string_lossy().into_owned();
    let o = export_plates(&fx, &["--heir-file", &ps]);
    code(&o, 0);
    let t = out(&o);
    assert_eq!(stdin_form(&t), 2, "one main and one probe call");
    let n = run_descs(&t);
    assert!((200..=1000).contains(&n), "{n} descriptors");
    let main = descs_at(&t, [0, 999]);
    let probe = descs_at(&t, [900, 999]);
    assert_eq!(main.len(), n);
    assert_eq!(probe, main);
    let mut u = main.clone();
    u.sort();
    u.dedup();
    assert_eq!(u.len(), n, "each descriptor once");
    has(
        &o,
        &format!(
            "main call 1 of 1: {} descriptors, {} scripts",
            fmt_n(n),
            fmt_n(n * 1000)
        ),
    );
    has(&o, &format!("probe call 1 of 1: {} descriptors", fmt_n(n)));
    has(&o, "in 1 main call and ");
    // The heir file holds the same calls, in the same form.
    let h = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(stdin_form(&h), 2);
    assert_eq!(call_lines(&h), call_lines(&t));
}

/// `n` with comma thousands separators.
fn fmt_n(n: usize) -> String {
    mr_codec::tip::fmt_int(n as i128)
}

/// The descriptors of `three_of_five(497_870_000)`'s exhaustive run: 41
/// epochs of 36, pinned by `jf4_export_exhaustive_calls_1000` and used by
/// its `--history` half.
const EXHAUSTIVE_DESCS: usize = 41 * 36;

#[test]
fn jf4_export_exhaustive_calls_1000() {
    // `--exhaustive` (every call of J3's exhaustive run was over 1 MB), and
    // with `--history` the Core rescan's `importdescriptors` calls: each
    // call holds up to 1,000 descriptors (a probe call 10,000), split by
    // the script count alone. A card whose last valid epoch is 40 (its
    // deadline 2,130,000 blocks under the 500,000,000 bound, Δ = 52,560)
    // makes 41 epochs of 36 descriptors: two main calls.
    let fx = three_of_five(497_870_000);
    let p = plates(&fx);
    let mut a: Vec<&str> = vec!["--keys"];
    a.extend(p.iter().map(String::as_str));
    a.push("--exhaustive");
    let o = export(&fx, &a);
    code(&o, 0);
    let t = out(&o);
    has(&o, "epochs 0 … 40 (--exhaustive: every valid epoch)");
    let n = run_descs(&t);
    assert_eq!(n, EXHAUSTIVE_DESCS, "41 epochs of 36 descriptors");
    let mains = n.div_ceil(1000);
    let probes = n.div_ceil(10_000);
    assert_eq!(stdin_form(&t), mains + probes);
    assert_eq!(lines_with(&t, "main call ").len(), mains);
    assert_eq!(lines_with(&t, "probe call ").len(), probes);
    let sizes: Vec<usize> = calls(&t, "scantxoutset")
        .iter()
        .map(|c| c.as_array().unwrap().len())
        .collect();
    assert!(sizes[..mains - 1].iter().all(|&s| s == 1000), "{sizes:?}");
    assert_eq!(descs_at(&t, [0, 999]).len(), n);
    assert_eq!(descs_at(&t, [900, 999]).len(), n);
}

#[test]
fn jf4_export_exhaustive_history_imports_1000() {
    // `jf4_export_exhaustive_calls_1000`'s `--history` half, split out so
    // the two `export --exhaustive` runs go side by side (the `--history`
    // run is the slower one):
    // the Core rescan's `importdescriptors` calls hold up to 1,000
    // descriptors each, every descriptor imported once.
    let fx = three_of_five(497_870_000);
    let p = plates(&fx);
    let mut a: Vec<&str> = vec!["--keys"];
    a.extend(p.iter().map(String::as_str));
    a.extend(["--exhaustive", "--history"]);
    let o = export(&fx, &a);
    code(&o, 0);
    let t = out(&o);
    // The `--history` run prints no scan calls: its descriptor count is the
    // one the first half pins.
    let n = EXHAUSTIVE_DESCS;
    let mains = n.div_ceil(1000);
    let imports = calls(&t, "importdescriptors");
    assert_eq!(stdin_form(&t), imports.len());
    assert_eq!(imports.len(), mains, "1,000 descriptors an import");
    let sum: usize = imports.iter().map(|c| c.as_array().unwrap().len()).sum();
    assert_eq!(sum, n, "every descriptor imported once");
    has(
        &o,
        &format!("import 1 of {mains}: 1,000 descriptors, 1,000,000 scripts"),
    );
}

/// The stub `bitcoin-cli`'s directory: the stub records its arguments and
/// its stdin. Written once per test process, under a temporary name, synced,
/// closed and renamed into place, so no later write holds it open (review
/// r3-N-4: exec of a file open for writing fails with ETXTBSY).
#[cfg(unix)]
fn stub_dir() -> &'static std::path::Path {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        use std::io::Write;
        use std::os::unix::fs::PermissionsExt;
        let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("jf4-stub");
        std::fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join(format!("bitcoin-cli.{}.tmp", std::process::id()));
        {
            let mut f = std::fs::File::create(&tmp).unwrap();
            f.write_all(
                b"#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$STUB_OUT.args\"\ncat > \"$STUB_OUT.stdin\"\n",
            )
            .unwrap();
            f.set_permissions(std::fs::Permissions::from_mode(0o755))
                .unwrap();
            f.sync_all().unwrap();
        }
        std::fs::rename(&tmp, dir.join("bitcoin-cli")).unwrap();
        dir
    })
}

/// Every shell a printed call must run in (review r3-I-1: bash, zsh, dash
/// as `sh`, and fish, the owner's), each with the flags that keep the
/// user's start-up files out.
#[cfg(unix)]
const SHELLS: [(&str, &[&str]); 4] = [
    ("sh", &[]),
    ("bash", &["--norc", "--noprofile"]),
    ("zsh", &["-f"]),
    ("fish", &["--no-config"]),
];

/// The shells installed here that a printed call must run in: [`SHELLS`],
/// less those not installed, and `MR_REQUIRE_SHELLS` (comma-separated,
/// e.g. `fish,zsh`; review r4-M-2) names shells that must be there.
#[cfg(unix)]
fn shells() -> Vec<(&'static str, &'static [&'static str])> {
    let required = std::env::var("MR_REQUIRE_SHELLS").unwrap_or_default();
    let v = pick_shells(&SHELLS, &required_shells(&required));
    assert_eq!(v.first().map(|s| s.0), Some("sh"), "sh is installed");
    v
}

/// The names in a `MR_REQUIRE_SHELLS` value.
#[cfg(unix)]
fn required_shells(v: &str) -> Vec<&str> {
    v.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// `all`'s shells that run `-c true`. A shell is left out only when it is
/// not installed (its spawn fails NotFound); one that is installed but
/// fails, or a `required` one not installed, panics (review r4-N-2,
/// r4-M-2).
#[cfg(unix)]
fn pick_shells(
    all: &[(&'static str, &'static [&'static str])],
    required: &[&str],
) -> Vec<(&'static str, &'static [&'static str])> {
    for r in required {
        assert!(
            all.iter().any(|(sh, _)| sh == r),
            "MR_REQUIRE_SHELLS names {r:?}, which is no shell of the row"
        );
    }
    all.iter()
        .copied()
        .filter(|(sh, flags)| {
            let run = std::process::Command::new(sh)
                .args(*flags)
                .args(["-c", "true"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
            match run {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    assert!(
                        !required.contains(sh),
                        "{sh} is required (MR_REQUIRE_SHELLS) but not installed"
                    );
                    false
                }
                Err(e) => panic!("{sh} is installed but does not start: {e}"),
                Ok(s) => {
                    assert!(s.success(), "{sh} {flags:?} -c true fails: {s}");
                    true
                }
            }
        })
        .collect()
}

/// Runs `script` as `shell` reads a pasted script, from its stdin (so no
/// part of it is an `execve` argument), with `PATH` and the stub's record
/// path. A stub busy at exec (exit 126, review r3-N-4) is retried.
#[cfg(unix)]
fn run_in(
    shell: (&str, &[&str]),
    script: &str,
    path: &str,
    rec: &std::path::Path,
) -> std::process::Output {
    use std::io::Write;
    let mut tries = 0;
    loop {
        let mut c = std::process::Command::new(shell.0)
            .args(shell.1)
            .env("PATH", path)
            .env("STUB_OUT", rec)
            .env("XDG_CONFIG_HOME", rec.parent().unwrap())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("the shell runs");
        c.stdin
            .take()
            .unwrap()
            .write_all(format!("{script}\n").as_bytes())
            .unwrap();
        let o = c.wait_with_output().unwrap();
        tries += 1;
        if o.status.code() == Some(126) && tries < 5 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            continue;
        }
        return o;
    }
}

#[test]
fn jf4_export_printed_call_runs_in_sh() {
    // What the user pastes is what Core gets: each printed call line, read
    // as a script by every shell installed here (`sh`, and bash, zsh and
    // fish where present; review r3-I-1), starts `bitcoin-cli` with
    // `-stdin <command>` on its command line and the JSON, unexpanded (in
    // single quotes, fed by the `printf` builtin), as its one stdin line. A
    // stub `bitcoin-cli` records both. The `WALLET_NAME` placeholder is the
    // user's to replace, and inert in every shell when they do not (run
    // here unedited).
    #[cfg(unix)]
    {
        let dir = stub_dir();
        let fx = three_of_five(499_800_000);
        let p = plates(&fx);
        let mut a: Vec<&str> = vec!["--keys"];
        a.extend(p.iter().map(String::as_str));
        a.extend(["--exhaustive", "--history"]);
        let path = heir_path("stub.txt");
        let ps = path.to_string_lossy().into_owned();
        a.extend(["--heir-file", &ps]);
        let o = export(&fx, &a);
        code(&o, 0);
        let h = std::fs::read_to_string(&path).unwrap();
        let path_env = format!(
            "{}:{}",
            dir.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let shells = shells();
        let mut seen = (0, 0);
        for text in [out(&o), h] {
            for ((cmd, json), line) in call_blocks(&text).into_iter().zip(call_lines(&text)) {
                for &shell in &shells {
                    let rec = dir.join(format!("rec-{}", shell.0));
                    let o = run_in(shell, &line, &path_env, &rec);
                    assert!(
                        o.status.success(),
                        "{}: {}",
                        shell.0,
                        String::from_utf8_lossy(&o.stderr)
                    );
                    let args = std::fs::read_to_string(rec.with_extension("args")).unwrap();
                    let stdin = std::fs::read_to_string(rec.with_extension("stdin")).unwrap();
                    if cmd.contains("importdescriptors") {
                        assert_eq!(
                            args,
                            "-testnet\n-rpcclienttimeout=0\n-rpcwallet=WALLET_NAME\n-stdin\nimportdescriptors\n",
                            "{}",
                            shell.0
                        );
                    } else {
                        assert_eq!(
                            args, "-testnet\n-rpcclienttimeout=0\n-stdin\nscantxoutset\nstart\n",
                            "{}",
                            shell.0
                        );
                    }
                    assert_eq!(
                        stdin,
                        format!("{json}\n"),
                        "{}: one line, unexpanded",
                        shell.0
                    );
                    let _ = std::fs::remove_file(rec.with_extension("args"));
                    let _ = std::fs::remove_file(rec.with_extension("stdin"));
                }
                if cmd.contains("importdescriptors") {
                    seen.1 += 1;
                } else {
                    seen.0 += 1;
                }
            }
        }
        // Under `--history` stdout has the import and the heir file the quick
        // scan's main and probe calls and the import.
        assert_eq!(seen, (2, 2));
    }
}

/// The note printed before the calls (review r3-M-1).
const SCRIPT_NOTE: &str = "each call below is one line, for bash, zsh, sh or fish; an interactive shell can cut a long pasted line short (dash cuts it at 4,095 bytes), so do not paste it: `grep '^printf ' FILE > calls.sh` copies the call lines from FILE, the heir file or this output saved with `> FILE`; delete the lines you do not want run, replace WALLET_NAME, and run `sh calls.sh` or `fish calls.sh`; do not run the heir file itself, which is not a script";

/// The same note where no call holds `WALLET_NAME` (a quick scan without
/// `--history`; errata E52 R2-33).
fn script_note_plain() -> String {
    SCRIPT_NOTE.replace(", replace WALLET_NAME, and run", ", and run")
}

/// The note is printed once in `text`, before its first call line: with
/// the wallet's name to replace when `history`.
#[track_caller]
fn note_before_calls(text: &str, history: bool) {
    let t = text.replace("\r\n", "\n");
    let lines: Vec<&str> = t.lines().collect();
    let want = if history {
        SCRIPT_NOTE.to_owned()
    } else {
        script_note_plain()
    };
    let notes: Vec<usize> = (0..lines.len()).filter(|&i| lines[i] == want).collect();
    let first = lines
        .iter()
        .position(|l| l.starts_with(CALL_FEED))
        .expect("a call");
    assert_eq!(notes.len(), 1, "the note once:\n{t}");
    assert!(notes[0] < first, "the note before the calls");
}

#[test]
fn jf4_export_calls_script_note() {
    // Review r3-M-1: an interactive dash keeps a pasted line to 4,095
    // bytes (the tty's canonical-mode line), and a call line is hundreds of
    // kB; bash's readline took a 387 kB call line whole here. Before the
    // calls, on stdout and in the heir file, with and without `--history`,
    // one note says to run a call from a file.
    let fx = Fx::new(OH);
    for history in [false, true] {
        let path = heir_path(&format!("note-{history}.txt"));
        let ps = path.to_string_lossy().into_owned();
        let mut a = vec!["--heir-file", &ps];
        if history {
            a.push("--history");
        }
        let o = export_plates(&fx, &a);
        code(&o, 0);
        note_before_calls(&out(&o), history);
        note_before_calls(&std::fs::read_to_string(&path).unwrap(), history);
    }
}

/// The note's backquoted commands, in order.
fn note_commands() -> Vec<&'static str> {
    SCRIPT_NOTE.split('`').skip(1).step_by(2).collect()
}

#[test]
fn jf4_export_note_grep_extracts_calls() {
    // Review r4-M-1: the note says how to take the call lines out of the
    // heir file, or out of stdout saved to a file, without pasting them,
    // and not to run the heir file itself. Its `grep` command, run as
    // printed (FILE replaced) by every shell installed here, copies exactly
    // the call lines; with WALLET_NAME replaced, `sh calls.sh` (and `fish
    // calls.sh` where fish is installed) runs every call.
    let cmds = note_commands();
    assert_eq!(
        cmds,
        vec![
            "grep '^printf ' FILE > calls.sh",
            "> FILE",
            "sh calls.sh",
            "fish calls.sh"
        ]
    );
    assert!(SCRIPT_NOTE.ends_with("do not run the heir file itself, which is not a script"));
    #[cfg(unix)]
    {
        let stub = stub_dir();
        let fx = Fx::new(OH);
        let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("jf4-grep");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let heir = dir.join("heir.txt");
        let hs = heir.to_string_lossy().into_owned();
        let o = export_plates(&fx, &["--heir-file", &hs, "--history"]);
        code(&o, 0);
        std::fs::write(dir.join("out.txt"), out(&o)).unwrap();
        let path_env = format!(
            "{}:{}",
            stub.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let shells = shells();
        let mut ran = 0;
        for file in ["heir.txt", "out.txt"] {
            let text = std::fs::read_to_string(dir.join(file))
                .unwrap()
                .replace("\r\n", "\n");
            note_before_calls(&text, true);
            let want = call_lines(&text);
            assert!(!want.is_empty());
            for &shell in &shells {
                let _ = std::fs::remove_file(dir.join("calls.sh"));
                let grep = cmds[0].replace("FILE", file);
                let g = std::process::Command::new(shell.0)
                    .args(shell.1)
                    .args(["-c", &grep])
                    .current_dir(&dir)
                    .output()
                    .unwrap();
                assert!(g.status.success(), "{}: {grep}", shell.0);
                // Raw bytes (review rc-N-2): `lines()` would drop a `\r`
                // that a real `calls.sh` keeps at the end of a call.
                let raw = std::fs::read(dir.join("calls.sh")).unwrap();
                assert!(!raw.contains(&b'\r'), "{}: {file} has a CR", shell.0);
                let got = String::from_utf8(raw).unwrap();
                let got: Vec<String> = got
                    .strip_suffix('\n')
                    .unwrap_or(&got)
                    .split('\n')
                    .map(str::to_owned)
                    .collect();
                assert_eq!(got, want, "{}: {file}", shell.0);
            }
            let calls = std::fs::read_to_string(dir.join("calls.sh"))
                .unwrap()
                .replace("WALLET_NAME", "w");
            std::fs::write(dir.join("calls.sh"), calls).unwrap();
            for &shell in &shells {
                if !matches!(shell.0, "sh" | "fish") {
                    continue;
                }
                let rec = stub.join(format!("grep-{}", shell.0));
                let o = std::process::Command::new(shell.0)
                    .args(shell.1)
                    .arg("calls.sh")
                    .current_dir(&dir)
                    .env("PATH", &path_env)
                    .env("STUB_OUT", &rec)
                    .output()
                    .unwrap();
                assert!(
                    o.status.success(),
                    "{} calls.sh: {}",
                    shell.0,
                    String::from_utf8_lossy(&o.stderr)
                );
                let args = std::fs::read_to_string(rec.with_extension("args")).unwrap();
                assert!(
                    args == "-testnet\n-rpcclienttimeout=0\n-rpcwallet=w\n-stdin\nimportdescriptors\n"
                        || args == "-testnet\n-rpcclienttimeout=0\n-stdin\nscantxoutset\nstart\n",
                    "{args}"
                );
                ran += 1;
            }
        }
        assert!(ran >= 2, "sh ran each file's calls");
    }
}

#[cfg(unix)]
const NO_SUCH_SHELL: (&str, &[&str]) = ("mr-jf4-no-such-shell", &[]);

#[test]
fn jf4_shells_skip_only_not_found() {
    // Review r4-N-2: a shell is skipped only when it is not installed (its
    // spawn fails NotFound); one installed but failing (`false` stands in
    // for a broken fish, or one without `--no-config`) fails the row.
    #[cfg(unix)]
    {
        let v = pick_shells(&[SHELLS[0], NO_SUCH_SHELL], &[]);
        assert_eq!(v.iter().map(|s| s.0).collect::<Vec<_>>(), vec!["sh"]);
        let broken = std::panic::catch_unwind(|| pick_shells(&[SHELLS[0], ("false", &[])], &[]));
        assert!(broken.is_err(), "an installed shell that fails is no skip");
    }
}

#[test]
fn jf4_shells_required_by_env() {
    // Review r4-M-2: `MR_REQUIRE_SHELLS=fish,zsh` makes a missing fish or
    // zsh fail the shell rows instead of skipping them (for CI once it
    // installs them; the CI change waits on the owner, FOLLOWUPS).
    #[cfg(unix)]
    {
        assert_eq!(required_shells("fish,zsh"), vec!["fish", "zsh"]);
        assert_eq!(required_shells(" fish , "), vec!["fish"]);
        assert!(required_shells("").is_empty());
        let v = pick_shells(&[SHELLS[0]], &["sh"]);
        assert_eq!(v.len(), 1);
        let missing = std::panic::catch_unwind(|| {
            pick_shells(&[SHELLS[0], NO_SUCH_SHELL], &[NO_SUCH_SHELL.0])
        });
        assert!(missing.is_err(), "a required shell not installed fails");
        let unknown = std::panic::catch_unwind(|| pick_shells(&[SHELLS[0]], &["fsh"]));
        assert!(unknown.is_err(), "a required name no shell has fails");
    }
}

#[test]
fn jf5_export_cheap_wallet_wrong_child_omitted() {
    // J6 F2: a seed of the parent's letter whose child is not the entry's
    // (the parent without its passphrase) gets no cheap-wallet lines: the
    // wallet it would print is another child's.
    let fx = hot_fx();
    let p = plates(&fx);
    let typo = stranger(0, "jf5", false);
    let kid = typo
        .seed()
        .unwrap()
        .bip85_child(ChildLength::Words24, 0)
        .unwrap();
    let wrong = ex::account(&kid, Purpose::Bip86, 0, Network::Testnet).unwrap();
    let mut a: Vec<&str> = vec!["--keys"];
    a.extend(p.iter().map(String::as_str));
    let s = seeds_of(&[&typo]);
    a.extend(["--seeds", &s, "--no-child-discovery"]);
    let o = export_tip(&fx, &a);
    code(&o, 0);
    lacks(&o, &wrong.first_address);
    lacks(&o, &wrong.descriptors[0]);
    assert!(
        lines_with(&out(&o), "  entry A/24/0:86:0").is_empty(),
        "{}",
        out(&o)
    );
    let x = mr_codec::header::letter_char(kid.letter());
    let note = format!(
        "seed 1 has letter A but its child 24/0 has letter {x}, not K: it is not this entry's child, so its wallet is not printed; seed 1 is not this card's parent, or its passphrase is wrong (a BIP-85 child depends on its parent's passphrase: give it with `--passphrase-stdin 1`): give the child's own words with `--seeds` and `--child N=A/24/0`"
    );
    has(&o, &note);
    // Stderr says it once (errata E52 R2-48): the seating's warning, which
    // names the letters, and not the entry's repeat of it.
    let head = format!("seed 1 has letter A but its child 24/0 has letter {x}, not K: ");
    assert_eq!(err(&o).matches(&head).count(), 1, "{}", err(&o));
    assert!(
        !err(&o).contains("it is not this entry's child"),
        "{}",
        err(&o)
    );
    // The members are still scanned.
    assert!(!lines_with(&out(&o), "member (").is_empty());
    // The right parent prints the wallet.
    let s = seeds_of(&[&fx.owners[0]]);
    let mut a: Vec<&str> = vec!["--keys"];
    a.extend(p.iter().map(String::as_str));
    a.extend(["--seeds", &s, "--no-child-discovery"]);
    let o = export_tip(&fx, &a);
    code(&o, 0);
    let real = fx.owners[3].seed().unwrap();
    let right = ex::account(&real, Purpose::Bip86, 0, Network::Testnet).unwrap();
    has(&o, &right.first_address);
    lacks(&o, "it is not this entry's child");
}

#[test]
fn jf5_export_cheap_wallet_fingerprint_mismatch_omitted() {
    // A wrong parent whose child happens to have the entry's letter (1 in
    // 16): the card's Fingerprints TLV tells it apart at the hot seat.
    let fx = hot_fx();
    let p = plates(&fx);
    let typo = stranger(0, "jf5k", true);
    let kid = typo
        .seed()
        .unwrap()
        .bip85_child(ChildLength::Words24, 0)
        .unwrap();
    let wrong = ex::account(&kid, Purpose::Bip86, 0, Network::Testnet).unwrap();
    let mut a: Vec<&str> = vec!["--keys"];
    a.extend(p.iter().map(String::as_str));
    let s = seeds_of(&[&typo]);
    a.extend(["--seeds", &s, "--no-child-discovery"]);
    let o = export_tip(&fx, &a);
    code(&o, 0);
    lacks(&o, &wrong.first_address);
    let seat_fp = fx.owners[3].seed().unwrap().master_fingerprint();
    has(
        &o,
        &format!(
            "seed 1 has letter A but its child 24/0 has fingerprint {}, not the hot seat's {seat_fp}: it is not this entry's child, so its wallet is not printed",
            kid.master_fingerprint()
        ),
    );
}

#[test]
fn jf5_export_cheap_wallet_hot_seat_fingerprint_only() {
    // The fingerprint check reads the hot seat's declared fingerprint, and
    // only for the hot seat's own entry (review r1-M-2). A card has at most
    // one child entry (spec §3, `BundleTwoChildEntries`) and a child letter
    // on at most one seat (`BundleChildTwoSeats`), so the seat of the child
    // letter is always that entry's hot seat.
    let mut two = hot_fx();
    two.bundle
        .as_mut()
        .unwrap()
        .push(child_entry(0, ChildLength::Words24, 13, 10, Purpose::Bip84));
    let (d, letters) = two.descriptor();
    let h = two.header(&d, &letters);
    assert_eq!(
        mr_codec::chunked::encode_card_strings(&h, &d, two.network).unwrap_err(),
        mr_codec::Error::BundleTwoChildEntries
    );
    // A cheap-wallet-only child entry (its child letter K on no seat) on a
    // Fingerprints card has no hot seat: no fingerprint check, the true
    // child printed by its letter.
    let mut fx = Fx::new(OH);
    fx.owners[0] = hot_fx().owners[0].clone();
    fx.bundle = Some(vec![child_entry(
        0,
        ChildLength::Words24,
        0,
        10,
        Purpose::Bip86,
    )]);
    let kid = fx.owners[0]
        .seed()
        .unwrap()
        .bip85_child(ChildLength::Words24, 0)
        .unwrap();
    assert_eq!(kid.letter(), 10, "the fixture's child letter");
    let acct = ex::account(&kid, Purpose::Bip86, 0, Network::Testnet).unwrap();
    let s = seeds_of(&[&fx.owners[0]]);
    let o = export_plates(&fx, &["--seeds", &s, "--no-child-discovery"]);
    code(&o, 0);
    has(&o, &acct.first_address);
    lacks(&o, "not the hot seat's");
    lacks(&o, "it is not this entry's child");
}

// ---- items 2, 6, 13, 14: `create` (journeys J1 #1-3, J2 F2-F4, J3 F2, J4 F2, J6 F4) ----

use m13a_common as c13;

/// The wallet tie `create` printed.
fn tie_of(o: &std::process::Output) -> String {
    let l = c13::line_starting(o, "wallet tie: ");
    l["wallet tie: ".len()..][..8].to_owned()
}

/// Typed `@j`'s record, split into its fingerprint and xpub.
fn fp_xpub(c: &c13::Cr, j: u32) -> (String, String) {
    let rec = c.record(j);
    let (origin, xpub) = rec.split_once(']').unwrap();
    (origin[1..9].to_owned(), xpub.to_owned())
}

/// Stored `@i`'s key on the role table's closing `--keys` line: its origin
/// `[fp/path]` and its xpub.
fn stored_key(o: &std::process::Output, i: u8) -> (String, String) {
    let l = c13::lines(o)
        .into_iter()
        .find(|l| l.starts_with("from now on, in the stored numbering"))
        .expect("the --keys line");
    let keys = l.rsplit_once("--keys ").unwrap().1;
    let k = keys
        .split(' ')
        // Each record is double-quoted (errata E52 R2-2).
        .find_map(|k| k.trim_matches('"').strip_prefix(&format!("@{i}=")))
        .expect("the seat's key");
    let (origin, xpub) = k.split_once(']').unwrap();
    (format!("{origin}]"), xpub.to_owned())
}

/// The `mk encode` line of a kit mk1 plate (item 2).
fn kit_plate_line(c: &c13::Cr, j: u32, tie: &str, kits: &str) -> String {
    let (fp, xpub) = fp_xpub(c, j);
    format!(
        "kit mk1 plate for seat @{j}: `mk encode --xpub {xpub} --origin-fingerprint {fp} --origin-path \"{}\" --tie {tie}` ({kits})",
        c.path(j)
    )
}

#[test]
fn jf2_create_mk_encode_every_kit_plate() {
    // Owner-heir, alice holds A and bob B: each kit's one mk1 plate has its
    // command (spec §7 L9140 "the `mk encode` command for every plate").
    let c = c13::Cr::preset("owner-heir").roles(&["alice=creator:A", "bob=heir:B"]);
    let o = c.run();
    c13::ok(&o);
    let tie = tie_of(&o);
    let ls = c13::lines(&o);
    for (j, kits) in [(0, "kit bob"), (1, "kit alice")] {
        let want = kit_plate_line(&c, j, &tie, kits);
        assert!(ls.contains(&want), "{want}\n{}", out(&o));
    }
    lacks(&o, "extra plate for seat");
    // A seat in two kits: one command, the kits named, a plate each.
    let c =
        c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"]);
    let o = c.run();
    c13::ok(&o);
    let tie = tie_of(&o);
    let ls = c13::lines(&o);
    for (j, kits) in [
        (0, "kits bob, carol: one plate each"),
        (1, "kits alice, carol: one plate each"),
        (2, "kits alice, bob: one plate each"),
    ] {
        let want = kit_plate_line(&c, j, &tie, kits);
        assert!(ls.contains(&want), "{want}\n{}", out(&o));
    }
    assert_eq!(
        ls.iter()
            .filter(|l| l.starts_with("kit mk1 plate for seat "))
            .count(),
        3
    );
}

#[test]
fn jf2_create_mk_encode_kit_plate_hot_seat() {
    // The hot seat's mk1 plate (bob's kit) carries the derived child key.
    let c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    let o = c.run_in("Alice's phone\n");
    c13::ok(&o);
    let tie = tie_of(&o);
    let x0 = stored_key(&o, 0).1;
    let l = c13::line_starting(&o, "kit mk1 plate for seat @0: ");
    assert!(l.contains(&format!("--xpub {x0} ")), "{l}");
    assert!(l.contains(&format!("--tie {tie}` (kit bob)")), "{l}");
}

/// The owner-heir preset with a hot seat @0 (child of seed A), seeds A and
/// B given, on round `r` (as `m13a_create_hot`'s `oh_hot`).
fn oh_hot(r: u32) -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    for j in 0..2 {
        c.rounds.insert(j, r);
    }
    c
}

const DEV: &str = "Alice's phone\n";

/// Mints S1 (first hot child of seed A): its strings and set id.
fn mint_s1() -> (String, String) {
    let o = oh_hot(0).with(&["--first-hot-child", "A"]).run_in(DEV);
    c13::ok(&o);
    let id = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    (c13::card_strings(&o).join(" "), id)
}

#[test]
fn jf6_create_compromised_bundle_card_listed() {
    // J6 F4, review r1-I-1: S1 given as `--bundle-card` and
    // `--compromised` is listed on the new card's bundle for good, as §5c
    // L7002-7003 says ("`--bundle-card` also lists it on the new card");
    // `create` warns that §7a step (3) (L11136-11139) gives it as
    // `--sibling`; the §7a sweep line prints (§5c L7001-7002, additive);
    // S1 still retires its child.
    let (s1, id) = mint_s1();
    let o = oh_hot(1)
        .with(&["--bundle-card", &s1, "--compromised", &id])
        .run_in(DEV);
    c13::ok(&o);
    has(
        &o,
        &format!(
            "set {id} is compromised: move every funded member by §7a (deadline: its hot path's opening, or now when that path is open already)"
        ),
    );
    has(
        &o,
        &format!(
            "warning: set {id} is compromised and is listed on this card's bundle for good (§3); §7a step (3) gives a compromised card as `--sibling`, not `--bundle-card`"
        ),
    );
    lacks(&o, "it is not listed on this card's bundle");
    let card = c13::minted(&o, Network::Testnet);
    assert_eq!(
        card.header
            .bundle
            .iter()
            .flatten()
            .filter(|e| matches!(e, mr_codec::header::BundleEntry::Card { .. }))
            .count(),
        1,
        "S1 is listed"
    );
    has(
        &o,
        &format!("set {id} is compromised: never pass `--hot-on {id}`"),
    );
}

#[test]
fn jf6_create_compromised_not_given_names_sibling() {
    // error.rs's refusal names `--sibling` (§7a step (3)) and says what
    // `--bundle-card` would do (§5c L7003), as the build does (review
    // r1-I-1).
    let (_, id) = mint_s1();
    let o = oh_hot(1).with(&["--compromised", &id]).run_in(DEV);
    code(&o, 2);
    has(
        &o,
        &format!(
            "`--compromised {id}` names a card that is not given: give set {id} as `--sibling` too (§7a step (3); `--bundle-card` would also list it on this card's bundle for good, §3)"
        ),
    );
}

#[test]
fn jf6_create_compromised_given_twice_retired_once() {
    // Review r1-N-4: S1 given as `--sibling` and as `--bundle-card`: its
    // retired child is named once.
    let (s1, id) = mint_s1();
    let o = oh_hot(1)
        .with(&["--sibling", &s1, "--bundle-card", &s1, "--compromised", &id])
        .run_in(DEV);
    c13::ok(&o);
    let l = c13::line_starting(&o, "children of seed A retired by this create's inputs: ");
    assert_eq!(
        l.matches(&format!("(the hot child of compromised set {id})"))
            .count(),
        1,
        "{l}"
    );
}

// ---- item 13: the role table's threshold (J2 F3) ----

/// Stored `@i`'s role-table row.
fn role_row(o: &std::process::Output, i: u8) -> String {
    c13::lines(o)
        .into_iter()
        .find(|l| l.starts_with(&format!("  @{i} (typed @")) || l.starts_with(&format!("  @{i}: ")))
        .unwrap_or_else(|| panic!("no row @{i}:\n{}", out(o)))
}

#[test]
fn jf13_create_role_table_threshold() {
    // A 2-of-3: "2 of @0, @1, @2", never "with @1 + @2" (spec §4 L4451-4453).
    let o = c13::Cr::new(c13::MULTI).run();
    c13::ok(&o);
    for i in 0..3 {
        let row = role_row(&o, i);
        assert!(row.ends_with(": 2 of @0, @1, @2"), "{row}");
    }
    // The 3-of-5 preset: the quorum, and each heir alone after its lock.
    let o = c13::Cr::preset("3of5-2heirs").run();
    c13::ok(&o);
    let row = role_row(&o, 0);
    assert!(row.ends_with(": 3 of @0, @1, @2, @3, @4"), "{row}");
    let row = role_row(&o, 5);
    assert!(row.ends_with(": alone after `older(65535)`"), "{row}");
    // Every key of the path signs: a 2-of-2 keeps "with" (review r1-M-2),
    // and owner-heir's single keys "alone".
    let o = c13::Cr::new("wsh(multi(2,@0,@1))").run();
    c13::ok(&o);
    let row = role_row(&o, 0);
    assert!(row.ends_with(": with @1"), "{row}");
    let o = c13::Cr::preset("owner-heir").run();
    c13::ok(&o);
    assert!(role_row(&o, 0).ends_with(": alone"));
    // A mandatory key beside a quorum.
    let o = c13::Cr::new("wsh(and_v(v:pk(@0),multi(1,@1,@2)))").run();
    c13::ok(&o);
    let row = role_row(&o, 1);
    assert!(row.ends_with(": @0 + 1 of @1, @2"), "{row}");
}

#[test]
fn jf13_create_same_seed_quorum_flagged() {
    // `--same-seed` on a 2-of-3 whose @0 and @1 are one seed: that seed
    // alone meets the quorum, and `create` says so (§5c L6531-6533).
    let mut c = c13::Cr::new(c13::MULTI).with(&["--same-seed"]);
    c.owners[1] = c.owners[0].clone();
    c.roles = Some(vec!["alice=creator:A,C".into()]);
    let o = c.run();
    c13::ok(&o);
    has(
        &o,
        "warning: seats @0 and @1 hold one seed (equal master fingerprints), which alone meets the quorum 2 of @0, @1, @2: whoever holds that seed spends there with no other signer",
    );
    // A seed that does not meet a quorum alone is not flagged.
    let mut c = c13::Cr::preset("3of5-2heirs").with(&["--same-seed"]);
    c.owners[1] = c.owners[0].clone();
    let o = c.run();
    c13::ok(&o);
    lacks(&o, "alone meets the quorum");
    // Three seats of one seed meet 3 of 5.
    let mut c = c13::Cr::preset("3of5-2heirs").with(&["--same-seed"]);
    c.owners[1] = c.owners[0].clone();
    c.owners[2] = c.owners[0].clone();
    let o = c.run();
    c13::ok(&o);
    has(
        &o,
        "warning: seats @0, @1 and @2 hold one seed (equal master fingerprints), which alone meets the quorum 3 of @0, @1, @2, @3, @4: whoever holds that seed spends there with no other signer",
    );
}

/// `wsh(multi(8,@0,…,@15))`: C(16, 8) = 12,870 signing sets, past the
/// 4,096 the role table lists (review r1-M-1).
fn eight_of_16() -> String {
    let seats: Vec<String> = (0..16).map(|k| format!("@{k}")).collect();
    format!("wsh(multi(8,{}))", seats.join(","))
}

fn seats_text(a: u8, b: u8) -> String {
    (a..b)
        .map(|k| format!("@{k}"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[test]
fn jf13_create_role_table_past_cap() {
    // Past the cap a path that is one multi still prints its threshold,
    // never "with" (which says every key signs).
    let o = c13::Cr::new(&eight_of_16()).run();
    c13::ok(&o);
    for i in [0, 15] {
        let row = role_row(&o, i);
        assert!(
            row.ends_with(&format!(": 8 of {}", seats_text(0, 16))),
            "{row}"
        );
    }
    lacks(&o, ": with @");
}

#[test]
fn jf13_create_same_seed_quorum_past_cap() {
    // Eight seats of one seed meet the 8-of-16 alone: flagged past the cap
    // too.
    let mut c = c13::Cr::new(&eight_of_16()).with(&["--same-seed"]);
    for j in 1..8 {
        c.owners[j] = c.owners[0].clone();
    }
    c.roles = Some(vec!["alice=creator:A,I,J,K,L,M,N,O,P".into()]);
    let o = c.run();
    c13::ok(&o);
    has(
        &o,
        &format!(
            "warning: seats @0, @1, @2, @3, @4, @5, @6 and @7 hold one seed (equal master fingerprints), which alone meets the quorum 8 of {}: whoever holds that seed spends there with no other signer",
            seats_text(0, 16)
        ),
    );
    // Seven do not.
    let mut c = c13::Cr::new(&eight_of_16()).with(&["--same-seed"]);
    for j in 1..7 {
        c.owners[j] = c.owners[0].clone();
    }
    c.roles = Some(vec!["alice=creator:A,H,I,J,K,L,M,N,O,P".into()]);
    let o = c.run();
    c13::ok(&o);
    lacks(&o, "alone meets the quorum");
}

#[test]
fn jf2_create_mk_encode_kit_plate_typed_column() {
    // Review r1-M-2: on a swapped template (typed @1, alice's B, is the
    // owner's pk, stored @0) the kit-plate line names the stored seat with
    // its typed column (E47), and carries the key typed there.
    let c = c13::Cr::new(c13::OH_SWAPPED)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:B", "bob=heir:A"]);
    let o = c.run();
    c13::ok(&o);
    let tie = tie_of(&o);
    let (fp, xpub) = fp_xpub(&c, 1);
    let want = format!(
        "kit mk1 plate for seat @0 (typed @1): `mk encode --xpub {xpub} --origin-fingerprint {fp} --origin-path \"{}\" --tie {tie}` (kit bob)",
        c.path(1)
    );
    assert!(c13::lines(&o).contains(&want), "{want}\n{}", out(&o));
}

// ---- item 14: `create` names each seat's key path (J1 #1-3, J2 F4) ----

#[test]
fn jf14_create_keys_refusal_names_paths() {
    // Spec §7 L8780 (`--keys` is mandatory) and L8806-8808: the refusal
    // names each seat's path, in the typed numbering.
    for t in [c13::OH, c13::OH_SWAPPED] {
        let mut c = c13::Cr::new(t).seeds_of(&[0, 1]);
        c.no_key = vec![0, 1];
        let o = c.run();
        code(&o, 2);
        let e = err(&o);
        for j in 0..2 {
            assert!(e.contains(&format!("@{j} at {}", c.path(j))), "{e}");
        }
        assert!(
            e.contains("`--seeds` checks the keys' letters but supplies no key (§5c)"),
            "{e}"
        );
    }
}

#[test]
fn jf14_create_keys_refusal_seeds_only_when_given() {
    // Review r1-N-1: without `--seeds` the refusal does not mention it.
    let mut c = c13::Cr::new(c13::OH);
    c.no_key = vec![0, 1];
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(e.contains(&format!("@0 at {}", c.path(0))), "{e}");
    assert!(!e.contains("--seeds"), "{e}");
}

#[test]
fn jf14_create_missing_key_names_path() {
    let mut c = c13::Cr::new(c13::OH);
    c.no_key = vec![1];
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        &format!(
            "mr: @1 has no key: give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at {}; `mr` never generates a seed",
            c.path(1)
        ),
    );
}

#[test]
fn jf14_create_records_line_names_verbs() {
    // J1 #1: the closing `--keys` line names where records are keys.
    let o = c13::Cr::preset("owner-heir").run();
    c13::ok(&o);
    let l = c13::line_starting(&o, "from now on, in the stored numbering");
    assert!(
        l.starts_with("from now on, in the stored numbering, for `mr verify` and `mr upgrade` (`member`, `address` and `export` take each seat's key from its mk1 plate or seed; `member` and `address` take a record only to confirm a seed): --keys \"@0=["),
        "{l}"
    );
}

// ---- item 7: `current` never offers a lead below `--min-lead` (J5 F1) ----

/// A testnet tip 2,000 blocks before epoch 0's deadline (1,260,000) of
/// [`OH`]: a 1-day lead reaches epoch 0, a 30-day one does not.
const NEAR: (&str, &str) = ("1258000", "2051488602");

fn near(verb: &str, fx: &Fx, rest: &[&str]) -> std::process::Output {
    let mut a = args(verb, &fx.strings(), &["--network", "testnet"]);
    a.extend(
        ["--height", NEAR.0, "--time", NEAR.1]
            .iter()
            .chain(rest)
            .map(|s| (*s).to_owned()),
    );
    mr(&a)
}

#[test]
fn jf7_current_min_lead_floors_lead() {
    // Spec §7 L10236-10246 and E45: `current` takes `--min-lead` and never
    // offers a lead below it (r32 N-3, L816): a `--lead` below it searches
    // at `--min-lead`, and says so, naming both flags.
    let fx = Fx::new(OH);
    for rest in [&["--lead", "1", "--min-lead", "30"][..], &["--lead", "1"]] {
        let o = near("current", &fx, rest);
        code(&o, 0);
        has(&o, "slot 0: epoch 1\n");
        lacks(&o, "slot 0: epoch 0\n");
        has(
            &o,
            "warning: --lead 1 is below --min-lead 30: the lead used is 30, since `current` never offers a lead below --min-lead (§7)",
        );
    }
    // A lead at or above the minimum: no such warning.
    let o = near("current", &fx, &["--lead", "30"]);
    code(&o, 0);
    lacks(&o, "is below --min-lead");
}

#[test]
fn jf7_current_answer_address_hands_out() {
    // The epoch `current` answers is one `address` hands out at the same
    // `--min-lead` (default 30 days); the epoch below it is refused there.
    let fx = Fx::new(OH);
    let o = near("current", &fx, &["--lead", "1", "--min-lead", "30"]);
    code(&o, 0);
    let e = out(&o)
        .lines()
        .find_map(|l| l.strip_prefix("slot 0: epoch "))
        .unwrap_or_else(|| panic!("{}", all(&o)))
        .to_owned();
    let s = seeds(&fx, &[0, 1]);
    let addr = |e: &str| {
        near(
            "address",
            &fx,
            &["--epoch", e, "--slot", "0", "--index", "0", "--seeds", &s],
        )
    };
    code(&addr(&e), 0);
    let o = addr("0");
    code(&o, 8);
    has(&o, "closer than --min-lead to the tip");
}

// ---- item 8: a swapped `--height`/`--time` refused (J5 F5) ----

#[test]
fn jf8_current_swapped_tip_refused() {
    // J5 F5's run: `--height 1759300000 --time 916000` on signet.
    let fx = Fx::new(OH).network(Network::Signet);
    let mut a = args("current", &fx.strings(), &["--network", "signet"]);
    a.extend(["--height", "1759300000", "--time", "916000", "--lead", "1y"].map(String::from));
    let o = mr(&a);
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("mr: tip height 1,759,300,000 is not a block height"),
        "{e}"
    );
    assert!(e.contains("swap `--height` and `--time`"), "{e}");
    lacks(&o, "days old");
    lacks(&o, "slot ends at");
    lacks(&o, "slot 0: epoch");
}

#[test]
fn jf8_address_time_before_genesis_refused() {
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0, 1]);
    let mut a = args("address", &fx.strings(), &["--network", "testnet"]);
    a.extend(
        [
            "--height", "1000000", "--time", "916000", "--epoch", "0", "--slot", "0", "--index",
            "0", "--seeds", &s,
        ]
        .map(String::from),
    );
    let o = mr(&a);
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("mr: tip time 916,000 (1970-01-11) is before this network's genesis block"),
        "{e}"
    );
    assert!(e.contains("swap `--height` and `--time`"), "{e}");
    // `--accept-tip` does not override it: no such tip exists.
    a.push("--accept-tip".into());
    code(&mr(&a), 2);
}

#[test]
fn jf8_export_swapped_tip_warned() {
    // `export` runs the tip check as a warning only (spec §7 L8588-8591):
    // the impossible tip is warned, never refused there.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let o = export(
        &fx,
        &[
            "--height",
            "1759300000",
            "--time",
            "916000",
            "--keys",
            &p[0],
            &p[1],
        ],
    );
    let e = err(&o);
    assert!(
        e.contains("warning: tip height 1,759,300,000 is not a block height"),
        "{e}"
    );
    lacks(&o, "days old");
}

// ---- review r2 Nits (JF items 2, 6, 13, 14) ----

#[test]
fn jf14_create_records_line_member_address_confirm() {
    // r2-N-1: `export` refuses a record (§2 L3339-3341, §7 L8511-8512): only
    // `member` and `address` take one, to confirm a seed.
    let o = c13::Cr::preset("owner-heir").run();
    c13::ok(&o);
    let l = c13::line_starting(&o, "from now on, in the stored numbering");
    assert!(
        l.contains("(`member`, `address` and `export` take each seat's key from its mk1 plate or seed; `member` and `address` take a record only to confirm a seed): --keys \"@0=["),
        "{l}"
    );
    assert!(!l.contains("a record only confirms a seed there"), "{l}");
}

#[test]
fn jf13_create_same_seed_quorum_fewest_signatures() {
    // r2-N-2: a group is flagged at a path when the fewest signatures the
    // group needs there are two or more, listed sets or not. Group {@3, @4,
    // @5} on `thresh(1,pk(@3),a:and_b(pk(@4),s:pk(@5)))` (signing sets {@3}
    // and {@4, @5}): @3 alone signs, so one signature suffices and the
    // group is not flagged, as past the cap.
    let t = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:thresh(1,pk(@3),a:and_b(pk(@4),s:pk(@5))),older(52560))))";
    let mut c = c13::Cr::new(t).with(&["--same-seed"]);
    c.owners[4] = c.owners[3].clone();
    c.owners[5] = c.owners[3].clone();
    c.roles = Some(vec!["alice=creator:A,B,C,D".into()]);
    let o = c.run();
    c13::ok(&o);
    lacks(&o, "alone meets the quorum");
}

#[test]
fn jf8_export_impossible_tip_no_dates() {
    // Review r1-M-1: `export` keeps going on a tip no chain can have (warn
    // only, spec §7 L8588-8591), but dates nothing from it: a height is
    // printed without a date, and the run says why. It scans as before.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    for (h, t) in [("1759300000", "916000"), ("4294967295", "0")] {
        let o = export(&fx, &["--height", h, "--time", t, "--keys", &p[0], &p[1]]);
        code(&o, 0);
        let a = all(&o);
        assert!(!a.contains("≈ -"), "a negative-year date in:\n{a}");
        assert!(!a.contains("(≈ "), "a date from the impossible tip");
        has(
            &o,
            "warning: heights are printed without dates: this tip is not one a chain can have, so no date is estimated from it",
        );
        has(&o, "deadlines from height 1,260,000 to height ");
        has(&o, "scantxoutset start");
    }
    // A possible tip still dates its heights.
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    has(&o, "deadlines from height 1,260,000 (estimated between ");
    lacks(&o, "printed without dates");
}

#[test]
fn jf8_export_swapped_tip_goes_on() {
    // Review r1-N-3: the swapped tip is warned and the run goes on (exit 0).
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let o = export(
        &fx,
        &[
            "--height",
            "1759300000",
            "--time",
            "916000",
            "--keys",
            &p[0],
            &p[1],
        ],
    );
    code(&o, 0);
    has(&o, "scantxoutset start");
}

#[test]
fn jf8_member_create_impossible_tip_refused() {
    // Review r1-N-3: `member` (without `--for-spend`) and `create` refuse a
    // tip no chain can have, as `current` and `address` do; `--accept-tip`
    // does not override it.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0, 1]);
    let mut a = args("member", &fx.strings(), &["--network", "testnet"]);
    a.extend(
        [
            "--height",
            "1759300000",
            "--time",
            "916000",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--seeds",
            &s,
        ]
        .map(String::from),
    );
    let o = mr(&a);
    code(&o, 2);
    has(&o, "mr: tip height 1,759,300,000 is not a block height");
    let mut c = c13::Cr::new(c13::OH).with(&["--accept-tip"]);
    c.tip = (1_759_300_000, 916_000);
    let o = c.run();
    code(&o, 2);
    has(&o, "mr: tip height 1,759,300,000 is not a block height");
}

#[test]
fn jf7_current_older_warning_floored_lead() {
    // Review r1-N-1: the `older()` warning compares a path's wait with the
    // lead `current` used, the floored one: `--lead 300d --min-lead 1y`
    // uses 1y, and older(52560) (328 days) opens before it.
    let three =
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),after(1260000)))))";
    let fx = Fx::new(three);
    let mut a = args("current", &fx.strings(), &["--network", "testnet"]);
    a.extend(tip_args());
    a.extend(["--lead", "300d", "--min-lead", "1y"].map(String::from));
    let o = mr(&a);
    code(&o, 0);
    has(
        &o,
        "if this is an heir's path: at slot 0, path @1 opens 52,560 blocks (328 to 402 days) after each deposit, before your lead of 1y: use a to-deadline row (§10) or refresh each UTXO within 52,560 blocks (328 to 402 days)",
    );
}

// ---- item 9: a card typed after `--keys`/`--seeds` (J3 F6, J6 F10, J7 F1) ----

/// `args` with the card moved to the end, after `rest`.
fn card_last(verb: &str, card: &[String], rest: &[&str]) -> Vec<String> {
    let mut a = vec![verb.to_owned()];
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    a.extend(card.iter().cloned());
    a
}

#[test]
fn jf9_verify_card_after_keys() {
    // The manual's synopsis (`mr verify [OPTIONS] <mr1>...`) puts the card
    // after the options; `--keys` takes 1 or more values, so the card typed
    // after it is read as the card, not as a key.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let rest = ["--network", "testnet", "--keys", &p[0], &p[1]];
    let first = mr(&args("verify", &fx.strings(), &rest));
    code(&first, 0);
    let last = mr(&card_last("verify", &fx.strings(), &rest));
    code(&last, 0);
    assert_eq!(out(&first), out(&last));
    lacks(&last, "required arguments were not provided");
}

#[test]
fn jf9_member_card_after_seeds() {
    // `--seeds` the same: the card after the seeds, upper case too.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0, 1]);
    let mut rest: Vec<String> = ["--network", "testnet", "--epoch", "0", "--slot", "0"]
        .map(String::from)
        .to_vec();
    rest.extend(tip_args());
    rest.extend(["--seeds".to_owned(), s.clone()]);
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    let first = mr(&args("member", &fx.strings(), &r));
    code(&first, 0);
    let last = mr(&card_last("member", &fx.strings(), &r));
    code(&last, 0);
    assert_eq!(out(&first), out(&last));
    let upper: Vec<String> = fx.strings().iter().map(|c| c.to_uppercase()).collect();
    let o = mr(&card_last("member", &upper, &r));
    code(&o, 0);
    assert_eq!(out(&first), out(&o));
}

#[test]
fn jf9_chunked_card_around_keys() {
    // A chunk set split around `--keys`: every string is the card's, in
    // the order typed.
    let fx = Fx::new(MULTI).fully_keyed();
    let card = fx.strings();
    assert!(card.len() >= 2, "a chunk set");
    let p = plates(&fx);
    let mut a = vec!["verify".to_owned(), card[0].clone()];
    a.extend(["--network", "testnet", "--keys", &p[0], &p[1], &p[2]].map(String::from));
    a.extend(card[1..].iter().cloned());
    let o = mr(&a);
    code(&o, 0);
    let first = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &p[0], &p[1], &p[2]],
    ));
    assert_eq!(out(&first), out(&o));
}

#[test]
fn jf9_upgrade_md1_after_keys() {
    // `upgrade`'s md1 card typed after `--keys` is its card.
    let u = m13b_common::Up::new(m13b_common::OH);
    let want = u.run();
    code(&want, 0);
    let a = u.args();
    let md1 = u.md1();
    let mut rest: Vec<String> = a[1 + md1.len()..].to_vec();
    let k = rest.iter().position(|x| x == "--keys").expect("--keys");
    let end = rest[k + 1..]
        .iter()
        .position(|x| x.starts_with("--"))
        .map_or(rest.len(), |j| k + 1 + j);
    for (j, s) in md1.iter().enumerate() {
        rest.insert(end + j, s.clone());
    }
    let mut b = vec!["upgrade".to_owned()];
    b.extend(rest);
    let o = mr(&b);
    code(&o, 0);
    assert_eq!(out(&want), out(&o));
}

#[test]
fn jf9_create_checklist_verify_names_card() {
    // The closing checklist's `mr verify` lines run as printed once the
    // card is put in (spec §6 L8226-8236; `mr verify <mr1> …`, §7 L9864).
    let o = c13::Cr::preset("owner-heir").run();
    c13::ok(&o);
    let a = out(&o);
    for (lead, cmd) in [
        (
            "this set is unrecoverable until",
            "`mr verify MR1_CARD --network testnet --set-id ",
        ),
        (
            // Spec PR 31 (L9581-L9584): the line names the co-signers and
            // the heirs whose card is open.
            "each co-signer, and each heir whose card is open, runs",
            "`mr verify MR1_CARD --network testnet --seeds - ",
        ),
        (
            "record the set id",
            "`mr verify MR1_CARD --network testnet --digest ",
        ),
    ] {
        let l = a
            .lines()
            .find(|l| l.contains(lead))
            .unwrap_or_else(|| panic!("no {lead:?} line in:\n{a}"));
        assert!(l.contains(cmd), "{l}");
    }
}

// ---- item 10: the network a card is read on (J1 #4/#12, J3, J5 F12, J7 F11) ----

#[test]
fn jf10_explicit_main_reads_convention_card() {
    // `--network main` given: the card is read as mainnet (spec §7 L8532),
    // as before.
    let fx = Fx::new(OH).network(Network::Main);
    let o = mr(&args("decode", &fx.strings(), &["--network", "main"]));
    code(&o, 0);
    let o = mr(&args("decode", &fx.strings(), &["--network", "mainnet"]));
    code(&o, 0);
}

#[test]
fn jf10_card_coin_type_contradicts_network() {
    // A card with explicit origin paths (an upgraded md1's BIP 48 paths)
    // records a coin type there: a given `--network` whose coin type
    // differs reads the card all the same (plan D7: "Read-side verbs work
    // on any network"; spec §7 L8541-8546), with a warning that names the
    // coin type, the network and the flag (review r1-I-2). With no
    // `--network` the card is a mainnet read (spec PR 35), warned the same.
    let mut fx = Fx::new(OLDER).no_fingerprints();
    fx.shared_path = true;
    let o = mr(&args("decode", &fx.strings(), &[]));
    code(&o, 0);
    has(&o, "origin paths carry coin type 1'");
    let o = mr(&args("decode", &fx.strings(), &["--network", "main"]));
    code(&o, 0);
    has(
        &o,
        "warning: this card's origin paths carry coin type 1' (signet, testnet and regtest), but --network is main: the card is read on main, as given; if the wallet is on signet, testnet or regtest, rerun with `--network signet`, `--network testnet` or `--network regtest`",
    );
    for n in ["testnet", "signet", "regtest"] {
        let o = mr(&args("decode", &fx.strings(), &["--network", n]));
        code(&o, 0);
        // `decode` now prints "network: testnet, coin type 1" (errata E52
        // R2-S1); the warning is what is absent.
        lacks(&o, "origin paths carry coin type");
    }
    // The upgraded card itself (J5 F12): the same warning.
    let u = m13b_common::Up::new(m13b_common::OH);
    let o = u.run();
    code(&o, 0);
    let card = m13b_common::card_of(&o);
    let o = mr(&args("decode", &card, &["--network", "main"]));
    code(&o, 0);
    has(
        &o,
        "carry coin type 1' (signet, testnet and regtest), but --network is main: the card is read on main, as given",
    );
}

#[test]
fn jf10_wrong_network_plate_names_network() {
    // A plate at a seat's path under the other coin type is set aside
    // naming the network it is for and the flag (J3 F7, J7 F11; spec §7
    // L8536-8540).
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let main = Fx::new(OH).network(Network::Main);
    let o = mr(&args(
        "verify",
        &main.strings(),
        &["--network", "main", "--keys", &p[0], &p[1]],
    ));
    code(&o, 2);
    // Spec PR 63 (9)(a): beside the rerun line the seat's note drops its
    // tail.
    has(
        &o,
        "warning: these plates are for a test network; rerun with `--network signet`, `--network testnet` or `--network regtest`",
    );
    has(
        &o,
        "mr: seat @0, letter A: no seed and no plate given; plate 1 at m/270028'/1'/0' is this seat's path on a test network (seat @1 (letter B) is missing too; plate 2 at m/270028'/1'/1' is this seat's path on a test network)",
    );
    assert_eq!(all(&o).matches("rerun with").count(), 1, "{}", all(&o));
    let o = mr(&args(
        "export",
        &main.strings(),
        &[
            &tip_args().iter().map(String::as_str).collect::<Vec<_>>()[..],
            &["--network", "main", "--keys", &p[0], &p[1]],
        ]
        .concat(),
    ));
    code(&o, 2);
    // Spec PR 63 (9)(a): the set-aside line is folded into the seat's note;
    // the stdout line keeps the rerun tail.
    lacks(&o, "plate at m/270028'/1'/1': no seat of this card");
    assert!(
        out(&o).contains("plate 2 at m/270028'/1'/1' is this seat's path on a test network: rerun with `--network signet`, `--network testnet` or `--network regtest`"),
        "{}",
        all(&o)
    );
}

// ---- item 11: an ms1 seed typed in its engraved groups (J7 F7) ----

#[test]
fn jf11_verify_grouped_ms1_seed() {
    // `ms encode`'s engraving card: groups of 5, space or hyphen.
    let fx = Fx::new(OH);
    let g = |s: String, sep: &str| {
        s.as_bytes()
            .chunks(5)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect::<Vec<_>>()
            .join(sep)
    };
    let s = format!("{},{}", g(fx.ms1(0), " "), g(fx.ms1(1).to_uppercase(), "-"));
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &s],
    ));
    code(&o, 0);
    lacks(&o, "string length");
}

// ---- carry-over from the export fold: the import call's wallet placeholder ----

#[test]
fn jf4_export_wallet_placeholder_inert() {
    // `-rpcwallet=<name>` pasted unedited is a redirection from a file
    // `name` in bash, zsh, dash and fish; `WALLET_NAME` is a plain word in
    // all four. The run says to replace it, once, before the imports; the
    // createwallet requirement uses the same placeholder.
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--history"]);
    code(&o, 0);
    lacks(&o, "<name>");
    has(
        &o,
        "bitcoin-cli -testnet -rpcclienttimeout=0 -rpcwallet=WALLET_NAME -stdin importdescriptors\n",
    );
    has(
        &o,
        "in each `bitcoin-cli` call, replace WALLET_NAME with the name of the watch-only wallet created for this scan (`createwallet wallet_name=WALLET_NAME`, above)",
    );
    has(
        &o,
        "`bitcoin-cli -testnet -named createwallet wallet_name=WALLET_NAME disable_private_keys=true",
    );
}

// ---- item 12: `repair`'s next step and card check (J7 F5, F3) ----

/// `s` with the character at `i` (from the start of the string) changed.
fn flip_at(s: &str, i: usize) -> String {
    let mut c: Vec<char> = s.chars().collect();
    c[i] = if c[i] == 'q' { 'p' } else { 'q' };
    c.into_iter().collect()
}

#[test]
fn jf12_repair_card_next_step() {
    // A repaired card is decoded as `decode` reads it: its set id and
    // digest are printed, and the next step is `mr verify --digest` (spec
    // §3 L4027-4029). Stdout is still the report and the strings alone.
    let fx = Fx::new(OH);
    let s = fx.strings();
    assert_eq!(s.len(), 1, "a single-string card");
    let card = fx.card();
    let (id, digest) = (card.set_id().to_hex(), card.digest().to_hex());
    let o = mr(&["repair", &flip_at(&s[0], 10)]);
    code(&o, 20);
    assert_eq!(out(&o).lines().last(), Some(s[0].as_str()));
    assert!(!out(&o).contains("next:"), "{}", out(&o));
    has(
        &o,
        &format!("the repaired card decodes: set id {id}, card digest {digest}"),
    );
    has(
        &o,
        &format!(
            "next: check it against the digest recorded for this card, then engrave the corrected characters: `mr verify {} --network NETWORK --digest DIGEST`, NETWORK the card's network (as `--network` takes it), DIGEST the card digest recorded for it",
            s[0]
        ),
    );
    // Nothing corrected: exit 0, the same check, no engraving.
    let o = mr(&["repair", &s[0]]);
    code(&o, 0);
    assert_eq!(out(&o).trim(), s[0]);
    has(
        &o,
        &format!("the card decodes: set id {id}, card digest {digest}"),
    );
    has(
        &o,
        &format!(
            "next: check it against the digest recorded for this card: `mr verify {} --network NETWORK --digest DIGEST`, NETWORK the card's network (as `--network` takes it), DIGEST the card digest recorded for it",
            s[0]
        ),
    );
    // A typed `--network` is put in the command; a chunked card's command
    // names every chunk.
    let o = mr(&["repair", "--network", "testnet", &s[0]]);
    code(&o, 0);
    has(
        &o,
        &format!(
            "`mr verify {} --network testnet --digest DIGEST`, DIGEST the card digest recorded for it",
            s[0]
        ),
    );
    lacks(&o, "<");
    let big = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let chunks = big.strings();
    assert!(chunks.len() >= 2);
    let mut a = vec!["repair".to_owned()];
    a.extend(chunks.clone());
    a[2] = flip_at(&a[2], 12);
    let o = mr(&a);
    code(&o, 16);
    has(&o, &format!("`mr verify {} --network", chunks.join(" ")));
}

#[test]
fn jf12_repair_not_a_card_said() {
    // Spec §3 L4033-4049: the vector corrects to a checksum-valid string
    // that is no card; `repair` exits 22 (the spec's 5, errata E105: 16
    // corrected, 4 no oracle, 2 no card), and says the string is not a card,
    // with no next step.
    let o = mr(&["repair", "mr1pqpqqqqqqqqqqqqqkp84zc4lkrsth"]);
    code(&o, 22);
    assert_eq!(
        out(&o).lines().last(),
        Some("mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth")
    );
    has(
        &o,
        "warning: the corrected string passes the checksum but is not a card (",
    );
    has(
        &o,
        "): check it character by character against the engraving: `mr repair` corrects up to 4 substitutions per string, and a string with more errors can be corrected to another valid string",
    );
    lacks(&o, "mr verify");
    lacks(&o, "decodes");
    // The valid vector, nothing corrected: exit 2, nothing printed, the
    // line its refusal (errata E105, decision 6 as ruled 2026-11-26).
    let o = mr(&["repair", "mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth"]);
    code(&o, 2);
    assert_eq!(out(&o), "");
    has(&o, "mr: the string passes the checksum but is not a card (");
    lacks(&o, "mr verify");
}

#[test]
fn jf12_repair_lone_chunk_named() {
    // One chunk of a chunked card: repaired (exit 0 or 5 by the checksum,
    // spec §3), and named as one chunk of N with the missing ones.
    let big = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let chunks = big.strings();
    let n = chunks.len();
    assert!(n >= 2);
    let missing = if n == 2 {
        "chunk 1 is missing".to_owned()
    } else {
        format!("chunks 1-{} are missing", n - 1)
    };
    let o = mr(&["repair", &chunks[0]]);
    code(&o, 0);
    has(
        &o,
        &format!(
            "warning: this string is chunk 0 of a {n}-chunk card (chunks are numbered from 0), not a card on its own: {missing}; give all {n} chunks to one `mr repair` call"
        ),
    );
    lacks(&o, "mr verify");
    let o = mr(&["repair", &flip_at(&chunks[0], 12)]);
    code(&o, 16);
    has(&o, &format!("this string is chunk 0 of a {n}-chunk card"));
}

// ---- item 15: an heir's `member --for-spend` (J3 F4) ----

/// `member --for-spend` at (0, 0) on the testnet tip.
fn for_spend(fx: &Fx, given: &[&str]) -> std::process::Output {
    let mut rest: Vec<&str> = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    let tip = tip_args();
    rest.extend(tip.iter().map(String::as_str));
    rest.extend_from_slice(given);
    rest.push("--for-spend");
    mr(&args("member", &fx.strings(), &rest))
}

#[test]
fn jf15_member_forspend_paths_by_given() {
    // Spec §7 L9973-9978, §7a: per path, whether the given seeds sign it and
    // when it opens. The heir gives its seed (@1) and the owner's plate.
    let fx = Fx::new(OH);
    let (seed1, plate0) = (fx.ms1(1), fx.plate(0));
    let o = for_spend(&fx, &["--seeds", &seed1, "--keys", &plate0]);
    code(&o, 0);
    has(
        &o,
        "the paths of member (0, 0), by what you gave (seats in the card's numbering; dates for the tip):",
    );
    has(
        &o,
        "  path @0: nothing you gave signs it: it needs @0; open now",
    );
    has(
        &o,
        "  path @1: your seeds sign it; is estimated to open between ",
    );
    has(
        &o,
        "(block 1,260,000, 260,000 blocks (1,625 to 1,987 days))",
    );
    assert!(!out(&o).contains("path @1:"), "stdout is the JSON alone");
    // The owner, every seed: both paths signed.
    let all = format!("{},{}", fx.ms1(0), fx.ms1(1));
    let o = for_spend(&fx, &["--seeds", &all]);
    code(&o, 0);
    has(&o, "  path @0: your seeds sign it; open now");
    has(
        &o,
        "  path @1: your seeds sign it; is estimated to open between ",
    );
}

#[test]
fn jf15_member_forspend_alone_spends_given_only() {
    // Spec §7 L9997-10002: "key @i alone spends" names a key the run can
    // sign with; the heir does not hold @0.
    let fx = Fx::new(OH);
    let o = for_spend(&fx, &["--seeds", &fx.ms1(1), "--keys", &fx.plate(0)]);
    code(&o, 0);
    lacks(&o, "key @0 alone spends");
    let all = format!("{},{}", fx.ms1(0), fx.ms1(1));
    let o = for_spend(&fx, &["--seeds", &all]);
    code(&o, 0);
    has(&o, "key @0 alone spends now");
}

#[test]
fn jf15_member_forspend_migrate_every_run() {
    // Spec §7a L11186-11188 ("`member --for-spend` prints it on stderr on
    // every run") and §7 `member` L10003-10004: the advice on every run,
    // the heir's run too (review r1-I-1 withdraws the "owner only" reading).
    let fx = Fx::new(OH);
    let o = for_spend(&fx, &["--seeds", &fx.ms1(1), "--keys", &fx.plate(0)]);
    code(&o, 0);
    crate::advice_runs::printed_members(&o, &fx.ms1(1));
    has(&o, mr_codec::handout::MIGRATE_ON_SPEND);
    lacks(&o, "migrate on spend: not printed");
    let all = format!("{},{}", fx.ms1(0), fx.ms1(1));
    let o = for_spend(&fx, &["--seeds", &all]);
    code(&o, 0);
    crate::advice_runs::printed_members(&o, &all);
    has(&o, mr_codec::handout::MIGRATE_ON_SPEND);
    let p: Vec<String> = (0..2).map(|i| fx.plate(i)).collect();
    let o = for_spend(&fx, &["--keys", &p[0], &p[1]]);
    code(&o, 0);
    crate::advice_runs::printed_members(&o, "");
    has(&o, mr_codec::handout::MIGRATE_ON_SPEND);
}

/// The line `member --for-spend` adds after migrate-on-spend for an heir's
/// seeds (review r1-I-1).
const HEIR_SWEEP: &str = "if you are an heir spending after the owner (the seeds given sign no path of slot 0 that is open today, only a later one): sweep every UTXO with no change to a wallet of your own, as step (3) above builds it, not to the current epoch (§7a)";

/// The 2-of-3 with an heir (the `2of3-heir` shape).
const TWO_OF_THREE_HEIR: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))";
/// The 3-of-5 with a 2-of-2 of heirs.
pub(crate) const THREE_OF_FIVE_HEIRS: &str =
    "wsh(or_d(multi(3,@0,@1,@2,@3,@4),and_v(v:multi(2,@5,@6),after(1260000))))";

/// `--seeds` seat `seed`, `--keys` every other seat's plate.
fn seed_and_plates(fx: &Fx, n: u8, seed: u8) -> Vec<String> {
    let mut v = vec!["--seeds".to_owned(), fx.ms1(seed), "--keys".to_owned()];
    v.extend((0..n).filter(|i| *i != seed).map(|i| fx.plate(i)));
    v
}

/// The stderr lines after the migrate-on-spend advice.
fn after_migrate(o: &std::process::Output) -> Vec<String> {
    let e = err(o).replace("\r\n", "\n");
    let ls: Vec<&str> = e.lines().collect();
    let at = ls
        .iter()
        .position(|l| l.contains(mr_codec::handout::MIGRATE_ON_SPEND))
        .unwrap_or_else(|| panic!("no migrate-on-spend in:\n{e}"));
    ls[at + 1..].iter().map(|l| (*l).to_owned()).collect()
}

#[test]
fn jf15_member_forspend_heir_sweep_line() {
    // Review r1-I-1, J3 F4: seeds that sign no path of slot 0 open today
    // but a later one (the heir's) get, after the advice, the no-change
    // sweep to a wallet of their own (§7a "Sweep on stock Core" step (3),
    // L10987-10990); the advice stays.
    let fx = Fx::new(OH);
    let o = for_spend(&fx, &["--seeds", &fx.ms1(1), "--keys", &fx.plate(0)]);
    code(&o, 0);
    crate::advice_runs::printed_members(&o, &fx.ms1(1));
    let after = after_migrate(&o);
    assert!(after.iter().any(|l| l.contains(HEIR_SWEEP)), "{after:#?}");
    // The owner's run: no heir line.
    let all = format!("{},{}", fx.ms1(0), fx.ms1(1));
    let o = for_spend(&fx, &["--seeds", &all]);
    code(&o, 0);
    crate::advice_runs::printed_members(&o, &all);
    lacks(&o, HEIR_SWEEP);
    let o = for_spend(&fx, &["--seeds", &fx.ms1(0), "--keys", &fx.plate(1)]);
    code(&o, 0);
    crate::advice_runs::printed_members(&o, &fx.ms1(0));
    lacks(&o, HEIR_SWEEP);
    // Plates alone: who runs it cannot be told.
    let o = for_spend(&fx, &["--keys", &fx.plate(0), &fx.plate(1)]);
    code(&o, 0);
    crate::advice_runs::printed_members(&o, "");
    lacks(&o, HEIR_SWEEP);
    // The heir of a 2-of-3, and one heir of a 2-of-2 of heirs (who signs
    // the later path only with the other heir).
    let fx = Fx::new(TWO_OF_THREE_HEIR);
    let a = seed_and_plates(&fx, 4, 3);
    let o = for_spend(&fx, &a.iter().map(String::as_str).collect::<Vec<_>>());
    code(&o, 0);
    crate::advice_runs::printed_members(&o, &a[1]);
    has(&o, mr_codec::handout::MIGRATE_ON_SPEND);
    has(&o, HEIR_SWEEP);
    let fx = Fx::new(THREE_OF_FIVE_HEIRS);
    let a = seed_and_plates(&fx, 7, 5);
    let o = for_spend(&fx, &a.iter().map(String::as_str).collect::<Vec<_>>());
    code(&o, 0);
    crate::advice_runs::printed_members(&o, &a[1]);
    has(&o, mr_codec::handout::MIGRATE_ON_SPEND);
    has(&o, HEIR_SWEEP);
}

#[test]
fn jf15_member_forspend_cosigner_no_heir_line() {
    // Review r1-I-1: a co-signer of a k-of-n (k >= 2) signs no path alone,
    // but its seed is in a signing set of a path open today: the advice,
    // never the heir line, never "not the owner's".
    for (t, n, seats) in [
        (TWO_OF_THREE_HEIR, 4u8, vec![0u8, 1, 2]),
        (THREE_OF_FIVE_HEIRS, 7, vec![0, 2, 4]),
    ] {
        let fx = Fx::new(t);
        for s in seats {
            let a = seed_and_plates(&fx, n, s);
            let o = for_spend(&fx, &a.iter().map(String::as_str).collect::<Vec<_>>());
            code(&o, 0);
            crate::advice_runs::printed_members(&o, &a[1]);
            has(&o, mr_codec::handout::MIGRATE_ON_SPEND);
            lacks(&o, HEIR_SWEEP);
            lacks(&o, "not the owner's");
            lacks(&o, "to a wallet of your own");
        }
    }
}

#[test]
fn jf15_member_forspend_partial_signer_named() {
    // Review r1-M-1: a seed that gives part of a path's signatures is said
    // to, and the rest are every alternative, not one arbitrary pick.
    let fx = Fx::new(TWO_OF_THREE_HEIR);
    let a = seed_and_plates(&fx, 4, 1);
    let o = for_spend(&fx, &a.iter().map(String::as_str).collect::<Vec<_>>());
    code(&o, 0);
    has(
        &o,
        "  path 2 of @0, @1, @2: your seeds give 1 of the 2 signatures it needs; the rest: @0 or @2; open now",
    );
    lacks(&o, "nothing you gave signs it: it needs @0;");
    has(
        &o,
        "  path @3: nothing you gave signs it: it needs @3; is estimated to open between ",
    );
    // The heir: none of the multisig's signatures, any 2 of its 3 keys.
    let a = seed_and_plates(&fx, 4, 3);
    let o = for_spend(&fx, &a.iter().map(String::as_str).collect::<Vec<_>>());
    code(&o, 0);
    has(
        &o,
        "  path 2 of @0, @1, @2: nothing you gave signs it: it needs any 2 of @0, @1, @2; open now",
    );
    // A 3-of-5 co-signer: 1 of 3, the rest any 2 of the 4 others.
    let fx = Fx::new(THREE_OF_FIVE_HEIRS);
    let a = seed_and_plates(&fx, 7, 2);
    let o = for_spend(&fx, &a.iter().map(String::as_str).collect::<Vec<_>>());
    code(&o, 0);
    has(
        &o,
        "  path 3 of @0, @1, @2, @3, @4: your seeds give 1 of the 3 signatures it needs; the rest: any 2 of @0, @1, @3, @4; open now",
    );
    has(
        &o,
        "  path @5, @6: nothing you gave signs it: it needs @5, @6; is estimated to open between ",
    );
    // One heir of the 2-of-2: 1 of 2, the rest the other heir.
    let a = seed_and_plates(&fx, 7, 6);
    let o = for_spend(&fx, &a.iter().map(String::as_str).collect::<Vec<_>>());
    code(&o, 0);
    has(
        &o,
        "  path @5, @6: your seeds give 1 of the 2 signatures it needs; the rest: @5; is estimated to open between ",
    );
}

// ---- item 16: `upgrade`'s remedy for a typo (J5 F3, F4) ----

/// An `upgrade` of the owner-heir md1 with `witness` (no default witness).
fn up_funded(addr: &str, index: u32, change: bool) -> Vec<String> {
    let u = m13b_common::Up::new(m13b_common::OH);
    let mut a = u.args();
    let k = a.iter().position(|x| x == "--witness-descriptor").unwrap();
    a.drain(k..k + 2);
    a.extend(["--funded-address", addr, "--index", &index.to_string()].map(str::to_owned));
    if change {
        a.push("--change".into());
    }
    a
}

const NEW_ACCOUNT: &str = "the fix is a new md1 card or `create` on a new account (§4)";

#[test]
fn jf16_upgrade_swapped_bindings_remedy() {
    // The witness fits the bound keys the other way round, on a shape where
    // the bindings could have chosen it (one shared origin path, no md1
    // fingerprints): the remedy names `--keys`' `@i=` bindings; the new
    // account only if the rule refuses the rebinding (review r1-M-2).
    let mut u = m13b_common::Up::new(m13b_common::OH);
    u.paths = m13b_common::Paths::Shared;
    // Letters typed at one path (errata E139).
    u = u.accept_letters();
    u.md1_fps = false;
    u.witness_perm = vec![1, 0];
    u.witness = m13b_common::W::Funded {
        index: 0,
        change: false,
    };
    let o = u.run();
    code(&o, 1);
    has(
        &o,
        "witnessed seating @0=record 2 @1=record 1; the rule's seating @0=record 1 @1=record 2; the witness fits these keys bound otherwise: if `--keys`' `@i=` bindings are mistyped, bind each key as the witnessed seating does; if the heir's seating rule then refuses that seating, the fix is a new md1 card or `create` on a new account (§4)",
    );
    lacks(&o, "works only when the funded seating");
}

#[test]
fn jf16_upgrade_genuine_seating_new_account() {
    // Review r1-M-2: where a swapped binding is refused before the witness
    // is read (per-seat origin paths, or md1 fingerprints), a permuted
    // witness is the spec's genuine case, "funded under another seating":
    // L9625-9637's fix, no binding advice.
    let genuine = "witnessed seating @0=record 2 @1=record 1; the rule's seating @0=record 1 @1=record 2; `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)";
    for shared in [false, true] {
        let mut u = m13b_common::Up::new(m13b_common::OH);
        if shared {
            u.paths = m13b_common::Paths::Shared;
            // Letters typed at one path (errata E139).
            u = u.accept_letters();
        }
        u.witness_perm = vec![1, 0];
        for w in [
            m13b_common::W::Auto,
            m13b_common::W::Funded {
                index: 0,
                change: false,
            },
        ] {
            u.witness = w;
            let o = u.run();
            code(&o, 1);
            has(&o, genuine);
            lacks(&o, "bound otherwise");
        }
    }
}

#[test]
fn jf16_upgrade_missing_change_remedy() {
    // A change address without `--change`, and a receive address with it.
    let u = m13b_common::Up::new(m13b_common::OH);
    let o = mr(&up_funded(&u.address(3, true), 3, false));
    code(&o, 1);
    has(
        &o,
        "the rule's seating derives this address at index 3 of the change chain: add `--change`",
    );
    lacks(&o, NEW_ACCOUNT);
    let o = mr(&up_funded(&u.address(3, false), 3, true));
    code(&o, 1);
    has(
        &o,
        "the rule's seating derives this address at index 3 of the receive chain: drop `--change`",
    );
    lacks(&o, NEW_ACCOUNT);
}

#[test]
fn jf16_upgrade_wrong_index_remedy() {
    let u = m13b_common::Up::new(m13b_common::OH);
    let o = mr(&up_funded(&u.address(7, false), 6, false));
    code(&o, 1);
    has(
        &o,
        "the rule's seating derives this address at index 7 of the receive chain: rerun with `--index 7`",
    );
    lacks(&o, NEW_ACCOUNT);
    // The wrong index and the chain at once.
    let o = mr(&up_funded(&u.address(12, true), 6, false));
    code(&o, 1);
    has(
        &o,
        "the rule's seating derives this address at index 12 of the change chain: rerun with `--index 12` and `--change`",
    );
}

#[test]
fn jf16_upgrade_witness_no_seating_keeps_fix() {
    // An address of other keys: no typo fits, and the spec's fix stands.
    let mut other = m13b_common::Up::new(m13b_common::OH);
    other.owners = (0..2)
        .map(|i| mr_codec::corpus_m10a::SeedSpec::tag(i, "jf16-other"))
        .collect();
    let o = mr(&up_funded(&other.address(0, false), 0, false));
    code(&o, 1);
    has(
        &o,
        "no seating of the given keys derives this address at index 0 of the receive chain, and the rule's seating derives it at no index 0 to 999 of either chain: check `--funded-address`, `--index` and that `--keys` holds this wallet's keys; if they do, `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)",
    );
}

#[test]
fn jf16_upgrade_keyless_copy_sibling_remedy() {
    // A keyless copy of the md1 being upgraded, given as `--sibling`: it is
    // that md1, not another wallet on the same keys.
    let u = m13b_common::Up::new(m13b_common::OH);
    let copy = u.md1().join(" ");
    let mut keyed = m13b_common::Up::new(m13b_common::OH).fully_keyed();
    keyed.sibling = vec!["--sibling".into(), copy];
    let o = keyed.run();
    code(&o, 2);
    has(
        &o,
        "has the md1 being upgraded's template, origin paths and fingerprints, but not every seat's xpub: if it is a copy of that md1, it is not its own sibling: drop it from `--sibling`, or give its keys with `--sibling-keys` so `upgrade` sets it aside; if it is another wallet on these keys, the fix is `create` on a new account (§4, §7)",
    );
    lacks(&o, "so the fix is `create` on a new account");
}

#[test]
fn jf16_upgrade_partly_keyed_copy_named() {
    // Review r1-N-4: a copy that keys some seats is not "no xpubs".
    let mut part = m13b_common::Up::new(m13b_common::OH);
    part.keyed = vec![0];
    let copy = part.md1().join(" ");
    let mut keyed = m13b_common::Up::new(m13b_common::OH).fully_keyed();
    keyed.sibling = vec!["--sibling".into(), copy];
    let o = keyed.run();
    code(&o, 2);
    has(
        &o,
        "has the md1 being upgraded's template, origin paths and fingerprints, but not every seat's xpub:",
    );
    lacks(&o, "but no xpubs");
}

#[test]
fn jf16_upgrade_unsearched_seatings_said() {
    // Review r1-M-3: past 6 seats the permutations are not searched; the
    // refusal says so and names the bindings, never "no seating of the
    // given keys". The 3-of-5 with two heirs, funded under the reversed
    // seating at index 5.
    let mut u = m13b_common::Up::new(THREE_OF_FIVE_HEIRS);
    u.witness_perm = (0..7).rev().collect();
    u.witness = m13b_common::W::Funded {
        index: 5,
        change: false,
    };
    let o = u.run();
    code(&o, 1);
    has(&o, "witnessed seating not searched (more than 6 seats);");
    // Per-seat BIP 48 paths with md1 fingerprints: no two seats could swap
    // keys, so the bindings are not named (review r2-N-2).
    has(
        &o,
        "the rule's seating derives this address at no index 0 to 999 of either chain, and other seatings of these keys were not searched (more than 6 seats): check `--funded-address`, `--index` and that `--keys` holds this wallet's keys (an export made without the wallet's passphrase, or with a wrong one, is another key: see \"If a seat's key is in doubt\" in `mr --help`); if they are right, `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)",
    );
    lacks(&o, "no seating of the given keys");
    lacks(&o, "`@i=` bindings");
    // A descriptor witness: the same, without the address's flags; every
    // key a record from `--keys`, so the remedy first names them
    // (mr-batch-2 item (9), the searched form: no two seats could swap).
    u.witness = m13b_common::W::Auto;
    let o = u.run();
    code(&o, 1);
    has(
        &o,
        "witnessed seating not searched (more than 6 seats); the rule's seating @0=record 1 @1=record 2 @2=record 3 @3=record 4 @4=record 5 @5=record 6 @6=record 7; check that `--keys` holds this wallet's keys (an export made without the wallet's passphrase, or with a wrong one, is another key: see \"If a seat's key is in doubt\" in `mr --help`); if it does, `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)",
    );
    lacks(&o, "no seating of the given keys");
    lacks(&o, "`@i=` bindings");
}

#[test]
fn jf9_export_stems_network_given_seeds() {
    // Review r2-N-4 and r2-N-3 of items 12, 15, 16: a `--try-seatings`
    // stem names the run's `--network` (E51 items 9, 10, 11 r1-M-1), and a
    // seed by its position in `--seeds` as GIVEN_SEED_n, never SEED_n, the
    // kits' name for a seed by its letter (SEED_B).
    let fx = Fx::new(MULTI).no_fingerprints();
    let p = plates(&fx);
    let c2 = mr_codec::corpus_m10a::SeedSpec::tag(2, "c2");
    let s = seeds_of(&[&fx.owners[2], &c2]);
    let o = export(
        &fx,
        &[
            "--epochs",
            "0..0",
            "--seeds",
            &s,
            "--keys",
            &p[0],
            &p[1],
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    has(
        &o,
        "stem: mr member MR1_CARD --network testnet --for-spend --epoch EPOCH --slot SLOT --seeds - --keys @0=",
    );
    has(&o, "--seeds - --keys @0=");
    lacks(&o, "--seeds SEED_");
    assert_eq!(angled_commands(&o), Vec::<String>::new());
}

#[test]
fn jf16_upgrade_unsearched_bindings_hint_gated() {
    // Review r2-N-2: past 6 seats, "check `--keys`' `@i=` bindings" is said
    // only where two seats could swap keys (one origin path, the same or no
    // md1 fingerprint, neither keyed by the md1): one shared path and no
    // md1 fingerprints here.
    let mut u = m13b_common::Up::new(THREE_OF_FIVE_HEIRS);
    u.paths = m13b_common::Paths::Shared;
    // Letters typed at one path (errata E139).
    u = u.accept_letters();
    u.md1_fps = false;
    u.witness_perm = (0..7).rev().collect();
    u.witness = m13b_common::W::Funded {
        index: 5,
        change: false,
    };
    let o = u.run();
    code(&o, 1);
    has(
        &o,
        "other seatings of these keys were not searched (more than 6 seats): check `--keys`' `@i=` bindings, `--funded-address`, `--index` and that `--keys` holds this wallet's keys (an export made without the wallet's passphrase, or with a wrong one, is another key: see \"If a seat's key is in doubt\" in `mr --help`); if they are right, ",
    );
    // Every key a record from `--keys` (mr-batch-2 item (9)): the remedy
    // names them and the bindings.
    u.witness = m13b_common::W::Auto;
    let o = u.run();
    code(&o, 1);
    has(
        &o,
        "other seatings of these keys were not searched (more than 6 seats): check that `--keys` holds this wallet's keys (an export made without the wallet's passphrase, or with a wrong one, is another key: see \"If a seat's key is in doubt\" in `mr --help`) and its `@i=` bindings; if they are right, ",
    );
}

#[test]
fn jf16_upgrade_md1_keyed_seat_not_rebindable() {
    // Review r2-M-2: a seat the md1's Pubkeys TLV keys cannot be rebound
    // (`upgrade` keeps the md1's keys), so a witness that fits only with
    // such a seat moved is the genuine case: L9625-9637's fix, no binding
    // advice. A shared path and no md1 fingerprints, the md1 keying @0 or
    // @1.
    for k in [0u8, 1] {
        let mut u = m13b_common::Up::new(m13b_common::OH);
        u.paths = m13b_common::Paths::Shared;
        // Letters typed at one path (errata E139).
        u = u.accept_letters();
        u.md1_fps = false;
        u.keyed = vec![k];
        u.keys_for_keyed = vec![k];
        u.witness_perm = vec![1, 0];
        u.witness = m13b_common::W::Funded {
            index: 0,
            change: false,
        };
        let o = u.run();
        code(&o, 1);
        has(
            &o,
            "`upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)",
        );
        lacks(&o, "bound otherwise");
    }
}

#[test]
fn jf15_member_forspend_heir_line_any_min_lead() {
    // Review r2-N-1: whether a run has the heir's shape does not depend on
    // `--min-lead`. An heir path that opens 1,000 blocks after the tip:
    // under `--min-lead 0` epoch 0 is receivable and its heir path opens
    // within the short-delay threshold; the shape is read at a lead of at
    // least that threshold, so the heir gets the line under every lead.
    let fx = Fx::new(&OH.replace("1260000", "1001000"));
    for lead in ["0", "10", "30"] {
        let o = for_spend(
            &fx,
            &[
                "--seeds",
                &fx.ms1(1),
                "--keys",
                &fx.plate(0),
                "--min-lead",
                lead,
            ],
        );
        code(&o, 0);
        crate::advice_runs::printed_members(&o, &fx.ms1(1));
        has(&o, mr_codec::handout::MIGRATE_ON_SPEND);
        has(&o, HEIR_SWEEP);
        let all = format!("{},{}", fx.ms1(0), fx.ms1(1));
        let o = for_spend(&fx, &["--seeds", &all, "--min-lead", lead]);
        code(&o, 0);
        crate::advice_runs::printed_members(&o, &all);
        has(&o, mr_codec::handout::MIGRATE_ON_SPEND);
        lacks(&o, HEIR_SWEEP);
    }
    // Review rc-N-5: a bare co-signer of a 2-of-3 whose heir path opens
    // 1,000 blocks out, at `--min-lead 0`, gets no heir line.
    let fx = Fx::new("wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1001000))))");
    let o = for_spend(
        &fx,
        &[
            "--seeds",
            &fx.ms1(1),
            "--keys",
            &fx.plate(0),
            &fx.plate(2),
            &fx.plate(3),
            "--min-lead",
            "0",
        ],
    );
    code(&o, 0);
    crate::advice_runs::printed_members(&o, &fx.ms1(1));
    has(&o, mr_codec::handout::MIGRATE_ON_SPEND);
    lacks(&o, HEIR_SWEEP);
}

#[test]
fn jf16_upgrade_witness_md1_other_template() {
    // Review r1-N-2: a `--witness-md1` of another template.
    let mut u = m13b_common::Up::new(m13b_common::OH);
    let other = m13b_common::Up::new(m13b_common::MULTI).fully_keyed();
    u.witness = m13b_common::W::Raw(vec!["--witness-md1".into(), other.md1().join(" ")]);
    let o = u.run();
    code(&o, 1);
    has(
        &o,
        "witnessed seating another template; the rule's seating @0=record 1 @1=record 2; `--witness-md1` is another wallet's md1 card: give a keyed md1 card of this wallet",
    );
}

// ---- review r1 of items 9, 10, 11 (whole-diff-mr-JF-items-9-10-11-r1) ----

/// `verb`'s card first, then each `(flag, values)` in turn; and the same
/// with the card last, after the last flag's values (r1-I-1).
fn card_first_and_last(
    verb: &str,
    card: &[String],
    head: &[&str],
    flags: &[(&str, Vec<String>)],
) -> (Vec<String>, Vec<String>) {
    let mut rest: Vec<String> = head.iter().map(|s| (*s).to_owned()).collect();
    for (f, v) in flags {
        rest.push((*f).to_owned());
        rest.extend(v.iter().cloned());
    }
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    (args(verb, card, &r), card_last(verb, card, &r))
}

#[test]
fn jf9_verify_card_after_seeds_then_keys() {
    // J7 F1's own command, `verify --seeds S --keys P0 P1 <mr1>`: the card
    // typed after two variadic flags in a row is still the card (review
    // r1-I-1), not a value of `--seeds`.
    let fx = Fx::new(MULTI).fully_keyed();
    let p = plates(&fx);
    let (first, last) = card_first_and_last(
        "verify",
        &fx.strings(),
        &["--network", "testnet"],
        &[
            ("--seeds", vec![seeds(&fx, &[0])]),
            ("--keys", vec![p[1].clone(), p[2].clone()]),
        ],
    );
    let want = mr(&first);
    code(&want, 0);
    let o = mr(&last);
    code(&o, 0);
    assert_eq!(out(&want), out(&o));
    lacks(&o, "required arguments were not provided");
}

#[test]
fn jf9_verify_card_after_keys_then_seeds() {
    // The other order, `--keys P1 P2 --seeds S <mr1>`.
    let fx = Fx::new(MULTI).fully_keyed();
    let p = plates(&fx);
    let (first, last) = card_first_and_last(
        "verify",
        &fx.strings(),
        &["--network", "testnet"],
        &[
            ("--keys", vec![p[1].clone(), p[2].clone()]),
            ("--seeds", vec![seeds(&fx, &[0])]),
        ],
    );
    let want = mr(&first);
    code(&want, 0);
    let o = mr(&last);
    code(&o, 0);
    assert_eq!(out(&want), out(&o));
}

#[test]
fn jf9_chunked_card_across_seeds_and_keys() {
    // A chunk set split across both flags, and the card after the flags
    // with another flag between them: every string is the card's, in the
    // order typed (review r1-I-1).
    let fx = Fx::new(MULTI).fully_keyed();
    let card = fx.strings();
    assert!(card.len() >= 2, "a chunk set");
    let p = plates(&fx);
    let s = seeds(&fx, &[0]);
    let want = mr(&args(
        "verify",
        &card,
        &[
            "--network",
            "testnet",
            "--seeds",
            &s,
            "--keys",
            &p[1],
            &p[2],
        ],
    ));
    code(&want, 0);
    // c0 --seeds S c1 --keys P1 P2 c2…
    let mut a = vec!["verify".to_owned(), "--network".into(), "testnet".into()];
    a.push("--seeds".into());
    a.push(s.clone());
    a.push(card[0].clone());
    a.extend(["--keys".to_owned(), p[1].clone(), p[2].clone()]);
    a.extend(card[1..].iter().cloned());
    let o = mr(&a);
    code(&o, 0);
    assert_eq!(out(&want), out(&o));
    // --seeds S --network testnet --keys P1 P2 <every chunk>
    let mut a = vec!["verify".to_owned(), "--seeds".into(), s.clone()];
    a.extend(["--network".to_owned(), "testnet".into()]);
    a.extend(["--keys".to_owned(), p[1].clone(), p[2].clone()]);
    a.extend(card.iter().cloned());
    let o = mr(&a);
    code(&o, 0);
    assert_eq!(out(&want), out(&o));
    // --keys P1 --seeds S --keys P2 <every chunk>, upper case
    let upper: Vec<String> = card.iter().map(|c| c.to_uppercase()).collect();
    let mut a = vec!["verify".to_owned(), "--network".into(), "testnet".into()];
    a.extend(["--keys".to_owned(), p[1].clone()]);
    a.extend(["--seeds".to_owned(), s.clone()]);
    a.extend(["--keys".to_owned(), p[2].clone()]);
    a.extend(upper);
    let o = mr(&a);
    code(&o, 0);
    assert_eq!(out(&want), out(&o));
}

#[test]
fn jf9_upgrade_md1_after_sibling_keys() {
    // Review r1-N-6: `upgrade --sibling-keys` takes 1 or more values too;
    // an md1 typed after it is the card, so both orders run alike.
    let u = m13b_common::Up::new(m13b_common::OH).with(&["--sibling-keys", "@0=x"]);
    let a = u.args();
    let md1 = u.md1();
    let mut b = vec!["upgrade".to_owned()];
    b.extend(a[1 + md1.len()..].iter().cloned());
    b.extend(md1.iter().cloned());
    let want = mr(&a);
    let o = mr(&b);
    lacks(&o, "required arguments were not provided");
    assert_eq!(want.status.code(), o.status.code());
    assert_eq!(out(&want), out(&o));
    assert_eq!(err(&want), err(&o));
}

#[test]
fn jf9_export_card_after_try_seatings() {
    // `export --try-seatings` takes an optional value: a card typed after
    // it is the card, not K.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let tip = tip_args();
    let mut rest: Vec<&str> = tip.iter().map(String::as_str).collect();
    rest.extend([
        "--network",
        "testnet",
        "--keys",
        &p[0],
        &p[1],
        "--try-seatings",
    ]);
    let want = mr(&args("export", &fx.strings(), &rest));
    code(&want, 0);
    let o = mr(&card_last("export", &fx.strings(), &rest));
    code(&o, 0);
    assert_eq!(out(&want), out(&o));
}

/// An `upgrade` on signet of an md1 whose seats sit at `paths`.
fn up_signet(paths: m13b_common::Paths) -> m13b_common::Up {
    let mut u = m13b_common::Up::new(m13b_common::OH);
    u.paths = paths;
    u.network = Network::Signet;
    u
}

#[test]
fn jf10_upgraded_signet_card_reads_on_signet() {
    // Review r1-I-2: plan D7 opens only test networks to `upgrade`, and
    // "Read-side verbs work on any network"; spec §7 L8541-8546 leaves the
    // network of a card with explicit paths to a seed, a plate or an
    // address. An md1 at BIP 48's mainnet path upgraded on signet warns
    // there, and its card reads back on signet with a warning naming the
    // coin type and the network, never a refusal.
    let p: bitcoin::bip32::DerivationPath = "m/48'/0'/0'/2'".parse().unwrap();
    let u = up_signet(m13b_common::Paths::SharedAt(p));
    // Letters typed at one path (errata E139).
    let o = u.clone().accept_letters().run();
    code(&o, 0);
    has(
        &o,
        "warning: the md1 card's origin paths carry coin type 0' (mainnet), but --network is signet: the new card keeps the md1's paths as written and gives signet keys and addresses",
    );
    let card = m13b_common::card_of(&o);
    let warn = "warning: this card's origin paths carry coin type 0' (mainnet), but --network is signet: the card is read on signet, as given; if the wallet is on mainnet, rerun with `--network main`";
    let o = mr(&args("decode", &card, &["--network", "signet"]));
    code(&o, 0);
    has(&o, warn);
    let o = mr(&args(
        "verify",
        &card,
        &[
            "--network",
            "signet",
            "--keys",
            &u.plate(0, true),
            &u.plate(1, true),
        ],
    ));
    code(&o, 0);
    has(&o, warn);
}

#[test]
fn jf10_non_coin_path_card_reads() {
    // Core's legacy `m/0'/0'/k'`: its second step is not a coin type, and
    // the card reads on signet with the warning (review r1-I-2).
    let p: Vec<bitcoin::bip32::DerivationPath> = ["m/0'/0'/0'", "m/0'/0'/1'"]
        .iter()
        .map(|s| s.parse().unwrap())
        .collect();
    let u = up_signet(m13b_common::Paths::Divergent(p));
    let o = u.run();
    code(&o, 0);
    let card = m13b_common::card_of(&o);
    let o = mr(&args("decode", &card, &["--network", "signet"]));
    code(&o, 0);
    has(
        &o,
        "warning: this card's origin paths carry coin type 0' (mainnet), but --network is signet",
    );
}

// ---- review r2 of items 9, 10, 11 (whole-diff-mr-JF-items-9-10-11-r2) ----

#[test]
fn jf10_check_card_network_cases() {
    // Review r2-N-1, changed by spec PR 35: the library's check itself. A
    // card read with `--network` not given is a mainnet read, never refused
    // (§7 `--network`): a path-convention card reads with no warning; an
    // explicit coin-0 card reads on main with no warning and on signet with
    // the coin-type warning naming them.
    use mr_codec::card::Warning;
    use mr_codec::network::check_card_network;
    use mr_codec::plates::Rerun;
    let check = |card: &mr_codec::card::Card, network, given| {
        check_card_network(card, network, given, Rerun::Bare)
    };
    let conv = Fx::new(OH).card();
    assert!(conv.header.path_convention);
    assert!(matches!(check(&conv, Network::Main, false), Ok(None)));
    assert!(matches!(check(&conv, Network::Testnet, true), Ok(None)));
    let p0: bitcoin::bip32::DerivationPath = "m/48'/0'/0'/2'".parse().unwrap();
    // Letters typed at one path (errata E139).
    let o = up_signet(m13b_common::Paths::SharedAt(p0))
        .accept_letters()
        .run();
    code(&o, 0);
    let strings = m13b_common::card_of(&o);
    let card = mr_codec::chunked::decode_strings(&strings, Network::Signet).unwrap();
    assert!(!card.header.path_convention);
    assert_eq!(check(&card, Network::Main, false).unwrap(), None);
    assert_eq!(
        check(&card, Network::Signet, true).unwrap(),
        Some(Warning::CoinType {
            coin: 0,
            network: Network::Signet,
            given: true,
            rerun: Rerun::Bare
        })
    );
    assert_eq!(check(&card, Network::Main, true).unwrap(), None);
}

#[test]
fn jf9_export_card_after_try_seatings_k() {
    // Review r2-N-2: `--try-seatings K` with the card after K reads the
    // same as the card first; a value after `--try-seatings` that is not a
    // number is no K, and is read as the card's (refused as one).
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let tip = tip_args();
    let mut rest: Vec<&str> = tip.iter().map(String::as_str).collect();
    rest.extend([
        "--network",
        "testnet",
        "--keys",
        &p[0],
        &p[1],
        "--try-seatings",
        "1",
    ]);
    let want = mr(&args("export", &fx.strings(), &rest));
    code(&want, 0);
    let o = mr(&card_last("export", &fx.strings(), &rest));
    code(&o, 0);
    assert_eq!(out(&want), out(&o));
    let n = rest.len();
    rest[n - 1] = "x3";
    let o = mr(&card_last("export", &fx.strings(), &rest));
    // Review rc-N-4: with the card after it, `x3` is `--try-seatings`'
    // value, refused by the parser (exit 2, its exact text, the value not
    // echoed), with nothing on stdout.
    code(&o, 64);
    has(
        &o,
        "error: invalid value for '--try-seatings [<K>]' at position 12 (not echoed): invalid digit found in string",
    );
    assert!(!err(&o).contains("x3"), "{}", err(&o));
    assert!(out(&o).is_empty(), "{}", out(&o));
    lacks(&o, "seatings: ");
}

#[test]
fn jf9_printed_mr_commands_name_network() {
    // Review r1-M-1: every `mr` command `create` prints for a card runs as
    // printed once its placeholders are filled: it names the card
    // (MR1_CARD) and the run's `--network`, which a path-convention card
    // needs (E51 item 10).
    let o = c13::Cr::preset("owner-heir").run();
    c13::ok(&o);
    let a = all(&o);
    for want in [
        "`mr verify MR1_CARD --network testnet --set-id ",
        "`mr verify MR1_CARD --network testnet --seeds - ",
        "`mr verify MR1_CARD --network testnet --digest ",
        "choose your receiving epoch with `mr current MR1_CARD --network testnet --height HEIGHT --time TIME --lead LEAD`, HEIGHT and TIME the chain tip's and LEAD your lead",
        // alice's kit holds every seed and so no plate: no `--keys`
        // (review JF8-C r1 I-1).
        "the holder of that seed must run `mr verify MR1_CARD --network testnet --seeds - THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds) at their kit",
    ] {
        assert!(a.contains(want), "no {want:?} in:\n{a}");
    }
    assert!(!a.contains("<mr1>"), "{a}");
    assert!(!a.contains("`mr current --lead"), "{a}");
}

#[test]
fn jf9_verify_commands_name_card() {
    // Review r1-M-2: the sibling's order of a move and the unconfirmed-seed
    // warning name the card and the network as well.
    let mut old = c13::Cr::new(MULTI);
    old.owners = (0..3)
        .map(|j| mr_codec::corpus_m10a::SeedSpec::tag(j, "other"))
        .collect();
    let o = old.run();
    c13::ok(&o);
    let s = c13::card_strings(&o).join(" ");
    let mut c = c13::Cr::new(MULTI);
    c.sibling = vec!["--sibling".into(), s];
    let o = c.run();
    c13::ok(&o);
    let digest = c13::line_starting(&o, "card digest: ")["card digest: ".len()..].to_owned();
    has(
        &o,
        &format!(
            "and at each kit run `mr verify MR1_CARD --network testnet --digest {digest}` and, at a kit that holds a seed, the `mr verify` line the closing checklist below gives its holder, or, at a kit that holds none (a helper's, or an executor's without letters), `mr verify MR1_CARD --network testnet --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS`, each with the new card's plates only (never those step (4) keeps for the old set) and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments the kit's new notes give"
        ),
    );
    let fx = Fx::new(OH).no_fingerprints();
    let sd = seeds(&fx, &[0, 1]);
    let tip = tip_args();
    let mut rest: Vec<&str> = tip.iter().map(String::as_str).collect();
    rest.extend([
        "--network",
        "testnet",
        "--epoch",
        "0",
        "--slot",
        "0",
        "--seeds",
        &sd,
        "--accept-unconfirmed-seeds",
    ]);
    let o = mr(&args("member", &fx.strings(), &rest));
    code(&o, 0);
    has(
        &o,
        "check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each",
    );
}

#[test]
fn jf4_export_rescan_calls_name_wallet() {
    // Review r1-N-5: the rescan and getwalletinfo calls name the wallet as
    // the import calls do; with more than one wallet loaded Core refuses a
    // call without `-rpcwallet` ("Wallet file not specified").
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--history"]);
    code(&o, 0);
    has(
        &o,
        "rerun `bitcoin-cli -testnet -rpcclienttimeout=0 -rpcwallet=WALLET_NAME rescanblockchain` while `bitcoin-cli -testnet -rpcwallet=WALLET_NAME getwalletinfo`'s `txcount` rose",
    );
    has(
        &o,
        "in each `bitcoin-cli` call, replace WALLET_NAME with the name of the watch-only wallet created for this scan",
    );
    lacks(&o, "`bitcoin-cli rescanblockchain`");
}

#[test]
fn jf11_verify_ms1_short_groups() {
    // Review r1-N-2: ms-cli's `--group-size 1` or `2`, with hyphens or
    // commas: still the plate.
    let fx = Fx::new(OH);
    let g = |s: String, n: usize, sep: &str| {
        s.as_bytes()
            .chunks(n)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect::<Vec<_>>()
            .join(sep)
    };
    for (n, sep) in [(1, "-"), (2, ","), (2, " ")] {
        let s = format!("{},{}", g(fx.ms1(0), n, sep), g(fx.ms1(1), n, sep));
        let o = mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--seeds", &s],
        ));
        code(&o, 0);
    }
}

// ---- batch-4 fold owner choice (b): capital placeholders (errata E51) ----

/// Every printed command of `o` (each backquoted `mr …`, and each line
/// from "mr export " or "stem: mr ") with an angle bracket in it: `<` and
/// `>` are redirections in every shell, so a placeholder is in capitals,
/// as MR1_CARD.
fn angled_commands(o: &std::process::Output) -> Vec<String> {
    let t = all(o).replace("\r\n", "\n");
    let mut bad = Vec::new();
    for l in t.lines() {
        let mut cmds: Vec<&str> = l
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|c| c.starts_with("mr "))
            .collect();
        for head in ["mr export ", "stem: mr "] {
            if let Some(k) = l.find(head) {
                cmds.push(&l[k..]);
            }
        }
        for c in cmds {
            if c.contains('<') || c.contains('>') {
                bad.push(c.to_owned());
            }
        }
    }
    bad
}

#[test]
fn jf9_printed_commands_capital_placeholders() {
    // `create`'s closing prints (the verify steps, extra plates per seed),
    // `verify`'s seeds-alone hint, `export`'s next window and its stems.
    let o = c13::Cr::new(MULTI).run();
    code(&o, 0);
    assert_eq!(angled_commands(&o), Vec::<String>::new());
    has(
        &o,
        "--seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD)",
    );
    has(
        &o,
        "--seeds - --keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` (at its seeds prompt, EVERY_SEED_BUT_A)",
    );
    has(
        &o,
        "--seeds - --keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` (at its seeds prompt, SEED_B,SEED_C)",
    );
    let fx = Fx::new(MULTI).no_fingerprints();
    let s = format!("{},{},{}", fx.ms1(0), fx.ms1(1), fx.ms1(2));
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &s],
    ));
    has(&o, "add `--keys RECORDS_OR_PLATES`");
    assert_eq!(angled_commands(&o), Vec::<String>::new());
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--try-seatings"]);
    code(&o, 0);
    has(&o, "mr export SAME_ARGUMENTS --next 1");
    assert_eq!(angled_commands(&o), Vec::<String>::new());
    // Undecided seats (one shared path, no fingerprints): the stems.
    let mut fx = Fx::new(OH).no_fingerprints();
    fx.shared_path = true;
    let o = export_plates(&fx, &["--try-seatings"]);
    code(&o, 0);
    has(
        &o,
        "stem: mr member MR1_CARD --network testnet --for-spend --epoch EPOCH --slot SLOT --keys @0=PLATE_",
    );
    assert_eq!(angled_commands(&o), Vec::<String>::new());
    // `upgrade`'s sweep on a card with a seat it does not key (review r2-M-1
    // of items 12, 15, 16; spec §6 L8128's `--keys <mk1…>`).
    let o = m13b_common::Up::new(&m13b_common::OH.replace("1260000", "900000")).run();
    code(&o, 0);
    has(&o, "--for-spend --as descriptor --height ");
    // Errata E57: the seats' `--seat-check` values follow the keys.
    has(&o, " --keys MK1_PLATES --seat-check ");
    has(&o, "` gives the source");
    assert_eq!(angled_commands(&o), Vec::<String>::new());
}

// ---- fix-list Minors and Nits (errata E51 "fix-list Minors and Nits") ----
// The journeys' FIXLIST "Minor (grouped)" and "Nits" lines, and review
// rc-N-1..N-5 (`whole-diff-mr-JF-minors-recheck-r1`).

/// `verb` on `fx`'s card on testnet at member (0, 0) with the tip.
fn at00(verb: &str, fx: &Fx, given: &[&str]) -> std::process::Output {
    let mut rest: Vec<&str> = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    let tip = tip_args();
    rest.extend(tip.iter().map(String::as_str));
    rest.extend_from_slice(given);
    if verb == "address" {
        rest.extend(["--index", "0"]);
    }
    mr(&args(verb, &fx.strings(), &rest))
}

#[test]
fn jfm_msg_seat_missing_names_flags() {
    // J1, J7 F14: a seat nothing fills names the flags that fill it.
    let fx = Fx::new(OH);
    for verb in ["member", "address"] {
        let o = at00(verb, &fx, &["--keys", &fx.plate(0)]);
        code(&o, 2);
        has(
            &o,
            "mr: seat @1, letter B: no seed and no plate given: give seat @1's seed with `--seeds` or its mk1 plate with `--keys`",
        );
    }
}

#[test]
fn jfm_msg_seat_missing_record_named() {
    // J1 #1: records only, in `member` and `address`, where a record never
    // supplies a key: the refusal names the record.
    let fx = Fx::new(OH);
    for verb in ["member", "address"] {
        let o = at00(verb, &fx, &["--keys", &fx.record(0), &fx.record(1)]);
        code(&o, 2);
        has(
            &o,
            "mr: seat @0, letter A: no seed and no plate given (record 1 at its path confirms a seat a seed fills, and never supplies its key here): give seat @0's seed with `--seeds` or its mk1 plate with `--keys`",
        );
    }
}

#[test]
fn jfm_msg_bip39_diagnosis() {
    // J1 #7, J7 F9: an invalid phrase says why, naming positions and no
    // word.
    let fx = Fx::new(OH);
    let words = mr_codec::corpus_m10a::test_words(0, TAG);
    let w: Vec<&str> = words.split_whitespace().collect();
    let run = |seed: &str| {
        mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--seeds", seed],
        ))
    };
    // A word in no list at position 4.
    let mut v = w.clone();
    v[3] = "qqqqqq";
    let o = run(&v.join(" "));
    code(&o, 2);
    has(
        &o,
        "seed 1: these words are not a valid BIP-39 phrase in any wordlist: word 4 is not in the English list, the list the other words are in",
    );
    // Two at 2 and 9.
    let mut v = w.clone();
    v[1] = "qqqqqq";
    v[8] = "xxxxxx";
    let o = run(&v.join(" "));
    has(
        &o,
        "wordlist: words 2 and 9 are not in the English list, the list most of the words are in",
    );
    // Two words swapped: every word a list word, the checksum fails.
    let mut v = w.clone();
    v.swap(4, 5);
    let o = run(&v.join(" "));
    has(
        &o,
        "seed 1: these words are not a valid BIP-39 phrase in any wordlist: every word is in the English list, but the checksum fails: a word is wrong (another list word) or two words are swapped",
    );
    for x in &w {
        assert!(
            !err(&o).split_whitespace().any(|t| t == *x),
            "a word echoed: {}",
            err(&o)
        );
    }
    // A word dropped: the count.
    let o = run(&w[..23].join(" "));
    has(
        &o,
        "seed 1: these words are not a valid BIP-39 phrase in any wordlist: 23 words, and a BIP-39 phrase has 12, 15, 18, 21 or 24",
    );
}

#[test]
fn jfm_msg_missing_delta_names_flag() {
    // J2 F8, J5 F7: a height after() with no delta names `--delta-blocks`.
    let mut c = c13::Cr::new(c13::OH);
    c.table = vec!["--preset".into(), "classic".into()];
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "mr: a height after() needs its delta, and the header carries none: give `--delta-blocks N`",
    );
}

#[test]
fn jfm_msg_deadline_refusal_names_for_spend() {
    // J3 F5: a hand-out refused for its deadline names `--for-spend`.
    let fx = Fx::new(&OH.replace("1260000", "1001000"));
    for verb in ["member", "address"] {
        let o = at00(verb, &fx, &["--keys", &fx.plate(0), &fx.plate(1)]);
        code(&o, 8);
        has(&o, "closer than --min-lead to the tip");
        has(
            &o,
            "to spend from this member rather than hand it out, run `mr member` with `--for-spend`, which skips this guardrail",
        );
    }
    let o = for_spend(&fx, &["--keys", &fx.plate(0), &fx.plate(1)]);
    code(&o, 0);
    lacks(&o, "rather than hand it out");
}

#[test]
fn jfm_msg_anchor_range_names_flag() {
    // J5 F8: an anchor outside its kind's range (spec §4 D L4339-4343)
    // names its flag, not "slot 1 has no valid epoch".
    let older = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
    let c = c13::Cr::new(older).with(&[
        "--delta-seconds",
        "31536000",
        "--anchor-time",
        "2200000000",
        "--epochs",
    ]);
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "mr: `--anchor-time 2200000000`: an anchor time is 500,000,000 … 2,147,483,647 (0x7FFF_FFFF, 2038-01-19), the most a time lock can be (§4)",
    );
    let c = c13::Cr::new(older).with(&[
        "--delta-blocks",
        "52560",
        "--anchor-height",
        "600000000",
        "--epochs",
    ]);
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "mr: `--anchor-height 600000000`: an anchor height is 1 … 499,999,999 (§4)",
    );
}

#[test]
fn jfm_msg_record_not_key_names_plate() {
    // J1 #18, J6 F8: `decode` takes no keys; the record's refusal names
    // the plate.
    let fx = Fx::new(OH);
    let o = export_tip(&fx, &["--keys", &fx.record(0), &fx.plate(1)]);
    code(&o, 2);
    has(
        &o,
        "a `[fingerprint/path]xpub` record is a key only in `create`, `upgrade` and `verify`, and confirms a seed in `member` and `address`: give the seat's mk1 plate (`mk encode` mints it from the record, once its seat check matches the seat holder's: a plate minted from a record is only filled, and nothing on this card ties its key to this wallet)",
    );
    lacks(&o, "`decode`");
}

#[test]
fn jfm_msg_binding_path_reason() {
    // J4 F10: a plate bound to a seat at another path is refused for its
    // path in `member`, `address` and `verify`, as `export` says it.
    let fx = Fx::new(OH);
    let b0 = format!("@1={}", fx.plate(0));
    let b1 = format!("@0={}", fx.plate(1));
    let want = "`@0=`: plate 2 is at m/270028'/1'/1', not at seat @0's path m/270028'/1'/0'";
    for verb in ["member", "address"] {
        let o = at00(verb, &fx, &["--keys", &b0, &b1]);
        code(&o, 2);
        has(&o, want);
        lacks(&o, "differs from the seating rule");
    }
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys", &b0, &b1],
    ));
    code(&o, 2);
    has(&o, want);
}

/// A card whose seat @0's key record gave fingerprint 00000000, and seat
/// @0's owner's plate (with its real fingerprint).
fn zero_fp_card() -> (c13::Cr, Vec<String>, String) {
    let mut c = c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"]);
    let real = c.record(0);
    let zero = format!("[00000000{}", &real[real.find('/').expect("origin")..]);
    c.record_over.insert(0, zero);
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@0".to_owned()]);
    let o = c.run();
    c13::ok(&o);
    let card = c13::card_strings(&o);
    c13::minted(&o, Network::Testnet);
    let seed = c.owners[0].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = c.path(0).parse().expect("path");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let kc = mk_codec::KeyCard::new(Vec::new(), Some(seed.master_fingerprint()), path, xpub);
    (c, card, mk_codec::encode(&kc).expect("mk1").join(" "))
}

/// `api::record_plates` on `card` and `keys` (testnet), on a stack the codec accepts.
fn record_plates_call(card: Vec<String>, keys: Vec<String>) -> Result<Vec<String>, (u8, String)> {
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            mr_codec::api::record_plates(card, keys, Network::Testnet, mr_codec::api::PlateUse::Cut)
        })
        .unwrap()
        .join()
        .unwrap()
        .map_err(|f| (f.code, f.message))
}

#[test]
fn api_record_plates_refuse_real_fingerprint_on_zero_seat() {
    let (c, card, _plate) = zero_fp_card();
    let seed = c.owners[0].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = c.path(0).parse().expect("path");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let q = path.to_string().trim_start_matches("m/").to_owned();
    let rec = format!("[{}/{q}]{xpub}", seed.master_fingerprint());
    let f = seed.master_fingerprint();
    assert_eq!(
        record_plates_call(card, vec![rec]),
        Err((
            1,
            format!(
                "record 1: at seat @0's path m/270028'/1'/0' it carries fingerprint {f}, and the card declares master fingerprint 00000000 for seat @0: give it as `[00000000/270028'/1'/0']XPUB`, the record its signer exports at m/270028'/1'/0' with 00000000 in place of its fingerprint"
            )
        ))
    );
}

#[test]
fn api_record_plates_zero_record_on_zero_seat_mints() {
    let (c, card, _plate) = zero_fp_card();
    let got = record_plates_call(card, vec![c.record(0)]).expect("mints");
    assert_eq!(got.len(), 1);
    let plate: Vec<&str> = got[0].split(' ').collect();
    let want = Some(bitcoin::bip32::Fingerprint::from([0u8; 4]));
    assert_eq!(mk_codec::decode(&plate).unwrap().origin_fingerprint, want);
}

#[test]
fn jfm_msg_zero_fingerprint_seat() {
    // J7 F10: a seat that declares 00000000 says what seats it, and `verify`
    // no longer points to `export --try-seatings`.
    let (c, card, plate) = zero_fp_card();
    let seeds = format!("{},{}", ms1_of(&c.owners[0]), ms1_of(&c.owners[1]));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &seeds],
    ));
    code(&o, 2);
    has(
        &o,
        "mr: seat @0, letter A: the card declares master fingerprint 00000000 for it, which matches no seed (§4): give the seat's mk1 plate minted from its key record, which carries 00000000, with `--keys`",
    );
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &seeds, "--keys", &plate],
    ));
    code(&o, 1);
    has(
        &o,
        "and the card declares master fingerprint 00000000 for seat @0, which only a plate carrying 00000000 satisfies (§4); give the seat's mk1 plate minted from its key record",
    );
    lacks(&o, "--try-seatings");
}

#[test]
fn jfm_msg_policy_header_one_of_seats() {
    // J2 F11, J4 F5: a signer holds one of the seats.
    let fx = Fx::new(OH);
    let o = at00(
        "member",
        &fx,
        &[
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--as",
            "policy",
            "--seat-check",
            &fx.seat_check(0),
            "--seat-check",
            &fx.seat_check(1),
        ],
    );
    code(&o, 0);
    has(
        &o,
        "policy (for registration on a signer holding one of seats @0, @1):",
    );
}

#[test]
fn jfm_msg_missing_tip_usage_exit_2() {
    // J1 #9: a missing tip is a usage error (exit 2) in `create` and
    // `upgrade` as the parser makes it in `member`, `current` and `address`
    // (spec L8594-8596).
    let c = c13::Cr::new(c13::OH);
    let a: Vec<String> = c
        .args()
        .into_iter()
        .filter(|x| {
            x != "--height"
                && x != "--time"
                && x != &c.tip.0.to_string()
                && x != &c.tip.1.to_string()
        })
        .collect();
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "mr: create needs the tip: --height H --time T (the tool never reads the machine's clock; they are `blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`)",
    );
    let fx = Fx::new(OH);
    let o = mr(&args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
        ],
    ));
    code(&o, 64);
}

#[test]
fn jfm_msg_compromised_member_names_for_spend() {
    // J6 F9: `member --compromised` without `--for-spend` is refused naming
    // the flag that sweeps (review r1-N-5: the run, not the constant).
    let fx = Fx::new(OH);
    let o = at00(
        "member",
        &fx,
        &["--keys", &fx.plate(0), &fx.plate(1), "--compromised"],
    );
    code(&o, 8);
    assert!(out(&o).is_empty(), "{}", out(&o));
    assert!(
        err(&o).contains(
            "never wallets to register or fund; §7a: to sweep one, rerun with `--for-spend`"
        ),
        "{}",
        err(&o)
    );
}

#[test]
fn jfm_export_member_h_form_one_checksum() {
    // J1 #17, J3 F8: `member` writes hardened steps `h`, as `export` does
    // (spec L10549), so one descriptor has one checksum across the verbs.
    let fx = Fx::new(OH);
    let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
    let o = at00(
        "member",
        &fx,
        &[
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--seat-check",
            &v0,
            "--seat-check",
            &v1,
        ],
    );
    code(&o, 0);
    let receive = lines_with(&out(&o), "receive: ")
        .first()
        .expect("receive line")
        .trim_start_matches("receive: ")
        .to_owned();
    assert!(!receive.contains('\''), "{receive}");
    assert_eq!(ex::h_form(&receive), receive);
    let e = export_tip(&fx, &["--keys", &fx.plate(0), &fx.plate(1)]);
    code(&e, 0);
    assert!(
        out(&e).contains(&receive),
        "export prints member's descriptor"
    );
    let o = for_spend(&fx, &["--keys", &fx.plate(0), &fx.plate(1)]);
    code(&o, 0);
    assert!(!out(&o).contains('\''), "{}", out(&o));
    assert!(out(&o).contains(&receive), "{}", out(&o));
}

#[test]
fn jfm_export_member_xpub_text_note() {
    // J1 #6, J4 F7: the descriptor's xpub text is the card's form; the run
    // says so and names each seat's seat check to compare.
    let fx = Fx::new(OH);
    let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
    let o = at00(
        "member",
        &fx,
        &[
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--seat-check",
            &v0,
            "--seat-check",
            &v1,
        ],
    );
    code(&o, 0);
    has(
        &o,
        &format!(
            "the descriptor's xpub text is the card's form (depth and parent fingerprint of no device's key): it will not match a device's or an mk1 plate's xpub text; compare seat checks: @0 {}, @1 {}",
            fx.sc(0),
            fx.sc(1)
        ),
    );
}

#[cfg(unix)]
#[test]
fn jfm_export_heir_file_private_and_replaced_said() {
    // J1 #11: the heir file is created 0600, and a second run says it
    // replaced the file.
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new(OH);
    let path = heir_path("jfm_heir_0600.txt");
    let _ = std::fs::remove_file(&path);
    let p = path.to_string_lossy().into_owned();
    let o = export_tip(
        &fx,
        &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p],
    );
    code(&o, 0);
    has(&o, "heir file written (the `--heir-file` path)");
    lacks(&o, "replacing");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{mode:o}");
    // An existing file, made world-readable: replaced, said, and 0600.
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let o = export_tip(
        &fx,
        &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p],
    );
    code(&o, 0);
    has(
        &o,
        "heir file written (the `--heir-file` path, replacing the file that was there)",
    );
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{mode:o}");
}

#[test]
fn jfm_export_epochs_clamped_said() {
    // J5 F6: `--epochs a..b` past the card's last valid epoch is clamped,
    // and said; a start past it is refused before any range is printed.
    let fx = Fx::new(OH);
    let o = export(
        &fx,
        &[
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--epochs",
            "9480..9600",
        ],
    );
    code(&o, 0);
    let line = lines_with(&out(&o), "epochs 9480 … ")
        .first()
        .cloned()
        .expect("range line");
    assert!(
        line.contains("(--epochs, clamped to the card's last valid epoch "),
        "{line}"
    );
    has(
        &o,
        "warning: `--epochs` ends past the card's last valid epoch ",
    );
    let o = export(
        &fx,
        &[
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--epochs",
            "20000..20001",
        ],
    );
    code(&o, 2);
    lacks(&o, "epochs 20000 … ");
    has(
        &o,
        "epoch 20000 does not exist on this card: its last valid epoch is ",
    );
    // Before any line (review r1-M-3): no card or rule line either.
    assert!(out(&o).is_empty(), "{}", out(&o));
}

// ---- fix-list Minors: `repair` and `units` (J7 F4/F6/F15, J5 F11) ----

#[test]
fn jfm_repair_indel_hint() {
    // J7 F6: a character left out or added is not a substitution; the
    // refusal says so and what to check, rather than only "more than 4
    // substitutions" (spec §3: repair corrects substitutions only).
    let fx = Fx::new(OH);
    let s = fx.strings();
    let mut gone: Vec<char> = s[0].chars().collect();
    gone.remove(12);
    let gone: String = gone.into_iter().collect();
    let mut added: Vec<char> = s[0].chars().collect();
    added.insert(12, 'q');
    let added: String = added.into_iter().collect();
    for bad in [gone, added] {
        let o = mr(&["repair", &bad]);
        code(&o, 2);
        has(
            &o,
            "more than 4 substitutions, or a character left out or added (which `mr repair` does not correct); the string cannot be corrected: count its characters and check each against the engraving",
        );
    }
}

#[test]
fn jfm_repair_single_card_in_chunk_set() {
    // J7 F4: a single-string card given among a chunk set's strings is
    // named as such, not as a chunked flag (the chunk flag says
    // which it is; the first symbol is the version for both), in
    // `repair` (exit 2) and in `decode` (exit 2).
    let big = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let mut set = big.strings();
    assert!(set.len() >= 2);
    let single = Fx::new(OH).strings();
    set[1] = single[0].clone();
    let want = "string 1 (strings count from 0, as in `mr repair`) is a single-string card, not a chunk of a chunk set: read it on its own, and give the chunk set without it";
    let mut a = vec!["repair".to_owned()];
    a.extend(set.clone());
    let o = mr(&a);
    code(&o, 2);
    // Inside `mr repair` the numbering note does not name the verb (errata
    // E56 "Nits batch B").
    has(&o, &want.replace(", as in `mr repair`)", ")"));
    lacks(&o, "chunked flag");
    let o = mr(&args("decode", &set, &["--network", "testnet"]));
    code(&o, 2);
    has(&o, want);
    lacks(&o, "chunked flag");
}

#[test]
fn jfm_repair_unquoted_groups_named() {
    // J7 F15: an mr1 string written in groups and given unquoted reaches
    // `mr` as several arguments; the refusal says so and to quote it,
    // never "1 symbols".
    let fx = Fx::new(OH);
    let s = fx.strings();
    let groups: Vec<String> = s[0]
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap().to_owned())
        .collect();
    let want = "the arguments after `mr1` look like the groups of one mr1 string that the shell split at its spaces: quote the whole string ('mr1… … …') or give it without spaces";
    let mut a = vec!["repair".to_owned()];
    a.extend(groups.clone());
    let o = mr(&a);
    code(&o, 2);
    has(&o, want);
    lacks(&o, "1 symbols");
    let o = mr(&args("decode", &groups, &["--network", "testnet"]));
    code(&o, 2);
    has(&o, want);
    // A hand-out verb refuses the first group that is not `mr1…` at the
    // parser, with the same hint.
    let o = mr(&args(
        "member",
        &groups,
        &["--network", "testnet", "--epoch", "0", "--slot", "0"],
    ));
    code(&o, 2);
    has(
        &o,
        "if it is a group of an mr1 string that the shell split at its spaces, quote the whole string",
    );
    // A full-length string whose prefix is misread (`nr1…`) is that
    // string's own refusal, with its index, not "groups" (review r1-M-1):
    // only short runs are taken for groups.
    let misread = format!("n{}", &s[0][1..]);
    for verb in ["repair", "decode"] {
        let o = mr(&args(
            verb,
            &[s[0].clone(), misread.clone()],
            &["--network", "testnet"][..if verb == "repair" { 0 } else { 2 }],
        ));
        lacks(&o, "split at its spaces");
        has(&o, "string 1 (strings count from 0");
        has(&o, "prefix mr1");
    }
    // A single symbol is "1 symbol".
    let o = mr(&["repair", "mr1q"]);
    code(&o, 2);
    has(&o, "the string has 1 symbol after mr1;");
}

#[test]
fn jfm_units_reads_md1() {
    // J5 F11: `mr units` reads an md1 card (its units, in the order
    // `upgrade --slots` takes), as it reads the same template.
    let u = m13b_common::Up::new(m13b_common::OH);
    let md1 = u.md1();
    let o = mr(&args("units", &md1, &[]));
    code(&o, 0);
    let t = mr(&[
        "units",
        "wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),after(1260000))))",
    ]);
    code(&t, 0);
    assert_eq!(out(&o), out(&t));
    assert!(!out(&o).is_empty());
    // An mk1 string is still refused unechoed.
    let fx = Fx::new(OH);
    let p = fx.plate(0);
    let first = p.split_whitespace().next().unwrap().to_owned();
    let o = mr(&["units", &first]);
    code(&o, 2);
    has(&o, "an mk1 string");
}

// ---- fix-list Minors: `create` and its kits (J1, J2 F5, J3 F10, J4 F9) ----

/// OH on the test tip with the default delta, as `m13a`'s guard rows use.
fn oh13() -> c13::Cr {
    c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"])
}

/// A rows file under the test scratch dir.
fn rows13(name: &str, text: &str) -> String {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    scratch(
        &format!("jfm-create-{name}-{}-{k}.rows", std::process::id()),
        text,
    )
}

#[test]
fn jfm_create_kit_note_open_slot() {
    // J1: an unmarked row the open test finds open at the first receivable
    // epoch needs `--open-slot` at hand-out (spec §6), so the creator's
    // kit notes name it rather than "needs no consent".
    let f = rows13("open", "keep open\n");
    let o = oh13().table(&["--slots", &f]).run();
    c13::ok(&o);
    has(
        &o,
        "slot 1: a hand-out needs `--open-slot`, which the card does not record",
    );
    // A marked row with its open-consent bit set needs none.
    let o = oh13()
        .table(&["--slots", &f])
        .with(&["--own-wallet", "1", "--open-slot"])
        .run();
    c13::ok(&o);
    has(&o, "slot 1: a hand-out needs no consent");
}

#[test]
fn jfm_create_relative_opening_said() {
    // J2 F5: a path with a relative lock opens at each deposit's
    // confirmation plus its wait; the height printed is for a deposit at
    // the tip, and the line says so.
    let o = c13::Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1010000))))")
        .with(&["--delta-blocks", "52560", "--reorder-slot"])
        .table(&["--slots", &rows13("aw", "add-wait:7000 keep\n")])
        .run();
    code(&o, 8);
    let t = all(&o).replace("\r\n", "\n");
    let at0 = t
        .lines()
        .find(|l| {
            l.contains("the @0 path is estimated to open between ")
                && l.contains("(block 1,007,000)")
        })
        .expect("the @0 line");
    assert!(
        at0.ends_with(
            " for a deposit at the tip: each UTXO's confirmation + 7,000 blocks (43 to 54 days)"
        ),
        "{at0}"
    );
    let at1 = t
        .lines()
        .find(|l| {
            l.contains("the @1 path is estimated to open between ")
                && l.contains("(block 1,010,000)")
        })
        .expect("the @1 line");
    assert!(!at1.contains("confirmation"), "{at1}");
}

#[test]
fn jfm_create_kit_network_and_opening() {
    // J3 F10: every kit says the card's network and when each path of
    // member (E, 0) opens, E the first receivable epoch at the run's tip.
    let o = oh13().run();
    c13::ok(&o);
    has(
        &o,
        "network: testnet; every `mr` command for this card takes `--network testnet`",
    );
    has(
        &o,
        "member (0, 0), the first receivable at this run's tip: @0 any time; @1 from height ",
    );
}

/// The kit notes and the opening lines of `create` say how many keys a path
/// needs, not only which: a 2-of-3 that decays to 1 is not a 3-of-3 that
/// decays to 2. The kit line names each path as `mr export` labels the member.
#[test]
fn jfm_create_paths_name_the_quorum() {
    const THREE: &str = "@0, @1, @2";
    let wait = "each UTXO's confirmation + 52,560 blocks (328 to 402 days)";
    let decays =
        |k: usize, lock: &str| format!("wsh(thresh({k},pk(@0),s:pk(@1),s:pk(@2),sln:{lock}))");
    let head = "member (0, 0), the first receivable at this run's tip: ";
    for (template, want) in [
        (
            "wsh(multi(2,@0,@1,@2))".to_owned(),
            format!("2 of {THREE} any time"),
        ),
        (
            decays(2, "older(52560)"),
            format!("2 of {THREE} any time; 1 of {THREE} {wait}"),
        ),
        (
            decays(3, "older(52560)"),
            format!("{THREE} any time; 2 of {THREE} {wait}"),
        ),
    ] {
        let o = c13::Cr::new(&template).run();
        c13::ok(&o);
        let t = out(&o).replace("\r\n", "\n");
        let kits: Vec<&str> = t
            .lines()
            .filter_map(|l| l.trim_start().strip_prefix(head))
            .collect();
        assert!(!kits.is_empty(), "{t}");
        for l in kits {
            assert_eq!(l, want, "{template}");
        }
        let card = c13::minted(&o, mr_codec::Network::Testnet);
        let map = mr_codec::paths::CardSeatMap::new(vec![0, 1, 2]);
        let ev = card.evaluator();
        assert_eq!(
            mr_codec::export::member_unlocks(ev, 0, 0, None, &map).expect("a member"),
            want,
            "{template}"
        );
    }
    // The opening line of `create`, for a height and for a wait.
    for (lock, axis, tail) in [
        (
            "after(1260000)",
            &["--delta-blocks", "52560"][..],
            "(block 1,260,000)",
        ),
        ("older(52560)", &[][..], wait),
    ] {
        for (k, keys) in [(2, format!("1 of {THREE}")), (3, format!("2 of {THREE}"))] {
            let o = c13::Cr::new(&decays(k, lock)).with(axis).run();
            c13::ok(&o);
            let t = all(&o).replace("\r\n", "\n");
            let start = format!("slot 0: the {keys} path is estimated to open between ");
            assert!(
                t.lines()
                    .any(|l| l.starts_with(&start) && l.ends_with(tail)),
                "{start}: {t}"
            );
        }
    }
}

/// The verbs that read a card say how many keys a path needs too: with the
/// keys alone, both paths of a decaying 2-of-3 read "@0, @1, @2", and one of
/// two heirs reads that he needs the other.
#[test]
fn jfm_reading_verbs_name_the_quorum() {
    const THREE: &str = "@0, @1, @2";
    const WAIT: &str = "52,560 blocks (328 to 402 days)";
    let run = |fx: &Fx, verb: &str, rest: &[&str]| {
        let mut a = args(verb, &fx.strings(), &["--network", "testnet"]);
        a.extend(tip_args());
        a.extend(rest.iter().map(|s| (*s).to_owned()));
        let o = mr(&a);
        code(&o, 0);
        all(&o).replace("\r\n", "\n")
    };
    let line = |t: &str, want: &str| {
        assert!(t.lines().any(|l| l.contains(want)), "{want:?} in:\n{t}");
    };
    let decays = Fx::new("wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2),sln:older(52560)))")
        .axis(NO_AXIS)
        .fully_keyed();
    line(
        &run(&decays, "current", &["--lead", "2y"]),
        &format!("path 1 of {THREE} opens {WAIT} after each deposit confirms"),
    );
    let member = ["--epoch", "0", "--slot", "0"];
    let t = run(&decays, "member", &[&member[..], &["--for-spend"]].concat());
    line(
        &t,
        &format!(
            "slot 0 at epoch 0: the 1 of {THREE} path: deadline = each UTXO's confirmation + {WAIT}"
        ),
    );
    line(
        &t,
        &format!("  the 2 of {THREE} path: no lock: the defaults work"),
    );
    line(
        &t,
        &format!("  the 1 of {THREE} path: that input's `sequence` 52560"),
    );
    // Two paths to their heirs: the boundary's warning names both.
    let heirs = Fx::new(
        "wsh(or_d(pk(@0),or_i(and_v(v:thresh(1,pkh(@1),a:pkh(@2)),older(52560)),and_v(v:thresh(1,pkh(@3),a:pkh(@4)),after(1010000)))))",
    )
    .fully_keyed();
    line(
        &run(&heirs, "current", &["--lead", "1d"]),
        "if path 1 of @3, @4 is an heir's: at slot 0, epoch 0 passed its boundary at block 957,440: a coin deposited now opens path 1 of @1, @2 no earlier than path 1 of @3, @4's after() date",
    );
    // A row that moves, clamps or adds a lock.
    let rows = |row: &str| {
        Fx::new("wsh(or_d(multi(2,@0,@1,@2),and_v(v:thresh(1,pkh(@3),a:pkh(@4)),after(1260000))))")
            .rows(&[row])
            .fully_keyed()
    };
    let slot1 = ["--epoch", "0", "--slot", "1", "--index", "0"];
    line(
        &run(&rows("keep shift:+1"), "address", &slot1),
        "1 of @3, @4 path is estimated to open between ",
    );
    let consents = ["--open-slot", "--accept-deadline", "--accept-clamped"];
    line(
        &run(
            &rows("keep shift:-24"),
            "address",
            &[&slot1[..], &consents[..]].concat(),
        ),
        "spendable immediately by 1 of @3, @4",
    );
    line(
        &run(&rows("add-wait:144 keep"), "member", &member),
        &format!("unlocked here: 2 of {THREE}; locked at slot 1"),
    );
}

#[test]
fn jfm_create_all_twelve_word_seeds_named() {
    // J1: two 12-word seeds are named in one refusal, with every flag.
    let english = mr_codec::seeds::SeedLanguage::English;
    let s0 = c13::seed_in(0, c13::TAG, 16, english, "");
    let s1 = c13::seed_in(1, c13::TAG, 16, english, "");
    let mut c = oh13();
    for (i, s) in [(0u32, &s0), (1, &s1)] {
        let path = c.path(i);
        c.record_over.insert(i, c13::record_of(s, &path, c.network));
        c.letter_over.insert(i, (b'A' + s.letter()) as char);
    }
    let (p0, p1) = (s0.words_text().to_string(), s1.words_text().to_string());
    let o = c.clone().with(&["--seeds", &p0, "--seeds", &p1]).run();
    code(&o, 8);
    has(
        &o,
        "seeds 1 and 2 have 12 words: a chosen word 1 leaves 117 random bits: make 24-word seeds instead, or pass `--accept-12-word 1 --accept-12-word 2` only for a seed whose word 1 came at random",
    );
    let o = c
        .with(&[
            "--seeds",
            &p0,
            "--seeds",
            &p1,
            "--accept-12-word",
            "1",
            "--accept-12-word",
            "2",
        ])
        .run();
    c13::ok(&o);
}

#[test]
fn jfm_create_all_typed_letters_named() {
    // J4 F9: every typed letter nothing confirms is named in one refusal.
    let o = oh13().with(&["--no-fingerprints"]).run();
    code(&o, 8);
    let t = all(&o);
    assert!(
        t.contains("seats @0 (letter ") && t.contains(") and @1 (letter "),
        "{t}"
    );
    has(
        &o,
        "letters typed, not checked against a seed: on this card a wrong letter cannot be corrected at recovery; give their seeds or `--word1`, or pass `--accept-typed-letter @0 --accept-typed-letter @1`",
    );
}

#[test]
fn jfm_create_all_sibling_collisions_named() {
    // J1: every colliding seat is named in one refusal.
    let c = c13::Cr::new(c13::MULTI);
    let o = c.run();
    c13::ok(&o);
    let s = c13::card_strings(&o).join(" ");
    let mut c = c;
    c.sibling = vec!["--sibling".into(), s];
    let o = c.run();
    code(&o, 2);
    has(&o, "this card's seat @0 collides with set ");
    has(
        &o,
        "; this card's seats @1 and @2 collide with it too: bump each colliding seat's round",
    );
}

// ---- fix-list Nits ----

#[test]
fn jfn_set_end_grouped() {
    // J3 F12, J5 F13: slots that end alike are said once.
    let fx = Fx::new(OH).rows(&["keep keep", "keep keep"]);
    let o = mr(&args("decode", &fx.strings(), &["--network", "testnet"]));
    code(&o, 0);
    has(&o, "slots 0-2 end at epoch ");
    lacks(&o, "slot 1 ends at epoch");
}

#[test]
fn jfn_deadline_once() {
    // J5 F14: two paths that share a lock value give one deadline line.
    let fx = Fx::new(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),after(1260000)))))",
    )
    .fully_keyed();
    let o = at00("member", &fx, &[]);
    code(&o, 0);
    let t = all(&o);
    assert_eq!(t.matches("deadline height 1,260,000").count(), 1, "{t}");
    assert!(!t.contains("deadline: height 1,260,000"), "{t}");
}

#[test]
fn jfn_current_epoch0_no_migration() {
    // J2 F16, J3 F14, J5 F10: epoch 0 has nothing older to migrate from.
    let fx = Fx::new(OH).rows(&["keep shift:+1"]);
    let mut rest: Vec<String> = ["--network", "testnet", "--lead", "5y", "--slot", "1"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    rest.extend(tip_args());
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = mr(&args("current", &fx.strings(), &rest));
    code(&o, 0);
    has(
        &o,
        "epoch 0 is the card's first: funds at slot 1 have no older epoch to migrate from; every row keeps its slot, and only an open row's funds go to slot 0 (§7a)",
    );
    lacks(&o, "migrate to slot 1 of epoch 0");
}

#[test]
fn jfn_accept_tip_not_suggested_when_given() {
    // J2 F10, J5 F16: a tip far from the anchor off mainnet warns (on signet:
    // testnet3 gets one line without release advice, errata E52 R2-27); once
    // `--accept-tip` is given the warning says so instead of suggesting it.
    let fx = Fx::new(OH);
    let tip = tip_args();
    let t: i64 = tip[3].parse().expect("time");
    let late = (t + 400 * 86_400).to_string();
    let run = |extra: &[&str]| {
        let mut rest: Vec<&str> = vec![
            "--network",
            "signet",
            "--height",
            &tip[1],
            "--time",
            &late,
            "--lead",
            "1y",
        ];
        rest.extend_from_slice(extra);
        mr(&args("current", &fx.strings(), &rest))
    };
    let o = run(&[]);
    has(&o, "getblockchaininfo`) or `--accept-tip`");
    let o = run(&["--accept-tip"]);
    has(&o, "getblockchaininfo`) (`--accept-tip` is given)");
    lacks(&o, "or `--accept-tip`");
}

#[test]
fn jfn_plurals() {
    // J7 F16, J3 F13: one slot, one seat, one seed are singular.
    let o = c13::Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1010000))))")
        .with(&[
            "--delta-blocks",
            "52560",
            "--reorder-slot",
            "--lockup-slot",
            "--lockup-no-window",
        ])
        .table(&["--slots", &rows13("aw1", "add-wait:7000 keep\n")])
        .run();
    c13::ok(&o);
    has(&o, "locked at slot 1");
    lacks(&o, "at slots 1");
    assert_eq!(
        mr_codec::Error::SeatsUnconfirmed { seats: "@1".into() }.to_string(),
        "seat @1 is unconfirmed: nothing on this card checks its seed; give its plate or device records, or your kit notes' `--seat-check` values, or pass `--accept-unconfirmed-seeds`"
    );
    assert_eq!(
        mr_codec::Error::SeatsUnconfirmed {
            seats: "@1, @2".into()
        }
        .to_string(),
        "seats @1, @2 are unconfirmed: nothing on this card checks their seeds; give their plates or device records, or your kit notes' `--seat-check` values, or pass `--accept-unconfirmed-seeds`"
    );
}

#[test]
fn jfn_upgrade_funded_address_network() {
    // J5 F15: a mainnet `--funded-address` on testnet says its network.
    let mut u = m13b_common::Up::new(m13b_common::OH);
    u.witness = m13b_common::W::Off;
    let a = u.address(0, false);
    let main = bitcoin::Address::from_script(
        &a.parse::<bitcoin::Address<bitcoin::address::NetworkUnchecked>>()
            .unwrap()
            .assume_checked()
            .script_pubkey(),
        bitcoin::Network::Bitcoin,
    )
    .unwrap()
    .to_string();
    let o = u.with(&["--funded-address", &main, "--index", "0"]).run();
    code(&o, 8);
    has(
        &o,
        "`--funded-address` (an address of main, not of testnet: check `--network`) is not a witness `upgrade` can read (not echoed)",
    );
}

#[test]
fn jfn_upgrade_word1_at_i() {
    // J5 F18: `upgrade` numbers seats as the md1 does, `@i`.
    let mut u = m13b_common::Up::new(m13b_common::OH);
    u.seat_map_off = true;
    let o = u.run();
    code(&o, 2);
    has(&o, "`--word1 @0=WORD`");
    lacks(&o, "@j=");
    lacks(&o, "<word>");
}

#[test]
fn jfn_create_tr_no_jade_line() {
    // J2 F14: a set Jade cannot sign gets no Jade line in the checklist.
    let o = oh13().run();
    c13::ok(&o);
    has(&o, "a Jade holds at most 16 registrations");
    let o = c13::Cr::new(c13::LIANA)
        .with(&["--delta-blocks", "52560"])
        .run();
    c13::ok(&o);
    has(&o, "Jade cannot sign this set's tap leaves");
    lacks(&o, "a Jade holds at most 16 registrations");
}

#[test]
fn jfn_create_nofp_passphrase_line() {
    // J2 F15: a card without fingerprints checks no passphrase.
    let o = oh13()
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ])
        .run();
    c13::ok(&o);
    has(
        &o,
        "the heir needs the passphrase of every seed that has one, and nothing on this card checks a passphrase: it carries no fingerprints",
    );
    lacks(&o, "except its fingerprints");
}

#[test]
fn jfn_hot_on_device_line() {
    // J6 F11: with `--hot-on` the device line names the shared device
    // rather than suggesting `--hot-on`.
    let dev = "Alice's phone\n";
    let oh_hot = || {
        c13::Cr::preset("owner-heir")
            .with(&["--delta-blocks", "52560"])
            .roles(&["alice=creator:A", "bob=heir:B"])
            .hot_seat(0)
            .seeds_of(&[0, 1])
            .with(&["--hot", "@0", "--hot-child", "A:24"])
    };
    let o = oh_hot().with(&["--first-hot-child", "A"]).run_in(dev);
    c13::ok(&o);
    lacks(&o, "is already on the device of set");
    let id = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    let s = c13::card_strings(&o).join(" ");
    let mut c = oh_hot().with(&["--hot-on", &id]);
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    c.sibling = vec!["--sibling".into(), s];
    let o = c.run_in(dev);
    c13::ok(&o);
    // Spec PR 63 (10)(b), review r243 M-1: the note in place of the as-built
    // `--hot-on` line.
    let v = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    has(
        &o,
        &format!(
            "child 24/0 of seed A is already on a device: load nothing; add set {v} to each device line in your kit notes that lists child 24/0 of seed A"
        ),
    );
    lacks(&o, "is already on the device of set");
    lacks(&o, "to serve several sets from one device, use `--hot-on`");
}

// ---- fix-list Minors and Nits, review r1 (`agent-reports/whole-diff-mr-JF-fixlist-minors-r1.md`) ----

/// Waits for a FIFO reader thread, unblocking it with an empty writer if
/// `mr` never opened the FIFO (so a failing run cannot hang the test).
#[cfg(unix)]
fn join_fifo_reader(path: &std::path::Path, reader: std::thread::JoinHandle<String>) -> String {
    for _ in 0..100 {
        if reader.is_finished() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if !reader.is_finished() {
        // The reader still waits for a writer: open one and close it.
        let _ = std::fs::OpenOptions::new().write(true).open(path);
    }
    reader.join().expect("the FIFO reader")
}

#[cfg(unix)]
#[test]
fn jfm_export_heir_file_fifo_mode_kept() {
    // Review r1-I-1: a `--heir-file` that is not a regular file (here a
    // FIFO the test makes; never a system path) is written through, its
    // mode left as it is, and nothing is said "replaced".
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    let fx = Fx::new(OH);
    let path = heir_path("jfm_heir_fifo");
    let st = std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .expect("mkfifo");
    assert!(st.success());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let reader = {
        let p = path.clone();
        std::thread::spawn(move || std::fs::read_to_string(&p).unwrap_or_default())
    };
    let p = path.to_string_lossy().into_owned();
    let o = export_tip(
        &fx,
        &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p],
    );
    let got = join_fifo_reader(&path, reader);
    code(&o, 0);
    has(&o, "heir file written (the `--heir-file` path)");
    lacks(&o, "replacing");
    assert!(got.starts_with("mr export heir file"), "{got}");
    let m = std::fs::symlink_metadata(&path).unwrap();
    assert!(m.file_type().is_fifo());
    assert_eq!(m.permissions().mode() & 0o777, 0o644);
    let _ = std::fs::remove_file(&path);
}

#[cfg(unix)]
#[test]
fn jfm_export_heir_file_symlink_followed() {
    // Review r1-I-1 (choice): a symbolic link is followed, as a shell's `>`
    // follows it, and the rule applies to its target: a regular file of
    // the user's own is replaced (said; a new 0600 file renamed over it,
    // errata E111), and the link stays a link.
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new(OH);
    let target = heir_path("jfm_heir_link_target.txt");
    std::fs::write(&target, "old\n").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
    let link = heir_path("jfm_heir_link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let p = link.to_string_lossy().into_owned();
    let o = export_tip(
        &fx,
        &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p],
    );
    code(&o, 0);
    has(
        &o,
        "heir file written (the `--heir-file` path, replacing the file that was there)",
    );
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    let text = std::fs::read_to_string(&target).unwrap();
    assert!(text.starts_with("mr export heir file"), "{text}");
    let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{mode:o}");
    // A symlink to a FIFO: written through, the FIFO's mode kept.
    let fifo = heir_path("jfm_heir_link_fifo");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo")
            .success()
    );
    std::fs::set_permissions(&fifo, std::fs::Permissions::from_mode(0o644)).unwrap();
    let link2 = heir_path("jfm_heir_link_to_fifo");
    std::os::unix::fs::symlink(&fifo, &link2).unwrap();
    let reader = {
        let p = fifo.clone();
        std::thread::spawn(move || std::fs::read_to_string(&p).unwrap_or_default())
    };
    let p = link2.to_string_lossy().into_owned();
    let o = export_tip(
        &fx,
        &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p],
    );
    let got = join_fifo_reader(&fifo, reader);
    code(&o, 0);
    lacks(&o, "replacing");
    assert!(got.starts_with("mr export heir file"), "{got}");
    let mode = std::fs::metadata(&fifo).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o644, "{mode:o}");
    for f in [&link, &target, &link2, &fifo] {
        let _ = std::fs::remove_file(f);
    }
}

#[cfg(unix)]
#[test]
fn jfm_export_heir_file_refused_before_output() {
    // Review r1-I-1: a `--heir-file` path `mr` will not write is refused
    // before the run prints anything, naming the flag: a folder, a link to
    // nothing, and a regular file of another user (`mr` would have to
    // take it over to make it private; it is neither truncated nor
    // chmod'ed). The other-owner case needs a file of another owner, which
    // only root can make here; the decision itself is the unit row
    // `jfm_heir_plan_other_owner_refused`, run everywhere.
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new(OH);
    let run = |p: &std::path::Path| {
        let p = p.to_string_lossy().into_owned();
        export_tip(
            &fx,
            &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p],
        )
    };
    let dir = heir_path("jfm_heir_folder");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let o = run(&dir);
    code(&o, 8);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(&o, "the `--heir-file` path is a folder");
    let link = heir_path("jfm_heir_dangling");
    std::os::unix::fs::symlink(dir.join("nothing"), &link).unwrap();
    let o = run(&link);
    code(&o, 8);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(&o, "the `--heir-file` path is a symbolic link to nothing");
    assert!(!dir.join("nothing").exists());
    let other = heir_path("jfm_heir_other.txt");
    std::fs::write(&other, "theirs\n").unwrap();
    std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o664)).unwrap();
    if std::os::unix::fs::chown(&other, Some(4242), Some(4242)).is_ok() {
        let o = run(&other);
        code(&o, 8);
        assert!(out(&o).is_empty(), "{}", out(&o));
        has(&o, "the `--heir-file` path is a file of another user");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "theirs\n");
        let mode = std::fs::metadata(&other).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o664, "{mode:o}");
    }
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_file(&other);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jfn_round_remedy_capitals() {
    // Review r1-N-3: `--round`'s remedies are paste targets, in capitals
    // (E51 "printed placeholders in capitals"), never `<r>`.
    let o = oh13().with(&["--round", "1", "--round", "@0=2"]).run();
    code(&o, 64);
    has(
        &o,
        "`--round R` sets every seat's round: give it alone, or each seat's with `--round @j=R`",
    );
    lacks(&o, "<r>");
    let o = oh13().with(&["--round", "1", "--round", "2"]).run();
    code(&o, 64);
    has(
        &o,
        "`--round R` is given twice: give every seat's round once, or each seat's with `--round @j=R`",
    );
    lacks(&o, "<r>");
}

#[test]
fn jfn_units_bad_md1_names_units() {
    // Review r1-N-4: `mr units` on an md1 string it cannot read says
    // `units`, not `upgrade`.
    let u = m13b_common::Up::new(m13b_common::OH);
    let md1 = u.md1();
    let mut bad = md1.clone();
    let last = bad.last_mut().expect("an md1 string");
    let flip = if last.ends_with('q') { 'p' } else { 'q' };
    last.pop();
    last.push(flip);
    let o = mr(&args("units", &bad, &[]));
    assert_ne!(o.status.code(), Some(0));
    has(&o, "not an md1 card `units` can read");
    lacks(&o, "`upgrade`");
}

// ---- fix-list Minors and Nits, review r2 (r2-M-1, r2-N-1, r2-N-2) ----

#[cfg(unix)]
#[test]
fn jfm_export_heir_file_socket_refused_before_output() {
    // Review r2-M-1: a Unix socket (made by the test in its own folder) as
    // `--heir-file` is refused before any output, naming the flag; it is
    // not opened, so the run never fails after printing the export.
    // Review r3-N-1: a socket's path must fit `sun_path` (108 bytes), which
    // a deep checkout's absolute path may not. The test runs itself again
    // as a child in its folder, which binds the short name `s.sock` and
    // exits; the socket stays on disk (nothing unlinks it), and `mr` is
    // given its full path, which has no such limit.
    // Review r4-N-2: the child is chosen only when the variable names the
    // folder it runs in, so a stray value in a developer's shell does not
    // turn the parent into a child that tests nothing. Review r5-N-1: and
    // only in this row's own folder (`CARGO_TARGET_TMPDIR/jf-items`), so a
    // value naming the test's usual folder does not either.
    const CHILD: &str = "MR_JF_TEST_BIND_SOCKET";
    let canon = |p: &std::path::Path| std::fs::canonicalize(p).ok();
    let own = canon(&std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("jf-items"));
    if std::env::var_os(CHILD).is_some_and(|v| {
        let here = canon(".".as_ref());
        here.is_some() && canon(v.as_ref()) == here && here == own
    }) {
        std::os::unix::net::UnixListener::bind("s.sock").expect("bind s.sock");
        return;
    }
    use std::os::unix::fs::FileTypeExt;
    let fx = Fx::new(OH);
    let sock = heir_path("s.sock");
    // libtest names a test by its module path below the crate root: this file
    // is the module `jf_items` of the one `cli_tests` binary (tests/all.rs).
    let row = "jfm_export_heir_file_socket_refused_before_output";
    let name = match module_path!().split_once("::") {
        Some((_, module)) => format!("{module}::{row}"),
        None => row.to_owned(),
    };
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &name, "--test-threads=1"])
        .env(CHILD, sock.parent().unwrap())
        .current_dir(sock.parent().unwrap())
        .output()
        .expect("run the test binary");
    assert!(child.status.success(), "{child:?}");
    assert!(
        std::fs::symlink_metadata(&sock)
            .expect("the child's socket")
            .file_type()
            .is_socket()
    );
    let p = sock.to_string_lossy().into_owned();
    let o = export_tip(
        &fx,
        &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p],
    );
    code(&o, 8);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(&o, "the `--heir-file` path is a socket");
    has(&o, "give a file's path with `--heir-file`");
    let _ = std::fs::remove_file(&sock);
}

#[cfg(unix)]
#[test]
fn jfm_export_heir_file_unwritable_refused_before_output() {
    // Review r2-M-1: a path the user cannot write is refused before any
    // output, naming the flag: a new file in a folder the user cannot
    // write (nothing is created), a FIFO the user cannot write (its mode
    // kept) and the user's own read-only file (its text kept). Root may
    // write anything, so as root the run drops to uid 65534 with
    // `setpriv`; where root has no `setpriv` the case is not reachable
    // and the test says so. Every path is the test's own, in its folder.
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new(OH);
    // SAFETY: geteuid takes no argument and cannot fail.
    let root = unsafe { libc::geteuid() } == 0;
    if root
        && !std::process::Command::new("setpriv")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    {
        eprintln!("as root without setpriv: the unwritable cases are not reachable here");
        return;
    }
    let run = |p: &std::path::Path| {
        let mut a = args("export", &fx.strings(), &[]);
        a.extend(["--network".to_owned(), fx.network.to_string()]);
        a.extend(tip_args());
        a.extend([
            "--keys".to_owned(),
            fx.plate(0),
            fx.plate(1),
            "--heir-file".to_owned(),
            p.to_string_lossy().into_owned(),
        ]);
        let mut c = if root {
            let mut c = std::process::Command::new("setpriv");
            c.args([
                "--reuid=65534",
                "--regid=65534",
                "--clear-groups",
                env!("CARGO_BIN_EXE_mr"),
            ]);
            c
        } else {
            std::process::Command::new(env!("CARGO_BIN_EXE_mr"))
        };
        c.args(&a).output().expect("run mr")
    };
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let base = heir_path("jfm_unwritable");
    if base.exists() {
        // Review r4-N-2: a failed earlier run may leave `ro` at 0555, which
        // a non-root rerun could not empty; open both folders first.
        for d in [base.join("ro"), base.clone()] {
            let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755));
        }
        let _ = std::fs::remove_dir_all(&base);
    }
    std::fs::create_dir_all(&base).unwrap();
    std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o755)).unwrap();
    // A new file in a folder the user cannot write. Review r3-N-1: the
    // folder is the user's own (as root, uid 65534's), so only its mode
    // (0555) takes the write away; at 0755 the same run writes the file.
    let ro = base.join("ro");
    std::fs::create_dir(&ro).unwrap();
    if root {
        std::os::unix::fs::chown(&ro, Some(65534), Some(65534)).unwrap();
    }
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
    let new = ro.join("heir.txt");
    let o = run(&new);
    code(&o, 32);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(&o, "cannot write the heir file (`--heir-file`)");
    has(&o, "give a path you can write with `--heir-file`");
    assert!(!new.exists());
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
    let o = run(&new);
    code(&o, 0);
    assert!(!out(&o).is_empty());
    assert!(new.is_file(), "at 0755 the heir file is written");
    std::fs::remove_file(&new).unwrap();
    // A FIFO the user cannot write: refused, not opened, its mode kept.
    let fifo = base.join("fifo");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo")
            .success()
    );
    std::fs::set_permissions(&fifo, std::fs::Permissions::from_mode(0o444)).unwrap();
    // Spec PR 25, Build impact (10): another user's FIFO is refused as
    // another user's file, so as root the FIFO is made uid 65534's own,
    // and only its mode (0444) takes the write away.
    if root {
        std::os::unix::fs::chown(&fifo, Some(65534), Some(65534)).unwrap();
    }
    let o = run(&fifo);
    code(&o, 32);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(&o, "cannot write the heir file (`--heir-file`)");
    assert_eq!(mode(&fifo), 0o444);
    // The user's own read-only file: refused, its text kept.
    let own = base.join("own.txt");
    std::fs::write(&own, "kept\n").unwrap();
    std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o400)).unwrap();
    if root {
        std::os::unix::fs::chown(&own, Some(65534), Some(65534)).unwrap();
    }
    let o = run(&own);
    code(&o, 32);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(&o, "cannot write the heir file (`--heir-file`)");
    assert_eq!(std::fs::read_to_string(&own).unwrap(), "kept\n");
    assert_eq!(mode(&own), 0o400);
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _ = std::fs::remove_dir_all(&base);
}

// ---- spec PR 25, Build impact (10): another user's FIFO ----

#[cfg(unix)]
#[test]
fn m12_export_heir_file_other_fifo_refused() {
    // Spec PR 25, Build impact (10) (r89b M-8, r90 M-3): a FIFO of another
    // user at the `--heir-file` path is refused before any output with the
    // regular-file text, "the `--heir-file` path is a file of another
    // user: …", root included, since a FIFO another user planted there
    // would receive every descriptor of the set; it is never written (a
    // reader drains it all the same, so a build that wrote through fails
    // the test rather than blocking it). A device of another user is still written through (here a null
    // device node the test makes, where the system lets it). Making
    // either needs root (`chown`); elsewhere the decision is the unit row
    // `m12_heir_plan_other_fifo_refused`, run everywhere.
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    let fx = Fx::new(OH);
    let run = |p: &std::path::Path| {
        let p = p.to_string_lossy().into_owned();
        export_tip(
            &fx,
            &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p],
        )
    };
    let fifo = heir_path("m12_heir_other_fifo");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo")
            .success()
    );
    std::fs::set_permissions(&fifo, std::fs::Permissions::from_mode(0o666)).unwrap();
    if std::os::unix::fs::chown(&fifo, Some(4242), Some(4242)).is_err() {
        eprintln!("not root: another user's FIFO cannot be made here");
        let _ = std::fs::remove_file(&fifo);
        return;
    }
    let drain = |p: &std::path::PathBuf| {
        let p = p.clone();
        std::thread::spawn(move || std::fs::read_to_string(&p).unwrap_or_default())
    };
    let reader = drain(&fifo);
    let o = run(&fifo);
    let got = join_fifo_reader(&fifo, reader);
    assert!(got.is_empty(), "the FIFO received: {got}");
    code(&o, 8);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(
        &o,
        "the `--heir-file` path is a file of another user: the heir file is private to whoever runs `mr`, and `mr` does not take another user's file over; give a path of your own with `--heir-file`",
    );
    let m = std::fs::symlink_metadata(&fifo).unwrap();
    assert!(m.file_type().is_fifo());
    assert_eq!(m.permissions().mode() & 0o777, 0o666);
    // Through a symbolic link, the same.
    let link = heir_path("m12_heir_link_other_fifo");
    std::os::unix::fs::symlink(&fifo, &link).unwrap();
    let reader = drain(&fifo);
    let o = run(&link);
    let got = join_fifo_reader(&fifo, reader);
    assert!(got.is_empty(), "the FIFO received: {got}");
    code(&o, 8);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(&o, "the `--heir-file` path is a file of another user");
    // A device of another user: written through, as before.
    let dev = heir_path("m12_heir_other_dev");
    let made = std::process::Command::new("mknod")
        .args([dev.as_os_str(), "c".as_ref(), "1".as_ref(), "3".as_ref()])
        .status()
        .is_ok_and(|s| s.success());
    if made {
        std::fs::set_permissions(&dev, std::fs::Permissions::from_mode(0o666)).unwrap();
        std::os::unix::fs::chown(&dev, Some(4242), Some(4242)).unwrap();
        let o = run(&dev);
        code(&o, 0);
        has(&o, "heir file written (the `--heir-file` path)");
        lacks(&o, "replacing");
        let m = std::fs::symlink_metadata(&dev).unwrap();
        assert!(m.file_type().is_char_device());
        assert_eq!(m.permissions().mode() & 0o777, 0o666);
    } else {
        eprintln!("mknod refused here: the device case is not reachable");
    }
    for f in [&link, &fifo, &dev] {
        let _ = std::fs::remove_file(f);
    }
}

// ---- build review r1 M-2 (spec thread ruling (a), *default*): anonymous pipes ----

/// `mr export` of `fx` with its plates, `--heir-file path`, as the argument
/// list a `Command` takes (the binary not included).
#[cfg(target_os = "linux")]
fn heir_export_args(fx: &Fx, path: &str) -> Vec<String> {
    let mut a = args("export", &fx.strings(), &[]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    a.extend(tip_args());
    a.extend([
        "--keys".to_owned(),
        fx.plate(0),
        fx.plate(1),
        "--heir-file".to_owned(),
        path.to_owned(),
    ]);
    a
}

#[cfg(target_os = "linux")]
#[test]
fn m12_export_heir_file_own_anon_pipe_written() {
    // Review r1 M-2, ruling (a): `--heir-file /dev/stdout` (and
    // `/proc/self/fd/1`) on the user's own anonymous pipe is written
    // through, before the run's lines, never refused.
    let fx = Fx::new(OH);
    for path in ["/dev/stdout", "/proc/self/fd/1"] {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_mr"))
            .args(heir_export_args(&fx, path))
            .output()
            .expect("run mr");
        code(&o, 0);
        assert!(
            out(&o).starts_with("mr export heir file"),
            "{path}: {}",
            out(&o)
        );
        has(&o, "heir file written (the `--heir-file` path)");
        lacks(&o, "a file of another user");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn m12_export_heir_file_other_uid_anon_pipe_written() {
    // Review r1 M-2, ruling (a): an anonymous pipe another user created
    // (here the test, as root, makes the pipe and runs `mr` as uid 65534
    // with `setpriv`, as `sudo … | gpg` would) is written through, whoever
    // owns it: no named FIFO was planted, so the "another user's FIFO"
    // threat does not apply. `mr` writes to the descriptor itself, since
    // reopening a pipe of another uid through `/proc` is refused
    // (EACCES). Needs root and `setpriv`; elsewhere it says so and returns.
    // SAFETY: geteuid takes no argument and cannot fail.
    let root = unsafe { libc::geteuid() } == 0;
    let setpriv = std::process::Command::new("setpriv")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !root || !setpriv {
        eprintln!("needs root and setpriv: another uid's anonymous pipe cannot be made here");
        return;
    }
    let fx = Fx::new(OH);
    let o = std::process::Command::new("setpriv")
        .args([
            "--reuid=65534",
            "--regid=65534",
            "--clear-groups",
            env!("CARGO_BIN_EXE_mr"),
        ])
        .args(heir_export_args(&fx, "/dev/stdout"))
        .output()
        .expect("run mr");
    code(&o, 0);
    assert!(out(&o).starts_with("mr export heir file"), "{}", out(&o));
    has(&o, "heir file written (the `--heir-file` path)");
    lacks(&o, "a file of another user");
}

#[cfg(target_os = "linux")]
#[test]
fn m12_export_heir_file_other_named_fifo_via_dev_fd_refused() {
    // Review r1 M-2, ruling (a): a FIFO with a filesystem name keeps the
    // refusal even reached through a descriptor: another user's named FIFO,
    // opened read-write by the test (so nothing blocks) and given to `mr`
    // as its fd 3, is refused as `--heir-file /dev/fd/3` with the
    // regular-file text, before any output. Needs root (`chown`).
    use std::os::unix::io::AsRawFd;
    use std::os::unix::process::CommandExt;
    let fifo = heir_path("m12_heir_other_fifo_dev_fd");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo")
            .success()
    );
    if std::os::unix::fs::chown(&fifo, Some(4242), Some(4242)).is_err() {
        eprintln!("not root: another user's FIFO cannot be made here");
        let _ = std::fs::remove_file(&fifo);
        return;
    }
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&fifo)
        .expect("open the FIFO read-write");
    let raw = f.as_raw_fd();
    let fx = Fx::new(OH);
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_mr"));
    c.args(heir_export_args(&fx, "/dev/fd/3"));
    // SAFETY: dup2 and fcntl are async-signal-safe; they put the FIFO at fd
    // 3 in the child only, and clear close-on-exec there (dup2 onto itself,
    // when `raw` is 3, would leave it set).
    unsafe {
        c.pre_exec(move || {
            if raw != 3 && libc::dup2(raw, 3) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::fcntl(3, libc::F_SETFD, 0) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let o = c.output().expect("run mr");
    code(&o, 8);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(&o, "the `--heir-file` path is a file of another user");
    // Nothing reached the FIFO.
    // SAFETY: `raw` is `f`'s open descriptor; F_SETFL sets its flags.
    unsafe { libc::fcntl(raw, libc::F_SETFL, libc::O_NONBLOCK) };
    let mut buf = [0u8; 16];
    let n = std::io::Read::read(&mut &f, &mut buf);
    assert!(n.is_err() || n.unwrap() == 0, "the FIFO received data");
    drop(f);
    let _ = std::fs::remove_file(&fifo);
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
/// TRIAGE (mra1205 cli 2): a replacement write that fails after the old
/// regular heir file was truncated leaves the old export destroyed.
/// Failure induced by RLIMIT_FSIZE (SIGXFSZ ignored => EFBIG on write).
#[cfg(unix)]
#[test]
fn triage_heir_file_failed_replacement_keeps_old_file() {
    use std::os::unix::process::CommandExt;
    let fx = Fx::new(OH);
    let path = heir_path("triage_heir_old.txt");
    let p = path.to_string_lossy().into_owned();
    let o = export_tip(
        &fx,
        &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p],
    );
    code(&o, 0);
    let old = std::fs::read(&path).unwrap();
    assert!(old.len() > 400, "{}", old.len());
    let mut a = args("export", &fx.strings(), &[]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    a.extend(tip_args());
    a.extend(
        ["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p]
            .iter()
            .map(|s| (*s).to_owned()),
    );
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_mr"));
    c.args(&a);
    unsafe {
        c.pre_exec(|| {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            let l = libc::rlimit {
                rlim_cur: 200,
                rlim_max: 200,
            };
            if libc::setrlimit(libc::RLIMIT_FSIZE, &l) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let o = c.output().unwrap();
    let e = String::from_utf8_lossy(&o.stderr);
    eprintln!("code={:?} stderr={e}", o.status.code());
    assert_ne!(o.status.code(), Some(0), "the write must fail: {e}");
    let now = std::fs::read(&path).unwrap();
    assert_eq!(
        now.len(),
        old.len(),
        "old heir file destroyed: {} of {} bytes remain",
        now.len(),
        old.len()
    );
    assert!(now == old, "old heir file changed");
}

/// GRADE cli-2 rows (architect ruling): replace through a private sibling.
#[cfg(unix)]
fn grade_heir_export(fx: &Fx, p: &str) -> std::process::Output {
    export_tip(
        fx,
        &["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", p],
    )
}

/// Folder not writable, own file writable: refused before any output with
/// the existing access text (exit 32), old file intact.
#[cfg(unix)]
#[test]
fn grade_heir_file_replace_needs_a_writable_folder() {
    use std::os::unix::fs::PermissionsExt as _;
    let fx = Fx::new(OH);
    let dir = heir_path("grade_heir_ro_dir");
    let _ = std::fs::create_dir(&dir);
    let path = dir.join("h.txt");
    std::fs::write(&path, b"OLD").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let o = grade_heir_export(&fx, &path.to_string_lossy());
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let e = String::from_utf8_lossy(&o.stderr);
    eprintln!(
        "GRADE cli-2 folder: code={:?} stderr<<{e}>>",
        o.status.code()
    );
    assert_eq!(o.status.code(), Some(32), "{e}");
    assert_eq!(
        e.trim_end(),
        "mr: cannot write the heir file (`--heir-file`): Permission denied (os error 13); give a path you can write with `--heir-file`"
    );
    assert!(o.stdout.is_empty(), "refused before any output");
    assert_eq!(std::fs::read(&path).unwrap(), b"OLD");
}

/// A hard link: only the given name is replaced; the other name keeps the
/// old content and the old mode.
#[cfg(unix)]
#[test]
fn grade_heir_file_replace_hard_link_keeps_other_name() {
    use std::os::unix::fs::PermissionsExt as _;
    let fx = Fx::new(OH);
    let a = heir_path("grade_heir_link_a.txt");
    let b = heir_path("grade_heir_link_b.txt");
    let _ = std::fs::remove_file(&a);
    let _ = std::fs::remove_file(&b);
    std::fs::write(&a, b"OLD").unwrap();
    std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::hard_link(&a, &b).unwrap();
    let o = grade_heir_export(&fx, &b.to_string_lossy());
    code(&o, 0);
    let e = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(e.contains("replacing the file that was there"), "{e}");
    assert!(std::fs::read(&b).unwrap().len() > 400);
    assert_eq!(
        std::fs::metadata(&b).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::read(&a).unwrap(),
        b"OLD",
        "other hard-link name rewritten"
    );
    assert_eq!(
        std::fs::metadata(&a).unwrap().permissions().mode() & 0o777,
        0o644,
        "old inode's mode changed"
    );
}

/// GRADE cli-2 guard: a replacement whose write fails (RLIMIT_FSIZE, as
/// the triage row) leaves the folder holding the old file alone: no new
/// file is left behind.
#[cfg(unix)]
#[test]
fn grade_heir_file_failed_replacement_leaves_no_temp() {
    use std::os::unix::process::CommandExt;
    let fx = Fx::new(OH);
    // Never inspect or clean a previous run's directory.
    let dir = (0..1000)
        .find_map(|i| {
            let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("grade-heir-{}-{i}", std::process::id()));
            match std::fs::create_dir(&dir) {
                Ok(()) => Some(dir),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => panic!("create test directory: {e}"),
            }
        })
        .expect("fresh heir export directory");
    let path = dir.join("h.txt");
    let p = path.to_string_lossy().into_owned();
    code(&grade_heir_export(&fx, &p), 0);
    let mut a = args("export", &fx.strings(), &[]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    a.extend(tip_args());
    a.extend(
        ["--keys", &fx.plate(0), &fx.plate(1), "--heir-file", &p]
            .iter()
            .map(|s| (*s).to_owned()),
    );
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_mr"));
    c.args(&a);
    unsafe {
        c.pre_exec(|| {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            let l = libc::rlimit {
                rlim_cur: 200,
                rlim_max: 200,
            };
            if libc::setrlimit(libc::RLIMIT_FSIZE, &l) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let o = c.output().unwrap();
    assert_ne!(o.status.code(), Some(0), "the write must fail");
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);
    assert_eq!(names, [std::ffi::OsString::from("h.txt")], "{names:?}");
}

/// FIX_mra1205_heirfile §11, ruling (a) (review r1): `--heir-file` naming
/// the regular file the run's stdout or stderr is redirected to (by any
/// spelling: `/dev/stdout`, `/proc/self/fd/1`, `/dev/stderr`, the file's
/// own name), with `>` or `>>`, is refused before any output, exit 8, and
/// the file is left as it was (stderr's own refusal line apart).
#[cfg(target_os = "linux")]
#[test]
fn grade_heir_file_dev_stdout_regular_file() {
    const REFUSAL: &str = "mr: the `--heir-file` path is the file this run's stdout or stderr goes to: give another path with `--heir-file`\n";
    let fx = Fx::new(OH);
    let mut bad = Vec::new();
    for (i, (spell, stream, append)) in [
        ("/dev/stdout", 1, false),
        ("/dev/stdout", 1, true),
        ("/proc/self/fd/1", 1, true),
        ("", 1, false),
        ("/dev/stderr", 2, true),
        ("", 2, true),
    ]
    .into_iter()
    .enumerate()
    {
        let path = heir_path(&format!("grade_heir_devstdout_{i}.txt"));
        std::fs::write(&path, b"OLD").unwrap();
        let f = std::fs::OpenOptions::new()
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&path)
            .unwrap();
        let before = std::fs::read(&path).unwrap();
        let p = path.to_string_lossy().into_owned();
        let heir = if spell.is_empty() { p.as_str() } else { spell };
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_mr"));
        c.args(heir_export_args(&fx, heir));
        if stream == 1 {
            c.stdout(f);
        } else {
            c.stderr(f);
        }
        let o = c.output().unwrap();
        let now = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let case = format!("case {i} ({heir}, fd {stream}, append {append})");
        let mut want = before.clone();
        if stream == 2 {
            want.extend_from_slice(REFUSAL.as_bytes());
        }
        let got_err = if stream == 1 {
            String::from_utf8_lossy(&o.stderr).into_owned()
        } else {
            REFUSAL.to_owned()
        };
        let got_out_empty = stream == 1 || o.stdout.is_empty();
        if o.status.code() != Some(8) || got_err != REFUSAL || now != want || !got_out_empty {
            bad.push(format!(
                "{case}: code {:?}, file {} bytes (want {}), stderr {:?}",
                o.status.code(),
                now.len(),
                want.len(),
                String::from_utf8_lossy(&o.stderr)
                    .lines()
                    .last()
                    .unwrap_or("")
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "not refused before output:\n{}",
        bad.join("\n")
    );
}
