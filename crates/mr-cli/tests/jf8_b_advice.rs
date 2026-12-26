//! JF8 Part B, the advice-lens review fold (errata E58 "Part B: advice-lens
//! review fold", `agent-reports/whole-diff-mr-JF8-B-r3-advice.md`): spec PR
//! 64 item (9) (journeys r8 R8-13, J5 M1), the bag step's `upgrade` clause
//! filled in for each keyed seat with `--policy-id-stub STUB`, its FP the
//! card's (spec PR 65, 72a9a83a; review M-1); the scan refusal's
//! leads in `--min-lead`'s own spelling (M-2); the re-mint note's seats the
//! printed md1 keys with no fingerprint (M-3). Each test is one TRACE row;
//! the function name is the row's name.
//!
//! The advice is followed literally: each printed `mk encode` command is
//! run, its STUB the one `mr decode` prints, and the plates go to `mr
//! verify`. The command runs under mk-cli when one is found
//! (`MR_TEST_MK_BIN`, else `/scratch/cache/ci-tools/bin/mk`), through `sh
//! -c` as printed, and always in-process with mk-codec from the same flags;
//! where both run, their strings must agree.
//!
//! Every seed is a public test seed; no test prints a seed word.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;
use std::str::FromStr;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use m11_common::*;
use m13a_common as c13;
use m13b_common::Up;

/// The owner-heir template.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// The two heir-bag fixtures' roles: bob a sealed heir.
const ROLES: [&str; 2] = ["alice=creator:A", "bob=heir:B"];

/// The `--no-fingerprints` flags of a two-seat card.
const NOFP: [&str; 5] = [
    "--no-fingerprints",
    "--accept-typed-letter",
    "@0",
    "--accept-typed-letter",
    "@1",
];

/// The review's fixtures: `Up::new(OH).fully_keyed()` with fingerprints.
fn up_fp() -> Up {
    Up::new(m13b_common::OH).roles(&ROLES).fully_keyed()
}

/// The `md1_fps = false` variant on a `--no-fingerprints` card.
fn up_nofp() -> Up {
    let mut u = up_fp().with(&NOFP);
    u.md1_fps = false;
    u
}

/// The mixed md1: a fingerprint for seat @1, none for seat @0, whose record
/// gives the card its fingerprint.
fn up_mixed() -> Up {
    let mut u = up_fp();
    u.fp_over.insert(0, None);
    u.keys_for_keyed.push(0);
    u
}

/// An md1 with no Fingerprints TLV on a card with fingerprints: both seats'
/// records give them, and `upgrade` adds the TLV.
fn up_added() -> Up {
    let mut u = up_fp();
    u.md1_fps = false;
    u.keys_for_keyed = vec![0, 1];
    u
}

/// A keyed md1 that declares `00000000` for seat @0, with seat @0's seed
/// given: the card keeps the md1's declared `00000000` (spec §2 J7).
fn up_zero() -> Up {
    let mut u = up_fp();
    u.fp_over.insert(0, Some([0; 4]));
    let s = seeds_arg(&[&u.owners[0]]);
    u.with(&["--seeds", &s])
}

/// stdout and stderr, CRLF-normalised.
fn text(o: &Output) -> String {
    all(o).replace("\r\n", "\n")
}

/// The creator alice's bag step for heir bob.
fn bag_step(o: &Output) -> String {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("heir bob's bag:"))
        .unwrap_or_else(|| panic!("no bag step: {}", text(o)))
        .to_owned()
}

/// The bag step's `upgrade` clause.
fn upgrade_clause(o: &Output) -> String {
    let b = bag_step(o);
    let at = b
        .find("or, on an `upgrade` set,")
        .unwrap_or_else(|| panic!("no upgrade clause: {b}"));
    let end = b[at..].find("; a new re-mint sheet").expect("clause end") + at;
    b[at..end].to_owned()
}

/// The `mk encode` commands of a text, in order, without their backticks.
pub fn commands(t: &str) -> Vec<String> {
    t.split('`')
        .skip(1)
        .step_by(2)
        .filter(|c| c.starts_with("mk encode"))
        .map(str::to_owned)
        .collect()
}

/// The expected command of a seat: its xpub as printed (the md1 carries the
/// key and chain code only, so `upgrade` prints its own serialisation of
/// them), the card's fingerprint or none, the path, the (0, 0) stub `stub`
/// filled in (re-pinned by JF8 Part E, spec PR 67 (14): no STUB). `xpub`
/// must carry the same key and chain code as the printed one.
fn want_command(
    printed: &str,
    xpub: &Xpub,
    fp: Option<Fingerprint>,
    path: &DerivationPath,
    stub: &str,
) -> String {
    let at = printed.find("--xpub ").expect("--xpub") + "--xpub ".len();
    let shown = Xpub::from_str(printed[at..].split(' ').next().expect("xpub")).expect("xpub");
    assert_eq!(
        (shown.public_key, shown.chain_code),
        (xpub.public_key, xpub.chain_code),
        "{printed}"
    );
    let origin = match fp {
        Some(f) => format!("--origin-fingerprint {f}"),
        None => "--privacy-preserving".to_owned(),
    };
    format!("mk encode --xpub {shown} {origin} --origin-path \"m/{path}\" --policy-id-stub {stub}")
}

/// The key record's fingerprint and xpub (`[fp/path]xpub`).
fn record_parts(rec: &str) -> (Fingerprint, Xpub) {
    let fp = Fingerprint::from_str(&rec[1..9]).expect("fp");
    let x = Xpub::from_str(&rec[rec.find(']').expect("]") + 1..]).expect("xpub");
    (fp, x)
}

/// The minted card's strings.
fn card(o: &Output) -> Vec<String> {
    c13::card_strings(o)
}

/// The (0, 0) md1 printed after "(0, 0) md1 card:".
fn printed_md1(o: &Output) -> Vec<String> {
    let t = out(o).replace("\r\n", "\n");
    let ls: Vec<&str> = t.lines().collect();
    let at = ls
        .iter()
        .position(|l| l.starts_with("(0, 0) md1 card:"))
        .unwrap_or_else(|| panic!("no md1 in {t}"));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  md1"))
        .map(|l| l.trim().to_owned())
        .collect()
}

/// The (0, 0) stub `mr decode` prints for the card: the advice's STUB.
pub fn decode_stub(card: &[String]) -> String {
    let o = mr(&args("decode", card, &["--network", "testnet"]));
    code(&o, 0);
    let l = c13::line_starting(&o, "(0, 0) stub: ");
    l["(0, 0) stub: ".len().."(0, 0) stub: ".len() + 8].to_owned()
}

/// The mk-cli binary to run printed commands under, when one is present
/// (`MR_TEST_MK_BIN`, else `/scratch/cache/ci-tools/bin/mk`). With
/// `MR_REQUIRE_TOOLS` set, a missing binary fails the row.
fn mk_bin() -> Option<std::path::PathBuf> {
    crate::jf8_pr64::tool_bin("MR_TEST_MK_BIN", "/scratch/cache/ci-tools/bin/mk", "mk-cli")
}

/// What mk-cli 0.13.0 prints for a printed `mk encode` command, computed
/// in-process with mk-codec (BRIEF 15 item 1): the plate's strings, joined
/// by a space, or why mk refuses. The whole command is split as `sh` splits
/// it ([`crate::jf8_pr64::sh_words`]) and every word parsed as mk's clap
/// parser takes it: `--xpub X`, `--origin-path P` (each once, required),
/// `--origin-fingerprint F` or `--privacy-preserving` (each at most once,
/// not both), `--policy-id-stub S` (repeatable, at least one). Any other
/// word (an unknown flag, `--x=v`, a flag mk has that this does not model,
/// a missing value, an extra word) is an error, never ignored. Where mk-cli
/// is present, [`follow`] runs both and asserts they agree.
pub fn mk_in_process(cmd: &str) -> Result<String, String> {
    let w = crate::jf8_pr64::sh_words(cmd)?;
    let [mk, verb, rest @ ..] = w.as_slice() else {
        return Err(format!("not an mk command: {cmd}"));
    };
    if mk != "mk" || verb != "encode" {
        return Err(format!("only `mk encode` is modelled: {cmd}"));
    }
    let (mut xpub, mut fp, mut path, mut pp) = (None, None, None, false);
    let mut accept_coin = false;
    let mut stubs: Vec<String> = Vec::new();
    let mut it = rest.iter();
    while let Some(t) = it.next() {
        let mut value = || -> Result<String, String> {
            it.next()
                .filter(|v| !v.starts_with('-'))
                .cloned()
                .ok_or_else(|| format!("{t} takes a value: {cmd}"))
        };
        let once = |slot: &Option<String>| -> Result<(), String> {
            match slot {
                Some(_) => Err(format!("{t} given twice: {cmd}")),
                None => Ok(()),
            }
        };
        match t.as_str() {
            "--xpub" => {
                once(&xpub)?;
                xpub = Some(value()?);
            }
            "--origin-fingerprint" => {
                once(&fp)?;
                fp = Some(value()?);
            }
            "--origin-path" => {
                once(&path)?;
                path = Some(value()?);
            }
            "--policy-id-stub" => stubs.push(value()?),
            "--privacy-preserving" => {
                if pp {
                    return Err(format!("{t} given twice: {cmd}"));
                }
                pp = true;
            }
            "--accept-coin-type-mismatch" => accept_coin = true,
            other => return Err(format!("`{other}` is not modelled: {cmd}")),
        }
    }
    let hex4 = |s: &str, what: &str| -> Result<[u8; 4], String> {
        if s.len() != 8 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("{what} {s}: not 4 bytes of hex: {cmd}"));
        }
        let mut b = [0u8; 4];
        for (k, x) in b.iter_mut().enumerate() {
            *x = u8::from_str_radix(&s[2 * k..2 * k + 2], 16).expect("hex");
        }
        Ok(b)
    };
    let xpub = xpub.ok_or_else(|| format!("--xpub is required: {cmd}"))?;
    let path = path.ok_or_else(|| format!("--origin-path is required: {cmd}"))?;
    if pp && fp.is_some() {
        return Err(format!(
            "--privacy-preserving beside --origin-fingerprint: {cmd}"
        ));
    }
    let stubs: Vec<[u8; 4]> = stubs
        .iter()
        .map(|s| hex4(s, "--policy-id-stub"))
        .collect::<Result<_, _>>()?;
    if stubs.is_empty() {
        return Err(format!("no --policy-id-stub: {cmd}"));
    }
    let fp = fp
        .map(|f| hex4(&f, "--origin-fingerprint").map(Fingerprint::from))
        .transpose()?;
    let path = DerivationPath::from_str(&path).map_err(|e| format!("--origin-path: {e}"))?;
    let xpub = Xpub::from_str(&xpub).map_err(|e| format!("--xpub: {e}"))?;
    if crate::jf8_pr64::other_coin(&path, xpub.network.is_mainnet()) && !accept_coin {
        return Err(format!("network mismatch (coin type): {cmd}"));
    }
    let kc = mk_codec::KeyCard::new(stubs, fp, path, xpub);
    mk_codec::encode(&kc)
        .map(|v| v.join(" "))
        .map_err(|e| format!("mk1: {e}"))
}

/// Follows one printed command literally: STUB replaced by `stub`, run
/// under mk-cli through `sh -c` when it is present, and always in-process
/// ([`mk_in_process`]); where both run, their strings must agree, and a
/// command either refuses fails the row. The plate, its strings joined by
/// a space.
pub fn follow(cmd: &str, stub: &str) -> String {
    let cmd = cmd.replace("STUB", stub);
    let ours = mk_in_process(&cmd);
    if let Some(bin) = mk_bin() {
        let (rc, stdout, stderr) = crate::jf8_pr64::run_tool(&bin, &cmd);
        match &ours {
            Ok(plate) => {
                assert_eq!(rc, 0, "mk-cli refuses what mk-codec mints: {cmd}: {stderr}");
                let got: Vec<String> = stdout
                    .lines()
                    .map(|l| l.replace(' ', ""))
                    .filter(|l| !l.is_empty())
                    .collect();
                assert_eq!(&got.join(" "), plate, "mk-cli and mk-codec differ on {cmd}");
            }
            Err(e) => assert_ne!(
                rc, 0,
                "mk-cli runs what the in-process run refuses ({e}): {cmd}: {stdout}"
            ),
        }
    }
    let plate = ours.unwrap_or_else(|e| panic!("{e}"));
    // Every printed line states the seat's fingerprint or that it has none.
    assert_eq!(
        cmd.contains("--origin-fingerprint"),
        !cmd.contains("--privacy-preserving"),
        "{cmd}"
    );
    plate
}

/// `mr verify` of `card` with `plates`.
fn verify(card: &[String], plates: &[String]) -> Output {
    let mut rest = vec!["--network", "testnet", "--keys"];
    rest.extend(plates.iter().map(String::as_str));
    mr(&args("verify", card, &rest))
}

// ---- spec PR 64 (9): the filled-in commands ------------------------------------

#[test]
fn jf8_pr64_9_keyed_upgrade_prints_each_seats_command_filled_in() {
    // Spec §5c bag step (spec PR 64 (9)): `--policy-id-stub STUB` in place
    // of `--from-md1 MD1`, each keyed seat's command filled in from the md1.
    let u = up_fp();
    let o = u.run();
    code(&o, 0);
    let stub = decode_stub(&card(&o));
    let c = upgrade_clause(&o);
    let cmds = commands(&c);
    let want: Vec<String> = (0..2u8)
        .map(|i| {
            format!(
                "`{}` for seat @{i}",
                want_command(
                    &cmds[usize::from(i)],
                    &u.xpub(i),
                    Some(u.seed(i).master_fingerprint()),
                    &u.path(i),
                    &stub
                )
            )
        })
        .collect();
    // Re-pinned by JF8 Part E (spec PR 67 (14)): the stub filled in, and
    // "STUB as above" gone.
    assert_eq!(
        c,
        format!(
            "or, on an `upgrade` set, the plate of seats @0 and @1, which that set's (0, 0) md1 keys, with {} and {}, filled in from that md1",
            want[0], want[1]
        )
    );
    assert!(
        !c.contains("XPUB") && !c.contains("PATH") && !c.contains("FP") && !c.contains("STUB"),
        "{c}"
    );
}

#[test]
fn jf8_pr64_9_nofp_card_prints_privacy_preserving_at_every_keyed_seat() {
    // Spec PR 65 (72a9a83a): `--privacy-preserving` on a card
    // without fingerprints, at every keyed seat.
    let u = up_nofp();
    let o = u.run();
    code(&o, 0);
    let stub = decode_stub(&card(&o));
    let cmds = commands(&upgrade_clause(&o));
    assert_eq!(
        cmds,
        (0..2u8)
            .map(|i| want_command(&cmds[usize::from(i)], &u.xpub(i), None, &u.path(i), &stub))
            .collect::<Vec<_>>()
    );
}

#[test]
fn jf8_pr64_9_mixed_md1_takes_the_cards_fingerprint() {
    // Spec PR 65 (72a9a83a), review M-1: seat @0, which the md1
    // declares no fingerprint for, printed `--origin-fingerprint` with the
    // fingerprint the card carried (its record's). Re-pinned by JF8 Part E
    // (spec PR 67 (10), ruled "Refuse mixed md1"; PR 65's erratum): such an
    // md1 is refused, naming seat @0, and mints no card.
    let u = up_mixed();
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "mr: the md1's Fingerprints TLV declares no fingerprint for seat @0: ",
    );
    lacks(&o, "heir bob's bag:");
    let _ = record_parts;
}

#[test]
fn jf8_pr64_9_fps_added_card_takes_the_cards_fingerprints() {
    // An md1 with no Fingerprints TLV on a card with fingerprints: each
    // seat's command carries the card's fingerprint.
    let u = up_added();
    let o = u.run();
    code(&o, 0);
    let stub = decode_stub(&card(&o));
    let cmds = commands(&upgrade_clause(&o));
    for i in 0..2u8 {
        let (fp, x) = record_parts(&u.record(i));
        let c = &cmds[usize::from(i)];
        assert_eq!(*c, want_command(c, &x, Some(fp), &u.path(i), &stub));
    }
}

#[test]
fn jf8_pr64_9_md1_declared_zero_prints_origin_fingerprint_00000000() {
    // Spec PR 65 (72a9a83a): FP is the seat's `card_fingerprint`, else its
    // `fingerprint`; a seat whose md1 declares `00000000`, its seed given,
    // prints `--origin-fingerprint 00000000` in the `upgrade` clause.
    let u = up_zero();
    let o = u.run();
    code(&o, 0);
    let stub = decode_stub(&card(&o));
    let cmds = commands(&upgrade_clause(&o));
    assert_eq!(
        cmds[0],
        want_command(
            &cmds[0],
            &u.xpub(0),
            Some(Fingerprint::from([0u8; 4])),
            &u.path(0),
            &stub
        )
    );
    assert_eq!(
        cmds[1],
        want_command(
            &cmds[1],
            &u.xpub(1),
            Some(u.seed(1).master_fingerprint()),
            &u.path(1),
            &stub
        )
    );
}

#[test]
fn jf8_pr64_9_printed_commands_followed_literally_pass_verify() {
    // The advice followed literally (standing advice lens): STUB from `mr
    // decode`, each printed command run, the plates given to `mr verify`,
    // which passes, each seat confirmed by the Pubkeys TLV.
    // Re-pinned by JF8 Part E (spec PR 67 (10), review r260 M-3): the
    // `mixed` case is dropped, `upgrade` refusing such an md1; the forms
    // are tested on a full-TLV md1 (`fp`, `zero`) and a TLV-free one
    // (`nofp`, `added`). Each command is followed as printed, its stub
    // filled in by `upgrade` (spec PR 67 (14)).
    for (name, u) in [
        ("fp", up_fp()),
        ("nofp", up_nofp()),
        ("added", up_added()),
        ("zero", up_zero()),
    ] {
        let o = u.run();
        code(&o, 0);
        let card = card(&o);
        let stub = decode_stub(&card);
        let cmds = commands(&upgrade_clause(&o));
        assert_eq!(cmds.len(), 2, "{name}");
        assert!(
            cmds.iter()
                .all(|c| !c.contains("STUB") && c.contains(&stub)),
            "{name}: {cmds:?}"
        );
        let plates: Vec<String> = cmds.iter().map(|c| follow(c, &stub)).collect();
        let v = verify(&card, &plates);
        assert_eq!(v.status.code(), Some(0), "{name}: {}", text(&v));
        has(&v, "verify: passed");
        has(&v, "seat @0: confirmed by the Pubkeys TLV");
        has(&v, "seat @1: confirmed by the Pubkeys TLV");
    }
}

#[test]
fn jf8_pr64_9_a_changed_mk_command_is_refused_with_or_without_mk() {
    // BRIEF 15 item 1 (review r1 I-3): the in-process run takes the whole
    // printed line, so a word mk would refuse fails the row whether or not
    // mk-cli is installed; where it is, mk-cli refuses it too.
    let u = up_fp();
    let o = u.run();
    code(&o, 0);
    let stub = decode_stub(&card(&o));
    let cmd = commands(&upgrade_clause(&o))[0].replace("STUB", &stub);
    assert!(mk_in_process(&cmd).is_ok(), "{cmd}");
    let fp = &cmd[cmd.find("--origin-fingerprint ").expect("fp")..];
    let fp = &fp[..fp.find(" --origin-path").expect("path")];
    for bad in [
        format!("{cmd} --bogus"),
        format!("{cmd} extra"),
        format!("{cmd} --policy-id-stub"),
        format!("{cmd} --privacy-preserving"),
        cmd.replace(fp, &format!("{fp} {fp}")),
        cmd.replace("--policy-id-stub ", "--policy-id-stub 0"),
        cmd.replacen('"', "", 1),
    ] {
        let e = mk_in_process(&bad).expect_err(&bad);
        if let Some(bin) = mk_bin() {
            let (rc, out, _) = crate::jf8_pr64::run_tool(&bin, &bad);
            assert_ne!(rc, 0, "mk-cli runs {bad} ({e}): {out}");
        }
    }
}

#[test]
fn jf8_pr64_9_mixed_md1_declarations_form_is_refused() {
    // Review M-1's evidence: on the mixed md1, the form the md1's own
    // declaration gave seat @0 (`--privacy-preserving`) minted a plate `mr
    // verify` refuses. Re-pinned by JF8 Part E (spec PR 67 (10)): the mixed
    // md1 is refused at `upgrade` itself, before any line, so no such card
    // or plate is made; on a full-TLV card the `--privacy-preserving` form
    // of a keyed seat's command is still refused by `verify`.
    let o = up_mixed().run();
    code(&o, 2);
    has(&o, "declares no fingerprint for seat @0");
    assert!(out(&o).trim().is_empty(), "{}", out(&o));
    let u = up_fp();
    let o = u.run();
    code(&o, 0);
    let card = card(&o);
    let stub = decode_stub(&card);
    let cmds = commands(&upgrade_clause(&o));
    let fp0 = &cmds[0][cmds[0].find("--origin-fingerprint ").expect("fp")..];
    let fp0 = &fp0[..fp0.find(" --origin-path").expect("path")];
    let bare = cmds[0].replace(fp0, "--privacy-preserving");
    let v = verify(&card, &[follow(&bare, &stub), follow(&cmds[1], &stub)]);
    code(&v, 1);
    has(
        &v,
        "carries no origin fingerprint, and this card declares fingerprints",
    );
}

#[test]
fn jf8_pr64_9_no_text_names_from_md1() {
    // §2 (spec PR 64 (9)): `--from-md1` holds for an md1 of one string
    // only, and every keyed md1 is a chunk set: no text names it.
    // Re-pinned by JF8 Part E (spec PR 67 (10)): no mixed md1 (refused).
    for u in [up_fp(), up_nofp(), up_added(), up_zero()] {
        let o = u.run();
        code(&o, 0);
        lacks(&o, "--from-md1");
        lacks(&o, "as `md decode` of the md1 shows them");
        let d = mr(&args("decode", &card(&o), &["--network", "testnet"]));
        code(&d, 0);
        lacks(&d, "--from-md1");
    }
}

// ---- M-2: the scan refusal's leads in `--min-lead`'s spelling -------------------

/// `current` on `fx` at `tip` (testnet).
fn current_at(fx: &Fx, tip: (i64, i64), rest: &[&str]) -> Output {
    let mut a = args("current", &fx.strings(), &[]);
    a.extend([
        "--network".to_owned(),
        "testnet".to_owned(),
        "--height".to_owned(),
        tip.0.to_string(),
        "--time".to_owned(),
        tip.1.to_string(),
    ]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// The refusal's \<N\>: the text after "(the longest is " up to ")".
fn longest(o: &Output) -> String {
    let t = text(o);
    let at = t.find("(the longest is ").expect("longest") + "(the longest is ".len();
    t[at..at + t[at..].find(')').expect(")")].to_owned()
}

#[test]
fn jf8_badv_m2_current_years_given_back_answer() {
    let fx = Fx::new(OH);
    let o = current_at(
        &fx,
        TIP,
        &["--lead", "30", "--min-lead", "4000", "--slot", "0"],
    );
    code(&o, 8);
    has(
        &o,
        "mr: within the heir's scan this slot gives no lead of `--min-lead` 11.0y (the longest is 10.7y): move to a new set, or give the `--min-lead` you meant",
    );
    let n = longest(&o);
    let back = current_at(&fx, TIP, &["--lead", "30", "--min-lead", &n, "--slot", "0"]);
    code(&back, 0);
    has(&back, "epoch 7");
}

#[test]
fn jf8_badv_m2_current_days_given_back_answer() {
    let fx = Fx::new(OH).rows(&["keep shift:-12"]);
    let tip = (1_256_000, TIP.1 + (1_256_000 - TIP.0) * 600);
    let o = current_at(&fx, tip, &["--lead", "1d", "--slot", "1"]);
    code(&o, 8);
    has(
        &o,
        "mr: within the heir's scan this slot gives no lead of `--min-lead` 30d (the default) (the longest is 25d): move to a new set\n",
    );
    let n = longest(&o);
    let back = current_at(&fx, tip, &["--lead", "1d", "--slot", "1", "--min-lead", &n]);
    code(&back, 0);
}

/// A hand-out `verb` (`address` or `member`) of slot 0 at `epoch` with
/// `--min-lead` `min`, the seats tied by their kit notes' `--seat-check`
/// values.
fn handout(verb: &str, epoch: &str, min: &str) -> Output {
    let fx = Fx::new(OH);
    let mut rest = vec![
        "--seat-check".to_owned(),
        fx.seat_check(0),
        "--seat-check".to_owned(),
        fx.seat_check(1),
        "--keys".to_owned(),
        fx.plate(0),
        fx.plate(1),
        "--network".to_owned(),
        "testnet".to_owned(),
        "--epoch".to_owned(),
        epoch.to_owned(),
        "--slot".to_owned(),
        "0".to_owned(),
        "--min-lead".to_owned(),
        min.to_owned(),
    ];
    if verb == "address" {
        rest.extend(["--index".to_owned(), "0".to_owned()]);
    }
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    let mut a = args(verb, &fx.strings(), &r);
    a.extend(tip_args());
    mr(&a)
}

/// The epoch the `mr current` command a hand-out refusal prints answers,
/// run as printed (its `mr` this build's), its placeholder lead L filled in
/// with `lead`.
fn printed_current_epoch(o: &Output, lead: &str) -> String {
    let t = text(o);
    let at = t.find("`mr current ").expect("current command") + "`mr ".len();
    let cmd = &t[at..at + t[at..].find('`').expect("`")];
    let words: Vec<&str> = cmd
        .split(' ')
        .map(|w| if w == "L" { lead } else { w })
        .collect();
    let c = mr(&words);
    code(&c, 0);
    let l = c13::line_starting(&c, "slot 0: epoch ");
    l["slot 0: epoch ".len()..]
        .split(|ch: char| !ch.is_ascii_digit())
        .next()
        .expect("epoch")
        .to_owned()
}

#[test]
fn jf8_badv_m2_address_and_member_spell_days_and_take_them_back() {
    // `address` and `member` take `--min-lead` in days: the refusal spells
    // both leads in whole days; giving \<N\> back leads, through the printed
    // `mr current` run, to an epoch the verb hands out.
    for verb in ["address", "member"] {
        let o = handout(verb, "2", "4000");
        code(&o, 8);
        has(
            &o,
            // Re-pinned by JF8 Part E (spec PR 67 (11), ST-B9).
            "`mr current` offers no epoch of slot 0: within the heir's scan this slot gives no lead of `--min-lead` 4000d (the longest is 3924d): move to a new set, or give the `--min-lead` you meant",
        );
        let n = longest(&o);
        let again = handout(verb, "2", &n);
        code(&again, 8);
        let e = printed_current_epoch(&again, &n);
        let done = handout(verb, &e, &n);
        assert_eq!(done.status.code(), Some(0), "{verb}: {}", text(&done));
    }
}

// ---- M-3: the re-mint note's seats with no md1 fingerprint ------------------------

/// The re-mint inputs both fixtures were minted with, but the keys.
fn remint_flags() -> Vec<String> {
    [
        "--network",
        "testnet",
        "--height",
        "1000000",
        "--time",
        "1900000000",
        "--delta-blocks",
        "65536",
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
        "--seat-map",
        "A,B",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--role",
        "alice=creator:A",
        "--role",
        "bob=heir:B",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// An `upgrade` re-mint of `md1` with `keys`.
fn remint(md1: &[String], keys: &[String]) -> Output {
    let mut a = vec!["upgrade".to_owned()];
    a.extend(md1.iter().cloned());
    a.extend(remint_flags());
    if !keys.is_empty() {
        a.push("--keys".to_owned());
        a.extend(keys.iter().cloned());
    }
    mr(&a)
}

#[test]
fn jf8_badv_m3_mixed_note_names_the_seat_and_its_plate_remints() {
    // Review M-3: bob's sheet on the mixed md1 named seat @0, which that md1
    // keys but declares no fingerprint for. Re-pinned by JF8 Part E (spec
    // PR 67 (8), (10)): `upgrade` refuses the mixed md1, so no card carries
    // such a seat, and the re-mint note's clause goes: a full-TLV card's
    // note names no seat, and its printed md1 with the sheet's keys re-mints
    // the same card.
    let o = up_mixed().run();
    code(&o, 2);
    has(
        &o,
        "mr: the md1's Fingerprints TLV declares no fingerprint for seat @0: ",
    );
    let u = up_fp();
    let o = u.run();
    code(&o, 0);
    lacks(&o, "which that md1 keys but declares no fingerprint for");
    lacks(
        &o,
        "whose fingerprint this run took from its record or seed",
    );
    let again = remint(&printed_md1(&o), &[]);
    code(&again, 0);
    assert_eq!(
        c13::line_starting(&again, "set id: "),
        c13::line_starting(&o, "set id: ")
    );
    assert_eq!(
        c13::line_starting(&again, "card digest: "),
        c13::line_starting(&o, "card digest: ")
    );
}

#[test]
fn jf8_badv_m3_fps_added_note_names_no_seat_and_the_md1_alone_remints() {
    // A card whose fingerprints `upgrade` added: the printed md1 declares
    // them, so the note names no seat, and that md1 alone re-mints.
    let u = up_added();
    let o = u.run();
    code(&o, 0);
    lacks(&o, "which that md1 keys but declares no fingerprint for");
    let again = remint(&printed_md1(&o), &[]);
    code(&again, 0);
    assert_eq!(
        c13::line_starting(&again, "set id: "),
        c13::line_starting(&o, "set id: ")
    );
    assert_eq!(
        c13::line_starting(&again, "card digest: "),
        c13::line_starting(&o, "card digest: ")
    );
}
