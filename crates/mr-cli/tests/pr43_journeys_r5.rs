//! Spec PR 43 (journeys round 5 spec items, §4, §5c, §6, §7, §7a) and the
//! build fix it relies on, journeys r5 R5-1 (`FIXLIST-r5.md`): `verify
//! --against` between keyless cards compares per seat (R5-2); the
//! `--seat-lines` placeholder quoted (R5-4(a)); the (0, 0) md1 that
//! `upgrade` printed kept as the re-mint input (R5-8(c)); the re-mint
//! note's template and heir card modes (R5-8(a)); the executor's closing
//! line (R5-12(a)); `mr export` on heir kits (R5-12(b)); the ms1 restore
//! note's placeholder; the hot-child warning in open mode (J6); the three
//! compromised lines and the `--child` scan (R4-18, R5-6); and `export`'s
//! spend line keeping a seed that agrees with a plate (R5-1).
//!
//! Every seed is a public test seed (see `m11_common`, `m13a_common`); no
//! test prints or snapshots their words. Spec lines are of the spec at
//! `c2c52f0e4`.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m12_common::*;
use m13a_common as c13;
use m13b_common as c13b;
use mr_codec::corpus_m10a::SeedSpec;

// ---- helpers ----------------------------------------------------------------

/// The lines of kit `name`'s listing, from its head to its last note.
fn kit_block(o: &std::process::Output, name: &str) -> Vec<String> {
    let ls = c13::lines(o);
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name}:\n{}", all(o)));
    let mut v = vec![ls[at].clone()];
    v.extend(
        ls[at + 1..]
            .iter()
            .take_while(|l| l.starts_with("  "))
            .cloned(),
    );
    v
}

/// The lines of kit `name`'s notes (the indented lines under `notes:`).
fn kit_notes(o: &std::process::Output, name: &str) -> Vec<String> {
    let b = kit_block(o, name);
    let at = b.iter().position(|l| l == "  notes:").expect("notes");
    b[at + 1..]
        .iter()
        .filter(|l| l.starts_with("    "))
        .map(|l| l[4..].to_owned())
        .collect()
}

/// The re-mint line of kit `name`: in its notes, or on its bag's sheet.
fn remint_line(o: &std::process::Output, name: &str) -> String {
    let b = kit_block(o, name);
    b.iter()
        .find_map(|l| {
            l.strip_prefix("  sheet in the bag: ")
                .or_else(|| l.strip_prefix("    "))
                .filter(|t| t.starts_with("to re-mint this card"))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| panic!("no re-mint line in kit {name}: {b:#?}"))
}

/// The stdout line of `o` that starts with `prefix`.
fn line_with_prefix(o: &std::process::Output, prefix: &str) -> String {
    c13::lines(o)
        .into_iter()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line starting {prefix:?}:\n{}", all(o)))
}

/// The set id and card digest a `create` or `upgrade` run printed.
fn id_digest(o: &std::process::Output) -> (String, String) {
    let id = c13::line_starting(o, "set id: ")["set id: ".len()..].to_owned();
    let digest = c13::line_starting(o, "card digest: ")["card digest: ".len()..].to_owned();
    (id, digest)
}

/// A lockless 2-of-3 of the default owners A, B, C.
fn multi() -> c13::Cr {
    c13::Cr::new(c13::MULTI)
}

/// alice the creator of A and B, bob the heir of C, carol a helper.
const ROLES: [&str; 3] = ["alice=creator:A,B", "bob=heir:C", "carol=helper"];

/// `md1` decoded.
fn md1_decoded(strings: &[String]) -> md_codec::Descriptor {
    let parts: Vec<&str> = strings.iter().map(String::as_str).collect();
    match parts[..] {
        [one] => md_codec::decode_md1_string(one).expect("md1"),
        _ => md_codec::chunk::reassemble(&parts).expect("md1"),
    }
}

/// `d` as one `--against` value.
fn md1_value(d: &md_codec::Descriptor) -> String {
    mr_codec::card::md1_card(d).expect("md1").strings.join(" ")
}

/// `verify <card> --network testnet --against <md1>`.
fn against(card: &[String], md1: &str) -> std::process::Output {
    mr(&args(
        "verify",
        card,
        &["--network", "testnet", "--against", md1],
    ))
}

/// The keyless pass line (spec §7 `verify`, journeys r5 R5-2).
const KEYLESS_PASS: &str = "(0, 0) matches the md1 card: the same template, and each seat's origin path, and its fingerprint where both declare one";

/// The pass line across forms (spec §7 `verify`, review r164 N-2).
const ACROSS_PASS: &str = "(0, 0) matches the md1 card: the same template, and each seat's xpub where both carry one, else its fingerprint, and its origin path (the two carry xpubs or fingerprints at different seats)";

// ---- (1) `verify --against` between keyless cards (R5-2) -------------------

/// Spec §7 `verify` L13432-13445: between two keyless cards the origin
/// paths are compared: an md1 whose seat @1 is at the pre-release purpose
/// 499 fails with the path text (journey J4 I1).
#[test]
fn pr43_against_keyless_path_differs() {
    let fx = Fx::new(OH);
    let card = fx.card();
    let mut d = md1_decoded(&card.md1_00().unwrap().strings);
    assert!(!d.is_wallet_policy());
    let mut paths = mr_codec::card::resolved_paths(&d).unwrap();
    let mine = paths[1].clone();
    paths[1].components[0].value = 499;
    d.path_decl = md_codec::PathDecl {
        n: d.n,
        paths: md_codec::PathDeclPaths::Divergent(paths.clone()),
    };
    d.tlv.origin_path_overrides = None;
    let o = against(&fx.strings(), &md1_value(&d));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    let show =
        |p: &md_codec::OriginPath| mr_codec::plates::show_path(&mr_codec::hot::derivation_path(p));
    assert!(
        e.contains(&format!(
            "member (0, 0) does not match the md1 card at seat @1: its origin path is {}, the md1 card's {} (the same seed at another path is another wallet)",
            show(&mine),
            show(&paths[1])
        )),
        "{e}"
    );
    assert!(show(&paths[1]).starts_with("m/499'"), "{}", show(&paths[1]));
    assert!(!out(&o).contains("matches the md1 card"), "{}", out(&o));
}

/// Spec §7 `verify` L13432-13445: between two keyless cards the declared
/// fingerprints are compared: 7e987d64 against 7e987d63 fails with the
/// fingerprint text (journey J4 I1).
#[test]
fn pr43_against_keyless_fingerprint_differs() {
    let fx = Fx::new(OH);
    let (mut d, letters) = fx.descriptor();
    let set_fp = |d: &mut md_codec::Descriptor, fp: [u8; 4]| {
        for (i, f) in d.tlv.fingerprints.as_mut().expect("fps").iter_mut() {
            if *i == 1 {
                *f = fp;
            }
        }
    };
    set_fp(&mut d, [0x7e, 0x98, 0x7d, 0x63]);
    let h = fx.header(&d, &letters);
    let strings = mr_codec::chunked::encode_card_strings(&h, &d, fx.network).unwrap();
    let card = mr_codec::chunked::decode_strings(&strings, fx.network).unwrap();
    let mut md1 = md1_decoded(&card.md1_00().unwrap().strings);
    assert!(!md1.is_wallet_policy());
    set_fp(&mut md1, [0x7e, 0x98, 0x7d, 0x64]);
    let o = against(&strings, &md1_value(&md1));
    let e = err(&o);
    assert_eq!(o.status.code(), Some(1), "{e}");
    assert!(
        e.contains("member (0, 0) does not match the md1 card at seat @1: its fingerprint is 7e987d63, the md1 card's 7e987d64"),
        "{e}"
    );
    // The same md1 with the card's fingerprint passes, with the keyless
    // line.
    set_fp(&mut md1, [0x7e, 0x98, 0x7d, 0x63]);
    let o = against(&strings, &md1_value(&md1));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(
        c13::lines(&o).contains(&KEYLESS_PASS.to_owned()),
        "{}",
        out(&o)
    );
}

/// Spec §7 `verify` L13446-13449, L13465-13471: not a byte comparison: a
/// card `upgrade` issued with fingerprints it added passes against its
/// fingerprint-less md1, with the keyless pass line (a fingerprint only
/// one side declares is not compared).
#[test]
fn pr43_against_upgraded_added_fingerprints_passes() {
    let mut up = c13b::Up::new(c13b::MULTI);
    up.md1_fps = false;
    let o = up.run();
    code(&o, 0);
    let card = c13b::card_of(&o);
    let minted = c13b::minted_card(&o, mr_codec::Network::Testnet);
    assert!(minted.descriptor().tlv.fingerprints.is_some());
    let o = against(&card, &up.md1().join(" "));
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let ls = c13::lines(&o);
    assert!(ls.contains(&KEYLESS_PASS.to_owned()), "{ls:#?}");
    assert!(
        !ls.contains(&"(0, 0) matches the md1 card".to_owned()),
        "{ls:#?}"
    );
}

/// Spec §7 `verify` L13458-13464 (review r164 N-2): the pass line across
/// forms names each seat's origin path too, whole.
#[test]
fn pr43_against_across_forms_line_names_origin_path() {
    let fp_only = Fx::new(OH);
    let keyed = Fx::new(OH).fully_keyed();
    let md1 = keyed.card().md1_00().unwrap().strings.join(" ");
    let o = against(&fp_only.strings(), &md1);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(
        c13::lines(&o).contains(&ACROSS_PASS.to_owned()),
        "{}",
        out(&o)
    );
    // Two keyed cards of the same presence keep the policy-id line.
    let o = against(&keyed.strings(), &md1);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(
        c13::lines(&o).contains(&"(0, 0) matches the md1 card".to_owned()),
        "{}",
        out(&o)
    );
}

// ---- (2) the `--seat-lines` placeholder quoted (R5-4(a)) -------------------

/// Spec §6 L10900-10901, §7 "Input and output" L11632-11638: the closing
/// checklist's seat-line check quotes `--seat-lines "THEIR_KIT_SEAT_LINES"`
/// (and `--seeds "THEIR_OWN_SEED"`); no bare form is printed.
#[test]
fn pr43_seat_lines_placeholder_quoted() {
    let o = multi().roles(&ROLES).run();
    c13::ok(&o);
    has(
        &o,
        "runs `mr verify --network testnet --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED) at their kit, without opening the bag",
    );
    lacks(&o, "--seat-lines THEIR_KIT_SEAT_LINES");
}

// ---- (3) the (0, 0) md1 `upgrade` printed (R5-8(c)) ------------------------

/// The marking (spec §6 L10812-10813).
fn marking(id: &str) -> String {
    format!(
        "'(0, 0) md1 of set {id}: a re-mint input for the mr1 card, not a backup of this set on its own'"
    )
}

/// Spec §6 L10829-10834: `upgrade` prints, after its list of copies to
/// replace, the keep line with the marking and, when it added
/// fingerprints, "it declares fingerprints your md1 card lacks: engrave it
/// for each kit and retire every old copy".
#[test]
fn pr43_upgrade_keep_line_fingerprints_added() {
    let mut up = c13b::Up::new(c13b::OH);
    up.md1_fps = false;
    let o = up.run();
    code(&o, 0);
    let (id, _) = id_digest(&o);
    let ls = c13::lines(&o);
    let want = format!(
        "keep only the (0, 0) md1 card printed above, beside each kit's re-mint lines, marked {}; it declares fingerprints your md1 card lacks: engrave it for each kit and retire every old copy",
        marking(&id)
    );
    let at = ls
        .iter()
        .position(|l| *l == want)
        .unwrap_or_else(|| panic!("no keep line {want:?}:\n{}", all(&o)));
    assert!(
        ls[at - 1].starts_with("replace every copy of the md1 card"),
        "{}",
        ls[at - 1]
    );
}

/// Spec §6 L10834-10838 (review r165 N-1): when P differs only in its
/// bits, the head reads "keep only one (0, 0) md1 card, yours or the one
/// printed above" and the tail names the cause: either engraving re-mints
/// the same card. When P equals the md1's bits, the head alone.
#[test]
fn pr43_upgrade_keep_line_bits_only() {
    let mut up = c13b::Up::new(c13b::OH);
    up.paths = c13b::Paths::Convention(Default::default());
    let o = up.run();
    code(&o, 0);
    let (id, _) = id_digest(&o);
    // Spec PR 50 item (6) (journeys r6 R6-14): the test compares the
    // printed md1's canonical strings with the given md1's, and a
    // path-convention md1 prints byte-identical, so the general line stands
    // alone; the bits-only head and tail (`guard::PrintedMd1::BitsOnly`)
    // keep their library rows.
    has(
        &o,
        &format!(
            "keep only the (0, 0) md1 card printed above, beside each kit's re-mint lines, marked {}",
            marking(&id)
        ),
    );
    lacks(&o, "it differs from your md1 card only in its bits");
    lacks(&o, "it declares fingerprints your md1 card lacks");
    let o = c13b::Up::new(c13b::OH).run();
    code(&o, 0);
    let (id, _) = id_digest(&o);
    let want = format!(
        "keep only the (0, 0) md1 card printed above, beside each kit's re-mint lines, marked {}",
        marking(&id)
    );
    assert!(c13::lines(&o).contains(&want), "{}", all(&o));
}

/// Spec §6 L10849-10871 (reviews r164 M-1, r165 M-2, r166 N-1): the
/// per-heir lines put the printed md1 into the bag, or name the
/// executor's one md1, retiring the heir's copy as the prose says.
#[test]
fn pr43_upgrade_heir_md1_lines() {
    let o = c13b::Up::new(c13b::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .run();
    code(&o, 0);
    has(
        &o,
        "heir bob's card is sealed: take the md1 copy and any mk1 plate loose in that heir's kit into your keeping at once; when that copy lacks the fingerprints the printed one declares, retire it and put the (0, 0) md1 card printed above into the bag beside the re-mint sheet as its re-mint input, else put that copy there as that input; put the mk1 plates into the bag, since they show member (0, 0), where every pre-upgrade deposit sits",
    );
    let o = c13b::Up::new(c13b::OH)
        .roles(&["alice=creator:A", "bob=heir:B", "carol=helper"])
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    code(&o, 0);
    has(
        &o,
        "heir bob's card is with executor carol: take the md1 copy and any mk1 plate loose in that heir's kit into your keeping at once; the (0, 0) md1 card printed above, kept once in executor carol's kit beside its re-mint lines, is the re-mint input: retire that copy when it lacks the fingerprints the printed one declares or when executor carol's kit already keeps an md1, else put it into that kit as its one md1; put the mk1 plates into executor carol's kit, since they show member (0, 0), where every pre-upgrade deposit sits",
    );
    lacks(&o, "the md1 until it is retired");
}

/// Spec §7 kits L12766-12789 (reviews r163 I-1, M-3, r164 M-2): on an
/// `upgrade` run the sealed bag holds the printed md1, every other kit
/// with re-mint lines prints "  md1: …" after its mk1 line, an
/// executor-mode heir's kit none, and " (engrave it from this print)"
/// only when the printed md1 adds fingerprints.
#[test]
fn pr43_upgrade_kits_name_the_md1() {
    let run = |fps: bool| {
        let mut up = c13b::Up::new(c13b::MULTI).roles(&[
            "alice=creator:A",
            "bob=heir:B",
            "carol=helper",
            "dan=heir:C",
            "erin=heir:C",
        ]);
        up.md1_fps = fps;
        up.with(&[
            "--heir-card",
            "dan=executor:carol",
            "--heir-card",
            "erin=open",
        ])
        .run()
    };
    for (fps, tail) in [(false, " (engrave it from this print)"), (true, "")] {
        let o = run(fps);
        code(&o, 0);
        let bob = kit_block(&o, "bob");
        assert_eq!(
            bob[3],
            format!(
                "  sealed in a tamper-evident bag: the card, the mk1 plates above and a sheet of the re-mint lines, and the (0, 0) md1 card printed above, the re-mint input{tail}"
            ),
            "{bob:#?}"
        );
        assert!(!bob.iter().any(|l| l.starts_with("  md1: ")), "{bob:#?}");
        let md1 = format!("  md1: the (0, 0) md1 card printed above, the re-mint input{tail}");
        for k in ["alice", "carol", "erin"] {
            let b = kit_block(&o, k);
            assert!(b[2].starts_with("  mk1 plates: "), "{k}: {b:#?}");
            assert_eq!(b[3], md1, "{k}: {b:#?}");
            assert_eq!(b.iter().filter(|l| l.starts_with("  md1: ")).count(), 1);
        }
        let dan = kit_block(&o, "dan");
        assert!(!dan.iter().any(|l| l.contains("md1")), "{dan:#?}");
    }
    // `create` prints no md1 line.
    let o = multi().roles(&ROLES).run();
    c13::ok(&o);
    lacks(&o, "  md1: ");
    lacks(&o, "the re-mint input");
}

/// Spec §7 kit notes L12543-12550: `upgrade`'s re-mint note keeps the
/// printed md1, marked, <id> filled in, or an engraving that differs from
/// it only in its bits.
#[test]
fn pr43_upgrade_remint_names_marked_md1() {
    let o = c13b::Up::new(c13b::OH).run();
    code(&o, 0);
    let (id, _) = id_digest(&o);
    let l = remint_line(&o, "alice");
    assert!(
        l.contains(&format!(
            ": the card does not record its inputs, so keep with this kit, marked {}, the (0, 0) md1 card printed with it (or an engraving that differs from it only in its bits, never an old md1 that lacks the fingerprints the printed one declares), the horizon in years (no `--horizon`: 10 years, the default), the key of every cold seat that md1 does not key",
            marking(&id)
        )),
        "{l}"
    );
}

/// Spec §5c L7829-7832: on an `upgrade` run the bag label reads "<m> mk1
/// plates and the (0, 0) md1 card".
#[test]
fn pr43_upgrade_bag_label_names_md1() {
    let o = c13b::Up::new(c13b::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .run();
    code(&o, 0);
    let (id, digest) = id_digest(&o);
    let b = kit_block(&o, "bob");
    assert!(
        b[4].starts_with(&format!(
            "  bag label: \"sealed: the mr1 card of set {id} (digest {digest}) and 1 mk1 plate and the (0, 0) md1 card, for heir bob: "
        )),
        "{b:#?}"
    );
}

// ---- (4) the re-mint note's template and heir card modes (R5-8(a)) --------

/// Spec §7 kit notes L12566-12569: a `create` re-mint note names
/// `--scheme NAME` when the run took one, else the template as
/// given up to 300 characters, else "the template as it was given to
/// `create`: keep it with this kit"; the keys clause no longer names it.
#[test]
fn pr43_remint_create_template() {
    let o = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .run();
    c13::ok(&o);
    let l = remint_line(&o, "alice");
    assert!(
        l.contains(": the card does not record its inputs, so keep with this kit the horizon in years (no `--horizon`: 10 years, the default), the key of every cold seat"),
        "{l}"
    );
    assert!(
        l.contains(" and these: `--scheme owner-heir`, `--delta-blocks 52560`"),
        "{l}"
    );
    lacks(&o, "the template or its preset name");
    let o = multi().run();
    c13::ok(&o);
    let l = remint_line(&o, "alice");
    assert!(
        l.contains(" and these: the template (`wsh(multi(2,@0,@1,@2))`), "),
        "{l}"
    );
    // Over 300 characters.
    // Eleven seats: a key path and ten locked leaves.
    let mut tree = "and_v(v:pk(@10),after(1260000))".to_owned();
    for j in (1..10).rev() {
        tree = format!("{{and_v(v:pk(@{j}),after(1260000)),{tree}}}");
    }
    let long = format!("tr(UNSPENDABLE(liana),{{pk(@0),{tree}}})");
    assert!(long.len() > 300, "{}", long.len());
    let o = c13::Cr::new(&long).with(&["--delta-blocks", "52560"]).run();
    c13::ok(&o);
    let l = remint_line(&o, "alice");
    assert!(
        l.contains(" and these: the template as it was given to `create`: keep it with this kit, "),
        "{l}"
    );
    assert!(!l.contains("UNSPENDABLE("), "{l}");
}

/// Spec §7 kit notes L12575-12578: the re-mint note of both verbs names the
/// heir card modes, each `--heir-card` value given, an heir role not named
/// being sealed, after the roles.
#[test]
fn pr43_remint_heir_card_modes() {
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    c13::ok(&o);
    let l = remint_line(&o, "alice");
    assert!(
        l.contains("`--role carol=helper`), the heir card modes (`--heir-card bob=executor:carol`; an heir role not named is sealed), the seat map (`--seat-map "),
        "{l}"
    );
    let o = multi().roles(&ROLES).run();
    c13::ok(&o);
    let l = remint_line(&o, "bob");
    assert!(
        l.contains("`--role carol=helper`), the heir card modes (no `--heir-card`: an heir role not named is sealed), the seat map ("),
        "{l}"
    );
    // A run with no heir names none.
    let o = multi().run();
    c13::ok(&o);
    assert!(!remint_line(&o, "alice").contains("heir card modes"));
    // `upgrade` too.
    let o = c13b::Up::new(c13b::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .with(&["--heir-card", "bob=open"])
        .run();
    code(&o, 0);
    let l = remint_line(&o, "alice");
    assert!(
        l.contains(
            "the heir card modes (`--heir-card bob=open`; an heir role not named is sealed)"
        ),
        "{l}"
    );
}

// ---- (5) the executor's closing line (R5-12(a)) ---------------------------

/// Spec §6 L10910-10917: with an executor-mode heir, the checklist line
/// "each executor runs `mr verify MR1_CARD --network <net> --keys
/// THEIR_KIT_PLATES` at their kit before taking it …", after the
/// seat-line check, and none without one.
#[test]
fn pr43_checklist_executor_line() {
    let line = "each executor runs `mr verify MR1_CARD --network testnet --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` at their kit before taking it: its mk1 plates are the only ones its executor-mode heirs will have";
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    c13::ok(&o);
    let ls = c13::lines(&o);
    let at = ls
        .iter()
        .position(|l| *l == format!("  - {line}"))
        .unwrap_or_else(|| panic!("no executor line:\n{}", all(&o)));
    assert!(
        ls[at - 1].starts_with("  - each heir whose card is sealed or with an executor runs"),
        "{}",
        ls[at - 1]
    );
    let o = multi().roles(&ROLES).run();
    c13::ok(&o);
    lacks(&o, "each executor runs");
}

// ---- (6) `mr export` on heir kits (R5-12(b)) -------------------------------

/// The `export` step and its glosses on a bag's label (spec §5c
/// L7804-7816).
fn label_export(net: &str) -> String {
    format!(
        ", then `mr export MR1_CARD --network {net} --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED) to find this set's funds, HEIGHT and TIME the chain tip's height and time when you run it, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments on the sheet in this bag, each with its flag, as the sheet prints it (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)"
    )
}

/// Spec §5c L7801-7816 (reviews r164 I-1, M-4, r165 M-1, N-3, r166 M-1,
/// M-2, r167 M-1, N-1): the bag label names `mr export` after `verify
/// --digest`, with the tip gloss and the passphrase clause; its bracketed
/// tail is gone (item 10 (e)).
#[test]
fn pr43_bag_label_export_step() {
    let o = multi().roles(&ROLES).run();
    c13::ok(&o);
    let (id, digest) = id_digest(&o);
    let b = kit_block(&o, "bob");
    assert_eq!(
        b[4],
        format!(
            "  bag label: \"sealed: the mr1 card of set {id} (digest {digest}) and 2 mk1 plates, for heir bob: open it only to recover this set's funds; first check that the seal is unbroken, and if it is broken tell the creator; once open, run `mr verify MR1_CARD --network testnet --digest {digest}` first{}\"",
            label_export("testnet")
        )
    );
    // Two own seats: no tail now (item 10 (e): a seed given with its passphrase fills its seats).
    let o = c13::Cr::new("wsh(multi(3,@0,@1,@2,@3))")
        .roles(&["alice=creator:A,B", "bob=heir:C,D"])
        .run();
    c13::ok(&o);
    let b = kit_block(&o, "bob");
    assert!(b[4].contains(&label_export("testnet")), "{b:#?}");
    // A card that keys the heir's seat: no tail.
    let o = c13b::Up::new(c13b::OH)
        .fully_keyed()
        .roles(&["alice=creator:A", "bob=heir:B"])
        .run();
    code(&o, 0);
    let b = kit_block(&o, "bob");
    assert!(b[4].contains(&label_export("testnet")), "{b:#?}");
    assert!(
        b[4].ends_with("on the line after the empty line that ends the seeds)\""),
        "{b:#?}"
    );
    assert!(!b[4].contains("this bag holds no mk1 plate"), "{b:#?}");
}

/// Spec §5c L7856-7876 (review r163 M-5, r164 M-4): the executor-mode
/// heir's note gives `verify --digest` and `export` with
/// `EXECUTOR_KIT_PLATES`, the glosses and the passphrase clause, DIGEST
/// filled in.
#[test]
fn pr43_executor_heir_note_export() {
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    c13::ok(&o);
    let (id, digest) = id_digest(&o);
    let want = format!(
        "the card and the plates that find this set's funds are with executor carol: your seeds find and spend this set's funds only with that kit, or with the card of another kit and, unless the card carries every seat's xpub, its plates; with that kit, recovery is `mr verify MR1_CARD --network testnet --digest {digest}`, then `mr export MR1_CARD --network testnet --seeds - --keys EXECUTOR_KIT_PLATES EXECUTOR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED), MR1_CARD and EXECUTOR_KIT_PLATES the card and mk1 plates executor carol's kit holds for you, EXECUTOR_KIT_SEAT_CHECKS the `--seat-check` arguments executor carol's kit notes give for set {id}, each with its flag, and HEIGHT and TIME the chain tip's height and time when you run it (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)"
    );
    let notes = kit_notes(&o, "bob");
    assert!(notes.contains(&want), "{notes:#?}");
}

/// Spec §5c L7881-7893: the executor's kit line gives the same commands,
/// with its glosses.
#[test]
fn pr43_executor_line_export() {
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    c13::ok(&o);
    let (id, digest) = id_digest(&o);
    let want = format!(
        "executor for heir bob, whose kit holds seeds and no card: their recovery starts with this kit: `mr verify MR1_CARD --network testnet --digest {digest}`, then `mr export MR1_CARD --network testnet --seeds - --keys EXECUTOR_KIT_PLATES EXECUTOR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED), MR1_CARD and EXECUTOR_KIT_PLATES this kit's card and mk1 plates, EXECUTOR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give for set {id}, each with its flag, THEIR_OWN_SEED the heir's seeds (one with a passphrase left out: these plates fill its seats; no `--seeds` when every seed has one, the plates still finding the funds) and HEIGHT and TIME the chain tip's height and time when it is run"
    );
    let notes = kit_notes(&o, "carol");
    assert!(notes.contains(&want), "{notes:#?}");
}

// ---- (7) the ms1 restore note (ms1 nit) ------------------------------------

/// Spec §7 *The ms1 restore note* L22156-22160: `ms decode --language LANGUAGE -`,
/// "LANGUAGE the language those notes give", no `<…>` placeholder (fold I
/// item (10): the plate is read on stdin).
#[test]
fn pr43_ms1_restore_note_language_placeholder() {
    let n = mr_codec::kits::MS1_RESTORE_NOTE;
    assert!(
        n.contains("(then decode with `ms decode --language LANGUAGE -`, type the plate's string and end with Ctrl-D, LANGUAGE the language those notes give). A first byte of 02"),
        "{n}"
    );
    assert!(!n.contains("<language>"), "{n}");
}

// ---- (8) the hot-child warning in open mode (J6) ---------------------------

/// Spec §5c L7849-7856: an heir whose role holds the hot child is warned
/// in every card mode, open included, with no " without opening the bag".
#[test]
fn pr43_hot_child_warning_open_heir() {
    let o = c13::Cr::new(
        "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})",
    )
    .with(&["--delta-blocks", "52560"])
    .roles(&["alice=creator:A", "bob=heir:C,hot", "carol=helper"])
    .hot_seat(1)
    .seeds_of(&[0, 2])
    .with(&["--hot", "@1", "--hot-child", "A:24", "--first-hot-child", "A"])
    .with(&["--heir-card", "bob=open"])
    .run_in("Alice's phone\n");
    c13::ok(&o);
    let e = err(&o);
    assert!(
        e.lines().any(
            |l| l.starts_with("warning: heir bob's kit holds hot child 24/")
                && l.ends_with(": it can watch and spend the cheap hot wallet")
        ),
        "{e}"
    );
}

// ---- (9) the compromised lines and the `--child` scan (R4-18, R5-6) --------

/// `create` of the owner-heir preset with every seat at round `r`, seeds
/// A and B, and the hot child of A (`hot`: at seat @0, else cheap-wallet
/// only), or no hot child.
fn oh(r: u32, hot: Option<bool>) -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"]);
    c = match hot {
        Some(true) => c
            .hot_seat(0)
            .seeds_of(&[0, 1])
            .with(&["--hot", "@0", "--hot-child", "A:24"]),
        Some(false) => c.seeds_of(&[0, 1]).with(&["--hot-child", "A:24"]),
        None => c,
    };
    for j in 0..2 {
        c.rounds.insert(j, r);
    }
    c
}

const DEV: &str = "Alice's phone\n";

/// The scan command and its glosses (spec §5c L9426-9433).
fn scan(id: &str, tip: (i64, i64)) -> String {
    format!(
        "; the thief can drain the cheap hot wallet A/24/0:86:0 at once: see what it holds with `mr export MR1_CARD --network testnet --seeds - --child 1=A/24/0 --height {} --time {} --next 0:A/24/0:86:0` (at its seeds prompt, HOT_CHILD_WORDS), MR1_CARD being the strings of compromised set {id}'s card and HOT_CHILD_WORDS the lost child's own words, re-derived from seed A with its passphrase, if it has one, by BIP 85 at m/83696968'/39'/0'/24'/0' on a clean signer, never taken from the lost device's backup (§7a)",
        tip.0, tip.1
    )
}

/// Mints `c`: its card's strings and set id.
fn mint(c: &c13::Cr) -> (String, String) {
    let o = c.run_in(DEV);
    c13::ok(&o);
    let (id, _) = id_digest(&o);
    (c13::card_strings(&o).join(" "), id)
}

/// Spec §5c L9389-9393, L9426-9437: a compromised card whose hot seat the
/// child of the run's parent fills: the "deadline" form, the scan with
/// `--child` and the run's tip and network filled in, "and sweep it
/// first".
#[test]
fn pr43_create_compromised_hot_seat_form() {
    let s1 = oh(0, Some(true)).with(&["--first-hot-child", "A"]);
    let (card, id) = mint(&s1);
    let c = oh(1, Some(true)).with(&["--sibling", &card, "--compromised", &id]);
    let o = c.run_in(DEV);
    c13::ok(&o);
    let want = format!(
        "set {id} is compromised: move every funded member by §7a (deadline: its hot path's opening, or now when that path is open already){}, and sweep it first (§7a step (2))",
        scan(&id, c.tip)
    );
    assert!(c13::lines(&o).contains(&want), "{want}\n{}", all(&o));
    lacks(&o, "NETWORK");
    lacks(&o, "SEED_A");
}

/// Spec §5c L9393-9396: a compromised card whose child entry of the run's
/// parent fills no seat (a cheap-wallet-only card): "set <id>'s hot child
/// is compromised: its members stay yours …", the scan, no "and sweep it
/// first".
#[test]
fn pr43_create_compromised_cheap_wallet_form() {
    let s1 = oh(0, Some(false)).with(&["--first-hot-child", "A"]);
    let (card, id) = mint(&s1);
    let c = oh(1, Some(true)).with(&["--sibling", &card, "--compromised", &id]);
    let o = c.run_in(DEV);
    c13::ok(&o);
    let want = format!(
        "set {id}'s hot child is compromised: its members stay yours, since the child spends none of them; sweep its cheap hot wallet (§7a steps (2) and (3)){}",
        scan(&id, c.tip)
    );
    assert!(c13::lines(&o).contains(&want), "{want}\n{}", all(&o));
    lacks(&o, "and sweep it first");
}

/// Spec §5c L9396-9401: a compromised card with no child entry: the
/// cold-seat form, with no scan.
#[test]
fn pr43_create_compromised_cold_seat_form() {
    let (card, id) = mint(&oh(0, None));
    let c = oh(1, Some(true)).with(&[
        "--first-hot-child",
        "A",
        "--sibling",
        &card,
        "--compromised",
        &id,
    ]);
    let o = c.run_in(DEV);
    c13::ok(&o);
    let want = format!(
        "set {id} is compromised: move every funded member by §7a soon, by a path that does not need the lost child, and by its deadlines at the latest (it has no hot path of that child, so no race)"
    );
    assert!(c13::lines(&o).contains(&want), "{want}\n{}", all(&o));
    lacks(&o, "the thief can drain the cheap hot wallet");
}

/// The cheap hot wallet line of `member --for-spend --compromised` (spec
/// §7 `member` L13873-13881, review r164 M-3): the same `--child` scan,
/// its own run's tip and network filled in, with the glosses.
fn member_cheap_line(id: &str) -> String {
    format!(
        "the cheap hot wallet A/24/0:86:0: the thief can drain it at once (see what it holds with `mr export MR1_CARD --network testnet --seeds - --child 1=A/24/0 --height {} --time {} --next 0:A/24/0:86:0` (at its seeds prompt, HOT_CHILD_WORDS), MR1_CARD being the strings of compromised set {id}'s card and HOT_CHILD_WORDS the lost child's own words, re-derived from seed A with its passphrase, if it has one, by BIP 85 at m/83696968'/39'/0'/24'/0' on a clean signer, never taken from the lost device's backup (§7a)); sweep what it holds first, if you can race the thief, to (a) or (c) above, and count it as lost (§7a step (2))",
        TIP.0, TIP.1
    )
}

/// `member --for-spend` at (0, 0) with the tip and `given`.
fn for_spend(fx: &Fx, given: &[&str]) -> std::process::Output {
    let mut rest: Vec<&str> = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    let tip = tip_args();
    rest.extend(tip.iter().map(String::as_str));
    rest.extend_from_slice(given);
    rest.push("--for-spend");
    mr(&args("member", &fx.strings(), &rest))
}

#[test]
fn pr43_member_compromised_cheap_hot_line() {
    let fx = hot_fx();
    let id = fx.card().set_id().to_hex();
    let s = seeds(&fx, &[0, 1, 2]);
    let o = for_spend(&fx, &["--seeds", &s, "--compromised"]);
    code(&o, 0);
    has(&o, &member_cheap_line(&id));
    lacks(&o, "--network NETWORK");
    lacks(&o, "SEED_A");
}

/// Spec §7 `member` L13881-13886 (review r165 N-2, r166 N-2): `member`
/// cannot know which child was lost, so it prints the line for any child
/// entry, a cheap-wallet-only one included.
#[test]
fn pr43_member_compromised_cheap_wallet_only_card() {
    let mut fx = Fx::new(OH);
    fx.bundle = Some(vec![child_entry(
        0,
        mr_codec::header::ChildLength::Words24,
        0,
        10,
        mr_codec::header::Purpose::Bip86,
    )]);
    let id = fx.card().set_id().to_hex();
    let s = seeds(&fx, &[0, 1]);
    let o = for_spend(&fx, &["--seeds", &s, "--compromised"]);
    code(&o, 0);
    has(&o, &member_cheap_line(&id));
}

/// The printed scan runs as printed with the lost child's own words, for
/// both verbs (spec §5c L9433-9437: the child's own words scan it whatever
/// the parent's passphrase).
#[test]
fn pr43_compromised_scan_runs_with_child_words() {
    let run = |line: &str, card: &[String], words: &str| {
        let cmd = line
            .split("see what it holds with `")
            .nth(1)
            .unwrap()
            .split('`')
            .next()
            .unwrap()
            .to_owned();
        assert!(cmd.starts_with("mr export MR1_CARD "), "{cmd}");
        let mut a: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut quoted = false;
        for ch in cmd.chars() {
            match ch {
                '"' => quoted = !quoted,
                ' ' if !quoted => {
                    if !cur.is_empty() {
                        a.push(std::mem::take(&mut cur));
                    }
                }
                _ => cur.push(ch),
            }
        }
        a.push(cur);
        let mut words_out: Vec<String> = Vec::new();
        for w in a.into_iter().skip(1) {
            match w.as_str() {
                "MR1_CARD" => words_out.extend(card.iter().cloned()),
                "HOT_CHILD_WORDS" => words_out.push(words.to_owned()),
                "-" if words_out.last().map(String::as_str) == Some("--seeds") => {
                    words_out.push(words.to_owned());
                }
                _ => words_out.push(w),
            }
        }
        mr(&words_out)
    };
    // `member`.
    let fx = hot_fx();
    let s = seeds(&fx, &[0, 1, 2]);
    let o = for_spend(&fx, &["--seeds", &s, "--compromised"]);
    code(&o, 0);
    let l = all(&o)
        .lines()
        .find(|l| l.contains("the cheap hot wallet A/24/0:86:0: the thief"))
        .unwrap()
        .to_owned();
    let child = SeedSpec::child(0, "A13", 24, 0);
    let r = run(&l, &fx.strings(), &child.words().unwrap());
    code(&r, 0);
    has(&r, "entry A/24/0:86:0");
    // `create`.
    let s1 = oh(0, Some(true)).with(&["--first-hot-child", "A"]);
    let o1 = s1.run_in(DEV);
    c13::ok(&o1);
    let (id, _) = id_digest(&o1);
    let card = c13::card_strings(&o1);
    let o = oh(1, Some(true))
        .with(&["--sibling", &card.join(" "), "--compromised", &id])
        .run_in(DEV);
    c13::ok(&o);
    let l = line_with_prefix(&o, &format!("set {id} is compromised: "));
    let child = SeedSpec::child(0, c13::TAG, 24, 0);
    let r = run(&l, &card, &child.words().unwrap());
    code(&r, 0);
    has(&r, "entry A/24/0:86:0");
}

/// Spec §18 item 6: the cheap hot wallet's scan command carries
/// `--accept-unconfirmed-seeds` after its `--next 0:<entry>` when the card
/// neither keys nor declares a fingerprint for the seat the entry's child fills
/// (here a card with no fingerprints and nothing keyed), and runs as printed
/// with the child's words; the same card with fingerprints prints no flag.
#[test]
fn pp_rv_scan_line_carries_flag_nofp() {
    let mut fx = hot_fx();
    fx.fingerprints = false;
    let id = fx.card().set_id().to_hex();
    let s = seeds(&fx, &[0, 1, 2]);
    let o = for_spend(
        &fx,
        &["--seeds", &s, "--compromised", "--accept-unconfirmed-seeds"],
    );
    code(&o, 0);
    let l = all(&o)
        .lines()
        .find(|l| l.contains("the cheap hot wallet A/24/0:86:0: the thief"))
        .unwrap()
        .to_owned();
    let cmd = l
        .split("see what it holds with `")
        .nth(1)
        .unwrap()
        .split('`')
        .next()
        .unwrap()
        .to_owned();
    assert!(
        cmd.ends_with("--next 0:A/24/0:86:0 --accept-unconfirmed-seeds"),
        "{cmd}"
    );
    let child = SeedSpec::child(0, "A13", 24, 0);
    let words = child.words().unwrap().to_string();
    let mut a: Vec<String> = Vec::new();
    for w in cmd.split(' ').skip(1) {
        match w {
            "MR1_CARD" => a.extend(fx.strings()),
            "HOT_CHILD_WORDS" => a.push(words.clone()),
            "-" if a.last().map(String::as_str) == Some("--seeds") => a.push(words.clone()),
            _ => a.push(w.to_owned()),
        }
    }
    let r = mr(&a);
    code(&r, 0);
    has(&r, "seat @3: unconfirmed");
    // The same card with its fingerprints: nothing to accept, no flag.
    let fp = hot_fx();
    let sp = seeds(&fp, &[0, 1, 2]);
    let o = for_spend(&fp, &["--seeds", &sp, "--compromised"]);
    code(&o, 0);
    assert!(
        !all(&o).contains("--next 0:A/24/0:86:0 --accept-unconfirmed-seeds"),
        "{}",
        all(&o)
    );
    assert!(!id.is_empty());
}

// ---- Journeys r5 R5-1: `export` keeps a seed beside a plate ----------------

/// The spend lines of `text`: (header, command).
fn spend_lines(text: &str) -> Vec<(String, String)> {
    let t = text.replace("\r\n", "\n");
    let ls: Vec<&str> = t.lines().collect();
    ls.iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with("spend line of "))
        .map(|(i, l)| {
            (
                (*l).to_owned(),
                // `--seeds -` with the header's names put back (errata E92).
                crate::seeds_stdin::restore_given(ls.get(i + 1).copied().unwrap_or(""), l),
            )
        })
        .collect()
}

/// Journeys r5 Importants review r1 M-1 (R4-15, R3-3): in step (3) of a
/// recipe run for an heir, the heir's `the @1 path:` sendall comes before
/// the owner's `the @0 path:`, and DESTINATION is an address of a wallet
/// of the heir's own.
fn heir_first_and_own_wallet(m: &std::process::Output) {
    let t = all(m).replace("\r\n", "\n");
    let step3 = &t[t
        .find("(3) sweep with `sendall`")
        .unwrap_or_else(|| panic!("no step (3) in:\n{t}"))..];
    let at = |needle: &str| {
        step3
            .find(needle)
            .unwrap_or_else(|| panic!("no {needle:?} in step (3):\n{step3}"))
    };
    assert!(
        at("the @1 path:") < at("the @0 path:"),
        "the heir's path must come first:\n{step3}"
    );
    assert!(
        t.contains("DESTINATION is an address of a wallet of your own"),
        "{t}"
    );
}

/// R5-1 (journeys r5 J3 I1, J7 I-1): an heir who gives `export` their seed
/// beside a plate of every seat (an executor's kit) gets a spend line that
/// carries that seed, as `member --for-spend` takes it, with its header
/// note; its recipe then marks the heir's own path.
#[test]
fn r5_1_export_spend_line_keeps_seed_beside_plate() {
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let ms1 = fx.ms1(1);
    let mut rest: Vec<&str> = vec!["--seeds", &ms1, "--keys"];
    rest.extend(p.iter().map(String::as_str));
    rest.push("--no-child-discovery");
    let o = export_tip(&fx, &rest);
    code(&o, 0);
    let s = spend_lines(&out(&o));
    assert_eq!(s.len(), 1, "{}", out(&o));
    let (h, cmd) = &s[0];
    assert!(cmd.contains(" --seeds \"GIVEN_SEED_1\" "), "{cmd}");
    assert!(h.contains("GIVEN_SEED_1 is seed 1 (letter B"), "{h}");
    assert!(!h.contains("this line gives no seed"), "{h}");
    // The line runs with the seed and the plates: the recipe names the
    // heir's path as theirs, puts it first, and sends the sweep to the
    // heir's own wallet (journeys r5 Importants review r1 M-1, N-2).
    let m = run_spend(cmd, &[("GIVEN_SEED_1", &ms1)]);
    code(&m, 0);
    has(&m, "your seeds sign it");
    heir_first_and_own_wallet(&m);
}

/// R5-1: a spend line that gives no seed says so: the heir who spends adds
/// their seed, or the recipe counts every plate as a signer.
#[test]
fn r5_1_export_spend_line_no_seed_says_add_seeds() {
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--no-child-discovery"]);
    code(&o, 0);
    let s = spend_lines(&out(&o));
    assert_eq!(s.len(), 1, "{}", out(&o));
    let (h, cmd) = &s[0];
    assert!(!cmd.contains("--seeds"), "{cmd}");
    assert!(
        h.contains("this line gives no seed: an heir who spends adds their own with `--seeds -` (at its seeds prompt, THEIR_OWN_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position, and its passphrase on the line after the empty line that ends the seeds), or the recipe counts every plate as a signer; "),
        "{h}"
    );
}

// ---- Review r1 I-1 (`whole-diff-mr-pr43-r1.md`): a card-keyed heir seat --

/// Runs the spend line `cmd` as printed, its capitals filled in: EPOCH and
/// SLOT 0, the tip, and each `GIVEN_SEED_n` from `seeds`.
fn run_spend(cmd: &str, seeds: &[(&str, &str)]) -> std::process::Output {
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in cmd.chars() {
        match ch {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !cur.is_empty() {
                    words.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
    }
    words.push(cur);
    let words: Vec<String> = words
        .into_iter()
        .skip(1)
        .map(|w| match w.as_str() {
            "EPOCH" | "SLOT" => "0".to_owned(),
            "HEIGHT" => TIP.0.to_string(),
            "TIME" => TIP.1.to_string(),
            _ => seeds
                .iter()
                .find(|(k, _)| *k == w)
                .map_or(w, |(_, v)| (*v).to_owned()),
        })
        .collect();
    mr(&words)
}

/// R5-1, review r1 I-1: on a card whose Pubkeys TLV keys the heir's seat,
/// the heir's given seed, which agrees with that key, stays on the spend
/// line beside the other seat's plate, and the recipe run as printed says
/// "your seeds sign it", not that the plates sign.
#[test]
fn r5_1_export_spend_line_keeps_seed_beside_card_keyed_seat() {
    let fx = Fx::new(OH).keyed(&[1]);
    let p0 = fx.plate(0);
    let ms1 = fx.ms1(1);
    let o = export_tip(
        &fx,
        &["--seeds", &ms1, "--keys", &p0, "--no-child-discovery"],
    );
    code(&o, 0);
    let s = spend_lines(&out(&o));
    assert_eq!(s.len(), 1, "{}", out(&o));
    let (h, cmd) = &s[0];
    assert!(cmd.contains(" --seeds \"GIVEN_SEED_1\""), "{cmd}");
    assert!(h.contains("GIVEN_SEED_1 is seed 1 (letter B"), "{h}");
    assert!(!h.contains("this line gives no seed"), "{h}");
    let m = run_spend(cmd, &[("GIVEN_SEED_1", &ms1)]);
    code(&m, 0);
    has(&m, "path @1: your seeds sign it");
    lacks(&m, "the devices of your plates sign it");
    heir_first_and_own_wallet(&m);
}

/// R5-1, review r1 I-1: a spend line that gives no seed and no plate (every
/// seat keyed by the card) says it gives no seed, and does not speak of
/// plates it does not have.
#[test]
fn r5_1_export_no_seed_header_without_plates() {
    let fx = Fx::new(OH).fully_keyed();
    let o = export_tip(&fx, &["--no-child-discovery"]);
    code(&o, 0);
    let s = spend_lines(&out(&o));
    assert_eq!(s.len(), 1, "{}", out(&o));
    let (h, cmd) = &s[0];
    assert!(!cmd.contains("--seeds") && !cmd.contains("--keys"), "{cmd}");
    assert!(
        h.contains("this line gives no seed: an heir who spends adds their own with `--seeds -` (at its seeds prompt, THEIR_OWN_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position, and its passphrase on the line after the empty line that ends the seeds), or the recipe says of every path that nothing you gave signs it; "),
        "{h}"
    );
    // The passphrase clause names "mk1 plate"; no other clause may.
    assert!(
        !h.replace("give its seat's mk1 plate with", "")
            .contains("plate"),
        "{h}"
    );
    // The header's claim holds: run as printed, the recipe says so.
    let m = run_spend(cmd, &[]);
    code(&m, 0);
    has(&m, "path @0: nothing you gave signs it");
    has(&m, "path @1: nothing you gave signs it");
}

// ---- Review r1 M-3: the order of a move's step (4) -------------------------

/// Spec §4 *Order of a move* L6256-6258 (journeys r5 review r164 N-1): the
/// printed step (4) keeps an `upgrade` card's (0, 0) md1, the re-mint
/// input, with the old card, retired with it.
#[test]
fn pr43r1_move_step_4_keeps_upgrade_md1() {
    let mut other = multi();
    other.owners = (0..3).map(|j| SeedSpec::tag(j, "other")).collect();
    let o = other.run();
    c13::ok(&o);
    let s = c13::card_strings(&o).join(" ");
    let mut c = multi();
    c.sibling = vec!["--sibling".into(), s];
    let o = c.run();
    c13::ok(&o);
    let ls = c13::lines(&o);
    let at = ls
        .iter()
        .position(|l| l.starts_with("the order of a move from set "))
        .unwrap_or_else(|| panic!("no order of a move in {ls:#?}"));
    assert!(
        ls[at + 4].starts_with(
            "  (4) keep the old card and its plates in every kit (an `upgrade` card with its (0, 0) md1, the re-mint input, retired with it; a replaced seed's ms1 plate included, since the old set's funds need it; "
        ),
        "{}",
        ls[at + 4]
    );
}
