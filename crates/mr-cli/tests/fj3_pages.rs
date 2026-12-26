//! Fold J slice J3 rows (TRACE section "Fold J, slice J3"; plan
//! `design/PLAN_build_fold-j3.md` §4.3).

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj2_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;

#[test]
fn fj3_proc_list_and_help() {
    // Spec §5f *`mr procedure`: J3's pages*: `mr procedure` lists J3's
    // seven pages after "A new set when letters run out", in this order
    // (27 lines); `mr --help` prints them after it, in the same order, and
    // they end it.
    let o = run(&s(&["procedure"]));
    exit(&o, 0);
    let ls = lines(&out(&o));
    assert_eq!(ls.len(), 27, "{ls:?}");
    assert_eq!(
        ls[19..],
        s(&[
            "a-new-set-when-letters-run-out: A new set when letters run out",
            "something-is-lost-or-stolen-first-steps: Something is lost or stolen: first steps",
            "a-seed-plate-or-signer-is-stolen: A seed plate or signer is stolen",
            "the-root-plate-is-stolen: The root plate is stolen",
            "a-card-copy-or-an-mk1-plate-copy-is-lost-or-stolen: A card copy or an mk1 plate copy is lost or stolen",
            "a-lost-item-kept-as-lost: A lost item, kept as lost",
            "an-heir-finds-a-chain-in-the-kit: An heir finds a chain in the kit",
            "the-journal-first-pages: The journal: first pages",
        ])[..]
    );
    // The help: "A new set when letters run out" (§5e), then the seven,
    // each its title, an empty line and its paragraphs as §5f gives them.
    let mut tail = vec![format!(
        "A new set when letters run out\n\n{}",
        spec_page_of("5e", "A new set when letters run out").join("\n\n")
    )];
    for (_, t) in P_J3_PAGES {
        tail.push(format!("{t}\n\n{}", spec_page_of("5f", t).join("\n\n")));
    }
    let help = mr_help();
    // Errata E105 (R11): the exit-status legend ends the help, after the pages.
    let help = help
        .trim_end()
        .strip_suffix(mr_cli::exit_codes::LEGEND)
        .expect("the legend ends `mr --help` (errata E105)")
        .to_owned();
    assert!(
        help.trim_end()
            .ends_with(&format!("\n\n{}", tail.join("\n\n"))),
        "\"A new set when letters run out\", then J3's seven pages, end `mr --help`:\n{help}"
    );
}

#[test]
fn fj3_proc_page_first_steps() {
    // Spec §5f, "Something is lost or stolen: first steps": its title, an
    // empty line and the body's four paragraphs exactly.
    let (name, title) = P_J3_PAGES[0];
    let paras = p_spec_page(title, 4);
    let p = p_page_exactly(name, title, &paras);
    // Run what you print: its first command.
    let cmd = backticked_command(&p, "mr lost-or-stolen MR1_CARD");
    assert_eq!(
        shell_words(&cmd),
        s(&[
            "mr",
            "lost-or-stolen",
            "MR1_CARD",
            "ITEM",
            "--card",
            "OTHER_CARD",
            "--held",
            "SEATS",
            "--network",
            "NET",
            "--height",
            "H",
            "--time",
            "T",
        ])
    );
    // N's kit: MR1_CARD = N's strings, ITEM = `ms1@2`, no `--card`, SEATS
    // = `@0`, NET = testnet: exit 0.
    let n = n();
    let mut fill = vec![
        ("MR1_CARD", n.strings.clone()),
        ("ITEM", s(&["ms1@2"])),
        ("SEATS", s(&["@0"])),
        ("NET", s(&["testnet"])),
    ];
    fill.extend(p_tip_fill());
    let o = run(&p_fill(&cmd, &fill, &["--card"]));
    exit(&o, 0);
    // S, the live card, with `--card <N's strings>` (review r2 I-1): exit
    // 0, no stderr line holds "is retired".
    let s_card = s_(&n);
    let mut fill = vec![
        ("MR1_CARD", s_card.strings.clone()),
        ("ITEM", s(&["ms1@2"])),
        ("OTHER_CARD", vec![n.value()]),
        ("SEATS", s(&["@0"])),
        ("NET", s(&["testnet"])),
    ];
    fill.extend(p_tip_fill());
    let o = run(&p_fill(&cmd, &fill, &[]));
    exit(&o, 0);
    assert!(
        err_lines(&o).iter().all(|l| !l.contains("is retired")),
        "{}",
        all(&o)
    );
}

#[test]
fn fj3_proc_page_seed_stolen() {
    // Spec §5f, "A seed plate or signer is stolen": its title, an empty
    // line and the body's eight paragraphs exactly.
    let (name, title) = P_J3_PAGES[1];
    let p = p_page_exactly(name, title, &p_spec_page(title, 8));
    holds(
        &squeezed(&p),
        "Everything stored with a stolen item is suspect: name too, plain, every plate or signer that was at the same place. Never load a replacement seed on a signer that was there",
    );
}

#[test]
fn fj3_proc_page_root_stolen() {
    // Spec §5f, "The root plate is stolen": its four paragraphs exactly.
    let (name, title) = P_J3_PAGES[2];
    let p = p_page_exactly(name, title, &p_spec_page(title, 4));
    holds(
        &squeezed(&p),
        "A root plate found again is still treated as stolen: its words may have been copied.",
    );
    // Run what you print: its step 1 command for RN (LETTERS = B,D, no
    // `--card`, SEATS = `@0`): exit 0.
    let cmd = backticked_command(&p, "mr lost-or-stolen MR1_CARD root");
    assert_eq!(
        shell_words(&cmd),
        s(&[
            "mr",
            "lost-or-stolen",
            "MR1_CARD",
            "root",
            "--root-letters",
            "LETTERS",
            "--card",
            "OTHER_CARD",
            "--held",
            "SEATS",
            "--network",
            "NET",
            "--height",
            "H",
            "--time",
            "T",
        ])
    );
    let rn = rn();
    let mut fill = vec![
        ("MR1_CARD", rn.strings.clone()),
        ("LETTERS", s(&["B,D"])),
        ("SEATS", s(&["@0"])),
        ("NET", s(&["testnet"])),
    ];
    fill.extend(p_tip_fill());
    let o = run(&p_fill(&cmd, &fill, &["--card"]));
    exit(&o, 0);
}

#[test]
fn fj3_proc_page_copy() {
    // Spec §5f, "A card copy or an mk1 plate copy is lost or stolen": its
    // three paragraphs exactly.
    let (name, title) = P_J3_PAGES[3];
    let p = p_page_exactly(name, title, &p_spec_page(title, 3));
    holds(
        &squeezed(&p),
        "A card copy or an mk1 plate copy is lost or stolen: this is privacy only",
    );
}

#[test]
fn fj3_proc_page_kept_as_lost() {
    // Spec §5f, "A lost item, kept as lost": its five paragraphs exactly.
    let (name, title) = P_J3_PAGES[4];
    let p = p_page_exactly(name, title, &p_spec_page(title, 5));
    // Run what you print: its `--destroyed root` command for RN (LETTERS =
    // B,D, no `--card`, SEATS = `@0`): exit 0.
    let cmd = backticked_command(&p, "mr lost-or-stolen MR1_CARD --destroyed root");
    assert_eq!(
        shell_words(&cmd),
        s(&[
            "mr",
            "lost-or-stolen",
            "MR1_CARD",
            "--destroyed",
            "root",
            "--root-letters",
            "LETTERS",
            "--card",
            "OTHER_CARD",
            "--held",
            "SEATS",
            "--network",
            "NET",
            "--height",
            "H",
            "--time",
            "T",
        ])
    );
    let rn = rn();
    let mut fill = vec![
        ("MR1_CARD", rn.strings.clone()),
        ("LETTERS", s(&["B,D"])),
        ("SEATS", s(&["@0"])),
        ("NET", s(&["testnet"])),
    ];
    fill.extend(p_tip_fill());
    let o = run(&p_fill(&cmd, &fill, &["--card"]));
    exit(&o, 0);
    // "If a signer dies before the sweep, run `mr lost-or-stolen` again
    // with it named `--destroyed signer@I`": N with `--destroyed signer@1
    // --held @0`: exit 0.
    holds(
        &squeezed(&p),
        "If a signer dies before the sweep, run `mr lost-or-stolen` again with it named `--destroyed signer@I`",
    );
    let named = backticked_command(&p, "--destroyed signer@");
    assert_eq!(named, "--destroyed signer@I");
    let mut a = n().strings;
    a.extend(named.replace("@I", "@1").split(' ').map(str::to_owned));
    a.extend(s(&["--held", "@0"]));
    let o = los(&a);
    exit(&o, 0);
}

#[test]
fn fj3_proc_page_heir_chain() {
    // Spec §5f, "An heir finds a chain in the kit": its paragraph exactly.
    let (name, title) = P_J3_PAGES[5];
    let p = p_page_exactly(name, title, &p_spec_page(title, 1));
    holds(
        &squeezed(&p),
        "An heir finds a chain in the kit: several cards of one set, one live and others retired.",
    );
    // (review r4 I-3; J3 plan must-decide
    // `mr-fold-j3-r4-heir-page-destination`, option B)
    let sq = squeezed(&p);
    holds(&sq, "sweep it off that card: run");
    holds(
        &sq,
        "or offers one \"if you are an heir spending after the owner\" (this page's reader is), sweep it there with no change, never to a card of this set",
    );
    lacks(&sq, "sweep it to the live card");
    assert!(p.lines().all(|l| !l.contains("sweep it to the live card")));
    // Run what you print: step 1's `mr export` for Bob's kit after S.
    let n = n();
    let s_card = s_(&n);
    let cmd = backticked_command(&p, "mr export MR1_CARD");
    assert_eq!(
        shell_words(&cmd),
        s(&[
            "mr",
            "export",
            "MR1_CARD",
            "--card",
            "OTHER_CARD",
            "--network",
            "NET",
            "--seeds",
            "-",
            "--keys",
            "KIT_PLATES",
            "--height",
            "H",
            "--time",
            "T",
        ])
    );
    // The page names its seed at the prompt: YOUR_SEED, typed there.
    let cmd = cmd.replace("--seeds -", "--seeds YOUR_SEED");
    let mut fill = vec![
        ("MR1_CARD", s_card.strings.clone()),
        ("OTHER_CARD", vec![n.value()]),
        ("NET", s(&["testnet"])),
        ("YOUR_SEED", vec![words('C', 1)]),
        ("KIT_PLATES", vec![n.plate(0), n.plate(2), s_card.plate(2)]),
    ];
    fill.extend(p_tip_fill());
    let o = run(&p_fill(&cmd, &fill, &[]));
    exit(&o, 0);
    // It names S live and N retired, and shape 1 carried.
    let t = out(&o);
    has_line(
        &t,
        &format!("live card: {} (set {})", s_card.digest, s_card.set_id),
    );
    has_line(
        &t,
        &format!(
            "retired card: {} (set {}), replaced by {}",
            n.digest, n.set_id, s_card.digest
        ),
    );
    assert!(
        t.lines()
            .any(|l| l.starts_with("carried shape: shape 1 (id ")
                && l.contains(&format!(
                    "of card {} is shape 1 of card {}",
                    s_card.digest, n.digest
                ))),
        "{t}"
    );
    // Run what you print (review r3 I-3): step 3's `mr member` for Bob's
    // kit, CARD = N's strings, OTHER_CARD S's strings, E = 0, S = 0,
    // YOUR_SEED seed C's words, KIT_PLATES the B-plate and the F-plate
    // (one value each), the tip.
    let cmd = backticked_command(&p, "mr member CARD");
    assert_eq!(
        shell_words(&cmd),
        s(&[
            "mr",
            "member",
            "CARD",
            "--card",
            "OTHER_CARD",
            "--network",
            "NET",
            "--shape",
            "K",
            "--epoch",
            "E",
            "--slot",
            "S",
            "--for-spend",
            "--seeds",
            "-",
            "--keys",
            "KIT_PLATES",
            "--height",
            "H",
            "--time",
            "T",
        ])
    );
    let cmd = cmd.replace("--seeds -", "--seeds YOUR_SEED");
    // `others`: each other card of the kit, filled as "--card OTHER_CARD"
    // once per card (the page's "each other card in the kit with `--card
    // OTHER_CARD`"); none drops the flag. `k`: `None` drops `--shape K`
    // (a card with one shape).
    let member_on = |card: &Made,
                     others: &[&Made],
                     k: Option<&str>,
                     plates: Vec<String>,
                     tip: Vec<(&'static str, Vec<String>)>| {
        let mut other = Vec::new();
        for (i, c) in others.iter().enumerate() {
            if i > 0 {
                other.push("--card".to_owned());
            }
            other.push(c.value());
        }
        let mut fill = vec![
            ("CARD", card.strings.clone()),
            ("NET", s(&["testnet"])),
            ("E", s(&["0"])),
            ("S", s(&["0"])),
            ("YOUR_SEED", vec![words('C', 1)]),
            ("KIT_PLATES", plates),
        ];
        let mut drop = Vec::new();
        if others.is_empty() {
            drop.push("--card");
        } else {
            fill.push(("OTHER_CARD", other));
        }
        match k {
            Some(k) => fill.push(("K", s(&[k]))),
            None => drop.push("--shape"),
        }
        fill.extend(tip);
        run(&p_fill(&cmd, &fill, &drop))
    };
    let member =
        |card: &Made, k: &str, plates: Vec<String>, tip: Vec<(&'static str, Vec<String>)>| {
            member_on(card, &[&s_card], Some(k), plates, tip)
        };
    // K = 1: exit 0, the path list holds the heir's path; its step (3)'s
    // DESTINATION is a wallet of the heir's own.
    let o = member(&n, "1", vec![n.plate(0), n.plate(2)], p_tip_fill());
    exit(&o, 0);
    has_line(
        &err(&o),
        "  path @1: your seeds sign it; opens 52,560 blocks (328 to 402 days) after each UTXO confirms",
    );
    holds(
        &err(&o),
        "DESTINATION is an address of a wallet of your own, never this card's",
    );
    // K = 0: exit 0, the quorum's path; DESTINATION is the address `mr
    // address` gave, without the heir's alternative (the disagreeing leg
    // of the RV run below).
    let o = member(&n, "0", vec![n.plate(0), n.plate(2)], p_tip_fill());
    exit(&o, 0);
    has_line(
        &err(&o),
        "  path 2 of @0, @1, @2: your seeds give 1 of the 2 signatures it needs; the rest: @0 or @2; open now",
    );
    holds(&err(&o), "DESTINATION is the address `mr address` gave");
    lacks(
        &err(&o),
        ", or, if you are an heir spending after the owner, an address of a wallet of your own",
    );
    // K = 1 with the H-plate (a plate of S, at a path no seat of N has)
    // added to KIT_PLATES: set aside with a warning, exit 0 (E800).
    let o = member(
        &n,
        "1",
        vec![n.plate(0), n.plate(2), s_card.plate(2)],
        p_tip_fill(),
    );
    exit(&o, 0);
    has_line(
        &err(&o),
        "warning: plate at m/270028'/1'/34': no seat of this card",
    );
    has_line(
        &err(&o),
        "  path @1: your seeds sign it; opens 52,560 blocks (328 to 402 days) after each UTXO confirms",
    );
    // K = 1 with RV's @0 plate in the B-plate's place: the same key, on a
    // plate that names RV's wallets.
    let rv = rv();
    let o = member(&n, "1", vec![rv.plate(0), n.plate(2)], p_tip_fill());
    exit(&o, 0);
    assert_eq!(untied_of(&rv.plate(0)), untied_of(&n.plate(0)), "one key");
    holds(&err(&o), "warning: key plate 1 names another wallet (");
    // The page's command on RV (Q1's fixture) with K = 0, KIT_PLATES RV's
    // @0 and @2 plates and `--height 600000000 --time 1900000000`: exit 0,
    // the both-destinations form.
    // (RV is a kit of one card: `--card OTHER_CARD` left out.)
    let o = member_on(
        &rv,
        &[],
        Some("0"),
        vec![rv.plate(0), rv.plate(2)],
        vec![("H", s(&["600000000"])), ("T", s(&["1900000000"]))],
    );
    exit(&o, 0);
    holds(
        &err(&o),
        "DESTINATION is the address `mr address` gave, or, if you are an heir spending after the owner, an address of a wallet of your own",
    );
    // (Whole-diff r1 s4 I-1; plan-owned erratum) the chain N, A and SA
    // (SA supersedes N and A, so A is a retired addendum): step 3's
    // command with CARD = A's strings, `--card` N and `--card` SA, no
    // `--shape` (A has one shape), KIT_PLATES the plates the kit holds for
    // A's seats, N's @0 plate (a base card's plate for the addendum's
    // seat @0) and A's @3 plate: exit 0, its path list prints.
    let a = a(&n);
    let sa = sa(&n, &a);
    let o = member_on(
        &a,
        &[&n, &sa],
        None,
        vec![n.plate(0), a.plate(3)],
        p_tip_fill(),
    );
    exit(&o, 0);
    has_line(
        &err(&o),
        "  path @0, @3: nothing you gave signs it: it needs @0, @3; open now",
    );
    // The same without `--card OTHER_CARD` (the page before the erratum): A's
    // own plate names its wallet, so `member` takes it and warns of N's.
    let o = member_on(&a, &[], None, vec![n.plate(0), a.plate(3)], p_tip_fill());
    exit(&o, 0);
    holds(&err(&o), "warning: key plate 1 names another wallet (");
    // With G's plate untied no plate names it, and the parent is asked for.
    let bare = vec![n.plate(0), untied_of(&a.plate(3))];
    let o = member_on(&a, &[], None, bare, p_tip_fill());
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: no plate names this addendum's wallets: the plates were made for the parent card; give the parent card with --card, and with --keys the mk1 plate of each new seat as well, your own new seat's too, and no record of a seat whose plate you give: the older plates name the older card",
    );
    // CARD = N's strings in the same chain, `--card` A and `--card` SA,
    // K = 1, KIT_PLATES the B-plate and the F-plate: exit 0, the heir's
    // path (the added cards leave a base card's run as it was).
    let o = member_on(
        &n,
        &[&a, &sa],
        Some("1"),
        vec![n.plate(0), n.plate(2)],
        p_tip_fill(),
    );
    exit(&o, 0);
    has_line(
        &err(&o),
        "  path @1: your seeds sign it; opens 52,560 blocks (328 to 402 days) after each UTXO confirms",
    );
}

#[test]
fn fj3_proc_page_journal_first() {
    // Spec §5f, "The journal: first pages": its five paragraphs exactly.
    let (name, title) = P_J3_PAGES[6];
    let p = p_page_exactly(name, title, &p_spec_page(title, 5));
    holds(&p, "Pre-print three pages at the front of the journal.");
}

#[test]
fn fj3_proc_replacing_a_seat_clause() {
    // Spec §5f *What J3 changes*, item 2: `mr procedure replacing-a-seat`'s
    // first paragraph holds the reworded parenthesis, and no longer the
    // old one.
    let p = procedure_page("replacing-a-seat");
    let first = squeezed(p.split("\n\n").nth(1).expect("the first paragraph"));
    holds(
        &first,
        "(choose word 1 from a free letter's words; `mr lost-or-stolen` prints a fresh letter for each seat it tells you to replace, and `mr create` lists the free letters when it refuses a used one)",
    );
    lacks(
        &squeezed(&p),
        "`mr create` lists them when it refuses a used one",
    );
}

#[test]
fn fj3_at66_runs_as_printed() {
    // Spec §5c "A forgotten passphrase" (§5f *A forgotten passphrase*,
    // AT66, errata E95): the page opens with AT66, whose `mr lost-or-stolen`
    // command is printed whole, and holds the two routes.
    let p = procedure_page("a-forgotten-passphrase");
    let paras: Vec<&str> = p.split("\n\n").collect();
    assert_eq!(paras[0], "A forgotten passphrase");
    assert_eq!(
        squeezed(paras[1]),
        "The root's passphrase covers every seed this root makes, together. Forget it and the root plate backs none of them; your signers still spend. If it is forgotten, run `mr lost-or-stolen MR1_CARD --destroyed root --root-letters LETTERS --card OTHER_CARD --held SEATS --network NET --height H --time T`, with every card in your kit (the live card as MR1_CARD, each other with `--card OTHER_CARD`), `--root-letters LETTERS` being the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed, the rest as `mr procedure something-is-lost-or-stolen-first-steps` says: a root without its passphrase backs nothing, like a burned one."
    );
    let sq = squeezed(&p);
    holds(
        &sq,
        "(a) engrave an ordinary ms1 plate of each root-made seed from its signer (`ms encode --phrase -`)",
    );
    holds(
        &sq,
        "(b) make a successor replacing each root-made seat (`mr procedure replacing-a-seat`)",
    );
    // Run what you print: the page's command, from its backticks, on
    // signet at the tip, RN's strings as MR1_CARD (no other card in RN's
    // kit: `--card OTHER_CARD` left out), LETTERS RN's later-card line
    // values, SEATS `@0,@1`.
    let cmd = backticked_command(paras[1], "mr lost-or-stolen");
    assert_eq!(
        shell_words(&cmd),
        s(&[
            "mr",
            "lost-or-stolen",
            "MR1_CARD",
            "--destroyed",
            "root",
            "--root-letters",
            "LETTERS",
            "--card",
            "OTHER_CARD",
            "--held",
            "SEATS",
            "--network",
            "NET",
            "--height",
            "H",
            "--time",
            "T",
        ])
    );
    let rn = rn_signet();
    let letters = crate::w14s1_cli::v_later_root_letters(&rn);
    assert_eq!(letters, s(&["--root-letters", "B,D"]));
    let mut fill = vec![
        ("MR1_CARD", rn.strings.clone()),
        ("LETTERS", s(&["B,D"])),
        ("SEATS", s(&["@0,@1"])),
        ("NET", s(&["signet"])),
    ];
    fill.extend(p_tip_fill());
    let o = run(&p_fill(&cmd, &fill, &["--card"]));
    exit(&o, 0);
    let t = out(&o);
    has_line(&t, "you hold seats @0 and @1");
    assert!(
        t.lines().any(|l| l.starts_with("journal: ")
            && l.ends_with(": the root plate destroyed; seats @0 and @1 left only on signers")),
        "{t}"
    );
}

/// RN on signet (`root_fixtures::j1()` with its keys from the root's
/// children on signet, `--root-first-card`, FX1's root on stdin).
fn rn_signet() -> Made {
    let mut j = crate::root_fixtures::j1();
    j.keys_from_children(mr_codec::Network::Signet, "");
    let a = j.create_args("signet", true);
    create_in(
        &first_card(a[1..].to_vec()),
        &fx_stdin(&crate::root_fixtures::FX1),
    )
}

#[test]
fn fj3_proc_rpi_restoring_when() {
    // Spec §5c "Restoring from the root plate", its **When** line as J3
    // rewords it (§5f *Texts J3 retires*): the pointer to the J3 page.
    let p = procedure_page("restoring-from-the-root-plate");
    let when = p.split("\n\n").nth(1).expect("the When paragraph");
    assert!(when.starts_with("**When:**"), "{when}");
    holds(
        &squeezed(when),
        "this route: `mr procedure a-seed-plate-or-signer-is-stolen`), your kit intact.",
    );
    lacks(&squeezed(when), "a later version of `mr`");
    // The page is RPI's copy, equal to the spec's §5c text.
    assert_eq!(
        p,
        format!(
            "Restoring from the root plate\n\n{}\n",
            crate::w1p0_stop7_texts::c8_body(
                "Restoring from the root plate",
                &p_spec_5c_body("Restoring from the root plate", "Re-minting a lost card")
            )
        )
    );
    // Run what you print: the pointer names a page `mr procedure` prints.
    let ptr = backticked_command(when, "mr procedure ");
    assert_eq!(ptr, "mr procedure a-seed-plate-or-signer-is-stolen");
    let o = run(&shell_words(&ptr)[1..]);
    exit(&o, 0);
    assert!(
        out(&o).starts_with("A seed plate or signer is stolen\n\n"),
        "{}",
        all(&o)
    );
}

#[test]
fn fj3_proc_rpi_forgotten_and_later_cards() {
    // Spec §5c "A forgotten passphrase" as J3 rewords it (§5f *Texts J3
    // retires*): the root paragraph holds routes (a) and (b) and no "later
    // version"; the seed paragraph holds the successor route.
    let p = procedure_page("a-forgotten-passphrase");
    assert_eq!(
        p,
        format!(
            "A forgotten passphrase\n\n{}\n",
            p_spec_5c_body("A forgotten passphrase", "An heir spending")
        )
    );
    let root = p
        .split("\n\n")
        .find(|x| x.starts_with("**The root's passphrase.**"))
        .expect("the root paragraph");
    let root = squeezed(root);
    holds(
        &root,
        "make a new backup now, before a signer fails, by one of two routes, (a) where a signer shows its seed's words, else (b)",
    );
    holds(
        &root,
        "(a) engrave an ordinary ms1 plate of each root-made seed from its signer (`ms encode --phrase -`)",
    );
    holds(
        &root,
        "(b) make a successor replacing each root-made seat (`mr procedure replacing-a-seat`) and sweep, while the signers still work.",
    );
    lacks(&p, "later version");
    let seed = p
        .split("\n\n")
        .find(|x| x.starts_with("**A seed's own passphrase.**"))
        .expect("the seed paragraph");
    holds(
        &squeezed(seed),
        "a successor replacing this seat: `mr procedure replacing-a-seat`",
    );
    // Run what you print: the seed paragraph's pointer.
    let ptr = backticked_command(seed, "mr procedure ");
    assert_eq!(ptr, "mr procedure replacing-a-seat");
    let o = run(&shell_words(&ptr)[1..]);
    exit(&o, 0);
    assert!(out(&o).starts_with("Replacing a seat\n\n"), "{}", all(&o));
    // `mr --help`'s "Later cards" paragraph ends "wipe as step 5 once the
    // words are used." (its last sentence removed).
    let help = mr_help();
    let later = help
        .split("\n\n")
        .find(|x| x.starts_with("**Later cards**"))
        .expect("the Later cards paragraph");
    assert!(
        squeezed(later).ends_with("wipe as step 5 once the words are used."),
        "{later}"
    );
    lacks(&help, "Loss\nand theft are a later version");
    lacks(
        &squeezed(&help),
        "Loss and theft are a later version of `mr`'s.",
    );
}

#[test]
fn fj3_proc_ms_encode_runs() {
    // r1 M-8 (run what you print): route (a)'s `ms encode --phrase -`, on
    // the pages "A lost item, kept as lost" and "A forgotten passphrase",
    // run as printed with each root-made seed of RN on stdin: its ms1
    // plate is the seed's (computed in process), and `mr verify` restores
    // RN's two seats from the two plates.
    let kept = procedure_page("a-lost-item-kept-as-lost");
    let forgot = procedure_page("a-forgotten-passphrase");
    for p in [&kept, &forgot] {
        holds(
            &squeezed(p),
            "engrave an ordinary ms1 plate of each root-made seed from its signer (`ms encode --phrase -`)",
        );
        assert_eq!(backticked_command(p, "ms encode"), "ms encode --phrase -");
    }
    let rn = rn();
    let fx = &crate::root_fixtures::FX1;
    let net = mr_codec::Network::Testnet;
    let seeds = [
        crate::root_fixtures::child_seed(fx, 'B', net, "", ""),
        crate::root_fixtures::child_seed(fx, 'D', net, "", ""),
    ];
    let mut plates = Vec::new();
    for x in &seeds {
        let want = ms1(x);
        if let Some(bin) =
            crate::jf8_pr64::tool_bin("MR_TEST_MS_BIN", "/scratch/cache/ci-tools/bin/ms", "ms-cli")
        {
            let cmd = format!(
                "printf '%s\\n' '{}' | {}",
                x.words_text().as_str(),
                backticked_command(&kept, "ms encode")
            );
            let (rc, o, e) = crate::jf8_pr64::run_tool(&bin, &cmd);
            assert_eq!(rc, 0, "{e}");
            assert_eq!(o.lines().next(), Some(want.as_str()), "{o}");
        }
        plates.push(want);
    }
    let mut a = s(&["verify"]);
    a.extend(rn.strings.iter().cloned());
    a.extend(s(&["--network", "testnet", "--seeds"]));
    a.extend(plates);
    let o = run(&a);
    exit(&o, 0);
}

#[test]
fn fj3_proc_first_steps_live_card() {
    // r3 M-3 (run what you print): "the live card as MR1_CARD, … the card
    // no other card in your kit replaces, which `mr export` with every card
    // names live". Bob's kit, N given first: `mr export` with every card,
    // completed by its refusals (the keys, then the missing seats' mk1
    // plates), names S live; the first-steps command then runs with S as
    // MR1_CARD and N with `--card`.
    let (name, title) = P_J3_PAGES[0];
    let p = p_page_exactly(name, title, &p_spec_page(title, 4));
    holds(
        &squeezed(&p),
        "which `mr export` with every card names live",
    );
    let n = n();
    let s_card = s_(&n);
    let mut a = s(&["export"]);
    a.extend(n.strings.iter().cloned());
    a.extend(s(&["--card", &s_card.value(), "--network", "testnet"]));
    a.extend(crate::root_fixtures::tip_args("testnet"));
    let o = run(&a);
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: export needs the keys: --keys MK1_PLATES or --seeds -",
    );
    assert!(out(&o).is_empty(), "{}", all(&o));
    // The refusal's `--seeds SEEDS`, SEEDS seed C's words (one value):
    // exit 1, the missing seats named, each with "give its mk1 plate with
    // `--keys`".
    a.extend(s(&["--seeds", &words('C', 1)]));
    let o = run(&a);
    exit(&o, 2);
    assert!(
        err(&o).lines().any(|l| l.starts_with(
            "mr: nothing to export for cards 1, 2: no member of them derives from the keys and seeds given"
        )),
        "{}",
        all(&o)
    );
    for l in [
        "warning: card 1: seat @0 (letter B, ",
        "warning: card 1: seat @2 (letter F, ",
        "warning: card 2: seat @0 (letter B, ",
        "warning: card 2: seat @2 (letter H, ",
    ] {
        assert!(
            err(&o)
                .lines()
                .any(|x| x.starts_with(l) && x.contains("give its mk1 plate with `--keys`")),
            "{l}: {}",
            all(&o)
        );
    }
    // Those plates, from Bob's kit: the B-plate, the F-plate and the
    // H-plate (one value each): exit 0, S named live.
    a.extend(s(&["--keys", &n.plate(0), &n.plate(2), &s_card.plate(2)]));
    let o = run(&a);
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!("live card: {} (set {})", s_card.digest, s_card.set_id),
    );
    let cmd = backticked_command(&p, "mr lost-or-stolen MR1_CARD");
    let mut fill = vec![
        ("MR1_CARD", s_card.strings.clone()),
        ("ITEM", s(&["ms1@2"])),
        ("OTHER_CARD", vec![n.value()]),
        ("SEATS", s(&["@0"])),
        ("NET", s(&["testnet"])),
    ];
    fill.extend(p_tip_fill());
    let o = run(&p_fill(&cmd, &fill, &[]));
    exit(&o, 0);
    assert!(
        err_lines(&o).iter().all(|l| !l.contains("is retired")),
        "{}",
        all(&o)
    );
}
