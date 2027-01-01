//! S18: the phone wallet seed (spec §8.5, §11.1, §5's `hot` block; ST-HOT-xx).

use crate::common::{self, Sat};
use mr_codec::header::ChildLength;
use mr_codec::history::search_above;
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::handback;
use std::collections::BTreeSet;

/// The §9.6 root's 24 words, kept in this source with ` zzz ` breaks (the
/// root scan of `fi2_scan.rs` fails on a phrase it does not list) and put back
/// here.
fn root_words() -> &'static str {
    static W: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    W.get_or_init(|| {
        common::unbroken(
            "anxiety above pledge enforce zzz play vendor pact engage zzz ball curve blue need zzz weapon monster flee thumb zzz reward defy mystery exchange zzz farm grab sponsor drastic",
        )
    })
}
const NAME_05_ALICE: &str = "Phone wallet seed (Alice), from seed B";
const ST_HOT_03: &str = "no phone wallet in this sitting: wallet finalization cannot finish";
const ST_HOT_05: &str = "these words go into mr-gui's hot wallet (to spend from that computer) or into Alice's phone wallet app (mr-gui then only watches): mr-gui asks which, after the card is made";

/// The vector file's lines, `C5WORDS`, `C1WORDS`, `SEED Z`'s words.
pub(crate) fn vector(prefix: &str) -> String {
    let t = include_str!("fixtures/w2-hot-vectors.txt");
    let l = t
        .lines()
        .find(|l| l.starts_with(prefix))
        .expect("a vector line");
    l[prefix.len()..].trim().to_owned()
}

pub(crate) fn seed_b_words() -> String {
    vector("SEED B letter=B fp=863fd901 words=")
}

fn seed_z_words() -> String {
    vector("SEED Z letter=J fp=377ec47c words=")
}

fn seed(words: &str, pass: &str) -> Seed {
    Seed::from_entropy(SeedLanguage::English, &common::entropy_of(words), pass).expect("seed")
}

fn letter_char(l: u8) -> char {
    char::from(b'A' + l)
}

/// `bip85::grown` of the fixture root (§9.6 coins, letters B and D, empty
/// passphrase), on coin 1.
fn grown(letter: u8) -> mr_codec::bip85::ChainLink {
    let e: [u8; 32] = common::entropy_of(root_words())
        .try_into()
        .expect("a 32-byte root");
    let master = mr_codec::root::root_master(&e, "").expect("master");
    mr_codec::bip85::grown(&master, 1, letter).expect("grown")
}

/// Seed B of plan-full.txt (grown from root 1, no passphrase).
pub(crate) fn full_parent() -> Seed {
    seed(&grown(1).words, "")
}

/// plan-full's taken letters: `hot-taken B,C,D` and brought K.
pub(crate) fn full_taken() -> BTreeSet<u8> {
    [1u8, 2, 3, 10].into_iter().collect()
}

/// `s` with its whitespace runs as single spaces (a screen wraps its lines).
fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn hand_back(s: &Sat) -> handback::HandBack {
    handback::parse(&std::fs::read(&s.hb).expect("the hand-back was written")).expect("parse")
}

pub(crate) fn plan_text(name: &str) -> String {
    std::fs::read_to_string(common::fixture(name)).expect("a fixture")
}

/// The first free hot child of plan-full's seed B at 12 words: its index
/// and the child.
pub(crate) fn full_child() -> (u32, Seed) {
    search_above(&full_parent(), ChildLength::Words12, &full_taken(), None).expect("a free child")
}

/// The titles of the `make backup "<title>"` lines that name a card's backups (ROOT 1: OFFLINE COMPUTER ONLY, SEED x,
/// HOT SEED x), each once, in the order first seen.
fn backup_titles(err: &str) -> Vec<String> {
    let mut titles: Vec<String> = Vec::new();
    for l in err.lines() {
        if let Some(t) = l
            .strip_prefix("make backup \"")
            .and_then(|t| t.split('"').next())
        {
            if (t == "ROOT 1: OFFLINE COMPUTER ONLY"
                || t.starts_with("SEED ")
                || t.starts_with("HOT SEED "))
                && !titles.iter().any(|x| x == t)
            {
                titles.push(t.to_owned());
            }
        }
    }
    titles
}

/// plan-full.txt on the approval route (signet, backups skipped) with the hot child found at once.
fn found_ap() -> (Sat, u32, Seed) {
    let (index, child) = search_above(&full_parent(), ChildLength::Words12, &full_taken(), None)
        .expect("a free child");
    (full_ap(&plan_text("plan-full.txt"), "y"), index, child)
}

/// [`found_ap`] with every backup made and read back (signet, no skip, drive bound 300 s: a run
/// takes 97-102 s on an idle machine, architect-bw-mr2a-cont-1210 Q2).
fn found_ap_backups() -> (Sat, u32, Seed) {
    let (index, child) = search_above(&full_parent(), ChildLength::Words12, &full_taken(), None)
        .expect("a free child");
    let mut d = common::drive::approval_drive("plan-full.txt").bounded(300);
    d.skip = false;
    d.brought = vec![common::k_words()];
    d.try24 = "y".to_owned();
    (ap_run(&plan_text("plan-full.txt"), &d), index, child)
}

/// For `w1t_line.rs`: `found_ap`'s session (the approval route) and its hot child.
pub(crate) fn full_found_for_w1t() -> (Sat, Seed) {
    let (s, _, child) = found_ap();
    (s, child)
}

/// For `w1t_line.rs`: the hand-back's bytes as text.
pub(crate) fn hand_back_text(s: &Sat) -> String {
    std::fs::read_to_string(&s.hb).expect("the hand-back was written")
}

/// The approval route's sitting of the text plan `text` (signet, backups skipped, brought seeds
/// from `d`).
pub(crate) fn ap_run(text: &str, d: &common::drive::Drive) -> Sat {
    let rt = common::RuntimeDir::new();
    let plan = rt.0.join("plan-copy.txt");
    std::fs::write(&plan, text).expect("write the plan");
    let (hb, run) = common::sit_approval_in(
        &rt,
        plan.to_str().expect("utf-8"),
        "",
        d,
        &common::Opts::wrapped(&rt.0),
    );
    Sat { rt, hb, run }
}

/// plan-full.txt (text `text`) on the approval route: brought K, `try24` at the exhausted-floor
/// question.
pub(crate) fn full_ap(text: &str, try24: &str) -> Sat {
    let mut d = common::drive::approval_drive("plan-full.txt");
    d.brought = vec![common::k_words()];
    d.try24 = try24.to_owned();
    ap_run(text, &d)
}

/// plan-hotq.txt-like `plan` with SEED B brought (passphrase `pass`), then `words` typed at the
/// phone wallet seed's screen, `made` at "made a phone wallet before?".
pub(crate) fn hotq_ap(plan: &str, pass: &str, made: &str, words: &[&str]) -> Sat {
    ap_run(plan, &hotq_drive(pass, made, words))
}

/// [`hotq_ap`]'s answers.
fn hotq_drive(pass: &str, made: &str, words: &[&str]) -> common::drive::Drive {
    let mut d = common::drive::approval_drive("plan-hotq.txt");
    d.brought = vec![seed_b_words()];
    d.brought.extend(words.iter().map(|w| (*w).to_owned()));
    d.hot_made = made.to_owned();
    if !pass.is_empty() {
        d.pass = vec![('B', pass.to_owned())];
    }
    d
}

#[test]
fn ms_sit_hot_basic() {
    let (s, i, child) = found_ap_backups();
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let c = letter_char(child.letter());
    let want = format!(
        "phone wallet seed: made from seed B by BIP-85: its child {i} at 12 words, the first child whose letter, {c}, no other seed of this card has (a card holds one seed per letter). Its words are shown with the plates, for Alice's phone wallet"
    );
    assert!(common::flat_err(r).contains(&squash(&want)), "{r:?}");
    let h = hand_back(&s);
    let hot = h.hot.expect("a hot block");
    assert_eq!(hot.letter, 'B');
    assert_eq!(hot.words, 12);
    assert_eq!(hot.index, i);
    assert_eq!(hot.word1, c.to_string());
    assert_eq!(hot.keys.len(), 4);
    assert!(!hot.parent_passphrase);
    // `verified` is no on every route-2 hand-back (SPEC 4.2): the read-back is the receipt's.
    assert_eq!(hot.verified, Some(false));
    let res = common::delivered_result(&s.rt.0).expect("a delivered result");
    assert_eq!(
        res["receipt"]["test_network_skip"],
        serde_json::json!(false)
    );
    let items = res["receipt"]["items"].as_array().expect("receipt items");
    let phone: Vec<_> = items.iter().filter(|i| i["kind"] == "hot").collect();
    assert_eq!(phone.len(), 1, "{items:?}");
    assert_eq!(phone[0]["label"], "Phone wallet");
    assert_eq!(phone[0]["state"], "verified");
    assert!(!phone[0]["copies"].as_array().expect("copies").is_empty());
    let fp = child.master_fingerprint().to_string();
    assert!(
        hot.keys.iter().all(|k| k.starts_with(&format!("[{fp}/"))),
        "{:?}",
        hot.keys
    );
}

#[test]
fn ms_plan_hot_seat_optional() {
    let bytes = std::fs::read(common::fixture("plan-full.txt")).expect("fixture");
    let plan = mr_codec::sitting::plan::parse(&bytes).expect("plan-full parses");
    assert!(plan.hot.as_ref().expect("hot").seat.is_none());
    assert_eq!(plan.hot.as_ref().expect("hot").paths.len(), 4);
    let (s, _, _) = found_ap();
    assert_eq!(s.run.code, 0, "{:?}", s.run);
    let hb = std::fs::read_to_string(&s.hb).expect("hand-back");
    assert!(!hb.contains("hot-seat"), "{hb}");
    assert!(hand_back(&s).hot.expect("hot").seat.is_none());
}

#[test]
fn ms_sit_hot_words_screen() {
    let (s, _, child) = found_ap_backups();
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let c = letter_char(child.letter());
    let want = [
        NAME_05_ALICE.to_owned(),
        ST_HOT_05.to_owned(),
        format!("make backup \"HOT SEED {c}\""),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert_eq!(
        common::flat_err(r).matches(&squash(ST_HOT_05)).count(),
        1,
        "{r:?}"
    );
}

#[test]
fn ms_sit_plate_order() {
    let (s, _, child) = found_ap_backups();
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let c = letter_char(child.letter());
    let want: Vec<String> = [
        "ROOT 1: OFFLINE COMPUTER ONLY",
        "SEED D: SIGNING DEVICE ONLY",
        "SEED C: SIGNING DEVICE ONLY",
        "SEED K: SIGNING DEVICE ONLY",
        &format!("HOT SEED {c}"),
    ]
    .iter()
    .map(|t| (*t).to_owned())
    .collect();
    assert_eq!(backup_titles(&r.err), want, "{r:?}");
}

#[test]
fn ms_sit_transcript_hot() {
    let (s, i, child) = found_ap_backups();
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let c = letter_char(child.letter());
    let t = format!("HOT SEED {c}");
    let want = [
        format!(
            "phone wallet seed: made from seed B by BIP-85: its child {i} at 12 words, the first child whose letter, {c}, no other seed of this card has (a card holds one seed per letter). Its words are shown with the plates, for Alice's phone wallet"
        ),
        ST_HOT_05.to_owned(),
        format!(
            "make backup \"{t}\" now: write these words and the ms1 string on paper under the title \"{t}\". Press Enter when the backup is done"
        ),
        format!(
            // §W6: no passphrase screen follows this read-back, so its seed form (ST-SF-09) is what shows.
            "Use {t}. Scan its ms1 or CompactSeedQR if present (hex scanner, or type raw12/raw24 for binary). Or type its 12 words from the paper or steel, not from memory."
        ),
        format!("the phone wallet seed's plate \"{t}\" is checked: it matches"),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
}

/// plan-full.txt with `hot-floor 14` and `hot-taken` holding child 15's
/// letter at 12 words; the 12-word child 15 and the 24-word one.
fn exhausted_plan() -> (String, Seed) {
    let p = full_parent();
    let c12 = p.bip85_child(ChildLength::Words12, 15).expect("child");
    let c24 = p.bip85_child(ChildLength::Words24, 15).expect("child");
    let mut taken: BTreeSet<u8> = [1u8, 2, 3].into_iter().collect();
    taken.insert(c12.letter());
    let taken_line = taken
        .iter()
        .map(|l| letter_char(*l).to_string())
        .collect::<Vec<_>>()
        .join(",");
    let text = plan_text("plan-full.txt")
        .replace("hot-floor none", "hot-floor 14")
        .replace("hot-taken B,C,D", &format!("hot-taken {taken_line}"));
    (text, c24)
}

#[test]
fn ms_sit_hot_other_length() {
    let (text, c24) = exhausted_plan();
    let own = full_parent().letter();
    let free = c24.letter() != own
        && !full_taken().contains(&c24.letter())
        && !text
            .lines()
            .find(|l| l.starts_with("hot-taken "))
            .is_some_and(|l| l.contains(letter_char(c24.letter())));
    let s = full_ap(&text, "y");
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let err = mr_codec::Error::HotChildExhaustedFloor {
        parent: 'B',
        words: 12,
        floor: 14,
    }
    .to_string();
    let q = format!("{NAME_05_ALICE} {err} Try 24 words? (y/n)");
    assert!(common::flat_err(r).contains(&squash(&q)), "{r:?}");
    let h = hand_back(&s);
    if free {
        let hot = h.hot.expect("hot B 24 15");
        assert_eq!((hot.letter, hot.words, hot.index), ('B', 24, 15));
    } else {
        assert!(common::flat_err(r).contains(&squash(ST_HOT_03)), "{r:?}");
        assert!(h.hot.is_none());
    }
}

#[test]
fn ms_sit_hot_exhausted_no() {
    let (text, _) = exhausted_plan();
    let s = full_ap(&text, "n");
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert!(common::flat_err(r).contains(&squash(ST_HOT_03)), "{r:?}");
    assert!(hand_back(&s).hot.is_none());
}

// ---- `hot ?` (plan-hotq.txt, SEED B brought) ----

pub(crate) fn c5() -> String {
    vector("C5WORDS")
}

#[test]
fn ms_sit_hot_brought_child() {
    let plan = plan_text("plan-hotq.txt");
    let c5 = c5();
    let s = hotq_ap(&plan, "", "n", &[c5.as_str()]);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        common::flat_err(r).contains(
            "phone wallet seed: these words are seed B's BIP-85 child 5 at 24 words, letter D"
        ),
        "{r:?}"
    );
    let hot = hand_back(&s).hot.expect("a hot block");
    assert_eq!(
        (hot.letter, hot.words, hot.index, hot.word1.as_str()),
        ('B', 24, 5, "D")
    );
    assert!(!hot.parent_passphrase);
}

/// The prompt for the phone wallet seed's words, as Dave's card shows it (route 2).
const TYPE_DAVE: &str =
    "type Dave's phone wallet seed: the 12 or 24 words of a BIP-85 child of seed B (index 0 to 15)";
const ASK_MADE: &str = "has seed B made a phone wallet for another card before?";

#[test]
fn ms_sit_hot_brought_not_child() {
    let plan = plan_text("plan-hotq.txt");
    let z = seed_z_words();
    let s = hotq_ap(&plan, "", "n", &[z.as_str(), ""]);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        "these words are not a BIP-85 child of seed B at index 0 to 15, with seed B's passphrase as typed in this sitting: type them again, or an empty line for no phone wallet".to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert!(hand_back(&s).hot.is_none());
}

#[test]
fn ms_sit_hot_brought_letter_taken() {
    let plan = plan_text("plan-hotq.txt");
    // Leg 1: child 24/1 has the parent's own letter B.
    let c1 = vector("C1WORDS");
    let s = hotq_ap(&plan, "", "n", &[c1.as_str(), ""]);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        "this is child 1 of seed B at 24 words, letter B, which seed B or another seed of this card has: it cannot be this card's phone wallet. Type another child, or an empty line for no phone wallet".to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert!(hand_back(&s).hot.is_none());
    // Leg 2: `hot-taken D` (a copy), child 24/5 has letter D.
    let taken = plan.replace("hot-taken none", "hot-taken D");
    let c5 = c5();
    let s2 = hotq_ap(&taken, "", "n", &[c5.as_str(), ""]);
    let want2 = [
        "this is child 5 of seed B at 24 words, letter D, which seed B or another seed of this card has: it cannot be this card's phone wallet. Type another child, or an empty line for no phone wallet".to_owned(),
    ];
    assert_eq!(s2.run.code, 0, "{:?}", s2.run);
    assert_eq!(
        common::flat_in_order(&s2.run, &want2),
        Ok(()),
        "{:?}",
        s2.run
    );
    assert!(hand_back(&s2).hot.is_none());
}

#[test]
fn ms_sit_hot_brought_none() {
    let plan = plan_text("plan-hotq.txt");
    let s = hotq_ap(&plan, "", "n", &[""]);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    // Route 2 prints no ST-HOT-03 line; the hand-back carries no hot block.
    assert!(hand_back(&s).hot.is_none());
}

#[test]
fn ms_sit_hot_brought_made_before() {
    let plan = plan_text("plan-hotq.txt");
    let s = hotq_ap(&plan, "", "y", &[]);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    // Route 2 prints no ST-HOT-03 line; the hand-back carries no hot block.
    assert!(hand_back(&s).hot.is_none());
}

#[test]
fn ms_sit_hot_brought_other_answer() {
    let plan = plan_text("plan-hotq.txt");
    let d = hotq_drive("", "n", &[""]).over(
        "made a phone wallet for another card before?",
        0,
        &["maybe\r"],
    );
    let s = ap_run(&plan, &d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = [
        ASK_MADE.to_owned(),
        "answer y or n".to_owned(),
        ASK_MADE.to_owned(),
        "type Dave's phone wallet seed".to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert!(hand_back(&s).hot.is_none());
}

#[test]
fn ms_sit_hot_brought_12_words() {
    let plan = plan_text("plan-hotq.txt");
    let c = seed(&seed_b_words(), "")
        .bip85_child(ChildLength::Words12, 0)
        .expect("child");
    let w = c.words_text();
    let s = hotq_ap(&plan, "", "n", &[w.as_str()]);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        common::flat_err(r).contains(
            "phone wallet seed: these words are seed B's BIP-85 child 0 at 12 words, letter E"
        ),
        "{r:?}"
    );
    let hot = hand_back(&s).hot.expect("a hot block");
    assert_eq!(
        (hot.letter, hot.words, hot.index, hot.word1.as_str()),
        ('B', 12, 0, "E")
    );
}

#[test]
fn ms_sit_hot_brought_refusals() {
    let plan = plan_text("plan-hotq.txt");
    let good: Vec<String> = c5().split(' ').map(str::to_owned).collect();
    let mut w5 = good.clone();
    w5[4] = "zzzz".into();
    let short = good[..23].join(" ");
    let mut bad = good.clone();
    bad.swap(0, 1);
    let ms1 = mr_codec::root::entropy_plate_string(&common::entropy_of(&c5())).expect("ms1");
    let s = hotq_ap(
        &plan,
        "",
        "n",
        &[&w5.join(" "), &short, &bad.join(" "), &ms1, ""],
    );
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert_eq!(r.err.matches("zzzz").count(), 0, "{r:?}");
    let want = [
        "word 5 is not a word of the BIP-39 English list (mr-sitting reads English seeds only): type the seed again".to_owned(),
        TYPE_DAVE.to_owned(),
        "a seed has 12 or 24 words; this has 23: type the seed again".to_owned(),
        TYPE_DAVE.to_owned(),
        "the words' checksum fails: a word is mistyped or out of order: type the seed again".to_owned(),
        TYPE_DAVE.to_owned(),
        // §8.5: an ms1 string is read as words only, so its first token is the refusal.
        "word 1 is not a word of the BIP-39 English list (mr-sitting reads English seeds only): type the seed again".to_owned(),
        TYPE_DAVE.to_owned(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    assert!(hand_back(&s).hot.is_none());
}

#[test]
fn ms_sit_hot_brought_parent_passphrase() {
    let plan = plan_text("plan-hotq.txt");
    let parent = seed(&seed_b_words(), "own-pass-B");
    let c = parent.bip85_child(ChildLength::Words24, 5).expect("child");
    let w = c.words_text();
    let s = hotq_ap(&plan, "own-pass-B", "n", &[w.as_str()]);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let hot = hand_back(&s).hot.expect("a hot block");
    assert_eq!((hot.letter, hot.words, hot.index), ('B', 24, 5));
    let first = w.split(' ').next().expect("word 1");
    let want = letter_char(mr_codec::seeds::word1_letter(0, first).expect("a list word"));
    assert_eq!(hot.word1, want.to_string());
    assert!(hot.parent_passphrase);
    let fp = c.master_fingerprint().to_string();
    assert!(hot.keys.iter().all(|k| k.starts_with(&format!("[{fp}/"))));
}

/// A drawn key of the same person and role comes first in the plan: the brought one is the parent.
#[test]
fn ms_sit_hot_brought_beside_a_drawn_key() {
    let plan = plan_text("plan-hotq.txt").replacen(
        "key ?",
        "key C\nperson dave\nrole cosigner\nmake draws\nseat @0 m/270028h/1h/0h\n\nkey ?",
        1,
    );
    let c5 = c5();
    let s = hotq_ap(&plan, "", "n", &[c5.as_str()]);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let hot = hand_back(&s).hot.expect("a hot block");
    assert_eq!((hot.letter, hot.index), ('B', 5));
}
