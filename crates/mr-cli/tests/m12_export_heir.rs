//! M12 stage 4: `mr export --heir-file` (spec §7 `export`): the file's
//! header, window 0's calls and the window rule, its privacy warning; the
//! batches of at most 1,000,000 scripts and the exhaustive counts; the
//! Core-version and parse-error lines.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use mr_codec::eval::EpochAxis;
use mr_codec::export as ex;

/// A fresh path for a heir file, under the test target dir (review n-2).
/// Each test passes a name no other test uses (tests run concurrently, and
/// `--heir-file` refuses to overwrite a file another test wrote), and a
/// file left by an earlier run is removed before use.
fn heir_path(name: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("m12-heir");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    p.to_string_lossy().into_owned()
}

fn read(path: &str) -> String {
    let t = std::fs::read_to_string(path)
        .expect("the heir file")
        .replace("\r\n", "\n");
    let _ = std::fs::remove_file(path);
    t
}

#[test]
fn m12_export_flag_heir_file() {
    let fx = Fx::new(OH);
    let path = heir_path("flag.txt");
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    assert!(std::path::Path::new(&path).exists());
    // Named by its flag, not its path (review M13a r5, errata E47).
    has(&o, "heir file written (the `--heir-file` path");
    // A value is required.
    code(&export_plates(&fx, &["--heir-file"]), 64);
    // An unwritable path fails.
    let bad = heir_path("no-such-dir/x/heir.txt");
    let o = export_plates(&fx, &["--heir-file", &bad]);
    code(&o, 32);
    has(&o, "cannot write the heir file");
    // Before any output (review r2-N-1 of the fix-list Minors, E51).
    assert!(out(&o).is_empty(), "{}", out(&o));
}

#[test]
fn m12_export_heir_file() {
    let fx = Fx::new(OH);
    let card = fx.card();
    let path = heir_path("quick.txt");
    // Even with --next 2, the file holds window 0.
    let o = export_plates(&fx, &["--heir-file", &path, "--next", "2"]);
    code(&o, 0);
    let t = read(&path);
    // The header: set id, digest, tip, horizon, epoch range.
    assert!(
        t.contains(&format!("set id {}", card.set_id().to_hex())),
        "{t}"
    );
    assert!(t.contains(&card.digest().to_hex()), "{t}");
    assert!(t.contains("tip: height 1,000,000, time 1900000000"), "{t}");
    assert!(t.contains("horizon: 10 years (the default)"), "{t}");
    assert!(t.contains("epochs 0 … "), "{t}");
    // Window 0's main and probe calls.
    let main = ranges(&t).iter().filter(|r| **r == [0, 999]).count();
    let probe = ranges(&t).iter().filter(|r| **r == [900, 999]).count();
    assert!(main > 0 && main == probe, "{t}");
    assert!(!ranges(&t).contains(&[2000, 2999]));
    // The window rule, in a form that needs no tool.
    assert!(t.contains("not proof of absence"), "{t}");
    assert!(t.contains("out of order"), "{t}");
    assert!(t.contains(&ex::window_rule(false)), "{t}");
    assert!(!t.contains("mr export SAME_ARGUMENTS"), "{t}");
    // With --history: both history outputs, and the rule's history part.
    let path = heir_path("history.txt");
    let o = export_plates(&fx, &["--heir-file", &path, "--history"]);
    code(&o, 0);
    let t = read(&path);
    assert!(t.contains(&ex::window_rule(true)), "{t}");
    assert!(t.contains("address-index window 0: indexes 0 … 19"), "{t}");
    assert_eq!(calls(&t, "importdescriptors").len(), 1, "{t}");
}

#[test]
fn m12_export_heir_file_privacy() {
    let fx = Fx::new(OH);
    let path = heir_path("privacy.txt");
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    assert!(err(&o).contains(ex::PRIVACY), "{}", err(&o));
    lacks(&export_plates(&fx, &[]), "privacy: this file holds");
}

#[test]
fn m12_export_batches_1m() {
    // 601 members: 1,202 descriptors. A main call holds at most 1,000
    // descriptors (1,000,000 scripts), a probe call 10,000. The calls read
    // their JSON from stdin (errata E51 item 4, owner ruling 2026-10-01), so
    // no shell-argument limit splits them further: 1,000 + 202 main, all
    // 1,202 in one probe call.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--epochs", "0..600"]);
    code(&o, 0);
    let t = out(&o);
    let mains: Vec<String> = lines_with(&t, "main call ");
    let probes: Vec<String> = lines_with(&t, "probe call ");
    let sizes: Vec<usize> = calls(&t, "scantxoutset")
        .iter()
        .map(|c| c.as_array().unwrap().len())
        .collect();
    assert_eq!(sizes, vec![1000, 202, 1202], "{mains:?} {probes:?}");
    assert_eq!(mains.len(), 2);
    assert_eq!(probes.len(), 1);
    assert!(
        mains[0].contains("main call 1 of 2: 1,000 descriptors, 1,000,000 scripts"),
        "{}",
        mains[0]
    );
    // The library split by script count.
    let b = ex::batches(2_500, ex::QUICK_WINDOW);
    assert_eq!(b, vec![0..1000, 1000..2000, 2000..2500]);
    assert_eq!(ex::batch_count(1_215_360, ex::QUICK_WINDOW), 1_216);
    assert_eq!(ex::MAX_BATCH_SCRIPTS, 1_000_000);
}

#[test]
fn m12_export_vec_exhaustive_counts() {
    // Spec §7 "Recovery": the example set at Δ = 26,280 has 18,990 epochs
    // and, at S = 32, 1,215,360 descriptors; each batch is far under
    // Core's 32 MiB request cap.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(952560))))").axis(EpochAxis {
        delta_height: Some(26_280),
        ..HEIGHT
    });
    let card = fx.card();
    let last = card.evaluator().set_last_valid_epoch().unwrap();
    assert_eq!(last + 1, 18_990);
    let c = mr_codec::guard::scan_cost(last + 1, 32);
    assert_eq!(c.descriptors, 1_215_360);
    // One batch of 1,000 of the card's own objects (a full-length
    // descriptor) against the cap.
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--epochs", "0..0"]);
    code(&o, 0);
    let obj = scan_objects(&out(&o))[0].to_string();
    let batch: Vec<String> = (0..1000).map(|_| obj.clone()).collect();
    let body = ex::call_array(&batch);
    assert!(body.len() < 32 * 1024 * 1024 / 8, "{} bytes", body.len());
}

#[test]
fn m12_export_print_core_versions() {
    let text =
        "needs Core v24 or later for `wsh()` miniscript, v26 or later for `tr()` miniscript leaves";
    let fx = Fx::new(OH);
    let path = heir_path("versions.txt");
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    let t = out(&o);
    // Beside the quick-scan calls: before the first call.
    let at = t.find(text).expect("the Core-version line");
    assert!(at < t.find("scantxoutset start").unwrap());
    assert!(read(&path).contains(text));
}

#[test]
fn m12_export_parse_error_upgrade_node() {
    let o = export_plates(&Fx::new(OH), &[]);
    code(&o, 0);
    has(
        &o,
        "a descriptor parse error means the node is on another network than the card (testnet: run the calls as printed, against a testnet node) or too old for the descriptor: rerunning cannot help, so check the node's network (`getblockchaininfo`'s `chain`), then upgrade the node",
    );
}

/// Triage 12-06: replacing an heir file whose ACL is explicit and owner-only
/// must not leave it readable by BUILTIN\Users (inherited from the folder).
#[cfg(windows)]
#[test]
fn heir_file_windows_protected_acl_kept() {
    use std::process::Command;
    fn icacls(args: &[&str]) -> String {
        let o = Command::new("icacls").args(args).output().expect("icacls");
        assert!(o.status.success(), "icacls {args:?}: {o:?}");
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("m12-heir-acl");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().into_owned();
    icacls(&[&d, "/grant", "*S-1-5-32-545:(OI)(CI)R"]);
    let path = dir.join("old.txt").to_string_lossy().into_owned();
    std::fs::write(&path, "old heir file\n").unwrap();
    // The runner may be a machine account or SYSTEM: grant by SID.
    let who = Command::new("whoami")
        .args(["/user", "/fo", "csv", "/nh"])
        .output()
        .unwrap();
    let who = String::from_utf8_lossy(&who.stdout).into_owned();
    let sid = who.trim().rsplit('"').nth(1).expect("sid").to_string();
    assert!(sid.starts_with("S-1-"), "whoami: {who}");
    icacls(&[&path, "/inheritance:r", "/grant:r", &format!("*{sid}:F")]);
    let before = icacls(&[&path]);
    assert!(
        !before.contains("S-1-5-32-545") && !before.contains("BUILTIN\\Users"),
        "setup did not take: {before}"
    );
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    let after = icacls(&[&path]);
    let listing = icacls(&[&d]);
    assert!(
        !after.contains("S-1-5-32-545") && !after.contains("BUILTIN\\Users"),
        "ACL widened.\nBEFORE:\n{before}\nAFTER:\n{after}\nDIR:\n{listing}"
    );
    eprintln!("ACL kept.\nBEFORE:\n{before}\nAFTER:\n{after}");
}

/// Grade 12-06: an explicit deny entry on an heir file that also inherits
/// from its folder (an unprotected list) is kept when the file is replaced,
/// and the replaced file still inherits.
#[cfg(windows)]
#[test]
fn heir_file_windows_explicit_deny_kept() {
    use std::process::Command;
    fn icacls(args: &[&str]) -> String {
        let o = Command::new("icacls").args(args).output().expect("icacls");
        assert!(o.status.success(), "icacls {args:?}: {o:?}");
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("m12-heir-acl-deny");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old.txt").to_string_lossy().into_owned();
    std::fs::write(&path, "old heir file\n").unwrap();
    // BUILTIN\Guests: a group the runner's account is not in, so the deny
    // does not stop `mr` itself.
    icacls(&[&path, "/deny", "*S-1-5-32-546:R"]);
    let before = icacls(&[&path]);
    assert!(
        before.contains("(DENY)") && before.contains("(I)"),
        "setup did not take: {before}"
    );
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    let after = icacls(&[&path]);
    assert!(
        after.contains("(DENY)") && after.contains("(I)"),
        "explicit deny lost or inheritance cut.\nBEFORE:\n{before}\nAFTER:\n{after}"
    );
    eprintln!("ACL kept.\nBEFORE:\n{before}\nAFTER:\n{after}");
}

/// Review s1 12-06: a file moved (same volume) from an owner-only folder
/// keeps that folder's entries, flagged inherited; replacing it must not
/// give it the new folder's wider entries.
#[cfg(windows)]
#[test]
fn heir_file_windows_moved_inherited_acl_kept() {
    use std::process::Command;
    fn icacls(args: &[&str]) -> String {
        let o = Command::new("icacls").args(args).output().expect("icacls");
        assert!(o.status.success(), "icacls {args:?}: {o:?}");
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
    let who = Command::new("whoami")
        .args(["/user", "/fo", "csv", "/nh"])
        .output()
        .unwrap();
    let who = String::from_utf8_lossy(&who.stdout).into_owned();
    let sid = who.trim().rsplit('"').nth(1).expect("sid").to_string();
    assert!(sid.starts_with("S-1-"), "whoami: {who}");
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("m12-heir-acl-moved");
    let _ = std::fs::remove_dir_all(&root);
    let (a, b) = (root.join("private"), root.join("shared"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let (da, db) = (
        a.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
    );
    icacls(&[
        &da,
        "/inheritance:r",
        "/grant:r",
        &format!("*{sid}:(OI)(CI)F"),
    ]);
    icacls(&[&db, "/grant", "*S-1-5-32-545:(OI)(CI)R"]);
    let from = a.join("old.txt");
    std::fs::write(&from, "old heir file\n").unwrap();
    let to = b.join("old.txt");
    std::fs::rename(&from, &to).unwrap();
    let path = to.to_string_lossy().into_owned();
    let before = icacls(&[&path]);
    assert!(
        !before.contains("S-1-5-32-545")
            && !before.contains("BUILTIN\\Users")
            && before.contains("(I)"),
        "setup did not take: {before}"
    );
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    let after = icacls(&[&path]);
    assert!(
        !after.contains("S-1-5-32-545") && !after.contains("BUILTIN\\Users"),
        "moved file's ACL widened.\nBEFORE:\n{before}\nAFTER:\n{after}\nDIR:\n{}",
        icacls(&[&db])
    );
    eprintln!("ACL kept.\nBEFORE:\n{before}\nAFTER:\n{after}");
}

#[test]
fn m12_heir_file_empty_window_continues() {
    // Review mr#298 I1: a reader holding only the heir file, whose window 0
    // main and probe calls find nothing, is sent on to window 1 (as `mr
    // export` sends its reader with `--next 1`), told when to stop, and never
    // told that an empty probe alone ends the search.
    let fx = Fx::new(OH);
    let path = heir_path("empty-window.txt");
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    let t = read(&path);
    // Not vacuous: the file carries READ_RESULTS (review heir-window s2 M1).
    assert!(t.lines().any(|l| l == ex::READ_RESULTS), "{t}");
    for l in t.lines().filter(|l| l.contains("was the last needed")) {
        assert!(l.contains("unless the window is empty"), "{l}");
    }
    let rule = t.lines().last().expect("the window rule");
    assert!(
        rule.contains("or the window is empty (no main or probe call returns one: higher indexes may still hold funds), search the next window k, and stop after two empty windows in a row (past them, run `--history`): copy window 0's main and probe calls for window k"),
        "{rule}"
    );
    // The rule's edit, run for k = 1 on the file's scan calls, gives the
    // scan calls of the next-window command an empty window's run prints,
    // run as printed with SAME_ARGUMENTS filled (as a holder fills it).
    let mut same: Vec<String> = fx.strings();
    same.extend(["--network".to_owned(), fx.network.to_string()]);
    same.extend(tip_args());
    same.push("--keys".to_owned());
    same.extend(plates(&fx));
    let first = export_plates(&fx, &[]);
    code(&first, 0);
    let cmd = out(&first)
        .lines()
        .filter(|l| l.starts_with("if the window is empty"))
        .find_map(|l| {
            l.find("mr export SAME_ARGUMENTS ")
                .map(|i| l[i..].to_owned())
        })
        .expect("the printed next-window command");
    let mut run: Vec<String> = Vec::new();
    for w in cmd.split_whitespace().skip(1) {
        if w == "SAME_ARGUMENTS" {
            run.extend(same.iter().cloned());
        } else {
            run.push(w.to_owned());
        }
    }
    assert!(cmd.ends_with(" --next 1"), "{cmd}");
    let edited: Vec<String> = t
        .lines()
        .filter(|l| l.starts_with(CALL_FEED) && l.ends_with("scantxoutset start"))
        .map(|l| {
            l.replace("[0, 999]", "[1000, 1999]")
                .replace("[900, 999]", "[1900, 1999]")
        })
        .collect();
    let next = mr(&run);
    code(&next, 0);
    let printed: Vec<String> = out(&next)
        .lines()
        .filter(|l| l.starts_with(CALL_FEED) && l.ends_with("scantxoutset start"))
        .map(str::to_owned)
        .collect();
    assert!(!printed.is_empty());
    assert_eq!(edited, printed);
}

/// The heir file's lines, the line `export` prints beginning "run
/// `--history` as well for: " (a run without `--history`), and its args.
/// Use a unique tag per test. Concurrent exports must never share an output file.
fn heir_and_advice(fx: &Fx, tag: &str, history: bool) -> (Vec<String>, String) {
    let plain = export_plates(fx, &[]);
    code(&plain, 0);
    let advice = out(&plain)
        .lines()
        .find(|l| l.starts_with("run `--history` as well for: "))
        .expect("the --history advice export prints")
        .to_owned();
    // `tag` is the calling test's own, so tests never share a file.
    let path = heir_path(&if history {
        format!("advice-{tag}-h.txt")
    } else {
        format!("advice-{tag}.txt")
    });
    let mut a = vec!["--heir-file", path.as_str()];
    if history {
        a.push("--history");
    }
    code(&export_plates(fx, &a), 0);
    let t = read(&path);
    (t.lines().map(str::to_owned).collect(), advice)
}

#[test]
fn m12_heir_file_history_advice() {
    // Review heir-window s1 I1: `export` tells its reader to run
    // `--history` as well for slot 0 and the rest; the heir file, with or
    // without `--history`, tells its reader the same, just before the
    // window rule, so a funded window 0 does not end the search there.
    for template in [OH, MULTI] {
        let fx = Fx::new(template);
        for history in [false, true] {
            let (lines, advice) = heir_and_advice(&fx, "advice", history);
            let n = lines.len();
            assert!(
                lines[n - 1].starts_with("if a probe call returns any unspent output"),
                "{}",
                lines[n - 1]
            );
            assert!(
                lines[n - 2].starts_with(&format!("{advice}; ")),
                "history {history}: {}\nwant it to begin: {advice}",
                lines[n - 2]
            );
        }
    }
}

#[test]
fn m12_heir_file_history_route() {
    // Review heir-window s1 I2: "run `--history`" (the window rule's stop
    // clause, the spent-outputs caution, the advice line) is followable
    // from the file: written without `--history`, it says the file holds
    // none of its outputs and where they are; written with it, it points at
    // the file's own history outputs, which are above.
    let fx = Fx::new(OH);
    let (lines, _) = heir_and_advice(&fx, "route", false);
    let n = lines.len();
    assert!(!lines.iter().any(|l| l.ends_with("importdescriptors")));
    assert!(
        lines[n - 2].ends_with("; this file was written without `--history` and holds none of its outputs: for them, and wherever this file says to run `--history`, use an heir file written with `--history`, or an `mr export` run of these cards with `--history`"),
        "{}",
        lines[n - 2]
    );
    let (lines, _) = heir_and_advice(&fx, "route", true);
    let n = lines.len();
    assert!(
        lines[n - 2].ends_with("; this file's `--history` outputs are above (the address-index window, or the Bitcoin Core rescan): follow them as well whatever the windows find, and wherever this file says to run `--history`"),
        "{}",
        lines[n - 2]
    );
    let at = |p: &str| lines.iter().position(|l| l.starts_with(p)).expect(p);
    assert!(at("address-index window 0: ") < n - 2);
    assert!(at("Bitcoin Core rescan, the complete `--history` path") < n - 2);
}
