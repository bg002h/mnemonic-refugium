//! Fold J, slice J1: `mr procedure`, `mr --help`'s fold J pages, `--room`'s
//! help and `create`'s slot-table line (spec §5d *Kit notes and pages*, §5a,
//! §7 `create`, §7 `mr procedure`; TRACE section "Fold J, slice J1"; plan
//! `design/PLAN_build_fold-j1.md`, step P). Every expected text is copied
//! from the spec, never taken from `mr_codec`.

use crate::m11_common::{code, err, mr, out};
use crate::root_fixtures::{own_seed, record, tip_args, write_shapes_file};
use mr_codec::Network;

/// `mr procedure`'s 27 lines (spec §5d: "If a seat's key is in doubt", the
/// thirteen §5c sections in their order, then the three fold J pages; spec
/// §5e: then J2's three pages; spec §5f: then J3's seven pages; each name
/// the title in lower case, every run of other characters one "-").
const LIST: [&str; 27] = [
    "if-a-seat-s-key-is-in-doubt: If a seat's key is in doubt",
    "the-offline-computer: The offline computer",
    "choosing-a-root-passphrase: Choosing a root passphrase",
    "the-first-sitting: The first sitting",
    "when-create-refuses-a-root: When create refuses a root",
    "when-a-day-0-check-fails: When a day-0 check fails",
    "where-each-item-is-stored: Where each item is stored",
    "restoring-from-the-root-plate: Restoring from the root plate",
    "re-minting-a-lost-card: Re-minting a lost card",
    "recovery-without-mr: Recovery without mr",
    "rehearsing-the-root: Rehearsing the root",
    "rehearsing-a-seed-s-passphrase: Rehearsing a seed's passphrase",
    "a-forgotten-passphrase: A forgotten passphrase",
    "an-heir-spending: An heir spending",
    "for-a-co-signer: For a co-signer",
    "for-an-heir: For an heir",
    "the-journal: The journal",
    "adding-a-person-addendum: Adding a person (addendum)",
    "replacing-a-seat: Replacing a seat",
    "a-new-set-when-letters-run-out: A new set when letters run out",
    "something-is-lost-or-stolen-first-steps: Something is lost or stolen: first steps",
    "a-seed-plate-or-signer-is-stolen: A seed plate or signer is stolen",
    "the-root-plate-is-stolen: The root plate is stolen",
    "a-card-copy-or-an-mk1-plate-copy-is-lost-or-stolen: A card copy or an mk1 plate copy is lost or stolen",
    "a-lost-item-kept-as-lost: A lost item, kept as lost",
    "an-heir-finds-a-chain-in-the-kit: An heir finds a chain in the kit",
    "the-journal-first-pages: The journal: first pages",
];

/// AT19, `--room`'s help (spec §7 `create`), its `\"` read as `"`.
const AT19: &str = "The slots kept for later shapes (create's default 16, upgrade's 0). Above 0, every kit keeps every later card of this set, and `mr` prints \"this set may have addenda\" wherever the card is read. At 0 no addendum can be made: any later shape or seat needs a full move (a room successor; never a new first card from these seeds at round 0, which repeats this set's keys). Keep the default unless you have a reason to change it, such as: on `create`, 0 when no later shape or person will ever be added to this set (no \"may have addenda\" line, no later cards to keep); more than 16 when you expect later shapes to need more (a shape takes up to 32 slots, a card at most 256 in all, its own shapes' slots included, and a chain at most 8 shapes); on `upgrade`, more than 0 when you may add a shape or person later (refused unless the md1 card uses the Refugium path convention)";

/// §5a's slot-table line from fold J, slice J1.
const SLOT_LINE: &str = "the slot table can never change for this set: a new slot needs a new shape, on an addendum card while the set has room, or a room successor or a new set on new origin paths (new mk1 plates and a new card, §4, §5d)";

/// §5a's slot-table line before fold J.
const OLD_SLOT_LINE: &str = "the slot table can never change for this set: a new slot needs a new set on new origin paths (new mk1 plates and a new card, §4, §5)";

/// Page `title`'s paragraphs as spec §5d gives them: the bullet "- **\<title\>**
/// (…), body:" and its quoted paragraphs, each kept on the spec's own lines,
/// its indent and outer quote marks removed and every `\"` read as `"`
/// (§5d's pages carry `--seeds -`, errata E92).
fn spec_page(title: &str) -> Vec<String> {
    let spec = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/SPEC_refugium_mr1.md"),
    )
    .expect("spec");
    let lines: Vec<&str> = spec.lines().collect();
    let s = lines
        .iter()
        .position(|l| l.starts_with("### 5d. "))
        .expect("§5d");
    let e = lines
        .iter()
        .position(|l| l.starts_with("### 5e. "))
        .expect("§5e");
    let head = format!("- **{title}** (");
    let at = (s..e)
        .find(|&i| lines[i].starts_with(&head) && lines[i].ends_with("body:"))
        .unwrap_or_else(|| panic!("no page {title:?} in §5d"));
    let mut paras = Vec::new();
    let mut cur: Option<Vec<String>> = None;
    for l in &lines[at + 1..e] {
        let t = l.trim();
        match cur.as_mut() {
            None if t.starts_with('"') => cur = Some(vec![t[1..].to_owned()]),
            None => break,
            Some(c) => c.push(t.to_owned()),
        }
        let c = cur.as_mut().expect("a paragraph");
        let last = c.last().expect("a line").clone();
        if last.ends_with('"') && !last.ends_with("\\\"") {
            *c.last_mut().expect("a line") = last[..last.len() - 1].to_owned();
            let p = c
                .iter()
                .map(|x| x.replace("\\\"", "\""))
                .collect::<Vec<_>>()
                .join("\n");
            paras.push(p);
            cur = None;
        }
    }
    assert!(cur.is_none(), "{title}: a paragraph left open");
    paras
}

/// `mr procedure <name>`'s stdout (exit 0).
fn page(name: &str) -> String {
    let o = mr(&["procedure", name]);
    code(&o, 0);
    out(&o).replace("\r\n", "\n")
}

/// Checks page `name` against §5d's `title` and its `n` paragraphs.
fn page_is_spec(name: &str, title: &str, n: usize) {
    let paras = spec_page(title);
    assert_eq!(paras.len(), n, "{title}: paragraphs in §5d");
    assert_eq!(
        page(name),
        format!("{title}\n\n{}\n", paras.join("\n\n")),
        "`mr procedure {name}`"
    );
}

/// `mr --help`'s stdout.
fn help() -> String {
    let o = mr(&["--help"]);
    code(&o, 0);
    out(&o).replace("\r\n", "\n")
}

#[test]
fn fj1_proc_list() {
    // Spec §5d: `mr procedure` prints the list of pages, one line each,
    // "<name>: <title>", in this order.
    let o = mr(&["procedure"]);
    code(&o, 0);
    assert_eq!(out(&o), format!("{}\n", LIST.join("\n")));
    assert_eq!(out(&o).lines().count(), 27);
    assert!(err(&o).is_empty(), "{}", err(&o));
}

#[test]
fn fj1_proc_page_cosigner() {
    // Spec §5d *For a co-signer*: the title, an empty line, then the page's
    // three paragraphs exactly as §5d gives them.
    page_is_spec("for-a-co-signer", "For a co-signer", 3);
}

#[test]
fn fj1_proc_page_heir() {
    page_is_spec("for-an-heir", "For an heir", 2);
}

#[test]
fn fj1_proc_the_journal_page_word_for_word() {
    page_is_spec("the-journal", "The journal", 4);
}

#[test]
fn fj1_proc_unknown_name_usage() {
    // Spec §5d: an unknown name is a usage error, exit 2; a second name is
    // clap's own error, exit 2.
    let o = mr(&["procedure", "nothing"]);
    code(&o, 64);
    assert_eq!(
        err(&o),
        "mr: no procedure page has the name given (argument 1, not echoed): run `mr procedure` for the list\n"
    );
    assert!(!err(&o).contains("nothing"), "{}", err(&o));
    assert!(out(&o).is_empty());
    // Run what it prints: the backticked `mr procedure` lists the pages.
    let printed = err(&o);
    let cmd: Vec<&str> = printed.split('`').nth(1).unwrap().split(' ').collect();
    assert_eq!(cmd[0], "mr");
    let listed = mr(&cmd[1..]);
    code(&listed, 0);
    assert!(out(&listed).contains("for-a-co-signer: For a co-signer"));
    let o = mr(&["procedure", "a", "b"]);
    code(&o, 64);
    assert!(
        err(&o).starts_with("error: unexpected argument"),
        "{}",
        err(&o)
    );
}

#[test]
fn fj1_proc_help_appends_pages() {
    // Spec §5d: `mr --help` prints every page `mr procedure` lists, in the
    // same order, after its list of verbs; spec §5e, §5f: it ends with the
    // three fold J pages J1 adds, then J2's three pages, then J3's seven.
    let help = help();
    let verbs = help.find("Commands:").expect("the verbs");
    let mut from = verbs;
    for line in LIST {
        let name = line.split(": ").next().expect("a name");
        let p = page(name);
        let p = p.trim_end();
        let at = help[from..]
            .find(p)
            .unwrap_or_else(|| panic!("`mr procedure {name}` is not in `mr --help` after {from}"));
        assert!(
            help[..from + at].ends_with("\n\n"),
            "{name}: an empty line before it"
        );
        from += at + p.len();
    }
    let tail: Vec<String> = [
        "for-a-co-signer",
        "for-an-heir",
        "the-journal",
        "adding-a-person-addendum",
        "replacing-a-seat",
        "a-new-set-when-letters-run-out",
        "something-is-lost-or-stolen-first-steps",
        "a-seed-plate-or-signer-is-stolen",
        "the-root-plate-is-stolen",
        "a-card-copy-or-an-mk1-plate-copy-is-lost-or-stolen",
        "a-lost-item-kept-as-lost",
        "an-heir-finds-a-chain-in-the-kit",
        "the-journal-first-pages",
    ]
    .iter()
    .map(|n| page(n).trim_end().to_owned())
    .collect();
    // Errata E105 (R11): the exit-status legend ends the help, after the pages.
    let help = help
        .trim_end()
        .strip_suffix(mr_cli::exit_codes::LEGEND)
        .expect("the legend ends `mr --help` (errata E105)")
        .to_owned();
    assert!(
        help.trim_end().ends_with(&tail.join("\n\n")),
        "J1's three fold J pages, then J2's three, then J3's seven, end the help"
    );
}

#[test]
fn fj1_procedure_verb() {
    // Spec §7 `mr procedure`: the verb exists and `mr --help` lists it.
    let help = help();
    let verbs = &help[help.find("Commands:").expect("the verbs")..];
    let listed = verbs
        .lines()
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .any(|l| l.trim_start().starts_with("procedure "));
    assert!(listed, "`procedure` in the list of verbs:\n{help}");
}

#[test]
fn fj1_room_help_text() {
    // Spec §7 `create` (AT19): `--room`'s help in both forms of help of
    // `create` and `upgrade` is AT19 exactly, and neither says "fold J".
    let squeeze = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    for verb in ["create", "upgrade"] {
        for flag in ["--help", "-h"] {
            let o = mr(&[verb, flag]);
            code(&o, 0);
            let text = squeeze(&out(&o));
            assert_eq!(
                text.matches(AT19).count(),
                1,
                "{verb} {flag}: AT19 once in:\n{}",
                out(&o)
            );
            assert!(!out(&o).contains("fold J"), "{verb} {flag}");
        }
    }
}

#[test]
fn fj1_create_slot_table_line() {
    // Spec §5a: N's run prints the new slot-table line, not the line before
    // fold J. N is TRACE's fixture N (its command here, so this row needs no
    // later card).
    let t = Network::Testnet;
    let shapes = write_shapes_file(
        "template wsh(multi(2,@0,@1,@2))\nslots none\n\ntemplate wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))\nslots none\n",
    );
    let key = |l: char, i: usize| format!("@{i}={}", record(&own_seed(l, i, ""), i, t));
    let mut a: Vec<String> = [
        "create",
        "--network",
        "testnet",
        "--shapes",
        &shapes,
        "--seat-map",
        "B,C,F",
        "--keys",
        &key('B', 0),
        &key('C', 1),
        &key('F', 2),
        "--role",
        "alice=creator:B",
        "--role",
        "bob=heir:C",
        "--role",
        "carol=cosigner:F",
        "--no-other-cards-on-these-paths",
        "--hot-cold-seed",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    a.extend(tip_args("testnet"));
    let o = mr(&a);
    code(&o, 0);
    let text = out(&o);
    // One line per shape's table (K = 2), each ending with it.
    assert_eq!(
        text.lines().filter(|l| l.ends_with(SLOT_LINE)).count(),
        2,
        "{text}"
    );
    assert!(!text.lines().any(|l| l.ends_with(OLD_SLOT_LINE)), "{text}");
}
