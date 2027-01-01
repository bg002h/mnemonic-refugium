//! S22: `verify` (spec §12, §15 ST-V-01 to ST-V-11, ST-HB-02).

use crate::common::drive::Drive;
use crate::common::{self, Run, Sat};
use crate::sit_hot::{ap_run, c5, full_ap, full_parent, full_taken, hotq_ap, plan_text};
use crate::sit_roots::root_words;

/// A root plate's steel title (E-SIT-83): `mr-sitting verify` names the plate on the steel.
const KEEP: &str = "ROOT 1: OFFLINE PC";
use mr_codec::header::ChildLength;
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::{handback, verify_code};
use std::path::{Path, PathBuf};

const ST_V_01: &str = "type the plate as recorded, from the steel or the paper, not from memory: its 12 or 24 words or its ms1 string, then an empty line:";
const ST_BR_02_W5: &str = "word 5 is not a word of the BIP-39 English list (mr-sitting reads English seeds only): type the seed again";
const ST_BR_04: &str =
    "the words' checksum fails: a word is mistyped or out of order: type the seed again";
const ST_PL_15_C: &str =
    "Seed C (bob, cosigner): its passphrase, as bob types it to sign (empty for none; not shown):";
const ST_PL_15_ROOT: &str = "Root 1 (alice, creator): its passphrase, as alice types it to sign (empty for none; not shown):";
const ST_PL_16_B: &str = "Seed B (alice, creator), grown from root 1: its own passphrase, if it was given one (empty for none; not shown):";
const ST_PL_16_D: &str = "Seed D (carol, heir), grown from root 1: its own passphrase, if it was given one (empty for none; not shown):";

fn hand_back(path: &Path) -> handback::HandBack {
    handback::parse(&std::fs::read(path).expect("the hand-back was written")).expect("parse")
}

/// `verify` on `plan` and `hb` with the selector words and `stdin`.
fn verify(rt: &Path, plan: &Path, hb: &Path, sel: &[&str], stdin: &str) -> Run {
    let mut args = vec![
        "verify",
        "--plan",
        plan.to_str().expect("utf-8"),
        "--hand-back",
        hb.to_str().expect("utf-8"),
    ];
    args.extend_from_slice(sel);
    common::run(
        &common::sitting_bin(),
        &args,
        stdin,
        &common::Opts::wrapped(rt),
    )
}

fn script(v: &[&str]) -> String {
    common::script(v)
}

/// plan-c.txt's session on the approval route (backups skipped, the C answers, empty passphrase).
fn c_session() -> Sat {
    let s = common::sit_approval("plan-c.txt", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    s
}

/// plan-root.txt on the approval route (backups skipped): root passphrase `root_pass`, key B's
/// own passphrase `b_pass`.
fn root_session(root_pass: &str, b_pass: &str) -> Sat {
    let mut d = Drive::c().skipping();
    if !root_pass.is_empty() {
        d.pass.push(('0', root_pass.to_owned()));
    }
    if !b_pass.is_empty() {
        d.pass.push(('B', b_pass.to_owned()));
    }
    common::sit_approval_with("plan-root.txt", &d)
}

fn plan_c() -> PathBuf {
    common::fixture("plan-c.txt")
}

fn c_fp(hb: &Path) -> String {
    hand_back(hb)
        .keys
        .iter()
        .find(|k| k.letter == 'C')
        .expect("key C")
        .fingerprint
        .clone()
}

/// plan-full.txt's session on the approval route with the hot child found at once; the plan copy
/// it ran on is in its runtime folder.
fn full_session(plan: &str) -> (Sat, Seed) {
    let (_, child) = hot_child_of(plan);
    let s = full_ap(plan, "y");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    (s, child)
}

/// The hot child `plan`'s session finds (`hot B <12 or 24>` with its floor).
fn hot_child_of(plan: &str) -> (u32, Seed) {
    let words: u8 = if plan.contains("hot B 24") { 24 } else { 12 };
    let floor = plan
        .lines()
        .find_map(|l| l.strip_prefix("hot-floor "))
        .and_then(|f| f.parse::<u32>().ok());
    let len = if words == 12 {
        ChildLength::Words12
    } else {
        ChildLength::Words24
    };
    mr_codec::history::search_above(&full_parent(), len, &full_taken(), floor)
        .expect("a free child")
}

fn letter_char(l: u8) -> char {
    char::from(b'A' + l)
}

/// The plan-full text with the first A-lettered child of seed B as the
/// phone wallet seed (12 words when one exists, else 24).
fn plan_letter_a() -> String {
    for (n, len) in [(12u8, ChildLength::Words12), (24, ChildLength::Words24)] {
        let at =
            (0..16u32).find(|&i| full_parent().bip85_child(len, i).expect("a child").letter() == 0);
        if let Some(i) = at {
            let mut t = plan_text("plan-full.txt").replace("hot B 12", &format!("hot B {n}"));
            if i > 0 {
                t = t.replace("hot-floor none", &format!("hot-floor {}", i - 1));
            }
            return t;
        }
    }
    panic!("seed B has no child of letter A at 12 or 24 words")
}

fn snapshot(dir: &Path, out: &mut Vec<String>) {
    let mut ents: Vec<_> = std::fs::read_dir(dir)
        .expect("read_dir")
        .map(|e| e.expect("entry"))
        .collect();
    ents.sort_by_key(std::fs::DirEntry::file_name);
    for e in ents {
        let m = e.metadata().expect("metadata");
        out.push(format!(
            "{} {} {:?}",
            e.path().display(),
            m.len(),
            m.modified().ok()
        ));
        if m.is_dir() {
            snapshot(&e.path(), out);
        }
    }
}

#[test]
fn ms_handback_pairing() {
    // The hand-back of plan-c.txt with one byte changed (bob -> bab).
    let changed = plan_text("plan-c.txt").replacen("bob", "bab", 1);
    let s = ap_run(&changed, &Drive::c().skipping());
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let (rt, hb) = (&s.rt, &s.hb);
    let v = verify(
        &rt.0,
        &plan_c(),
        hb,
        &[],
        &script(&[&common::c_words(), ""]),
    );
    assert_eq!(v.code, 1, "{v:?}"); // E105: another plan's hand-back: a no (1)
    let want = format!(
        "mr-sitting: the hand-back {} is not this plan's: its plan-sha256 differs",
        hb.display()
    );
    assert!(v.err_lines().iter().any(|l| *l == want), "{v:?}");
    assert!(!v.err.contains(ST_V_01), "no prompt printed: {v:?}");
    assert_eq!(v.out, "");
}

/// R53 (`SPEC_versioning_v0_1.md`; it replaces D3 of architect-bw-mr2b-decisions-1211):
/// `verify --plan` refuses an approval of another number by name, and prints nothing.
#[test]
fn versioning_verify_unread_approval() {
    let s = c_session();
    let made = common::approval_in(&s.rt.0);
    for n in ["1", "2"] {
        let mut v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&made).expect("read")).expect("json");
        v["format"] = serde_json::Value::String(format!("refugium-offline-sitting-{n}"));
        let bytes = serde_json::to_vec(&v).expect("json");
        let approval = s.rt.0.join(format!(
            "refugium-approval-{}.json",
            common::finalize::sha256_hex(&bytes)
        ));
        std::fs::write(&approval, bytes).expect("write");
        let words = common::c_words();
        let stdin = script(&[&words, "", ""]);
        let v = verify(&s.rt.0, &approval, &s.hb, &[], &stdin);
        assert_eq!(v.code, 8, "{n}: {v:?}");
        let want = format!(
            "refugium-offline-sitting version {n} is not one this release reads (it reads 3). "
        );
        assert!(v.err.contains(&want), "{n}: {v:?}");
        assert_eq!(v.out, "", "{n}: {v:?}");
    }
}

/// Pm31 (PARK-3): `verify --plan` reads the plan embedded in an approval: the same run as
/// `ms_verify_key_match`'s good answer, with the sitting's own approval as the plan.
#[test]
fn ms_verify_reads_approval_embedded_plan() {
    let s = c_session();
    let approval = common::approval_in(&s.rt.0);
    let words = common::c_words();
    let stdin = script(&[&words, "", ""]);
    let v = verify(&s.rt.0, &approval, &s.hb, &[], &stdin);
    assert_eq!(v.code, 0, "{v:?}");
    let fp = c_fp(&s.hb);
    let sha = hand_back(&s.hb).plan_sha256;
    let want_out = format!(
        "plate SEED C: DEVICE (paper: SEED C: SIGNING DEVICE ONLY) is key C (bob, cosigner): matches; check the title on your backup: SEED C: DEVICE (paper: SEED C: SIGNING DEVICE ONLY)\nverify code {}\n",
        verify_code(&sha, "key C", &fp)
    );
    assert_eq!(v.out, want_out, "{v:?}");
}

#[test]
fn ms_verify_key_match() {
    let s = c_session();
    let words = common::c_words();
    // The good words with word 24 swapped for another word of the same top
    // 3 bits (the checksum fails), then with `zzzz` at word 5.
    let ws: Vec<&str> = words.split_whitespace().collect();
    let mut swapped = ws.clone();
    swapped[23] = "scale";
    let mut zzzz = ws.clone();
    zzzz[4] = "zzzz";
    let (swapped, zzzz) = (swapped.join(" "), zzzz.join(" "));
    let stdin = script(&[&swapped, "", &zzzz, "", &words, "", ""]);
    let v = verify(&s.rt.0, &plan_c(), &s.hb, &[], &stdin);
    assert_eq!(v.code, 0, "{v:?}");
    let fp = c_fp(&s.hb);
    let sha = hand_back(&s.hb).plan_sha256;
    let want_out = format!(
        "plate SEED C: DEVICE (paper: SEED C: SIGNING DEVICE ONLY) is key C (bob, cosigner): matches; check the title on your backup: SEED C: DEVICE (paper: SEED C: SIGNING DEVICE ONLY)\nverify code {}\n",
        verify_code(&sha, "key C", &fp)
    );
    assert_eq!(v.out, want_out, "{v:?}");
    let want: Vec<String> = [ST_V_01, ST_BR_04, ST_V_01, ST_BR_02_W5, ST_V_01, ST_PL_15_C]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert_eq!(common::in_order(&v.err_lines(), &want), Ok(()), "{v:?}");
    assert!(!v.err.contains("zzzz"), "{v:?}");
}

#[test]
fn ms_verify_key_mismatch() {
    let s = c_session();
    let stdin = script(&[&common::c_words(), "", "x"]);
    let v = verify(&s.rt.0, &plan_c(), &s.hb, &[], &stdin);
    assert_eq!(v.code, 1, "{v:?}");
    let want = "this plate has letter C; key C (bob, cosigner) does not match it: a wrong passphrase, or another set's seed C. Next: (1) type the plate again from the steel; (2) check the passphrase; (3) if it still fails, this plate does not restore seed C, and no other plate rebuilds it; keep this plate: it reads as a whole seed, which can be another card's. A forgotten passphrase cannot be rebuilt: the seat is lost and needs a new card";
    assert!(v.err_lines().iter().any(|l| l == want), "{v:?}");
    assert!(!v.out.contains("verify code"), "{v:?}");
}

#[test]
fn ms_verify_root_match() {
    // Leg 1: root passphrase `r`, typed at ST-PL-15; ST-PL-16 for key B only.
    let s = root_session("r", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = common::fixture("plan-root.txt");
    let stdin = script(&[root_words(), "", "r", ""]);
    let v = verify(&s.rt.0, &plan, &s.hb, &[], &stdin);
    assert_eq!(v.code, 0, "{v:?}");
    let h = hand_back(&s.hb);
    let fps: Vec<String> = h.roots[0]
        .children
        .iter()
        .map(|c| c.fingerprint.clone())
        .collect();
    let want_out = format!(
        "plate {KEEP} (paper: ROOT 1: OFFLINE COMPUTER ONLY) is root 1 (alice, creator): matches; check the title on your backup: {KEEP} (paper: ROOT 1: OFFLINE COMPUTER ONLY)\nverify code {}\n",
        verify_code(&h.plan_sha256, "root 1", &fps.join(","))
    );
    assert_eq!(v.out, want_out, "{v:?}");
    let want: Vec<String> = [ST_V_01, ST_PL_15_ROOT, ST_PL_16_B]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    assert_eq!(common::in_order(&v.err_lines(), &want), Ok(()), "{v:?}");
    assert!(!v.err.contains(ST_PL_16_D), "D is asked none: {v:?}");
}

#[test]
fn ms_verify_root_mismatch() {
    let s = root_session("", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = common::fixture("plan-root.txt");
    let stdin = script(&[root_words(), "", "r", ""]);
    let v = verify(&s.rt.0, &plan, &s.hb, &["--root", "1"], &stdin);
    assert_eq!(v.code, 1, "{v:?}");
    let want = "this plate has letter A and names letters B, D; root 1 does not match it: a wrong passphrase (the root's, or a grown seed's own), or another set's root. Next: (1) type the plate again from the steel; (2) check the passphrases; (3) if it still fails, this plate does not restore root 1's seeds; keep this plate: it reads as a whole seed, which can be another card's";
    assert!(v.err_lines().iter().any(|l| l == want), "{v:?}");
    assert!(!v.out.contains("verify code"), "{v:?}");
}

/// Errata E196: T1, the note on a passphrase whose ends were removed.
const EDGE_NOTE: &str = "mr-sitting: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.";
/// T2, the refusal of one that holds nothing else.
const EDGE_ONLY: &str = "mr-sitting: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line.";

#[test]
fn ms_verify_passphrase_edge() {
    let s = root_session("r", "bb");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = common::fixture("plan-root.txt");
    let go = |sel: &[&str], root: &str, grown: &str| {
        let stdin = script(&[root_words(), "", root, grown]);
        verify(&s.rt.0, &plan, &s.hb, sel, &stdin)
    };
    let noted = |v: &Run| v.err_lines().iter().filter(|l| *l == EDGE_NOTE).count();
    let clean = go(&[], "r", "bb");
    assert_eq!((clean.code, noted(&clean)), (0, 0), "{clean:?}");
    // Removed and said, once for each question; the result is the clean run's.
    let v = go(&[], " r\t", "\u{feff}bb ");
    assert_eq!((v.code, noted(&v)), (0, 2), "{v:?}");
    assert_eq!(v.out, clean.out, "{v:?}");
    // Kept under the flag: other seeds, and no note.
    let v = go(&["--passphrase-exact"], " r", "bb");
    assert_eq!((v.code, noted(&v)), (1, 0), "{v:?}");
    let v = go(&["--passphrase-exact"], "r", "bb ");
    assert_eq!((v.code, noted(&v)), (1, 0), "{v:?}");
    let v = go(&["--passphrase-exact"], "r", "bb");
    assert_eq!((v.code, v.out.as_str()), (0, clean.out.as_str()), "{v:?}");
    // An empty answer is an empty passphrase, as before.
    let v = go(&[], "", "bb");
    assert_eq!((v.code, noted(&v)), (1, 0), "{v:?}");
    assert!(!v.err.contains("held only"), "{v:?}");
    // Nothing but spaces: refused at the root's question and at a grown
    // seed's own.
    for (root, grown) in [("  ", "bb"), ("r", "\t")] {
        let v = go(&[], root, grown);
        assert_eq!(v.code, 8, "{v:?}");
        assert!(v.out.is_empty(), "{v:?}");
        assert!(v.err_lines().iter().any(|l| l == EDGE_ONLY), "{v:?}");
    }
    // A key's question.
    let c = c_session();
    let key = |p: &str| {
        let stdin = script(&[&common::c_words(), "", p]);
        verify(&c.rt.0, &plan_c(), &c.hb, &[], &stdin)
    };
    let v = key("   ");
    assert_eq!(v.code, 8, "{v:?}");
    assert!(v.out.is_empty(), "{v:?}");
    assert!(v.err_lines().iter().any(|l| l == EDGE_ONLY), "{v:?}");
}

#[test]
fn ms_verify_selector_disagrees() {
    let (s, _) = full_session(&plan_text("plan-full.txt"));
    let plan = s.rt.0.join("plan-copy.txt");
    let stdin = script(&[&common::c_words(), ""]);
    let v = verify(&s.rt.0, &plan, &s.hb, &["--key", "D"], &stdin);
    assert_eq!(v.code, 1, "{v:?}");
    let want = "you named key D (carol, heir); this plate has letter C";
    assert!(v.err_lines().iter().any(|l| l == want), "{v:?}");
    assert!(!v.err.contains("passphrase"), "no passphrase asked: {v:?}");
    assert_eq!(v.out, "");
}

#[test]
fn ms_verify_no_block() {
    let s = c_session();
    let stdin = script(&[&common::k_words(), ""]);
    let v = verify(&s.rt.0, &plan_c(), &s.hb, &[], &stdin);
    assert_eq!(v.code, 1, "{v:?}");
    let want = "this plate's letter, K, is on no plate of this plan";
    assert!(v.err_lines().iter().any(|l| l == want), "{v:?}");
}

/// plan-none2.txt's session on the approval route: two roots (letters none) and keys B (root 1,
/// creator) and D (root 2, heir), empty passphrases (backups skipped). Returns it with root 1's
/// words.
fn none2_session() -> (Sat, String) {
    let coins1 = common::root_coins();
    // The other side each time: flips of its own (E-SIT-88 refuses root 1's again).
    let coins2: String = coins1
        .chars()
        .map(|c| if c == 'H' { 'T' } else { 'H' })
        .collect();
    let words_of = |coins: &str| {
        let e = mr_codec::root::root_from_draws(mr_codec::root::Source::Coins, coins, 0)
            .expect("a root");
        Seed::from_entropy(SeedLanguage::English, &e[..], "")
            .expect("seed")
            .words_text()
            .to_string()
    };
    let w1 = words_of(&coins1);
    // Root 1's flips are the drive's own; root 2's are typed in place of them (its second ask).
    let d = Drive::c().skipping().over(
        "type your 237 coin flips",
        1,
        &[&format!("{coins2}\r"), "\r"],
    );
    let s = common::sit_approval_with("plan-none2.txt", &d);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    (s, w1)
}

#[test]
fn ms_verify_ambiguous() {
    let (s, w1) = none2_session();
    let plan = common::fixture("plan-none2.txt");
    let stdin = script(&[&w1, ""]);
    let v = verify(&s.rt.0, &plan, &s.hb, &[], &stdin);
    assert_eq!(v.code, 8, "{v:?}");
    let want = "mr-sitting: this plate could be root 1 (alice, creator) or root 2 (alice, creator): run again with one of --root 1, --root 2; the one that exits 0 is this plate's";
    assert!(v.err_lines().iter().any(|l| l == want), "{v:?}");
    let v2 = verify(
        &s.rt.0,
        &plan,
        &s.hb,
        &["--root", "1"],
        &script(&[&w1, "", "", ""]),
    );
    assert_eq!(v2.code, 0, "{v2:?}");
}

#[test]
fn ms_verify_hot_letter_a() {
    let t = plan_letter_a();
    let (s, child) = full_session(&t);
    assert_eq!(child.letter(), 0, "the child's letter is A");
    let plan = s.rt.0.join("plan-copy.txt");
    let stdin = script(&[&child.words_text(), ""]);
    let v = verify(&s.rt.0, &plan, &s.hb, &[], &stdin);
    assert_eq!(v.code, 0, "{v:?}");
    assert!(
        v.out.starts_with(
            "plate HOT SEED A is the phone wallet seed (alice): matches; its title must read \"HOT SEED A\"\nverify code "
        ),
        "{v:?}"
    );
    assert!(!v.err.contains("is on no plate of this plan"), "{v:?}");
}

#[test]
fn ms_verify_selector_absent() {
    let s = c_session();
    let v = verify(&s.rt.0, &plan_c(), &s.hb, &["--hot"], "");
    assert_eq!(v.code, 2, "{v:?}");
    let want = "mr-sitting: this plan has no phone wallet seed";
    assert!(v.err_lines().iter().any(|l| l == want), "{v:?}");
    assert!(!v.err.contains(ST_V_01), "{v:?}");
}

#[test]
fn ms_verify_hot_match() {
    let (s, child) = full_session(&plan_text("plan-full.txt"));
    let plan = s.rt.0.join("plan-copy.txt");
    let c = letter_char(child.letter());
    let stdin = script(&[&child.words_text(), ""]);
    let v = verify(&s.rt.0, &plan, &s.hb, &[], &stdin);
    assert_eq!(v.code, 0, "{v:?}");
    let h = hand_back(&s.hb);
    let key = &h.hot.as_ref().expect("a hot block").keys[0];
    let fp = key
        .strip_prefix('[')
        .and_then(|k| k.split('/').next())
        .expect("a fingerprint");
    let want_out = format!(
        "plate HOT SEED {c} is the phone wallet seed (alice): matches; its title must read \"HOT SEED {c}\"\nverify code {}\n",
        verify_code(&h.plan_sha256, "hot", fp)
    );
    assert_eq!(v.out, want_out, "{v:?}");
    assert!(!v.err.contains("passphrase"), "none asked: {v:?}");
}

#[test]
fn ms_verify_hot_mismatch() {
    let (s, child) = full_session(&plan_text("plan-full.txt"));
    let plan = s.rt.0.join("plan-copy.txt");
    // The same top 4 bits (its letter), another seed.
    let mut e = common::entropy_of(&child.words_text());
    *e.last_mut().expect("bytes") ^= 1;
    let other = Seed::from_entropy(SeedLanguage::English, &e, "")
        .expect("seed")
        .words_text();
    assert_eq!(
        Seed::from_entropy(SeedLanguage::English, &e, "")
            .expect("seed")
            .letter(),
        child.letter()
    );
    let v = verify(&s.rt.0, &plan, &s.hb, &[], &script(&[&other, ""]));
    assert_eq!(v.code, 1, "{v:?}");
    let l = letter_char(child.letter());
    let want = format!(
        "this plate has letter {l}; the phone wallet seed does not match it: a wrong passphrase, or another set's seed. Next: (1) type the plate again from the steel; (2) check the passphrase; (3) if it still fails, keep this plate: it reads as a whole seed, which can be another card's"
    );
    assert!(v.err_lines().iter().any(|x| *x == want), "{v:?}");
    assert!(!v.out.contains("verify code"), "{v:?}");
}

#[test]
fn ms_verify_writes_nothing() {
    let s = c_session();
    let mut before = Vec::new();
    snapshot(&s.rt.0, &mut before);
    let fixtures = common::fixture("plan-c.txt")
        .parent()
        .expect("a folder")
        .to_path_buf();
    snapshot(&fixtures, &mut before);
    let stdin = script(&[&common::c_words(), "", ""]);
    let v = verify(&s.rt.0, &plan_c(), &s.hb, &[], &stdin);
    assert_eq!(v.code, 0, "{v:?}");
    let mut after = Vec::new();
    snapshot(&s.rt.0, &mut after);
    snapshot(&fixtures, &mut after);
    assert_eq!(before, after);
}

/// E-SIT-44: key D (carol, heir) is a grown key with a plate. The session
/// grew it from root 1 with passphrase `r`; the plate typed is seed D grown
/// from root 1 with none (letter D, another seed): ST-V-04's grown form.
#[test]
fn ms_verify_grown_mismatch() {
    let s = root_session("r", "x");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = common::fixture("plan-root.txt");
    let other = crate::sit_roots::grown("", 3);
    assert_ne!(other.words, crate::sit_roots::grown("r", 3).words);
    let stdin = script(&[other.words.as_str(), ""]);
    let v = verify(&s.rt.0, &plan, &s.hb, &[], &stdin);
    assert_eq!(v.code, 1, "{v:?}");
    let want = "this plate has letter D; key D (carol, heir) does not match it: a wrong passphrase, or another set's seed D. Next: (1) type the plate again from the steel; (2) check the passphrase; (3) if it still fails, keep this plate: it reads as a whole seed, which can be another card's. The creator regrows seed D from root 1's plate with mr-sitting child (with seed D's own passphrase, if it has one), and engraves and checks a fresh plate for it. A forgotten passphrase cannot be rebuilt: the seat is lost and needs a new card";
    assert!(v.err_lines().iter().any(|l| l == want), "{v:?}");
    assert!(!v.err.contains("not shown):"), "no passphrase asked: {v:?}");
    assert!(!v.out.contains("verify code"), "{v:?}");
}

/// ST-V-10 (§12.1, §15): the refusal of a hand-back that does not cover its
/// plan, with its `<reason>`.
fn st_v_10(reason: &str) -> String {
    format!("mr-sitting: incomplete or inconsistent hand-back: {reason}")
}

const WHY_ROOT_1: &str = "root 1 differs from its planned children or their keys";

fn plan_of(name: &str) -> mr_codec::sitting::plan::Plan {
    mr_codec::sitting::plan::parse(&std::fs::read(common::fixture(name)).expect("fixture"))
        .expect("the plan parses")
}

/// codex-mr-root-verify (grade I, non-secret): `verify` over a hand-back that
/// lists only one of the plan's two grown children refuses before any
/// prompt: ST-V-10, exit 1, no plate prompt, no verify code.
#[test]
fn ms_verify_handback_incomplete() {
    let s = root_session("r", "");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let mut h = hand_back(&s.hb);
    assert_eq!(h.roots[0].children.len(), 2);
    h.roots[0].children.pop();
    let rt = common::RuntimeDir::new();
    let short = rt.0.join("hb-short");
    std::fs::write(&short, handback::write(&h)).expect("write");
    let plan = common::fixture("plan-root.txt");
    let stdin = script(&[root_words(), "", "r", ""]);
    let v = verify(&s.rt.0, &plan, &short, &[], &stdin);
    assert_eq!(v.code, 1, "must refuse an incomplete hand-back: {v:?}");
    assert_eq!(v.err_lines(), [st_v_10(WHY_ROOT_1).as_str()], "{v:?}");
    assert!(
        !v.err.contains(ST_V_01),
        "refused before the plate prompt: {v:?}"
    );
    assert!(!v.out.contains("verify code"), "{v:?}");
    assert!(v.out.is_empty(), "{v:?}");
}

/// §12.1: every hand-back the sittings write covers its plan (plan-c, plan-root,
/// plan-full with its phone wallet).
#[test]
fn ms_verify_handback_sessions_cover() {
    let c = c_session();
    hand_back(&c.hb)
        .check_plan_coverage(&plan_of("plan-c.txt"))
        .expect("plan-c's hand-back covers its plan");
    let r = root_session("", "");
    hand_back(&r.hb)
        .check_plan_coverage(&plan_of("plan-root.txt"))
        .expect("plan-root's hand-back covers its plan");
    let (f, _) = full_session(&plan_text("plan-full.txt"));
    hand_back(&f.hb)
        .check_plan_coverage(&plan_of("plan-full.txt"))
        .expect("plan-full's hand-back covers its plan");
}

/// §12.1: each way a hand-back fails to cover its plan, with its reason.
#[test]
fn ms_verify_handback_coverage_reasons() {
    let root = root_session("", "");
    assert_eq!(root.run.code, 0, "{:?}", root.run);
    let rp = plan_of("plan-root.txt");
    let rh = hand_back(&root.hb);
    #[track_caller]
    fn check(h: &handback::HandBack, p: &mr_codec::sitting::plan::Plan, why: &str) {
        assert_eq!(h.check_plan_coverage(p), Err(why.to_owned()));
    }
    // A planned child missing; an extra child; a child twice.
    let mut h = rh.clone();
    h.roots[0].children.pop();
    check(&h, &rp, WHY_ROOT_1);
    let mut h = rh.clone();
    let again = h.roots[0].children[0].clone();
    h.roots[0].children.push(again);
    check(&h, &rp, WHY_ROOT_1);
    // A child whose fingerprint is no key block's; a root with other letters.
    let mut h = rh.clone();
    h.roots[0].children[0].fingerprint = "00000000".to_owned();
    check(&h, &rp, WHY_ROOT_1);
    let mut h = rh.clone();
    h.roots[0].letters = vec!['B'];
    check(&h, &rp, WHY_ROOT_1);
    // The root's number is not the plan's.
    let mut h = rh.clone();
    h.roots[0].number = 2;
    check(&h, &rp, WHY_ROOT_1);
    // A root or a key block short or extra.
    let mut h = rh.clone();
    h.keys.pop();
    check(&h, &rp, "the number of roots or keys differs");
    let mut h = rh.clone();
    h.roots.push(h.roots[0].clone());
    check(&h, &rp, "the number of roots or keys differs");
    // A key letter used twice.
    let mut h = rh.clone();
    h.keys[1].letter = h.keys[0].letter;
    let dup = h.keys[0].letter;
    check(&h, &rp, &format!("key {dup} occurs more than once"));
    // A key whose owner, role, seats or paths differ from the plan's.
    let differs =
        |letter: char| format!("key {letter} differs from its planned owner, seats or paths");
    let b = rh.keys[0].letter;
    let mut h = rh.clone();
    h.keys[0].person = "mallory".to_owned();
    check(&h, &rp, &differs(b));
    let mut h = rh.clone();
    h.keys[0].role = "executor".to_owned();
    check(&h, &rp, &differs(b));
    let mut h = rh.clone();
    h.keys[0].records[0].path = "270028h/1h/9h".to_owned();
    check(&h, &rp, &differs(b));
    let mut h = rh.clone();
    h.keys[0].records[0].seat += 40;
    check(&h, &rp, "no key covers planned seat @0");
    let mut h = rh.clone();
    h.keys[0].records[0].fingerprint = "00000000".to_owned();
    check(&h, &rp, &differs(b));
    let mut h = rh.clone();
    h.keys[0].records.pop();
    check(&h, &rp, "no key covers planned seat @0");
    let mut h = rh.clone();
    let extra = h.keys[0].records[0].clone();
    h.keys[0].records.push(extra);
    check(&h, &rp, &differs(b));
    // A key block whose letter is not the plan's for its seat (the plan names
    // B; P is unused, so no other reason fires first).
    let mut h = rh.clone();
    h.keys[0].letter = 'P';
    check(&h, &rp, &differs('P'));
    // A phone wallet block the plan does not have.
    let (full, _) = full_session(&plan_text("plan-full.txt"));
    let mut h = rh.clone();
    h.hot = hand_back(&full.hb).hot;
    assert!(h.hot.is_some());
    check(&h, &rp, "the hand-back contains an unplanned phone wallet");
}

// ---- FIX cx1205 mr-verify-hot (E-SIT-68, ST-V-11) ----

const ST_V_11_HEAD: &str = "mr-sitting: the phone wallet seed's plate matches, but the hand-back's phone wallet block does not: ";
const ST_V_11_TAIL: &str = ". No verify code: a card made from this hand-back would not regrow this seed from its parent. Next: verify with the hand-back the sitting wrote, unchanged";

/// `verify` of the phone wallet seed's plate (`words`) against the session's
/// hand-back with its `hot` block edited.
fn hot_edited(s: &Sat, words: &str, edit: impl FnOnce(&mut handback::Hot)) -> Run {
    let plan = s.rt.0.join("plan-copy.txt");
    let mut h = hand_back(&s.hb);
    edit(h.hot.as_mut().expect("a hot block"));
    let bad = s.rt.0.join("hb-edited");
    std::fs::write(&bad, handback::write(&h)).expect("write");
    verify(&s.rt.0, &plan, &bad, &[], &script(&[words, ""]))
}

fn assert_st_v_11(v: &Run, reason: &str) {
    assert_eq!(v.code, 1, "{v:?}");
    let want = format!("{ST_V_11_HEAD}{reason}{ST_V_11_TAIL}");
    assert!(v.err_lines().iter().any(|l| *l == want), "{v:?}");
    assert_eq!(v.out, "", "{v:?}");
}

/// The plate's match line and code for the session's own hand-back.
fn assert_hot_verified(v: &Run, hb: &Path, c: char, holder: &str) {
    assert_eq!(v.code, 0, "{v:?}");
    let h = hand_back(hb);
    let key = &h.hot.as_ref().expect("a hot block").keys[0];
    let fp = key
        .strip_prefix('[')
        .and_then(|k| k.split('/').next())
        .expect("a fingerprint");
    let want = format!(
        "plate HOT SEED {c} is the phone wallet seed ({holder}): matches; its title must read \"HOT SEED {c}\"\nverify code {}\n",
        verify_code(&h.plan_sha256, "hot", fp)
    );
    assert_eq!(v.out, want, "{v:?}");
}

#[test]
fn ms_verify_hot_words_differ_refused() {
    let (s, child) = full_session(&plan_text("plan-full.txt"));
    let v = hot_edited(&s, &child.words_text(), |hot| {
        assert_eq!(hot.words, 12);
        hot.words = 24;
    });
    assert_st_v_11(&v, "it records 24 words, and this plate has 12");
}

#[test]
fn ms_verify_hot_parent_differs_refused() {
    let (s, child) = full_session(&plan_text("plan-full.txt"));
    let v = hot_edited(&s, &child.words_text(), |hot| {
        assert_eq!(hot.letter, 'B');
        hot.letter = 'C';
    });
    assert_st_v_11(
        &v,
        "it records parent seed C, and the plan's parent is seed B",
    );
}

#[test]
fn ms_verify_hot_brought_parent_differs_refused() {
    let c5 = c5();
    let s = hotq_ap(&plan_text("plan-hotq.txt"), "", "n", &[c5.as_str()]);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let v = hot_edited(&s, &c5, |hot| {
        assert_eq!(hot.letter, 'B');
        hot.letter = 'C';
    });
    assert_st_v_11(
        &v,
        "it records parent seed C, and the plan's parent is the brought key of dave (cosigner)",
    );
}

/// plan-full.txt (`hot B 12`) with a floor and `hot-taken` that leave no
/// free 12-word child and a free 24-word one: the sitting's ST-HOT-02 `y`
/// makes the phone wallet seed at 24 words. Returns the plan and that child.
fn other_length_plan() -> (String, u32, Seed) {
    let p = full_parent();
    for floor in (0..15u32).rev() {
        let mut taken = full_taken();
        for i in floor + 1..16 {
            taken.insert(
                p.bip85_child(ChildLength::Words12, i)
                    .expect("child")
                    .letter(),
            );
        }
        let none12 =
            mr_codec::history::search_above(&p, ChildLength::Words12, &taken, Some(floor)).is_err();
        let found24 =
            mr_codec::history::search_above(&p, ChildLength::Words24, &taken, Some(floor));
        if let (true, Ok((i, c))) = (none12, found24) {
            let line = taken
                .iter()
                .filter(|l| **l != 10)
                .map(|l| letter_char(*l).to_string())
                .collect::<Vec<_>>()
                .join(",");
            let text = plan_text("plan-full.txt")
                .replace("hot-floor none", &format!("hot-floor {floor}"))
                .replace("hot-taken B,C,D", &format!("hot-taken {line}"));
            return (text, i, c);
        }
    }
    panic!("no floor leaves a 24-word child and no 12-word one")
}

#[test]
fn ms_verify_hot_other_length_matches() {
    let (text, i, c24) = other_length_plan();
    assert!(text.contains("hot B 12"), "the plan's length is 12");
    let words = c24.words_text();
    // The sitting's ST-HOT-02 `y` makes the phone wallet seed at 24 words.
    let s = full_ap(&text, "y");
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let hot = hand_back(&s.hb).hot.expect("a hot block at 24 words");
    assert_eq!((hot.letter, hot.words, hot.index), ('B', 24, i));
    let plan = s.rt.0.join("plan-copy.txt");
    let v = verify(&s.rt.0, &plan, &s.hb, &[], &script(&[&words, ""]));
    assert_hot_verified(&v, &s.hb, letter_char(c24.letter()), "alice");
}

#[test]
fn ms_verify_hot_brought_match() {
    let c5 = c5();
    let s = hotq_ap(&plan_text("plan-hotq.txt"), "", "n", &[c5.as_str()]);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let plan = s.rt.0.join("plan-copy.txt");
    let v = verify(&s.rt.0, &plan, &s.hb, &[], &script(&[&c5, ""]));
    assert_hot_verified(&v, &s.hb, 'D', "dave");
}

#[test]
fn ms_verify_hot_brought_parent_by_seat() {
    use sha2::{Digest, Sha256};
    let c5 = c5();
    let s = hotq_ap(&plan_text("plan-hotq.txt"), "", "n", &[c5.as_str()]);
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    // plan-hotq2.txt (dave then erin, both brought; parent dave): an I2 whose
    // keys are erin's first, and whose `hot` parent is erin's letter.
    let text = plan_text("plan-hotq2.txt");
    let plan = s.rt.0.join("plan-hotq2.txt");
    std::fs::write(&plan, &text).expect("write");
    let mut h = hand_back(&s.hb);
    h.plan_id = "0000003b".to_owned();
    h.plan_sha256 = format!("{:x}", Sha256::digest(text.as_bytes()));
    let dave = h.keys[0].clone();
    assert_eq!((dave.letter, dave.person.as_str()), ('B', "dave"));
    let mut rec = dave.records[0].clone();
    rec.seat = 5;
    rec.path = "270028h/1h/5h".to_owned();
    rec.fingerprint = "0badc0de".to_owned();
    let erin = handback::Key {
        letter: 'C',
        person: "erin".to_owned(),
        role: "heir".to_owned(),
        fingerprint: "0badc0de".to_owned(),
        records: vec![rec],
        verified: dave.verified,
    };
    h.keys.insert(0, erin);
    h.hot.as_mut().expect("a hot block").letter = 'C';
    let bad = s.rt.0.join("hb-erin-first");
    std::fs::write(&bad, handback::write(&h)).expect("write");
    let v = verify(&s.rt.0, &plan, &bad, &[], &script(&[&c5, ""]));
    assert_st_v_11(
        &v,
        "it records parent seed C, and the plan's parent is the brought key of dave (cosigner)",
    );
}

/// E-SIT-95: `verify` names the line and the field of a bad file, never what stands in it.
#[test]
fn ms_verify_prints_no_value_of_a_bad_file() {
    let s = c_session();
    let text = std::fs::read_to_string(plan_c()).unwrap();
    let person = text
        .lines()
        .position(|l| l.starts_with("person "))
        .expect("a person line");
    for (bad, why) in [
        ("person SECRET,word", "person: person is a name"),
        ("SECRET,word", "unknown line"),
    ] {
        let mut lines: Vec<&str> = text.lines().collect();
        lines[person] = bad;
        let plan = s.rt.0.join("bad-plan");
        std::fs::write(&plan, lines.join("\n") + "\n").unwrap();
        let v = verify(&s.rt.0, &plan, &s.hb, &[], "");
        assert_ne!(v.code, 0, "{v:?}");
        let want = format!("line {}: {why}", person + 1);
        assert!(v.err.contains(&want), "{want}: {v:?}");
        assert!(!v.err.contains("SECRET"), "{v:?}");
    }
}

const ST_V_12: &str = "warning: this hand-back is of a practice: its seeds are published, so anyone can have them. A plate that matches here is no backup of a real wallet";

/// E-SIT-96: the hand-back of a practice is said to be one, before the plate is asked for; the
/// check goes on.
#[test]
fn ms_verify_names_a_practice_hand_back() {
    let s = c_session();
    let stdin = script(&[&common::c_words(), "", ""]);
    let plain = verify(&s.rt.0, &plan_c(), &s.hb, &[], &stdin);
    assert_eq!(plain.code, 0, "{plain:?}");
    assert!(!plain.err.contains("practice"), "{plain:?}");
    let mut h = hand_back(&s.hb);
    h.practice = true;
    std::fs::write(&s.hb, handback::write(&h)).unwrap();
    let v = verify(&s.rt.0, &plan_c(), &s.hb, &[], &stdin);
    assert_eq!(v.code, 0, "{v:?}");
    let lines = v.err_lines();
    assert_eq!(lines.iter().filter(|l| *l == ST_V_12).count(), 1, "{v:?}");
    let want: Vec<String> = [ST_V_12, ST_V_01].map(str::to_owned).to_vec();
    assert_eq!(common::in_order(&lines, &want), Ok(()), "{v:?}");
    assert_eq!(v.out, plain.out);
}
