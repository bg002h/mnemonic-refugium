//! Fold J slice J2's rows (`mr procedure`, `mr --help`): TRACE section "Fold J, slice
//! J2" (plan `design/PLAN_build_fold-j2.md` §4.3). One `#[test]` per row,
//! named as the row; every expected text is a literal copied from TRACE,
//! never built by the code under test.

#![allow(unused_imports)]

use crate::fj1_common::*;
use crate::fj2_common::*;

#[test]
fn fj2_proc_page_new_set() {
    // Spec §5e *`mr procedure`: J2's pages*, "A new set when letters run
    // out": the title, an empty line and the page's four paragraphs, as
    // §5e gives them (read from the spec, never from `mr_codec`).
    let p = procedure_page("a-new-set-when-letters-run-out");
    let paras = spec_page_of("5e", "A new set when letters run out");
    assert_eq!(paras.len(), 4, "four paragraphs in §5e");
    assert_eq!(
        p,
        format!("A new set when letters run out\n\n{}\n", paras.join("\n\n"))
    );
    holds(&p, "`--round @J=R`, J that seat's number");
    // The page wraps its command: "holds" reads the page with each run of
    // whitespace one space.
    holds(&squeezed(&p), "--round @J=R --keys @J=KEY");
    lacks(&p, "@<j>");
}

#[test]
fn fj2_proc_page_new_set_command_runs() {
    // Run what you print: the page's command, filled from LX (X and its
    // three addenda, every letter A … P named): carried seed K at @0, a new
    // seed A at @1.
    let page = procedure_page("a-new-set-when-letters-run-out");
    let cmd = backticked_command(&page, "mr create --network NET");
    let words = shell_words(&cmd);
    assert_eq!(
        words,
        s(&[
            "mr",
            "create",
            "--network",
            "NET",
            "--shapes",
            "FILE",
            "--seat-map",
            "MAP",
            "--round",
            "@J=R",
            "--keys",
            "@J=KEY",
            "--role",
            "NAME=ROLE:LETTERS",
            "--sibling",
            "OLD_CARD",
            "--height",
            "H",
            "--time",
            "T",
        ]),
        "the page's command"
    );
    let (x, a1, a2, a3) = full_chain();
    let lx = [&x, &a1, &a2, &a3];
    let file = shapes(&["wsh(multi(2,@0,@1))"]);
    let tip = tip();
    let fill = |k0: &str, round0: &str| -> Vec<String> {
        let mut v = vec![words[1].clone()];
        for pair in words[2..].chunks(2) {
            let (flag, val) = (pair[0].as_str(), pair[1].as_str());
            match (flag, val) {
                ("--network", "NET") => v.extend(s(&["--network", "testnet"])),
                ("--shapes", "FILE") => v.extend(s(&["--shapes", &file])),
                ("--seat-map", "MAP") => v.extend(s(&["--seat-map", "K,A"])),
                // One `--round` for each carried seed's seat.
                ("--round", "@J=R") => v.extend(s(&["--round", round0])),
                // One `--keys` for each seat.
                ("--keys", "@J=KEY") => {
                    v.extend(s(&["--keys", k0]));
                    v.extend(s(&["--keys", &key('A', 1, 0)]));
                }
                // One `--role` for each holder.
                ("--role", "NAME=ROLE:LETTERS") => {
                    v.extend(s(&["--role", "alice=creator:K"]));
                    v.extend(s(&["--role", "zed=cosigner:A"]));
                }
                // One `--sibling` for every card of this set.
                ("--sibling", "OLD_CARD") => {
                    for c in lx {
                        v.extend(s(&["--sibling", &c.value()]));
                    }
                }
                ("--height", "H") => v.extend(s(&["--height", &tip[1]])),
                ("--time", "T") => v.extend(s(&["--time", &tip[3]])),
                other => panic!("unfilled {other:?}"),
            }
        }
        v
    };
    // K0r1, `--round @0=1`: exit 0, today's letter_reuse warning for A
    // (A's seat @3 on A1, another seed), and the order of a move from each
    // card of LX.
    let o = run(&fill(&key('K', 0, 1), "@0=1"));
    exit(&o, 0);
    has_line(
        &err(&o),
        &format!(
            "warning: the seed of seat @1 has letter A, as set {}'s seat @3, which is another seed: while that set's plates stay in the kits (§4), an heir holds two seeds of letter A; choose another letter unless the old seed's plates are gone",
            a1.set_id
        ),
    );
    for c in lx {
        has_line(
            &out(&o),
            &format!("the order of a move from set {}:", c.set_id),
        );
    }
    holds(&out(&o), "card digest: ");
    // K0r0, `--round @0=0`: the collision refusal naming seat @0.
    let o = run(&fill(&key('K', 0, 0), "@0=0"));
    exit(&o, 2);
    assert!(
        err(&o).lines().any(|l| l.starts_with(&format!(
            "mr: this card's seat @0 collides with set {}'s seat @0 (",
            x.set_id
        )) && l.contains("one key on two cards")),
        "the collision refusal naming seat @0:\n{}",
        err(&o)
    );
    lacks(&out(&o), "card digest:");
}

#[test]
fn fj2_proc_page_adding_a_person() {
    // Spec §5e, "Adding a person (addendum)": the title, an empty line and
    // the page's four paragraphs.
    let p = procedure_page("adding-a-person-addendum");
    let paras = spec_page_of("5e", "Adding a person (addendum)");
    assert_eq!(paras.len(), 4, "four paragraphs in §5e");
    assert_eq!(
        p,
        format!("Adding a person (addendum)\n\n{}\n", paras.join("\n\n"))
    );
    let page: Vec<String> = p.split("\n\n").map(squeezed).collect();
    assert_eq!(page.len(), 5, "the title and four paragraphs");
    holds(
        &page[2],
        "with every other card of this set as `--card`, and `--no-other-addenda` when none of them is an addendum of the live card, `--no-other-retired-cards` when the live card replaced an earlier card,",
    );
    holds(
        &page[3],
        "a holder without `mr` reads instead the last 8 characters of the card's first string",
    );
    // Run what you print: the page's `mr verify` command, filled from J1's
    // A (A's strings, testnet, <dA>).
    let n = n();
    let a = a(&n);
    let cmd = shell_words(&backticked_command(&p, "mr verify MR1_CARD"));
    assert_eq!(
        cmd,
        s(&[
            "mr",
            "verify",
            "MR1_CARD",
            "--network",
            "NET",
            "--digest",
            "DIGEST"
        ])
    );
    let mut v = Vec::new();
    for w in &cmd[1..] {
        match w.as_str() {
            "MR1_CARD" => v.extend(a.strings.iter().cloned()),
            "NET" => v.push("testnet".to_owned()),
            "DIGEST" => v.push(a.digest.clone()),
            w => v.push(w.to_owned()),
        }
    }
    let o = run(&v);
    exit(&o, 0);
    let first = out(&o)
        .lines()
        .find(|l| l.starts_with("card digest: "))
        .map(str::to_owned)
        .expect("a line beginning \"card digest: \"");
    assert!(
        first.starts_with(&format!("card digest: {}", &a.digest[..8])),
        "{first}"
    );
    // Run what you print, step 3, for RSA's inputs: RS live, RN retired and
    // given as `--card`, no addendum of RS, so `--no-other-addenda`.
    let rn = rn();
    let rs = rs(&rn);
    let args = rsa_args(&rs, &rn, &[]);
    let at = args
        .iter()
        .position(|x| x == "--card")
        .expect("--card in RSA's command");
    assert_eq!(args[at + 1], rn.value(), "RN given as `--card`");
    assert!(args.iter().any(|x| x == "--no-other-addenda"));
    // Fable whole-diff fold J create I-1: RS replaced RN.
    assert!(args.iter().any(|x| x == "--no-other-retired-cards"));
    let o = run_create(&args, &fx_stdin(&crate::root_fixtures::FX1));
    exit(&o, 0);
    holds(&out(&o), "card digest: ");
}

#[test]
fn fj2_proc_page_replacing_a_seat() {
    // Spec §5e, "Replacing a seat": the title, an empty line and the page's
    // four paragraphs.
    // Fold J slice J3 (§5f *What J3 changes*, item 2): the first
    // paragraph's parenthesis as J3 rewords it.
    let p = procedure_page("replacing-a-seat");
    let paras = crate::fj3_common::p_replacing_a_seat_paras();
    assert_eq!(paras.len(), 4, "four paragraphs in §5e");
    assert_eq!(p, format!("Replacing a seat\n\n{}\n", paras.join("\n\n")));
    // Its dry run: J1's S command without `--keys @2=H2r1`.
    let n = n();
    let args: Vec<String> = s_args(&n, &s(&["--no-other-addenda"]), "bob=heir:C", &[])
        .into_iter()
        .filter(|x| *x != key('H', 2, 1))
        .collect();
    let o = create_output(&args);
    exit(&o, 2);
    holds(
        &err(&o),
        "seat @2 (letter H): export its key at m/270028'/1'/34'",
    );
    lacks(&out(&o), "card digest:");
    for part in [
        "`--keys @I=KEY`, I the seat's number",
        "`--word1 @I=WORD1`",
        "`--word1 @I=`",
        "Give `--replace @I` for each seat to replace, I the seat's number",
    ] {
        holds(&squeezed(&p), part);
    }
    lacks(&p, "@<i>=");
    lacks(&p, "--replace @<i>");
}

#[test]
fn fj2_proc_list_and_help() {
    // Spec §5e: `mr procedure` lists J2's three pages after "The journal",
    // in this order (fold J slice J3, §5f: J3's seven pages follow them, its
    // first "Something is lost or stolen: first steps").
    let o = run(&s(&["procedure"]));
    exit(&o, 0);
    let ls = lines(&out(&o));
    assert_eq!(ls.len(), 27, "{ls:?}");
    assert_eq!(
        ls[16..21],
        s(&[
            "the-journal: The journal",
            "adding-a-person-addendum: Adding a person (addendum)",
            "replacing-a-seat: Replacing a seat",
            "a-new-set-when-letters-run-out: A new set when letters run out",
            "something-is-lost-or-stolen-first-steps: Something is lost or stolen: first steps",
        ])[..]
    );
    // `mr --help` prints the three pages after "The journal", in that
    // order, word for word as the spec gives them ("Replacing a seat" as
    // J3 rewords it), then J3's first page.
    let mut tail = vec![format!(
        "The journal\n\n{}",
        spec_page_of("5d", "The journal").join("\n\n")
    )];
    for t in [
        "Adding a person (addendum)",
        "Replacing a seat",
        "A new set when letters run out",
    ] {
        let paras = if t == "Replacing a seat" {
            crate::fj3_common::p_replacing_a_seat_paras()
        } else {
            spec_page_of("5e", t)
        };
        tail.push(format!("{t}\n\n{}", paras.join("\n\n")));
    }
    let help = mr_help();
    assert!(
        help.contains(&format!(
            "\n\n{}\n\nSomething is lost or stolen: first steps\n\n",
            tail.join("\n\n")
        )),
        "\"The journal\", then J2's three pages, then J3's first page, in `mr --help`:\n{help}"
    );
}

#[test]
fn fj2_proc_root_plate_text() {
    // Spec §5c *Root mode*, "Where each item is stored", the root plate
    // paragraph as fold J slice J2 rewords it (§5e *Texts J2 retires*),
    // word for word (copied from §5c).
    const ROOT_PLATE: &str = "**The root plate** is kept while any card uses its seeds; it is no card's plate and is never retired with one. It restores keys, not the wallet: a card copy (any kit's) or your kit's re-mint sheet is also needed. The first card's kit notes (its root-plate note) say never to give it to `create` after its first card's sitting (a re-run at that sitting is the same first card, which `create` asks you to confirm with `--root-first-card`; a later card takes no root but a new one, on a successor that replaces every seat the old root made), that `mr child` on the offline computer reads it, never a signer, and that a wallet reading it at standard paths shows nothing.";
    let help = squeezed(&mr_help());
    assert_eq!(help.matches(ROOT_PLATE).count(), 1, "{help}");
    lacks(&help, "anything later is a later version of `mr`'s");
}

#[test]
fn fj2_proc_later_cards_text() {
    // Spec §5c *Root mode*, "Restoring from the root plate", the "Later
    // cards" paragraph as W-14 stage 1 rewords it, word for word as §5c
    // gives it; without fold J slice J2's "give `create` `--root-letters`
    // with your root letters on each", and without "Loss and theft are a
    // later version of `mr`'s.", which fold J slice J3 removes (§5e *Texts
    // J2 retires*, §5f *Texts J3 retires*).
    const LATER_CARDS: &str = "**Later cards** are addenda or successors, with ordinary seeds (`mr procedure adding-a-person-addendum`, `mr procedure replacing-a-seat`); give `create` on each the flags of the line \"later cards …\" in the kit notes of this set's newest card, as printed (`--root-letters …` and `--grown none`). Root-made seeds are then ordinary seeds, given by their words (steps 1 to 2) or by their keys; wipe as step 5 once the words are used.";
    let help = squeezed(&mr_help());
    assert_eq!(help.matches(LATER_CARDS).count(), 1, "{help}");
    lacks(&help, "Loss and theft are a later version of `mr`'s.");
    lacks(&help, "Rotation, replacement and loss");
    lacks(&help, "**Later cards** follow today's rules");
    lacks(&help, "with your root letters on each");
    // Run what you print: each `mr procedure …` command of the paragraph,
    // taken from `mr --help`: exit 0, the page it names.
    let at = help
        .find("**Later cards** are addenda")
        .expect("the paragraph");
    let para = &help[at..at + LATER_CARDS.len()];
    let cmds: Vec<&str> = para
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|x| x.starts_with("mr procedure "))
        .collect();
    assert_eq!(cmds.len(), 2, "{para}");
    for (c, title) in cmds.iter().zip(["Adding a person", "Replacing a seat"]) {
        let mut w = shell_words(c);
        assert_eq!(w.remove(0), "mr");
        let o = crate::fj1_common::run(&w);
        exit(&o, 0);
        assert!(out(&o).starts_with(title), "{c}:\n{}", out(&o));
    }
}

#[test]
fn fj2_proc_heir_spending_lines_run() {
    // Run what you print: every `mr …` command of the page "An heir
    // spending" that he runs on his card, its placeholders filled from RN's
    // heir kit and nothing added: the check before sealing, his own check of
    // the card, and the scan that finds his coins: exit 0 each.
    let page = procedure_page("an-heir-spending");
    let m = rn();
    let head = "kit bob, ms1 plate of D: engrave this ms1 string:";
    let plate = m
        .stderr
        .lines()
        .find_map(|l| l.split_once(head).map(|(_, p)| p.trim().to_owned()))
        .unwrap_or_else(|| panic!("no {head:?} in:\n{}", m.stderr));
    let cmds: Vec<String> = page
        .split('`')
        .skip(1)
        .step_by(2)
        .map(squeezed)
        .filter(|c| c.starts_with("mr verify ") || c.starts_with("mr export "))
        .collect();
    assert_eq!(cmds.len(), 3, "{cmds:?}");
    for c in &cmds {
        let c = c
            .replace("<the bag's mk1 plates>", "BAG_PLATES")
            .replace(
                "<the --seat-check arguments on the bag's sheet, each with its flag>",
                "BAG_CHECKS",
            )
            .replace(" > FILE", "");
        let words = shell_words(&c);
        let mut a: Vec<String> = Vec::new();
        for w in &words[1..] {
            match w.as_str() {
                "MR1_CARD" => a.extend(m.strings.iter().cloned()),
                "NET" => a.push("testnet".to_owned()),
                "ID" => a.push(m.set_id.clone()),
                "DIGEST" => a.push(m.digest.clone()),
                "BAG_PLATES" => a.push(m.plate(0)),
                "BAG_CHECKS" => a.extend(m.seat_check_args("bob")),
                "H" => a.push(crate::m11_common::TIP.0.to_string()),
                "T" => a.push(crate::m11_common::TIP.1.to_string()),
                w => a.push(w.to_owned()),
            }
        }
        let o = crate::m13a_common::run_with_stdin(&a, &format!("{plate}\n\n"));
        assert_eq!(o.status.code(), Some(0), "{c}:\n{}", err(&o));
    }
}

#[test]
fn fj2_proc_first_sitting_text() {
    // Spec §5e *Texts J2 amends*: "The first sitting", step 5, and its
    // worked example run `create --root - --root-first-card`.
    let help = mr_help();
    let sitting = help_section(&help, "The first sitting", &["When create refuses a root"]);
    holds(&sitting, "--root - --root-first-card --keys @0=…");
    let example = sitting
        .split("\n\n")
        .find(|p| p.starts_with("**Worked example.**"))
        .expect("the worked example");
    holds(&squeezed(example), "--root - --root-first-card --keys");
    // Run what you print: the worked example's command, its placeholders
    // filled (`mainnet` read as testnet, REC_B FX1.B0r0, REC_D FX1.D1r0, H
    // and T the fixture tip), `> report.txt` dropped and nothing added.
    let cmd = shell_words(&backticked_command(example, "mr create"));
    assert_eq!(cmd[cmd.len() - 2..], s(&[">", "report.txt"]));
    let mut a: Vec<String> = Vec::new();
    for w in &cmd[1..cmd.len() - 2] {
        a.push(match w.as_str() {
            "mainnet" => "testnet".to_owned(),
            "@0=REC_B" => fxkey(FX_1, 'B', 0, 0),
            "@1=REC_D" => fxkey(FX_1, 'D', 1, 0),
            "H" => crate::m11_common::TIP.0.to_string(),
            "T" => crate::m11_common::TIP.1.to_string(),
            w => w.to_owned(),
        });
    }
    let o = crate::m13a_common::run_with_stdin(&a, &fx_stdin(FX_1));
    exit(&o, 0);
    holds(&out(&o), "card digest: ");
    assert_eq!(
        cmd,
        s(&[
            "mr",
            "create",
            crate::root_fixtures::J1_TEMPLATE,
            "--network",
            "mainnet",
            "--root",
            "-",
            "--root-first-card",
            "--keys",
            "@0=REC_B",
            "@1=REC_D",
            "--role",
            "alice=creator:B,D",
            "--role",
            "bob=heir:D",
            "--seat-map",
            "B,D",
            "--height",
            "H",
            "--time",
            "T",
            "--no-other-cards-on-these-paths",
            "--preset",
            "none",
            ">",
            "report.txt",
        ]),
        "the worked example's command"
    );
    // The person at the offline computer is told what H and T are, and to
    // bring them.
    let need = sitting
        .split("\n\n")
        .find(|p| p.starts_with("**What you need:**"))
        .expect("what you need");
    holds(&squeezed(need), "the chain's tip");
    holds(&squeezed(need), "`blocks` and `mediantime`");
    // The same without `--root-first-card`: T25 (AT23), usage, exit 2.
    let b: Vec<String> = a
        .iter()
        .filter(|x| *x != "--root-first-card")
        .cloned()
        .collect();
    let o = crate::m13a_common::run_with_stdin(&b, &fx_stdin(FX_1));
    exit(&o, 8);
    holds(
        &err(&o),
        "mr: `--root` makes the first card of a new seed set, and only that card. Type `--root-first-card` to confirm that no card has ever been made from root 1 on testnet (a re-run at the first card's sitting is the same first card). `mr` cannot check this: it is your statement. If it is false, `create` makes again every seed root 1 made before, at the same letters: a holder who has left, or a thief who took one of those seeds' plates or signers, then holds a key to the new set, and the new set shares seeds with the old one. To add to an existing set use `mr create --addendum-to` with ordinary seeds; a new root joins a set only on a successor that replaces every seat the old root made (`--supersedes --root - --root-first-card --replace …`)",
    );
    lacks(&out(&o), "card digest:");
}
