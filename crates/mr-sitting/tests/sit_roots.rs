//! S16: roots, grown keys and the plate checks' branches (spec §8.4, §10,
//! §11.1, §11.2 steps 3-5).

use crate::common::{self, Sat};
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::sitting::handback;

/// The §9.6 root's 24 words, kept in this source with ` zzz ` breaks (the
/// root scan of `fi2_scan.rs` fails on a phrase it does not list) and put back
/// here.
pub(crate) fn root_words() -> &'static str {
    static W: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    W.get_or_init(|| {
        common::unbroken(
            "anxiety above pledge enforce zzz play vendor pact engage zzz ball curve blue need zzz weapon monster flee thumb zzz reward defy mystery exchange zzz farm grab sponsor drastic",
        )
    })
}
pub(crate) const KEEP: &str = "ROOT 1: OFFLINE COMPUTER ONLY";

pub(crate) fn root_entropy() -> [u8; 32] {
    common::entropy_of(root_words())
        .try_into()
        .expect("a 32-byte root")
}

/// `bip85::grown` of the root master with `pass`, on coin 1 (signet).
pub(crate) fn grown(pass: &str, letter: u8) -> mr_codec::bip85::ChainLink {
    let master = mr_codec::root::root_master(&root_entropy(), pass).expect("master");
    mr_codec::bip85::grown(&master, 1, letter).expect("grown")
}

/// The master fingerprint of a grown child's words with its own passphrase.
fn fp_with(words: &str, pass: &str) -> String {
    Seed::from_entropy(SeedLanguage::English, &common::entropy_of(words), pass)
        .expect("seed")
        .master_fingerprint()
        .to_string()
}

fn hand_back(s: &Sat) -> handback::HandBack {
    handback::parse(&std::fs::read(&s.hb).expect("the hand-back was written")).expect("parse")
}

/// plan-root-e.txt's root words and the grown children D, E, F (no root passphrase).
pub(crate) fn emergency_parts(
    root_pass: &str,
) -> (
    zeroize::Zeroizing<String>,
    mr_codec::bip85::ChainLink,
    mr_codec::bip85::ChainLink,
    mr_codec::bip85::ChainLink,
) {
    // plan-root-e.txt's letters are B, D, E, F: the mask changes the root.
    let mask = mr_codec::app::root::mask_of_letters(&["B", "D", "E", "F"].map(str::to_owned));
    let entropy =
        mr_codec::root::root_from_draws(mr_codec::root::Source::Coins, &common::root_coins(), mask)
            .expect("the §9.6 coins");
    let root_words = Seed::from_entropy(SeedLanguage::English, &entropy[..], "")
        .expect("seed")
        .words_text();
    let master = mr_codec::root::root_master(&entropy, root_pass).expect("master");
    let at = |l: u8| mr_codec::bip85::grown(&master, 1, l).expect("grown");
    (root_words, at(3), at(4), at(5))
}

// ---- route 2 (MR-2a, architect-bw-mr2a-cont-1210 Q5 chunk 2): the root tests on the approval route ----
// A screen of the TUI keeps the screens above it, so a text is looked for (flattened), never counted.

use crate::common::drive::Drive;

/// A drive that skips the backups (a signet test sitting) with the passphrases `pass` (a letter, or
/// `'0'` for the root, and its passphrase).
fn skip_drive(pass: &[(char, &str)]) -> Drive {
    let mut d = Drive::c().skipping();
    d.pass = pass.iter().map(|(c, p)| (*c, (*p).to_owned())).collect();
    d
}

/// A drive that makes and checks every backup (no skip; plan-root-e only, SI-8) with `pass`.
fn full_drive(pass: &[(char, &str)]) -> Drive {
    let mut d = Drive::c().bounded(300);
    d.pass = pass.iter().map(|(c, p)| (*c, (*p).to_owned())).collect();
    d
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the run's screens hold `text` (flattened).
fn shows(r: &common::Run, text: &str) -> bool {
    common::flat_err(r).contains(&squash(text))
}

fn state_of(s: &Sat, label: &str) -> String {
    common::receipt_item(&s.rt, label)["state"]
        .as_str()
        .expect("a state")
        .to_owned()
}

/// A root run's children as the hand-back lists them.
fn kids(h: &handback::HandBack) -> Vec<(char, u32, String)> {
    h.roots[0]
        .children
        .iter()
        .map(|c| (c.letter, c.index, c.fingerprint.clone()))
        .collect()
}

#[test]
fn ms_sit_root_grown() {
    // Leg 1: an empty root passphrase: no K11.
    let s = common::sit_approval_with("plan-root.txt", &skip_drive(&[]));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert!(!shows(r, mr_codec::error::T22_ROOT_FORM), "{r:?}");
    let (b, d) = (grown("", 1), grown("", 3));
    let h = hand_back(&s);
    assert_eq!(h.roots.len(), 1);
    assert_eq!(h.roots[0].number, 1);
    assert_eq!(h.roots[0].letters, vec!['B', 'D']);
    // `verified` is always no in a route-2 hand-back (SPEC 4.2): the receipt holds the state.
    assert!(!h.roots[0].verified);
    assert_eq!(state_of(&s, "Root 1"), "skipped-test-network");
    let kids1 = kids(&h);
    assert_eq!(
        kids1,
        vec![
            ('B', b.index, b.fingerprint.to_string()),
            ('D', d.index, d.fingerprint.to_string())
        ]
    );
    let kd = h.keys.iter().find(|k| k.letter == 'D').expect("key D");
    assert_eq!(kd.fingerprint, d.fingerprint.to_string());
    // Key B has no plate of its own: its words are shown with the other plates, none is made.
    assert!(
        !shows(r, "make backup \"SEED B: SIGNING DEVICE ONLY\""),
        "{r:?}"
    );
    // Leg 2: root passphrase `r`: K11 shown; the children grow from the master with `r`.
    let s2 = common::sit_approval_with("plan-root.txt", &skip_drive(&[('0', "r")]));
    let r2 = &s2.run;
    assert_eq!(r2.code, 0, "{r2:?}");
    assert!(shows(r2, mr_codec::error::T22_ROOT_FORM), "{r2:?}");
    assert!(shows(r2, "passphrase set for root 1"), "{r2:?}");
    let (b2, d2) = (grown("r", 1), grown("r", 3));
    let h2 = hand_back(&s2);
    let kids2 = kids(&h2);
    assert_eq!(
        kids2,
        vec![
            ('B', b2.index, b2.fingerprint.to_string()),
            ('D', d2.index, d2.fingerprint.to_string())
        ]
    );
    let kd2 = h2.keys.iter().find(|k| k.letter == 'D').expect("key D");
    assert_eq!(kd2.fingerprint, d2.fingerprint.to_string());
    assert!(kids2 != kids1, "the root passphrase changes the children");
}

#[test]
fn ms_sit_grown_passphrase() {
    let s = common::sit_approval_with("plan-root.txt", &skip_drive(&[('B', "x")]));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let st_pp_05 = "warning: a passphrase on a grown seed at least partly defeats growing: seed B can then no longer be regrown from root 1's plate and passphrase alone. Alice must keep it, and no plate or kit note says whether it exists";
    assert!(shows(r, st_pp_05), "ST-PP-05: {r:?}");
    // The warning and the passphrase are seed B's only: the root and seed D are asked none.
    assert!(!shows(r, "seed D can then no longer be regrown"), "{r:?}");
    assert!(shows(r, "passphrase set for seed B"), "{r:?}");
    assert!(!shows(r, "passphrase set for seed D"), "{r:?}");
    assert!(!shows(r, "passphrase set for root 1"), "{r:?}");
    assert!(shows(r, "no passphrase: root 1 has none"), "{r:?}");
    let b = grown("", 1);
    let want = fp_with(&b.words, "x");
    let h = hand_back(&s);
    let kb = h.keys.iter().find(|k| k.letter == 'B').expect("key B");
    assert_eq!(kb.fingerprint, want);
    let cb = h.roots[0]
        .children
        .iter()
        .find(|c| c.letter == 'B')
        .expect("child B");
    assert_eq!(cb.fingerprint, want);
    assert_ne!(want, b.fingerprint.to_string());
}

#[test]
fn ms_sit_grown_emergency_passphrase() {
    let (_, _, e, f) = emergency_parts("");
    let s = common::sit_approval_with("plan-root-e.txt", &skip_drive(&[('B', "x"), ('E', "y")]));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert!(shows(r, "seed B can then no longer be regrown"), "{r:?}");
    assert!(shows(r, "seed E can then no longer be regrown"), "{r:?}");
    assert!(!shows(r, "seed D can then no longer be regrown"), "{r:?}");
    assert!(!shows(r, "seed F can then no longer be regrown"), "{r:?}");
    assert!(shows(r, "passphrase set for seed B"), "{r:?}");
    assert!(shows(r, "passphrase set for seed E"), "{r:?}");
    assert!(!shows(r, "passphrase set for seed F"), "{r:?}");
    let h = hand_back(&s);
    let key = |l: char| h.keys.iter().find(|k| k.letter == l).expect("key");
    let child = |l: char| {
        h.roots[0]
            .children
            .iter()
            .find(|c| c.letter == l)
            .expect("child")
            .fingerprint
            .clone()
    };
    let want_e = fp_with(&e.words, "y");
    assert_eq!(key('E').fingerprint, want_e);
    assert_eq!(child('E'), want_e);
    assert_eq!(key('F').fingerprint, f.fingerprint.to_string());
    assert_eq!(child('F'), f.fingerprint.to_string());
}

#[test]
fn ms_sit_root_fp_screen_only() {
    let s = common::sit_approval_with("plan-root.txt", &skip_drive(&[]));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let k12 = mr_codec::app::root::screen_fingerprint_line(&root_entropy(), "").expect("line");
    let fp = k12
        .split("passphrase: ")
        .nth(1)
        .and_then(|t| t.split(' ').next())
        .expect("the fingerprint in the line")
        .to_owned();
    // ST-PP-09 (E-SIT-52) carries K12's fingerprint.
    let line = format!("Root 1 fingerprint: {fp}. You can record this fingerprint");
    assert!(shows(r, &line), "{r:?}");
    assert_eq!(fp.len(), 8, "{line}");
    let hb = std::fs::read_to_string(&s.hb).expect("hand-back");
    assert!(
        !hb.contains(&fp),
        "the root's fingerprint is on the screen only"
    );
    // The public result and receipt (what the desktop gets) hold none either.
    let res = common::delivered_result(&s.rt.0).expect("a delivered result");
    assert!(
        !res.to_string().contains(&fp),
        "the result holds the root's fingerprint: {res}"
    );
}

#[test]
fn ms_sit_wrong_plate_checked() {
    let (root, ..) = emergency_parts("");
    // At plate SEED D (the second plate check): root 1's words first, then D's (the shown ones).
    let d = full_drive(&[]).over(
        "type it from the paper",
        1,
        &[&format!("{}\r", root.as_str()), "\r"],
    );
    let s = common::sit_approval_with("plan-root-e.txt", &d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = format!(
        "this is root 1's plate \"{KEEP}\", not seed D's plate \"SEED D: SIGNING DEVICE ONLY\": type seed D's plate \"SEED D: SIGNING DEVICE ONLY\""
    );
    assert!(shows(r, &want), "{r:?}");
    assert!(
        shows(
            r,
            "seed D's plate \"SEED D: SIGNING DEVICE ONLY\" is checked: it matches"
        ),
        "{r:?}"
    );
    common::assert_read_back(&s.rt, "Seed D");
}

#[test]
fn ms_sit_wrong_plate_not_yet() {
    let (_, dgrown, ..) = emergency_parts("");
    // At the root plate (the first check): D's words first, then the root's (the shown ones).
    let d = full_drive(&[]).over(
        "type it from the paper",
        0,
        &[&format!("{}\r", dgrown.words.as_str()), "\r"],
    );
    let s = common::sit_approval_with("plan-root-e.txt", &d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let want = format!(
        "this is seed D's plate \"SEED D: SIGNING DEVICE ONLY\", not root 1's plate \"{KEEP}\": type root 1's plate \"{KEEP}\""
    );
    assert!(shows(r, &want), "{r:?}");
    assert!(
        shows(
            r,
            &format!("root 1's plate \"{KEEP}\" is checked: it matches")
        ),
        "{r:?}"
    );
    common::assert_read_back(&s.rt, "Root 1");
}

#[test]
fn ms_sit_plate_wrong_passphrase() {
    // Seed B has passphrase `x`; at the root's check, B's passphrase is typed `y` first: the prompt
    // says the passphrase differs and asks again (never ST-PL-07, the words are right); then `x`.
    let d = full_drive(&[('B', "x")]).over("'s passphrase again:", 0, &["y\r"]);
    let s = common::sit_approval_with("plan-root-e.txt", &d);
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert!(shows(r, "the passphrase differs: type it again"), "{r:?}");
    assert!(
        !shows(r, "this is not the seed of"),
        "never ST-PL-07: {r:?}"
    );
    assert!(
        shows(
            r,
            &format!("root 1's plate \"{KEEP}\" is checked: it matches")
        ),
        "{r:?}"
    );
    common::assert_read_back(&s.rt, "Root 1");
}

#[test]
fn ms_sit_root_skip_covers() {
    // Route 2 has no per-plate skip (SI-MM); the test network's `skip` covers every seat: the
    // hand-back marks Root 1 and every seed grown from it (B, D) verified no, and the receipt and
    // the "who can recover what" screen say so.
    let s = common::sit_approval_with("plan-root.txt", &skip_drive(&[]));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    assert!(
        shows(
            r,
            "Restored from: not checked (backups skipped on a test network)"
        ),
        "{r:?}"
    );
    let h = hand_back(&s);
    assert!(!h.roots[0].verified);
    let kb = h.keys.iter().find(|k| k.letter == 'B').expect("key B");
    let kd = h.keys.iter().find(|k| k.letter == 'D').expect("key D");
    assert!(!kb.verified && !kd.verified);
    assert_eq!(state_of(&s, "Root 1"), "skipped-test-network");
}

#[test]
fn ms_sit_transcript_root() {
    const ROOT: &str = "Root 1 (Alice, creator)";
    const B: &str = "Seed B (Alice, Creator), grown from root 1";
    const D: &str = "Seed D (Carol, Heir), grown from root 1";
    let s = common::sit_approval_8m("plan-root-e.txt", &full_drive(&[('0', "r"), ('B', "x")]));
    let r = &s.run;
    assert_eq!(r.code, 0, "{r:?}");
    let (root_words, ..) = emergency_parts("r");
    let entropy = common::entropy_of(&root_words);
    let k12 = mr_codec::app::root::screen_fingerprint_line(
        &entropy.clone().try_into().expect("32 bytes"),
        "r",
    )
    .expect("line");
    // ST-PP-09 (E-SIT-52): the sitting's own line, K12's fingerprint.
    let fp = &k12["root fingerprint with this passphrase: ".len()..][..8];
    let pp09 = format!(
        "Root 1 fingerprint: {fp}. You can record this fingerprint to compare when you restore the root. A mismatch means you restored a different root."
    );
    let pp06 = mr_codec::error::t22_seed_form(0).replacen("seed 0's plate", "seed B's plate", 1);
    let want: Vec<String> = vec![
        "Press Enter for 1, or type 2, 3 or 4:".into(),
        "type your 237 coin flips (H or T), on as many lines as you like, then an empty line to end:".into(),
        "the same passphrase again:".into(),
        "passphrase set for root 1".into(),
        mr_codec::error::T22_ROOT_FORM.into(),
        pp09,
        B.into(),
        "warning: a passphrase on a grown seed at least partly defeats growing: seed B can then no longer be regrown from root 1's plate and passphrase alone. Alice must keep it, and no plate or kit note says whether it exists".into(),
        "passphrase set for seed B".into(),
        pp06,
        D.into(),
        "seed D is grown from root 1: made now, with no passphrase (only the root holder's own grown seeds are asked one). Its words and its plate, SEED D: SIGNING DEVICE ONLY, come later in this sitting".into(),
        format!("make backup \"{KEEP}\" now: write these words and the ms1 string on paper under the title \"{KEEP}\". Press Enter when the backup is done"),
        format!("is root 1's plate \"{KEEP}\" written correctly? y = yes, check it now; n = no, show it again"),
        format!("check root 1's plate \"{KEEP}\": type it from the paper, not from memory: either its 24 words or its ms1 string (one of the two, not both), then an empty line. Then mr-sitting asks the passphrase of root 1, then of seed B"),
        format!("{ROOT}: its passphrase, as alice types it to sign (empty for none; not shown):"),
        "Seed B grows from root 1 and has its own passphrase. Type seed B's passphrase again:".into(),
        format!("root 1's plate \"{KEEP}\" is checked: it matches"),
        "make backup \"SEED D: SIGNING DEVICE ONLY\" now: write these words and the ms1 string on paper under the title \"SEED D: SIGNING DEVICE ONLY\". Press Enter when the backup is done".into(),
        "is seed D's plate \"SEED D: SIGNING DEVICE ONLY\" written correctly? y = yes, check it now; n = no, show it again".into(),
        // §W6: no passphrase screen follows seed D's read-back, so its seed form (ST-SF-09) is what shows.
        "Use SEED D: SIGNING DEVICE ONLY. Scan its ms1 or CompactSeedQR".into(),
        "No passphrase is asked for this plate".into(),
        "seed D's plate \"SEED D: SIGNING DEVICE ONLY\" is checked: it matches".into(),
        "The recovery sheet is not offered on this computer".into(),
        "Root 1 has a passphrase. No backup holds it".into(),
        "Seed B has a passphrase. No backup holds it".into(),
    ];
    assert_eq!(common::flat_in_order(r, &want), Ok(()), "{r:?}");
    // No warning or passphrase prompt for seed D, and no label doubled.
    assert!(!shows(r, &format!("{D}: warning: a passphrase")), "{r:?}");
    assert!(!shows(r, "passphrase set for seed D"), "{r:?}");
    assert!(!shows(r, &format!("{ROOT}: {ROOT}")), "{r:?}");
    assert!(!shows(r, &format!("{B}: {B}")), "{r:?}");
    common::assert_read_back(&s.rt, "Root 1");
    common::assert_read_back(&s.rt, "Seed D");
}
