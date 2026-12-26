//! Fold I, phase FI-8 (plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3
//! FI-8; spec §6 "Unengraved sets" L19347-19360, §7 `create` *Root mode:
//! day-0 checks* L20875-20965 and the closing checklist L22342-22347): the
//! closing checklist of a `--root` run, items (9), (9a), (9b), (9c).
//!
//! The cards are the plan's §6 journeys (`root_fixtures`). The expected
//! texts are the spec's, written here with the line breaks of the spec's
//! source joined by one space; a text that ends with <the procedure pointer>
//! is built whole with `ptr(…)` and asserted through `assert_text` (the
//! rows of plan D2's list). The rows that run a printed command take it from
//! the printed line and fill its placeholders (`MR1_CARD`, `SEEDS_YOU_HOLD`,
//! `KEY_1` …), as a user would.

use std::process::Output;

use mr_codec::Network;
use mr_codec::error::DESTROY_LINE_BODY;
use mr_codec::guard::{Unengraved, unengraved_lines};
use mr_codec::kits::bundle_checklist;
use mr_codec::root::root_plate_string;

use crate::m11_common::{code, err, has, lacks, mr, out};
use crate::m13a_common::{card_strings, run_with_stdin};
use crate::root_fixtures::{
    self, FX1, FX2, Journey, KeyRun, assert_text, child_seed, own_seed, ptr, record,
};

// ---- the spec's texts --------------------------------------------------------

/// Spec §6 "Unengraved sets", in a `--root` run: the first line's opening.
const ROOT_OPENING: &str =
    "this set is unrecoverable until this card is engraved and the `verify` line below passes";

/// Spec §5c *Root mode*: the words prefix.
const WORDS_PREFIX: &str = "on the offline computer, in the shell you started with history off (bash or zsh: `unset HISTFILE` first; fish: `fish --private`), never on your everyday computer: this line types seeds' words";

/// Spec §6 "Unengraved sets", without `--root`: the first line, as today.
fn today_first_line(net: &str, id: &str) -> String {
    format!(
        "this set is unrecoverable until this card is engraved and `mr verify MR1_CARD --network {net} --set-id {id} --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD) passes, MR1_CARD being this card's strings, SEEDS_YOU_HOLD every seed your role lists, one seed per line (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), and KEY_1, KEY_2 and so on the record or plate of each seat, one quoted value each"
    )
}

/// Spec §7 `create` *Root mode: day-0 checks*: T20's line.
fn t20(net: &str, id: &str, p: &str) -> String {
    format!(
        "after `create`, export each seat's key again now from its loaded signer (a co-signer exports again from theirs; not the file given to `create`, which `create` already checked; a seat whose signer is not at this sitting: its mk1 plate) and run `mr verify MR1_CARD --network {net} --set-id {id} --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD), MR1_CARD being this card's strings, SEEDS_YOU_HOLD every word set `mr child` printed for this card, and every other seed your role lists: its ms1 plate or its words, one seed per line, and KEY_1, KEY_2 and so on those fresh records and plates, one quoted value each (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds): it passes when it exits 0 and prints, for your seat, a line beginning `record <k> → seat @<i>` (a `, sc:…` suffix follows; it is the seat check, not a failure). If your signer's export has no fingerprint (you wrote `00000000` for `create`), write in its place the fingerprint `create` printed for that seat, as `[<fp>/<path>]XPUB`: a record left at `00000000` always fails this line. Deposit nothing until it passes. Never leave a seed out of `--seeds` to make this line pass. If it fails, never wipe a signer that holds someone else's seed (an heir's, a co-signer's, or yours from before); for a word set `mr child` printed (`mr child`, on the offline computer, and its prompt are where the root's passphrase is typed, never this line or a signer): if this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys; {p}"
    )
}

/// Spec §7 `create` *Root mode: day-0 checks*: the heir plate check, its
/// `--keys` one quoted placeholder per mk1 plate (J2-PLAN-OPEN Q2 = B) and
/// its `--seeds` every ms1 plate of the bag (the J2 plan's S1 fold).
fn heir_check(name: &str, net: &str, id: &str) -> String {
    let up = name.to_uppercase();
    format!(
        "before sealing {name}'s bag: `mr verify MR1_CARD --network {net} --set-id {id} --seeds - --keys \"{up}_BAG_MK1_PLATE_1\" \"{up}_BAG_MK1_PLATE_2\"`, {up}_PLATES, typed at its seeds prompt, that bag's ms1 plates, one seed per line, and {up}_BAG_MK1_PLATE_1, {up}_BAG_MK1_PLATE_2 and so on that bag's mk1 plates, one quoted value each"
    )
}

/// Spec §7 `create` *Root mode: day-0 checks*: the heir-plate re-run branch.
fn heir_rerun(name: &str, p: &str) -> String {
    format!(
        "if `create`'s print for kit {name} is gone, or this check fails: keep the paper root and destroy nothing yet; {p}"
    )
}

/// Spec §7 `create` *Root mode: day-0 checks*: T8, root `n`, `letters`
/// root `n`'s letters as `mr child --letters` takes them (W-14 stage 1).
fn t8(n: usize, net: &str, letters: &str, p: &str) -> String {
    format!(
        "on the offline computer, with root {n} read from its plate, run `mr child --check --network {net} --letters {letters} MR1_CARD` at this sitting, typing the plate's ms1 string at its prompt; it exits 0 only when every letter of `--letters` matches its seat (it prints the per-seat lines, no words). If it passes: go on to the closing checklist, without wiping the offline computer or destroying anything yet. If it does not: deposit nothing, destroy nothing and keep the paper root; {p}"
    )
}

/// Spec §7 `create` *Root mode: day-0 checks*: the signer-screen line of
/// shape `k`, named `label`.
fn screen(k: usize, label: &str) -> String {
    format!(
        "before the first deposit to {label}, register shape {k}'s policy on a signer and check its first `mr address --shape {k}` on the screen"
    )
}

// ---- runs and readers --------------------------------------------------------

const NET: &str = "main";

/// `create` of `j` on mainnet, keys from the roots' children, run to exit 0.
fn run_main(mut j: Journey) -> Output {
    j.keys_from_children(Network::Main, "");
    run_keys(&j, 0)
}

/// `create` of `j` (its `keys` as set) on mainnet, the roots typed with no
/// passphrase, expecting `want`.
fn run_keys(j: &Journey, want: i32) -> Output {
    let o = run_with_stdin(
        &j.create_args(NET, true),
        &j.stdin(&vec![""; j.roots.len()]),
    );
    code(&o, want);
    o
}

/// The checklist lines of a run (without their "  - ").
fn checklist(o: &Output) -> Vec<String> {
    let text = out(o);
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| *l == "closing checklist:")
        .unwrap_or_else(|| panic!("no closing checklist in:\n{text}"));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  - "))
        .map(|l| l.trim_start_matches("  - ").to_owned())
        .collect()
}

/// The index of the checklist line that starts with `head`.
#[track_caller]
fn at(c: &[String], head: &str) -> usize {
    c.iter()
        .position(|l| l.starts_with(head))
        .unwrap_or_else(|| panic!("no checklist line starts with {head:?}:\n{}", c.join("\n")))
}

/// The set id printed by the run.
fn set_id_of(o: &Output) -> String {
    out(o)
        .lines()
        .find_map(|l| l.trim().strip_prefix("set id "))
        .expect("a set id line")
        .to_owned()
}

/// The `shape k (id x)` labels the run prints on lines of their own.
fn shape_labels(o: &Output) -> Vec<String> {
    out(o)
        .lines()
        .filter(|l| {
            l.strip_prefix("shape ")
                .and_then(|r| r.split_once(" (id "))
                .is_some_and(|(k, id)| {
                    k.parse::<usize>().is_ok() && id.strip_suffix(')').is_some_and(|x| x.len() == 8)
                })
        })
        .map(str::to_owned)
        .collect()
}

/// The string `create` printed on stderr after `head`.
fn plate_after(text: &str, head: &str) -> String {
    text.lines()
        .find_map(|l| l.split_once(head).map(|(_, s)| s.trim().to_owned()))
        .unwrap_or_else(|| panic!("no {head:?} in:\n{text}"))
}

/// The tokens of a command: split at spaces outside double quotes, the
/// quotes dropped.
fn tokens(span: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in span.chars() {
        match ch {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !cur.is_empty() {
                    v.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        v.push(cur);
    }
    v
}

/// Runs the first backticked command of `line` that starts with `head`,
/// each token that is one of `subs`' placeholders replaced by its values.
fn run_printed(line: &str, head: &str, subs: &[(&str, Vec<String>)]) -> Output {
    let line = &crate::seeds_stdin::old_form(line);
    let start = line
        .find(&format!("`{head}"))
        .unwrap_or_else(|| panic!("no `{head}` in:\n{line}"))
        + 1;
    let span = &line[start..];
    let span = &span[..span.find('`').expect("closing backtick")];
    let mut args = Vec::new();
    for t in tokens(span).into_iter().skip(1) {
        match subs.iter().find(|(k, _)| *k == t) {
            Some((_, v)) => args.extend(v.iter().cloned()),
            None => args.push(t),
        }
    }
    mr(&args)
}

/// The words of the child of `root` at `letter` on mainnet (no passphrase).
fn child_words(root: &'static root_fixtures::FixtureRoot, letter: char) -> String {
    child_seed(root, letter, Network::Main, "", "")
        .words_text()
        .to_string()
}

/// The fresh record of root `root`'s child `letter` at seat `seat`.
fn child_record(root: &'static root_fixtures::FixtureRoot, letter: char, seat: usize) -> String {
    record(
        &child_seed(root, letter, Network::Main, "", ""),
        seat,
        Network::Main,
    )
}

/// J1's T20 values: the line, the card, the seeds and the fresh records.
struct J1Run {
    o: Output,
    card: Vec<String>,
    line: String,
    seeds: Vec<String>,
    keys: Vec<String>,
}

fn j1_run() -> J1Run {
    let o = run_main(root_fixtures::j1());
    let c = checklist(&o);
    let line = c[at(&c, "after `create`, export each seat's key again")].clone();
    J1Run {
        card: card_strings(&o),
        line,
        seeds: vec![child_words(&FX1, 'B'), child_words(&FX1, 'D')],
        keys: vec![child_record(&FX1, 'B', 0), child_record(&FX1, 'D', 1)],
        o,
    }
}

impl J1Run {
    /// The printed T20 command run with `seeds` and `keys`.
    fn t20(&self, seeds: &[String], keys: &[String]) -> Output {
        run_t20(&self.line, &self.card, seeds, keys)
    }
}

/// A printed T20 line's command, run with `seeds` and `keys` for `card`.
fn run_t20(line: &str, card: &[String], seeds: &[String], keys: &[String]) -> Output {
    run_printed(
        line,
        "mr verify MR1_CARD",
        &[
            ("MR1_CARD", card.to_vec()),
            ("SEEDS_YOU_HOLD", seeds.to_vec()),
            ("KEY_1", keys.to_vec()),
            ("KEY_2", Vec::new()),
        ],
    )
}

/// A creator-only `--root` run with no heir: seven seats, root FX2.
fn no_heir() -> Journey {
    Journey {
        template: "wsh(multi(4,@0,@1,@2,@3,@4,@5,@6))".into(),
        shapes_file: None,
        roots: vec![&FX2],
        roles: vec!["alice=creator:B,C,D,E,F,G,H".into()],
        seat_map: "B,C,D,E,F,G,H".into(),
        keys: Vec::new(),
        extra_args: Vec::new(),
    }
}

/// J8 as a run can take it: J1's roles and root plus Carol, heir of her own
/// seed K (in no mask) at seat @2. (The plan's `j8` is J3's card with root
/// FX2, whose mask lists G, which Carol's seat does not take: refused.)
fn j8() -> Journey {
    Journey {
        template:
            "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),older(52560)))))"
                .into(),
        roles: vec![
            "alice=creator:B,D".into(),
            "bob=heir:D".into(),
            "carol=heir:K".into(),
        ],
        seat_map: "B,D,K".into(),
        ..root_fixtures::j1()
    }
}

/// A `create` run without `--root`: J1's template and roles, keys from the
/// children's records.
fn non_root_run() -> Output {
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_with_stdin(&j.create_args(NET, false), "");
    code(&o, 0);
    o
}

// ---- (9a), (9b), (9c): T20's form in `unengraved_lines` -------------------------

#[test]
fn fi_checklist_t20_root_opening_and_set_id() {
    // Spec §6 L19347-19356: in a `--root` run the first line's opening reads
    // "… and the `verify` line below passes", followed by T20's form, whose
    // command keeps `--set-id <id>` after `--network`.
    let r = j1_run();
    let c = checklist(&r.o);
    let id = set_id_of(&r.o);
    assert_eq!(c[0], ROOT_OPENING, "{c:#?}");
    let t = at(&c, "after `create`, export each seat's key again");
    assert!(t > 0, "{c:#?}");
    assert_eq!(c[t], t20(NET, &id, &ptr("When a day-0 check fails")));
    assert_text(
        &c.join("\n"),
        &t20(NET, &id, &ptr("When a day-0 check fails")),
    );
    assert!(
        c[t].contains(&format!("--network {NET} --set-id {id} --seeds")),
        "{}",
        c[t]
    );
    // The line it replaces is not printed.
    for l in &c {
        assert!(
            !l.starts_with("this set is unrecoverable until this card is engraved and `mr verify"),
            "{l}"
        );
    }
    // The same line, from the codec: the first line after the set id.
    let u = mr_codec::guard::unengraved_lines(&unengraved(true));
    assert_eq!(u[0], "set id a1b2c3d4e5f60718");
    assert_eq!(u[1], ROOT_OPENING);
}

#[test]
fn fi_checklist_t20_seeds_placeholder_names_other_seeds() {
    // Spec §7 L20878 (J1c, B5's SB4-I1 variant): the `--seeds` placeholder
    // names every other seed the role lists that has no passphrase of its
    // own, C here, a seed no root made.
    let o = run_main(root_fixtures::j1c());
    let c = checklist(&o);
    let id = set_id_of(&o);
    let t = &c[at(&c, "after `create`, export each seat's key again")];
    assert_eq!(*t, t20(NET, &id, &ptr("When a day-0 check fails")));
    assert_text(
        &c.join("\n"),
        &t20(NET, &id, &ptr("When a day-0 check fails")),
    );
    assert!(t.contains("--seeds -"), "{t}");
    assert!(t.contains("every other seed your role lists:"), "{t}");
    assert!(
        t.contains("every word set `mr child` printed for this card"),
        "{t}"
    );
}

#[test]
fn fi_checklist_t20_never_leave_a_seed_out() {
    // Spec §7 L20889 (review B6 WB6-M2): "Never leave a seed out of
    // `--seeds` to make this line pass" follows "Deposit nothing until it
    // passes", and is built in `unengraved_lines`, never in
    // `bundle_checklist`.
    let sentence = "Never leave a seed out of `--seeds` to make this line pass.";
    let r = j1_run();
    let id = set_id_of(&r.o);
    assert_text(&r.line, &t20(NET, &id, &ptr("When a day-0 check fails")));
    let a = r
        .line
        .find("Deposit nothing until it passes.")
        .expect("deposit sentence");
    let b = r.line.find(sentence).expect("the safety sentence");
    assert!(a < b, "{}", r.line);
    // The codec: `unengraved_lines` of a root run holds it; a run without
    // `--root` and `bundle_checklist` do not.
    let root = unengraved_lines(&unengraved(true)).join("\n");
    assert!(root.contains(sentence), "{root}");
    let plain = unengraved_lines(&unengraved(false)).join("\n");
    assert!(!plain.contains("Never leave a seed out"), "{plain}");
    let entries = [mr_codec::header::BundleEntry::Card {
        set_id_prefix: 0x3f2a_9c01,
    }];
    let bundle = bundle_checklist(&entries).join("\n");
    assert!(!bundle.contains("Never leave a seed out"), "{bundle}");
}

/// A codec `Unengraved` for the direct rows.
fn unengraved(root: bool) -> Unengraved {
    Unengraved {
        set_id: "a1b2c3d4e5f60718".into(),
        digest: "0011223344556677".into(),
        extra_plate_seeds: vec!['B'],
        non_english: Vec::new(),
        replaces_set: false,
        network: Network::Main,
        passphrase_seeds: Vec::new(),
        closed_heirs: false,
        sealed_heir: false,
        executor_heir: false,
        untied_possible: false,
        device_record: false,
        keys_may_be_empty: false,
        zero_seats: Vec::new(),
        root,
        new_roles: false,
        seedless_creator: false,
        one_seed_card: false,
    }
}

#[test]
fn fi_checklist_non_root_lines_unchanged() {
    // Spec §6 L19356 (guard; passes at RED): a run without `--root` prints
    // §6 "Unengraved sets"' lines as before: the first line with its
    // `mr verify … passes`, the co-signer line, the record line; none of
    // root mode's texts. Item (9a) scopes this to those lines, not to the
    // whole checklist (the signer-screen line moves).
    let o = non_root_run();
    let c = checklist(&o);
    let id = set_id_of(&o);
    assert_eq!(c[0], today_first_line(NET, &id), "{c:#?}");
    assert!(
        c[1].starts_with("each co-signer, and each heir whose card is open, runs `mr verify MR1_CARD --network main --seeds - --keys THEIR_KIT_MK1_PLATES"),
        "{c:#?}"
    );
    assert!(
        c.iter()
            .any(|l| l.starts_with("record the set id ") && l.contains("before the first deposit")),
        "{c:#?}"
    );
    assert!(
        c.iter().any(|l| l
            == "`verify --keys` is part of minting for every card: it checks the plates against the card"),
        "{c:#?}"
    );
    for l in &c {
        assert!(l != ROOT_OPENING, "{l}");
        assert!(l != WORDS_PREFIX, "{l}");
        assert!(!l.contains("Never leave a seed out"), "{l}");
        assert!(!l.contains("SEEDS_YOU_HOLD every word set"), "{l}");
    }
    // The codec's lines for a run without `--root` are today's.
    let u = unengraved_lines(&unengraved(false));
    assert_eq!(u[1], today_first_line(NET, "a1b2c3d4e5f60718"));
}

#[test]
fn fi_checklist_non_root_has_no_t23() {
    // Spec §7 L20895 (guard; passes at RED): "a non-root run's checklist
    // contains no 'if this root was made'".
    let o = non_root_run();
    for l in checklist(&o) {
        assert!(!l.contains("if this root was made"), "{l}");
    }
}

// ---- the words prefix, the order, the screen lines --------------------------------

#[test]
fn fi_checklist_words_prefix_before_typing_lines() {
    // Spec §5c L13783, §7 L22342: the words prefix is printed before every
    // checklist line that types words (T20, the extras lines, the heir
    // plate checks); the signer-screen lines and the destroy line do not
    // follow it. J1: T20, two extras lines (seeds B and D), one heir check.
    let r = j1_run();
    let c = checklist(&r.o);
    let typing: Vec<usize> = (0..c.len())
        .filter(|i| {
            c[*i].starts_with("after `create`, export each seat's key again")
                || c[*i].starts_with(
                    "run `mr verify MR1_CARD --network main --seeds - --keys \"EXTRA_PLATE_1\"",
                )
                || c[*i].starts_with("before sealing ")
        })
        .collect();
    assert_eq!(typing.len(), 4, "{c:#?}");
    for i in &typing {
        assert!(*i > 0 && c[*i - 1] == WORDS_PREFIX, "line {i}: {c:#?}");
    }
    assert_eq!(
        c.iter().filter(|l| *l == WORDS_PREFIX).count(),
        typing.len(),
        "{c:#?}"
    );
    let first_screen = at(&c, "before the first deposit to shape");
    assert!(c[first_screen - 1] != WORDS_PREFIX, "{c:#?}");
    assert!(
        c.last().is_some_and(|l| !l.is_empty()) && c[c.len() - 2] != WORDS_PREFIX,
        "{c:#?}"
    );
}

#[test]
fn fi_checklist_signer_screen_line_per_shape() {
    // Spec §7 L20928: the signer-screen line once per shape, "before the
    // first deposit to shape <k> (id <x>), register shape <k>'s policy on a
    // signer and check its first `mr address --shape <k>` on the screen",
    // after every `verify` line. J3 (three shapes) and the K = 1 form.
    let o = run_main(root_fixtures::j3());
    let c = checklist(&o);
    let labels = shape_labels(&o);
    assert_eq!(labels.len(), 3, "{labels:?}");
    let screens: Vec<usize> = (0..c.len())
        .filter(|i| c[*i].starts_with("before the first deposit to shape"))
        .collect();
    assert_eq!(screens.len(), 3, "{c:#?}");
    for (k, i) in screens.iter().enumerate() {
        assert_eq!(c[*i], screen(k, &labels[k]), "{c:#?}");
    }
    let last_verify = (0..c.len())
        .rev()
        .find(|i| c[*i].contains("`mr verify"))
        .expect("a verify line");
    assert!(last_verify < screens[0], "{c:#?}");
    // K = 1, with and without `--root`: "shape 0 (id …)".
    for o in [run_main(root_fixtures::j1()), non_root_run()] {
        let c = checklist(&o);
        let labels = shape_labels_k1(&o);
        let screens: Vec<&String> = c
            .iter()
            .filter(|l| l.starts_with("before the first deposit to shape"))
            .collect();
        assert_eq!(screens.len(), 1, "{c:#?}");
        assert_eq!(*screens[0], screen(0, &labels), "{c:#?}");
        for l in &c {
            assert!(
                !l.contains("register the policy on a signer"),
                "the old signer line is still printed: {l}"
            );
        }
    }
}

/// A one-shape card's label, "shape 0 (id x)", from the card itself.
fn shape_labels_k1(o: &Output) -> String {
    let c = mr_codec::chunked::decode_strings(&card_strings(o), Network::Main)
        .expect("the card decodes");
    c.shape(0).expect("shape 0").label()
}

#[test]
fn fi_checklist_root_order_destroy_line_last() {
    // Spec §7 L22343-22347, §5c L13783: in a `--root` run the destroy line
    // is the checklist's very last line, after every `verify` line and the
    // signer-screen lines, on a no-heir card too; a run without `--root`
    // has none.
    let destroy = format!("{DESTROY_LINE_BODY}{}", ptr("The first sitting"));
    for o in [
        run_main(root_fixtures::j1()),
        run_main(root_fixtures::j3()),
        run_main(no_heir()),
    ] {
        let c = checklist(&o);
        assert_eq!(c.last(), Some(&destroy), "{c:#?}");
        assert_text(&c.join("\n"), &destroy);
        let last_verify = (0..c.len())
            .rev()
            .find(|i| c[*i].contains("`mr verify"))
            .expect("a verify line");
        let screens: Vec<usize> = (0..c.len())
            .filter(|i| c[*i].starts_with("before the first deposit to shape"))
            .collect();
        assert!(!screens.is_empty(), "{c:#?}");
        assert!(last_verify < screens[0], "{c:#?}");
        assert_eq!(*screens.last().unwrap(), c.len() - 2, "{c:#?}");
    }
    for l in checklist(&non_root_run()) {
        assert!(!l.starts_with("destroy nothing until T8"), "{l}");
    }
}

#[test]
fn fi_checklist_heir_plate_check_and_rerun_branch() {
    // Spec §7 L20933-20942: for every heir seat whose words this run
    // printed, after the words prefix, "before sealing <name>'s bag: `mr
    // verify MR1_CARD --network <net> --set-id <id> --seeds <NAME>_PLATE
    // --keys <that bag's mk1 plates>`", and, after the check, the re-run
    // branch. J1 (Bob) and J3 (Bob and Carol).
    let p = ptr("When a day-0 check fails");
    let o = run_main(root_fixtures::j1());
    let c = checklist(&o);
    let id = set_id_of(&o);
    let i = at(&c, "before sealing bob's bag");
    assert_eq!(c[i], heir_check("bob", NET, &id));
    assert_eq!(c[i - 1], WORDS_PREFIX);
    assert_eq!(c[i + 1], heir_rerun("bob", &p));
    assert_text(&c.join("\n"), &heir_rerun("bob", &p));
    let o = run_main(root_fixtures::j3());
    let c = checklist(&o);
    let id = set_id_of(&o);
    for name in ["bob", "carol"] {
        let i = at(&c, &format!("before sealing {name}'s bag"));
        assert_eq!(c[i], heir_check(name, NET, &id));
        assert_eq!(c[i + 1], heir_rerun(name, &p));
    }
    // A creator-only run has no heir plate to check.
    for l in checklist(&run_main(no_heir())) {
        assert!(!l.starts_with("before sealing "), "{l}");
    }
}

#[test]
fn fi_checklist_t8_line() {
    // Spec §7 *Root mode: day-0 checks*: T8, per root, in the checklist,
    // naming that root's `--letters` (W-14 stage 1); J1 (one root, FX1 {B,
    // D}) and J3b (two roots, FX3 {B, C, D, G, H} and FX4 {E, F}, one line
    // each in root order).
    let p = ptr("When a day-0 check fails");
    let o = run_main(root_fixtures::j1());
    let c = checklist(&o);
    assert_text(&c.join("\n"), &t8(1, NET, "B,D", &p));
    assert!(c.contains(&t8(1, NET, "B,D", &p)), "{c:#?}");
    // Run what you print: the T8 command, MR1_CARD the card's strings,
    // root 1's plate at its prompt: exit 0.
    let line = &c[at(
        &c,
        "on the offline computer, with root 1 read from its plate",
    )];
    let plate = plate_after(&err(&o), "root 1's plate: engrave this ms1 string:");
    let card_subs = [("MR1_CARD", card_strings(&o))];
    let args = printed_args(line, "mr child --check", &card_subs);
    let r = run_with_stdin(&args, &format!("{plate}\n\n\n\n"));
    code(&r, 0);
    let o = run_main(root_fixtures::j3b());
    let c = checklist(&o);
    let a = c
        .iter()
        .position(|l| *l == t8(1, NET, "B,C,D,G,H", &p))
        .expect("T8 of root 1");
    let b = c
        .iter()
        .position(|l| *l == t8(2, NET, "E,F", &p))
        .expect("T8 of root 2");
    assert!(a < b, "{c:#?}");
    assert_text(&c.join("\n"), &t8(2, NET, "E,F", &p));
    for (k, head) in [
        (1, "root 1's plate: engrave this ms1 string:"),
        (2, "root 2's plate: engrave this ms1 string:"),
    ] {
        let line = &c[at(
            &c,
            &format!("on the offline computer, with root {k} read from its plate"),
        )];
        let plate = plate_after(&err(&o), head);
        let args = printed_args(line, "mr child --check", &[("MR1_CARD", card_strings(&o))]);
        code(&run_with_stdin(&args, &format!("{plate}\n\n\n\n")), 0);
    }
}

// ---- the printed commands, run -----------------------------------------------------

#[test]
fn fi_checklist_t20_one_word_wrong_and_right() {
    // Spec §7 L20875: T20 passes when it exits 0 and prints, for the seat,
    // a line beginning `record 1 → seat @0`. A signer loaded with one word
    // wrong gives a key the card does not hold: exit 1, the seating-rule
    // line. Run as printed.
    let r = j1_run();
    let ok = r.t20(&r.seeds, &r.keys);
    code(&ok, 0);
    assert!(
        out(&ok)
            .lines()
            .any(|l| l.starts_with("record 1 → seat @0")),
        "{}",
        out(&ok)
    );
    // Seed B's last word wrong: the same entropy but for its last three
    // bits (the checksum word changes with it).
    let words = child_seed(&FX1, 'B', Network::Main, "", "").words_text();
    let mut e = mr_codec::root::words_entropy(&words).expect("entropy");
    let last = e.len() - 1;
    e[last] ^= 1;
    let wrong = mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &e, "")
        .expect("a seed");
    assert_ne!(wrong.words_text().to_string(), words.to_string());
    let keys = vec![record(&wrong, 0, Network::Main), r.keys[1].clone()];
    let bad = r.t20(&r.seeds, &keys);
    code(&bad, 1);
    has(&bad, "the seating rule fails");
}

#[test]
fn fi_checklist_t20_zero_record_written_and_left() {
    // Spec §7 L20884: a signer export with no fingerprint (written
    // `00000000` for `create`): written with the fingerprint `create`
    // printed, T20 exits 0; left at `00000000`, it exits 1.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let seed_b = child_seed(&FX1, 'B', Network::Main, "", "");
    let fp = seed_b.master_fingerprint().to_string();
    let zero = record(&seed_b, 0, Network::Main).replace(&format!("[{fp}/"), "[00000000/");
    assert!(zero.starts_with("[00000000/"), "{zero}");
    j.keys[0] = format!("@0={zero}");
    let o = run_keys(&j, 0);
    // `create` names the fingerprint to write in its place.
    has(
        &o,
        &format!("the key's fingerprint 00000000 is replaced by root 1's child B's {fp}"),
    );
    let c = checklist(&o);
    let line = &c[at(&c, "after `create`, export each seat's key again")];
    let card = card_strings(&o);
    let seeds = vec![child_words(&FX1, 'B'), child_words(&FX1, 'D')];
    let written = vec![
        record(&seed_b, 0, Network::Main),
        child_record(&FX1, 'D', 1),
    ];
    let right = run_t20(line, &card, &seeds, &written);
    code(&right, 0);
    let left = vec![zero.clone(), child_record(&FX1, 'D', 1)];
    let wrong = run_t20(line, &card, &seeds, &left);
    code(&wrong, 1);
}

#[test]
fn fi_checklist_t20_heir_word_set_omitted_exit_1() {
    // Spec §7 L20921: "Omitting an heir's word set gives exit 1, so the
    // line lists every printed set". The heir's seat is filled by his word
    // set alone (his signer is not at the creator's sitting, so no record of
    // his seat is given): with seed D left out of `--seeds` the seat stays
    // empty and T20 exits 1; with both sets it exits 0.
    let r = j1_run();
    let keys = &r.keys[..1];
    let omitted = r.t20(&r.seeds[..1], keys);
    code(&omitted, 2);
    let both = r.t20(&r.seeds, keys);
    code(&both, 0);
    assert!(
        out(&both)
            .lines()
            .any(|l| l.starts_with("record 1 → seat @0")),
        "{}",
        out(&both)
    );
}

#[test]
fn fi_checklist_t20_j8_heir_passphrase_seed_reexported_without_it() {
    // Spec §7 L20863-20868 (RF9-I4): J8, Carol's own seed K with a
    // passphrase on her signer, exported again without it: exit 1, and
    // T20's line carries "never wipe a signer that holds someone else's
    // seed" and no other "wipe".
    let mut j = j8();
    let mut run = KeyRun::default();
    run.signer_passphrase.insert(2, "carol's habit".into());
    run.own_seed.push(2);
    j.keys_for(Network::Main, "", &run);
    let o = run_keys(&j, 0);
    let c = checklist(&o);
    let id = set_id_of(&o);
    let line = c[at(&c, "after `create`, export each seat's key again")].clone();
    assert_eq!(line, t20(NET, &id, &ptr("When a day-0 check fails")));
    assert_text(
        &c.join("\n"),
        &t20(NET, &id, &ptr("When a day-0 check fails")),
    );
    assert_eq!(line.matches("wipe").count(), 1, "{line}");
    assert!(
        line.contains("never wipe a signer that holds someone else's seed"),
        "{line}"
    );
    // Her signer exports again without the passphrase: the key differs.
    let card = card_strings(&o);
    let seeds = vec![child_words(&FX1, 'B'), child_words(&FX1, 'D')];
    let keys = vec![
        child_record(&FX1, 'B', 0),
        child_record(&FX1, 'D', 1),
        record(&own_seed('K', 2, ""), 2, Network::Main),
    ];
    let bad = run_t20(&line, &card, &seeds, &keys);
    code(&bad, 1);
}

#[test]
fn fi_checklist_t8_root_plate_as_ms1_and_words() {
    // Spec §7 *Root mode: day-0 checks*: T8 as printed, `mr child --check
    // --network <net> --letters <letters> MR1_CARD` (W-14 stage 1; J1's
    // FX1 {B, D}: `--letters B,D`), the root plate typed at its prompt as
    // its ms1 string (or its words): exit 0.
    let r = j1_run();
    let c = checklist(&r.o);
    let line = &c[at(
        &c,
        "on the offline computer, with root 1 read from its plate",
    )];
    assert_eq!(*line, t8(1, NET, "B,D", &ptr("When a day-0 check fails")));
    let plate = plate_after(&err(&r.o), "root 1's plate: engrave this ms1 string:");
    assert!(plate.starts_with("ms1"), "{plate}");
    let card_subs = [("MR1_CARD", r.card.clone())];
    for typed in [plate.clone(), FX1.words.to_owned()] {
        let args = printed_args(line, "mr child --check", &card_subs);
        assert_eq!(
            &args[..5],
            ["child", "--check", "--network", NET, "--letters"]
        );
        assert_eq!(args[5], "B,D");
        let o = run_with_stdin(&args, &format!("{typed}\n\n\n\n"));
        code(&o, 0);
        for l in ['B', 'D'] {
            has(&o, &format!("letter {l}: matched"));
        }
    }
    assert_eq!(
        plate,
        root_plate_string(&mr_codec::root::read_root(1, FX1.words).unwrap()).unwrap()
    );
}

/// The arguments of a printed command (without the leading `mr`).
fn printed_args(line: &str, head: &str, subs: &[(&str, Vec<String>)]) -> Vec<String> {
    let start = line
        .find(&format!("`{head}"))
        .unwrap_or_else(|| panic!("no `{head}` in:\n{line}"))
        + 1;
    let span = &line[start..];
    let span = &span[..span.find('`').expect("closing backtick")];
    let mut args = Vec::new();
    for t in tokens(span).into_iter().skip(1) {
        match subs.iter().find(|(k, _)| *k == t) {
            Some((_, v)) => args.extend(v.iter().cloned()),
            None => args.push(t),
        }
    }
    args
}

#[test]
fn fi_checklist_j1_heir_plate_check_passes() {
    // Spec §7 L20933 (J1): the heir plate check as printed, run with Bob's
    // plate string (stderr) as `<NAME>_PLATE` and the bag's key for seat @0
    // as `--keys`: exit 0, seat @1 filled by his plate's seed.
    let r = j1_run();
    let c = checklist(&r.o);
    let line = &c[at(&c, "before sealing bob's bag")];
    let plate = plate_after(
        &err(&r.o),
        "kit bob, ms1 plate of D: engrave this ms1 string:",
    );
    assert!(plate.starts_with("ms1"), "{plate}");
    let o = run_printed(
        line,
        "mr verify MR1_CARD",
        &[
            ("MR1_CARD", r.card.clone()),
            ("BOB_PLATES", vec![plate]),
            ("BOB_BAG_MK1_PLATE_1", vec![r.keys[0].clone()]),
            ("BOB_BAG_MK1_PLATE_2", Vec::new()),
        ],
    );
    code(&o, 0);
    assert!(
        out(&o).lines().any(|l| l.starts_with("record 1 → seat @0")),
        "{}",
        out(&o)
    );
    lacks(&o, "the seating rule fails");
}

#[test]
fn fi_checklist_remake_after_t20_failure_same_strings() {
    // Spec §7 L20953-20965 (J1c, B5's SB4-I1 variant): seed C, no root made
    // it, its signer loaded with a passphrase before its first export, so
    // the card declares that signer's fingerprint. T20 with C's words in
    // `--seeds` exits 1; the card, the heir plate and the extras destroyed,
    // `create --root -` run again on the same root and passphrase with `--keys
    // @2=` a record of C exported with no passphrase prints the same root
    // plate and the same heir plate, T8 exits 0 on the kept root plate, and
    // T20 with C's words in `--seeds` exits 0 with a `record` line for seat
    // @2 (the re-run is the same first card).
    let mut first = root_fixtures::j1c();
    let mut slip = KeyRun::default();
    slip.signer_passphrase.insert(2, "slip".into());
    first.keys_for(Network::Main, "", &slip);
    let o1 = run_keys(&first, 0);
    let c1 = checklist(&o1);
    let line1 = c1[at(&c1, "after `create`, export each seat's key again")].clone();
    let seeds = vec![
        child_words(&FX1, 'B'),
        child_words(&FX1, 'D'),
        own_seed('C', 2, "").words_text().to_string(),
    ];
    let slipped = record(&own_seed('C', 2, "slip"), 2, Network::Main);
    let keys = vec![
        child_record(&FX1, 'B', 0),
        child_record(&FX1, 'D', 1),
        slipped.clone(),
    ];
    let failed = run_t20(&line1, &card_strings(&o1), &seeds, &keys);
    code(&failed, 1);
    // Without C in `--seeds` the same run exits 0 (the gap B4 had).
    code(&run_t20(&line1, &card_strings(&o1), &seeds[..2], &keys), 0);
    // The re-run: the same inputs but `--keys @2=` a clean record of C.
    let mut again = root_fixtures::j1c();
    again.keys_from_children(Network::Main, "");
    let o2 = run_keys(&again, 0);
    for head in [
        "root 1's plate: engrave this ms1 string:",
        "kit bob, ms1 plate of D: engrave this ms1 string:",
    ] {
        assert_eq!(plate_after(&err(&o1), head), plate_after(&err(&o2), head));
    }
    let c2 = checklist(&o2);
    let t8_line = &c2[at(
        &c2,
        "on the offline computer, with root 1 read from its plate",
    )];
    // T8 names root 1's letters (W-14 stage 1; J1c's FX1 {B, D}).
    assert_eq!(
        *t8_line,
        t8(1, NET, "B,D", &ptr("When a day-0 check fails"))
    );
    let plate = plate_after(&err(&o2), "root 1's plate: engrave this ms1 string:");
    let args = printed_args(
        t8_line,
        "mr child --check",
        &[("MR1_CARD", card_strings(&o2))],
    );
    code(&run_with_stdin(&args, &format!("{plate}\n\n\n\n")), 0);
    let line2 = &c2[at(&c2, "after `create`, export each seat's key again")];
    let clean = vec![
        child_record(&FX1, 'B', 0),
        child_record(&FX1, 'D', 1),
        record(&own_seed('C', 2, ""), 2, Network::Main),
    ];
    let passed = run_t20(line2, &card_strings(&o2), &seeds, &clean);
    code(&passed, 0);
    assert!(
        out(&passed).lines().any(|l| l.contains("→ seat @2")),
        "{}",
        out(&passed)
    );
}

// ---- FIX xr create shapes (xhigh review s11 I-2 and its class) ------------

/// J1 on signet, keys from the children's records, `--root` when `root`:
/// the run (exit 0), its card, seeds B and D as `mr child` prints their
/// words, and their fresh records.
fn j1_signet(root: bool) -> (Output, Vec<String>, Vec<String>, Vec<String>) {
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Signet, "");
    let o = run_with_stdin(&j.create_args("signet", root), &j.stdin(&[""]));
    code(&o, 0);
    let seed = |l: char| child_seed(&FX1, l, Network::Signet, "", "");
    let words = ['B', 'D']
        .iter()
        .map(|l| seed(*l).words_text().to_string())
        .collect();
    let keys = [('B', 0), ('D', 1)]
        .iter()
        .map(|(l, i)| record(&seed(*l), *i, Network::Signet))
        .collect();
    let card = card_strings(&o);
    (o, card, words, keys)
}

/// Runs `line`'s `mr verify MR1_CARD` command as printed, SEEDS_YOU_HOLD one
/// value: `words` joined by "," when the line names that separator, else
/// by a space (the words as `mr child` printed them). Asserts exit 0.
fn seeds_you_hold_as_printed(line: &str, card: &[String], words: &[String], keys: &[String]) {
    let sep = if line.contains("one seed per line") {
        ","
    } else {
        " "
    };
    let v = run_printed(
        line,
        "mr verify MR1_CARD",
        &[
            ("MR1_CARD", card.to_vec()),
            ("SEEDS_YOU_HOLD", vec![words.join(sep)]),
            ("KEY_1", keys.to_vec()),
            ("KEY_2", Vec::new()),
        ],
    );
    assert_eq!(
        v.status.code(),
        Some(0),
        "the command, filled as its line says (SEEDS_YOU_HOLD in one pair of quotes, separator {sep:?}), is refused:\nline: {line}\nstderr: {}",
        err(&v)
    );
}

#[test]
fn fi_checklist_t20_seeds_you_hold_names_its_separator() {
    // Spec §6 *Unengraved sets* and §7 `create` *Root mode: day-0 checks*
    // (FIX xr create shapes item 6): T20's SEEDS_YOU_HOLD, one pair of
    // quotes, names its separator. J1: the creator holds B and D, both
    // root-made, so it is two word sets.
    let (o, card, words, keys) = j1_signet(true);
    let c = checklist(&o);
    let line = c[at(&c, "after `create`, export each seat's key again")].clone();
    seeds_you_hold_as_printed(&line, &card, &words, &keys);
}

#[test]
fn fi_checklist_non_root_seeds_you_hold_names_its_separator() {
    // Spec §6 *Unengraved sets* (FIX xr create shapes item 7, the class of
    // s11 I-2): without `--root` the first line's SEEDS_YOU_HOLD names its
    // separator. J1's card made without `--root`: the creator's role lists
    // B and D, so it is two seeds.
    let (o, card, words, keys) = j1_signet(false);
    let c = checklist(&o);
    let line = c[at(&c, "this set is unrecoverable until this card is engraved")].clone();
    seeds_you_hold_as_printed(&line, &card, &words, &keys);
}
