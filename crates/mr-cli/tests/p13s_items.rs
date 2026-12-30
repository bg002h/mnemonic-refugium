//! mr-batch-2 (spec §12, spec PR 115): the rows of TRACE's section
//! "mr-batch-2: twelve printed-command and wrong-data fixes (spec)", one
//! test per row, named as the row; `p13s_row_path_words` is in
//! `mr-codec`'s `b2_row_paths.rs`. Each block below is one section of the
//! build plan's authors (`design/PLAN_build_batch-2.md` §4.1); a block's
//! helpers carry its prefix (`s1_` to `s5_`). Expected texts are the
//! spec's, written out; values the spec does not print are computed by the
//! fixtures, each with a comment saying how.

// ---- section S1 begin ----

/// The signet fixtures' tip (TRACE **Fixtures**).
pub(crate) const S1_TIP: [&str; 4] = ["--height", "323000", "--time", "1793000000"];

/// The signet fixtures' template.
const S1_T: &str = "wsh(multi(2,@0,@1,@2))";

/// Seed `l` of TRACE's signet fixtures: the public BIP-39 24-word vector
/// whose entropy TRACE gives, no passphrase.
fn s1_seed(l: char) -> mr_codec::seeds::Seed {
    let hex = |h: &str| -> Vec<u8> {
        (0..h.len() / 2)
            .map(|k| u8::from_str_radix(&h[2 * k..2 * k + 2], 16).expect("hex"))
            .collect()
    };
    let e = match l {
        'A' => vec![0x00; 32],
        'H' => vec![0x7f; 32],
        'I' => vec![0x80; 32],
        'P' => vec![0xff; 32],
        'G' => hex("68a79eaca2324873eacc50cb9c6eca8cc68ea5d936f98787c60c7ebc74e6ce7c"),
        'J' => hex("9f6a2878b2520799a44ef18bc7df394e7061a224d2c33cd015b157d746869863"),
        x => panic!("no signet fixture seed {x}"),
    };
    mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &e, "")
        .expect("a BIP-39 vector")
}

/// Seed `l`'s ms1 plate (`fj1_common::ms1`).
pub(crate) fn s1_ms1(l: char) -> String {
    crate::fj1_common::ms1(&s1_seed(l))
}

/// rec(L@m/270028'/1'/i'): seed `l`'s signet record at seat `i`'s path.
fn s1_rec(l: char, i: u8) -> String {
    crate::m13a_common::record_of(
        &s1_seed(l),
        &format!("m/270028'/1'/{i}'"),
        mr_codec::Network::Signet,
    )
}

/// `mr create <S1_T> --network signet <tip> --preset none` and `rest`,
/// nothing on stdin.
pub(crate) fn s1_create(rest: &[String]) -> std::process::Output {
    let mut a: Vec<String> = ["create", S1_T, "--network", "signet"]
        .iter()
        .map(|x| (*x).to_owned())
        .collect();
    a.extend(S1_TIP.iter().map(|x| (*x).to_owned()));
    a.extend(["--preset".to_owned(), "none".to_owned()]);
    a.extend(rest.iter().cloned());
    crate::m13a_common::run_with_stdin(&a, "")
}

/// `--keys` with seat i's record of seed `ls[i]`.
pub(crate) fn s1_keys(ls: &[char]) -> Vec<String> {
    let mut v = vec!["--keys".to_owned()];
    for (i, l) in ls.iter().enumerate() {
        v.push(format!("@{i}={}", s1_rec(*l, i as u8)));
    }
    v
}

/// `--role` pairs of `rs`.
pub(crate) fn s1_roles(rs: &[&str]) -> Vec<String> {
    crate::fj1_common::roles(rs)
}

/// TRACE fixture X: seeds A, H, I; alice creator A, bob co-signer H, carol
/// open heir I.
pub(crate) fn s1_x() -> std::process::Output {
    let mut a = vec!["--seeds".to_owned()];
    a.extend(['A', 'H', 'I'].map(s1_ms1));
    a.extend(s1_keys(&['A', 'H', 'I']));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a.extend(s1_roles(&[
        "alice=creator:A",
        "bob=cosigner:H",
        "carol=heir:I",
    ]));
    a.extend(["--heir-card".to_owned(), "carol=open".to_owned()]);
    let o = s1_create(&a);
    crate::m11_common::code(&o, 0);
    o
}

/// TRACE fixture Y (the move from X), with `extra` roles (YD: dave the
/// helper).
pub(crate) fn s1_y(x: &std::process::Output, extra: &[&str]) -> std::process::Output {
    let mut rs = vec!["alice=creator:P", "bob=cosigner:G", "carol=heir:J"];
    rs.extend_from_slice(extra);
    s1_y_roles(x, &rs)
}

/// TRACE fixture Y's command with exactly the roles `rs` (W-14 stage 2's YE
/// and YDE take another token for bob or dave).
pub(crate) fn s1_y_roles(x: &std::process::Output, rs: &[&str]) -> std::process::Output {
    let mut a = vec!["--seeds".to_owned()];
    a.extend(['P', 'G', 'J'].map(s1_ms1));
    a.extend(s1_keys(&['P', 'G', 'J']));
    a.extend([
        "--sibling".to_owned(),
        crate::m13a_common::card_strings(x).join(" "),
    ]);
    a.extend(s1_roles(rs));
    a.extend(["--heir-card".to_owned(), "carol=open".to_owned()]);
    let o = s1_create(&a);
    crate::m11_common::code(&o, 0);
    o
}

/// TRACE fixture E (no `--seeds`; seat map P, A, H; carol an heir of seed P
/// with executor dave), with `extra` roles (E2: erin a sealed heir of P).
fn s1_e(extra: &[&str]) -> std::process::Output {
    let mut a = vec!["--seat-map".to_owned(), "P,A,H".to_owned()];
    a.extend(s1_keys(&['P', 'A', 'H']));
    a.push("--no-other-cards-on-these-paths".to_owned());
    let mut rs = vec![
        "alice=creator:P,A",
        "bob=cosigner:H",
        "carol=heir:P",
        "dave=helper",
    ];
    rs.extend_from_slice(extra);
    a.extend(s1_roles(&rs));
    a.extend(["--heir-card".to_owned(), "carol=executor:dave".to_owned()]);
    let o = s1_create(&a);
    crate::m11_common::code(&o, 0);
    o
}

/// The order of a move's step (2) line of `o`'s stdout, as printed (its
/// two-space indent included).
pub(crate) fn s1_step2(o: &std::process::Output) -> String {
    crate::m13a_common::lines(o)
        .into_iter()
        .find(|l| l.starts_with("  (2) put the new card and its plates in every kit"))
        .unwrap_or_else(|| panic!("no step (2):\n{}", crate::m11_common::all(o)))
}

/// The closing checklist's line of `o` that begins `head` (after "  - ").
pub(crate) fn s1_checklist_line(o: &std::process::Output, head: &str) -> String {
    let ls = crate::m13a_common::lines(o);
    let at = ls
        .iter()
        .position(|l| l == "closing checklist:")
        .expect("closing checklist");
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  - "))
        .find(|l| l.starts_with(&format!("  - {head}")))
        .unwrap_or_else(|| panic!("no checklist line {head:?}"))
        .clone()
}

/// The words of the first `mr verify` span of `line`, its placeholders
/// filled by `fills` (`fj1_common::span_args` and `fill`): the printed
/// command, run by [`s1_run`] without its verb retyped.
pub(crate) fn s1_printed(line: &str, fills: &[(&str, Vec<String>)]) -> Vec<String> {
    let words = crate::fj1_common::span_args(line, "mr verify ");
    crate::fj1_common::fill(&words, fills)
}

/// Runs `mr` with `words` (a printed command's words, "mr" dropped).
pub(crate) fn s1_run(words: &[String]) -> std::process::Output {
    crate::fj1_common::run(words)
}

/// stdout's last line of a run.
pub(crate) fn s1_last(o: &std::process::Output) -> String {
    crate::m11_common::out(o)
        .trim_end()
        .lines()
        .last()
        .unwrap_or("")
        .to_owned()
}

#[test]
fn p13s_move_step2_text() {
    // Spec §7 `create` *Siblings*, step (2) of the order of a move
    // (mr-batch-2 item 1). Y's step (2) reads exactly the spec's line,
    // steps (1), (3) and (4) as before, and the closing checklist's
    // co-signer line the step points to comes after it. Y's digest
    // 50eefabe50b64a90 is TRACE's measured value. The step's `--digest`
    // command, taken from the line and run with Y's strings, passes.
    let x = s1_x();
    let y = s1_y(&x, &[]);
    let ls = crate::m13a_common::lines(&y);
    let at = ls
        .iter()
        .position(|l| l.starts_with("the order of a move from set d11092616b86d819"))
        .expect("the order of a move");
    assert_eq!(ls[at + 1], "  (1) engrave the new card and mint its plates");
    assert_eq!(
        ls[at + 2],
        "  (2) put the new card and its plates in every kit, with the kit's new set id and digest lines as its current ones, and its extra plates at their places, and at each kit run `mr verify MR1_CARD --network signet --digest 50eefabe50b64a90` and, at a kit that holds a seed, the `mr verify` line the closing checklist below gives its holder, or, at a kit that holds none (a helper's, or an executor's without letters), `mr verify MR1_CARD --network signet --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS`, each with the new card's plates only (never those step (4) keeps for the old set) and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments the kit's new notes give"
    );
    assert!(ls[at + 3].starts_with("  (3) only then sweep the old set into the new one"));
    assert!(ls[at + 4].starts_with(
        "  (4) keep the old card and its plates in every kit (an `upgrade` card with its (0, 0) md1, the re-mint input, retired with it; a replaced seed's ms1 plate included, since the old set's funds need it; a new seed that reuses its letter then puts two seeds of one letter in those kits, which `create` warns of)"
    ));
    let pointed = ls
        .iter()
        .position(|l| l.starts_with("  - each co-signer, and each heir whose card is open, runs "))
        .expect("the checklist line step (2) points to");
    assert!(pointed > at + 2, "the checklist line is not below step (2)");
    // Run what you print: the step's first command.
    let card = crate::m13a_common::card_strings(&y);
    let d = s1_run(&s1_printed(&ls[at + 2], &[("MR1_CARD", card)]));
    crate::m11_common::code(&d, 0);
    crate::m11_common::has(&d, "card digest: matches");
    assert!(
        s1_last(&d).starts_with(&format!(
            "{} seats @0, @1, @2: ",
            crate::fj1_common::NO_KEY_AT
        )),
        "{}",
        crate::m11_common::all(&d)
    );
}

#[test]
fn p13s_move_step2_cosigner_runs() {
    // Spec §7 `create` *Siblings*, step (2) (mr-batch-2 item 1), followed
    // at Bob's Y kit (seed G; his Y plates for @0 and @2, read off the
    // kit lines naming his kit; his Y values, read off his kit notes):
    // the pointer followed to the closing checklist's co-signer line passes,
    // as does the step's `--digest` command. RED (refusal pins, kept): the
    // seedless form at his seed-holding kit, and the checklist line with
    // the X plates step (4) keeps added.
    let x = s1_x();
    let y = s1_y(&x, &[]);
    let step = s1_step2(&y);
    let at = step
        .find("at a kit that holds a seed, the `mr verify` line the closing checklist below gives its holder")
        .expect("the pointer to the closing checklist");
    let card = crate::m13a_common::card_strings(&y);
    let plates = crate::jf8_runprint::kit_plates(&y, "bob");
    let values = crate::jf8_runprint::kit_values(&y, "bob");
    assert_eq!(
        (plates.len(), values.len()),
        (2, 2),
        "{plates:?} {values:?}"
    );
    assert!(
        values.iter().all(|v| v.starts_with("7f7d460f9d8fcf9f:@")),
        "{values:?}"
    );
    let line = s1_checklist_line(
        &y,
        "each co-signer, and each heir whose card is open, runs ",
    );
    let fills = |p: &[String]| -> Vec<(&'static str, Vec<String>)> {
        vec![
            ("MR1_CARD", card.clone()),
            ("THEIR_OWN_SEED", vec![s1_ms1('G')]),
            ("THEIR_KIT_MK1_PLATES", p.to_vec()),
            (
                "THEIR_KIT_SEAT_CHECKS",
                crate::fj1_common::check_args(&values),
            ),
        ]
    };
    let v = s1_run(&s1_printed(&line, &fills(&plates)));
    crate::m11_common::code(&v, 0);
    assert_eq!(
        s1_last(&v),
        "verify: passed",
        "{}",
        crate::m11_common::all(&v)
    );
    let d = s1_run(&s1_printed(&step[..at], &[("MR1_CARD", card.clone())]));
    crate::m11_common::code(&d, 0);
    assert!(
        s1_last(&d).starts_with(&format!(
            "{} seats @0, @1, @2: ",
            crate::fj1_common::NO_KEY_AT
        )),
        "{}",
        crate::m11_common::all(&d)
    );
    // RED pin 1: the seedless form (the step's third command, the former
    // step-(2) command) at Bob's kit.
    let rest = &step[at..];
    let seedless = rest
        .find("(a helper's, or an executor's without letters), ")
        .expect("the seedless form");
    let r = s1_run(&s1_printed(
        &rest[seedless..],
        &[
            ("MR1_CARD", card.clone()),
            ("THEIR_KIT_PLATES", plates.clone()),
            (
                "THEIR_KIT_SEAT_CHECKS",
                crate::fj1_common::check_args(&values),
            ),
        ],
    ));
    crate::m11_common::code(&r, 2);
    let first = crate::m13a_common::err_lines(&r)
        .into_iter()
        .find(|l| l.starts_with("mr: "))
        .unwrap_or_default();
    assert!(
        first.starts_with("mr: seat @1, letter G: no seed and no plate given"),
        "{first}"
    );
    // RED pin 2: the checklist line with his X plates for @0 and @2 added
    // (those step (4) keeps for the old set).
    let mut both = plates.clone();
    both.extend(crate::jf8_runprint::kit_plates(&x, "bob"));
    assert_eq!(both.len(), 4);
    let r = s1_run(&s1_printed(&line, &fills(&both)));
    crate::m11_common::code(&r, 1);
    crate::m11_common::has(
        &r,
        "mr: the seating rule fails: plate 3 at seat @0's path m/270028'/1'/0' carries fingerprint 5436d724, but the card declares 244c267a for seat @0: ",
    );
}

#[test]
fn p13s_move_step2_helper_runs() {
    // Spec §7 `create` *Siblings*, step (2) (mr-batch-2 item 1): at Dave's
    // YD kit (a helper: no seed; his YD plates for @0, @1, @2 and his three
    // values), the seedless command, taken from the step after "(a helper's,
    // or an executor's without letters), ", passes.
    let x = s1_x();
    let yd = s1_y(&x, &["dave=helper"]);
    let step = s1_step2(&yd);
    let at = step
        .find("or, at a kit that holds none (a helper's, or an executor's without letters), ")
        .expect("the seedless form");
    let plates = crate::jf8_runprint::kit_plates(&yd, "dave");
    let values = crate::jf8_runprint::kit_values(&yd, "dave");
    assert_eq!(
        (plates.len(), values.len()),
        (3, 3),
        "{plates:?} {values:?}"
    );
    let v = s1_run(&s1_printed(
        &step[at..],
        &[
            ("MR1_CARD", crate::m13a_common::card_strings(&yd)),
            ("THEIR_KIT_PLATES", plates),
            (
                "THEIR_KIT_SEAT_CHECKS",
                crate::fj1_common::check_args(&values),
            ),
        ],
    ));
    crate::m11_common::code(&v, 0);
    assert_eq!(
        s1_last(&v),
        "verify: passed",
        "{}",
        crate::m11_common::all(&v)
    );
}

/// Seat `i`'s "seat map unverified" line of `o`.
fn s1_typed(o: &std::process::Output, i: u8) -> String {
    crate::jf8_c_r1::typed_line(o, i)
}

/// A seat-map line's text for E's seats (spec §5c *Seed letters*, the
/// command as E51 item 9 prints it), before any clause.
fn s1_typed_text(i: u8, l: char, first: &str, last: &str) -> String {
    format!(
        "seat {i}: letter {l} typed, not checked against a seed (block `{first}` … `{last}`): the holder of that seed must run `mr verify MR1_CARD --network signet --seeds - --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds) at their kit before the first deposit"
    )
}

/// Alice's fill of E's seat-0 command (her kit's seeds P and A, her plate
/// for @2 and her value), run as printed.
fn s1_alice_seat0(e: &std::process::Output) -> std::process::Output {
    let plates = crate::jf8_runprint::kit_plates(e, "alice");
    let values = crate::jf8_runprint::kit_values(e, "alice");
    assert_eq!(
        (plates.len(), values.len()),
        (1, 1),
        "{plates:?} {values:?}"
    );
    s1_run(&s1_printed(
        &s1_typed(e, 0),
        &[
            ("MR1_CARD", crate::m13a_common::card_strings(e)),
            ("THEIR_SEED", vec![s1_ms1('P'), s1_ms1('A')]),
            ("THEIR_KIT_PLATES", plates),
            (
                "THEIR_KIT_SEAT_CHECKS",
                crate::fj1_common::check_args(&values),
            ),
        ],
    ))
}

#[test]
fn p13s_seatmap_closed_heir_text() {
    // Spec §5c *Seed letters* (mr-batch-2 item 2): a seat whose seed an
    // open holder's kit and one or more closed heirs' kits hold keeps its
    // command and ends with the clause, one-heir and two-or-more forms,
    // names in `--role` order. E: carol (executor) shares P with alice.
    // E2: erin (sealed) too. E3 (this row's own leg, Build impact (2)'s
    // order): fay and erin, `--role fay` before `--role erin`, three names.
    // E4 (Build impact (2)): seat 2's seed H held only by sealed heir bob,
    // the seat-line command and no clause. Controls: E's seats 1 and 2.
    let e = s1_e(&[]);
    assert_eq!(
        s1_typed(&e, 0),
        format!(
            "{}; heir carol, whose card is sealed or with an executor, checks this seat instead with the seat-key lines their kit notes give",
            s1_typed_text(0, 'P', "useless", "zoo")
        )
    );
    assert_eq!(s1_typed(&e, 1), s1_typed_text(1, 'A', "abandon", "avocado"));
    assert_eq!(s1_typed(&e, 2), s1_typed_text(2, 'H', "hybrid", "lend"));
    let e2 = s1_e(&["erin=heir:P"]);
    assert_eq!(
        s1_typed(&e2, 0),
        format!(
            "{}; heirs carol and erin, whose cards are sealed or with an executor, check this seat instead with the seat-key lines their kit notes give",
            s1_typed_text(0, 'P', "useless", "zoo")
        )
    );
    let e3 = s1_e(&["fay=heir:P", "erin=heir:P"]);
    assert_eq!(
        s1_typed(&e3, 0),
        format!(
            "{}; heirs carol, fay and erin, whose cards are sealed or with an executor, check this seat instead with the seat-key lines their kit notes give",
            s1_typed_text(0, 'P', "useless", "zoo")
        )
    );
    // E4: bob a sealed heir of H (`--heir-card bob=sealed`), the only kit
    // holding H.
    let mut a = vec!["--seat-map".to_owned(), "P,A,H".to_owned()];
    a.extend(s1_keys(&['P', 'A', 'H']));
    a.push("--no-other-cards-on-these-paths".to_owned());
    a.extend(s1_roles(&["alice=creator:P,A", "bob=heir:H"]));
    a.extend(["--heir-card".to_owned(), "bob=sealed".to_owned()]);
    let e4 = s1_create(&a);
    crate::m11_common::code(&e4, 0);
    assert_eq!(
        s1_typed(&e4, 2),
        "seat 2: letter H typed, not checked against a seed (block `hybrid` … `lend`): the holder of that seed must run `mr verify --network signet --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds) at their kit before the first deposit"
    );
    // Run what you print: Alice's fill of seat 0's command at her E kit.
    let v = s1_alice_seat0(&e);
    crate::m11_common::code(&v, 0);
    assert_eq!(
        s1_last(&v),
        "verify: passed",
        "{}",
        crate::m11_common::all(&v)
    );
}

#[test]
fn p13s_seatmap_closed_heir_runs() {
    // Spec §5c *Seed letters* (mr-batch-2 item 2), run what you print at
    // E. Alice (the open holder of P) fills seat 0's command: passes.
    // Carol (executor-mode, seed P, no card) follows the clause to the
    // closing checklist's line for an heir whose card is sealed or with an
    // executor (plan §3.3, review r1 M-3), THEIR_KIT_SEAT_LINES a file of
    // her kit's "seat key:" lines: passes. RED (refusal pin, kept): seat
    // 0's command followed literally at Carol's kit, which holds no card,
    // plate or value, is a usage error.
    let e = s1_e(&[]);
    let seat0 = s1_typed(&e, 0);
    assert!(
        seat0.ends_with("; heir carol, whose card is sealed or with an executor, checks this seat instead with the seat-key lines their kit notes give"),
        "{seat0}"
    );
    let v = s1_alice_seat0(&e);
    crate::m11_common::code(&v, 0);
    assert_eq!(
        s1_last(&v),
        "verify: passed",
        "{}",
        crate::m11_common::all(&v)
    );
    // Carol: her kit's seat-key lines, in a file.
    let lines: Vec<String> = crate::fj1_common::kit_notes(&crate::m11_common::out(&e), "carol")
        .into_iter()
        .filter(|l| l.starts_with("seat key: "))
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("p13s_s1_seat_lines");
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let file = dir.join("carol.txt");
    std::fs::write(&file, lines.join("\n") + "\n").expect("seat lines");
    let line = s1_checklist_line(
        &e,
        "each heir whose card is sealed or with an executor runs ",
    );
    let c = s1_run(&s1_printed(
        &line,
        &[
            ("THEIR_OWN_SEED", vec![s1_ms1('P')]),
            ("THEIR_KIT_SEAT_LINES", vec![file.display().to_string()]),
        ],
    ));
    crate::m11_common::code(&c, 0);
    crate::m11_common::has(&c, "seed 1 → seat @0 (agrees with its seat-key line)");
    crate::m11_common::has(&c, "verify: passed for the seeds these lines name");
    // RED pin: seat 0's command followed literally at Carol's kit.
    let card: Vec<String> = Vec::new();
    let k = crate::jf8_c_r1::KitIn {
        seed: s1_ms1('P'),
        plates: Vec::new(),
        records: Vec::new(),
        values: Vec::new(),
        card: &card,
    };
    let r = crate::jf8_c_r1::follow_typed_line(&e, 0, &k);
    crate::m11_common::code(&r, 64);
    crate::m11_common::has(
        &r,
        "error: a value is required for '--keys <mk1…|records>...' but none was supplied",
    );
}

/// The stdout line of `m` that begins `head`.
fn s1_line(m: &crate::fj1_common::Made, head: &str) -> String {
    m.lines()
        .into_iter()
        .find(|l| l.starts_with(head))
        .unwrap_or_else(|| panic!("no line {head:?} in:\n{}", m.stdout))
}

#[test]
fn p13s_addition_step2_runs() {
    // Spec §5d *The order of an addition and of a successor*, step 2
    // (mr-batch-2 item 3), at fj1's A (set id 40ca06694f00706b, digest
    // 5d45d1560819f5ad, TRACE's measured values): the line reads exactly
    // the spec's, and its first command, MR1_CARD A's strings, passes.
    let n = crate::fj1_common::n();
    let a = crate::fj1_common::a(&n);
    assert_eq!(
        (a.set_id.as_str(), a.digest.as_str()),
        ("40ca06694f00706b", "5d45d1560819f5ad")
    );
    let l = s1_line(&a, "2. Put this addendum");
    // Run what you print first (RED: today's span `mr verify --digest
    // 5d45d1560819f5ad`, run as printed, exits 2).
    let v = s1_run(&s1_printed(&l, &[("MR1_CARD", a.strings.clone())]));
    crate::m11_common::code(&v, 0);
    let out = crate::m11_common::out(&v);
    let last2: Vec<&str> = out.trim_end().lines().rev().take(2).collect();
    assert!(
        last2[0].starts_with(&format!("{} seats @0, @3: ", crate::fj1_common::NO_KEY_AT)),
        "{out}"
    );
    assert_eq!(last2[1], "card digest: matches", "{out}");
    assert_eq!(
        l,
        "2. Put this addendum and its plates in every kit. At each kit, run `mr verify MR1_CARD --network testnet --digest 5d45d1560819f5ad`, MR1_CARD the kit's copy of this addendum's strings, and `mr verify` with that kit's seeds and plates (its new seats' plates too, as the kit sheets above list them: the older plates name the older card) and `--card` for every other card of this set, add the kit's lines for set 40ca06694f00706b (its set id, card digest and `--seat-check 40ca06694f00706b:@<i>=…` lines, as the kit sheets above give them), and write the date in your journal."
    );
    // Lines 1 and 3 unchanged (spec §5d, <d> filled).
    assert_eq!(
        s1_line(&a, "1. "),
        "1. Engrave this addendum and mint its new seats' plates (an ms1 plate for each new seed, mk1 plates as the kit sheets above list)."
    );
    assert_eq!(
        s1_line(&a, "3. "),
        "3. Only then take addresses from this addendum, with `--kits-updated 5d45d1560819f5ad`. The parent's funds are not touched."
    );
}

#[test]
fn p13s_successor_step2_runs() {
    // Spec §5d *The order of an addition and of a successor*, step 2
    // (mr-batch-2 item 3), at fj1's S (set id 40d43f4290b4615a, digest
    // 26ad3b5d30da5640, TRACE's measured values): the line reads exactly
    // the spec's, and its first command, MR1_CARD S's strings, passes.
    let n = crate::fj1_common::n();
    let s = crate::fj1_common::s_(&n);
    assert_eq!(
        (s.set_id.as_str(), s.digest.as_str()),
        ("40d43f4290b4615a", "26ad3b5d30da5640")
    );
    let l = s1_line(&s, "2. Put this successor");
    // Run what you print first (RED: today's span `mr verify --digest
    // 26ad3b5d30da5640`, run as printed, exits 2).
    let v = s1_run(&s1_printed(&l, &[("MR1_CARD", s.strings.clone())]));
    crate::m11_common::code(&v, 0);
    crate::m11_common::has(&v, "card digest: matches");
    assert!(
        s1_last(&v).starts_with(&format!(
            "{} seats @0, @1, @2: ",
            crate::fj1_common::NO_KEY_AT
        )),
        "{}",
        crate::m11_common::all(&v)
    );
    assert_eq!(
        l,
        "2. Put this successor and its new plates in every kit. At each kit, run `mr verify MR1_CARD --network testnet --digest 26ad3b5d30da5640`, MR1_CARD the kit's copy of this successor's strings, and `mr verify` with that kit's seeds and plates (its new seats' plates too, as the kit sheets above list them: the older plates name the older card) and `--card` for every other card of this set, make the kit's lines for set 40d43f4290b4615a its current ones (its set id, card digest and `--seat-check 40d43f4290b4615a:@<i>=…` lines, as the kit sheets above give them), and write the date in your journal."
    );
}

// ---- section S1 end ----

// ---- section S2 begin ----
// Item 4 (spec §12, §5d AT4): the `--seeds` and passphrase clauses. TRACE
// rows `p13s_at4_text`, `p13s_at4_seedless_runs`, `p13s_at4_passphrase_runs`
// and `p13s_at4_passphrase_unchecked_runs`; their notation (RB, RC, RB′,
// PB, ADD, HNQ, HNQ1, HR) and Fill rule are TRACE's.

/// The fj1 fixtures' card type.
type S2Made = crate::fj1_common::Made;

/// The passphrase the PB and HNQ fixtures give seed 1 (B).
const S2_PP: &str = "pp-test";

/// AT4's text (§5d, mr-batch-2 item (4)) for a shape without the hot seat,
/// written out from the spec with `\"` read as `"`: `{d}` the card's
/// digest, `{card}` its strings, `{shape}` "--shape <k> " or nothing,
/// `{chain}` <chain cards>, `{fp}` <FP_SEATS>.
const S2_AT4: &str = "no address is printed for this card yet. Once every holder has told you that `mr verify --digest {d}` passed at their kit (mailing the card is not enough), take addresses with `mr address {card} --network testnet {shape}--epoch E --slot S --index I --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS --kits-updated {d} --height H --time T {chain}` (at its seeds prompt, KIT_SEEDS), E and S from `mr current`, I the next unused index, KIT_SEEDS this kit's seeds (words or ms1 plates, one seed per line), KIT_PLATES this kit's mk1 plates, and KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag, leaving `--seeds -` out when KIT_SEEDS is empty (this kit holds no seed) and `--keys` out when it holds no plate and no record; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds; H and T are the tip's block height and median time past when you run it (`blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`). Give the mk1 plate of each new seat that this card's kit sheet lists as well, your own seat's too, and no record of a seat whose plate you give: the older plates name the older card";

/// The `--seeds` clause the seedless rows follow (§5d AT4, item (4)).
const S2_SEEDS_CLAUSE: &str =
    "leaving `--seeds -` out when KIT_SEEDS is empty (this kit holds no seed)";

/// [`S2_AT4`] filled for `card`'s shape `shape`, its chain `chain` and
/// <FP_SEATS> `fp` (a chunked card's strings one double-quoted value, §5d).
pub(crate) fn s2_at4_want(
    card: &S2Made,
    shape: Option<usize>,
    chain: &[&S2Made],
    fp: &str,
) -> String {
    let chain: Vec<String> = chain
        .iter()
        .map(|c| match c.strings.as_slice() {
            [one] => format!("--card {one}"),
            many => format!("--card \"{}\"", many.join(" ")),
        })
        .collect();
    S2_AT4
        .replace("{d}", &card.digest)
        .replace("{card}", &card.strings.join(" "))
        .replace(
            "{shape}",
            &shape.map_or_else(String::new, |k| format!("--shape {k} ")),
        )
        .replace("{chain}", &chain.join(" "))
        .replace("{fp}", fp)
}

/// RB: `record_at(&own_seed('B', 0, "pp-test"), 0, 0)` (fp 1b2d827a).
pub(crate) fn s2_rb() -> String {
    crate::fj1_common::record_at(&crate::root_fixtures::own_seed('B', 0, S2_PP), 0, 0)
}

/// RB′: RB with passphrase "pp-tset" (fp de385011).
pub(crate) fn s2_rb_typo() -> String {
    crate::fj1_common::record_at(&crate::root_fixtures::own_seed('B', 0, "pp-tset"), 0, 0)
}

/// RC: `record_at(&own_seed('C', 1, "pp-test"), 1, 0)` (fp f18129c0).
fn s2_rc() -> String {
    crate::fj1_common::record_at(&crate::root_fixtures::own_seed('C', 1, S2_PP), 1, 0)
}

/// HR (child 24/3 of B with "pp-test" at seat @2, round 1:
/// m/270028'/1'/34', fp 4646f254), or child `index`'s record there.
fn s2_hr(index: u32) -> String {
    use crate::fj1_common::{child, record_at};
    record_at(
        &child(&crate::root_fixtures::own_seed('B', 0, S2_PP), index),
        2,
        1,
    )
}

/// PB(roles, seeds, passphrases, K1), `extra` appended (TRACE): N's blocks,
/// `--seat-map B,C,F --keys @0=RB K1 @2=F2r0`, the roles,
/// `--hot-cold-seed`, `--seeds` (each seed's words) and each
/// `--passphrase`.
pub(crate) fn s2_pb(
    rs: &[&str],
    seeds: &[(char, usize)],
    pps: &[&str],
    k1: String,
    extra: &[&str],
) -> S2Made {
    use crate::fj1_common::*;
    let mut a = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    a.extend([format!("@0={}", s2_rb()), k1, key('F', 2, 0)]);
    a.extend(roles(rs));
    a.push("--hot-cold-seed".to_owned());
    a.push("--seeds".to_owned());
    a.extend(seeds.iter().map(|&(l, i)| words(l, i)));
    // Each `K=pw` is given as `K=-`, its passphrase answered twice on stdin.
    let mut before = String::new();
    for p in pps {
        let (k, pw) = p.split_once('=').expect("K=pw");
        a.extend(s(&["--passphrase", &format!("{k}=-")]));
        before.push_str(&format!("{pw}\n{pw}\n"));
    }
    a.extend(s(extra));
    create_after(&a, &before)
}

/// ADD(base, T, keys) (TRACE): an addendum of `base` with template `t`, the
/// keys `keys`, and the base's roles and role flags `flags`.
fn s2_add(base: &S2Made, t: &str, keys: Vec<String>, flags: &[&str]) -> S2Made {
    use crate::fj1_common::*;
    let mut a = s(&[
        "--addendum-to",
        &base.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&[t]),
        "--keys",
    ]);
    a.extend(keys);
    a.extend(s(flags));
    create(&a)
}

/// "ADD as CO": ADD(base, `wsh(multi(2,@0,@2))`, @0=RB @2=F2r0).
pub(crate) fn s2_add_co(base: &S2Made, flags: &[&str]) -> S2Made {
    s2_add(
        base,
        "wsh(multi(2,@0,@2))",
        vec![format!("@0={}", s2_rb()), crate::fj1_common::key('F', 2, 0)],
        flags,
    )
}

/// HNQ (`hnq1` false) or HNQ1 on `hnq` (TRACE), the roles `rs`.
pub(crate) fn s2_hnq(hnq: Option<&S2Made>, rs: &[&str]) -> S2Made {
    use crate::fj1_common::*;
    let mut a = match hnq {
        None => s(&[
            "--shapes",
            &hn_shapes(),
            "--seat-map",
            "B,D,hot",
            "--hot-child",
            "B:24",
            "--hot",
            "@2",
            "--first-hot-child",
            "B",
        ]),
        Some(b) => s(&[
            "--supersedes",
            &b.value(),
            "--no-other-addenda",
            "--replace",
            "@2",
            "--hot-child",
            "B:24",
        ]),
    };
    a.extend(s(&[
        "--seeds",
        &words('B', 0),
        "--passphrase",
        "1=-",
        "--keys",
    ]));
    a.extend([format!("@0={}", s2_rb()), key('D', 1, 0)]);
    a.extend(roles(rs));
    create_after(&a, "pp-test\npp-test\n")
}

/// Kit `name`'s mk1 plates (TRACE's Fill rule): the plate of every "kit mk1
/// plate for seat" line of `m`'s stdout naming the kit (and, with
/// `new_to_set`, every "if new to this set, mk1 plate for seat" line), in
/// order; a line's `mk encode` command is run in process (`plate_of`),
/// its XPUB, where it has one, the xpub of `rec_of(seat)`.
fn s2_kit_plates(
    m: &S2Made,
    name: &str,
    new_to_set: bool,
    rec_of: &dyn Fn(u8) -> String,
) -> Vec<String> {
    use crate::fj1_common::*;
    let mut v = Vec::new();
    for l in m.lines() {
        let tail = if let Some(t) = l.strip_prefix("kit mk1 plate for seat @") {
            t
        } else if let Some(t) = l.strip_prefix("if new to this set, mk1 plate for seat @") {
            if !new_to_set {
                continue;
            }
            t
        } else {
            continue;
        };
        let seat: u8 = tail[..tail.find(|c: char| !c.is_ascii_digit()).expect("a seat")]
            .parse()
            .expect("a seat number");
        // "(kit carol)", "(kits alice, bob: one plate each)".
        let holders = l.rsplit_once("(kit").expect("holders").1;
        let holders = holders
            .trim_start_matches('s')
            .split(':')
            .next()
            .expect("names");
        if !holders
            .trim_end_matches(')')
            .split(',')
            .any(|h| h.trim() == name)
        {
            continue;
        }
        let cmd = mk_cmd_of(&l);
        let cmd = if cmd.contains("XPUB") {
            cmd.replace("XPUB", &xpub_of(&rec_of(seat)))
        } else {
            cmd
        };
        v.push(plate_of(&cmd));
    }
    v
}

/// Kit `name`'s seat-check values on each card of `cards`, in order, each
/// once (TRACE's Fill rule).
fn s2_kit_values(cards: &[&S2Made], name: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for c in cards {
        for x in c.seat_checks(name) {
            if !v.contains(&x) {
                v.push(x);
            }
        }
    }
    v
}

/// Stderr's first line that begins "mr: ".
fn s2_mr_line(o: &std::process::Output) -> String {
    crate::fj1_common::err(o)
        .lines()
        .find(|l| l.starts_with("mr: "))
        .unwrap_or_else(|| panic!("no mr: line in:\n{}", crate::fj1_common::all(o)))
        .to_owned()
}

/// Runs the AT4 command of `line` as printed at a kit that holds seed B
/// (passphrase `pp-test`) and `seeds`: the seeds typed at the prompt, B
/// first, then the empty line that ends them and B's passphrase, with
/// `--passphrase-stdin N` added for each of `pps`, the passphrase `pp-test` once each (item 10 (g)); `plates` and `checks` are
/// the kit's, `keys` any device records added to `--keys`.
fn s2_at4_run(
    line: &str,
    seeds: &[String],
    plates: &[String],
    checks: &[String],
    keys: &[String],
    pps: &[usize],
) -> std::process::Output {
    use crate::fj1_common::*;
    let mut all_seeds = vec![words('B', 0)];
    all_seeds.extend(seeds.iter().cloned());
    let mut fills = kit_fills(
        &all_seeds,
        &[plates.to_vec(), keys.to_vec()].concat(),
        checks,
    );
    fills.push(("HOT_RECORD", vec![]));
    let mut a = fill(&span_args(line, "mr address "), &fills);
    for n in pps {
        a.extend(s(&["--passphrase-stdin", &n.to_string()]));
    }
    crate::seeds_stdin::run(&a, &format!("{S2_PP}\n").repeat(pps.len()))
}

/// One leg of `p13s_at4_passphrase_runs`: a kit and what TRACE measured.
struct S2Leg<'a> {
    /// The leg's name, for messages.
    name: &'a str,
    /// The later card's AT4 line for the shape.
    line: String,
    /// KIT_SEEDS (words, seed B's not among them), KIT_PLATES,
    /// KIT_SEAT_CHECKS.
    seeds: Vec<String>,
    plates: Vec<String>,
    checks: Vec<String>,
    /// The seeds' positions that carry the passphrase `pp-test`.
    pps: Vec<usize>,
    /// The address line the run prints.
    address: &'a str,
}

/// Follows AT4's command for `leg` (item 10 (g)): one run, exit 0, the
/// leg's address.
fn s2_follow(leg: &S2Leg) -> std::process::Output {
    use crate::fj1_common::*;
    let o = s2_at4_run(
        &leg.line,
        &leg.seeds,
        &leg.plates,
        &leg.checks,
        &[],
        &leg.pps,
    );
    assert_eq!(o.status.code(), Some(0), "{}:\n{}", leg.name, all(&o));
    assert_eq!(address_lines(&o), 1, "{}:\n{}", leg.name, all(&o));
    has_line(&out(&o), leg.address);
    o
}

/// AHE's AT4 command, taken from AHE's stdout, run at Erin's kit as TRACE
/// fills it: `--seeds "KIT_SEEDS"` left out as the line's own clause says
/// (`seeds_flag_kept` false), or kept and given no value (the RED); the
/// output.
fn s2_ahe_erin(seeds_flag_kept: bool) -> std::process::Output {
    use crate::fj1_common::*;
    let n = n();
    let ahe = create(&a_args(&n, &["--role", "erin=helper"]));
    let line = at4_line(&ahe, None);
    // KIT_PLATES: A's plate for @3 and her new-to-set plates for @0, @1, @2
    // (the latter two minted from C1r0 and F2r0, the records those lines name).
    let rec_of = |seat: u8| match seat {
        1 => rec('C', 1, 0),
        2 => rec('F', 2, 0),
        x => panic!("no record owed for seat @{x}"),
    };
    let plates = s2_kit_plates(&ahe, "erin", true, &rec_of);
    assert_eq!(plates.len(), 4, "erin's plates: @3, @0, @1, @2");
    let values = ahe.seat_checks("erin");
    assert_eq!(values.len(), 2, "erin's values: @0 and @3");
    let mut words_ = span_args(&line, "mr address ");
    if seeds_flag_kept {
        // Today's text: `--seeds` kept, KIT_SEEDS empty.
        words_.retain(|w| w != "KIT_SEEDS");
    } else {
        // The line's own clause: leave `--seeds "KIT_SEEDS"` out.
        holds(&line, S2_SEEDS_CLAUSE);
    }
    run(&fill(&words_, &kit_fills(&[], &plates, &values)))
}

/// AHE's address at Erin's kit (TRACE `p13s_at4_seedless_runs`).
const S2_AHE_ADDRESS: &str = "address (receive, index 0, shape 0 (id 93133d09)): tb1q34dej5tyeq370rjmfpa2n8a7u7aw3p44k0q5umv77ptpruht4npq0kcmk2";

#[test]
fn p13s_at4_text() {
    use crate::fj1_common::*;
    let n = n();
    let a = a(&n);
    // <FP_SEATS>: the seats A's (and S's) Fingerprints TLV declares, non-zero,
    // read from the card (measured: A's "@0 and @3", S's "@0, @1 and @2").
    let fps = |m: &S2Made| -> Vec<usize> {
        let f = m.card().card_seats().fingerprints.clone();
        (0..f.len())
            .filter(|&i| matches!(f[i], Some(x) if x != bitcoin::bip32::Fingerprint::default()))
            .collect()
    };
    assert_eq!(fps(&a), vec![0, 3]);
    assert_eq!(
        lines_with(&a, "no address is printed for this card yet"),
        vec![s2_at4_want(&a, None, &[&n], "@0 and @3")],
        "A's AT4 line"
    );
    let s = s_(&n);
    assert_eq!(fps(&s), vec![0, 1, 2]);
    assert_eq!(
        lines_with(&s, "no address is printed for this card yet"),
        vec![
            s2_at4_want(&s, Some(0), &[&n], "@0, @1 and @2"),
            s2_at4_want(&s, Some(1), &[&n], "@0, @1 and @2"),
        ],
        "S's AT4 lines"
    );
    // Run what you print: AHE's AT4 command at Erin's kit.
    let o = s2_ahe_erin(false);
    exit(&o, 0);
    has_line(&out(&o), S2_AHE_ADDRESS);
}

#[test]
fn p13s_at4_seedless_runs() {
    use crate::fj1_common::*;
    let o = s2_ahe_erin(false);
    exit(&o, 0);
    has_line(&out(&o), S2_AHE_ADDRESS);
    // RED: `--seeds` kept and given no value (today's text, KIT_SEEDS empty).
    let o = s2_ahe_erin(true);
    exit(&o, 64);
    holds(
        &err(&o),
        "error: a value is required for '--seeds <->...' but none was supplied",
    );
}

/// CO's (and SH's, OH's, PPC's) address line.
const S2_CO_ADDRESS: &str = "address (receive, index 0, shape 0 (id 4d5a219b)): tb1qw3utdksz3pvczzrl68w3ewkyvx456cn2wqqkwghjzt7ayamqswls8jz9jw";
/// Today's fill's refusal at a kit whose seed B has a passphrase.
const S2_B_FIRST: &str = "mr: seat @0, letter B: no given seed has its fingerprint; seed 1 has this letter but fp 8d8cd58a, not the card's 1b2d827a: ";

/// The AT4 command of `line` filled the way today's text fills it at
/// Alice's kit: every seed of hers, <B> first, her plates and values, no
/// record: refused (TRACE's first RED).
fn s2_b_first(name: &str, line: &str, seeds: &[String], plates: &[String], checks: &[String]) {
    use crate::fj1_common::*;
    let mut all_seeds = vec![words('B', 0)];
    all_seeds.extend(seeds.iter().cloned());
    let o = run(&fill(
        &span_args(line, "mr address "),
        &kit_fills(&all_seeds, plates, checks),
    ));
    assert_eq!(
        o.status.code(),
        Some(1),
        "{name}: today's fill:\n{}",
        all(&o)
    );
    let m = s2_mr_line(&o);
    assert!(m.starts_with(S2_B_FIRST), "{name}: {m:?}");
}

#[test]
fn p13s_at4_passphrase_runs() {
    use crate::fj1_common::*;
    let rb = s2_rb();
    let co_roles = ["--role", "alice=creator:B,C,F"];
    let none = |seat: u8| -> String { panic!("no record owed for seat @{seat}") };

    // CO (creator-only).
    let co = s2_pb(
        &["alice=creator:B,C,F"],
        &[('B', 0), ('C', 1), ('F', 2)],
        &["1=pp-test"],
        key('C', 1, 0),
        &[],
    );
    assert_eq!(
        (co.set_id.as_str(), co.digest.as_str()),
        ("4664b0fa1c87e012", "e8cfc29bf64e8a62")
    );
    let coa = s2_add_co(&co, &co_roles);
    assert_eq!(
        (coa.set_id.as_str(), coa.digest.as_str()),
        ("61b2ddb53aceeb7e", "f32315b233798bfa")
    );
    let co_line = at4_line(&coa, None);
    let co_seeds = vec![words('C', 1), words('F', 2)];
    assert!(s2_kit_plates(&co, "alice", false, &none).is_empty());
    assert!(s2_kit_plates(&coa, "alice", false, &none).is_empty());
    assert!(s2_kit_values(&[&co, &coa], "alice").is_empty());
    s2_follow(&S2Leg {
        name: "CO",
        line: co_line.clone(),
        seeds: co_seeds.clone(),
        plates: vec![],
        checks: vec![],
        pps: vec![1],
        address: S2_CO_ADDRESS,
    });
    s2_b_first("CO", &co_line, &co_seeds, &[], &[]);
    // CO2 (two passphrase seeds).
    let co2 = s2_pb(
        &["alice=creator:B,C,F"],
        &[('B', 0), ('C', 1), ('F', 2)],
        &["1=pp-test", "2=pp-test"],
        format!("@1={}", s2_rc()),
        &[],
    );
    assert_eq!(
        (co2.set_id.as_str(), co2.digest.as_str()),
        ("ab97be9d47676bc5", "68a9a310d2515126")
    );
    let co2a = s2_add(
        &co2,
        "wsh(multi(3,@0,@1,@2))",
        vec![
            format!("@0={rb}"),
            format!("@1={}", s2_rc()),
            key('F', 2, 0),
        ],
        &co_roles,
    );
    assert_eq!(
        (co2a.set_id.as_str(), co2a.digest.as_str()),
        ("322634725c3b2073", "b98fb8666f408b38")
    );
    let co2_line = at4_line(&co2a, None);
    assert!(s2_kit_plates(&co2a, "alice", false, &none).is_empty());
    assert!(s2_kit_values(&[&co2, &co2a], "alice").is_empty());
    s2_follow(&S2Leg {
        name: "CO2",
        line: co2_line.clone(),
        seeds: vec![words('C', 1), words('F', 2)],
        plates: vec![],
        checks: vec![],
        pps: vec![1, 2],
        address: "address (receive, index 0, shape 0 (id b23d61e3)): tb1q2eh8t9ml0qqmn7fz2r2xylasecwr03huf0msympfjrwgrasew7hqw3rpxw",
    });
    // SH (the seed shared with a co-signer).
    let sh = s2_pb(
        &["alice=creator:B,C", "bob=cosigner:B,F"],
        &[('B', 0), ('C', 1)],
        &["1=pp-test"],
        key('C', 1, 0),
        &[],
    );
    assert_eq!(
        (sh.set_id.as_str(), sh.digest.as_str()),
        (co.set_id.as_str(), co.digest.as_str())
    );
    holds(&sh.stdout, "2 kit mk1 plates + 0 extra plates");
    let sh_roles = ["--role", "alice=creator:B,C", "--role", "bob=cosigner:B,F"];
    let sha = s2_add_co(&sh, &sh_roles);
    assert_eq!(
        (sha.set_id.as_str(), sha.digest.as_str()),
        (coa.set_id.as_str(), coa.digest.as_str())
    );
    let sh_plates = [
        s2_kit_plates(&sh, "alice", false, &none),
        s2_kit_plates(&sha, "alice", false, &none),
    ]
    .concat();
    assert_eq!(sh_plates, vec![sh.plate(2)], "her SH plate for @2");
    let sh_values = s2_kit_values(&[&sh, &sha], "alice");
    assert_eq!(sh_values.len(), 2, "{sh_values:?}");
    assert!(
        sh_values[0].starts_with("4664b0fa1c87e012:@2=sc:8693-"),
        "{sh_values:?}"
    );
    assert!(
        sh_values[1].starts_with("61b2ddb53aceeb7e:@2=sc:532b-"),
        "{sh_values:?}"
    );
    let sh_line = at4_line(&sha, None);
    s2_follow(&S2Leg {
        name: "SH",
        line: sh_line.clone(),
        seeds: vec![words('C', 1)],
        plates: sh_plates.clone(),
        checks: sh_values.clone(),
        pps: vec![1],
        address: S2_CO_ADDRESS,
    });
    s2_b_first("SH", &sh_line, &[words('C', 1)], &sh_plates, &sh_values);
    // OH (a sealed heir) and EX (an executor's helper).
    for (name, extra) in [
        ("OH", vec![]),
        (
            "EX",
            vec!["--role", "dave=helper", "--heir-card", "bob=executor:dave"],
        ),
    ] {
        let oh = s2_pb(
            &["alice=creator:B,F", "bob=heir:C"],
            &[('B', 0), ('F', 2)],
            &["1=pp-test"],
            key('C', 1, 0),
            &extra,
        );
        assert_eq!(
            (oh.set_id.as_str(), oh.digest.as_str()),
            (co.set_id.as_str(), co.digest.as_str()),
            "{name}"
        );
        let mut flags = vec!["--role", "alice=creator:B,F", "--role", "bob=heir:C"];
        flags.extend(extra.iter().copied());
        let oha = s2_add_co(&oh, &flags);
        assert_eq!(
            (oha.set_id.as_str(), oha.digest.as_str()),
            (coa.set_id.as_str(), coa.digest.as_str()),
            "{name}"
        );
        let plates = [
            s2_kit_plates(&oh, "alice", false, &none),
            s2_kit_plates(&oha, "alice", false, &none),
        ]
        .concat();
        assert_eq!(plates, vec![oh.plate(1)], "{name}: her plate for @1");
        let values = s2_kit_values(&[&oh, &oha], "alice");
        assert_eq!(values.len(), 1, "{name}: {values:?}");
        assert!(
            values[0].starts_with("4664b0fa1c87e012:@1=sc:a949-"),
            "{name}: {values:?}"
        );
        let line = at4_line(&oha, None);
        s2_follow(&S2Leg {
            name,
            line: line.clone(),
            seeds: vec![words('F', 2)],
            plates: plates.clone(),
            checks: values.clone(),
            pps: vec![1],
            address: S2_CO_ADDRESS,
        });
        if name == "OH" {
            s2_b_first(name, &line, &[words('F', 2)], &plates, &values);
        }
    }

    // PPC (a kit that holds plates and no seed).
    let ppc = s2_pb(
        &["alice=creator:B", "bob=heir:C", "carol=cosigner:F"],
        &[('B', 0)],
        &["1=pp-test"],
        key('C', 1, 0),
        &[],
    );
    let ppca = s2_add_co(
        &ppc,
        &[
            "--role",
            "alice=creator:B",
            "--role",
            "bob=heir:C",
            "--role",
            "carol=cosigner:F",
        ],
    );
    assert_eq!(
        (ppca.set_id.as_str(), ppca.digest.as_str()),
        (coa.set_id.as_str(), coa.digest.as_str())
    );
    let ppc_plates = [
        s2_kit_plates(&ppc, "alice", false, &none),
        s2_kit_plates(&ppca, "alice", false, &none),
    ]
    .concat();
    assert_eq!(
        ppc_plates,
        vec![ppc.plate(1), ppc.plate(2)],
        "her PPC plates for @1 and @2"
    );
    let ppc_values = s2_kit_values(&[&ppc, &ppca], "alice");
    assert_eq!(ppc_values.len(), 3, "{ppc_values:?}");
    for (v, want) in ppc_values.iter().zip([
        "4664b0fa1c87e012:@1=sc:a949-",
        "4664b0fa1c87e012:@2=sc:8693-",
        "61b2ddb53aceeb7e:@2=sc:532b-",
    ]) {
        assert!(v.starts_with(want), "{ppc_values:?}");
    }
    let ppc_line = at4_line(&ppca, None);
    // `--seeds "KIT_SEEDS"` left out: KIT_SEEDS is empty, as the clause says.
    holds(&ppc_line, S2_SEEDS_CLAUSE);
    s2_follow(&S2Leg {
        name: "PPC",
        line: ppc_line.clone(),
        seeds: vec![],
        plates: ppc_plates.clone(),
        checks: ppc_values.clone(),
        pps: vec![1],
        address: S2_CO_ADDRESS,
    });
    s2_b_first("PPC", &ppc_line, &[], &ppc_plates, &ppc_values);
    // RED: AT4's fill before review r3 I-1: `--seeds "KIT_SEEDS"` kept with
    // KIT_SEEDS empty, `--seeds ""`.
    let o = run(&fill(
        &span_args(&ppc_line, "mr address "),
        &kit_fills(&[String::new()], &ppc_plates, &ppc_values),
    ));
    exit(&o, 2);
    assert_eq!(
        s2_mr_line(&o),
        "mr: the seeds were asked for on stdin, and none were given"
    );

    // HNQ1 and HNQC1, shapes 1 and 0 (the hot parent, a successor).
    for (name, rs) in [
        ("HNQ1", &["alice=creator:B,D", "bob=heir:D"][..]),
        ("HNQC1", &["alice=creator:B,D"][..]),
    ] {
        let hnq = s2_hnq(None, rs);
        assert_eq!(
            (hnq.set_id.as_str(), hnq.digest.as_str()),
            ("185ae488a1cc7379", "e6e4e5d73312693e"),
            "{name}"
        );
        let hnq1 = s2_hnq(Some(&hnq), rs);
        assert_eq!(
            (hnq1.set_id.as_str(), hnq1.digest.as_str()),
            ("289912c39586b56a", "9950787cef46528a"),
            "{name}"
        );
        holds(&hnq1.stdout, "child 24/3 of seed B");
        assert!(
            s2_kit_plates(&hnq, "alice", false, &none).is_empty(),
            "{name}"
        );
        assert!(
            s2_kit_plates(&hnq1, "alice", false, &none).is_empty(),
            "{name}"
        );
        assert!(s2_kit_values(&[&hnq, &hnq1], "alice").is_empty(), "{name}");
        for (k, address) in [
            (
                1,
                "address (receive, index 0, shape 1 (id 89e1fddb)): tb1q9ake7shw4uv8avc0xcl65qsentzultr0m0hu3d2rd7f7u5ypr3dqp5tnt4",
            ),
            (
                0,
                "address (receive, index 0, shape 0 (id 5696ba96)): tb1qkplm9dmpptehmzzhueav7562h7xusvvsmlfkmmzguc66vmkta60qge448a",
            ),
        ] {
            let line = at4_line(&hnq1, Some(k));
            if k == 0 {
                // Shape 0 prints no "HOT_RECORD", yet the hot seat is needed.
                lacks(&line, "\"HOT_RECORD\" ");
            }
            s2_follow(&S2Leg {
                name,
                line,
                seeds: vec![words('D', 1)],
                plates: vec![],
                checks: vec![],
                pps: vec![1],
                address,
            });
        }
        if name != "HNQ1" {
            continue;
        }
        let l1 = at4_line(&hnq1, Some(1));
        // RED: review r1's fill without a hot-seat plate.
        let p0 = plate_of(&mk_cmd_of(&line_with_prefix(
            &hnq1,
            "if new to this set, mk1 plate for seat @0",
        )));
        let v0 = sheet_values(&hnq1.stdout)
            .get(&(hnq1.set_id.clone(), 0))
            .expect("HNQ1's value for @0")
            .clone();
        assert!(v0.starts_with("289912c39586b56a:@0=sc:157b-"), "{v0}");
        let fills = vec![
            ("E", s(&["0"])),
            ("S", s(&["0"])),
            ("I", s(&["0"])),
            ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
            ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
            ("KIT_SEEDS", vec![words('D', 1)]),
            ("KIT_PLATES", vec![p0]),
            ("HOT_RECORD", vec![s2_hr(3)]),
            ("KIT_SEAT_CHECKS", check_args(&[v0])),
        ];
        let o = run(&fill(&span_args(&l1, "mr address "), &fills));
        exit(&o, 2);
        let m = s2_mr_line(&o);
        assert!(
            m.starts_with("mr: seat @2, letter N: no seed and no plate given (record 2 at its path confirms a seat a seed fills, and never supplies its key here): the hot seat is child 24/3 of seed B: "),
            "{m:?}"
        );
    }
}

#[test]
fn p13s_at4_passphrase_unchecked_runs() {
    use crate::fj1_common::*;
    let co_roles = ["--role", "alice=creator:B,C,F"];
    let con = s2_pb(
        &["alice=creator:B,C,F"],
        &[('B', 0), ('C', 1), ('F', 2)],
        &["1=pp-test"],
        key('C', 1, 0),
        &["--no-fingerprints"],
    );
    assert_eq!(
        (con.set_id.as_str(), con.digest.as_str()),
        ("83d6f2bbc38c369e", "9e0d5a9d11cdaec5")
    );
    let cona = s2_add_co(&con, &co_roles);
    assert_eq!(
        (cona.set_id.as_str(), cona.digest.as_str()),
        ("d56b9a35bbe4de09", "4687ad65cef40b19")
    );
    assert!(
        cona.card()
            .card_seats()
            .fingerprints
            .iter()
            .all(Option::is_none)
    );
    let line = at4_line(&cona, None);
    holds(
        &line,
        "this card carries no fingerprints, so only a `--seat-check` value or a device record checks that passphrase here",
    );
    for m in [&con, &cona] {
        holds(
            &m.stdout,
            "the heir needs the passphrase of every seed that has one, and nothing on this card checks a passphrase: it carries no fingerprints",
        );
    }
    // Why it stops: the seed with its passphrase and no record or value.
    let seeds = vec![words('C', 1), words('F', 2)];
    let o = s2_at4_run(&line, &seeds, &[], &[], &[], &[1]);
    exit(&o, 8);
    assert_eq!(
        s2_mr_line(&o),
        "mr: seats @0, @2 are unconfirmed: nothing on this card checks their seeds; give their plates or device records, or your kit notes' `--seat-check` values, or pass `--accept-unconfirmed-seeds`"
    );
    // The records RB (the seat of B, the seed with the passphrase) and F2r0
    // (seat @2, which this fixture's seeds also leave unconfirmed) added to
    // `--keys`: exit 0.
    let o = s2_at4_run(
        &line,
        &seeds,
        &[],
        &[],
        &[format!("@0={}", s2_rb()), key('F', 2, 0)],
        &[1],
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        "address (receive, index 0, shape 0 (id 6cf30ad2)): tb1qw3utdksz3pvczzrl68w3ewkyvx456cn2wqqkwghjzt7ayamqswls8jz9jw",
    );
    // RB′ in RB's place: a seed and a record that give different keys are refused.
    let o = s2_at4_run(
        &line,
        &seeds,
        &[],
        &[],
        &[format!("@0={}", s2_rb_typo()), key('F', 2, 0)],
        &[1],
    );
    exit(&o, 1);
    assert_eq!(
        s2_mr_line(&o),
        "mr: seat 0: seed 1 and record 1 give different keys: a wrong record, a wrong seed or a wrong passphrase, so nothing is given out; check the seed words and its passphrase (a passphrase was given), or, if record 1 is not of this wallet, leave it out"
    );
}
// ---- section S2 end ----

// ---- section S3 begin ----
// Items 5 and 11 (spec §12; §5d *Kit notes and pages*, AT53 and the page
// "For a co-signer"; §5d AT81). The signet fixtures X, Y, YD and YA are
// TRACE's **Fixtures**, built here; the testnet ones are `fj1_common`'s.

/// S3: the signet fixtures' tip (TRACE **Fixtures**).
const S3_SIGNET_TIP: [&str; 4] = ["--height", "323000", "--time", "1793000000"];

/// S3: AT53's new card clause, spec §5d *Kit notes and pages* (mr-batch-2
/// item (5), B2-MD2), each `\"` read as `"`, line breaks as one space.
const S3_AT53_CARD_CLAUSE: &str = "with every mr1 card in this kit as `--card` except one a move marked (its set id and digest lines marked just 'old set <set id>', or the card \"old set <set id>: keep until …\": a set this one replaced) and one marked \"old set …, replaced by D\", on the card or its lines, when card D, the card with that digest, is neither the new card nor given here (an earlier card of a set a move replaced; any other card so marked is this set's, and is given) (one `--card MR1_CARD` each, MR1_CARD one quoted value each, a chunked card's strings together; never an md1 card)";

/// S3: AT53's new plate clause (spec §5d *Kit notes and pages*).
const S3_AT53_PLATE_CLAUSE: &str = "THEIR_KIT_MK1_PLATES this kit's mk1 plates, except those a move marked \"old …: keep until …\" and those kept with a card left out above, and those that came with the new card, your own new seat's too (the older plates name the older card), one quoted value each";

/// S3: the page "For a co-signer"'s two changed clauses (spec §5d, the
/// page's body, "your kit" in place of "this kit").
const S3_PAGE_CARD_CLAUSE: &str = "with every mr1 card in your kit as `--card` except one a move marked (its set id and digest lines marked just 'old set <set id>', or the card \"old set <set id>: keep until …\": a set this one replaced) and one marked \"old set …, replaced by D\", on the card or its lines, when card D, the card with that digest, is neither the new card nor given here (an earlier card of a set a move replaced; any other card so marked is this set's, and is given) (one `--card MR1_CARD` each, MR1_CARD one quoted value each, a chunked card's strings together; never an md1 card)";
const S3_PAGE_PLATE_CLAUSE: &str = "THEIR_KIT_MK1_PLATES your kit's mk1 plates, except those a move marked \"old …: keep until …\" and those kept with a card left out above, and those that came with the new card, your own new seat's too (the older plates name the older card), one quoted value each";

/// S3: AT53's first words, the prefix of its kit note.
const S3_AT53_HEAD: &str = "When a newer card for this set reaches you:";

/// S3: TRACE **Fixtures**' signet seed `l` (A, H, I, P, G, J), each
/// `Seed::from_entropy(English, <entropy>, "")`.
fn s3_seed(l: char) -> mr_codec::seeds::Seed {
    let hex = |h: &str| -> Vec<u8> {
        (0..h.len() / 2)
            .map(|k| u8::from_str_radix(&h[2 * k..2 * k + 2], 16).expect("hex"))
            .collect()
    };
    let e = match l {
        'A' => vec![0x00; 32],
        'H' => vec![0x7f; 32],
        'I' => vec![0x80; 32],
        'P' => vec![0xff; 32],
        'G' => hex("68a79eaca2324873eacc50cb9c6eca8cc68ea5d936f98787c60c7ebc74e6ce7c"),
        'J' => hex("9f6a2878b2520799a44ef18bc7df394e7061a224d2c33cd015b157d746869863"),
        x => panic!("no signet seed {x}"),
    };
    mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &e, "")
        .expect("a BIP-39 vector")
}

/// S3: `--keys` value `@<i>=rec(L@m/270028'/1'/<i>')` on signet.
fn s3_key(l: char, i: u8) -> String {
    format!(
        "@{i}={}",
        crate::m13a_common::record_of(
            &s3_seed(l),
            &format!("m/270028'/1'/{i}'"),
            mr_codec::Network::Signet
        )
    )
}

/// S3: seed `l`'s ms1 plate, one `--seeds` value.
fn s3_ms1(l: char) -> String {
    crate::fj1_common::ms1(&s3_seed(l))
}

/// S3: runs `mr create <args> --network signet <tip>` (stdin the device
/// label), asserts exit 0 and reads the card; set id and digest decoded on
/// signet.
fn s3_signet(args: Vec<String>) -> crate::fj1_common::Made {
    let mut a = vec!["create".to_owned()];
    a.extend(args.iter().cloned());
    a.extend(["--network".to_owned(), "signet".to_owned()]);
    a.extend(S3_SIGNET_TIP.iter().map(|x| (*x).to_owned()));
    let o = crate::m13a_common::run_with_stdin(&a, crate::fj1_common::DEVICE);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{a:?}:\n{}",
        crate::fj1_common::all(&o)
    );
    let strings = crate::m13a_common::card_strings(&o);
    let c = mr_codec::chunked::decode_strings(&strings, mr_codec::Network::Signet)
        .expect("a signet card");
    crate::fj1_common::Made {
        args,
        stdout: crate::fj1_common::out(&o),
        stderr: crate::fj1_common::err(&o),
        strings,
        digest: c.digest().to_hex(),
        set_id: c.set_id().to_hex(),
    }
}

/// S3: `--role` arguments.
fn s3_roles(rs: &[&str]) -> Vec<String> {
    crate::fj1_common::roles(rs)
}

/// S3: TRACE fixture X (signet).
fn s3_x() -> crate::fj1_common::Made {
    let mut v: Vec<String> = vec!["wsh(multi(2,@0,@1,@2))".into(), "--seeds".into()];
    v.extend([s3_ms1('A'), s3_ms1('H'), s3_ms1('I')]);
    v.push("--keys".into());
    v.extend([s3_key('A', 0), s3_key('H', 1), s3_key('I', 2)]);
    v.extend(crate::fj1_common::s(&[
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
    ]));
    v.extend(s3_roles(&[
        "alice=creator:A",
        "bob=cosigner:H",
        "carol=heir:I",
    ]));
    v.extend(crate::fj1_common::s(&["--heir-card", "carol=open"]));
    let m = s3_signet(v);
    assert_eq!(
        (m.set_id.as_str(), m.digest.as_str()),
        ("d11092616b86d819", "b9879cffd5ae2398")
    );
    m
}

/// S3: TRACE fixture Y (the move from X), `extra` roles appended (YD:
/// `dave=helper`).
fn s3_y(x: &crate::fj1_common::Made, extra: &[&str]) -> crate::fj1_common::Made {
    let mut v: Vec<String> = vec!["wsh(multi(2,@0,@1,@2))".into(), "--seeds".into()];
    v.extend([s3_ms1('P'), s3_ms1('G'), s3_ms1('J')]);
    v.push("--keys".into());
    v.extend([s3_key('P', 0), s3_key('G', 1), s3_key('J', 2)]);
    v.extend(crate::fj1_common::s(&[
        "--sibling",
        &x.value(),
        "--preset",
        "none",
    ]));
    v.extend(s3_roles(&[
        "alice=creator:P",
        "bob=cosigner:G",
        "carol=heir:J",
    ]));
    v.extend(s3_roles(extra));
    v.extend(crate::fj1_common::s(&["--heir-card", "carol=open"]));
    let m = s3_signet(v);
    assert_eq!(
        (m.set_id.as_str(), m.digest.as_str()),
        ("7f7d460f9d8fcf9f", "50eefabe50b64a90")
    );
    m
}

/// S3: TRACE fixture YA (Y's addendum).
fn s3_ya(y: &crate::fj1_common::Made) -> crate::fj1_common::Made {
    let mut v = crate::fj1_common::s(&[
        "--shapes",
        &crate::fj1_common::shapes(&["wsh(multi(2,@0,@2))"]),
        "--addendum-to",
        &y.value(),
        "--seat-map",
        "P,G,J",
        "--keys",
    ]);
    v.extend([s3_key('P', 0), s3_key('J', 2)]);
    v.extend(s3_roles(&[
        "alice=creator:P",
        "bob=cosigner:G",
        "carol=heir:J",
    ]));
    v.extend(crate::fj1_common::s(&[
        "--heir-card",
        "carol=open",
        "--no-other-addenda",
        "--no-other-cards-on-these-paths",
    ]));
    let m = s3_signet(v);
    assert_eq!(
        (m.set_id.as_str(), m.digest.as_str()),
        ("f49e280201c5cdcd", "0fb6f92bf4293169")
    );
    m
}

/// S3: kit `kit`'s AT53 note in `m`'s stdout, asserted printed once.
fn s3_at53_note(m: &crate::fj1_common::Made, kit: &str) -> String {
    let v: Vec<String> = m
        .notes(kit)
        .into_iter()
        .filter(|l| l.starts_with(S3_AT53_HEAD))
        .collect();
    assert_eq!(v.len(), 1, "kit {kit}: AT53 once:\n{}", m.stdout);
    v[0].clone()
}

/// S3: asserts `line` (an AT53 note) gives the two clauses the row's fill
/// follows: which cards and which plates to leave out.
fn s3_says_leave_out(line: &str) {
    assert!(
        line.contains(S3_AT53_CARD_CLAUSE),
        "AT53's card clause:\n{line}"
    );
    assert!(
        line.contains(S3_AT53_PLATE_CLAUSE),
        "AT53's plate clause:\n{line}"
    );
}

/// S3: `m`'s holders of the "kit mk1 plate for seat @<seat>:" line hold
/// kit `kit` (the line's "(kit …)" or "(kits …: one plate each)").
fn s3_kit_holds_plate(m: &crate::fj1_common::Made, kit: &str, seat: u8) -> bool {
    let head = format!("kit mk1 plate for seat @{seat}:");
    m.lines()
        .into_iter()
        .filter(|l| l.starts_with(&head))
        .any(|l| {
            let holders = l.rsplit_once("(kit").expect("holders").1;
            holders
                .trim_start_matches('s')
                .split(':')
                .next()
                .expect("names")
                .trim_end_matches(')')
                .split(',')
                .any(|h| h.trim() == kit)
        })
}

#[test]
fn p13s_at53_text() {
    use crate::fj1_common::*;
    let x = s3_x();
    let y = s3_y(&x, &[]);
    let ya = s3_ya(&y);
    // YA's kit notes for Alice, Bob and Carol: AT53, §5d's text exactly,
    // once (`--seeds "THEIR_SEEDS"` quoted: decision K-D1, spec §7).
    let want = crate::fj1_kits::at53("signet");
    for kit in ["alice", "bob", "carol"] {
        assert_eq!(s3_at53_note(&ya, kit), want, "YA kit {kit}");
        assert_eq!(s3_at53_note(&y, kit), want, "Y kit {kit}");
    }
    // The helper form (YD's Dave, who holds no seed): no `--seeds
    // "THEIR_SEEDS"` and no "THEIR_SEEDS your seeds, …," clause.
    let yd = s3_y(&x, &["dave=helper"]);
    let dave = s3_at53_note(&yd, "dave");
    assert_eq!(dave, crate::fj1_kits::at53_helper("signet"));
    lacks(&dave, "THEIR_SEEDS");
    // The page "For a co-signer" (guarded word for word by
    // `fj1_proc_page_cosigner`): its two changed clauses.
    // The page prints the spec's line breaks: compared as one line.
    let o = run(&s(&["procedure", "for-a-co-signer"]));
    exit(&o, 0);
    let page = out(&o).split_whitespace().collect::<Vec<_>>().join(" ");
    holds(&page, S3_PAGE_CARD_CLAUSE);
    holds(&page, S3_PAGE_PLATE_CLAUSE);
    // Run what you print (FOLLOWUPS `mr-batch-2-runs-owed` (11)): Bob's
    // YA fill of his Y kit's AT53, as `p13s_at53_after_move_runs` runs it.
    let bob = s3_at53_note(&y, "bob");
    s3_says_leave_out(&bob);
    let mut checks = y.seat_checks("bob");
    checks.extend(ya.seat_checks("bob"));
    let o = crate::fj1_kits::at53_run(
        &y,
        "bob",
        &ya,
        &[&y],
        vec![s3_ms1('G')],
        vec![y.plate(0), y.plate(2)],
        &checks,
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "card {} is an addendum of card {}: it belongs to your set",
            ya.digest, y.digest
        ),
    );
}
/// S3: the mk1 plates `m`'s stdout gives kit `kit` (each "kit mk1 plate
/// for seat @<i>:" line naming it), by seat.
fn s3_kit_plates(m: &crate::fj1_common::Made, kit: &str) -> Vec<String> {
    (0u8..16)
        .filter(|&i| s3_kit_holds_plate(m, kit, i))
        .map(|i| m.plate(i))
        .collect()
}

/// S3: `m`'s "(0, 0) md1 card:" strings, one value (TRACE's "Y's md1
/// string").
fn s3_md1_value(m: &crate::fj1_common::Made) -> String {
    let ls = m.lines();
    let at = ls
        .iter()
        .position(|l| l == "(0, 0) md1 card:")
        .unwrap_or_else(|| panic!("no md1 card in:\n{}", m.stdout));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  md1"))
        .map(|l| l.trim().to_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// S3: TRACE fixture SA2, the addendum of S on the seat S carries (@1).
fn s3_sa2(
    n_card: &crate::fj1_common::Made,
    s_card: &crate::fj1_common::Made,
) -> crate::fj1_common::Made {
    use crate::fj1_common::*;
    let mut v = s(&[
        "--addendum-to",
        &s_card.value(),
        "--card",
        &n_card.value(),
        "--no-other-retired-cards",
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@1,@3))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    v.extend([key('C', 1, 0), key('G', 3, 0)]);
    v.extend(roles(&[
        "alice=creator:B,G",
        "bob=heir:C",
        "carol=cosigner:H",
        "dan=cosigner:G",
    ]));
    let m = create(&v);
    assert_eq!(m.set_id, "4db5879b1c737337");
    m
}

/// S3: the link line of an addendum (spec §5d AT12).
fn s3_link_addendum(newer: &str, older: &str) -> String {
    format!("card {newer} is an addendum of card {older}: it belongs to your set")
}

/// S3: the refusal of a card the set's chain does not name (spec §5d).
fn s3_names_no_card(d: &str) -> String {
    format!("mr: card {d} names no card given: it is not a later card of this set; ask the sender")
}

#[test]
fn p13s_at53_after_move_runs() {
    use crate::fj1_common::*;
    let x = s3_x();
    let y = s3_y(&x, &[]);
    let ya = s3_ya(&y);
    // Bob's kit after the move: Y's notes (seed G, plates @0 and @2, his Y
    // values), and his X kit, which step (4) keeps marked (X plates @0, @2).
    assert_eq!(s3_kit_plates(&y, "bob"), vec![y.plate(0), y.plate(2)]);
    assert_eq!(s3_kit_plates(&x, "bob"), vec![x.plate(0), x.plate(2)]);
    assert!(
        s3_kit_plates(&ya, "bob").is_empty(),
        "YA brings Bob no plate"
    );
    let line = s3_at53_note(&y, "bob");
    s3_says_leave_out(&line);
    let mut checks = y.seat_checks("bob");
    checks.extend(ya.seat_checks("bob"));
    let fill = |cards: &[&Made], seeds: Vec<String>, plates: Vec<String>| {
        crate::fj1_kits::at53_run(&y, "bob", &ya, cards, seeds, plates, &checks)
    };
    let mine = || vec![y.plate(0), y.plate(2)];
    // AT53 filled: `--card` Y alone (X a move marked), his Y plates.
    let o = fill(&[&y], vec![s3_ms1('G')], mine());
    exit(&o, 0);
    has_line(&out(&o), &s3_link_addendum(&ya.digest, &y.digest));
    has_line(&out(&o), "verify: passed");
    // With H, his old seed, in THEIR_SEEDS (accepted, and named as not
    // compared: no card given has a seat of it).
    let o = fill(&[&y], vec![s3_ms1('G'), s3_ms1('H')], mine());
    exit(&o, 0);
    has_line(
        &out(&o),
        "verify: passed, but not everything you gave was compared: the lines above name what was not",
    );
    holds(&err(&o), "warning: seed 2 (letter H, ");
    // RED, today's text followed literally: every card in his kit.
    let o = fill(&[&y, &x], vec![s3_ms1('G')], mine());
    exit(&o, 2);
    has_line(&err(&o), &s3_names_no_card(&x.digest));
    // ... and every mk1 plate in his kit.
    let mut all_plates = mine();
    all_plates.extend([x.plate(0), x.plate(2)]);
    let o = fill(&[&y], vec![s3_ms1('G')], all_plates);
    exit(&o, 1);
    holds(&err(&o), "mr: the seating rule fails: ");
    // ... and an md1 card given as `--card`: a usage error.
    let mut y_md1 = y.clone();
    y_md1.strings = vec![s3_md1_value(&y)];
    let o = fill(&[&y_md1], vec![s3_ms1('G')], mine());
    exit(&o, 2);
    has_line(
        &err(&o),
        "error: a card argument is an md1 string (not echoed), not an mr1 string; a card is its mr1 strings",
    );
    // After a successor (B2-MD2): Alice's S kit's AT53, NEW_CARD SA2; N,
    // which S's AT14 marks "old set …, replaced by <S>", is given, as is
    // N's plate for @1, her only plate for that seat.
    let n = n();
    let s_ = s_(&n);
    let sa2 = s3_sa2(&n, &s_);
    holds(
        &s_.stdout,
        &format!("old set {}, replaced by {}: ", n.set_id, s_.digest),
    );
    assert!(s3_kit_holds_plate(&n, "alice", 1) && !s3_kit_holds_plate(&s_, "alice", 1));
    let line = s3_at53_note(&s_, "alice");
    s3_says_leave_out(&line);
    let mut checks = s_.seat_checks("alice");
    checks.extend(sa2.seat_checks("alice"));
    let old = s3_kit_plates(&s_, "alice");
    let new = s3_kit_plates(&sa2, "alice");
    // Her own seed fills SA2's new seat, and her kit sheet lists its plate.
    assert_eq!(new, vec![sa2.plate(3)]);
    let without = [old.clone(), new.clone()].concat();
    let with = |plates: Vec<String>| {
        crate::fj1_kits::at53_run(
            &s_,
            "alice",
            &sa2,
            &[&s_, &n],
            vec![words('B', 0), words('G', 3)],
            plates,
            &checks,
        )
    };
    let o = with([without.clone(), vec![n.plate(1)]].concat());
    exit(&o, 0);
    has_line(&out(&o), "verify: passed");
    // Without that plate none she holds names SA2's wallet, and one that
    // names N's alone is refused.
    let o = with([old.clone(), vec![n.plate(1)]].concat());
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: key plates of another wallet may be among these: ",
    );
    let o = with([old, vec![untied_of(&n.plate(1))]].concat());
    exit(&o, 0);
    has_line(&out(&o), "verify: passed");
    // Without N's plate for @1 (the architect's text, which left it out).
    let o = crate::fj1_kits::at53_run(
        &s_,
        "alice",
        &sa2,
        &[&s_, &n],
        vec![words('B', 0), words('G', 3)],
        without,
        &checks,
    );
    exit(&o, 2);
    holds(
        &err(&o),
        "mr: seat @1, letter C: no seed and no plate of seat @1 given (plate 2 is seat @3's",
    );
}

/// S3: TRACE row `p13s_at53_move_marked_lines_runs`' MR: N's command at
/// round 1 with `--sibling <N>`.
fn s3_mr(n_card: &crate::fj1_common::Made) -> crate::fj1_common::Made {
    use crate::fj1_common::*;
    let mut v = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "B,C,F",
        "--round",
        "@0=1",
        "--round",
        "@1=1",
        "--round",
        "@2=1",
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('C', 1, 1), key('F', 2, 1)]);
    v.extend(roles(&N_ROLES));
    v.extend(s(&["--hot-cold-seed", "--sibling", &n_card.value()]));
    let m = create(&v);
    assert_eq!(m.digest, "a0312c05b829e39b");
    m
}

/// S3: an addendum `wsh(multi(2,@0,@3))` of `parent` with `@0=<k0>` and
/// `@3=G3r0`, the roles `rs` (MRA, M2A and the after-successor row's YA).
fn s3_add(parent: &crate::fj1_common::Made, k0: String, rs: &[&str]) -> crate::fj1_common::Made {
    use crate::fj1_common::*;
    let mut v = s(&[
        "--addendum-to",
        &parent.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    v.extend([k0, key('G', 3, 0)]);
    v.extend(roles(rs));
    create(&v)
}

#[test]
fn p13s_at53_move_marked_lines_runs() {
    use crate::fj1_common::*;
    let n = n();
    // N's digest, measured (TRACE).
    assert_eq!(n.digest, "137658e230acb187");
    // A move that labels no card: MR's stdout prints no order of a move,
    // only the lines' marking.
    let mr = s3_mr(&n);
    holds(
        &mr.stdout,
        &format!(
            "mark the old ones 'old set {}' while the old card stays",
            n.set_id
        ),
    );
    lacks(&mr.stdout, "the order of a move from set");
    let mra = s3_add(&mr, key('B', 0, 1), &A_ROLES);
    assert_eq!(mra.digest, "b97fa45fac46da7a");
    let line = s3_at53_note(&mr, "carol");
    s3_says_leave_out(&line);
    let mut checks = mr.seat_checks("carol");
    checks.extend(mra.seat_checks("carol"));
    let mut plates = s3_kit_plates(&mr, "carol");
    assert_eq!(plates, vec![mr.plate(0), mr.plate(1)]);
    plates.extend(s3_kit_plates(&mra, "carol"));
    assert_eq!(s3_kit_plates(&mra, "carol"), vec![mra.plate(3)]);
    let fill = |cards: &[&Made]| {
        crate::fj1_kits::at53_run(
            &mr,
            "carol",
            &mra,
            cards,
            vec![words('F', 2)],
            plates.clone(),
            &checks,
        )
    };
    let o = fill(&[&mr]);
    exit(&o, 0);
    has_line(&out(&o), &s3_link_addendum(&mra.digest, &mr.digest));
    has_line(&out(&o), "verify: passed");
    // RED: N given too (its lines marked 'old set <set id>').
    let o = fill(&[&mr, &n]);
    exit(&o, 2);
    has_line(&err(&o), &s3_names_no_card(&n.digest));
    // A move from a chain: N and S, each step (4) marking that card "old
    // set <set id>: keep until …".
    let s_ = s_(&n);
    let mut v = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "K,L,M",
        "--keys",
    ]);
    v.extend([key('K', 0, 0), key('L', 1, 0), key('M', 2, 0)]);
    v.extend(roles(&[
        "alice=creator:K",
        "bob=heir:L",
        "carol=cosigner:M",
    ]));
    v.extend(s(&[
        "--hot-cold-seed",
        "--sibling",
        &n.value(),
        "--sibling",
        &s_.value(),
    ]));
    let m2 = create(&v);
    assert_eq!(m2.digest, "cc49e641f2a1b580");
    for old in [&n, &s_] {
        holds(
            &m2.stdout,
            &format!("the order of a move from set {}:", old.set_id),
        );
        holds(&m2.stdout, &format!("old set {}: keep until ", old.set_id));
    }
    let m2a = s3_add(
        &m2,
        key('K', 0, 0),
        &[
            "alice=creator:K",
            "bob=heir:L",
            "carol=cosigner:M",
            "dan=cosigner:G",
        ],
    );
    assert_eq!(m2a.digest, "56b6f2ec24e7e757");
    let line = s3_at53_note(&m2, "carol");
    s3_says_leave_out(&line);
    let mut checks = m2.seat_checks("carol");
    checks.extend(m2a.seat_checks("carol"));
    let mut plates = s3_kit_plates(&m2, "carol");
    assert_eq!(plates, vec![m2.plate(0), m2.plate(1)]);
    plates.extend(s3_kit_plates(&m2a, "carol"));
    let fill = |cards: &[&Made], plates: Vec<String>| {
        crate::fj1_kits::at53_run(
            &m2,
            "carol",
            &m2a,
            cards,
            vec![words('M', 2)],
            plates,
            &checks,
        )
    };
    let o = fill(&[&m2], plates.clone());
    exit(&o, 0);
    has_line(&out(&o), &s3_link_addendum(&m2a.digest, &m2.digest));
    // RED: N given too.
    let o = fill(&[&m2, &n], plates.clone());
    exit(&o, 2);
    has_line(&err(&o), &s3_names_no_card(&n.digest));
    // RED: her N plates (marked "old set …: keep until …") after hers.
    let mut with_old = plates;
    with_old.extend([n.plate(0), n.plate(1)]);
    let o = fill(&[&m2], with_old);
    exit(&o, 1);
    // Her N plate for @0 carries B's fingerprint, M2 declares K's (TRACE:
    // 8d8cd58a and 7a768ffc).
    holds(
        &err(&o),
        &format!(
            "mr: the seating rule fails: plate 4 at seat @0's path m/270028'/1'/0' carries fingerprint {}, but the card declares {} for seat @0: ",
            fp(&seed('B', 0)),
            fp(&seed('K', 0))
        ),
    );
}

#[test]
fn p13s_at53_after_successor_then_move_runs() {
    use crate::fj1_common::*;
    let n = n();
    let s_ = s_(&n);
    // S's AT14 labels N "old set <N's id>, replaced by <S's digest>".
    holds(
        &s_.stdout,
        &format!("old set {}, replaced by {}: ", n.set_id, s_.digest),
    );
    assert_eq!(s_.digest, "26ad3b5d30da5640");
    // Y: the move from S (this row's Y, round 2).
    let mut v = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "B,C,H",
        "--round",
        "@0=2",
        "--round",
        "@1=2",
        "--round",
        "@2=2",
        "--keys",
    ]);
    v.extend([key('B', 0, 2), key('C', 1, 2), key('H', 2, 2)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:H",
    ]));
    v.extend(s(&["--hot-cold-seed", "--sibling", &s_.value()]));
    let y = create(&v);
    assert_eq!(y.digest, "8132600b9785da8e");
    holds(
        &y.stdout,
        &format!(
            "mark the old ones 'old set {}' while the old card stays",
            s_.set_id
        ),
    );
    let ya = s3_add(
        &y,
        key('B', 0, 2),
        &[
            "alice=creator:B",
            "bob=heir:C",
            "carol=cosigner:H",
            "dan=cosigner:G",
        ],
    );
    assert_eq!(ya.digest, "b8755a323780ffd9");
    let line = s3_at53_note(&y, "alice");
    s3_says_leave_out(&line);
    let mut checks = y.seat_checks("alice");
    checks.extend(ya.seat_checks("alice"));
    let mut plates = s3_kit_plates(&y, "alice");
    assert_eq!(plates, vec![y.plate(1), y.plate(2)]);
    plates.extend(s3_kit_plates(&ya, "alice"));
    assert_eq!(s3_kit_plates(&ya, "alice"), vec![ya.plate(3)]);
    let fill = |cards: &[&Made]| {
        crate::fj1_kits::at53_run(
            &y,
            "alice",
            &ya,
            cards,
            vec![words('B', 0)],
            plates.clone(),
            &checks,
        )
    };
    // `--card` Y alone: S a move marked; N marked "replaced by" S, which is
    // neither the new card nor given.
    let o = fill(&[&y]);
    exit(&o, 0);
    has_line(&out(&o), &s3_link_addendum(&ya.digest, &y.digest));
    has_line(&out(&o), "verify: passed");
    // RED (r1's fix text: N's lines marked only by a successor, so given).
    let o = fill(&[&y, &n]);
    exit(&o, 2);
    has_line(&err(&o), &s3_names_no_card(&n.digest));
}

/// S3: HSR, HSP's (or HS's) room successor without `--hot-child` (TRACE
/// **Fixtures**), `extra` appended.
fn s3_hsr(card: &crate::fj1_common::Made, extra: &[&str]) -> Vec<String> {
    use crate::fj1_common::*;
    let mut v = s(&["--supersedes", &card.value(), "--no-other-addenda"]);
    v.extend(roles(&["alice=creator:B,D,E", "bob=heir:D"]));
    v.extend(s(&["--room", "16", "--shapes", &hn_shapes(), "--keys"]));
    v.extend([key('B', 0, 1), key('D', 1, 1)]);
    v.extend(s(extra));
    v
}

#[test]
fn p13s_at81_unkeepable_text() {
    use crate::fj1_common::*;
    let hsp = hsp();
    // HSP's set id, measured (TRACE **Fixtures**).
    assert_eq!(hsp.set_id, "fc68d89d6645bba3");
    let o = create_output(&s3_hsr(&hsp, &[]));
    exit(&o, 2);
    // Spec §5d AT81's second form: h = 2, <id> HSP's set id, P/len/j E/24/0
    // (HSP's hot entry).
    stderr_is(
        &o,
        &[format!(
            "mr: seat @2 is the hot seat: set {}, the card this successor replaces, has no fingerprint or key at seat @2, so a room successor cannot keep its child E/24/0: give `--replace @2 --hot-child E:24` for a new child, with seed E in `--seeds`, and give every card of another set that holds a child of E as `--sibling`: the new child must sit above that set's children too",
            hsp.set_id
        )],
    );
    // Control: the same command on HS (with fingerprints) prints today's
    // AT81.
    let hs = hs();
    let o = create_output(&s3_hsr(&hs, &[]));
    exit(&o, 2);
    let ls = stderr_lines(&o);
    assert_eq!(ls.len(), 1, "{ls:?}");
    assert!(
        ls[0].starts_with(
            "mr: seat @2 is the hot seat: a room successor gives it a new round of the same child, E/24/0: give `--hot-child E:24`, with seed E in `--seeds`, "
        ) && ls[0].ends_with("; to give the hot seat a new child instead, add `--replace @2`"),
        "{}",
        ls[0]
    );
    lacks(&ls[0], "has no fingerprint or key");
}

#[test]
fn p13s_at81_unkeepable_runs() {
    use crate::fj1_common::*;
    let hsp = hsp();
    let e = words('E', NO_SEAT);
    let o = create_output(&s3_hsr(&hsp, &[]));
    exit(&o, 2);
    // The advice's flags, taken out of the printed line: its first
    // backticked span after "give ".
    let line = err(&o);
    let at = line
        .find("give `--replace ")
        .unwrap_or_else(|| panic!("no replace route in:\n{line}"))
        + "give `".len();
    let end = at + line[at..].find('`').expect("a closed span");
    let advice: Vec<String> = line[at..end]
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    assert_eq!(advice, s(&["--replace", "@2", "--hot-child", "E:24"]));
    // Followed, with seed E in `--seeds`.
    let mut v = s3_hsr(&hsp, &[]);
    v.extend(advice);
    v.extend(s(&["--seeds", &e]));
    let o = create_output(&v);
    exit(&o, 0);
    // E's children's letters P (24/1) and G (24/0), measured (TRACE).
    has_line(
        &out(&o),
        "seat @2 (hot): child 24/1 of E (letter P) replaces child 24/0 of E (letter G), round 1: a new child of the same parent",
    );
    // RED: today's AT81 seed route, refused on such a card.
    let o = create_output(&s3_hsr(&hsp, &["--hot-child", "E:24", "--seeds", &e]));
    exit(&o, 2);
    holds(
        &err(&o),
        "mr: seat @2's hot child E/24/0 cannot be confirmed as seed E's: ",
    );
}
// ---- section S3 end ----

// ---- section S4 begin ----

/// A public BIP-39 24-word vector seed: entropy `b` × 32, no passphrase
/// (TRACE **Fixtures**: P ff×32, A 00×32, H 7f×32).
fn s4_seed(b: u8) -> mr_codec::seeds::Seed {
    mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &[b; 32], "")
        .expect("seed")
}

/// The signet fixtures' tip.
const S4_TIP: [&str; 4] = ["--height", "323000", "--time", "1793000000"];

/// Seat @2's path in U and W, without its `m/`.
const S4_PATH2: &str = "48'/1'/2'/2'";

/// `seed`'s xpub at `path` on `network`.
fn s4_xpub(
    seed: &mr_codec::seeds::Seed,
    path: &str,
    network: mr_codec::Network,
) -> bitcoin::bip32::Xpub {
    seed.xpub_at(&path.parse().expect("path"), network)
        .expect("xpub")
}

/// U (`with_h` false) or W (`with_h` true), TRACE **Fixtures**: the md1
/// `md encode` makes of the 2-of-3 at per-seat BIP 48 accounts, keyed at
/// @0 (P) and @1 (A) (and @2, H, in W), fingerprints 244c267a, 5436d724
/// and 00000000, on signet; computed in process
/// (`fh_items::md_encode_in_process`, the model checked against md-cli).
fn s4_md1(with_h: bool) -> Vec<String> {
    let n = mr_codec::Network::Signet;
    let p = s4_xpub(&s4_seed(0xff), "m/48'/1'/0'/2'", n);
    let a = s4_xpub(&s4_seed(0x00), "m/48'/1'/1'/2'", n);
    let mut keys = format!("--key @0={p} --key @1={a}");
    if with_h {
        let h = s4_xpub(&s4_seed(0x7f), "m/48'/1'/2'/2'", n);
        keys.push_str(&format!(" --key @2={h}"));
    }
    let cmd = format!(
        "md encode \"wsh(multi(2,@0/48'/1'/0'/2'/<0;1>/*,@1/48'/1'/1'/2'/<0;1>/*,@2/48'/1'/2'/2'/<0;1>/*))\" {keys} --fingerprint @0=244c267a --fingerprint @1=5436d724 --fingerprint @2=00000000 --network signet"
    );
    let md1 = crate::fh_items::md_encode_in_process(&cmd).expect("md encode");
    // Measured by probe c (md-cli 0.20.3): U 5 strings, W 6.
    assert_eq!(md1.len(), if with_h { 6 } else { 5 }, "{md1:?}");
    md1
}

/// U's base `upgrade` (TRACE **Fixtures**) of `u` (U) and `w` (W, its
/// witness), then `extra`.
fn s4_base(u: &[String], w: &[String], extra: &[String]) -> Vec<String> {
    let mut a = vec!["upgrade".to_owned()];
    a.extend(u.iter().cloned());
    a.push("--witness-md1".to_owned());
    a.push(w.join(" "));
    a.extend(["--network", "signet"].map(str::to_owned));
    a.extend(S4_TIP.map(str::to_owned));
    a.extend(
        [
            "--no-other-cards-on-these-paths",
            "--preset",
            "none",
            "--role",
            "alice=creator:P,A",
            "--role",
            "bob=cosigner:H",
            "--seat-map",
            "P,A,H",
            "--accept-typed-letter",
            "@2",
            "--seeds",
        ]
        .map(str::to_owned),
    );
    a.push(crate::fj1_common::ms1(&s4_seed(0xff)));
    a.push(crate::fj1_common::ms1(&s4_seed(0x00)));
    a.extend(extra.iter().cloned());
    a
}

/// The set id of a signet run's minted card.
fn s4_set_id(o: &std::process::Output) -> String {
    let card = crate::m13b_common::card_of(o);
    mr_codec::chunked::decode_strings(&card, mr_codec::Network::Signet)
        .expect("card")
        .set_id()
        .to_hex()
}

/// Stderr's line that starts with `prefix`, or panic.
fn s4_line(o: &std::process::Output, prefix: &str) -> String {
    let e = crate::m11_common::err(o);
    e.replace("\r\n", "\n")
        .lines()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no stderr line starting {prefix:?}:\n{e}"))
        .to_owned()
}

/// The backticked span of `t` that starts with `head`, without its
/// backticks.
fn s4_span(t: &str, head: &str) -> String {
    let at = t
        .find(&format!("`{head}"))
        .unwrap_or_else(|| panic!("no `{head}…` span in: {t}"))
        + 1;
    t[at..at + t[at..].find('`').expect("closing backtick")].to_owned()
}

/// UX's `--keys` value: H with passphrase "stray" at seat @2's path,
/// written with 00000000 (TRACE **Fixtures**).
fn s4_stray_record() -> String {
    let h = s4_seed(0x7f).with_passphrase("stray").expect("passphrase");
    let x = s4_xpub(&h, "m/48'/1'/2'/2'", mr_codec::Network::Signet);
    format!("@2=[00000000/{S4_PATH2}]{x}")
}

/// The witness refusal of UX as §7 `upgrade` prints it (mr-batch-2 item
/// (9), the searched form), written out from the spec.
const S4_UX_LINE: &str = "mr: the witness (`--witness-md1`) is not member (0, 0) under the heir's seating rule: witnessed seating no seating of the given keys; the rule's seating @0=the md1 card's xpub @1=the md1 card's xpub @2=record 1; check that `--keys` holds this wallet's keys (an export made without the wallet's passphrase, or with a wrong one, is another key: see \"If a seat's key is in doubt\" in `mr --help`); if it does, `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)";

#[test]
fn p13s_help_md_network() {
    // §5c *If a seat's key is in doubt* step 3 (mr-batch-2 item (6)): the
    // md route's bullet glosses NETWORK with md's names right after its
    // command; the command, taken from `mr --help` and filled, runs under
    // `mainnet` and is refused under `mr`'s `main`.
    let o = crate::m11_common::mr(&["--help"]);
    crate::m11_common::code(&o, 0);
    // The help's lines, joined by one space (the spec's line breaks).
    let help = crate::m11_common::out(&o)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        help.contains("an md1 whose fingerprint for the seat is missing or differs from the export's: encode the md1 again with md, `md encode \"TEMPLATE\" --key @i=XPUB_i --fingerprint @i=FP_i … --network NETWORK`, NETWORK `mainnet`, `testnet`, `signet` or `regtest` (md's names: md refuses `mr`'s `main`), TEMPLATE the template `md inspect MD1_STRINGS` prints with each `@i` followed by its origin path without `m/`"),
        "{help}"
    );
    let cmd = s4_span(&help, "md encode ");
    // Fill: TEMPLATE, the per-seat `--key`/`--fingerprint` unit for @0 (P)
    // and @1 (A) with the `…` left out, then NETWORK.
    let template = "wsh(multi(2,@0/48'/0'/0'/2'/<0;1>/*,@1/48'/0'/1'/2'/<0;1>/*))";
    let main = mr_codec::Network::Main;
    let fills = [
        (s4_xpub(&s4_seed(0xff), "m/48'/0'/0'/2'", main), "244c267a"),
        (s4_xpub(&s4_seed(0x00), "m/48'/0'/1'/2'", main), "5436d724"),
    ];
    let u0 = cmd.find("--key @i=").expect("the per-seat unit");
    let u1 = cmd.find(" …").expect("the `…`");
    let unit = &cmd[u0..u1];
    let units: Vec<String> = fills
        .iter()
        .enumerate()
        .map(|(i, (x, f))| {
            unit.replace("@i=XPUB_i", &format!("@{i}={x}"))
                .replace("@i=FP_i", &format!("@{i}={f}"))
        })
        .collect();
    let filled = format!(
        "{}{}{}",
        &cmd[..u0],
        units.join(" "),
        &cmd[u1 + " …".len()..]
    )
    .replacen("TEMPLATE", template, 1);
    assert!(!filled.contains("_i"), "a placeholder left: {filled}");
    let on = |net: &str| filled.replace("NETWORK", net);
    let ok = crate::fh_items::md_encode_in_process(&on("mainnet")).expect("mainnet runs");
    assert_eq!(ok.len(), 4, "{ok:?}");
    let e = crate::fh_items::md_encode_in_process(&on("main")).expect_err("main is refused");
    assert!(e.starts_with("--network main is not md's"), "{e}");
    // The real md where `fh_items`' rule finds it.
    if let Some(bin) =
        crate::jf8_pr64::tool_bin("MR_TEST_MD_BIN", "/scratch/cache/ci-tools/bin/md", "md-cli")
    {
        let (rc, stdout, stderr) = crate::jf8_pr64::run_tool(&bin, &on("mainnet"));
        assert_eq!(rc, 0, "{stderr}");
        let got: Vec<String> = stdout.split_whitespace().map(str::to_owned).collect();
        assert_eq!(got, ok, "md-cli and the model differ");
        let (rc, _, stderr) = crate::jf8_pr64::run_tool(&bin, &on("main"));
        assert_eq!(rc, 64, "{stderr}");
        assert!(
            stderr.contains("error: invalid value for '--network <NETWORK>' at position"),
            "{stderr}"
        );
    }
}

#[test]
fn p13s_upgrade_zero_key_text() {
    // §7 `upgrade` (mr-batch-2 item (7)): at a seat the md1 declares
    // `00000000` for, "has no key" names the plate minted with
    // `--origin-fingerprint 00000000` and the zero record; `--seeds` given,
    // so its last clause is the seeds one.
    let (u, w) = (s4_md1(false), s4_md1(true));
    let o = crate::m11_common::mr(&s4_base(&u, &w, &[]));
    crate::m11_common::code(&o, 2);
    assert_eq!(
        s4_line(&o, "mr: "),
        "mr: @2 has no key: the md1 card carries no xpub for it, so give it as `--keys @2=KEY`, KEY its mk1 plate minted with `--origin-fingerprint 00000000`, or the record `[00000000/48'/1'/2'/2']XPUB`, XPUB the xpub its signer exports at m/48'/1'/2'/2' or its mk1 plate carries, written with 00000000 in place of its fingerprint, as the md1 declares; a seed given in `--seeds` checks a key's letter and supplies no key: `upgrade` keeps the md1's keys"
    );
}

#[test]
fn p13s_upgrade_zero_key_runs() {
    // Run what you print: each form "has no key" names, filled with H's
    // export at m/48'/1'/2'/2', issues the same card (set id measured by
    // probe c); the former "its mk1 plate", followed with H's plate as
    // minted (its real fingerprint 0d9250da), is refused by the binding
    // check.
    let (u, w) = (s4_md1(false), s4_md1(true));
    let o = crate::m11_common::mr(&s4_base(&u, &w, &[]));
    crate::m11_common::code(&o, 2);
    let t = s4_line(&o, "mr: @2 has no key");
    let keys = s4_span(&t, "--keys ");
    let fp_flag = s4_span(&t, "--origin-fingerprint ");
    let record = s4_span(&t, "[00000000/");
    let xpub = s4_xpub(&s4_seed(0x7f), "m/48'/1'/2'/2'", mr_codec::Network::Signet);
    // KEY its mk1 plate minted with the printed `--origin-fingerprint`.
    let plate = crate::fj1_common::plate_of(&format!(
        "mk encode --xpub {xpub} {fp_flag} --origin-path \"m/{S4_PATH2}\" --untied"
    ));
    // KEY the printed record, XPUB H's export.
    let rec = record.replacen("XPUB", &xpub.to_string(), 1);
    for key in [plate, rec] {
        let arg = keys
            .strip_prefix("--keys ")
            .expect("--keys")
            .replacen("KEY", &key, 1);
        let o = crate::m11_common::mr(&s4_base(&u, &w, &["--keys".to_owned(), arg]));
        crate::m11_common::code(&o, 0);
        assert_eq!(s4_set_id(&o), "18aa1fb563bd99e0");
    }
    // RED, kept as a refusal pin: H's plate as minted.
    let real = crate::fj1_common::plate_of(&format!(
        "mk encode --xpub {xpub} --origin-fingerprint 0d9250da --origin-path \"m/{S4_PATH2}\" --untied"
    ));
    let o = crate::m11_common::mr(&s4_base(
        &u,
        &w,
        &["--keys".to_owned(), format!("@2={real}")],
    ));
    crate::m11_common::code(&o, 2);
    assert!(
        s4_line(&o, "mr: ").starts_with("mr: `@2=plate 1`: its key does not satisfy seat @2 (the card declares fingerprint 00000000 for it): "),
        "{}",
        crate::m11_common::err(&o)
    );
}

#[test]
fn p13s_upgrade_witness_wrong_key_text() {
    // §7 `upgrade` (mr-batch-2 item (9)): no permutation of the keys fits
    // the witness and a seat's key came from `--keys`: the remedy names
    // `--keys` and the wallet's passphrase. UX: a record (label "record 1").
    let (u, w) = (s4_md1(false), s4_md1(true));
    let o = crate::m11_common::mr(&s4_base(&u, &w, &["--keys".to_owned(), s4_stray_record()]));
    crate::m11_common::code(&o, 1);
    assert_eq!(s4_line(&o, "mr: "), S4_UX_LINE);
    // The same seat given a plate (label "plate 1"): H with passphrase
    // "stray", minted with `--origin-fingerprint 00000000`, untied.
    let h = s4_seed(0x7f).with_passphrase("stray").expect("passphrase");
    let x = s4_xpub(&h, "m/48'/1'/2'/2'", mr_codec::Network::Signet);
    let plate = crate::fj1_common::plate_of(&format!(
        "mk encode --xpub {x} --origin-fingerprint 00000000 --origin-path \"m/{S4_PATH2}\" --untied"
    ));
    let o = crate::m11_common::mr(&s4_base(
        &u,
        &w,
        &["--keys".to_owned(), format!("@2={plate}")],
    ));
    crate::m11_common::code(&o, 1);
    assert_eq!(
        s4_line(&o, "mr: "),
        S4_UX_LINE.replace("@2=record 1;", "@2=plate 1;")
    );
    // The unsearched form (more than 6 seats, two seats could swap keys):
    // `jf16_upgrade_unsearched_bindings_hint_gated`'s `--witness-descriptor`
    // run, every key a record.
    let mut u = crate::m13b_common::Up::new(crate::jf_items::THREE_OF_FIVE_HEIRS);
    u.paths = crate::m13b_common::Paths::Shared;
    // Letters typed at one path (errata E139).
    u = u.accept_letters();
    u.md1_fps = false;
    u.witness_perm = (0..7).rev().collect();
    u.witness = crate::m13b_common::W::Auto;
    let o = u.run();
    crate::m11_common::code(&o, 1);
    let line = s4_line(&o, "mr: the witness");
    assert!(
        line.ends_with("; other seatings of these keys were not searched (more than 6 seats): check that `--keys` holds this wallet's keys (an export made without the wallet's passphrase, or with a wrong one, is another key: see \"If a seat's key is in doubt\" in `mr --help`) and its `@i=` bindings; if they are right, `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)"),
        "{line}"
    );
}

#[test]
fn p13s_upgrade_witness_right_key_runs() {
    // Run what you print: UX's remedy, followed with `--keys` holding this
    // wallet's key at @2 (H's zero record without a passphrase), issues
    // (set id measured by probe c).
    let (u, w) = (s4_md1(false), s4_md1(true));
    let o = crate::m11_common::mr(&s4_base(&u, &w, &["--keys".to_owned(), s4_stray_record()]));
    crate::m11_common::code(&o, 1);
    let t = s4_line(&o, "mr: the witness");
    // The advice: check that `--keys` holds this wallet's keys.
    let flag = s4_span(&t, "--keys");
    assert!(
        t.contains(&format!(
            "check that `{flag}` holds this wallet's keys (an export made without the wallet's passphrase"
        )),
        "{t}"
    );
    let xpub = s4_xpub(&s4_seed(0x7f), "m/48'/1'/2'/2'", mr_codec::Network::Signet);
    let o = crate::m11_common::mr(&s4_base(
        &u,
        &w,
        &[flag.clone(), format!("@2=[00000000/{S4_PATH2}]{xpub}")],
    ));
    crate::m11_common::code(&o, 0);
    assert_eq!(s4_set_id(&o), "18aa1fb563bd99e0");
    // Every seat keyed by the md1: no key from `--keys`, so a witness no
    // seating fits keeps today's remedy (the owner-heir md1 fully keyed,
    // another wallet's descriptor as its witness).
    let mut u = crate::m13b_common::Up::new(crate::m13b_common::OH).fully_keyed();
    let mut other = crate::m13b_common::Up::new(crate::m13b_common::OH);
    other.owners = (0..2)
        .map(|i| mr_codec::corpus_m10a::SeedSpec::tag(i, "s4-other"))
        .collect();
    u.witness = crate::m13b_common::W::Raw(vec![
        "--witness-descriptor".to_owned(),
        other.wallet_descriptor(false),
    ]);
    let o = u.run();
    crate::m11_common::code(&o, 1);
    let line = s4_line(&o, "mr: the witness");
    assert!(
        line.ends_with("@0=the md1 card's xpub @1=the md1 card's xpub; `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)"),
        "{line}"
    );
}

#[test]
fn p13s_row_paths_literal_one() {
    // §7 `address` *Its words* (mr-batch-2 item (10), B2-MD3): LB's shape 1
    // `thresh(2,pk(@0),s:pk(@1),sln:1)` at its `off` row is simplified
    // first: "1 of {B, D}", the script's.
    let card = crate::b1_items::hot_card(
        crate::root_fixtures::J1_TEMPLATE,
        "wsh(or_d(pk(@2),thresh(2,pk(@0),s:pk(@1),sln:1)))",
        "off keep\n",
        "B,D,hot",
        &["--hot-cold-seed", "--lockup-slot", "--reorder-slot"],
    );
    assert_eq!(crate::m11_common::card_set_id(&card), "3dbf69609fd3b24f");
    // `compromised` asserts exit 1 and drops the addenda line (AT1).
    assert_eq!(
        crate::b1_items::compromised(&card, 1),
        "mr: this card is retired: its xpubs are the thief's, and §7a's recipe moves every fund off it; take the destination from a new set or another card (§7a)\nthis row leaves these paths: path 1: 1 of {B, D}; funds here pass to whoever can satisfy one of them\n"
    );
}

// ---- section S4 end ----

// ---- section S5 begin ----
//
// Items 8 and 12 (spec §12; §4 *Admission*, §5c (d), §6): `create`'s coin
// lead, its `--hot-key` record text (B2-MD1, B2-MD4) and the NOFP kit note.
// Every printed remedy here is partial advice ("rerun with `--network
// main` and a mainnet tip …", "export … again at the paths this line
// names"): each run takes the advised flags and paths out of the printed
// line and puts them in the row's own command (FOLLOWUPS
// `mr-batch-2-runs-owed`, class (P)).

/// The tip of TRACE's signet fixtures.
pub(crate) const S5_SIGNET_TIP: [&str; 4] = ["--height", "323000", "--time", "1793000000"];

/// CL1's mainnet tip (TRACE **Fixtures** CL1).
pub(crate) const S5_CL_MAIN_TIP: [&str; 4] = ["--height", "972000", "--time", "1793000000"];

/// `MAIN_TIP` of the HK rows (`jf4_items`' and `m11_address`' value).
const S5_MAIN_TIP: (i64, i64) = (900_000, 1_749_571_767);

/// The seat-key pointer every key-path refusal ends with (§5c).
pub(crate) const S5_POINTER: &str = "see \"If a seat's key is in doubt\" in `mr --help`";

/// §4 *Admission*'s coin lead at coin type 0 (spec text, B2-MD4).
const S5_LEAD_MAIN: &str = "every key is at its seat's path on mainnet: if this card is for mainnet, rerun with `--network main` and a mainnet tip in `--height` and `--time`; if not, export each key again at the seat's path this line names for it; ";

/// §4 *Admission*'s coin lead at coin type 1 (spec text, B2-MD4).
const S5_LEAD_TEST: &str = "every key is at its seat's path on a test network: if this card is for one, rerun with `--network signet`, `--network testnet` or `--network regtest` and that network's tip in `--height` and `--time`; if not, export each key again at the seat's path this line names for it; ";

/// §5c (d)'s `create` line for HK (a record at coin type 0 on testnet).
const S5_HK_LINE: &str = "mr: `--hot-key` record 1 is at m/86'/0'/0', a path the record does not use: give the hot child's records at m/86'/1'/0', m/84'/1'/0', m/49'/1'/0', m/44'/1'/0', m/270028'/1'/0' only: m/86'/0'/0' is this record's path on mainnet: export the hot child's records again at the paths this line names for them; if this card is for mainnet instead, export every key and every `--hot-key` record again on mainnet and rerun with `--network main` and a mainnet tip in `--height` and `--time`";

/// §5c (d)'s `create` line for HK1 (a record at coin type 1 on mainnet).
const S5_HK1_LINE: &str = "mr: `--hot-key` record 1 is at m/86'/1'/0', a path the record does not use: give the hot child's records at m/86'/0'/0', m/84'/0'/0', m/49'/0'/0', m/44'/0'/0', m/270028'/0'/0' only: m/86'/1'/0' is this record's path on a test network: export the hot child's records again at the paths this line names for them; if this card is for a test network instead, export every key and every `--hot-key` record again on it and rerun with `--network signet`, `--network testnet` or `--network regtest` and that network's tip in `--height` and `--time`";

/// §6's NOFP kit note (spec text, item 12).
const S5_NOFP_NOTE: &str = "this card carries no fingerprints, so `mr` seats your seed by the letter the card gives your seat alone: if `mr verify` with your seed says of your seat \"no seed and no plate given\", of your seed \"fills no seat of this card\", \"derives no seat's key\" or \"give different keys\", or \"no given seed fills a seat of this card\", the card may give your seat a wrong letter: tell the creator, who mints this set's cards again in order from its first card, with the right letter in `--seat-map` and in its holder's `--role`, each later card from its own inputs with the cards minted before it in place of the old ones, and replaces every card in every kit with its new digest line (the set id, plates and seat checks stay the same); until then, recover with your seat's mk1 plate from another kit that holds one";

/// TRACE's signet seed of `entropy` (64 hex digits): `Seed::from_entropy(English, …, "")`.
fn s5_seed(entropy: &str) -> mr_codec::seeds::Seed {
    let e: Vec<u8> = (0..32)
        .map(|k| u8::from_str_radix(&entropy[2 * k..2 * k + 2], 16).expect("hex"))
        .collect();
    mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &e, "")
        .expect("seed")
}

/// X's seeds A (00×32), H (7f×32) and I (80×32), seats @0, @1, @2.
pub(crate) fn s5_x_seeds() -> [mr_codec::seeds::Seed; 3] {
    [
        s5_seed(&"00".repeat(32)),
        s5_seed(&"7f".repeat(32)),
        s5_seed(&"80".repeat(32)),
    ]
}

/// X's `--keys` values, seat i's record at `paths[i]` in `form`'s xpub form.
pub(crate) fn s5_x_keys(paths: &[String], form: mr_codec::Network) -> Vec<String> {
    s5_x_seeds()
        .iter()
        .zip(paths)
        .enumerate()
        .map(|(i, (s, p))| format!("@{i}={}", crate::m13a_common::record_of(s, p, form)))
        .collect()
}

/// The three seats' paths at coin type `coin`: `m/270028'/<coin>'/i'`.
pub(crate) fn s5_coin_paths(coin: u32) -> Vec<String> {
    (0..3).map(|i| format!("m/270028'/{coin}'/{i}'")).collect()
}

/// X's command (TRACE **Fixtures** X) with `keys`, on `network` at `tip`.
pub(crate) fn s5_x_args(keys: &[String], network: &str, tip: &[&str]) -> Vec<String> {
    let mut a: Vec<String> = ["create", "wsh(multi(2,@0,@1,@2))", "--network", network]
        .iter()
        .map(|x| (*x).to_owned())
        .collect();
    a.extend(tip.iter().map(|x| (*x).to_owned()));
    a.push("--seeds".to_owned());
    a.extend(s5_x_seeds().iter().map(crate::fj1_common::ms1));
    a.push("--keys".to_owned());
    a.extend(keys.iter().cloned());
    a.extend(
        [
            "--preset",
            "none",
            "--no-other-cards-on-these-paths",
            "--role",
            "alice=creator:A",
            "--role",
            "bob=cosigner:H",
            "--role",
            "carol=heir:I",
            "--heir-card",
            "carol=open",
        ]
        .iter()
        .map(|x| (*x).to_owned()),
    );
    a
}

/// CL0's command: X's records at coin 0 in the mainnet form, `--network signet`.
fn s5_cl0_args() -> Vec<String> {
    s5_x_args(
        &s5_x_keys(&s5_coin_paths(0), mr_codec::Network::Main),
        "signet",
        &S5_SIGNET_TIP,
    )
}

/// CL1's command: X's signet records, `--network main` and CL1's tip.
fn s5_cl1_args() -> Vec<String> {
    s5_x_args(
        &s5_x_keys(&s5_coin_paths(1), mr_codec::Network::Signet),
        "main",
        &S5_CL_MAIN_TIP,
    )
}

/// Runs `mr` with `args` and the device label on stdin.
pub(crate) fn s5_run(args: &[String]) -> std::process::Output {
    crate::m13a_common::run_with_stdin(args, crate::fj1_common::DEVICE)
}

/// The run's set id, read from its card.
pub(crate) fn s5_set_id(o: &std::process::Output, network: mr_codec::Network) -> String {
    crate::m13a_common::minted(o, network).set_id().to_hex()
}

/// Stderr's line beginning `prefix`.
pub(crate) fn s5_err_line(o: &std::process::Output, prefix: &str) -> String {
    crate::m11_common::err(o)
        .lines()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| {
            panic!(
                "no stderr line {prefix:?} in:\n{}",
                crate::m11_common::all(o)
            )
        })
        .to_owned()
}

/// The backticked spans of `text`, in order.
pub(crate) fn s5_spans(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// `args` with the value after `flag` set to `value`.
fn s5_set(args: &[String], flag: &str, value: &str) -> Vec<String> {
    let mut a = args.to_vec();
    let at = a
        .iter()
        .position(|x| x == flag)
        .unwrap_or_else(|| panic!("no {flag} in {a:?}"));
    a[at + 1] = value.to_owned();
    a
}

/// `args` with the network flag the printed `span` names (`--network X`)
/// and `tip` (`--height H --time T`) put in place of the run's.
pub(crate) fn s5_rerun(args: &[String], span: &str, tip: &[&str]) -> Vec<String> {
    let (flag, value) = span.split_once(' ').expect("a flag and its value");
    let a = s5_set(args, flag, value);
    let a = s5_set(&a, tip[0], tip[1]);
    s5_set(&a, tip[2], tip[3])
}

/// The seat paths a coin-lead line names, seat by seat: each "not at this
/// seat's path <path>".
fn s5_named_seat_paths(line: &str) -> Vec<String> {
    line.split("not at this seat's path ")
        .skip(1)
        .map(|t| t.split(';').next().expect("a path").trim().to_owned())
        .collect()
}

#[test]
fn p13s_create_coin_lead_text() {
    // CL0: coin-0 records on signet.
    let o = s5_run(&s5_cl0_args());
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(&o, "mr: every key is at its seat's path");
    let head = format!(
        "mr: {S5_LEAD_MAIN}seat @0: record 1 is at m/270028'/0'/0', not at this seat's path m/270028'/1'/0'; "
    );
    assert!(line.starts_with(&head), "{line}");
    assert!(line.ends_with(S5_POINTER), "{line}");
    // The lead names the remedy once; no key repeats it (§4: "none
    // repeating a remedy").
    assert_eq!(line.matches("rerun with").count(), 1, "{line}");
    assert_eq!(crate::m11_common::err(&o).matches("rerun with").count(), 1);
    // CL1: coin-1 records on mainnet, CL1's tip.
    let o = s5_run(&s5_cl1_args());
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(&o, "mr: every key is at its seat's path");
    let head = format!(
        "mr: {S5_LEAD_TEST}seat @0: record 1 is at m/270028'/1'/0', not at this seat's path m/270028'/0'/0'; "
    );
    assert!(line.starts_with(&head), "{line}");
    assert!(line.ends_with(S5_POINTER), "{line}");
    assert_eq!(line.matches("rerun with").count(), 1, "{line}");
}

#[test]
fn p13s_create_coin_lead_runs() {
    // X's set id (TRACE **Fixtures** X, measured by the spec's probe a).
    const X_ID: &str = "d11092616b86d819";
    let cl0 = s5_cl0_args();
    let o = s5_run(&cl0);
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(&o, "mr: every key is at its seat's path");
    assert!(line.starts_with(&format!("mr: {S5_LEAD_MAIN}")), "{line}");
    // The rerun branch: the printed `--network main`, with a mainnet tip in
    // the printed `--height` and `--time`.
    let spans = s5_spans(&line);
    assert_eq!(
        &spans[..3],
        ["--network main", "--height", "--time"],
        "{line}"
    );
    let tip = [spans[1].as_str(), "972000", spans[2].as_str(), "1793000000"];
    let o = s5_run(&s5_rerun(&cl0, &spans[0], &tip));
    crate::m11_common::code(&o, 0);
    assert_eq!(s5_set_id(&o, mr_codec::Network::Main), X_ID);
    // The "if not" branch: each key exported again at the seat's path the
    // line names for it (on signet, the run's network).
    let paths = s5_named_seat_paths(&line);
    assert_eq!(paths, s5_coin_paths(1), "{line}");
    let keys = s5_x_keys(&paths, mr_codec::Network::Signet);
    let o = s5_run(&s5_x_args(&keys, "signet", &S5_SIGNET_TIP));
    crate::m11_common::code(&o, 0);
    assert_eq!(s5_set_id(&o, mr_codec::Network::Signet), X_ID);
    // CL1's rerun branch: the printed `--network signet` and the signet tip.
    let cl1 = s5_cl1_args();
    let o = s5_run(&cl1);
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(&o, "mr: every key is at its seat's path");
    assert!(line.starts_with(&format!("mr: {S5_LEAD_TEST}")), "{line}");
    let spans = s5_spans(&line);
    assert_eq!(
        &spans[..5],
        [
            "--network signet",
            "--network testnet",
            "--network regtest",
            "--height",
            "--time"
        ],
        "{line}"
    );
    let tip = [spans[3].as_str(), "323000", spans[4].as_str(), "1793000000"];
    let o = s5_run(&s5_rerun(&cl1, &spans[0], &tip));
    crate::m11_common::code(&o, 0);
    assert_eq!(s5_set_id(&o, mr_codec::Network::Signet), X_ID);
    // CL1's "if not" branch: the keys again at the paths the line names
    // (coin 0, mainnet form), on mainnet.
    let paths = s5_named_seat_paths(&line);
    assert_eq!(paths, s5_coin_paths(0), "{line}");
    let keys = s5_x_keys(&paths, mr_codec::Network::Main);
    let o = s5_run(&s5_x_args(&keys, "main", &S5_CL_MAIN_TIP));
    crate::m11_common::code(&o, 0);
    assert_eq!(s5_set_id(&o, mr_codec::Network::Main), X_ID);
    // RED pin, the old lead followed: only `--network main`, the signet tip
    // kept.
    let o = s5_run(&s5_set(&cl0, "--network", "main"));
    crate::m11_common::code(&o, 2);
    crate::m11_common::has(
        &o,
        "mr: tip height 323,000 is below this release's anchor height 840,000, which is impossible for a current tip",
    );
}

/// Seed A of the HK rows (`jf8_pr64`'s `seed_a(false)`).
fn s5_hk_parent() -> mr_codec::seeds::Seed {
    mr_codec::corpus_m10a::SeedSpec::tag(0, crate::m13a_common::TAG)
        .seed()
        .expect("seed")
}

/// The hot child A/24/1 of HK (`jf8_pr64`'s `child_of(&seed_a(false), 1)`).
fn s5_hk_child() -> mr_codec::seeds::Seed {
    crate::fj1_common::child(&s5_hk_parent(), 1)
}

/// HK's builder (`jf8_pr64`'s `oh_hot().seeds_of(&[1])`): hot seat @0
/// (child A/24), seat @1 the heir's at round 1, on `network`.
fn s5_hk_cr(network: mr_codec::Network) -> crate::m13a_common::Cr {
    let mut c = crate::m13a_common::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    c.rounds.insert(1, 1);
    c.network = network;
    if network == mr_codec::Network::Main {
        c.tip = S5_MAIN_TIP;
    }
    c.seeds_of(&[1])
}

/// HK's command on `c` with the child's `--hot-key` records at `paths`,
/// each in `form`'s xpub form.
fn s5_hk_args(
    c: &crate::m13a_common::Cr,
    paths: &[String],
    form: mr_codec::Network,
) -> Vec<String> {
    let child = s5_hk_child();
    let mut a = c.args();
    a.extend([
        "--first-hot-child".to_owned(),
        "A".to_owned(),
        "--hot-record".to_owned(),
        format!(
            "A/24/1={}",
            child.words_text().split_whitespace().next().expect("word")
        ),
        "--hot-key".to_owned(),
    ]);
    a.extend(
        paths
            .iter()
            .map(|p| crate::m13a_common::record_of(&child, p, form)),
    );
    a.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    a
}

/// The five `--hot-key` paths at coin `coin`, the first at `first`.
fn s5_hot_paths(first: &str, coin: u32) -> Vec<String> {
    let mut v = vec![first.to_owned()];
    v.extend(
        ["84", "49", "44"]
            .iter()
            .map(|p| format!("m/{p}'/{coin}'/0'")),
    );
    v.push(format!("m/270028'/{coin}'/0'"));
    v
}

/// The paths a `--hot-key` line names: "give the hot child's records at
/// <paths> only".
fn s5_named_hot_paths(line: &str) -> Vec<String> {
    let t = line
        .split("give the hot child's records at ")
        .nth(1)
        .expect("the paths");
    t.split(" only")
        .next()
        .expect("the paths")
        .split(", ")
        .map(str::to_owned)
        .collect()
}

/// HK's set id (TRACE `p13s_hot_key_coin_runs`, measured by the spec's
/// probe c).
const S5_HK_ID: &str = "29992e6ea6879c48";

#[test]
fn p13s_hot_key_coin_text() {
    // HK: one `--hot-key` record at a mainnet path on a testnet run.
    let c = s5_hk_cr(mr_codec::Network::Testnet);
    let o = s5_run(&s5_hk_args(
        &c,
        &s5_hot_paths("m/86'/0'/0'", 1),
        mr_codec::Network::Testnet,
    ));
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(&o, "mr: `--hot-key` record ");
    assert_eq!(line, S5_HK_LINE);
}

#[test]
fn p13s_hot_key_coin_runs() {
    let c = s5_hk_cr(mr_codec::Network::Testnet);
    let hk = s5_hk_args(
        &c,
        &s5_hot_paths("m/86'/0'/0'", 1),
        mr_codec::Network::Testnet,
    );
    let o = s5_run(&hk);
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(&o, "mr: `--hot-key` record ");
    assert_eq!(line, S5_HK_LINE);
    // The first branch: the records exported again at the paths the line
    // names.
    let paths = s5_named_hot_paths(&line);
    assert_eq!(paths, s5_hot_paths("m/86'/1'/0'", 1), "{line}");
    let o = s5_run(&s5_hk_args(&c, &paths, mr_codec::Network::Testnet));
    crate::m11_common::code(&o, 0);
    assert_eq!(s5_set_id(&o, mr_codec::Network::Testnet), S5_HK_ID);
    // HK5: all five records at the coin-0 paths: the same line, naming
    // record 1; then the same one re-export round.
    let o = s5_run(&s5_hk_args(
        &c,
        &s5_hot_paths("m/86'/0'/0'", 0),
        mr_codec::Network::Testnet,
    ));
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(&o, "mr: `--hot-key` record ");
    assert_eq!(line, S5_HK_LINE);
    let paths = s5_named_hot_paths(&line);
    let o = s5_run(&s5_hk_args(&c, &paths, mr_codec::Network::Testnet));
    crate::m11_common::code(&o, 0);
    assert_eq!(s5_set_id(&o, mr_codec::Network::Testnet), S5_HK_ID);
    // The second branch: every key and every record again on mainnet, with
    // the printed `--network main` and a mainnet tip in the printed
    // `--height` and `--time`.
    let spans = s5_spans(
        line.split("if this card is for mainnet instead")
            .nth(1)
            .expect("branch"),
    );
    assert_eq!(
        spans,
        ["--hot-key", "--network main", "--height", "--time"],
        "{line}"
    );
    let main = s5_hk_cr(mr_codec::Network::Main);
    let a = s5_hk_args(
        &main,
        &s5_hot_paths("m/86'/0'/0'", 0),
        mr_codec::Network::Main,
    );
    let (h, t) = (S5_MAIN_TIP.0.to_string(), S5_MAIN_TIP.1.to_string());
    let o = s5_run(&s5_rerun(&a, &spans[1], &[&spans[2], &h, &spans[3], &t]));
    crate::m11_common::code(&o, 0);
    assert_eq!(s5_set_id(&o, mr_codec::Network::Main), S5_HK_ID);
    // RED pin, the old text followed: only `--network main` and MAIN_TIP,
    // the keys and records kept: the key-path check refuses first.
    let o = s5_run(&s5_rerun(
        &hk,
        "--network main",
        &["--height", &h, "--time", &t],
    ));
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(
        &o,
        "mr: every key is at its seat's path on a test network: ",
    );
    assert!(
        line.contains(
            "seat @1: record 1 is at m/270028'/1'/33', not at this seat's path m/270028'/0'/33'; "
        ),
        "{line}"
    );
}

/// HK1's command: HK's builder on mainnet at `MAIN_TIP`, `--keys @1` at
/// m/270028'/0'/33', the five records at coin 1, each in the mainnet form.
fn s5_hk1_args() -> Vec<String> {
    let c = s5_hk_cr(mr_codec::Network::Main);
    s5_hk_args(&c, &s5_hot_paths("m/86'/1'/0'", 1), mr_codec::Network::Main)
}

#[test]
fn p13s_hot_key_coin1_text() {
    let o = s5_run(&s5_hk1_args());
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(&o, "mr: `--hot-key` record ");
    assert_eq!(line, S5_HK1_LINE);
}

#[test]
fn p13s_hot_key_coin1_runs() {
    let hk1 = s5_hk1_args();
    let o = s5_run(&hk1);
    crate::m11_common::code(&o, 2);
    let line = s5_err_line(&o, "mr: `--hot-key` record ");
    assert_eq!(line, S5_HK1_LINE);
    // The first branch: the records exported again at the paths the line
    // names (coin 0).
    let paths = s5_named_hot_paths(&line);
    assert_eq!(paths, s5_hot_paths("m/86'/0'/0'", 0), "{line}");
    let main = s5_hk_cr(mr_codec::Network::Main);
    let o = s5_run(&s5_hk_args(&main, &paths, mr_codec::Network::Main));
    crate::m11_common::code(&o, 0);
    assert_eq!(s5_set_id(&o, mr_codec::Network::Main), S5_HK_ID);
    // The second branch: every key and record again at coin 1, with the
    // printed `--network testnet` and that network's tip in the printed
    // `--height` and `--time`.
    let spans = s5_spans(
        line.split("if this card is for a test network instead")
            .nth(1)
            .expect("branch"),
    );
    assert_eq!(
        spans,
        [
            "--hot-key",
            "--network signet",
            "--network testnet",
            "--network regtest",
            "--height",
            "--time"
        ],
        "{line}"
    );
    let test = s5_hk_cr(mr_codec::Network::Testnet);
    let a = s5_hk_args(
        &test,
        &s5_hot_paths("m/86'/1'/0'", 1),
        mr_codec::Network::Testnet,
    );
    let tip = [
        spans[4].as_str(),
        "1000000",
        spans[5].as_str(),
        "1900000000",
    ];
    let o = s5_run(&s5_rerun(&a, &spans[2], &tip));
    crate::m11_common::code(&o, 0);
    assert_eq!(s5_set_id(&o, mr_codec::Network::Testnet), S5_HK_ID);
    // RED pin: only `--network testnet` and the testnet tip, `--keys @1`
    // still at coin 0: the key-path check refuses first, the records at
    // coin 1 or at coin 0.
    let testnet_tip = ["--height", "1000000", "--time", "1900000000"];
    for first in [hk1.clone(), {
        let main = s5_hk_cr(mr_codec::Network::Main);
        s5_hk_args(
            &main,
            &s5_hot_paths("m/86'/0'/0'", 0),
            mr_codec::Network::Main,
        )
    }] {
        let o = s5_run(&s5_rerun(&first, "--network testnet", &testnet_tip));
        crate::m11_common::code(&o, 2);
        let line = s5_err_line(&o, "mr: every key is at its seat's path on mainnet: ");
        assert!(
            line.contains(
                "seat @1: record 1 is at m/270028'/0'/33', not at this seat's path m/270028'/1'/33'; "
            ),
            "{line}"
        );
    }
}

/// NPW's command (TRACE **Fixtures** NPW): N's with `--seat-map B,C,H`,
/// `carol=cosigner:H`, `--no-fingerprints` and every letter typed.
fn s5_npw_args() -> Vec<String> {
    let a = crate::fj1_common::n_args(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ]);
    let a = crate::fj1_common::swap(a, "B,C,F", "B,C,H");
    crate::fj1_common::swap(a, "carol=cosigner:F", "carol=cosigner:H")
}

/// APW's command: A's on `npw`, `carol=cosigner:H`.
fn s5_apw_args(npw: &crate::fj1_common::Made) -> Vec<String> {
    crate::fj1_common::swap(
        crate::fj1_common::a_args(npw, &[]),
        "carol=cosigner:F",
        "carol=cosigner:H",
    )
}

/// NPW's set id (TRACE **Fixtures** NPW, measured by the spec's probe).
const S5_NPW_ID: &str = "83d6f2bbc38c369e";

/// APW's set id (TRACE **Fixtures** APW).
const S5_APW_ID: &str = "79db03dc94129b1a";

#[test]
fn p13s_nofp_note_text() {
    let npw = crate::fj1_common::create(&s5_npw_args());
    assert_eq!(npw.set_id, S5_NPW_ID);
    let apw = crate::fj1_common::create(&s5_apw_args(&npw));
    assert_eq!(apw.set_id, S5_APW_ID);
    for card in [&npw, &apw] {
        let notes = card.notes("carol");
        assert_eq!(
            notes.iter().filter(|l| *l == S5_NOFP_NOTE).count(),
            1,
            "{notes:#?}"
        );
    }
}

/// Carol's check of `later` on `first`, as her kit runs it: seed F, her
/// plates (`first`'s @0 and @1, `later`'s @3) and `values`.
fn s5_carol_check(
    later: &crate::fj1_common::Made,
    first: &crate::fj1_common::Made,
    plates: &[String],
    values: &[String],
) -> std::process::Output {
    crate::fj1_common::Cmd::new("verify")
        .card(later)
        .flag_card(first)
        .net()
        .seeds(&[crate::fj1_common::words('F', 2)])
        .keys(plates)
        .vals(values)
        .go()
}

#[test]
fn p13s_nofp_note_remint_chain_runs() {
    let npw = crate::fj1_common::create(&s5_npw_args());
    let apw = crate::fj1_common::create(&s5_apw_args(&npw));
    let old_plates = vec![npw.plate(0), npw.plate(1), apw.plate(3)];
    let old_values = [npw.seat_check_args("carol"), apw.seat_check_args("carol")].concat();
    // Carol's check on the wrong-letter chain: a text the note quotes.
    let o = s5_carol_check(&apw, &npw, &old_plates, &old_values);
    crate::m11_common::code(&o, 1);
    crate::m11_common::has(
        &o,
        "mr: no given seed fills a seat of this card or agrees with what fills it: a wrong seed, a wrong passphrase, or another card's seed? verify each card with the seeds of its own seats",
    );
    // The note, as Carol's APW kit prints it: the flags it names.
    let note = apw
        .notes("carol")
        .into_iter()
        .find(|l| l.starts_with("this card carries no fingerprints"))
        .expect("the NOFP note");
    let remedy = note
        .split("who mints this set's cards again in order from its first card, with the right letter in ")
        .nth(1)
        .expect("the re-mint in order");
    let flags = s5_spans(remedy.split(", each later card").next().expect("flags"));
    assert_eq!(flags, ["--seat-map", "--role"], "{note}");
    // The note followed: the first card again with the right letter in
    // both flags, then the later card from its own inputs on the new first.
    let npf_args = crate::fj1_common::swap(
        s5_set(&s5_npw_args(), &flags[0], "B,C,F"),
        "carol=cosigner:H",
        "carol=cosigner:F",
    );
    assert!(
        npf_args
            .windows(2)
            .any(|w| w[0] == flags[1] && w[1] == "carol=cosigner:F")
    );
    let npf = crate::fj1_common::create(&npf_args);
    assert_eq!(npf.strings, crate::fj1_common::np().strings, "NPF is np()");
    assert_eq!(npf.set_id, S5_NPW_ID, "the set id stays the same");
    assert_ne!(npf.digest, npw.digest, "a new digest line");
    let apf = crate::fj1_common::create(&crate::fj1_common::a_args(&npf, &[]));
    assert_eq!(apf.set_id, S5_APW_ID, "the set id stays the same");
    assert_ne!(apf.digest, apw.digest, "a new digest line");
    // The plates and seat checks stay the same.
    assert_eq!(
        vec![npf.plate(0), npf.plate(1), apf.plate(3)],
        old_plates,
        "Carol's plates"
    );
    assert_eq!(npf.seat_checks("carol"), npw.seat_checks("carol"));
    assert_eq!(apf.seat_checks("carol"), apw.seat_checks("carol"));
    // Carol's check on the new chain with her old plates and values.
    let o = s5_carol_check(&apf, &npf, &old_plates, &old_values);
    crate::m11_common::code(&o, 0);
    crate::m11_common::has(&o, "verify: passed");
    // The role letter: `--seat-map` fixed, `--role` kept.
    let o = crate::fj1_common::create_output(&s5_set(&s5_npw_args(), &flags[0], "B,C,F"));
    crate::m11_common::code(&o, 2);
    crate::m11_common::has(
        &o,
        "mr: role carol lists seed H, which no seat of this card uses",
    );
    // RED, the old remedy (the card again with the right `--seat-map`)
    // followed on the later card alone, on the old first card.
    let mut a = crate::fj1_common::swap(s5_apw_args(&npw), "carol=cosigner:H", "carol=cosigner:F");
    a.extend(["--seat-map".to_owned(), "B,C,F,G".to_owned()]);
    let o = crate::fj1_common::create_output(&a);
    crate::m11_common::code(&o, 2);
    crate::m11_common::has(
        &o,
        "mr: `--seat-map`: item 3 gives seat @2 letter F, but this set's cards give it H and this run does not replace it: give H there (only a `--replace` seat takes a new letter)",
    );
}

// ---- section S5 end ----
