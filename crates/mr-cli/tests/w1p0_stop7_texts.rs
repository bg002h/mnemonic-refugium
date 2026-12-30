//! W1 phase 0 (`design/SPEC_mr_sitting.md` §14.10, B49, E86; plan
//! `design/PLAN_w1_phase0.md` §3): the texts outside a `--root-record` run
//! that said a root child carries no passphrase now say the passphrase it was
//! given, if any (ST-C-05 ... ST-C-19). One row per TRACE row, named as it;
//! each expected text is a literal of the spec's rows, never built by the
//! code under test.

use crate::fj1_common::*;
use crate::fj2_common::*;
use crate::m11_common::{all, code, err, out};
use crate::w14s1_cli::{k_at28_tail, k_root_command};

const GIVEN: &str =
    "the passphrase that seed was given when it was made, or with none if it was given none";

/// The spans of ST-C-09 ... ST-C-19 (id, section, old text, new text), as
/// the spec's rows give them; `fi10_pointer.rs` applies them too. The
/// SEED-WIPE and SEED-LOAD spans are not the spec's: before a signer is
/// wiped or takes a seed, its other seeds are written down elsewhere (the
/// spec owes the errata).
pub(crate) const SPANS: [(&str, &str, &str, &str); 27] = [
    (
        r#"ST-C-09"#,
        r#"Choosing a root passphrase"#,
        r#"no heir needs it (the heirs' plates carry no passphrase)"#,
        r#"no heir needs it (an heir needs only the passphrase their own seed was given, if any)"#,
    ),
    (
        r#"ST-C-10"#,
        r#"Choosing a root passphrase"#,
        r#"5. **The children carry none.** Every word set `mr child` prints is loaded with no passphrase and its keys exported with none."#,
        r#"5. **A child's own passphrase.** Every word set `mr child` prints is loaded with the passphrase that seed was given when it was made, or with none if it was given none, and its keys exported with the same."#,
    ),
    (
        r#"ST-C-11"#,
        r#"When a day-0 check fails"#,
        r#"load the words `mr child` printed with no passphrase, export again"#,
        r#"load the words `mr child` printed with the passphrase that seed was given when it was made, or with none if it was given none, export again"#,
    ),
    (
        r#"ST-C-12"#,
        r#"When a day-0 check fails"#,
        r#"load the words with no passphrase, export again"#,
        r#"load the words with the passphrase that seed was given when it was made, or with none if it was given none, export again"#,
    ),
    (
        r#"ST-C-13"#,
        r#"Restoring from the root plate"#,
        r#"the root's passphrase from memory (none if it has none)."#,
        r#"the root's passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase (empty for none)."#,
    ),
    (
        r#"ST-C-14"#,
        r#"Restoring from the root plate"#,
        r#"**with no passphrase**. Heirs' letters"#,
        r#"**with the passphrase that seed was given when it was made, or with none if it was given none**. Heirs' letters"#,
    ),
    (
        r#"ST-C-15"#,
        r#"Re-minting a lost card"#,
        r#"(or load the words on a signer with no passphrase and export the key at the seat's path)"#,
        r#"(or load the words on a signer with the passphrase that seed was given when it was made, or with none if it was given none, and export the key at the seat's path)"#,
    ),
    (
        r#"ST-C-15"#,
        r#"Re-minting a lost card"#,
        r#"2. Give the words in `--seeds`, and the seat's key"#,
        r#"2. Give the words in `--seeds` (with `--passphrase <n>=-` if that seed was given its own passphrase), and the seat's key"#,
    ),
    (
        r#"ST-C-16"#,
        r#"Recovery without mr"#,
        r#"signer, with no passphrase."#,
        r#"signer, with the passphrase that seed was given when it was made, or with none if it was given none."#,
    ),
    (
        r#"ST-C-17"#,
        r#"Rehearsing the root"#,
        r#"at its prompt and its passphrase from memory (none if it has none)."#,
        r#"at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none)."#,
    ),
    (
        r#"ST-C-18"#,
        r#"Rehearsing a seed's passphrase"#,
        r#"Root children carry no passphrase and need no rehearsal."#,
        r#"A root child's own passphrase, if it was given one, is checked by `mr child --check` in "Rehearsing the root", which asks it: a root child needs no rehearsal on a signer."#,
    ),
    (
        r#"ST-C-19"#,
        r#"An heir spending"#,
        r#"with the signer's import by words, with no passphrase."#,
        r#"with the signer's import by words, with the passphrase that seed was given when it was made, or with none if it was given none."#,
    ),
    (
        r#"SEED-WIPE-01"#,
        r#"The first sitting"#,
        r#"wipe every signer you loaded with the rehearsal root's children (never a signer that holds someone else's seed) and delete any hot wallet it set up;"#,
        r#"for each signer you loaded with the rehearsal root's children, first make sure that every other seed on it is written down elsewhere; only then wipe it (never a signer that holds someone else's seed). Delete any hot wallet it set up;"#,
    ),
    (
        r#"SEED-WIPE-02"#,
        r#"The first sitting"#,
        r#"by mistake, wipe it there before any deposit"#,
        r#"by mistake, first make sure that every other seed on that signer is written down elsewhere; only then wipe it, before any deposit"#,
    ),
    (
        r#"SEED-WIPE-03"#,
        r#"The first sitting"#,
        r#"Seal the bags; wipe the sitting signers of the heirs' children."#,
        r#"Seal the bags. For each sitting signer of the heirs' children, first make sure that every other seed on it is written down elsewhere; only then wipe it."#,
    ),
    (
        r#"SEED-WIPE-04"#,
        r#"The first sitting"#,
        r#"never engraved. Wipe every signer you loaded with its children, then destroy its paper,"#,
        r#"never engraved. For each signer you loaded with its children, first make sure that every other seed on it is written down elsewhere; only then wipe it. Then destroy its paper,"#,
    ),
    (
        r#"SEED-WIPE-05"#,
        r#"The first sitting"#,
        r#"the bag sealed, the sitting signer wiped;"#,
        r#"the bag sealed; every other seed on the sitting signer written down elsewhere, the sitting signer wiped;"#,
    ),
    (
        r#"SEED-WIPE-06"#,
        r#"When create refuses a root"#,
        r#"hold each other's words: wipe each, load on it"#,
        r#"hold each other's words: first make sure that every other seed on both is written down elsewhere; only then wipe each, load on it"#,
    ),
    (
        r#"SEED-WIPE-07"#,
        r#"When create refuses a root"#,
        r#"**Wipe before destroying.** Before anything is destroyed, wipe every signer you loaded with this root's children."#,
        r#"**Signers before destroying.** Before anything is destroyed, take every signer you loaded with this root's children: first make sure that every other seed on it is written down elsewhere; only then wipe it."#,
    ),
    (
        r#"SEED-WIPE-08"#,
        r#"When create refuses a root"#,
        r#"letter's words: wipe it, load the words"#,
        r#"letter's words: first make sure that every other seed on it is written down elsewhere; only then wipe it, load the words"#,
    ),
    (
        r#"SEED-WIPE-09"#,
        r#"When a day-0 check fails"#,
        r#"If the seat is a root child: wipe that signer, load"#,
        r#"If the seat is a root child: first make sure that every other seed on that signer is written down elsewhere; only then wipe it, load"#,
    ),
    (
        r#"SEED-WIPE-10"#,
        r#"When a day-0 check fails"#,
        r#"For a root child: wipe it, load"#,
        r#"For a root child: first make sure that every other seed on that signer is written down elsewhere; only then wipe it, load"#,
    ),
    (
        r#"SEED-LOAD-01"#,
        r#"The first sitting"#,
        r#"4. **Load and export.** Load each child's words on its signer (a sitting signer for an heir's)"#,
        r#"4. **Load and export.** For each child's words use a new or empty signer, and no other unless its own seed is backed up. Load the words on it (a sitting signer for an heir's)"#,
    ),
    (
        r#"SEED-LOAD-02"#,
        r#"When create refuses a root"#,
        r#"you give `create`, load its words on the signers again, export again, destroy the first run's printed words, and run `create` again."#,
        r#"you give `create`. First make sure that every other seed on the signers is written down elsewhere; only then load its words on them again. Export again, destroy the first run's printed words, and run `create` again."#,
    ),
    (
        r#"SEED-LOAD-03"#,
        r#"When create refuses a root"#,
        r#"sitting" step 3), load its words, export again, and run `create` again."#,
        r#"sitting" step 3). First make sure that every other seed on the signers is written down elsewhere; only then load its words. Export again, and run `create` again."#,
    ),
    (
        r#"SEED-LOAD-04"#,
        r#"Re-minting a lost card"#,
        r#"(or load the words on a signer with"#,
        r#"(or load the words on a new or empty signer, and on no other unless its own seed is backed up, with"#,
    ),
    (
        r#"SEED-LOAD-05"#,
        r#"An heir spending"#,
        r#"3. To put his seed on a signer: decode his"#,
        r#"3. To put his seed on a signer, use a new or empty one, and no other unless its own seed is backed up: decode his"#,
    ),
];

/// ST-C-06's text, `{}` the root commands.
const AT28: &str = "before you engrave this card or deposit anything: take out each root plate below in turn and run its command, typing that plate at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none): {}; each run must pass. If a run fails, a key was exported with the wrong passphrase or from another seed: export it again with the passphrase that seed was given when it was made, or with none if it was given none, and run `create` again. Then put each root plate back";

fn at28(cmds: &[String]) -> String {
    AT28.replacen("{}", &cmds.join("; "), 1)
}

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Section `name`'s body as phase 0 prints it, from `spec`, the body
/// `SPEC_refugium_mr1.md` §5c gives (E86 overrides that spec, which is not
/// edited): `spec` itself when no span of [`SPANS`] is the section's;
/// otherwise the held body (`ROOT_PROCEDURES`), once it equals `spec` with
/// the section's spans applied, whitespace-normalised, each old span once in
/// `spec` (its line breaks are the gate's greedy-wrap check).
pub(crate) fn c8_body(name: &str, spec: &str) -> String {
    let mine: Vec<_> = SPANS.iter().filter(|s| s.1 == name).collect();
    if mine.is_empty() {
        return spec.to_owned();
    }
    let mut want = norm(spec);
    for (id, _, old, new) in mine {
        assert_eq!(want.matches(&norm(old)).count(), 1, "{id}: once in {name}");
        want = want.replacen(&norm(old), &norm(new), 1);
    }
    let body = mr_codec::error::ROOT_PROCEDURES
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("{name}: a section"))
        .1;
    assert_eq!(norm(body), want, "{name}: the spec's body with its spans");
    body.to_owned()
}

/// `block`, the lines of `SPEC_refugium_mr1.md` §5c from fold H's heading
/// to the thirteenth section's end, with each section's body put in its
/// phase-0 form ([`c8_body`]).
pub(crate) fn c8_block(block: &[String]) -> Vec<String> {
    let mut at = Vec::new();
    for (n, _) in mr_codec::error::ROOT_PROCEDURES {
        let from = at.last().map_or(0, |k| k + 1);
        let k = (from..block.len())
            .find(|&k| block[k] == n)
            .unwrap_or_else(|| panic!("no heading {n:?}"));
        at.push(k);
    }
    let mut v: Vec<String> = block[..at[0]].to_vec();
    for (i, &s) in at.iter().enumerate() {
        let next = at.get(i + 1).copied().unwrap_or(block.len());
        let mut end = next;
        while end > s + 2 && block[end - 1].trim().is_empty() {
            end -= 1;
        }
        v.extend(block[s..s + 2].iter().cloned());
        v.extend(
            c8_body(&block[s], &block[s + 2..end].join("\n"))
                .split('\n')
                .map(str::to_owned),
        );
        v.extend(block[end..next].iter().cloned());
    }
    v
}

fn one_root(body: &str) -> String {
    body.replacen(
        "deposit anything: ",
        "deposit anything: this run read `--root-letters` as one root, so if the line \"later cards …\" in the kit notes of this set's newest card says this set has two or more roots, stop and run `create` again with that line's `--root-letters` values as printed; otherwise ",
        1,
    )
}

#[test]
fn ms_stop7_at29_text() {
    let rn = rn();
    let o = run_create(&drop_flag(rrm_args(&rn, &[]), "--keys", 2), "");
    code(&o, 2);
    let want = format!(
        "seat @1 (letter D) is root-made and on no signer of yours: get its key at m/270028'/1'/33' in one of two ways: take the root plate out, run `mr child --network testnet --letters D`, load the words on a new or empty signer, or on one whose every other seed is written down elsewhere, at this sitting with {GIVEN}, export the key, and wipe that signer; or ask its holder to export it from their own plate"
    );
    assert_eq!(
        err(&o).lines().filter(|l| *l == want).count(),
        1,
        "AT29 once:\n{}",
        err(&o)
    );
    assert!(!all(&o).contains("at this sitting with no passphrase"));
}

#[test]
fn ms_stop7_at28_text() {
    // Two roots (fj2_t21's RJS) and one root (its RA).
    let rj = rj();
    let a = crate::w14s1_common::with_root_letters(&rjs_args(&rj, &[]), &["1:B,C,D,G,H", "2:E,F"]);
    let rjs = create_in(&a, "");
    let tail = k_at28_tail(&rjs, &[&rj]);
    assert_eq!(
        line_before(&rjs, ENGRAVE_SUCCESSOR),
        at28(&[
            k_root_command(1, "C,D,G,H", &tail),
            k_root_command(2, "E,F", &tail)
        ])
    );
    let rn = rn();
    let ra = ra(&rn);
    assert_eq!(
        line_before(&ra, ENGRAVE_ADDENDUM),
        one_root(&at28(&[k_root_command(
            1,
            "B,D",
            &k_at28_tail(&ra, &[&rn])
        )]))
    );
    for m in [&rjs, &ra] {
        for l in m.stdout.lines().chain(m.stderr.lines()) {
            assert!(!l.contains("export it again with none"), "{l}");
            assert!(!l.contains("exported with a passphrase"), "{l}");
        }
    }
}

#[test]
fn ms_stop7_successor_line_text() {
    let rj = rj();
    let a = crate::w14s1_common::with_root_letters(&rjs_args(&rj, &[]), &["1:B,C,D,G,H", "2:E,F"]);
    let rjs = create_in(&a, "");
    let notes = without_refuges(&rjs.notes("alice"));
    let last = notes[notes.len() - 4].clone();
    let cmds = [
        k_root_command(1, "C,D,G,H", "MR1_CARD"),
        k_root_command(2, "E,F", "MR1_CARD"),
    ]
    .join("; ");
    let want = format!(
        "rehearse yearly, on the offline computer, each root plate named here in turn, its ms1 string at the prompt and that root's passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none): {cmds}; each run must exit 0 (it prints no words). If a run fails, or you cannot recall a passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; see \"Rehearsing the root\" in `mr --help`. Then wipe the offline computer: wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down"
    );
    assert_eq!(last, want);
}

#[test]
fn ms_stop7_refuge_regrow_text() {
    let one = "warning: refuge 0 has no seat of creator alice's: alice cannot spend it with a seed of their own, but can by regrowing the seeds of its spending path 1 (B) on the offline computer: `mr child --network testnet --letters B MR1_CARD`, typing root 1's plate at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase (empty for none), prints their words and exits 0, and refuses, printing no words, on a wrong plate or passphrase; see \"The offline computer\" in `mr --help`";
    let m = crate::w14s2_cli::rg1();
    assert_eq!(
        m.stderr.lines().filter(|l| *l == one).count(),
        1,
        "{}",
        m.stderr
    );
    let two = "warning: refuge 2 has no seat of creator alice's: alice cannot spend it with a seed of their own, but can by regrowing the seeds of its spending path 1 (F,H) on the offline computer: `mr child --network testnet --letters H MR1_CARD`, typing root 1's plate at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase (empty for none), prints their words and exits 0, and refuses, printing no words, on a wrong plate or passphrase; and `mr child --network testnet --letters F MR1_CARD` with root 2's plate; see \"The offline computer\" in `mr --help`";
    let m = crate::w14s2_cli::rg2();
    assert_eq!(
        m.stderr.lines().filter(|l| *l == two).count(),
        1,
        "{}",
        m.stderr
    );
}

/// The spec's sections of `SPEC_refugium_mr1.md` §5c (name, body), the
/// two-space indent removed.
fn spec_sections() -> Vec<(String, String)> {
    let spec = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/SPEC_refugium_mr1.md"),
    )
    .expect("spec");
    let ls: Vec<&str> = spec.lines().collect();
    let s = ls
        .iter()
        .position(|l| *l == "  If a seat's key is in doubt")
        .expect("fold H");
    let e = (s..ls.len())
        .find(|&k| ls[k].starts_with("  The texts that end with <the seat-key pointer>"))
        .expect("end");
    let block: Vec<String> = ls[s..e]
        .iter()
        .map(|l| l.strip_prefix("  ").unwrap_or(l).to_owned())
        .collect();
    let names: Vec<&str> = mr_codec::error::ROOT_PROCEDURES
        .iter()
        .map(|(n, _)| *n)
        .collect();
    let mut at = Vec::new();
    let mut from = 0;
    for n in &names {
        let k = (from..block.len())
            .find(|&k| block[k] == *n)
            .expect("a heading");
        at.push(k);
        from = k + 1;
    }
    (0..names.len())
        .map(|i| {
            let end = at.get(i + 1).copied().unwrap_or(block.len());
            (names[i].to_owned(), block[at[i] + 2..end].join("\n"))
        })
        .collect()
}

/// `mr procedure name` stdout.
fn page(name: &str) -> String {
    // The page's slug: the name lowercased, each run of other characters one `-`.
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let o = crate::m11_common::mr(&["procedure", slug.trim_matches('-')]);
    code(&o, 0);
    out(&o).replace("\r\n", "\n")
}

#[test]
fn ms_stop7_procedures_text() {
    let help = {
        let o = crate::m11_common::mr(&["--help"]);
        code(&o, 0);
        norm(&out(&o))
    };
    let mut touched = 0;
    for (name, body) in spec_sections() {
        let mine: Vec<&(&str, &str, &str, &str)> = SPANS.iter().filter(|s| s.1 == name).collect();
        let mut want = norm(&body);
        for (_, _, old, new) in &mine {
            assert!(want.contains(&norm(old)), "{name}: the spec holds {old:?}");
            want = want.replacen(&norm(old), &norm(new), 1);
            touched += 1;
        }
        let got = norm(&page(&name));
        assert!(
            got.contains(&want),
            "{name}: the page is the spec's section with its spans applied:\n{got}"
        );
        for (id, _, old, _) in &mine {
            assert!(
                !got.contains(&norm(old)),
                "{id}: old text on the {name} page"
            );
            assert!(!help.contains(&norm(old)), "{id}: old text in --help");
        }
    }
    assert_eq!(touched, SPANS.len());
}

#[test]
fn ms_stop7_first_card_unchanged() {
    // REG: the two pages of the first card equal the spec's text, but for
    // the SEED-WIPE spans; the `create --root -` golden runs stay
    // `fj1_guard`'s and `fj2_guard`'s (their goldens are not edited).
    let mut seen = 0;
    for (name, body) in spec_sections() {
        if name == "The first sitting" || name == "When create refuses a root" {
            let body = c8_body(&name, &body);
            assert!(norm(&page(&name)).contains(&norm(&body)), "{name}");
            seen += 1;
        }
    }
    assert_eq!(seen, 2);
}
