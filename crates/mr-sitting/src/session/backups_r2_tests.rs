//! MR-1 group D rows: the approval `-3` route's backups (SI-7 to SI-BAG, SI-WORDS), driven in
//! process with a scripted `Ui` (the plan names `steel_tests.rs`, `plates.rs`, `bk.rs`, `steps.rs`
//! for these rows; they share this harness instead, builder pick 1).

use super::*;
use std::collections::VecDeque;

const MR1: &str = "mr1pqqqqqqqqqqqqq";
const MK1: &str = "mk1qqqqqqqqqqqqqq";
const MK1_EXTRA: &str = "mk1ppppppppppppp";
const FORM_Q: &str = "Paper or steel? Press Enter for paper, or type steel or both:";
const FORM_AGAIN: &str = "Press Enter for paper, or type steel or both.";
const MENU_F: &str =
    "type it again (a), make it again (e), make it on steel instead (f), or stop the sitting (q)?";
const MENU_NO_F: &str = "type it again (a), make it again (e), or stop the sitting (q)?";
const STOP_Q: &str = "Stop the sitting? Nothing is delivered, and no seed made here is ever used. Type stop, or press Enter.";

/// A `Ui` that answers from a script, then the end of input.
struct Say(Vec<String>, VecDeque<String>);

impl crate::net::Ui for Say {
    fn say(&mut self, text: &str) {
        self.0.push(text.to_owned());
    }
    fn ask(&mut self) -> Option<String> {
        self.1.pop_front()
    }
}

fn say(answers: &[&str]) -> Say {
    Say(
        Vec::new(),
        answers.iter().map(|a| (*a).to_owned()).collect(),
    )
}

fn plan_c() -> &'static Plan {
    let bytes =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-c.txt"))
            .expect("plan-c.txt");
    Box::leak(Box::new(
        mr_codec::sitting::plan::parse(&bytes).expect("parse"),
    ))
}

fn inputs(plan: &'static Plan) -> Inputs<'static> {
    Inputs {
        plan,
        plan_sha256: String::new(),
        hand_back: Path::new("/nonexistent/hb"),
        networked: false,
        retest: None,
        network: plan.network.clone(),
        runtime: None,
        closing_in: None,
        closing_out: None,
        rng: os_rng,
        start_warnings: &[],
        locked: true,
        swaps: Path::new("/proc/swaps"),
        rename: &os_rename,
        hold: None,
    }
}

/// An approval `-3` session of plan-c with the finalizer's `holders` (kit, role) and `labels`.
/// The approval is a D28 Refugium Wallet's (BW 4.1 `receipt_states`).
fn session<'a>(ui: &'a mut Say, holders: &[(&str, &str)]) -> Session<'static, 'a> {
    let mut s = Session::new(inputs(plan_c()), ui);
    s.offline = Some(crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet",
            "receipt_states":["verified","printed-not-read-back","skipped-test-network"]}),
        PathBuf::from("/nonexistent/mr-finalize-sitting"),
    ));
    let rows: Vec<(&str, &str, Vec<String>, Vec<String>)> = holders
        .iter()
        .map(|(n, r)| (*n, *r, Vec::new(), Vec::new()))
        .collect();
    s.finalized = Some(serde_json::json!({
        "holders": serde_json::to_string(&("b", rows)).expect("json"),
    }));
    s
}

/// A drawn seed `letter` of `fill` entropy with the keys the plan's key 0 makes of it.
fn seed(s: &Session, letter: char, fill: u8) -> Made {
    let mut m = Made {
        key_ix: 0,
        brought: false,
        letter,
        person: "Bob".to_owned(),
        role: "cosigner".to_owned(),
        name: format!("Seed {letter}"),
        entropy: Zeroizing::new(vec![fill; 32]),
        pass: Zeroizing::new(String::new()),
        fingerprint: String::new(),
        records: Vec::new(),
        kind: Kind::Own,
        asks: false,
        rolls: None,
    };
    let (fp, records) = s.keys_of(&m.entropy, "", &s.inp.plan.keys[0]);
    m.fingerprint = fp;
    m.records = records;
    m
}

fn ms1(fill: u8) -> String {
    mr_codec::root::entropy_plate_string(&[fill; 32]).expect("an entropy plate string")
}

fn item(kit: &str, label: &str, value: &str) -> (String, String, String) {
    (kit.to_owned(), label.to_owned(), value.to_owned())
}

fn inventory(items: Vec<(String, String, String)>) -> backups::Inventory {
    ("binding".to_owned(), items, Vec::new())
}

/// The inventory of kit Bob: seed C, its card part and a key plate part.
fn bob() -> backups::Inventory {
    inventory(vec![
        item("Bob", "Seed C", "seed C"),
        item("Bob", "Refugium card (mr1) part 1 of 1", MR1),
        item("Bob", "Key plate (mk1) seat 1 part 1 of 1", MK1),
    ])
}

/// The answers of one paper secret copy read back at once: Enter, `y`, the ms1 line, its end.
fn paper_secret(fill: u8) -> Vec<String> {
    vec!["".into(), "y".into(), ms1(fill), "".into()]
}

fn count(said: &[String], needle: &str) -> usize {
    said.iter().filter(|l| l.contains(needle)).count()
}

fn at(said: &[String], needle: &str) -> usize {
    said.iter()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("`{needle}` was never said: {said:#?}"))
}

/// Pm12 (SI-7a): the heading text with `<n>` = the inventory's items, one line per item in
/// inventory order; no label or md1 item is listed. Line mode prints no page, so no skip is named.
#[test]
fn ms_backup_list_text_count_and_order() {
    let mut ui = say(&[]);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    s.made = vec![seed(&s, 'C', 0x22)];
    assert!(s.backups_r2(bob()).is_err(), "the end of input is a stop");
    drop(s);
    let said = ui.0.join("\n");
    assert!(
        said.contains("This wallet needs 3 backups, listed by kit. Make each one now, on paper or steel, and read it back here. Refugium Wallet receives the wallet only when every backup has been read back. A photo can be an extra copy, never the only one."),
        "{said}"
    );
    let a = said.find("Bob · Seed C").expect("the seed line");
    let b = said
        .find("Bob · Refugium card (mr1) part 1 of 1")
        .expect("card");
    let c = said
        .find("Bob · Key plate (mk1) seat 1 part 1 of 1")
        .expect("plate");
    assert!(a < b && b < c, "inventory order: {said}");
    assert!(
        !said.contains("label plate") || said.find("label plate") > Some(c),
        "no label or md1 line in the list"
    );
}

/// R43 (SI-7b): Enter at either question is `n`; other input repeats the question.
#[test]
fn ms_optional_items_enter_means_no() {
    let mut ui = say(&["", "x", "", "stop-here"]);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    let root = Made {
        kind: Kind::Root {
            number: 1,
            children: Vec::new(),
        },
        ..seed(&s, 'C', 0x55)
    };
    s.made = vec![root];
    s.labels = serde_json::json!([{"root": 1, "strings": ["LABELONE"]}]);
    let _ = s.backups_r2(inventory(vec![item(
        "Bob",
        "Refugium card (mr1) part 1 of 1",
        MR1,
    )]));
    let items: Vec<String> = s.r2_items.iter().map(|i| i.label.clone()).collect();
    drop(s);
    let root_q = "Make root 1's label plate? It is public, but it tells a finder that root 1's plate is a seed-set root, and anyone holding both that plate and the label can test a guessed passphrase offline and learn whether the root has one. Without it, the root plate does not say what it is. (y/n, Enter = n)";
    let md1_q = "Also make the (0, 0) md1 card? It is public and optional, and describes only part of the first refuge; every kit's Refugium card (mr1) already restores the whole wallet. (y/n, Enter = n)";
    assert_eq!(count(&ui.0, root_q), 1, "{:#?}", ui.0);
    assert_eq!(count(&ui.0, md1_q), 2, "other input repeats: {:#?}", ui.0);
    assert!(
        at(&ui.0, root_q) < at(&ui.0, md1_q)
            && at(&ui.0, md1_q) < at(&ui.0, "The public cards and key plates"),
        "{:#?}",
        ui.0
    );
    assert_eq!(
        items,
        ["Refugium card (mr1) part 1 of 1"],
        "Enter took no item"
    );
}

/// R45 (SI-7b, 4.3): `y` adds root 1's label plate with the strings of `labels`; they are shown,
/// read back, and the item (kind "label") has a paper copy.
#[test]
fn ms_label_plate_from_finalizer_labels() {
    // The root question `y`, the md1 question, the one public form question, then the card's
    // copy (shown, typed) and the label plate's (shown, typed).
    let mut ui = say(&["y", "", "", "", MR1, "", "LABEL-one LABEL-two"]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    let root = Made {
        kind: Kind::Root {
            number: 1,
            children: Vec::new(),
        },
        ..seed(&s, 'C', 0x55)
    };
    s.made = vec![root];
    s.labels = serde_json::json!([{"root": 1, "strings": ["LABEL-one", "LABEL-two"]}]);
    let r = s.backups_r2(inventory(vec![item(
        "Bob",
        "Refugium card (mr1) part 1 of 1",
        MR1,
    )]));
    let got: Vec<(String, &'static str, Vec<&'static str>)> = s
        .r2_items
        .iter()
        .map(|i| (i.label.clone(), i.kind, i.copies.clone()))
        .collect();
    drop(s);
    assert!(r.is_ok(), "{:#?}", ui.0);
    assert!(
        count(&ui.0, "LABEL-one") >= 1,
        "the strings of `labels` are shown"
    );
    let label = got.iter().find(|g| g.1 == "label").expect("a label item");
    assert_eq!(label.0, "Root 1 label plate");
    assert_eq!(label.2, ["paper"], "read back from `labels`: {got:?}");
}

/// R46 (SI-7c): one question for every public item with `<m>` = their count; each extra mk1
/// plate's storage line is printed; no "Write this payload now?" line.
#[test]
fn ms_public_items_one_form_question() {
    let mut ui = say(&["", ""]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    let mut c = seed(&s, 'C', 0x22);
    c.records = vec![Record {
        seat: 1,
        fingerprint: "00000000".into(),
        path: "p".into(),
        xpub: "x".into(),
    }];
    let mut k = seed(&s, 'K', 0x23);
    k.records = vec![Record {
        seat: 2,
        fingerprint: "00000001".into(),
        path: "p".into(),
        xpub: "x".into(),
    }];
    s.made = vec![c, k];
    let _ = s.backups_r2(inventory(vec![
        item("Bob", "Refugium card (mr1) part 1 of 1", MR1),
        item("Bob", "Key plate (mk1) seat 1 part 1 of 1", MK1),
        item(
            "Extra plates",
            "Key plate (mk1) seat 1 part 1 of 1",
            MK1_EXTRA,
        ),
    ]));
    drop(s);
    let batch = format!("The public cards and key plates (3 items, every kit): {FORM_Q}");
    assert_eq!(
        count(&ui.0, "The public cards and key plates"),
        1,
        "{:#?}",
        ui.0
    );
    assert!(count(&ui.0, &batch) == 1, "{:#?}", ui.0);
    assert_eq!(
        count(&ui.0, "Backup "),
        0,
        "no secret item, no per-item question"
    );
    assert_eq!(count(&ui.0, "Write this payload now?"), 0);
    let extra = "Extra key plate Key plate (mk1) seat 1 part 1 of 1: store it with seed K's plate, never with its own seed's.";
    assert!(count(&ui.0, extra) >= 1, "{:#?}", ui.0);
    assert!(
        at(&ui.0, extra) < at(&ui.0, &batch),
        "before the batch question"
    );
}

/// Pm13 (SI-7c, DS-7): one question per secret item, Enter = paper, junk repeats.
#[test]
fn ms_form_question_per_secret_item() {
    let mut answers: Vec<String> = vec!["junk".into(), "".into(), "".into(), "".into()];
    answers.extend(paper_secret(0x22));
    answers.extend(paper_secret(0x23));
    let a: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut ui = say(&a);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    s.made = vec![seed(&s, 'C', 0x22), seed(&s, 'D', 0x23)];
    let _ = s.backups_r2(inventory(vec![
        item("Bob", "Seed C", "seed C"),
        item("Bob", "Seed D", "seed D"),
    ]));
    let copies: Vec<Vec<&str>> = s.r2_items.iter().map(|i| i.copies.clone()).collect();
    drop(s);
    assert!(
        count(&ui.0, &format!("Backup 1 of 2: Seed C, for Bob. {FORM_Q}")) == 1
            && count(&ui.0, &format!("Backup 2 of 2: Seed D, for Bob. {FORM_Q}")) == 1,
        "{:#?}",
        ui.0
    );
    assert_eq!(count(&ui.0, FORM_AGAIN), 1, "junk repeats once");
    assert_eq!(copies, [vec!["paper"], vec!["paper"]]);
}

/// Pm14 (SI-7d): each paper copy is shown, then read back at once; the verb is "written".
#[test]
fn ms_paper_backup_shown_then_read_back_at_once() {
    let mut answers: Vec<String> = vec!["".into(), "".into(), "".into(), "".into()];
    answers.extend(paper_secret(0x22));
    answers.extend(paper_secret(0x23));
    let a: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut ui = say(&a);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    s.made = vec![seed(&s, 'C', 0x22), seed(&s, 'D', 0x23)];
    let _ = s.backups_r2(inventory(vec![
        item("Bob", "Seed C", "seed C"),
        item("Bob", "Seed D", "seed D"),
    ]));
    drop(s);
    let said = &ui.0;
    assert!(
        count(said, "Press Enter when the backup is done") >= 2,
        "{said:#?}"
    );
    let first_ok = at(said, "is checked: it matches");
    let second_show = said
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("make backup"))
        .nth(1)
        .map(|(i, _)| i)
        .expect("a second show");
    assert!(
        first_ok < second_show,
        "the first copy is read back before the second is shown"
    );
    assert!(
        said.iter()
            .any(|l| l.contains("written correctly? y = yes, check it now; n = no, show it again")),
        "{said:#?}"
    );
    assert!(
        !said.join("\n").contains("engrave"),
        "no engraving verb on paper"
    );
}

/// Pm15 (SI-7e): steel copies come after every paper copy; each is read back as it is cut.
#[test]
fn ms_steel_copies_after_paper_each_read_back() {
    let out = steel_run(&["both"], true, "");
    let said = out.said;
    let paper = at(&said, "is checked: it matches");
    let steel = at(&said, "steel plates: the SeedHammer can cut");
    assert!(paper < steel, "paper first: {said:#?}");
    assert!(
        count(&said, "on steel is checked: it matches") >= 1,
        "{said:#?}"
    );
    assert_eq!(out.copies[0], ["paper", "steel"]);
}

/// R11 (SI-SF): a failed SeedHammer write shows the text; `f` makes the payload's items on paper.
#[test]
fn ms_steel_write_failed_offers_paper() {
    let out = steel_run(&["steel"], false, "f");
    let said = out.said;
    assert!(
        said.iter().any(
            |l| l.contains("The SeedHammer write or its readback failed: ")
                && l.contains(
                    " are not made. Type a to try again, or f to make them on paper instead:"
                )
        ),
        "{said:#?}"
    );
    assert_eq!(out.copies[0], ["paper"], "{said:#?}");
}

/// R8 (SI-MM): `f` on a steel copy makes it on paper at once; the copy form is paper.
#[test]
fn ms_readback_switch_form_to_paper() {
    let out = steel_run(&["steel"], true, "steel-mismatch-f");
    assert!(
        out.said
            .iter()
            .any(|l| l.contains("make it on paper instead (f)")),
        "{:#?}",
        out.said
    );
    assert_eq!(out.copies[0], ["paper"], "{:#?}", out.said);
    // E-SIT-87: the plates cut before `f` are to be destroyed, once the paper copy is checked.
    let paper = at(&out.said, "is checked: it matches");
    let destroy = at(
        &out.said,
        "has no steel copy. Now destroy every steel plate cut for it in this sitting (grind or cut through every character), and no plate of another seed or another sitting.",
    );
    assert!(paper < destroy, "{:#?}", out.said);
}

/// R8b (SI-MM): `f` on a paper copy of a secret item queues it for SI-7e; the paper list goes on;
/// no `f` on the paper copy of a form-both item.
#[test]
fn ms_readback_switch_paper_to_steel_queues() {
    let mut answers: Vec<String> = vec!["".into(), "".into(), "".into()];
    answers.extend(["".into(), "y".into(), ms1(0x99), "".into(), "f".into()]);
    answers.extend(paper_secret(0x23));
    let a: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut ui = say(&a);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    s.made = vec![seed(&s, 'C', 0x22), seed(&s, 'D', 0x23)];
    let _ = s.backups_r2(inventory(vec![
        item("Bob", "Seed C", "seed C"),
        item("Bob", "Seed D", "seed D"),
    ]));
    let queued = s.r2_steel.len();
    drop(s);
    assert!(count(&ui.0, MENU_F) >= 1, "{:#?}", ui.0);
    assert_eq!(queued, 1, "seed C is queued for steel: {:#?}", ui.0);
    assert!(
        count(&ui.0, "make backup") >= 2,
        "the paper list went on with seed D: {:#?}",
        ui.0
    );
    // A form-both item's paper copy has no `f`.
    let mut answers: Vec<String> = vec!["both".into(), "".into()];
    answers.extend([
        "".into(),
        "y".into(),
        ms1(0x99),
        "".into(),
        "q".into(),
        "stop".into(),
    ]);
    let a: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut ui = say(&a);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    s.made = vec![seed(&s, 'C', 0x22)];
    let _ = s.backups_r2(inventory(vec![item("Bob", "Seed C", "seed C")]));
    drop(s);
    assert!(
        count(&ui.0, MENU_NO_F) >= 1 && count(&ui.0, MENU_F) == 0,
        "{:#?}",
        ui.0
    );
}

/// A failed SI-6 must retain stage B until the actual wipe result is known.
#[test]
fn ms_r2_wallet_check_failure_uses_stage_b_report() {
    let mut ui = say(&[]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    s.inp.closing_in = Some(Path::new("/nonexistent/in"));
    s.inp.closing_out = Some(Path::new("/nonexistent/out"));
    // No hand-back means run_closing returns false before any file operations.
    assert!(s.wallet_check_r2().is_err());
    assert_eq!(s.ended, Some(mr_cli::exit_codes::INVALID));
    assert!(matches!(
        s.report.take(),
        Some(Report::R2Stop(wipe::Stage::B, _))
    ));
}

/// An unreadable kit inventory stops with stage B's report, so the stop text says whether the wipe completed.
#[test]
fn ms_r2_kit_inventory_unreadable_uses_stage_b_report() {
    let mut ui = say(&[]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    // No checked closing input (passed_i8) means kit_inventory() is None.
    assert!(s.kit_inventory_r2().is_err());
    assert_eq!(s.ended, Some(mr_cli::exit_codes::INVALID));
    assert!(matches!(
        s.report.take(),
        Some(Report::R2Stop(wipe::Stage::B, _))
    ));
}

/// R9 (SI-MM): `q` then `stop` ends with SI-STOP-B and exit 130.
#[test]
fn ms_readback_q_stop_ends_with_stop_b() {
    let mut ui = say(&["", "", "", "", "y", &ms1(0x99), "", "q", "stop"]);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    s.made = vec![seed(&s, 'C', 0x22)];
    let r = s.backups_r2(inventory(vec![item("Bob", "Seed C", "seed C")]));
    assert!(r.is_err());
    let code = s.stopped();
    let report = match s.report.take() {
        Some(Report::R2Stop(wipe::Stage::B, device)) => {
            wipe::si_stop(wipe::Stage::B, true, &device)
        }
        _ => panic!("no SI-STOP-B report"),
    };
    drop(s);
    assert_eq!(code, 130);
    assert!(report.starts_with(wipe::SI_STOP_B), "{report}");
    assert!(count(&ui.0, STOP_Q) == 1, "{:#?}", ui.0);
}

/// Pm29 (SI-MM): `e` shows the item again; Enter at the stop confirmation goes back to the menu.
#[test]
fn ms_readback_menu_a_e_and_q_back() {
    let mut answers: Vec<String> = vec!["".into(), "".into(), "".into()];
    // The first reading is wrong: `e` shows it again, the second reading is right.
    answers.extend(["".into(), "y".into(), ms1(0x99), "".into(), "e".into()]);
    // Shown again; a wrong reading; `q`, Enter goes back to the menu; `a` types it again, right.
    answers.extend([
        "".into(),
        "y".into(),
        ms1(0x98),
        "".into(),
        "q".into(),
        "".into(),
        "a".into(),
    ]);
    answers.extend([ms1(0x22), "".into()]);
    let a: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut ui = say(&a);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    s.made = vec![seed(&s, 'C', 0x22)];
    let _ = s.backups_r2(inventory(vec![item("Bob", "Seed C", "seed C")]));
    let copies = s.r2_items[0].copies.clone();
    drop(s);
    assert!(
        count(&ui.0, "make backup") >= 2,
        "`e` shows it again: {:#?}",
        ui.0
    );
    assert_eq!(count(&ui.0, STOP_Q), 1);
    assert!(
        count(&ui.0, MENU_F) >= 3,
        "the menu came back after Enter: {:#?}",
        ui.0
    );
    assert_eq!(copies, ["paper"], "{:#?}", ui.0);
}

/// R7 (SI-MM): the menu has no skip; `s` repeats it; a public item's menu has no `f`.
#[test]
fn ms_readback_menu_has_no_skip() {
    let mut ui = say(&["", "", "", "", "y", &ms1(0x99), "", "s", "q", "stop"]);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    s.made = vec![seed(&s, 'C', 0x22)];
    let _ = s.backups_r2(inventory(vec![item("Bob", "Seed C", "seed C")]));
    drop(s);
    assert_eq!(count(&ui.0, MENU_F), 2, "`s` repeats the menu: {:#?}", ui.0);
    assert!(!ui.0.join("\n").contains("skip this check"), "{:#?}", ui.0);
    let mut ui = say(&["", "", "", "", "wrong-record", "q", "stop"]);
    let mut s = session(&mut ui, &[("Bob", "cosigner")]);
    s.made = vec![seed(&s, 'C', 0x22)];
    let _ = s.backups_r2(inventory(vec![item(
        "Bob",
        "Refugium card (mr1) part 1 of 1",
        MR1,
    )]));
    drop(s);
    assert!(
        count(&ui.0, MENU_NO_F) >= 1 && count(&ui.0, MENU_F) == 0,
        "{:#?}",
        ui.0
    );
}

/// A root (letter C's entropy 0x55) and its grown seed B with passphrase `hunter2`.
fn root_and_grown() -> Vec<Made> {
    let mut ui = say(&[]);
    let s = session(&mut ui, &[("Bob", "creator")]);
    let root_entropy = vec![0x55u8; 32];
    let (ent, index) = s.regrow(&root_entropy, "", 'B');
    let mut root = seed(&s, 'C', 0x55);
    root.kind = Kind::Root {
        number: 1,
        children: vec![1],
    };
    root.name = "Root 1".to_owned();
    root.fingerprint = Seed::from_entropy(SeedLanguage::English, &root_entropy, "")
        .expect("seed")
        .master_fingerprint()
        .to_string();
    let mut child = seed(&s, 'B', 0);
    child.entropy = ent.clone();
    child.pass = Zeroizing::new("hunter2".to_owned());
    child.asks = true;
    child.kind = Kind::Grown { root: 0, index };
    let (fp, records) = s.keys_of(&ent, "hunter2", &s.inp.plan.keys[0]);
    child.fingerprint = fp;
    child.records = records;
    vec![root, child]
}

/// Pm16 (SI-7f): a grown seed's passphrase is typed again at its root plate and must match.
#[test]
fn ms_grown_seed_passphrase_retyped() {
    let made = root_and_grown();
    let mut answers: Vec<String> = vec!["".into(), "".into(), "".into()];
    answers.extend([
        "".into(),
        "y".into(),
        ms1(0x55),
        "".into(),
        "wrong".into(),
        "hunter2".into(),
    ]);
    let a: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut ui = say(&a);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    s.made = made;
    let r = s.backups_r2(inventory(vec![item("Bob", "Root 1", "root 1")]));
    let copies = s.r2_items[0].copies.clone();
    drop(s);
    let ask =
        "Seed B grows from root 1 and has its own passphrase. Type seed B's passphrase again:";
    assert_eq!(
        count(&ui.0, ask),
        2,
        "asked again after a mismatch: {:#?}",
        ui.0
    );
    assert_eq!(
        count(&ui.0, "the passphrase differs: type it again"),
        1,
        "{:#?}",
        ui.0
    );
    assert_eq!(copies, ["paper"], "{} {:#?}", r.is_ok(), ui.0);
}

/// Pm17 (SI-BAG): only the typed word `sealed` goes on, in any case; the bag is recorded.
#[test]
fn ms_sealed_bag_needs_typed_sealed() {
    let mut answers: Vec<String> = vec!["".into(), "".into(), "".into()];
    answers.extend(paper_secret(0x22));
    answers.extend([
        "".into(),
        MR1.into(),
        "".into(),
        "yes".into(),
        "SEALED".into(),
    ]);
    let a: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut ui = say(&a);
    let mut s = session(&mut ui, &[("Bob", "heir")]);
    s.made = vec![seed(&s, 'C', 0x22)];
    let _ = s.backups_r2(inventory(vec![
        item("Bob", "Seed C", "seed C"),
        item("Bob", "Refugium card (mr1) part 1 of 1", MR1),
    ]));
    let bags = s.r2_bags.clone();
    drop(s);
    let q = "Put Bob's Refugium card and key plates (mk1) in the tamper-evident bag and seal it. Keep Bob's seed backups outside the bag, each in its own sealed envelope. Type sealed when the bag is sealed:";
    assert_eq!(count(&ui.0, q), 3, "Enter and `yes` repeat: {:#?}", ui.0);
    assert_eq!(bags, ["Bob"]);
}

/// Pm35 (3.2 Step list): the rows of an approval `-3` sitting, in order.
#[test]
fn ms_step_list_rows_on_approval_route() {
    use crate::steps::Steps;
    let bytes =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan-full.txt"))
            .expect("plan");
    let plan = mr_codec::sitting::plan::parse(&bytes).expect("parse");
    let mut st = Steps::new_r2(&plan, true);
    let l = st.labels();
    assert_eq!(l.first().map(String::as_str), Some("Start"));
    let tail = l
        .iter()
        .position(|r| r == "Phone wallet")
        .expect("Phone wallet")
        + 1;
    assert_eq!(
        l[tail..],
        ["Wallet", "Backups", "Who can recover", "Hand-back", "End"],
        "{l:?}"
    );
    for gone in [
        "Plate root 1",
        "Plate seed B",
        "Words seed B",
        "Plate phone wallet",
        "Wallet check",
        "Plates password",
        "Steel plates",
    ] {
        assert!(!l.iter().any(|r| r == gone), "{gone} is listed: {l:?}");
    }
    st.add_steel_rows();
    let l = st.labels();
    let b = l.iter().position(|r| r == "Backups").expect("Backups");
    assert_eq!(
        l[b..],
        [
            "Backups",
            "Plates password",
            "Steel plates",
            "Who can recover",
            "Hand-back",
            "End"
        ]
    );
}

/// What a steel scenario gave: everything said and each item's copies.
struct Steel {
    said: Vec<String>,
    copies: Vec<Vec<&'static str>>,
}

/// Seed C alone, form `steel`/`both`: the plates password, the SeedHammer (the fake picotool,
/// failing its `load` when `!write_ok`), the read-back. `then` is the answer to the failure or
/// mismatch menu.
fn steel_run(form: &[&str], write_ok: bool, then: &str) -> Steel {
    steel_run_p(form, write_ok, then, &|_| {}, &[])
}

/// [`steel_run`] with `plant`, run on the RAM folder after it is made, and `extra` answers after the
/// plates-password answers.
fn steel_run_p(
    form: &[&str],
    write_ok: bool,
    then: &str,
    plant: &dyn Fn(&Path),
    extra: &[&str],
) -> Steel {
    let dir = PathBuf::from(format!("/dev/shm/mr-r2-steel-{}", std::process::id()));
    let fake = PathBuf::from(format!("/dev/shm/mr-r2-fake-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&fake);
    std::fs::create_dir_all(&dir).expect("runtime");
    std::fs::create_dir_all(&fake).expect("fake");
    let mut envs = vec![("FAKE_PICOTOOL_DIR".to_owned(), fake.display().to_string())];
    if !write_ok {
        envs.push(("FAKE_PICOTOOL_FAIL".to_owned(), "2:249".to_owned()));
    }
    crate::picotool::Runner::set_seam(Some((
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/fake-picotool/picotool")
            .into_os_string(),
        envs,
    )));
    let flips = "THHTHHHTHTHTHTHTTTHTTHTTTTTHTHTTTHTHTTHHTTHHTHHTHHTTHHTTTHHTTTTHHT";
    let mut answers: Vec<String> = vec![form[0].into()];
    if form[0] == "both" {
        answers.extend(paper_secret(0x22));
    }
    answers.extend(["", "3", flips, "", "", "huge holiday", ""].map(String::from));
    answers.extend(extra.iter().map(|x| (*x).to_owned()));
    if then == "f" {
        answers.push("f".into());
        answers.extend(paper_secret(0x22));
    } else if then == "steel-mismatch-f" {
        answers.extend([ms1(0x99), "".into(), "f".into()]);
        answers.extend(paper_secret(0x22));
    } else {
        answers.extend([ms1(0x22), "".into()]);
    }
    let a: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut ui = say(&a);
    let mut inp = inputs(plan_c());
    inp.runtime = Some(dir.clone());
    let mut s = Session::new(inp, &mut ui);
    s.offline = Some(crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet"}),
        PathBuf::from("/nonexistent/mr-finalize-sitting"),
    ));
    s.ram = Ram::create(&dir).ok();
    if let Some(r) = &s.ram {
        plant(r.dir());
    }
    s.made = vec![seed(&s, 'C', 0x22)];
    let _ = s.backups_r2(inventory(vec![item("Bob", "Seed C", "seed C")]));
    let copies = s.r2_items.iter().map(|i| i.copies.clone()).collect();
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&fake);
    Steel { said: ui.0, copies }
}

/// [`steel_run`] of seed C on steel with `answers` at its read-back in place of its ms1 string.
fn steel_answers(answers: &[&str]) -> Steel {
    // `extra` comes before the ms1 string `steel_run_p` answers last.
    steel_run_p(&["steel"], true, "", &|_| {}, answers)
}

/// The words of the seed [`ms1`] writes for `fill`.
fn words_of(fill: u8) -> String {
    Seed::from_entropy(SeedLanguage::English, &[fill; 32], "")
        .expect("a seed")
        .words_text()
        .to_string()
}

/// Seed C's ms1 string with its last character changed.
fn mis_cut() -> String {
    let mut cut = ms1(0x22);
    let last = if cut.pop() == Some('q') { 'p' } else { 'q' };
    cut.push(last);
    cut
}

/// E-SIT-87: the seed's own words are refused at a steel plate; the plate is checked by its ms1
/// string alone.
#[test]
fn ms_steel_readback_refuses_words() {
    let words = words_of(0x22);
    let out = steel_answers(&[&words, "", "a"]);
    let said = out.said;
    let refused = at(
        &said,
        "was not read: those are words: the steel plate holds the ms1 string, not the words; type the ms1 string",
    );
    let checked = at(&said, "on steel is checked: it matches");
    assert!(refused < checked, "{said:#?}");
    assert_eq!(count(&said, "on steel is checked: it matches"), 1);
    assert_eq!(out.copies[0], ["steel"]);
}

/// E-SIT-87: what the steel's own reader takes and refuses.
#[test]
fn ms_steel_reader_takes_ms1_only() {
    let ms = ms1(0x22);
    let grouped = ms
        .to_uppercase()
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).expect("ascii"))
        .collect::<Vec<_>>()
        .join(" ");
    let mixed = format!("{}{}", ms[..30].to_uppercase(), &ms[30..]);
    for good in [ms.clone(), grouped, mixed] {
        let got = super::backups_r2::steel_ms1(&good).expect("an ms1 string");
        assert_eq!(*got, ms, "{good}");
    }
    let words =
        "those are words: the steel plate holds the ms1 string, not the words; type the ms1 string";
    let other = "the steel plate's string begins with ms1, and this does not";
    for (typed, why) in [
        ("zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong", words),
        ("abandon ability", words),
        ("abc", other),
        ("", other),
        ("0c1e24e5917779d297e14d45f14e1a1a", other),
        ("0000 0001 0002 0003", other),
        ("mr1qqqq", other),
    ] {
        assert_eq!(
            super::backups_r2::steel_ms1(typed).expect_err(typed),
            why,
            "{typed}"
        );
    }
}

/// E-SIT-87: what a scanner sends for a CompactSeedQR, the seed's own entropy in hex or a raw scan,
/// is no reading of a steel plate; a wrong character in the plate's string may be mis-cut.
#[test]
fn ms_steel_readback_refuses_seed_qr_scans() {
    let cut = mis_cut();
    let hex = "22".repeat(32);
    let out = steel_answers(&[&hex, "", "a", &cut, "", "a"]);
    let said = out.said;
    let refused = at(
        &said,
        "was not read: the steel plate's string begins with ms1, and this does not",
    );
    let unread = at(
        &said,
        "was not read: the ms1 string does not read as a 12- or 24-word seed: a character is mistyped or mis-cut, or this is no plate of this sitting",
    );
    let checked = at(&said, "on steel is checked: it matches");
    assert!(refused < unread && unread < checked, "{said:#?}");
    assert_eq!(count(&said, "on steel is checked: it matches"), 1);
    assert_eq!(count(&said, "Now destroy every other"), 0, "{said:#?}");
}

/// E-SIT-87: a good plate of another seed is called one, whatever its length.
#[test]
fn ms_steel_readback_keeps_a_shorter_seeds_plate() {
    let other = mr_codec::root::entropy_plate_string(&[0x99; 16]).expect("ms1");
    let said = steel_answers(&[&other, "", "a"]).said;
    let keep = at(
        &said,
        "So the plate you typed is a good backup of another seed, not a mis-cut plate: keep it.",
    );
    let checked = at(&said, "on steel is checked: it matches");
    assert!(keep < checked, "{said:#?}");
    assert_eq!(count(&said, "was not read"), 0, "{said:#?}");
}

/// E-SIT-87: `e` after a mismatch has the plate cut again and shows no words to copy.
#[test]
fn ms_steel_cut_again_shows_no_words() {
    let other = ms1(0x99);
    let out = steel_answers(&[&other, "", "a", &mis_cut(), "", "e", ""]);
    let said = out.said;
    let differs = at(
        &said,
        "the ms1 string read is a whole, valid seed, but another one. So the plate you typed is a good backup of another seed, not a mis-cut plate: keep it. Find ",
    );
    let again = at(
        &said,
        "again: on the SeedHammer open Sealed Payload again, type the plates password, skip to this plate and cut it on a new plate. The plate cut for it before in this sitting still holds the seed: once the new plate is checked, destroy that one (grind or cut through every character), and no plate of another seed or another sitting. Press Enter here once the new plate is cut.",
    );
    let destroy = at(
        &said,
        "is checked. Now destroy every other steel plate cut for it in this sitting (grind or cut through every character), and no plate of another seed or another sitting.",
    );
    let checked = at(&said, "on steel is checked: it matches");
    assert!(
        differs < again && again < checked && checked < destroy,
        "{said:#?}"
    );
    let words = words_of(0x22);
    assert_eq!(count(&said, &words), 0, "{said:#?}");
    assert_eq!(out.copies[0], ["steel"]);
}

/// SI-WORDS: the phone wallet's screen is titled "Phone wallet (<person>), not backed up".
#[test]
fn ms_skip_words_phone_wallet_title() {
    let mut ui = say(&[""]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    let mut hot = seed(&s, 'H', 0x31);
    hot.kind = Kind::Hot {
        parent: 0,
        words: 24,
        index: 0,
    };
    hot.name = "Phone wallet".to_owned();
    s.made = vec![hot];
    assert!(s.words_r2().is_ok());
    drop(s);
    assert!(
        ui.0.iter()
            .any(|l| l.starts_with("Phone wallet (") && l.contains("), not backed up: These are")),
        "{:#?}",
        ui.0
    );
}

/// REPLACE ms_kit_plan_two_payloads (SI-7e: payload split kept on route 2): two root plates and
/// 15 seeds on steel make a titles block of 18 + 15*21 + 2*25 = 383 bytes (> 253, blob::split),
/// so the SeedHammer gets 2 payloads: payload 1 of 2 is written and read back, ST-SH-05 names
/// what payload 2 holds, then payload 2 of 2; every item ends with a steel copy.
#[test]
fn ms_r2_steel_two_payloads() {
    let dir = PathBuf::from(format!("/dev/shm/mr-r2-split-{}", std::process::id()));
    let fake = PathBuf::from(format!("/dev/shm/mr-r2-splitfake-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&fake);
    std::fs::create_dir_all(&dir).expect("runtime");
    std::fs::create_dir_all(&fake).expect("fake");
    crate::picotool::Runner::set_seam(Some((
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/fake-picotool/picotool")
            .into_os_string(),
        vec![("FAKE_PICOTOOL_DIR".to_owned(), fake.display().to_string())],
    )));
    let letters: Vec<char> = "ABCDEFGHIJKLMNO".chars().collect();
    let fills: Vec<u8> = (0..17u8)
        .map(|i| if i < 15 { (i << 4) | 5 } else { 0xE0 + i })
        .collect();
    let flips = "THHTHHHTHTHTHTHTTTHTTHTTTTTHTHTTTHTHTTHHTTHHTHHTHHTTHHTTTHHTTTTHHT";
    let mut answers: Vec<String> = vec![String::new(), String::new()];
    answers.extend(fills.iter().map(|_| "steel".to_owned()));
    answers.extend(["", "3", flips, "", "", "huge holiday", ""].map(String::from));
    // E-SIT-83: a steel title is 14 to 18 characters, so payload 1 holds 11 plates (seeds A to
    // K) and payload 2 the other 6 (seeds L to O, roots 1 and 2).
    for f in &fills[..11] {
        answers.extend([ms1(*f), String::new()]);
    }
    answers.push(String::new());
    for f in &fills[11..] {
        answers.extend([ms1(*f), String::new()]);
    }
    for _ in 0..8 {
        answers.push(String::new());
    }
    let a: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut ui = say(&a);
    let mut inp = inputs(plan_c());
    inp.runtime = Some(dir.clone());
    let mut s = Session::new(inp, &mut ui);
    s.offline = Some(crate::offline::Offline::for_test(
        serde_json::json!({"format":"refugium-offline-sitting-3","network":"signet"}),
        PathBuf::from("/nonexistent/mr-finalize-sitting"),
    ));
    s.ram = Ram::create(&dir).ok();
    let mut made = Vec::new();
    let mut items = Vec::new();
    for (i, l) in letters.iter().enumerate() {
        made.push(seed(&s, *l, fills[i]));
        items.push(item("Bob", &format!("Seed {l}"), &format!("seed {l}")));
    }
    for n in 1..=2u8 {
        let mut root = seed(&s, 'Q', fills[14 + usize::from(n)]);
        root.kind = Kind::Root {
            number: u32::from(n),
            children: Vec::new(),
        };
        root.name = format!("Root {n}");
        made.push(root);
        items.push(item("Bob", &format!("Root {n}"), &format!("root {n}")));
    }
    s.made = made;
    let r = s.backups_r2(inventory(items));
    let copies: Vec<Vec<&'static str>> = s.r2_items.iter().map(|i| i.copies.clone()).collect();
    drop(s);
    let said = ui.0;
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&fake);
    let one = at(&said, "payload 1 of 2: connect the SeedHammer");
    let done = at(&said, "payload 1 of 2 is done; payload 2 holds ");
    let two = at(&said, "payload 2 of 2: connect the SeedHammer");
    assert!(one < done && done < two, "{said:#?}");
    assert_eq!(
        count(&said, "on steel is checked: it matches"),
        17,
        "{said:#?}"
    );
    assert!(
        copies.iter().all(|c| c == &["steel"]),
        "{copies:?} {said:#?}"
    );
    assert!(r.is_ok(), "{said:#?}");
}

/// REPLACE ms_sit_plates_tmp_link_removed (route 2, SI-7e): a link at `plates.tmp` in the RAM
/// folder is removed with ST-LINK-01 and the victim is not written.
#[test]
fn ms_steel_plates_tmp_link_r2() {
    let victim = PathBuf::from(format!("/dev/shm/mr-r2-victim-{}", std::process::id()));
    std::fs::write(&victim, b"keep me").expect("w");
    let v = victim.clone();
    let out = steel_run_p(
        &["steel"],
        true,
        "",
        &move |d: &Path| std::os::unix::fs::symlink(&v, d.join("plates.tmp")).expect("ln"),
        &[""],
    );
    let kept = std::fs::read(&victim).ok();
    let _ = std::fs::remove_file(&victim);
    assert_eq!(kept.as_deref(), Some(&b"keep me"[..]), "{:#?}", out.said);
    let link = out
        .said
        .iter()
        .position(|l| {
            l.contains("plates.tmp was a link to ")
                && l.contains("mr-sitting never makes one there")
        })
        .expect("ST-LINK-01");
    assert_eq!(
        out.said.get(link + 1).map(String::as_str),
        Some("press Enter to go on"),
        "{:#?}",
        out.said
    );
    assert_eq!(out.copies[0], ["steel"], "{:#?}", out.said);
}

/// REPLACE ms_sit_plates_write_failure (route 2, SI-7e): the plates file cannot be written (a
/// folder stands at `plates`): ST-HARD-03, then the SeedHammer step.
#[test]
fn ms_steel_plates_write_failure_r2() {
    let out = steel_run_p(
        &["steel"],
        true,
        "",
        &|d: &Path| std::fs::create_dir(d.join("plates")).expect("mkdir"),
        &[""],
    );
    assert!(
        out.said.iter().any(
            |l| l.starts_with("warning: the plates file could not be written (")
                && l.ends_with("): the SeedHammer was not written")
        ),
        "{:#?}",
        out.said
    );
    let hard = out
        .said
        .iter()
        .position(|l| l.starts_with("warning: the plates file could not be written ("))
        .expect("ST-HARD-03");
    // The write is tried after Enter at the payload prompt, so ST-HARD-03 follows that prompt and
    // the failure menu follows it (the architect's ruling said "next line"; the code orders it so).
    let payload = out
        .said
        .iter()
        .position(|l| l.starts_with("payload 1 of 1: connect the SeedHammer"))
        .expect("ST-SH-02");
    assert!(payload < hard, "{:#?}", out.said);
    assert!(
        out.said[hard + 1].starts_with(
            "The SeedHammer write or its readback failed: SEED C: DEVICE are not made."
        ),
        "{:#?}",
        out.said
    );
}

/// W0 (existing mr defect, architect I1): the SI-7b root label plate is in no kit plan, so on
/// steel it cannot be written by a payload. It is made on paper (SI-SF's `f` path, SI-7d's
/// show line and read-back), and its read-back copy is "paper".
#[test]
fn ms_r2_public_steel_label_plate_made_on_paper() {
    let dir = PathBuf::from(format!("/dev/shm/mr-w0-label-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("runtime");
    let mut ui = say(&[
        "y",
        "",
        "steel",
        "",
        "f",
        "",
        MR1,
        "",
        "LABEL-one LABEL-two",
        "n",
    ]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    s.ram = Ram::create(&dir).ok();
    assert!(s.ram.is_some());
    let root = Made {
        kind: Kind::Root {
            number: 1,
            children: Vec::new(),
        },
        ..seed(&s, 'C', 0x55)
    };
    s.made = vec![root];
    s.labels = serde_json::json!([{"root": 1, "strings": ["LABEL-one", "LABEL-two"]}]);
    let plan = format!("digest 0000\nrecord {MR1}\nend\n");
    let r = s.backups_r2((
        "binding".to_owned(),
        vec![item("Bob", "Refugium card (mr1) part 1 of 1", MR1)],
        vec![plan],
    ));
    let got: Vec<(String, Vec<&'static str>)> = s
        .r2_items
        .iter()
        .map(|i| (i.label.clone(), i.copies.clone()))
        .collect();
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(r.is_ok(), "{:#?}", ui.0);
    assert_eq!(
        got,
        vec![
            ("Refugium card (mr1) part 1 of 1".to_owned(), vec!["paper"]),
            ("Root 1 label plate".to_owned(), vec!["paper"]),
        ],
        "{:#?}",
        ui.0
    );
    assert!(
        ui.0.iter().any(|l| l.starts_with(
            "make backup \"Root 1 label plate\" for Bob now: LABEL-one LABEL-two. Press Enter when the backup is done"
        )),
        "{:#?}",
        ui.0
    );
    assert!(
        ui.0.iter()
            .any(|l| l == "Root 1 label plate is checked: it matches"),
        "{:#?}",
        ui.0
    );
}

/// W0 (architect M1): with no kit plans at all, a public item on steel gets no payload; each is
/// made on paper with SI-7d's read-back, so none ends with no copy.
#[test]
fn ms_r2_public_steel_without_plans_makes_paper_copy() {
    let mut ui = say(&["", "steel", "", MR1, "", MK1]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    let r = s.backups_r2(inventory(vec![
        item("Bob", "Refugium card (mr1) part 1 of 1", MR1),
        item("Bob", "Key plate (mk1) seat 1 part 1 of 1", MK1),
    ]));
    let copies: Vec<Vec<&'static str>> = s.r2_items.iter().map(|i| i.copies.clone()).collect();
    drop(s);
    assert!(r.is_ok(), "{:#?}", ui.0);
    assert_eq!(copies, vec![vec!["paper"], vec!["paper"]], "{:#?}", ui.0);
    assert_eq!(
        ui.0.iter()
            .filter(|l| l.ends_with("is checked: it matches"))
            .count(),
        2,
        "{:#?}",
        ui.0
    );
}

/// W0 (review r2 I1): an item of form "both" already had its paper copy at SI-7d; an item in
/// no plan is not made a second time.
#[test]
fn ms_r2_public_both_unplanned_item_made_once() {
    // Published md1-ok-pkh vector. No payload plan covers this optional item.
    const MD1: &str = "md1pqqgqpssfl2l33x0yhyr7";
    let mut ui = say(&["", "both", "", MR1, "", MK1, "", MD1]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    let r = s.backups_r2(inventory(vec![
        item("Bob", "Refugium card (mr1) part 1 of 1", MR1),
        item("Bob", "Key plate (mk1) seat 1 part 1 of 1", MK1),
        item("Bob", "Wallet card (md1) (0, 0)", MD1),
    ]));
    let copies: Vec<Vec<&'static str>> = s.r2_items.iter().map(|i| i.copies.clone()).collect();
    drop(s);
    assert!(r.is_ok(), "{:#?}", ui.0);
    assert_eq!(copies, vec![vec!["paper"]; 3], "{:#?}", ui.0);
    let shows = ui.0.iter().filter(|l| l.contains("make backup")).count();
    assert_eq!(shows, 3, "{:#?}", ui.0);
}

/// W0 follow-up: a payload that WRITES (the kit program exits 0) is read back on steel only;
/// the `planned` guard keeps it from also being made on paper (the unplanned-item fallback).
#[test]
fn ms_r2_public_steel_planned_item_written_not_made_on_paper() {
    let dir = PathBuf::from(format!("/dev/shm/mr-w0-ok-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("runtime");
    let mut ui = say(&["", "steel", "", "", MR1, "y"]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    s.ram = Ram::create(&dir).ok();
    s.kit_program = Some(PathBuf::from("/bin/true"));
    let plan = format!("digest 0000\nrecord {MR1}\nend\n");
    let r = s.backups_r2((
        "binding".to_owned(),
        vec![item("Bob", "Refugium card (mr1) part 1 of 1", MR1)],
        vec![plan],
    ));
    let copies: Vec<Vec<&'static str>> = s.r2_items.iter().map(|i| i.copies.clone()).collect();
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(r.is_ok(), "{:#?}", ui.0);
    assert_eq!(copies, vec![vec!["steel"]], "{:#?}", ui.0);
    assert_eq!(
        ui.0.iter().filter(|l| l.contains("make backup")).count(),
        0,
        "{:#?}",
        ui.0
    );
}

/// A TUI port that feeds scripted keys, then the end of input, and keeps every frame.
pub(super) struct KeyPort {
    frames: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    keys: VecDeque<crate::tui::keys::Key>,
}

impl KeyPort {
    pub(super) fn new(
        frames: &std::rc::Rc<std::cell::RefCell<Vec<String>>>,
        keys: Vec<crate::tui::keys::Key>,
    ) -> Self {
        Self {
            frames: std::rc::Rc::clone(frames),
            keys: keys.into(),
        }
    }
}

impl crate::tui::Port for KeyPort {
    fn size(&mut self) -> (u16, u16) {
        (100, 30)
    }
    fn write(&mut self, frame: &Zeroizing<String>) {
        self.frames.borrow_mut().push(frame.to_string());
    }
    fn event(&mut self) -> crate::tui::Event {
        self.keys
            .pop_front()
            .map_or(crate::tui::Event::Eof, crate::tui::Event::Key)
    }
}

/// Mr-r2-public-qr-viewer (restores `Ui::public_copy`, lost in ddcece9c4): on the TUI a public
/// item's hand paper copy opens the KIT BACKUP viewer (QR code, record as the QR) before the
/// "make backup ... now" step; Esc closes it and the copy then goes on.
#[test]
fn ms_r2_public_hand_copy_opens_kit_viewer_tui() {
    use crate::tui::keys::Key;
    let mut keys: Vec<Key> = vec![Key::Esc, Key::Enter];
    keys.extend(MR1.bytes().map(Key::Byte));
    keys.extend([Key::Enter, Key::Enter]);
    let frames = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let port = KeyPort {
        frames: std::rc::Rc::clone(&frames),
        keys: keys.into(),
    };
    let mut tui = crate::tui::Tui::with_port(port, false);
    let mut s = Session::new(inputs(plan_c()), &mut tui);
    s.r2_items = vec![super::backups_r2::R2Item {
        kit: "Bob".to_owned(),
        label: "Refugium card (mr1) part 1 of 1".to_owned(),
        value: MR1.to_owned(),
        kind: "mr1",
        copies: Vec::new(),
        plate: None,
        unread: false,
    }];
    let r = s.r2_copy_public(0, None, false);
    let copies = s.r2_items[0].copies.clone();
    drop(s);
    drop(tui);
    let all = frames.borrow().join("\n");
    assert!(all.contains("KIT BACKUP"), "no viewer header");
    assert!(all.contains("QR code"), "no QR code rail");
    assert!(all.contains("mr1"), "no mr1 heading");
    let viewer = all.find("KIT BACKUP").expect("viewer");
    let made = all.find("make backup").expect("make backup text");
    assert!(
        viewer < made,
        "the viewer comes before the make-backup step"
    );
    assert!(r.is_ok());
    assert_eq!(copies, ["paper"]);
}

/// The public steel run of the rows below: kits Bob and Cara share the card `MR1`, and each has
/// its own key plate. Payload 1 holds Bob's two records, payload 2 holds Cara's. The writer is the
/// fixture `fake-kit/mr-sitting`; its write numbers in `fail` fail.
struct KitRun {
    ok: bool,
    said: Vec<String>,
    /// Each item's forms, in list order.
    copies: Vec<Vec<&'static str>>,
    /// The digest of each plan given to `kit-write`, in order.
    writes: Vec<String>,
}

fn kit_run(name: &str, answers: &[&str], fail: &[u32], label: bool) -> KitRun {
    let dir = PathBuf::from(format!("/dev/shm/mr-kitrun-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("runtime");
    for n in fail {
        std::fs::write(dir.join(format!("fail-{n}")), b"").expect("fail file");
    }
    let mut ui = say(answers);
    let mut s = session(&mut ui, &[("Bob", "creator"), ("Cara", "cosigner")]);
    s.ram = Ram::create(&dir).ok();
    assert!(s.ram.is_some());
    s.kit_program =
        Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-kit/mr-sitting"));
    if label {
        let root = Made {
            kind: Kind::Root {
                number: 1,
                children: Vec::new(),
            },
            ..seed(&s, 'C', 0x55)
        };
        s.made = vec![root];
        s.labels = serde_json::json!([{"root": 1, "strings": ["LABEL-one", "LABEL-two"]}]);
    }
    let r = s.backups_r2((
        "binding".to_owned(),
        vec![
            item("Bob", "Refugium card (mr1) part 1 of 1", MR1),
            item("Bob", "Key plate (mk1) seat 1 part 1 of 1", MK1),
            item("Cara", "Refugium card (mr1) part 1 of 1", MR1),
            item("Cara", "Key plate (mk1) seat 2 part 1 of 1", MK1_EXTRA),
        ],
        vec![
            format!("digest 1111\ncard 1 mr1\nrecord {MR1}\ncard 2 mk1\nrecord {MK1}\nend\n"),
            format!("digest 2222\ncard 1 mr1\nrecord {MR1}\ncard 2 mk1\nrecord {MK1_EXTRA}\nend\n"),
        ],
    ));
    let copies = s.r2_items.iter().map(|i| i.copies.clone()).collect();
    drop(s);
    let writes = std::fs::read_to_string(dir.join("kit-writes.txt"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.strip_prefix("digest ").map(str::to_owned))
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    KitRun {
        ok: r.is_ok(),
        said: ui.0,
        copies,
        writes,
    }
}

/// The start of each line that marks a step of the public steel run, in the order said.
fn kit_steps(said: &[String]) -> Vec<&'static str> {
    const STEPS: [&str; 11] = [
        "Payload 1 of 2. ",
        "Payload 2 of 2. ",
        "Compare the digest, cut",
        "Refugium card (mr1) part 1 of 1 is checked",
        "Key plate (mk1) seat 1 part 1 of 1 is checked",
        "Key plate (mk1) seat 2 part 1 of 1 is checked",
        "Root 1 label plate is checked",
        "Overwrite the kit region",
        "make backup \"Refugium card",
        "make backup \"Key plate",
        "make backup \"Root 1",
    ];
    said.iter()
        .filter_map(|l| STEPS.into_iter().find(|s| l.contains(s)))
        .collect()
}

const KIT_MENU: &str =
    "type it again (a), make it again (e), make it on paper instead (f), or stop the sitting (q)?";
const CUT_AGAIN: &str = "engrave backup \"Key plate (mk1) seat 1 part 1 of 1\" for Bob again: mk1qqqqqqqqqqqqqq. Payload 1 of 2 should still be on the SeedHammer: compare digest 1111, choose this card, cut it again, press Back on the SeedHammer, then press Enter here. If the payload is not there, connect the SeedHammer in BOOTSEL, then type write to write it again:";

fn times(said: &[String], line: &str) -> usize {
    said.iter().filter(|l| *l == line).count()
}

/// SI-7e (kit-o1): each payload is written, cut and read back before the next write; the items in
/// no payload come next, on paper; the wipe question is last. A card that two kits share is asked
/// for with the payload that holds that kit's copy.
#[test]
fn ms_r2_public_steel_read_back_before_next_write_and_wipe() {
    let r = kit_run(
        "order",
        &[
            "y",
            "",
            "steel",
            "",
            "",
            MR1,
            MK1,
            "",
            "",
            MR1,
            MK1_EXTRA,
            "",
            "LABEL-one LABEL-two",
            "y",
        ],
        &[],
        true,
    );
    assert_eq!(
        kit_steps(&r.said),
        [
            "Payload 1 of 2. ",
            "Compare the digest, cut",
            "Refugium card (mr1) part 1 of 1 is checked",
            "Key plate (mk1) seat 1 part 1 of 1 is checked",
            "Payload 2 of 2. ",
            "Compare the digest, cut",
            "Refugium card (mr1) part 1 of 1 is checked",
            "Key plate (mk1) seat 2 part 1 of 1 is checked",
            "make backup \"Root 1",
            "Root 1 label plate is checked",
            "Overwrite the kit region",
        ],
        "{:#?}",
        r.said
    );
    assert_eq!(r.writes, ["1111", "2222"]);
    assert_eq!(
        r.copies,
        [["steel"], ["steel"], ["steel"], ["steel"], ["paper"]]
    );
    assert!(r.ok, "{:#?}", r.said);
}

/// SI-MM on a public steel copy (kit-o1): `e` cuts the card again from the payload that is still
/// on the SeedHammer; nothing is written again.
#[test]
fn ms_r2_public_steel_bad_plate_cut_again() {
    let r = kit_run(
        "again",
        &[
            "", "steel", "", "", MR1, "mk1bad", "e", "huh", "", MK1, "", "", MR1, MK1_EXTRA, "y",
        ],
        &[],
        false,
    );
    assert_eq!(times(&r.said, KIT_MENU), 1, "{:#?}", r.said);
    assert_eq!(times(&r.said, CUT_AGAIN), 2, "{:#?}", r.said);
    assert_eq!(r.writes, ["1111", "2222"]);
    assert_eq!(r.copies, [["steel"], ["steel"], ["steel"], ["steel"]]);
    assert!(r.ok, "{:#?}", r.said);
}

/// SI-MM on a public steel copy (kit-o1): `write` at the cut-again prompt writes that item's own
/// payload again, and the sitting goes on.
#[test]
fn ms_r2_public_steel_bad_plate_written_again() {
    let r = kit_run(
        "write",
        &[
            "", "steel", "", "", MR1, MK1, "", "", MR1, "mk1bad", "e", "write", "", MK1_EXTRA, "y",
        ],
        &[],
        false,
    );
    assert_eq!(
        times(
            &r.said,
            "Payload 2 of 2 is on the SeedHammer again. Compare this digest on the engraver before cutting: 2222. Cut this card again, press Back on the SeedHammer, then press Enter here."
        ),
        1,
        "{:#?}",
        r.said
    );
    assert_eq!(r.writes, ["1111", "2222", "2222"]);
    assert_eq!(r.copies, [["steel"], ["steel"], ["steel"], ["steel"]]);
    assert!(r.ok, "{:#?}", r.said);
}

/// SI-MM on a public steel copy (kit-o1): a failed second write goes back to the menu, whose `f`
/// makes the item on paper; the sitting goes on.
#[test]
fn ms_r2_public_steel_bad_plate_write_fails_then_paper() {
    let r = kit_run(
        "fail",
        &[
            "", "steel", "", "", MR1, "mk1bad", "e", "write", "f", "", MK1, "", "", MR1, MK1_EXTRA,
            "y",
        ],
        &[2],
        false,
    );
    let at = r
        .said
        .iter()
        .position(|l| l == "The SeedHammer write or its readback failed. Check the connection and BOOTSEL mode.")
        .expect("the failure line");
    assert_eq!(r.said[at + 1], KIT_MENU, "{:#?}", r.said);
    assert_eq!(r.writes, ["1111", "1111", "2222"]);
    assert_eq!(r.copies, [["steel"], ["paper"], ["steel"], ["steel"]]);
    assert!(r.ok, "{:#?}", r.said);
}

/// SI-MM's `f` on a public steel copy of form both (kit-o1): the checked paper copy is enough.
#[test]
fn ms_r2_public_steel_bad_plate_both_keeps_paper_copy() {
    let r = kit_run(
        "both",
        &[
            "", "both", "", MR1, "", MK1, "", MR1, "", MK1_EXTRA, // paper
            "", "", MR1, "mk1bad", "f", "", "", MR1, MK1_EXTRA, "y",
        ],
        &[],
        false,
    );
    assert_eq!(
        times(
            &r.said,
            "\"Key plate (mk1) seat 1 part 1 of 1\" already has its checked paper copy: it gets no steel copy"
        ),
        1,
        "{:#?}",
        r.said
    );
    assert_eq!(
        r.copies,
        [
            vec!["paper", "steel"],
            vec!["paper"],
            vec!["paper", "steel"],
            vec!["paper", "steel"]
        ]
    );
    assert!(r.ok, "{:#?}", r.said);
}

/// A two-part card and one more, in one payload, on steel; the answers from the read-back on.
fn card_run(name: &str, answers: &[&str]) -> (bool, Vec<String>, Vec<Vec<&'static str>>) {
    let dir = PathBuf::from(format!("/dev/shm/mr-cardrun-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("runtime");
    let mut ui = say(&[&["", "steel", "", ""], answers].concat());
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    s.ram = Ram::create(&dir).ok();
    s.kit_program = Some(PathBuf::from("/bin/true"));
    let r = s.backups_r2((
        "binding".to_owned(),
        vec![
            item("Bob", "Refugium card (mr1) part 1 of 1", MR1),
            item("Bob", "Key plate (mk1) seat 1 part 1 of 2", MK1),
            item("Bob", "Key plate (mk1) seat 1 part 2 of 2", MK1_EXTRA),
        ],
        vec![format!("digest 1111\ncard 1 mr1\nrecord {MR1}\ncard 2 mk1\nrecord {MK1}\nrecord {MK1_EXTRA}\nend\n")],
    ));
    let copies = s.r2_items.iter().map(|i| i.copies.clone()).collect();
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
    (r.is_ok(), ui.0, copies)
}

#[test]
fn public_copy_eof_and_cancelled_quit() {
    use crate::net::Ui;
    use crate::tui::keys::Key;
    for keys in [vec![], vec![Key::CtrlC, Key::Byte(b'n')]] {
        let cancel = !keys.is_empty();
        let frames = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut tui = crate::tui::Tui::with_port(KeyPort::new(&frames, keys), false);
        assert_eq!(tui.public_copy("Kit", MR1), cancel.then_some(()));
        assert_eq!(frames.borrow().join("\n").contains("Quit?"), cancel);
    }
}

const CARD_AGAIN: &str = "This card was cut again: read back its other parts from the new plate too. Do not keep the plate it replaces.";

/// SI-MM's `e` on a public steel copy: the SeedHammer cuts every part of the card again, so a part
/// that was already checked is read back from the new plate; another card's is not.
#[test]
fn ms_r2_public_steel_cut_again_reads_the_whole_card() {
    let (ok, said, copies) = card_run("whole", &[MR1, MK1, "mk1bad", "e", "", MK1_EXTRA, MK1, "y"]);
    let checked: Vec<&String> = said.iter().filter(|l| l.contains("is checked")).collect();
    assert_eq!(times(&said, CARD_AGAIN), 1, "{said:#?}");
    assert_eq!(
        checked,
        [
            "Refugium card (mr1) part 1 of 1 is checked: it matches",
            "Key plate (mk1) seat 1 part 1 of 2 is checked: it matches",
            "Key plate (mk1) seat 1 part 2 of 2 is checked: it matches",
            "Key plate (mk1) seat 1 part 1 of 2 is checked: it matches",
        ]
    );
    assert_eq!(copies, [["steel"], ["steel"], ["steel"]]);
    assert!(ok, "{said:#?}");
}

/// As above: a part that reads wrong on the new plate and goes to paper is no steel copy.
#[test]
fn ms_r2_public_steel_cut_again_other_part_to_paper() {
    let (ok, said, copies) = card_run(
        "part",
        &[
            MR1, MK1, "mk1bad", "e", "", MK1_EXTRA, "mk1bad", "f", "", MK1, "y",
        ],
    );
    assert_eq!(copies, [["steel"], ["paper"], ["steel"]], "{said:#?}");
    assert!(ok, "{said:#?}");
}

/// SI-7e: kits hold the same Refugium card, so each steel read-back names its kit.
#[test]
fn ms_r2_public_steel_read_back_names_the_kit() {
    let r = kit_run(
        "kit",
        &["", "steel", "", "", MR1, MK1, "", "", MR1, MK1_EXTRA, "y"],
        &[],
        false,
    );
    for kit in ["Bob", "Cara"] {
        let line = format!(
            "type or scan the strings of \"Refugium card (mr1) part 1 of 1\" from this copy (engraved, for {kit}), then press Enter:"
        );
        assert_eq!(times(&r.said, &line), 1, "{:#?}", r.said);
    }
    assert!(r.ok, "{:#?}", r.said);
}

/// SI-SF's `f` on a public payload (kit-o1): only that payload's items go to paper. A card that
/// two kits share is still cut for the other kit.
#[test]
fn ms_r2_public_steel_write_fails_paper_for_that_payload_only() {
    let r = kit_run(
        "sf",
        &[
            "", "steel", "", "f", "", MR1, "", MK1, "", "", MR1, MK1_EXTRA, "y",
        ],
        &[1],
        false,
    );
    assert_eq!(r.writes, ["1111", "2222"]);
    assert_eq!(
        r.copies,
        [["paper"], ["paper"], ["steel"], ["steel"]],
        "{:#?}",
        r.said
    );
    assert!(r.ok, "{:#?}", r.said);
}

/// A stop at a bad plate of payload 1 (kit-o1): payload 2 is not written and the kit region is not
/// wiped.
#[test]
fn ms_r2_public_steel_stop_half_way_writes_and_wipes_nothing_more() {
    let r = kit_run(
        "stop",
        &["", "steel", "", "", MR1, "mk1bad", "q", "stop", "", ""],
        &[],
        false,
    );
    assert_eq!(r.writes, ["1111"]);
    assert!(
        !r.said.iter().any(|l| l.starts_with("Overwrite the kit")),
        "{:#?}",
        r.said
    );
    assert!(!r.ok);
}

#[test]
fn absent_root_label_cannot_be_checked_as_blank() {
    let mut ui = say(&["y", "", "", "", MR1, "", ""]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    s.made = vec![Made {
        kind: Kind::Root {
            number: 1,
            children: Vec::new(),
        },
        ..seed(&s, 'C', 0x55)
    }];
    let _ = s.backups_r2(inventory(vec![item(
        "Bob",
        "Refugium card (mr1) part 1 of 1",
        MR1,
    )]));
    assert!(!s.r2_items.iter().any(|item| item.kind == "label"));
    drop(s);
    assert!(
        ui.0.iter()
            .any(|l| l.contains("label plate cannot be made"))
    );
}

#[test]
fn a_single_inventory_record_cannot_match_two_scans() {
    for record in ["md1abc", "mk1abc"] {
        assert!(backups::record_matches(
            record,
            &record.to_ascii_uppercase()
        ));
        assert!(!backups::record_matches(
            record,
            &format!("{record} {record}")
        ));
    }
}

#[test]
fn ms_two_root_labels_follow_the_root_numbers() {
    let mut ui = say(&["y", "y", "", "", "", MR1, "", "FIRST", "", "SECOND"]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    s.made = vec![
        Made {
            kind: Kind::Root {
                number: 1,
                children: vec![],
            },
            ..seed(&s, 'C', 0x55)
        },
        Made {
            kind: Kind::Root {
                number: 2,
                children: vec![],
            },
            ..seed(&s, 'D', 0x66)
        },
    ];
    s.labels = serde_json::json!([{"root":2,"strings":["SECOND"]},{"root":1,"strings":["FIRST"]}]);
    assert!(
        s.backups_r2(inventory(vec![item(
            "Bob",
            "Refugium card (mr1) part 1 of 1",
            MR1
        )]))
        .is_ok()
    );
    let labels: Vec<_> = s
        .r2_items
        .iter()
        .filter(|i| i.kind == "label")
        .map(|i| (i.label.as_str(), i.value.as_str(), i.copies.as_slice()))
        .collect();
    assert_eq!(
        labels,
        [
            ("Root 1 label plate", "FIRST", &["paper"][..]),
            ("Root 2 label plate", "SECOND", &["paper"][..])
        ]
    );
}

#[test]
fn wait_for_bootsel_before_public_write() {
    let mut ui = say(&["", "steel"]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    assert!(
        s.backups_r2((
            "binding".into(),
            vec![item("Bob", "Refugium card (mr1) part 1 of 1", MR1)],
            vec![format!("digest 1111\nrecord {MR1}\nend\n")]
        ))
        .is_err()
    );
    assert!(!s.public_device_used);
    drop(s);
    assert!(
        ui.0.iter()
            .any(|l| l.contains("BOOTSEL, then press Enter to write"))
    );
}

#[test]
fn public_recut_names_digest_and_back_button() {
    let mut ui = say(&["mr1bad", "e", "", MR1]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    s.r2_items = vec![super::backups_r2::R2Item {
        kit: "Bob".into(),
        label: "Refugium card (mr1) part 1 of 1".into(),
        value: MR1.into(),
        kind: "mr1",
        copies: Vec::new(),
        plate: None,
        unread: false,
    }];
    let plans = [format!("digest 1111\nrecord {MR1}\nend\n")];
    assert!(matches!(
        s.r2_copy_public(0, Some((0, &plans)), false),
        Ok(true)
    ));
    drop(s);
    assert!(
        ui.0.iter()
            .any(|l| l.contains("digest 1111") && l.contains("press Back"))
    );
}

#[test]
fn extra_plate_storage_repeated_at_steel_write() {
    let mut ui = say(&["steel"]);
    let mut s = session(&mut ui, &[("Bob", "creator")]);
    let mut c = seed(&s, 'C', 0x22);
    c.records = vec![Record {
        seat: 1,
        fingerprint: "00000000".into(),
        path: "p".into(),
        xpub: "x".into(),
    }];
    let mut k = seed(&s, 'K', 0x23);
    k.records = vec![Record {
        seat: 2,
        fingerprint: "00000001".into(),
        path: "p".into(),
        xpub: "x".into(),
    }];
    s.made = vec![c, k];
    let _ = s.backups_r2((
        "binding".into(),
        vec![item(
            "Extra plates",
            "Key plate (mk1) seat 1 part 1 of 1",
            MK1_EXTRA,
        )],
        vec![format!("digest 1111\nrecord {MK1_EXTRA}\nend\n")],
    ));
    drop(s);
    assert_eq!(
        ui.0.iter()
            .filter(|l| l.contains("store it with seed K's plate"))
            .count(),
        2
    );
}

/// A later recut cannot turn a part moved to paper back into a steel read.
#[test]
fn recut_leaves_previous_paper_part_alone() {
    let (ok, said, copies) = card_run(
        "paper-first",
        &[
            MR1, "mk1bad", "f", "", MK1, "mk1bad", "e", "", MK1_EXTRA, "y",
        ],
    );
    assert_eq!(times(&said, CARD_AGAIN), 0, "{said:#?}");
    assert_eq!(copies, [["steel"], ["paper"], ["steel"]], "{said:#?}");
    assert!(ok, "{said:#?}");
}

/// E-SIT-96: after a steel plate matches, a plate cut twice before the read-back is spoken of with
/// "if"; after `e` the certain line stands there alone.
#[test]
fn ms_steel_match_names_spare_plates() {
    let spare = "If more than one steel plate was cut for ";
    let sure = "Keep the plate you just typed: ";
    let said = steel_run(&["steel"], true, "").said;
    assert_eq!(count(&said, spare), 1, "{said:#?}");
    assert!(at(&said, "on steel is checked: it matches") < at(&said, spare));
    assert_eq!(count(&said, sure), 0, "{said:#?}");
    let said = steel_answers(&[&mis_cut(), "", "e", ""]).said;
    assert_eq!(count(&said, sure), 1, "{said:#?}");
    assert_eq!(count(&said, spare), 0, "{said:#?}");
}

/// E-SIT-96: the check of a paper copy names the form it read: the words, the ms1 string or a scanned
/// CompactSeedQR.
#[test]
fn ms_paper_check_names_the_form() {
    let run = |typed: &str| {
        let mut ui = say(&["", "", "", "", "y", typed, "", ""]);
        let mut s = session(&mut ui, &[("Bob", "cosigner")]);
        s.made = vec![seed(&s, 'C', 0x22)];
        let _ = s.backups_r2(inventory(vec![item("Bob", "Seed C", "seed C")]));
        drop(s);
        assert_eq!(count(&ui.0, "is checked: it matches"), 1, "{:#?}", ui.0);
        ui.0
    };
    let ms1_line = "This read its ms1 string. Its 24 words on the same paper, if you wrote them too, were not read: if they ever fail, use the ms1 string.";
    let words_line = "This read its 24 words. Its ms1 string on the same paper, if you wrote it too, was not read: if it ever fails, use the words.";
    let spaced: String = ms1(0x22)
        .chars()
        .enumerate()
        .flat_map(|(i, c)| [' ', c].into_iter().skip(usize::from(i % 4 != 0)))
        .collect();
    let qr_line = "This read a CompactSeedQR. The 24 words and the ms1 string on the same paper were not read: if they ever fail, use the code.";
    for (typed, ms1s, words) in [
        (ms1(0x22), 1, 0),
        (spaced.trim().to_uppercase(), 1, 0),
        (words_of(0x22), 0, 1),
        ("22".repeat(32), 0, 0),
    ] {
        let said = run(&typed);
        assert_eq!(count(&said, ms1_line), ms1s, "{typed}: {said:#?}");
        assert_eq!(count(&said, words_line), words, "{typed}: {said:#?}");
        assert_eq!(
            count(&said, qr_line),
            1 - ms1s - words,
            "{typed}: {said:#?}"
        );
    }
    // A steel plate holds one form.
    let said = steel_run(&["steel"], true, "").said;
    assert_eq!(count(&said, "This read its"), 0, "{said:#?}");
}
