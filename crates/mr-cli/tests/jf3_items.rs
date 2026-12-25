//! Journeys round 3 fix log (phase JF3, errata E53): the rows of the
//! journeys round 3 fix list (`/mnt/project-files/journeys/FIXLIST-r3.md`).
//! Each batch appends its rows.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m12_common::*;
use m13a_common as c13;

// ---- R3-1: an mk1 plate as `mk encode` prints and engraves it --------------

/// `s` in groups of 5 characters separated by `sep`, as `mk encode`
/// prints each string (`--group-size 5`, the default; `mk1qp gylyp …`).
fn group(s: &str, sep: char) -> String {
    let c: Vec<char> = s.chars().collect();
    c.chunks(5)
        .map(|g| g.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(&sep.to_string())
}

/// A plate (its strings joined by a space) with each string grouped by
/// `sep`, the strings joined by `between`.
fn grouped(plate: &str, sep: char, between: &str) -> String {
    plate
        .split(' ')
        .map(|s| group(s, sep))
        .collect::<Vec<_>>()
        .join(between)
}

/// Each verb that reads `--keys` or `--sibling-keys`, with `k0` given for
/// seat 0 as key 1 (`@0=`-bound) and seat 1's plate after it: (the run's
/// name, its arguments). As `jf2_items.rs`'s `key_runs`.
fn key_runs(k0: &str) -> Vec<(&'static str, Vec<String>)> {
    let fx = Fx::new(OH);
    let card = fx.strings();
    let s = seeds(&fx, &[1]);
    let p1 = fx.plate(1);
    let k0 = format!("@0={k0}");
    let tip = tip_args();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    let net = ["--network", "testnet"];
    let read = |verb: &str, rest: &[&str]| {
        let mut a = args(verb, &card, &net);
        a.extend(rest.iter().map(|x| (*x).to_owned()));
        a.extend(["--keys".to_owned(), k0.clone(), p1.clone()]);
        a
    };
    let es = ["--epoch", "0", "--slot", "0", "--seeds", &s];
    let mut runs = vec![
        ("verify", read("verify", &[])),
        ("member", read("member", &[&t[..], &es[..]].concat())),
        (
            "address",
            read("address", &[&t[..], &es[..], &["--index", "0"]].concat()),
        ),
        ("export", read("export", &t)),
    ];
    let rebind = |mut a: Vec<String>| {
        let at = a.iter().position(|x| x.starts_with("@0=")).expect("@0=");
        a[at] = k0.clone();
        a
    };
    runs.push(("create", rebind(c13::Cr::preset("owner-heir").args())));
    runs.push((
        "upgrade",
        rebind(m13b_common::Up::new(m13b_common::OH).args()),
    ));
    let mut a: Vec<String> = c13::Cr::preset("owner-heir")
        .args()
        .into_iter()
        .filter(|x| x != "--no-other-cards-on-these-paths")
        .collect();
    a.push("--sibling".to_owned());
    a.extend(card.iter().cloned());
    a.extend(["--sibling-keys".to_owned(), k0.clone()]);
    runs.push(("create --sibling-keys", a));
    runs
}

/// Every [`key_runs`] run with `typed` for seat 0's plate behaves as the
/// same run with the plate unbroken: the same exit code and stdout, and
/// no refusal of key 1.
fn same_as_unbroken(typed: &str) {
    let plain = key_runs(&Fx::new(OH).plate(0));
    for ((name, a), (_, b)) in key_runs(typed).into_iter().zip(plain) {
        let (o, p) = (mr(&a), mr(&b));
        let e = err(&o);
        assert!(!e.contains("key 1"), "{name}: {e}");
        assert!(!e.contains("neither an mk1 plate"), "{name}: {e}");
        assert_eq!(o.status.code(), p.status.code(), "{name}: {e}");
        assert_eq!(out(&o), out(&p), "{name}");
    }
}

#[test]
fn jf3_1_mk_grouped_plate_accepted() {
    // J1 N1, J2 N1, J3 N1, J6 N3: `mk encode` prints each string in groups
    // of 5 (`mk1qp gylyp qqsqs …`), as it is engraved; every verb that
    // reads `--keys` or `--sibling-keys` refused it ("neither an mk1 plate
    // nor a `[fingerprint/path]xpub` record"). Spec §3: a plate is its
    // strings; the groups are display only (mk-cli strips them on intake).
    let p0 = Fx::new(OH).plate(0);
    same_as_unbroken(&grouped(&p0, ' ', " "));
    // Upper case, as a plate may be read back.
    same_as_unbroken(&grouped(&p0.to_ascii_uppercase(), ' ', " "));
}

#[test]
fn jf3_1_mk_hyphen_plate_accepted() {
    // J1 N1: hyphen groups gave "invalid data-part length". mk's other
    // display separators, `-` and `,`, are stripped as mk-cli strips them.
    let p0 = Fx::new(OH).plate(0);
    same_as_unbroken(&grouped(&p0, '-', " "));
    same_as_unbroken(&grouped(&p0, ',', " "));
}

/// `verify`'s stdout and exit code for the OH card with `--keys-file`
/// holding `text`.
fn verify_file(name: &str, text: &str) -> std::process::Output {
    let fx = Fx::new(OH);
    let path = scratch(name, text);
    mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys-file", &path],
    ))
}

#[test]
fn jf3_1_keys_file_grouped_plate() {
    // J1 N1, J3 N1: a keys file of grouped plates (mk's output pasted, one
    // string per line) was refused; so was a plate's strings on one line.
    // Each line's groups are joined, a line of groups alone continues the
    // string above it (an engraving's rows), and a 2-string plate's lines
    // group into one key.
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let base = verify_file(
        "jf3_1_plain.keys",
        &format!(
            "@0={}\n@1={}\n",
            p0.replace(' ', "\n"),
            p1.replace(' ', "\n")
        ),
    );
    code(&base, 0);
    let rows = |p: &str| -> String {
        // Each string in rows of 4 groups.
        p.split(' ')
            .map(|s| {
                let g = group(s, ' ');
                let gs: Vec<&str> = g.split(' ').collect();
                gs.chunks(4)
                    .map(|r| r.join(" "))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    for (name, text) in [
        (
            "mk_output",
            format!(
                "@0={}\n@1={}\n",
                grouped(&p0, ' ', "\n"),
                grouped(&p1, ' ', "\n")
            ),
        ),
        (
            "one_line",
            format!(
                "@0={}\n@1={}\n",
                grouped(&p0, ' ', " "),
                grouped(&p1, ' ', " ")
            ),
        ),
        (
            "hyphens_crlf",
            format!(
                "@0={}\r\n@1={}\r\n",
                grouped(&p0, '-', "\r\n"),
                grouped(&p1, '-', "\r\n")
            ),
        ),
        (
            "rows",
            format!("# seat 0\n@0={}\n\n@1={}\n", rows(&p0), rows(&p1)),
        ),
        (
            "unbound",
            format!("{}\n{}\n", grouped(&p0, ' ', "\n"), grouped(&p1, ' ', "\n")),
        ),
    ] {
        let o = verify_file(&format!("jf3_1_{name}.keys"), &text);
        let e = err(&o);
        assert_eq!(o.status.code(), Some(0), "{name}: {e}");
        assert!(!e.contains("--keys-file"), "{name}: {e}");
        if name != "unbound" {
            assert_eq!(out(&o), out(&base), "{name}");
        }
    }
}

/// `verify` of the OH card with these `--keys` values.
fn verify_keys(keys: &[String]) -> std::process::Output {
    let fx = Fx::new(OH);
    let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
    a.extend(keys.iter().cloned());
    mr(&a)
}

#[test]
fn jf3_1_keys_unquoted_groups_joined() {
    // A grouped plate typed unquoted reaches `mr` as one value per group:
    // each value of groups alone (no `mk1`, no `1`: never a key by itself)
    // continues the plate before it, as `--seeds` rejoins an ms1 plate's
    // groups (errata E51 item 11).
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let base = verify_keys(&[format!("@0={p0}"), format!("@1={p1}")]);
    code(&base, 0);
    let mut v: Vec<String> = grouped(&p0, ' ', " ")
        .split(' ')
        .map(str::to_owned)
        .collect();
    v[0] = format!("@0={}", v[0]);
    let mut w: Vec<String> = grouped(&p1, '-', " ")
        .split(' ')
        .map(str::to_owned)
        .collect();
    w[0] = format!("@1={}", w[0]);
    v.extend(w);
    let o = verify_keys(&v);
    code(&o, 0);
    assert_eq!(out(&o), out(&base));
}

#[test]
fn jf3_1_keys_strings_as_separate_values() {
    // J3 N1, J5 M-3, J7 M-3: a plate's strings given as separate values
    // (as the `--keys MK1_PLATES` placeholder invites) gave "chunked-header
    // malformed". Consecutive values of one chunk set are one key, in
    // either order, the binding on the first.
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let base = verify_keys(&[format!("@0={p0}"), format!("@1={p1}")]);
    code(&base, 0);
    let s0: Vec<&str> = p0.split(' ').collect();
    let s1: Vec<&str> = p1.split(' ').collect();
    assert_eq!((s0.len(), s1.len()), (2, 2));
    for v in [
        vec![
            format!("@0={}", s0[0]),
            s0[1].to_owned(),
            format!("@1={}", s1[0]),
            s1[1].to_owned(),
        ],
        vec![
            format!("@0={}", s0[1]),
            s0[0].to_owned(),
            format!("@1={}", group(s1[0], ' ')),
            group(s1[1], ' '),
        ],
    ] {
        let o = verify_keys(&v);
        code(&o, 0);
        assert_eq!(out(&o), out(&base));
    }
    // Unbound: the same seating as the plates in one value each.
    let unbound = verify_keys(&[p0.clone(), p1.clone()]);
    code(&unbound, 0);
    let o = verify_keys(&[s0[0], s0[1], s1[0], s1[1]].map(str::to_owned));
    code(&o, 0);
    assert_eq!(out(&o), out(&unbound));
}

#[test]
fn jf3_1_keys_lone_string_named() {
    // J3 N1, J5 M-3: a string of a chunked plate given without the plate's
    // other strings was refused as "chunked-header malformed", mk's reason
    // cut. It is named, with the remedy.
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let s0: Vec<&str> = p0.split(' ').collect();
    let s1: Vec<&str> = p1.split(' ').collect();
    let want = |i: usize| {
        format!(
            "key 1: string {i} of a 2-string mk1 plate, given without the plate's other strings: give every string of the plate: in `--keys`, in one quoted value or as values one after another; in `--keys-file`, on the lines that follow it"
        )
    };
    for (i, v) in [
        (1, vec![s0[0].to_owned(), p1.clone()]),
        (2, vec![group(s0[1], ' '), p1.clone()]),
        // Interleaved plates never merge across chunk sets.
        (
            1,
            vec![
                s0[0].to_owned(),
                s1[0].to_owned(),
                s0[1].to_owned(),
                s1[1].to_owned(),
            ],
        ),
    ] {
        let o = verify_keys(&v);
        let e = err(&o);
        assert_eq!(o.status.code(), Some(2), "{e}");
        assert!(e.contains(&format!("`--keys` value 1: {}", want(i))), "{e}");
        assert!(!e.contains("chunked-header"), "{e}");
    }
    // In a keys file.
    let o = verify_file(
        "jf3_1_lone.keys",
        &format!("@0={}\n@1={}\n", s0[1], p1.replace(' ', "\n")),
    );
    let e = err(&o);
    assert_eq!(o.status.code(), Some(2), "{e}");
    assert!(
        e.contains(&format!("`--keys-file` line 1: {}", want(2))),
        "{e}"
    );
}

#[test]
fn jf3_1_other_strings_never_merged() {
    // Only bech32 groups join an mk1 string: an ms1 or mr1 string, a word
    // run with a `1`, or a record is never appended to a plate, and the
    // refusal quotes none of it (errata E47).
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let ms1 = fx.ms1(0);
    let card = fx.strings()[0].clone();
    for (name, v) in [
        (
            "ms1 in the value",
            vec![format!("@0={p0} {ms1}"), p1.clone()],
        ),
        ("ms1 as a value", vec![p0.clone(), ms1.clone(), p1.clone()]),
        (
            "mr1 in the value",
            vec![format!("@0={p0} {card}"), p1.clone()],
        ),
    ] {
        let o = verify_keys(&v);
        let e = err(&o);
        assert_eq!(o.status.code(), Some(2), "{name}: {e}");
        // An ms1 string in the value is named as seed material (errata E53
        // M-l); anything else is neither a plate nor a record.
        assert!(
            e.contains("neither an mk1 plate nor")
                || e.contains("looks like an ms1 string (not echoed)"),
            "{name}: {e}"
        );
        assert!(!e.contains(&ms1[..12]), "{name}: {e}");
        assert!(!all(&o).contains(&ms1[4..]), "{name}");
    }
    // A record after a grouped plate stays its own key.
    let o = verify_keys(&[
        format!("@0={}", grouped(&p0, ' ', " ")),
        format!("@1={}", fx.record(1)),
    ]);
    code(&o, 0);
}

#[test]
fn jf3_1_chunked_card_one_value() {
    // J2 N3, J4 M7: a chunked mr1 card given as one quoted value ("mr1… mr1…")
    // gave "a character is not in the codex32 alphabet". Each mr1 string
    // in a card argument starts a string; its groups stay with it.
    let fx = Fx::new(THREE_OF_FIVE_HEIRS);
    let card = fx.strings();
    assert!(card.len() >= 2, "{card:?}");
    let base = mr(&args("decode", &card, &["--network", "testnet"]));
    code(&base, 0);
    let one = card.join(" ");
    let grouped_one = card
        .iter()
        .map(|s| group(s, ' '))
        .collect::<Vec<_>>()
        .join(" ");
    for v in [one, grouped_one] {
        let o = mr(&args("decode", &[v], &["--network", "testnet"]));
        code(&o, 0);
        assert_eq!(out(&o), out(&base));
    }
    let o = mr(&args(
        "verify",
        &[card.join(" ")],
        &["--network", "testnet"],
    ));
    code(&o, 0);
}

// ---- R3-3: the heir's `--for-spend` recipe names the heir's destination ----

/// The 2-of-3 with an heir (the `2of3-heir` shape).
const TWO_OF_THREE_HEIR: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))";
/// The 3-of-5 with a 2-of-2 of heirs.
const THREE_OF_FIVE_HEIRS: &str =
    "wsh(or_d(multi(3,@0,@1,@2,@3,@4),and_v(v:multi(2,@5,@6),after(1260000))))";

/// Step (3)'s destination for a run with the heir's shape.
const HEIR_DEST: &str = "(DESTINATION is an address of a wallet of your own, never this card's: as an heir spending after the owner, sweep with no change out of the card, not to the current epoch, whose paths open to the other keys before yours (§7a); the wallet only watches";
/// Step (3)'s destination for the owner's or a co-signer's run.
const OWNER_DEST: &str = "(DESTINATION is the address `mr address` gave; the wallet only watches";
/// Step (3)'s destination for a run given no seed (who runs it cannot be
/// told).
const EITHER_DEST: &str = "(DESTINATION is the address `mr address` gave, or, if you are an heir spending after the owner, an address of a wallet of your own, never this card's (§7a); the wallet only watches";
/// Step (3)'s destination under `--compromised`.
const COMPROMISED_DEST: &str = "(DESTINATION is a place the destination rule below names, never an address of this card; the wallet only watches";
/// The line `member --for-spend` adds after migrate-on-spend for an
/// heir's seeds (errata E51 item 15, review r1-I-1).
const HEIR_SWEEP: &str = mr_codec::handout::HEIR_SWEEP;

fn for_spend(fx: &Fx, given: &[&str]) -> std::process::Output {
    let mut rest: Vec<&str> = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    let tip = tip_args();
    rest.extend(tip.iter().map(String::as_str));
    rest.extend_from_slice(given);
    rest.push("--for-spend");
    mr(&args("member", &fx.strings(), &rest))
}

/// `--seeds` seat `seed`, `--keys` every other seat's plate.
fn seed_and_plates(fx: &Fx, n: u8, seed: u8) -> Vec<String> {
    let mut v = vec!["--seeds".to_owned(), fx.ms1(seed), "--keys".to_owned()];
    v.extend((0..n).filter(|i| *i != seed).map(|i| fx.plate(i)));
    v
}

/// Step (3) of the printed recipe.
fn step3(o: &std::process::Output) -> String {
    err(o)
        .replace("\r\n", "\n")
        .lines()
        .find(|l| l.starts_with("(3) "))
        .unwrap_or_else(|| panic!("no step (3) in:\n{}", err(o)))
        .to_owned()
}

#[test]
fn jf3_3_heir_recipe_destination_own_wallet() {
    // J3 N2: the heir's recipe said "DESTINATION is the address `mr
    // address` gave", the next epoch's member, which the owner's key
    // spends at once and the heir only months later. On a run with the
    // heir's shape step (3) names a wallet of the heir's own; the line
    // after migrate-on-spend stays.
    let fx = Fx::new(OH);
    let o = for_spend(&fx, &["--seeds", &fx.ms1(1), "--keys", &fx.plate(0)]);
    code(&o, 0);
    let s = step3(&o);
    assert!(s.contains(HEIR_DEST), "{s}");
    assert!(!s.contains("`mr address` gave"), "{s}");
    has(&o, HEIR_SWEEP);
    for (t, n, seat) in [(TWO_OF_THREE_HEIR, 4u8, 3u8), (THREE_OF_FIVE_HEIRS, 7, 5)] {
        let fx = Fx::new(t);
        let a = seed_and_plates(&fx, n, seat);
        let o = for_spend(&fx, &a.iter().map(String::as_str).collect::<Vec<_>>());
        code(&o, 0);
        let s = step3(&o);
        assert!(s.contains(HEIR_DEST), "{t}: {s}");
        assert!(!s.contains("`mr address` gave"), "{t}: {s}");
        has(&o, HEIR_SWEEP);
    }
}

#[test]
fn jf3_3_owner_recipe_destination_current() {
    // The owner's and a co-signer's runs keep `mr address`'s address (the
    // current epoch: migrate on spend, §7a), never the heir's text.
    let fx = Fx::new(OH);
    let all = format!("{},{}", fx.ms1(0), fx.ms1(1));
    let runs: Vec<(Fx, Vec<String>)> = vec![
        (fx.clone(), vec!["--seeds".into(), all]),
        (fx.clone(), seed_and_plates(&fx, 2, 0)),
        (
            Fx::new(TWO_OF_THREE_HEIR),
            seed_and_plates(&Fx::new(TWO_OF_THREE_HEIR), 4, 1),
        ),
        (
            Fx::new(THREE_OF_FIVE_HEIRS),
            seed_and_plates(&Fx::new(THREE_OF_FIVE_HEIRS), 7, 2),
        ),
    ];
    for (fx, a) in runs {
        let o = for_spend(&fx, &a.iter().map(String::as_str).collect::<Vec<_>>());
        code(&o, 0);
        let s = step3(&o);
        assert!(s.contains(OWNER_DEST), "{s}");
        assert!(!s.contains("wallet of your own"), "{s}");
        lacks(&o, HEIR_SWEEP);
    }
}

#[test]
fn jf3_3_plates_only_recipe_destination_both() {
    // A run given plates alone cannot tell the heir from the owner: step
    // (3) says both, the heir's choice named.
    let fx = Fx::new(OH);
    let o = for_spend(&fx, &["--keys", &fx.plate(0), &fx.plate(1)]);
    code(&o, 0);
    let s = step3(&o);
    assert!(s.contains(EITHER_DEST), "{s}");
}

#[test]
fn jf3_3_compromised_recipe_destination_rule() {
    // Under `--compromised` no address of the card is a destination (spec
    // §7a "Hot device lost or stolen", Destination): step (3) points to the
    // destination rule printed after it, never to `mr address`'s address.
    let fx = hot_fx();
    let s = seeds(&fx, &[0, 1, 2]);
    let o = for_spend(&fx, &["--seeds", &s, "--compromised"]);
    code(&o, 0);
    let st = step3(&o);
    assert!(st.contains(COMPROMISED_DEST), "{st}");
    assert!(!st.contains("`mr address` gave"), "{st}");
    has(
        &o,
        "destination (§7a): never a member of a compromised card",
    );
}

// ---- R3-6: export's restore text for a hot child names the child ----------

/// The restore line of the r21 card's cheap wallet `A/24/0:86:0` at
/// purpose `p` (spec §7, spec PR 24, master `3c2331b`).
fn restore_child(p: u32) -> String {
    format!(
        "restore this wallet in any BIP {p} wallet, account 0, from its BIP-85 child's words (the words of child 24/0 of seed A; they have no passphrase of their own), or derive that child from seed A's words, with its passphrase if it has one, at m/83696968'/39'/0'/24'/0'; it needs no card, no registration and no migration"
    )
}

#[test]
fn jf3_6_export_restore_names_child() {
    // J6 N2: "restore this wallet in any BIP 86 wallet … from seed G's
    // words" gave G's own account, not the cheap wallet; only the
    // parenthesis was right. The child's words come first, and the
    // parent's at the child's BIP-85 path; a child entry, derived at all
    // four purposes, gets one line per purpose, its written purpose first.
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[0], &fx.owners[2]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--no-child-discovery",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    let t = out(&o).replace("\r\n", "\n");
    let lines: Vec<&str> = t
        .lines()
        .filter(|l| l.trim_start().starts_with("restore this wallet"))
        .map(str::trim)
        .collect();
    let want: Vec<String> = [86, 44, 49, 84].map(restore_child).to_vec();
    assert_eq!(lines, want);
    lacks(
        &o,
        "from seed A's words with its passphrase if it has one (or its BIP-85",
    );
    // A seed's own account: its purpose and account named.
    let mut fx = Fx::new(OH);
    fx.bundle = Some(vec![letter_entry(0, mr_codec::header::Purpose::Bip84, 0)]);
    let o = export_tip(
        &fx,
        &["--seeds", &seeds(&fx, &[0, 1]), "--no-child-discovery"],
    );
    code(&o, 0);
    has(
        &o,
        "restore this wallet in any BIP 84 wallet, account 0, from seed A's words with its passphrase if it has one; it needs no card, no registration and no migration",
    );
}

#[test]
fn jf3_1_chunked_md1_one_value() {
    // Coordinator addendum to R3-1 (J4 M7): a chunked md1 card given as one
    // quoted value reads as its strings, as a chunked mr1 card does
    // (`upgrade`'s md1 and `units` split each argument at its spaces).
    let up = m13b_common::Up::new(THREE_OF_FIVE_HEIRS);
    let md1 = up.md1();
    assert!(md1.len() >= 2, "{md1:?}");
    let base = mr(&args("units", &md1, &["--network", "testnet"]));
    code(&base, 0);
    let o = mr(&args("units", &[md1.join(" ")], &["--network", "testnet"]));
    code(&o, 0);
    assert_eq!(out(&o), out(&base));
}

// ---- R3-2: a declared master fingerprint the seat's seed disproves --------

/// `fp` with its last hex digit changed (a mistyped fingerprint).
fn mistyped(fp: &str) -> String {
    let last = if fp.ends_with('0') { '1' } else { '0' };
    format!("{}{last}", &fp[..7])
}

/// The owner-heir `create` run whose record for typed `@0` carries a
/// mistyped fingerprint (J1 N2), with no seeds: its card declares the
/// mistyped fingerprint for seat @0. Returns the run, its card and the
/// mistyped and true fingerprints.
fn badfp_card() -> (c13::Cr, Vec<String>, String, String) {
    let mut c = c13::Cr::preset("owner-heir");
    let good = c.record(0);
    let fp = good[1..9].to_owned();
    let bad = mistyped(&fp);
    c.record_over.insert(0, good.replacen(&fp, &bad, 1));
    let o = c.run();
    code(&o, 0);
    (c.clone(), c13::card_strings(&o), bad, fp)
}

/// Seat `i`'s mk1 plate on `card`: `c`'s owner of typed `@i` (the preset
/// numbers typed as stored), carrying fingerprint `fp` (none: `None`).
fn plate_on(card: &[String], c: &c13::Cr, i: u32, fp: Option<&str>) -> String {
    use std::str::FromStr;
    let cd = mr_codec::chunked::decode_strings(card, mr_codec::Network::Testnet).expect("card");
    let stub = mr_codec::plates::card_stub(cd.descriptor()).expect("stub");
    let seed = c.owners[i as usize].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = c.path(i).parse().expect("path");
    let xpub = seed
        .xpub_at(&path, mr_codec::Network::Testnet)
        .expect("xpub");
    let fp = fp.map(|f| bitcoin::bip32::Fingerprint::from_str(f).expect("fp"));
    let kc = mk_codec::KeyCard::new(vec![stub], fp, path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// The refusal (or warning) of a declared fingerprint the seat's seed
/// disproves (errata E53 R3-2).
fn mistyped_text(seat: u8, n: usize, seed_fp: &str, declared: &str) -> String {
    format!(
        "seat @{seat}: seed {n} derives its key, but its master fingerprint is {seed_fp}, not the {declared} declared for it: the fingerprint was mistyped"
    )
}

#[test]
fn jf3_2_verify_seeds_keys_wrong_declared_fp_refused() {
    // J1 N2: the checklist `verify --seeds … --keys …` passed a card whose
    // declared master fingerprint was mistyped ("seed 1 → seat @0 (agrees
    // with record 1)"); signers match by fingerprint, so they refuse the
    // policy or do not sign. Seeds alone were refused.
    let (c, card, bad, fp) = badfp_card();
    let s = seeds_arg(&[&c.owners[0], &c.owners[1]]);
    let r0 = format!("@0={}", c.record(0));
    let r1 = format!("@1={}", c.record(1));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &r0, &r1],
    ));
    code(&o, 1);
    has(&o, &mistyped_text(0, 1, &fp, &bad));
    has(&o, "re-mint the card and plates");
    lacks(&o, "verify: passed");
    // The same with mk1 plates carrying the mistyped fingerprint.
    let p0 = plate_on(&card, &c, 0, Some(&bad));
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &p0, &p1],
    ));
    code(&o, 1);
    has(&o, &mistyped_text(0, 1, &fp, &bad));
    // A card whose fingerprints are right still passes.
    let good = c13::Cr::preset("owner-heir");
    let o = good.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let r0 = format!("@0={}", good.record(0));
    let r1 = format!("@1={}", good.record(1));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &r0, &r1],
    ));
    code(&o, 0);
    has(&o, "verify: passed");
}

#[test]
fn jf3_2_member_address_wrong_declared_fp_refused() {
    // `member` and `address` seat the seed's seat from the plate: the seed
    // that derives the plate's key disproves its fingerprint, refused.
    let (c, card, bad, fp) = badfp_card();
    let s = ms1_of(&c.owners[0]);
    let p0 = plate_on(&card, &c, 0, Some(&bad));
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let tip = tip_args();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    for (verb, extra) in [("member", vec![]), ("address", vec!["--index", "0"])] {
        let mut rest = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
        rest.extend_from_slice(&t);
        rest.extend(extra);
        rest.extend(["--seeds", &s, "--keys", &p0, &p1]);
        let o = mr(&args(verb, &card, &rest));
        code(&o, 1);
        has(&o, &mistyped_text(0, 1, &fp, &bad));
    }
}

#[test]
fn jf3_2_export_for_spend_wrong_declared_fp_warned() {
    // The recovery verbs warn and go on (spec §4: a fingerprint in a
    // recovery verb is a loud warning, never a block): the seed's
    // fingerprint is used (errata E53 batch N1, m2) and the seat is
    // fingerprint-disputed.
    let (c, card, bad, fp) = badfp_card();
    let s = ms1_of(&c.owners[0]);
    let p0 = plate_on(&card, &c, 0, Some(&bad));
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let tip = tip_args();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    let mut rest = vec!["--network", "testnet", "--no-child-discovery"];
    rest.extend_from_slice(&t);
    rest.extend(["--seeds", &s, "--keys", &p0, &p1]);
    let o = mr(&args("export", &card, &rest));
    code(&o, 0);
    assert!(
        err(&o).contains(&mistyped_text(0, 1, &fp, &bad)),
        "{}",
        err(&o)
    );
    let mut rest = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    rest.extend_from_slice(&t);
    rest.extend(["--seeds", &s, "--keys", &p0, &p1, "--for-spend"]);
    let o = mr(&args("member", &card, &rest));
    code(&o, 0);
    assert!(
        err(&o).contains(&mistyped_text(0, 1, &fp, &bad)),
        "{}",
        err(&o)
    );
    has(
        &o,
        "seat 0 is fingerprint-disputed: the policy is offered for display only",
    );
}

#[test]
fn jf3_2_zero_and_passphrase_fps_not_misread() {
    // A declared `00000000` decides nothing (spec §4 step (1), §9 Q38):
    // never called mistyped.
    let mut c = c13::Cr::preset("owner-heir");
    let good = c.record(0);
    let fp = good[1..9].to_owned();
    c.record_over.insert(0, good.replacen(&fp, "00000000", 1));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@0".to_owned()]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let s = seeds_arg(&[&c.owners[0], &c.owners[1]]);
    let r0 = format!("@0={}", c.record(0));
    let r1 = format!("@1={}", c.record(1));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &r0, &r1],
    ));
    lacks(&o, "was mistyped");
    // A seed with a passphrase: the card declares its fingerprint with the
    // passphrase; the seed given without it derives another key, which is
    // a wrong seed or passphrase, never a mistyped fingerprint.
    let pw = "jf3-2-pw";
    let mut c = c13::Cr::preset("owner-heir");
    c.owners[0] = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, c13::TAG, pw);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let r0 = format!("@0={}", c.record(0));
    let r1 = format!("@1={}", c.record(1));
    let s = seeds_arg(&[&c.owners[0], &c.owners[1]]);
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &r0, &r1],
    ));
    code(&o, 1);
    lacks(&o, "was mistyped");
}

#[test]
fn jf3_2_no_fingerprints_plate_fp_wrong_refused() {
    // A card without fingerprints: the plate's origin fingerprint is the
    // one the policy carries; a seed that derives the plate's key with
    // another fingerprint shows the plate's was mistyped.
    let c = c13::Cr::preset("owner-heir").with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let fp = c.record(0)[1..9].to_owned();
    let bad = mistyped(&fp);
    let p0 = plate_on(&card, &c, 0, Some(&bad));
    let p1 = plate_on(&card, &c, 1, None);
    let s = ms1_of(&c.owners[0]);
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &p0, &p1],
    ));
    code(&o, 1);
    has(&o, &mistyped_text(0, 1, &fp, &bad));
    has(&o, "--origin-fingerprint");
}

#[test]
fn jf3_2_keyed_seat_wrong_declared_fp_refused() {
    // A seat the card keys: the seed derives the card's xpub there, with
    // another fingerprint than the one declared (an md1 whose Fingerprints
    // TLV was mistyped, carried by `upgrade`).
    let mut u = m13b_common::Up::new(m13b_common::OH).fully_keyed();
    let fp = u.seed(0).master_fingerprint();
    let mut b = fp.to_bytes();
    b[3] ^= 1;
    u.fp_over.insert(0, Some(b));
    let o = u.run();
    code(&o, 0);
    let card = m13b_common::card_of(&o);
    let bad = bitcoin::bip32::Fingerprint::from(b).to_string();
    let s = ms1_of(&u.owners[0]);
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s],
    ));
    code(&o, 1);
    has(&o, &mistyped_text(0, 1, &fp.to_string(), &bad));
}

#[test]
fn jf3_2_create_warns_record_fp_overridden() {
    // J1 N10: `create` with `--seeds` silently put the seed's fingerprint
    // on the card in place of the record's mistyped one; it warns.
    let mut c = c13::Cr::preset("owner-heir");
    let good = c.record(0);
    let fp = good[1..9].to_owned();
    let bad = mistyped(&fp);
    c.record_over.insert(0, good.replacen(&fp, &bad, 1));
    let o = c.seeds_of(&[0, 1]).run();
    code(&o, 0);
    let e = err(&o);
    assert!(
        e.contains(&format!(
            "typed @0's key record gives master fingerprint {bad}, but seed 1, which derives its key, has {fp}: the card carries {fp}"
        )),
        "{e}"
    );
}

// ---- R3-4: `@i=` bindings on a card that keys its seats --------------------

/// The `--keys` values `upgrade` (or `create`) prints "for `mr verify` and
/// `mr upgrade`", unquoted.
fn printed_keys(o: &std::process::Output) -> Vec<String> {
    let l = c13::line_starting(o, "from now on, in the stored numbering");
    let at = l.find("--keys ").expect("--keys") + "--keys ".len();
    l[at..]
        .split('"')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A fully keyed `upgrade` (every upgrade of a keyed md1 keys its seats),
/// per-seat paths or one shared path (J5's md1).
fn keyed_upgrade(shared: bool) -> (m13b_common::Up, Vec<String>, Vec<String>) {
    let mut u = m13b_common::Up::new(m13b_common::OH).fully_keyed();
    if shared {
        u.paths = m13b_common::Paths::Shared;
    }
    let o = u.run();
    code(&o, 0);
    let keys = printed_keys(&o);
    assert_eq!(keys.len(), 2, "{keys:?}");
    (u.clone(), m13b_common::card_of(&o), keys)
}

#[test]
fn jf3_4_upgrade_keys_line_passes_verify() {
    // J5 I-1: `verify` refused the `--keys "@0=…" "@1=…"` line `upgrade`
    // prints for it ("`@0=record 1` differs from the seating rule, which
    // seats the card's xpub there"). A bound key that is the card's xpub
    // there confirms the seat (spec §7: "a binding only confirms it").
    for shared in [false, true] {
        let (_, card, keys) = keyed_upgrade(shared);
        let mut rest: Vec<&str> = vec!["--network", "testnet", "--keys"];
        rest.extend(keys.iter().map(String::as_str));
        let o = mr(&args("verify", &card, &rest));
        code(&o, 0);
        has(&o, "verify: passed");
        lacks(&o, "differs from the seating rule");
    }
}

/// Seat `i`'s mk1 plate for `u`'s minted `card` (its fingerprint, and the
/// card's own (0, 0) stub).
fn up_plate(u: &m13b_common::Up, card: &[String], i: u8) -> String {
    let cd = mr_codec::chunked::decode_strings(card, mr_codec::Network::Testnet).expect("card");
    let stub = mr_codec::plates::card_stub(cd.descriptor()).expect("stub");
    let seed = u.seed(i);
    let kc = mk_codec::KeyCard::new(
        vec![stub],
        Some(seed.master_fingerprint()),
        u.path(i),
        u.xpub(i),
    );
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

#[test]
fn jf3_4_keyed_binding_confirms_every_verb() {
    // `member` and `address` (and a plate bound in `verify`) confirm a
    // keyed seat by a bound key, as `export` and `--for-spend` do.
    for shared in [false, true] {
        let (u, card, keys) = keyed_upgrade(shared);
        let plate = format!("@0={}", up_plate(&u, &card, 0));
        let tip = tip_args();
        let t: Vec<&str> = tip.iter().map(String::as_str).collect();
        let s = ms1_of(&u.owners[0]);
        let mut runs: Vec<Vec<&str>> = vec![
            vec!["verify", "--keys", &plate],
            vec!["verify", "--keys", &keys[0]],
        ];
        let mut m = vec!["member", "--epoch", "0", "--slot", "0", "--as", "policy"];
        m.extend_from_slice(&t);
        m.extend(["--seeds", &s, "--keys", &keys[0]]);
        runs.push(m);
        let mut a = vec!["address", "--epoch", "0", "--slot", "0", "--index", "0"];
        a.extend_from_slice(&t);
        a.extend(["--keys", &plate]);
        runs.push(a);
        for r in runs {
            let mut rest = vec!["--network", "testnet"];
            rest.extend_from_slice(&r[1..]);
            let o = mr(&args(r[0], &card, &rest));
            assert_eq!(o.status.code(), Some(0), "{shared} {r:?}: {}", err(&o));
            lacks(&o, "differs from the seating rule");
        }
    }
}

#[test]
fn jf3_4_keyed_binding_wrong_key_refused() {
    // A bound key that is not the card's xpub there gets spec §7's
    // mismatch text (L6237-6241), in `verify`, `member` and `address`.
    for shared in [false, true] {
        let (u, card, _) = keyed_upgrade(shared);
        let other = format!("@0={}", u.record_other(0));
        let tip = tip_args();
        let t: Vec<&str> = tip.iter().map(String::as_str).collect();
        let mut m = vec!["member", "--epoch", "0", "--slot", "0", "--as", "policy"];
        m.extend_from_slice(&t);
        let s = ms1_of(&u.owners[1]);
        m.extend(["--seeds", &s, "--keys", &other]);
        let runs: Vec<Vec<&str>> = vec![vec!["verify", "--keys", &other], m];
        for r in runs {
            let mut rest = vec!["--network", "testnet"];
            rest.extend_from_slice(&r[1..]);
            let o = mr(&args(r[0], &card, &rest));
            assert_eq!(o.status.code(), Some(1), "{shared} {r:?}: {}", err(&o));
            has(
                &o,
                "seat 0: the card carries its xpub and record 1 derives another: a wrong plate, a wrong seed or a wrong passphrase (drop it or fix it), or the card's key at this seat is not record 1's (the card is wrong: deposit nothing to it)",
            );
        }
    }
}

// ---- R3-5: a hot-child history card the given parent disproves -------------

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// The owner-heir preset with `--hot @0 --hot-child A:24` (seed A fills no
/// seat), Δ = 52,560 blocks, every seat at round `round`, seed A given
/// with `passphrase` (none: "").
fn hot_cr(round: u32, passphrase: &str) -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    for j in 0..2 {
        c.rounds.insert(j, round);
    }
    if !passphrase.is_empty() {
        c = c.with(&["--passphrase", "1=-"]);
    }
    c
}

/// A card minted with seed A's passphrase `pw` (its hot child is child
/// 24/i of seed A with that passphrase), and its set id.
fn hot_card_with_passphrase(pw: &str) -> (String, String) {
    let o = hot_cr(0, pw)
        .with(&["--first-hot-child", "A"])
        .run_in(&format!("{pw}\n{pw}\n{pw}\n{DEV}"));
    code(&o, 0);
    let id = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    (c13::card_strings(&o).join(" "), id)
}

/// `c` with `--sibling card` in place of the sibling attestation.
fn with_sibling(mut c: c13::Cr, card: &str) -> c13::Cr {
    c.sibling = vec!["--sibling".into(), card.into()];
    c
}

#[test]
fn jf3_5_forgotten_passphrase_history_refusal_names_card() {
    // J6 N1: seed A given without its passphrase disproves its own newest
    // card; the refusal said only "history is missing … pass
    // `--first-hot-child A`", which then mints a child of the
    // passphrase-less seed. It names the disproved card and the missing
    // passphrase, and no longer offers `--first-hot-child`.
    let pw = "jf3-5-pw";
    let (card, id) = hot_card_with_passphrase(pw);
    let o = with_sibling(hot_cr(1, ""), &card).run_in(DEV);
    code(&o, 2);
    let e = err(&o);
    assert!(e.contains("seed A's hot-child history is missing"), "{e}");
    assert!(e.contains(&format!("set {id}'s child entry A/24/")), "{e}");
    assert!(e.contains("is not seed 1's child"), "{e}");
    assert!(
        e.contains("its passphrase is missing: give it with `--passphrase 1=-`"),
        "{e}"
    );
    assert!(!e.contains("pass `--first-hot-child A`"), "{e}");
    assert!(!all(&o).contains(pw), "the passphrase is echoed");
    // A wrong passphrase: named as wrong.
    let o = with_sibling(hot_cr(1, "jf3-5-other"), &card)
        .run_in(&format!("jf3-5-other\njf3-5-other\njf3-5-other\n{DEV}"));
    code(&o, 2);
    assert!(
        err(&o).contains("the passphrase given for it is wrong"),
        "{}",
        err(&o)
    );
}

#[test]
fn jf3_5_first_hot_child_beside_disproved_card_warned() {
    // `--first-hot-child A` beside a given card that names a child of A
    // this seed does not derive, the card accepted by
    // `--accept-disproved-card` (errata E113; without it the run is
    // refused, `fr7_disproved`), exits 0 with a warning on stderr; the
    // sibling is not called seed A's history, and the passphrase line says
    // the child has none.
    let pw = "jf3-5-pw";
    let (card, id) = hot_card_with_passphrase(pw);
    let o = with_sibling(hot_cr(1, ""), &card)
        .with(&["--first-hot-child", "A", "--accept-disproved-card", &id])
        .run_in(DEV);
    code(&o, 0);
    let e = err(&o);
    assert!(
        e.contains(&format!(
            "`--first-hot-child A` with `--accept-disproved-card {id}`: set {id}'s child entry A/24/"
        )) && e.contains("is not seed 1's child"),
        "{e}"
    );
    lacks(&o, &format!("set {id} given as seed A's hot-child history"));
    has(&o, &format!("set {id} given on other origin paths"));
    // Spec PR 49 (6): the §5c tail, no "stop" (a rerun gives the guarded
    // child).
    has(
        &o,
        "this child is derived from seed A with no passphrase: if seed A has one, anyone holding seed A's words or plate can derive this child without it: rerun with `--passphrase` for the child of seed A with its passphrase, a child the passphrase guards; the same seed with a passphrase gives another child",
    );
    lacks(&o, "stop and give it");
    lacks(&o, "this child is derived from seed A with its passphrase");
    // With the passphrase the card is the history, and the line is the
    // spec's.
    let o = with_sibling(hot_cr(1, pw), &card).run_in(&format!("{pw}\n{pw}\n{pw}\n{DEV}"));
    code(&o, 0);
    has(&o, &format!("set {id} given as seed A's hot-child history"));
    has(
        &o,
        "this child is derived from seed A with its passphrase: the same seed with another passphrase gives another child",
    );
}

#[test]
fn jf3_5_hot_on_card_not_given_named() {
    // J6 N4: `--hot-on` naming a card not given got the missing-history
    // text; its own refusal comes first.
    let o = hot_cr(1, "")
        .with(&["--hot-on", "0123456789abcdef"])
        .run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "`--hot-on 0123456789abcdef` names a card that is not given: give set 0123456789abcdef as `--sibling` or `--bundle-card` too",
    );
    lacks(&o, "history is missing");
}

// ---- R3-7: a `0x00` ms1 plate read in the wrong wordlist --------------------

/// An owner-heir card whose seat @0 is seed A's entropy read as Spanish
/// words (a pre-0.3.0 ms-cli `0x00` plate may hold any language: spec
/// §1a, §9 Q20), minted from records (with or without fingerprints).
fn spanish_card(fingerprints: bool) -> (c13::Cr, Vec<String>, String) {
    let es = c13::seed_in(0, c13::TAG, 32, mr_codec::seeds::SeedLanguage::Spanish, "");
    let mut c = c13::Cr::preset("owner-heir");
    if !fingerprints {
        c = c.with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ]);
    }
    let p0 = c.path(0);
    let rec = c13::record_of(&es, &p0, mr_codec::Network::Testnet);
    c.record_over.insert(0, rec.clone());
    let o = c.run();
    code(&o, 0);
    (c.clone(), c13::card_strings(&o), rec)
}

/// The language refusal (and warning) of errata E53 R3-7.
const SPANISH_HINT: &str = "seed 1 matches seat 0 when read as Spanish: rerun with `--seed-language 1=spanish --accept-seed-language 1`";

#[test]
fn jf3_7_wrong_language_plate_refused_in_read_verbs() {
    // J7 I-1: diagnosed as "a wrong seed or a wrong passphrase?". The
    // card's fingerprint identifies the list.
    let (c, card, _) = spanish_card(true);
    let s = ms1_of(&c.owners[0]);
    let r1 = format!("@1={}", c.record(1));
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let tip = tip_args();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    let mut runs: Vec<Vec<&str>> = vec![vec!["verify", "--seeds", &s, "--keys", &r1]];
    let mut m = vec!["member", "--epoch", "0", "--slot", "0"];
    m.extend_from_slice(&t);
    m.extend(["--seeds", &s, "--keys", &p1]);
    runs.push(m);
    let mut a = vec!["address", "--epoch", "0", "--slot", "0", "--index", "0"];
    a.extend_from_slice(&t);
    a.extend(["--seeds", &s, "--keys", &p1]);
    runs.push(a);
    let words = c.owners[0].words().expect("words");
    for r in runs {
        let mut rest = vec!["--network", "testnet"];
        rest.extend_from_slice(&r[1..]);
        let o = mr(&args(r[0], &card, &rest));
        assert_eq!(o.status.code(), Some(1), "{r:?}: {}", err(&o));
        has(&o, SPANISH_HINT);
        lacks(&o, "a wrong seed or a wrong passphrase");
        // Only the language's name: no word of the seed in either list.
        let first = words.split(' ').next().unwrap();
        assert!(!all(&o).contains(&format!(" {first} ")), "a word is echoed");
    }
    // Rerun as the refusal says: it passes.
    let o = mr(&args(
        "verify",
        &card,
        &[
            "--network",
            "testnet",
            "--seeds",
            &s,
            "--seed-language",
            "1=spanish",
            "--accept-seed-language",
            "1",
            "--keys",
            &r1,
        ],
    ));
    code(&o, 0);
}

#[test]
fn jf3_7_wrong_language_plate_export_seats_match() {
    // `export` warned nothing and exited 0 scanning a wallet that cannot
    // exist; it now warns with the same text and seats the match, as the
    // run with `--seed-language` does.
    let (c, card, _) = spanish_card(true);
    let s = ms1_of(&c.owners[0]);
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let tip = tip_args();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    let mut rest = vec!["--network", "testnet", "--no-child-discovery"];
    rest.extend_from_slice(&t);
    rest.extend(["--keys", &p1, "--seeds", &s]);
    let o = mr(&args("export", &card, &rest));
    code(&o, 0);
    assert!(err(&o).contains(SPANISH_HINT), "{}", err(&o));
    let mut flagged = rest.clone();
    flagged.extend([
        "--seed-language",
        "1=spanish",
        "--accept-seed-language",
        "1",
    ]);
    let f = mr(&args("export", &card, &flagged));
    code(&f, 0);
    assert_eq!(
        scan_objects(&out(&o)),
        scan_objects(&out(&f)),
        "the seated Spanish reading's descriptors"
    );
    assert!(!scan_objects(&out(&o)).is_empty());
    assert_eq!(
        c13::line_starting(&o, "rule: "),
        c13::line_starting(&f, "rule: ")
    );
    // `member --for-spend` warns and seats it too.
    let mut rest = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    rest.extend_from_slice(&t);
    rest.extend(["--seeds", &s, "--keys", &p1, "--for-spend"]);
    let o = mr(&args("member", &card, &rest));
    code(&o, 0);
    assert!(err(&o).contains(SPANISH_HINT), "{}", err(&o));
}

#[test]
fn jf3_7_no_search_when_language_named_or_words() {
    // With `--seed-language` named (english included), or the seed typed
    // as words, no other list is tried: the refusal is the wrong-seed one.
    let (c, card, _) = spanish_card(true);
    let s = ms1_of(&c.owners[0]);
    let r1 = format!("@1={}", c.record(1));
    let words = c.owners[0].words().expect("words");
    for given in [
        vec!["--seeds", &s, "--seed-language", "1=english"],
        vec!["--seeds", words.as_str()],
    ] {
        let mut rest = vec!["--network", "testnet"];
        rest.extend_from_slice(&given);
        rest.extend(["--keys", &r1]);
        let o = mr(&args("verify", &card, &rest));
        code(&o, 1);
        lacks(&o, "when read as Spanish");
    }
}

#[test]
fn jf3_7_no_fingerprints_card_plate_fp_hint() {
    // A card without fingerprints: the given record's origin fingerprint
    // is the known one (spec §1a L3161-3163).
    let (c, card, rec) = spanish_card(false);
    let s = ms1_of(&c.owners[0]);
    let r0 = format!("@0={rec}");
    let r1 = format!("@1={}", c.record(1));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &r0, &r1],
    ));
    code(&o, 1);
    has(&o, SPANISH_HINT);
}

// ---- Minors batch N1: seating and diagnosis (M-a .. M-j; review m1, m2, m6) --

/// A three-seat 2-of-3 card with one owner per seat (letters A, B, C).
fn multi_card() -> (c13::Cr, Vec<String>) {
    let c = c13::Cr::new(MULTI);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    (c, card)
}

/// The `member`/`address`/`verify` rest-arguments (after the card) for
/// `verb`, with the tip, `--epoch 0 --slot 0` and `--index 0` as it needs.
fn read_rest(verb: &str, tail: &[&str]) -> Vec<String> {
    let mut v = vec!["--network".to_owned(), "testnet".to_owned()];
    if verb != "verify" {
        v.extend(["--epoch", "0", "--slot", "0"].map(str::to_owned));
        v.extend(tip_args());
    }
    if verb == "address" {
        v.extend(["--index", "0"].map(str::to_owned));
    }
    v.extend(tail.iter().map(|s| (*s).to_owned()));
    v
}

/// `mr <verb> <card> <rest>`.
fn run_read(verb: &str, card: &[String], tail: &[&str]) -> std::process::Output {
    let rest = read_rest(verb, tail);
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    mr(&args(verb, card, &r))
}

#[test]
fn jf3_ma_read_verbs_name_every_missing_seat() {
    // J2 N4, J4 M6: a read verb named one missing seat per run (up to six
    // reruns for six seats); `export` already names all. Spec §5c: a seat
    // nothing fills is named; every one is.
    let (c, card) = multi_card();
    let s = ms1_of(&c.owners[0]);
    for verb in ["verify", "member", "address"] {
        let o = run_read(verb, &card, &["--seeds", &s]);
        code(&o, 2);
        has(&o, "seat @1, letter B: no seed and no plate given");
        has(&o, "seat @2 (letter C) is missing too");
    }
    // Four seats: the others are listed together.
    let c4 = c13::Cr::new("wsh(multi(2,@0,@1,@2,@3))");
    let o = c4.run();
    code(&o, 0);
    let card4 = c13::card_strings(&o);
    let s = ms1_of(&c4.owners[0]);
    let o = run_read("verify", &card4, &["--seeds", &s]);
    code(&o, 2);
    has(&o, "seats @2 (letter C) and @3 (letter D) are missing too");
}

#[test]
fn jf3_ma_one_missing_seat_text_unchanged() {
    // One missing seat: the text of old, without the kit sentence's
    // companions.
    let (c, card) = multi_card();
    let s = seeds_arg(&[&c.owners[0], &c.owners[1]]);
    let o = run_read("verify", &card, &["--seeds", &s]);
    code(&o, 2);
    has(
        &o,
        "seat @2, letter C: no seed and no plate given: give seat @2's seed with `--seeds` or its mk1 plate with `--keys`",
    );
    lacks(&o, "is missing too");
    lacks(&o, "are missing too");
}

/// The kit sentence of errata E53 M-b: a lost kit plate is held by the
/// other kits (spec §1a: a kit holds one mk1 plate for every other seat).
fn kit_copy(seat: u8) -> String {
    format!(
        "kits that do not hold seat @{seat}'s seed hold its mk1 plate; a set made without kits has an extra mk1 plate for seat @{seat}, stored with another seed's ms1 plate (§1a)"
    )
}

#[test]
fn jf3_mb_lost_kit_plate_names_other_kits() {
    // J3 N6: a heir missing a plate from the kit was not told the other
    // kits hold a copy.
    let fx = Fx::new(MULTI);
    let s = seeds(&fx, &[0]);
    let p1 = fx.plate(1);
    let o = run_read("verify", &fx.strings(), &["--seeds", &s, "--keys", &p1]);
    code(&o, 2);
    has(&o, "seat @2, letter C: no seed and no plate given");
    has(&o, &kit_copy(2));
    let tail = ["--for-spend", "--seeds", &s, "--keys", &p1];
    let o = run_read("member", &fx.strings(), &tail);
    code(&o, 2);
    has(&o, &kit_copy(2));
}

/// A new card with seat @1 at round 1 (typed `@1`), and its plates from
/// the first round (the same owners, round-0 paths, the new card's stub).
fn replaced_seat() -> (c13::Cr, Vec<String>, String) {
    let old = c13::Cr::preset("owner-heir");
    let mut new = c13::Cr::preset("owner-heir");
    new.rounds.insert(1, 1);
    let o = new.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let stale = plate_on(&card, &old, 1, Some(&old.record(1)[1..9]));
    (new, card, stale)
}

#[test]
fn jf3_mb_earlier_round_plate_named() {
    // J7 M-1: a plate of an earlier round of the seat was set aside
    // silently and the seat said "no seed and no plate given".
    let (c, card, stale) = replaced_seat();
    let s = ms1_of(&c.owners[0]);
    for verb in ["verify", "member", "address"] {
        let o = run_read(verb, &card, &["--seeds", &s, "--keys", &stale]);
        code(&o, 2);
        has(
            &o,
            "seat @1, letter B: no seed and no plate of this set given",
        );
        has(
            &o,
            "plate 1 is a plate of an earlier set: its path m/270028'/1'/1' is seat @1's in round 0, and this card's seat @1 is at round 1 (m/270028'/1'/33')",
        );
        has(&o, "give this set's plate");
        lacks(&o, "no seed and no plate given:");
    }
}

#[test]
fn jf3_mb_set_aside_printed_on_refusal() {
    // J7 M-1: `verify` printed the set-aside line only on success.
    let (c, card, stale) = replaced_seat();
    let s = ms1_of(&c.owners[0]);
    let o = run_read("verify", &card, &["--seeds", &s, "--keys", &stale]);
    code(&o, 2);
    let so = out(&o);
    assert!(
        so.contains("plate at m/270028'/1'/1': no seat of this card"),
        "{so}"
    );
}

#[test]
fn jf3_mb_stray_plate_is_not_a_pass() {
    // A plate of an earlier round never fills the seat: the run fails in
    // every read verb and in `member --for-spend`.
    let (c, card, stale) = replaced_seat();
    let s = ms1_of(&c.owners[0]);
    let o = run_read(
        "member",
        &card,
        &["--for-spend", "--seeds", &s, "--keys", &stale],
    );
    code(&o, 2);
    has(&o, "seat @1");
}

// ---- M-c: a record exported at another path --------------------------------

/// The owner-heir card, and seat 0's record for the seed's key at
/// `m/84'/1'/0'`, claiming seat 0's own origin (the device exported
/// another path: same depth and child number, so it passes the shape
/// check).
fn other_path_record() -> (c13::Cr, Vec<String>, String) {
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let seed = c.owners[0].seed().expect("seed");
    let own = c.path(0);
    let origin = own.trim_start_matches("m/");
    let rest: Vec<&str> = origin.split('/').skip(1).collect();
    let wrong = format!("m/84'/{}", rest.join("/"));
    let dp: bitcoin::bip32::DerivationPath = wrong.parse().expect("path");
    let xpub = seed.xpub_at(&dp, mr_codec::Network::Testnet).expect("xpub");
    let rec = format!("[{}/{origin}]{xpub}", seed.master_fingerprint());
    (c, card, rec)
}

#[test]
fn jf3_mc_record_other_path_blames_the_record() {
    // J4 M1: `verify` told the user to drop a right seed ("leave it out")
    // when the record was exported at another path (the seed, the card
    // and the record share one fingerprint).
    let (c, card, rec) = other_path_record();
    let s = seeds_arg(&[&c.owners[0], &c.owners[1]]);
    let r1 = c.record(1);
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &rec, &r1],
    ));
    code(&o, 1);
    let fp = c.owners[0].seed().unwrap().master_fingerprint();
    has(
        &o,
        &format!(
            "seat 0: seed 1 and record 1 have the same master fingerprint {fp} but give different keys: the record's key is not the key at seat @0's path m/270028'/1'/0' (another path, or another account), and could never sign there: export the key at m/270028'/1'/0' again"
        ),
    );
    lacks(&o, "leave it out");
    lacks(&o, "a wrong seed");
}

#[test]
fn jf3_mc_other_seed_keeps_old_text() {
    // A seed of the seat's letter whose fingerprint is none the card
    // declares (a stranger's seed, or the right one with a passphrase)
    // beside the seat's record is still "a wrong record, a wrong seed or
    // a wrong passphrase": the fingerprints differ.
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let s = seeds_arg(&[&other(0, "jf3-mc-stranger"), &c.owners[1]]);
    let (r0, r1) = (c.record(0), c.record(1));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s, "--keys", &r0, &r1],
    ));
    code(&o, 1);
    has(
        &o,
        "give different keys: a wrong record, a wrong seed or a wrong passphrase",
    );
    lacks(&o, "have the same master fingerprint");
}

// ---- M-d: a seat map that is wrong -----------------------------------------

#[test]
fn jf3_md_member_address_seat_map_wrong() {
    // J4 M2: `verify` said "re-engrave the card" for a seed whose seat the
    // card gives another letter; `member` and `address` called the same
    // right seed "wrong" (the seat is filled by nothing the seed can be
    // compared with but the device record that confirms it).
    let mut c = c13::Cr::preset("owner-heir").with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ]);
    c.letter_over.insert(1, 'E');
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let p0 = plate_on(&card, &c, 0, None);
    let r1 = c.record(1);
    let s = ms1_of(&c.owners[1]);
    for verb in ["verify", "member", "address"] {
        let o = run_read(verb, &card, &["--seeds", &s, "--keys", &p0, &r1]);
        code(&o, 1);
        has(
            &o,
            "the card's seat map is wrong for this seat; re-engrave the card before any deposit",
        );
        lacks(&o, "a wrong seed");
    }
}

// ---- M-e, M-f: a plate that is no seat's key -------------------------------

/// A plate of a stranger's key at seat `i`'s path of the keyed `upgrade`
/// card, with the card's stub (with its own fingerprint, or none).
fn foreign_plate(u: &m13b_common::Up, card: &[String], i: u8, fp: bool) -> String {
    let cd = mr_codec::chunked::decode_strings(card, mr_codec::Network::Testnet).expect("card");
    let stub = mr_codec::plates::card_stub(cd.descriptor()).expect("stub");
    let s = mr_codec::corpus_m10a::SeedSpec::tag(u.seed(i).letter(), "jf3-foreign")
        .seed()
        .expect("seed");
    let xpub = s
        .xpub_at(&u.path(i), mr_codec::Network::Testnet)
        .expect("xpub");
    let kc = mk_codec::KeyCard::new(
        vec![stub],
        fp.then(|| s.master_fingerprint()),
        u.path(i),
        xpub,
    );
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

#[test]
fn jf3_me_keyed_card_foreign_plate_refused() {
    // J5 M-1: on a card that keys its seats and shares one origin path, a
    // foreign plate at that path was "no seat of this card" and `verify`
    // passed (the keyless twin fails). Spec §4: every other verb finds
    // that a plate that satisfies no slot fails the rule.
    let (u, card, _) = keyed_upgrade(true);
    let mine = up_plate(&u, &card, 0);
    let foreign = foreign_plate(&u, &card, 0, true);
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &mine, &foreign],
    ));
    code(&o, 1);
    has(
        &o,
        "plate 2 at m/48'/1'/0'/2': not the key of any seat there (the card carries the keys of seats @0 and @1 for this path)",
    );
    lacks(&o, "verify: passed");
    lacks(&o, "--try-seatings");
    // `address` and `member` refuse it too.
    let s = ms1_of(&u.owners[0]);
    for verb in ["member", "address"] {
        let o = run_read(verb, &card, &["--seeds", &s, "--keys", &mine, &foreign]);
        code(&o, 1);
        has(&o, "not the key of any seat there");
    }
    // The card's own plates still pass.
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &mine],
    ));
    code(&o, 0);
}

#[test]
fn jf3_mf_foreign_fingerprint_named() {
    // J5 M-2: a plate whose fingerprint no seat at its path declares was
    // "surplus plate; `mr export --try-seatings` tries every seating".
    let (u, card, _) = keyed_upgrade(true);
    let mine = up_plate(&u, &card, 0);
    let foreign = foreign_plate(&u, &card, 0, true);
    let ffp = {
        let s = mr_codec::corpus_m10a::SeedSpec::tag(u.seed(0).letter(), "jf3-foreign")
            .seed()
            .unwrap();
        s.master_fingerprint()
    };
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &mine, &foreign],
    ));
    code(&o, 1);
    has(
        &o,
        &format!("plate 2 carries fingerprint {ffp}, which no seat at m/48'/1'/0'/2' declares"),
    );
    lacks(&o, "surplus plate");
}

#[test]
fn jf3_mf_wrong_fingerprint_plate_names_both() {
    // J1 N4: the plate of a seat with a mistyped fingerprint was "surplus
    // plate; `mr export --try-seatings`". Name the plate's and the
    // declared fingerprint; `--try-seatings` seats nothing here (the seat
    // is decided by its fingerprint).
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let fp = c.record(0)[1..9].to_owned();
    let bad = mistyped(&fp);
    let p0 = plate_on(&card, &c, 0, Some(&bad));
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &p0, &p1],
    ));
    code(&o, 1);
    // Spec §4 *Foreign plates* (journeys r7 R7-1, R7-2; spec fold "Seat
    // advice simplified", review r275 I-2): the likely causes, the key's
    // seat check at the seat beside the run's other seats' keys, as data,
    // and the seat-key pointer; no re-mint, no comparison of its own.
    let x: bitcoin::bip32::Xpub = c.record(0).split(']').nth(1).unwrap().parse().unwrap();
    let x1: bitcoin::bip32::Xpub = c.record(1).split(']').nth(1).unwrap().parse().unwrap();
    let id = mr_codec::chunked::decode_strings(&card, mr_codec::Network::Testnet)
        .expect("card")
        .set_id()
        .to_hex();
    has(
        &o,
        &format!(
            "plate 1 at seat @0's path m/270028'/1'/0' carries fingerprint {bad}, but the card declares {fp} for seat @0: most likely another wallet's plate, or the seat's seed exported without its passphrase; its seat check at seat @0 is {}; {POINTER}",
            sc_at(&id, 0, &[x, x1])
        ),
    );
    lacks(&o, "surplus plate");
    lacks(&o, "--try-seatings");
    lacks(&o, "ask the holder");
}

// ---- M-g: a key bound to the wrong seat ------------------------------------

#[test]
fn jf3_mg_create_swapped_keys_name_every_seat() {
    // J1 N6: two keys swapped between two seats named only the first seat.
    // Spec fold "Seat advice simplified" (§4, ruled "Simplify first"): each
    // off-path key's line names the key and the two paths, and the refusal
    // ends with the seat-key pointer, with no rebind and no export.
    let mut c = c13::Cr::preset("owner-heir");
    let (r0, r1) = (c.record(0), c.record(1));
    c.record_over.insert(0, r1);
    c.record_over.insert(1, r0);
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains(&format!("seat @0: record 1 is at m/270028'/1'/1', not at this seat's path m/270028'/1'/0'; seat @1: record 2 is at m/270028'/1'/0', not at this seat's path m/270028'/1'/1'; {POINTER}")),
        "{e}"
    );
    assert!(!e.contains("bind it"), "{e}");
    assert!(!e.contains("export the key at"), "{e}");
    assert!(!e.contains("out of order"), "{e}");
}

#[test]
fn jf3_mg_create_round_zero_key_named() {
    // A key exported at the round-0 path for a seat now at round 1.
    let old = c13::Cr::preset("owner-heir");
    let mut c = c13::Cr::preset("owner-heir");
    c.rounds.insert(1, 1);
    c.key_path.insert(1, old.path(1));
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("a round-0 key: typed @1 is at round 1, whose path is m/270028'/1'/33'"),
        "{e}"
    );
}

#[test]
fn jf3_mg_verify_swapped_bindings_name_every_seat() {
    // J1 N6, `verify`: the same, in the stored numbering.
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let b0 = format!("@0={}", c.record(1));
    let b1 = format!("@1={}", c.record(0));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &b0, &b1],
    ));
    code(&o, 2);
    has(
        &o,
        "`@0=`: record 1 is at m/270028'/1'/1', not at seat @0's path m/270028'/1'/0'",
    );
    has(&o, "it is seat @1's path: bind it `@1=`");
    has(
        &o,
        "`@1=`: record 2 is at m/270028'/1'/0', not at seat @1's path m/270028'/1'/1'",
    );
    has(&o, "it is seat @0's path: bind it `@0=`");
}

// ---- M-h: a wrong seed beside a plate in --for-spend -----------------------

#[test]
fn jf3_mh_for_spend_wrong_seed_beside_plate() {
    // J4 M5: "the plate fills the seat" and a cryptic "the seed's seating
    // is @1=seed 1"; the manual promises that the seed "signs nothing
    // here; a wrong seed or passphrase?".
    let fx = Fx::new(OH).no_fingerprints();
    let wrong = seeds_arg(&[&other(0, "jf3-mh-wrong")]);
    let p0 = fx.plate(0);
    let p1 = fx.plate(1);
    let o = run_read(
        "member",
        &fx.strings(),
        &["--for-spend", "--seeds", &wrong, "--keys", &p0, &p1],
    );
    has(
        &o,
        "seed 1 and plate 1 give different keys: the plate fills the seat; seed 1 signs nothing here: a wrong seed or a wrong passphrase?",
    );
    // The spec's stem (§5c L6506-6509) stays.
    has(&o, "seat 0: the seed's seating is `@0=seed 1`");
}

// ---- M-i: create's typed-letter check on a card without fingerprints -------

#[test]
fn jf3_mi_no_fingerprints_check_names_record() {
    // J4 M3: the check `create` prints (`--seeds \"THEIR_SEED\" --keys
    // THEIR_KIT_PLATES`) can never pass on a card without fingerprints:
    // the kit lacks its own seat's plate, and only the device record
    // confirms it.
    let c = c13::Cr::preset("owner-heir").with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ]);
    let o = c.run();
    code(&o, 0);
    let so = out(&o).replace("\r\n", "\n");
    assert!(
        so.contains("--seeds - --keys THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\" THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED) at their kit before the first deposit"),
        "{so}"
    );
    assert!(!so.contains("--keys THEIR_KIT_PLATES`"), "{so}");
    // A card with fingerprints keeps its check (the seed fills its seat by
    // fingerprint), with no record; alice's kit holds every seed and so no
    // plate, and the check gives no `--keys` (review JF8-C r1 I-1).
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    assert!(
        !out(&o).contains("not checked against a seed")
            || out(&o).contains(
                "--seeds - THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED) at their kit"
            )
    );
    assert!(!out(&o).contains("THEIR_DEVICE_RECORD"));
}

// ---- M-j: a passphrase co-signer's remedies --------------------------------

/// The owner-heir card whose seat @1 is minted with a passphrase.
fn passphrase_card() -> (c13::Cr, Vec<String>) {
    let mut c = c13::Cr::preset("owner-heir");
    c.owners[1] = mr_codec::corpus_m10a::SeedSpec::with_passphrase(1, c13::TAG, "jf3-mj-pw");
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    (c, card)
}

/// The ready `mk encode` line for seat @1 of [`passphrase_card`].
fn mint_line(c: &c13::Cr, card: &[String]) -> String {
    let cd = mr_codec::chunked::decode_strings(card, mr_codec::Network::Testnet).expect("card");
    let stub = mr_codec::plates::stub_hex(&mr_codec::plates::card_stub(cd.descriptor()).unwrap());
    let rec = c.record(1);
    let fp = &rec[1..9];
    let xpub = rec.split(']').nth(1).unwrap();
    format!(
        "`mk encode --xpub {xpub} --origin-fingerprint {fp} --origin-path \"m/270028'/1'/1'\" --policy-id-stub {stub}`"
    )
}

#[test]
fn jf3_mj_passphrase_cosigner_remedy_mints_plate() {
    // J4 M8: the remedy pointed at the seat's own plate, which the kit
    // does not hold, and at `mk encode` without a stub (which fails).
    let (c, card) = passphrase_card();
    let s = ms1_of(&c.owners[1]);
    let p0 = plate_on(&card, &c, 0, Some(&c.record(0)[1..9]));
    let r1 = c.record(1);
    let o = run_read("member", &card, &["--seeds", &s, "--keys", &p0, &r1]);
    code(&o, 1);
    has(&o, &kit_copy(1));
    has(&o, &mint_line(&c, &card));
}

#[test]
fn jf3_mj_record_not_a_key_remedy_mints_plate() {
    // J4 M8: `--for-spend` refuses the device record; its remedy was
    // `mk encode` without the stub.
    let (c, card) = passphrase_card();
    let p0 = plate_on(&card, &c, 0, Some(&c.record(0)[1..9]));
    let r1 = c.record(1);
    let o = run_read("member", &card, &["--for-spend", "--keys", &p0, &r1]);
    code(&o, 2);
    has(
        &o,
        "give the seat's mk1 plate (`mk encode` mints it from the record, once its seat check matches the seat holder's: a plate minted from a record is only filled, and nothing on this card ties its key to this wallet)",
    );
    has(&o, &mint_line(&c, &card));
}

// ---- review m1: member/address given a record with a mistyped fingerprint --

#[test]
fn jf3_m1_member_address_mistyped_record_fp() {
    // Review m1: the card declares the record's mistyped fingerprint; the
    // right seed beside the record is called "a wrong seed or a wrong
    // passphrase?" instead of R3-2's text (`verify` names the mistyped
    // fingerprint).
    let (c, card, bad, fp) = badfp_card();
    let s = ms1_of(&c.owners[0]);
    let b0 = format!("@0={}", c.record(0));
    let b1 = format!("@1={}", c.record(1));
    for verb in ["member", "address"] {
        let o = run_read(verb, &card, &["--seeds", &s, "--keys", &b0, &b1]);
        code(&o, 1);
        has(&o, &mistyped_text(0, 1, &fp, &bad));
        lacks(&o, "a wrong seed or a wrong passphrase");
    }
    // A stranger's seed with that letter is still "wrong".
    let stranger = seeds_arg(&[&other(0, "jf3-m1-stranger")]);
    let o = run_read("member", &card, &["--seeds", &stranger, "--keys", &b0, &b1]);
    code(&o, 1);
    lacks(&o, "was mistyped");
}

// ---- review m2: the disputed seat's descriptors carry the seed's fingerprint

#[test]
fn jf3_m2_disputed_seat_descriptors_use_seed_fingerprint() {
    // Review m2: at recovery the disputed seat's descriptors carried the
    // fingerprint the seed disproved, so the seed's device could not sign
    // the PSBT. The recovery verbs use the seed's own fingerprint (the
    // labelled-candidate rule of errata E52 R2-20), warn, and keep the
    // seat fingerprint-disputed (its policy is display-only).
    let (c, card, bad, fp) = badfp_card();
    let s = ms1_of(&c.owners[0]);
    let p0 = plate_on(&card, &c, 0, Some(&bad));
    let p1 = plate_on(&card, &c, 1, Some(&c.record(1)[1..9]));
    let tip = tip_args();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    let mut rest = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    rest.extend_from_slice(&t);
    rest.extend(["--seeds", &s, "--keys", &p0, &p1, "--for-spend"]);
    let o = mr(&args("member", &card, &rest));
    code(&o, 0);
    let so = out(&o);
    assert!(so.contains(&format!("[{fp}/")), "{so}");
    assert!(!so.contains(&format!("[{bad}/")), "{so}");
    assert!(
        err(&o).contains(&format!(
            "{fp} (the seed's) is used in the descriptors, not {bad}, and the seat is fingerprint-disputed"
        )),
        "{}",
        err(&o)
    );
    has(
        &o,
        "seat 0 is fingerprint-disputed: the policy is offered for display only",
    );
    // `export` too.
    let mut rest = vec!["--network", "testnet", "--no-child-discovery"];
    rest.extend_from_slice(&t);
    rest.extend(["--seeds", &s, "--keys", &p0, &p1]);
    let o = mr(&args("export", &card, &rest));
    code(&o, 0);
    let so = out(&o);
    assert!(so.contains(&format!("[{fp}/")), "{so}");
    assert!(!so.contains(&format!("[{bad}/")), "{so}");
}

// ---- review m6: every matching wordlist is named ---------------------------

#[test]
fn jf3_m6_every_matching_wordlist_named() {
    // Review m6: when two lists match (a 2^-32 event, built here), the
    // read verbs named only the first. Seat @0 is entropy A read as
    // Spanish and seat @1 the same entropy read as Portuguese.
    let es = c13::seed_in(0, c13::TAG, 32, mr_codec::seeds::SeedLanguage::Spanish, "");
    let pt = c13::seed_in(
        0,
        c13::TAG,
        32,
        mr_codec::seeds::SeedLanguage::Portuguese,
        "",
    );
    let mut c = c13::Cr::preset("owner-heir");
    c.record_over.insert(
        0,
        c13::record_of(&es, &c.path(0), mr_codec::Network::Testnet),
    );
    c.record_over.insert(
        1,
        c13::record_of(&pt, &c.path(1), mr_codec::Network::Testnet),
    );
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let s = ms1_of(&mr_codec::corpus_m10a::SeedSpec::tag(0, c13::TAG));
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--seeds", &s],
    ));
    code(&o, 1);
    has(&o, SPANISH_HINT);
    has(
        &o,
        "it also matches: seed 1 matches seat 1 when read as Portuguese: rerun with `--seed-language 1=portuguese --accept-seed-language 1`; name the list the plate was made in",
    );
}

// ---- Minors batch N2: input parsing and messages (M-k .. M-n) ---------------

/// The words of a test seed (public test data).
fn words_of(spec: &mr_codec::corpus_m10a::SeedSpec) -> String {
    spec.words().expect("words").to_string()
}

#[test]
fn jf3_mk_shell_split_seed_words_say_quote_each_seed() {
    // J2 N2, J7 M-4: a seed's words typed unquoted reach `mr` as one
    // argument each, and were diagnosed as "joined by commas". The argv
    // origin tells them apart: separate command-line words are the shell's.
    let fx = Fx::new(OH);
    let phrase = words_of(&fx.owners[0]);
    let words: Vec<&str> = phrase.split(' ').collect();
    assert!(words.len() >= 12, "{}", words.len());
    let mut rest = vec!["--network", "testnet", "--seeds"];
    rest.extend(words.iter().copied());
    // Errata E92: seeds on the command line are refused, however split.
    let o = crate::seeds_stdin::run_raw(&args("verify", &fx.strings(), &rest), "");
    code(&o, 8);
    has(
        &o,
        "type the seeds at their prompt, never on the command line: give `--seeds -`",
    );
    lacks(&o, "joined by commas");
    // Names positions only, no word (errata E47).
    for w in &words {
        assert!(!err(&o).split_whitespace().any(|t| t == *w), "{w}");
    }
}

#[test]
fn jf3_mk_comma_joined_words_keep_the_comma_text() {
    // R2-9's case stays: words joined by commas in ONE argument.
    let fx = Fx::new(OH);
    let phrase = words_of(&fx.owners[0]);
    let joined = phrase.replace(' ', ",");
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &joined],
    ));
    code(&o, 2);
    has(&o, "these look like one seed's words joined by commas");
    lacks(&o, "shell split");
    lacks(&o, "quote each seed's words as one value");
}

#[test]
fn jf3_mk_quoted_seeds_still_split_at_commas() {
    // Splitting at commas moved from clap to `mr`: `--seeds "A,B"` and
    // `--seeds A B` are the same two seeds, with ms1 plates and with words.
    let fx = Fx::new(OH);
    let (a, b) = (words_of(&fx.owners[0]), words_of(&fx.owners[1]));
    let joined = format!("{a},{b}");
    let one = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &joined],
    ));
    let two = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &a, &b],
    ));
    code(&one, 0);
    code(&two, 0);
    assert_eq!(out(&one), out(&two));
    let (ma, mb) = (fx.ms1(0), fx.ms1(1));
    let plates = format!("{ma},{mb}");
    code(
        &mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--seeds", &plates],
        )),
        0,
    );
}

#[test]
fn jf3_mk_printed_seed_placeholders_are_quoted() {
    // J2 N2: the printed `--seeds \"SEED_C,SEED_I\"` invites unquoted words; a
    // placeholder after `--seeds` is printed double-quoted, in every line
    // `create` prints for pasting.
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    let text = all(&o);
    let mut seen = 0;
    for part in text.split("--seeds ").skip(1) {
        seen += 1;
        assert!(
            part.starts_with('-'),
            "a --seeds value on the command line: {:?}",
            part.chars().take(40).collect::<String>()
        );
    }
    assert!(seen > 0, "{text}");
    has(&o, "--seeds -");
}

#[test]
fn jf3_ml_seed_words_and_ms1_under_keys_named() {
    // J7 M-5: seed material under `--keys` is named by its kind, never
    // echoed, with the flag it belongs to.
    let fx = Fx::new(OH);
    let phrase = words_of(&fx.owners[0]);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys", &phrase],
    ));
    code(&o, 2);
    has(&o, "looks like seed words (");
    has(&o, "seeds go in `--seeds`");
    lacks(&o, "neither an mk1 plate");
    for w in phrase.split(' ') {
        assert!(!err(&o).split_whitespace().any(|t| t == w), "{w}");
    }
    let ms1 = fx.ms1(0);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys", &ms1],
    ));
    code(&o, 2);
    has(&o, "looks like an ms1 string (not echoed)");
    has(&o, "seeds go in `--seeds`");
    assert!(!err(&o).contains(&ms1));
}

#[test]
fn jf3_ml_plate_and_record_under_seeds_named() {
    let fx = Fx::new(OH);
    let p = fx.plate(1);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &p],
    ));
    code(&o, 2);
    has(&o, "seed 1: this value is an mk1 plate");
    has(&o, "keys go in `--keys`");
    lacks(&o, "not a valid BIP-39 phrase");
    let r = fx.record(1);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &r],
    ));
    code(&o, 2);
    has(
        &o,
        "seed 1: this value is a `[fingerprint/path]xpub` record",
    );
    has(&o, "keys go in `--keys`");
    lacks(&o, "not a valid BIP-39 phrase");
}

/// `verify` of the OH card with `keys`.
fn verify_with(keys: &[&str]) -> std::process::Output {
    let fx = Fx::new(OH);
    let mut rest = vec!["--network", "testnet", "--keys"];
    rest.extend_from_slice(keys);
    mr(&args("verify", &fx.strings(), &rest))
}

#[test]
fn jf3_mm_added_or_missing_character_is_a_checksum_refusal() {
    // J1 N7: a character added to an mk1 string gave mk-codec's raw
    // "invalid data-part length" where a deleted one gave the good text.
    // A data part of 94 characters is in the gap between the regular and
    // the long code; one of 109 is past the long code.
    for n in [94usize, 109, 5] {
        let s = format!("mk1{}", "q".repeat(n));
        let o = verify_with(&[&s]);
        code(&o, 2);
        has(&o, "key 1, string 1 of 1: the mk1 checksum does not verify");
        has(&o, "cannot be corrected");
        lacks(&o, "invalid data-part length");
    }
}

#[test]
fn jf3_mm_mistyped_group_gets_the_unbroken_character_text() {
    // Review JF3-importants-r1 n1: a display group mistyped with a
    // character outside the mk1 alphabet (`b`, `i`, `o`, `1`) ended the
    // string, and the key was "neither an mk1 plate nor a record"; the
    // same mistype in an unbroken plate gives a character error.
    let fx = Fx::new(OH);
    let plate = fx.plate(1);
    let first = plate.split(' ').next().expect("string").to_owned();
    for bad in ['b', 'i', 'o'] {
        let mut chars: Vec<char> = first.chars().collect();
        chars[20] = bad;
        let unbroken: String = chars.iter().collect();
        let mut typed = group(&unbroken, ' ');
        // The rest of the plate as typed.
        for s in plate.split(' ').skip(1) {
            typed.push(' ');
            typed.push_str(&group(s, ' '));
        }
        let mut want_keys = vec![unbroken];
        want_keys.extend(plate.split(' ').skip(1).map(str::to_owned));
        let want = verify_with(&[&want_keys.join(" ")]);
        let got = verify_with(&[&typed]);
        code(&got, 2);
        lacks(&got, "neither an mk1 plate");
        assert_eq!(err(&got), err(&want), "{bad}");
    }
}

/// Two distinct chunked cards (≥ 2 strings each).
fn two_chunked_cards() -> (Vec<String>, Vec<String>) {
    let a = Fx::new(THREE_OF_FIVE_HEIRS).strings();
    let b = Fx::new(&THREE_OF_FIVE_HEIRS.replace("after(1260000)", "after(1260001)")).strings();
    assert!(a.len() >= 2 && b.len() >= 2);
    (a, b)
}

/// The id as the engraving shows it: the string's first eight characters.
fn begins(s: &str) -> &str {
    &s[..9]
}

#[test]
fn jf3_mn_set_mismatch_names_strings_and_engraved_ids() {
    // J7 M-2: "chunk 1 belongs to chunk set b495c, but chunk 0 to set
    // 815d5" numbered the arguments as chunk indexes and quoted a hex id
    // that is not on the engraving. Strings are named by position, the set
    // by how its strings begin.
    let (a, b) = two_chunked_cards();
    let o = mr(&[
        "decode",
        "--network",
        "testnet",
        b[1].as_str(),
        a[0].as_str(),
    ]);
    code(&o, 2);
    has(
        &o,
        &format!(
            "string 1 (strings count from 0, as in `mr repair`) is of the chunk set that begins `{}`, but string 0 of the set that begins `{}`: these strings are not one card",
            begins(&a[0]),
            begins(&b[1])
        ),
    );
    lacks(&o, "belongs to chunk set");
    // `repair` counts arguments the same way.
    let o = mr(&[
        "repair",
        "--network",
        "testnet",
        a[0].as_str(),
        a[1].as_str(),
        b[1].as_str(),
    ]);
    // `repair` ends 2 on a refusal.
    code(&o, 2);
    has(
        &o,
        &format!(
            "string 2 (strings count from 0) is of the chunk set that begins `{}`, but string 0 of the set that begins `{}`",
            begins(&b[1]),
            begins(&a[0])
        ),
    );
}

#[test]
fn jf3_mn_count_mismatch_names_strings() {
    use mr_codec::Error;
    let e = Error::ChunkCountMismatch {
        first_index: 0,
        index: 2,
        expected: 4,
        got: 5,
    };
    assert_eq!(
        e.to_string(),
        "string 2 (strings count from 0, as in `mr repair`) says the card has 5 chunks, but string 0 says 4"
    );
}

#[test]
fn jf3_mn_duplicate_chunk_names_the_missing_one() {
    // J7 M-2: `decode A1 A1` said only "chunk index 1 appears twice".
    let (a, _) = two_chunked_cards();
    let o = mr(&[
        "decode",
        "--network",
        "testnet",
        a[1].as_str(),
        a[1].as_str(),
    ]);
    code(&o, 2);
    has(
        &o,
        "chunk 1 is given twice and chunk 0 not at all: give all 2 chunks of the card, each once",
    );
    lacks(&o, "appears twice in the set");
}

// ---- Minors batch N2: policy and recipe output (M-o .. M-t) -----------------

/// `member --as policy` of `fx` at (0, `slot`), the seed of seat 0 and the
/// plate of seat 1.
fn policy_run(fx: &Fx, slot: &str) -> std::process::Output {
    let (s, p1) = (fx.ms1(0), fx.plate(1));
    // Errata E57: seat @1's plate alone fills it: its kit-note value.
    let v1 = fx.seat_check(1);
    let mut rest = vec!["--network", "testnet", "--epoch", "0", "--slot", slot];
    let tip = tip_args();
    rest.extend(tip.iter().map(String::as_str));
    rest.extend([
        "--seeds",
        &s,
        "--keys",
        &p1,
        "--as",
        "policy",
        "--seat-check",
        &v1,
    ]);
    mr(&args("member", &fx.strings(), &rest))
}

#[test]
fn jf3_mo_taproot_policy_prints_the_seat_map() {
    // J1 N5, J4 M4: BIP 388 numbers a policy's key placeholders by first
    // appearance, and the `tr()` internal key comes first (spec §7a): the
    // card's seat @0 is the policy's `@1`. A signer shows "Key @n" by the
    // policy's number, so a co-signer checking the seat's number checks
    // the wrong key. The map is printed.
    let fx = Fx::new(c13::LIANA);
    let o = policy_run(&fx, "0");
    code(&o, 0);
    has(&o, "policy key @0 = UNSPENDABLE(liana), the internal key");
    has(
        &o,
        "policy key @1 = seat @0 (your seed); a signer shows it as Key @1",
    );
    has(&o, "policy key @2 = seat @1; a signer shows it as Key @2");
    // The stdout lines the map explains are unchanged.
    has(&o, "policy key @2: [");
}

#[test]
fn jf3_mo_wsh_policy_map_is_identity() {
    // On a `wsh()` member that keeps every seat the numbers agree, and the
    // map says so rather than leaving the reader to compare.
    let fx = Fx::new(OH);
    let o = policy_run(&fx, "0");
    code(&o, 0);
    has(
        &o,
        "policy key @0 = seat @0 (your seed); a signer shows it as Key @0",
    );
    has(&o, "policy key @1 = seat @1; a signer shows it as Key @1");
}

#[test]
fn jf3_mp_recipe_rerun_line_prints_the_given_keys_quoted() {
    // J3 N3: the rerun lines of the recipe's steps (1) and (4) read
    // `--keys MK1_PLATES --seeds SEEDS`, unquoted, even after `--keys-file`.
    // The keys as given (public) are printed double-quoted, a file as
    // KEYS_FILE, the seeds as quoted placeholders.
    let fx = Fx::new(OH);
    let (s, p1) = (fx.ms1(0), fx.plate(1));
    let o = for_spend(&fx, &["--seeds", &s, "--keys", &p1]);
    code(&o, 0);
    let e = err(&o).replace("\r\n", "\n");
    let tail = format!("--keys \"{p1}\" --seeds -");
    assert!(
        e.contains(&format!(
            "--for-spend --as descriptor --height 1000000 --time 1900000000 {tail} > import.json` (at its seeds prompt, GIVEN_SEED_1)"
        )),
        "{e}"
    );
    assert!(
        e.contains(&format!(
            "--as policy --height 1000000 --time 1900000000 {tail}` (at its seeds prompt, GIVEN_SEED_1)"
        )),
        "{e}"
    );
    assert!(!e.contains("MK1_PLATES"), "{e}");
    assert!(!e.contains("--seeds SEEDS"), "{e}");
    // A keys file is named as a placeholder, and two seeds are two
    // placeholders inside one value.
    let file = scratch("jf3_mp_keys.txt", &format!("@1={p1}\n"));
    let both = format!("{s},{}", fx.ms1(1));
    let o = for_spend(&fx, &["--seeds", &both, "--keys-file", &file]);
    code(&o, 0);
    let e = err(&o).replace("\r\n", "\n");
    assert!(
        e.contains("--keys-file KEYS_FILE --seeds - > import.json` (at its seeds prompt, GIVEN_SEED_1,GIVEN_SEED_2)"),
        "{e}"
    );
    assert!(!e.contains(&file), "{e}");
}

#[test]
fn jf3_mq_step_1_says_how_to_import_several_members() {
    // J3 N5: "import every member to be swept in one call", but no command
    // prints more than one member. Say how the entries join.
    let fx = Fx::new(OH);
    let (s, p1) = (fx.ms1(0), fx.plate(1));
    let o = for_spend(&fx, &["--seeds", &s, "--keys", &p1]);
    code(&o, 0);
    has(&o, "import every member to be swept in one call");
    has(
        &o,
        "each run of the command below prints one member's two descriptors as a JSON array",
    );
    has(
        &o,
        "join their entries into one array, one `[` and one `]` around all of them, before the call",
    );
}

#[test]
fn jf3_ms_tip_source_is_named() {
    // J3 N4: nothing said where --height and --time come from.
    for verb in ["create", "upgrade", "member", "export"] {
        let o = mr(&[verb, "--help"]);
        code(&o, 0);
        let h = out(&o).replace("\r\n", "\n");
        let flat = h.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("`blocks` in your node's `bitcoin-cli getblockchaininfo`"),
            "{verb}: {flat}"
        );
        assert!(
            flat.contains("`mediantime` in your node's `bitcoin-cli getblockchaininfo`"),
            "{verb}: {flat}"
        );
    }
    // The refusals that ask for the tip say it too.
    let fx = Fx::new(c13::LIANA);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let o = mr(&args(
        "export",
        &fx.strings(),
        &["--network", "testnet", "--keys", &p0, &p1],
    ));
    code(&o, 2);
    has(
        &o,
        "`blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`",
    );
}

#[test]
fn jf3_mt_kit_note_lists_the_inputs_to_remint_a_lost_card() {
    // J7 M-6: `create` is deterministic, but no kit said what to keep to
    // mint a lost card again. The note lists what the kit can know and
    // says what it cannot.
    let o = c13::Cr::preset("owner-heir")
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ])
        .run();
    code(&o, 0);
    let text = all(&o).replace("\r\n", "\n");
    let note = text
        .lines()
        .find(|l| l.contains("to re-mint this card if it is lost"))
        .unwrap_or_else(|| panic!("no re-mint note in:\n{text}"));
    for want in [
        "`mr create` is deterministic: the same inputs give the same card, set id ",
        // Spec PR 43 (journeys r5 R5-8(a)): the keys clause no longer names
        // the template; the items list the preset the run took.
        "so keep with this kit the horizon in years (no `--horizon`: 10 years, the default), the key of every cold seat",
        "`--scheme owner-heir`",
        // Spec PR 34 (R4-2): the seats' letter-and-round list is gone; the
        // sibling flag ends the note.
        "`--sibling` with the cards on these paths",
        "`--no-fingerprints`",
    ] {
        assert!(note.contains(want), "{want:?} not in {note}");
    }
    assert!(!note.contains('<') && !note.contains("$("), "{note}");
}

// ---- Batch N3: epochs, slots and tips (M-u … M-z) ---------------------------

use mr_codec::header::{ChildLength, Purpose};

/// `mr current` of `fx` on testnet at the test tip, 5 years of lead.
fn current_run(fx: &Fx, slot: &str) -> std::process::Output {
    let mut a = args(
        "current",
        &fx.strings(),
        &["--network", "testnet", "--lead", "5y", "--slot", slot],
    );
    a.extend(tip_args());
    mr(&a)
}

#[test]
fn jf3_mu_current_open_row_labels_template_deadline() {
    // J1 N3: `current --slot 15` on an open row printed slot 0's deadline
    // as its own ("slot 15 at epoch 0: deadline height 1,260,000").
    let fx = Fx::new(OH).rows(&["keep open"]);
    let o = current_run(&fx, "1");
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    let l = t
        .lines()
        .find(|l| l.starts_with("slot 1 at epoch"))
        .unwrap_or_else(|| panic!("{t}"));
    assert!(
        l.contains("the template's deadline D(e) is height ")
            && l.contains("since no lock of this row moves with the epoch"),
        "{l}"
    );
    assert!(!l.contains(": deadline height"), "{l}");
    // A row with a lock that moves keeps its deadline text.
    let fx = Fx::new(OH).rows(&["keep shift:+1"]);
    let o = current_run(&fx, "1");
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    let l = t
        .lines()
        .find(|l| l.starts_with("slot 1 at epoch"))
        .unwrap_or_else(|| panic!("{t}"));
    assert!(l.contains(": deadline height "), "{l}");
    assert!(!l.contains("template's deadline"), "{l}");
}

#[test]
fn jf3_mv_current_open_row_says_keep_funds_off_slot0() {
    // J5 M-4: `current` sent an open row's funds to slot 0 while `address`
    // said to keep them off slot 0 (spec L10987-10992). The same lines
    // follow, with each qualifying row's own `mr current` command.
    let fx = Fx::new(OH).rows(&["add-wait:5000 open", "add-wait:5000 keep"]);
    let o = current_run(&fx, "1");
    code(&o, 0);
    has(
        &o,
        "slot 1 is an open row at epoch 1: its funds migrate to slot 0 (§7a)",
    );
    let t = all(&o).replace("\r\n", "\n");
    assert!(
        t.lines().any(|l| l.trim().starts_with(
            "if you are migrating: this row locked or switched off the path of @0; at slot 0 that path spends: keep these funds off slot 0"
        )),
        "{t}"
    );
    has(&o, "rows that qualify: 2");
    let row = t
        .lines()
        .find(|l| l.starts_with("  row 2: `mr current "))
        .unwrap_or_else(|| panic!("{t}"));
    assert!(
        row.ends_with("--network testnet --height 1000000 --time 1900000000 --lead L --slot 2`"),
        "{row}"
    );
    // An open row that locks no path open at slot 0 draws none of it.
    let o = current_run(&Fx::new(OH).rows(&["keep open"]), "1");
    code(&o, 0);
    lacks(&o, "if you are migrating");
}

/// A 16-leaf `tr()` template (15 `older` leaves, one `pk`).
fn tr16() -> String {
    let leaf = |i: usize| format!("and_v(v:pk(@{}),older({}))", i + 1, 1000 + i * 10);
    let pair = |a: usize, b: usize| format!("{{{},{}}}", leaf(a), leaf(b));
    let quad = |a: usize| format!("{{{},{}}}", pair(a, a + 1), pair(a + 2, a + 3));
    let oct = |a: usize| format!("{{{},{}}}", quad(a), quad(a + 4));
    let t = format!(
        "{{{},{{{},{{{},{{{},pk(@0)}}}}}}}}",
        oct(0),
        quad(8),
        pair(12, 13),
        leaf(14)
    );
    format!("tr(UNSPENDABLE(liana),{t})")
}

fn rows_file(name: &str, text: &str) -> String {
    scratch(&format!("jf3-n3-{name}-{}.rows", std::process::id()), text)
}

#[test]
fn jf3_mz_large_table_says_it_is_checking() {
    // J2 N7: a 16-unit table of 31 rows ran 3 minutes with no output. A
    // table of 100 or more operations says at once, on stderr, that it is
    // being checked. The rows are on a height axis, where the reorder test
    // runs once per epoch of a row (the slow path of errata E53 Minors review
    // r1, M6; a time axis took 0.3 s); the row verdict is memoised, so each
    // row is computed once, not once for the guardrails and again for the
    // kit notes.
    let t = tr16();
    let mut text = String::new();
    for r in 0..8 {
        let ops: Vec<String> = (0..16)
            .map(|u| {
                if u == r {
                    "add-deadline-height:1".to_owned()
                } else {
                    "keep".to_owned()
                }
            })
            .collect();
        text.push_str(&ops.join(" "));
        text.push('\n');
    }
    let f = rows_file("large", &text);
    let o = c13::Cr::new(&t)
        .table(&["--slots", &f])
        .with(&[
            "--delta-blocks",
            "65536",
            "--anchor-height",
            "1300000",
            "--reorder-slot",
            "--lockup-slot",
            "--lockup-no-window",
            "--far-slot",
            "--open-slot",
            "--accept-deadline",
            "--accept-set-end",
            "--accept-anchor",
        ])
        .run();
    code(&o, 0);
    assert!(
        err(&o).contains(
            "checking the slot table: 8 rows of 16 operations (128 in all); a large table can take a while"
        ),
        "{}",
        err(&o)
    );
    // A small table draws none.
    let f = rows_file("small", "keep open\n");
    let o = c13::Cr::new(OH)
        .table(&["--slots", &f])
        .with(&["--delta-blocks", "52560"])
        .run();
    assert!(!err(&o).contains("checking the slot table"), "{}", err(&o));
}

#[test]
fn jf3_my_epoch0_invalid_names_lock_value_bound_and_line() {
    // J2 N6: "slot 1 has no valid epoch: its member at epoch 0 is invalid"
    // named no lock, value, bound or `--slots` line. `add-deadline-time:7`
    // on an anchor of 1,900,000,000 and a delta of 39,321,600 s is
    // 2,175,251,200, past 2³¹ − 1.
    let f = rows_file("epoch0", "# the heir's row\n\nkeep add-deadline-time:7\n");
    let o = c13::Cr::new(OLDER)
        .table(&["--slots", &f])
        .with(&[
            "--delta-seconds",
            "39321600",
            "--anchor-time",
            "1900000000",
            "--accept-set-end",
        ])
        .run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains(
            "`--slots` line 3 (slot 1) has no valid epoch: its member at epoch 0 is invalid: its `after(2,175,251,200)` is a time above 2,147,483,647 (2³¹ − 1), the largest `after()` time (spec §5)"
        ),
        "{e}"
    );
}

// ---- Batch N3: the grouped nits --------------------------------------------

#[test]
fn jf3_nit_placeholders_are_capitals() {
    // J1 N9, J4 N2: `<card>`, `<file>` and `<entry>` are redirections in
    // every shell.
    let o = c13::Cr::new(OH).table(&[]).run();
    code(&o, 64);
    assert!(
        err(&o).contains("--slots FILE (one row per line"),
        "{}",
        err(&o)
    );
    lacks(&o, "<file>");
    let mut c = c13::Cr::new(OH);
    c.sibling = Vec::new();
    let o = c.run();
    code(&o, 64);
    assert!(
        err(&o).contains("with --sibling CARD, or attest"),
        "{}",
        err(&o)
    );
    lacks(&o, "<card>");
    // `export`'s nothing-to-export remedy.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0]);
    let o = export_tip(&fx, &["--seeds", &s]);
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("name it with `--next 0:ENTRY` (an entry as the checklist prints it, or a discovery account's `LETTER/LEN/I:P:0`)"),
        "{e}"
    );
    assert!(!e.contains("<entry>") && !e.contains("<letter>"), "{e}");
    let o = export_tip(&fx, &["--seeds", &s, "--history"]);
    code(&o, 2);
    assert!(
        err(&o).contains("name it with `--next 0:LETTER/LEN/I:P:0`"),
        "{}",
        err(&o)
    );
}

#[test]
fn jf3_nit_one_seat_is_not_plural() {
    // J4 N3: "confirms seats @0" for one seat.
    let o = c13::Cr::new(OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .with(&[
            "--delta-blocks",
            "52560",
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ])
        .run();
    code(&o, 0);
    let t = out(&o);
    assert!(
        t.contains("nothing on the card confirms seat @0: keep the device record"),
        "{t}"
    );
    assert!(!t.contains("confirms seats @0:"), "{t}");
}

#[test]
fn jf3_nit_epochless_card_prints_no_epoch_lines() {
    // J1 N12, J5 N-5: an epoch-less card printed "earliest epoch … 0",
    // "choose your receiving epoch with `mr current`", "epochs 0 … 0",
    // "1 epochs" and "an older epoch".
    for template in [MULTI, OLDER] {
        let o = c13::Cr::new(template).run();
        code(&o, 0);
        let t = out(&o);
        for gone in [
            "earliest epoch the tool will hand out",
            "choose your receiving epoch with",
            "epochs 0 … 0",
            "1 epochs",
            "an older epoch",
        ] {
            assert!(!t.contains(gone), "{gone:?} in:\n{t}");
        }
        assert!(
            t.contains("the heir's default scan: epoch 0 only (this card has no epoch axis), "),
            "{t}"
        );
        assert!(t.contains("the exhaustive scan: 1 epoch, "), "{t}");
    }
    // A card with an axis keeps them.
    let o = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]).run();
    code(&o, 0);
    let query = crate::advice_runs::printed_current(&o, "30d", Some(TIP));
    has(&query, "slot 0: epoch 0");
    let t = out(&o);
    assert!(t.contains("earliest epoch the tool will hand out"), "{t}");
    assert!(t.contains("choose your receiving epoch with"), "{t}");
    assert!(
        t.contains("migrate on spend: when you spend from an older epoch"),
        "{t}"
    );
}

#[test]
fn jf3_nit_decode_open_row_height_one_is_explained() {
    // J1 N11: testnet `decode` printed a bare "deadline height 1" for an
    // open row.
    let fx = Fx::new(OH).rows(&["keep open"]);
    let o = mr(&args("decode", &fx.strings(), &["--network", "testnet"]));
    code(&o, 0);
    has(
        &o,
        "slot 1 at epoch 0: deadline height 1 (any time, an open row)",
    );
    has(&o, "slot 0 at epoch 0: deadline height 1,260,000\n");
}

#[test]
fn jf3_nit_slots_refusals_name_the_file_line() {
    // J1 N13: a refusal of a row said "slot 1", not where in the file it
    // is; comments and blank lines move the two apart.
    let f = rows_file("allkeep", "# a comment\n\nkeep keep\n");
    let o = c13::Cr::new(OH)
        .table(&["--slots", &f])
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 2);
    assert!(
        err(&o).contains("`--slots` line 3 (slot 1): the row is all keep, so its members"),
        "{}",
        err(&o)
    );
    let f = rows_file("offoff", "keep open\n# next\n\noff off\n");
    let o = c13::Cr::new(OH)
        .table(&["--slots", &f])
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 2);
    assert!(
        err(&o).contains("`--slots` line 4 (slot 2): the row leaves no spending path"),
        "{}",
        err(&o)
    );
}

#[test]
fn jf3_nit_slot_count_counts_slot_zero() {
    // J2 N10: 300 rows read "this table has 301".
    let mut t = String::new();
    for _ in 0..300 {
        t.push_str("keep shift:1\n");
    }
    let f = rows_file("many", &t);
    let o = c13::Cr::new(OH)
        .table(&["--slots", &f])
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 2);
    assert!(
        err(&o).contains(
            "a card declares 1 to 32 slots, slot 0 and at most 31 `--slots` rows; this table has slot 0 and 300 rows, 301 slots"
        ),
        "{}",
        err(&o)
    );
}

#[test]
fn jf3_nit_typed_equal_stored_is_one_number() {
    // J2 N8: "typed @1 (stored @1)" when the two are equal.
    let mut c = c13::Cr::new(OH);
    c.no_key.push(1);
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("@1 has no key: give it as `--keys @1=KEY`"),
        "{e}"
    );
    assert!(!e.contains("typed @1 (stored @1)"), "{e}");
    // Different numbers keep both.
    let mut c = c13::Cr::new(c13::OH_SWAPPED);
    c.no_key.push(1);
    let o = c.run();
    code(&o, 2);
    assert!(
        err(&o).contains("typed @1 (stored @0) has no key"),
        "{}",
        err(&o)
    );
}

#[test]
fn jf3_nit_word1_hint_names_the_seat() {
    // J2 N9: "`--word1 @j=WORD`" for a seat that is known.
    let mut c = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    c.seat_map_off = true;
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(e.contains("seat @0 has no letter"), "{e}");
    assert!(e.contains("`--word1 @0=WORD`"), "{e}");
    assert!(!e.contains("@j=WORD"), "{e}");
}

#[test]
fn jf3_nit_mr1_string_numbers_count_from_zero() {
    // J3 N7: verify numbered mr1 strings from 0 with no note.
    let fx = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let mut card = fx.strings();
    assert!(card.len() >= 2);
    let mut c: Vec<char> = card[1].chars().collect();
    let n = c.len();
    for k in 0..8 {
        c[n - 1 - k] = if c[n - 1 - k] == 'q' { 'p' } else { 'q' };
    }
    card[1] = c.into_iter().collect();
    let o = mr(&args("verify", &card, &["--network", "testnet"]));
    code(&o, 2);
    assert!(
        err(&o).contains(
            "string 1 (strings count from 0, as in `mr repair`): the mr1 checksum does not verify"
        ),
        "{}",
        err(&o)
    );
}

#[test]
fn jf3_nit_space_after_mr1_is_named() {
    // J7 N-5: a space after `mr1` gave "0 symbols after mr1".
    let fx = Fx::new(OH);
    let one = fx.strings().remove(0);
    let o = mr(&args(
        "verify",
        &["mr1".to_owned(), one[3..].to_owned()],
        &["--network", "testnet"],
    ));
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("string 0 is `mr1` alone: a space after mr1 splits the string; give the string without that space, or quote it whole"),
        "{e}"
    );
    assert!(!e.contains("0 symbols after mr1"), "{e}");
    // In one quoted value the space is dropped, as ever.
    let spaced = format!("mr1 {}", &one[3..]);
    let o = mr(&args("verify", &[spaced], &["--network", "testnet"]));
    code(&o, 0);
}

#[test]
fn jf3_nit_exhaustive_hint_when_stdout_is_not_a_terminal() {
    // J3 N8: "save it with `> FILE`" when stdout is already a file.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let o = export(&fx, &["--keys", &p[0], &p[1], "--exhaustive"]);
    code(&o, 0);
    let w = err(&o)
        .lines()
        .find(|l| l.starts_with("warning: `--exhaustive` writes about "))
        .map(str::to_owned)
        .unwrap_or_else(|| panic!("{}", err(&o)));
    assert!(w.contains(" MB to stdout ("), "{w}");
    assert!(
        w.contains("which is not a terminal here: keep that output as a file, then `grep '^printf ' FILE > calls.sh` copies the calls"),
        "{w}"
    );
    assert!(!w.contains("`> FILE`"), "{w}");
}

#[test]
fn jf3_nit_zero_fingerprint_candidate_is_not_a_wrong_seed() {
    // J7 N-1: a seat whose declared fingerprint is 00000000 said "a wrong
    // seed or passphrase?" of a seed it cannot disprove. The card is
    // created from a record that carries 00000000, so its Fingerprints TLV
    // declares it (spec §9 Q38); `export` given another seed of the seat's
    // letter tries it as a candidate, which reaches the branch (errata E53
    // Minors review r1, nit 2).
    let mut c = c13::Cr::preset("owner-heir");
    let good = c.record(0);
    let fp = good[1..9].to_owned();
    c.record_over.insert(0, good.replacen(&fp, "00000000", 1));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@0".to_owned()]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let other = mr_codec::corpus_m10a::SeedSpec::tag(
        c.owners[0].seed().unwrap().letter(),
        "jf3-zero-other",
    );
    let s = seeds_arg(&[&other, &c.owners[1]]);
    let o = mr(&args(
        "export",
        &card,
        &[
            "--network",
            "testnet",
            "--epochs",
            "0..0",
            "--seeds",
            &s,
            "--no-child-discovery",
            "--accept-unconfirmed-seeds",
        ],
    ));
    let t = all(&o).replace("\r\n", "\n");
    assert!(t.contains(W6), "{t}");
    // The branch was reached: the candidate line and the warning's tail.
    assert!(
        t.contains("candidate: seat @0, letter A: the card's fingerprint for this seat is 00000000 (none is known), so no given seed is disproved by it"),
        "{t}"
    );
    assert!(
        t.contains(": the card's fingerprint for this seat is 00000000, which only says none is known, so nothing here disproves the seed"),
        "{t}"
    );
    assert!(!t.contains("not the card's 00000000"), "{t}");
    assert!(!t.contains("a wrong seed or a wrong passphrase?"), "{t}");
}

#[test]
fn jf3_nit_mixed_case_ms1_names_the_next_step() {
    // J7 N-3.
    let fx = Fx::new(OH);
    let ms = fx.ms1(0);
    let mixed: String = ms
        .chars()
        .enumerate()
        .map(|(i, c)| if i == 5 { c.to_ascii_uppercase() } else { c })
        .collect();
    let mut a = args("verify", &fx.strings(), &["--network", "testnet"]);
    a.extend(["--seeds".to_owned(), mixed]);
    let o = mr(&a);
    code(&o, 2);
    assert!(
        err(&o).contains("type it again in one case: all lower case, as `ms encode` prints it"),
        "{}",
        err(&o)
    );
    // The checksum text names the flag.
    let bad: String = ms
        .chars()
        .enumerate()
        .map(|(i, c)| {
            if i == 20 {
                if c == 'q' { 'p' } else { 'q' }
            } else {
                c
            }
        })
        .collect();
    let mut a = args("verify", &fx.strings(), &["--network", "testnet"]);
    a.extend(["--seeds".to_owned(), bad]);
    let o = mr(&a);
    code(&o, 2);
    assert!(
        err(&o).contains("`ms repair --ms1 -` corrects substitutions (after entering the ms1 string press Enter, then ctrl+d, or ctrl+z then Enter on Windows)"),
        "{}",
        err(&o)
    );
}

#[test]
fn jf3_nit_repair_points_to_the_sibling_tools() {
    // J7 N-4: `mr repair mk1…` named no tool that corrects it.
    // Item T: the `ms repair` line, run as printed with the holder's ms1
    // string on stdin (one substitution of a public test plate), corrects
    // it (ms-cli exit 4).
    let good = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    let bad = "ms10entrsqqqqqqqqqqqzqqqqqqqqqqqqqqqqcj9sxraq34v7f";
    let o = mr(&["repair", bad]);
    code(&o, 2);
    let (cmd, run) = crate::jf8_pr64::ms_repair_as_printed(&err(&o), bad);
    if let Some((rc, out, se)) = run {
        assert_eq!(rc, 4, "`{cmd}` as printed: {se}");
        assert!(out.lines().any(|l| l == good), "{out}");
    }
    assert_eq!(cmd, "ms repair --ms1 -");
    for (arg, tool) in [
        ("mk1qpzry9x8gf2tvdw0s3jn54khce6mua7l", "`mk repair`"),
        (
            "ms1qpzry9x8gf2tvdw0s3jn54khce6mua7l",
            "`ms repair --ms1 -` (after entering the ms1 string press Enter, then ctrl+d, or ctrl+z then Enter on Windows)",
        ),
        ("md1ppzry9x8gf2tvdw0s3jn54khce6mua7l", "`md repair`"),
    ] {
        let o = mr(&["repair", arg]);
        code(&o, 2);
        assert!(
            err(&o).contains(&format!("to correct it use {tool}")),
            "{}",
            err(&o)
        );
    }
}

#[test]
fn jf3_nit_member_policy_header_counts_a_plated_seed() {
    // J4 N5: the header omitted "your seed: @1" when the seed agreed with a
    // plate at its seat.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[1]);
    let p = plates(&fx);
    let mut a = args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--as",
            "policy",
        ],
    );
    a.extend(tip_args());
    a.extend([
        "--seeds".to_owned(),
        s,
        "--keys".to_owned(),
        p[0].clone(),
        p[1].clone(),
        "--seat-check".to_owned(),
        fx.seat_check(0),
    ]);
    let o = mr(&a);
    code(&o, 0);
    assert!(
        out(&o).contains(
            "policy (for registration on a signer holding one of seats @0, @1; your seed: @1):"
        ),
        "{}",
        out(&o)
    );
}

#[test]
fn jf3_nit_passphrase_flag_in_read_verbs_is_explained() {
    // J4 N6: `--passphrase` in a read verb was a bare clap error. Spec PR
    // 51 (re-pinned): `verify`'s parentage form takes `--passphrase`, so
    // the note is `member`'s, `address`'s and `export`'s, and `verify`
    // without `--hot-record` is clap's missing-argument error.
    let o = mr(&["member", "mr1qq", "--passphrase", "1=x"]);
    code(&o, 64);
    let e = err(&o);
    assert!(
        e.contains("unexpected argument '--passphrase' found"),
        "{e}"
    );
    assert!(
        e.contains("`member`, `address`, `export` and `verify` take a seed's passphrase with `--passphrase-stdin N` or `--passphrase-file N=PATH` (N the seed's position in `--seeds`, from 1, or its letter), never on the command line (`verify`'s parentage form takes seed L's only); `create` and `upgrade` take `--passphrase N=-`"),
        "{e}"
    );
    assert!(!e.contains("1=x"), "{e}");
    let o = mr(&["verify", "mr1qq", "--passphrase", "1=x"]);
    code(&o, 64);
    let e = err(&o);
    assert!(e.contains("--hot-record"), "{e}");
    assert!(!e.contains("1=x"), "{e}");
    // `create` takes it: no such note elsewhere.
    let o = mr(&["verify", "mr1qq", "--bogus"]);
    assert!(!err(&o).contains("a seed's passphrase with"), "{}", err(&o));
}

#[test]
fn jf3_nit_binding_to_no_seat_comes_first() {
    // J4 N7: `--keys "@9=PLATE"` on a 2-seat card was reported after the
    // missing-seat check.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let mut a = args("verify", &fx.strings(), &["--network", "testnet"]);
    a.extend(["--keys".to_owned(), format!("@9={}", p[0])]);
    let o = mr(&a);
    code(&o, 2);
    let e = err(&o);
    assert!(e.contains("`@9=` is refused: this card has 2 seats"), "{e}");
    assert!(!e.contains("no seed and no plate given"), "{e}");
}

#[test]
fn jf3_nit_role_remedies_show_the_flag() {
    // J1 N14: a role remedy without the flag form.
    let o = c13::Cr::new(OH)
        .roles(&["alice=creator:A"])
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 2);
    assert!(
        err(&o).contains(
            "no kit holds seed B: add it to the role that keeps it, as `--role NAME=heir:B`"
        ),
        "{}",
        err(&o)
    );
}

#[test]
fn jf3_nit_units_without_input_names_the_preset_flag() {
    // J1 N15.
    let o = mr(&["units"]);
    code(&o, 64);
    assert!(err(&o).contains("--scheme"), "{}", err(&o));
}

#[test]
fn jf3_nit_witness_descriptor_checksum_is_named() {
    // J5 N-2: a bad `#checksum` was "not a witness `upgrade` can read".
    let u = m13b_common::Up::new(OH);
    let mut a = u.args();
    let k = a.iter().position(|x| x == "--witness-descriptor").unwrap();
    let d = a[k + 1].clone();
    let (body, cs) = d.split_once('#').expect("a checksum");
    let last = if cs.ends_with('q') { 'p' } else { 'q' };
    a[k + 1] = format!("{body}#{}{last}", &cs[..cs.len() - 1]);
    let o = mr(&a);
    code(&o, 2);
    assert!(
        err(&o).contains("`--witness-descriptor`: the descriptor's `#checksum` does not match the descriptor (not echoed)"),
        "{}",
        err(&o)
    );
    // Not a checksum fault: the old text.
    a[k + 1] = "wsh(pk(".to_owned();
    let o = mr(&a);
    code(&o, 2);
    assert!(
        err(&o).contains("is not a witness `upgrade` can read"),
        "{}",
        err(&o)
    );
}

#[test]
fn jf3_nit_two_keyless_md1s_get_two_names() {
    // J5 N-4: two keyless md1s on other paths shared the name "md1 a235ee75".
    let mut a = m13b_common::Up::new(OH);
    a.paths = m13b_common::Paths::Shared;
    let b = m13b_common::Up::new(OH);
    let mut c = c13::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    c.sibling = vec![
        "--sibling".into(),
        a.md1().join(" "),
        "--sibling".into(),
        b.md1().join(" "),
    ];
    let o = c.run();
    let t = all(&o).replace("\r\n", "\n");
    let named: std::collections::BTreeSet<&str> = t
        .lines()
        .filter(|l| l.starts_with("md1 ") && l.contains(" given on other origin paths"))
        .filter_map(|l| l.split(" given on other origin paths").next())
        .collect();
    assert_eq!(named.len(), 2, "two names expected in:\n{t}");
    assert!(
        named.iter().all(|n| n.contains(" at m/48'/1'/")),
        "{named:?}"
    );
}

#[test]
fn jf3_nit_next_entry_on_the_card_but_not_derived() {
    // J6 N5: `--next 0:A/24/0:86:0` said "no bundle entry … is" when the
    // entry is on the card and only the seed does not derive it.
    let fx = oh_hot();
    let s = seeds(&fx, &[1]);
    let p0 = fx.plate(0);
    let o = export_tip(
        &fx,
        &["--seeds", &s, "--keys", &p0, "--next", "0:A/24/0:86:0"],
    );
    code(&o, 1);
    let e = err(&o);
    assert!(
        e.contains("the bundle entry `A/24/0:86:0` is on the given card, but no given seed derives it: seed A is not among the given seeds (a seed with a passphrase derives it only with its passphrase: `--passphrase-stdin N`)"),
        "{e}"
    );
    assert!(!e.contains("no bundle entry of the given cards is"), "{e}");
    // An entry on no card keeps the old text.
    let o = export_tip(
        &fx,
        &["--seeds", &s, "--keys", &p0, "--next", "0:B/24/0:86:0"],
    );
    code(&o, 1);
    assert!(
        err(&o).contains("no bundle entry of the given cards is `B/24/0:86:0` for the given seeds"),
        "{}",
        err(&o)
    );
}

/// The owner-heir card with a hot seat 0 (child 24/0 of seed A) and the
/// entry `A/24/0:86:0`.
fn oh_hot() -> Fx {
    let mut fx = Fx::new(OH);
    fx.owners = vec![
        mr_codec::corpus_m10a::SeedSpec::child(0, "A13", 24, 0),
        mr_codec::corpus_m10a::SeedSpec::tag(7, TAG),
    ];
    fx.bundle = Some(vec![child_entry(
        0,
        ChildLength::Words24,
        0,
        10,
        Purpose::Bip86,
    )]);
    fx
}

// ---- Minors review r1: the fold of the whole-diff review of N1-N3 -----------

#[test]
fn jf3_r1_mg_create_swapped_keys_non_identity_labels() {
    // M1: with the template typed out of first-appearance order, each line
    // names both numbers. Spec fold "Seat advice simplified" (§4, ruled
    // "Simplify first"): no lead, no rebind and no export; the refusal ends
    // once with the typed-order note and the seat-key pointer.
    let mut c = c13::Cr::new(c13::OH_SWAPPED);
    let (r0, r1) = (c.record(0), c.record(1));
    c.record_over.insert(0, r1);
    c.record_over.insert(1, r0);
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains(&format!("typed @1 (stored @0): record 2 is at m/270028'/1'/1', not at this seat's path m/270028'/1'/0'; typed @0 (stored @1): record 1 is at m/270028'/1'/0', not at this seat's path m/270028'/1'/1'; the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {POINTER}")),
        "{e}"
    );
    for gone in [
        "bind it",
        "export the key at",
        "re-mint",
        "otherwise",
        "whichever",
        "`mr units` labels",
    ] {
        assert!(!e.contains(gone), "{gone}: {e}");
    }
}

#[test]
fn jf3_r1_mg_create_round_zero_key_non_identity_label() {
    // M1, the round-zero hint: typed @0 is stored @1 in this template.
    let old = c13::Cr::new(c13::OH_SWAPPED);
    let mut c = c13::Cr::new(c13::OH_SWAPPED);
    c.rounds.insert(0, 1);
    c.key_path.insert(0, old.path(0));
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains(
            "a round-0 key: typed @0 (stored @1) is at round 1, whose path is m/270028'/1'/33'"
        ),
        "{e}"
    );
    assert!(!e.contains("seat @0 (typed"), "{e}");
}

#[test]
fn jf3_r1_word1_hint_names_the_typed_number() {
    // M2: `--word1` takes the typed numbering, but the hint copied the
    // stored seat's number. In `OH_SWAPPED` stored @1 is typed @0.
    let mut c = c13::Cr::new(c13::OH_SWAPPED).with(&["--delta-blocks", "52560"]);
    c.seat_map_off = true;
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    let at = e.find("seat @").unwrap_or_else(|| panic!("{e}"));
    let rest = &e[at + "seat @".len()..];
    let stored: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let typed = rest[stored.len()..]
        .strip_prefix(" (typed @")
        .map(|t| {
            t.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .unwrap_or_else(|| panic!("a non-identity seat: {e}"));
    assert_ne!(stored, typed, "{e}");
    assert!(
        e.contains(&format!("`--word1 @{typed}=WORD`")),
        "the typed number {typed} in: {e}"
    );
    assert!(!e.contains(&format!("`--word1 @{stored}=WORD`")), "{e}");
}

#[test]
fn jf3_r1_seeds_help_is_the_short_text() {
    // M3: the `--seeds` field's rustdoc paragraph (errata ids, an intra-doc
    // link) was printed by every verb's `--help`, which the manual's flag
    // tables do not show.
    let short = "Seeds, typed at their prompt on stdin, never on the command line: give `-`, then each seed (an ms1 plate, or BIP-39 words separated by spaces) on its own line, seed 1 first, and an empty line to end";
    for verb in ["create", "upgrade", "verify", "member", "address", "export"] {
        let o = mr(&[verb.to_owned(), "--help".to_owned()]);
        code(&o, 0);
        let h = out(&o).replace("\r\n", "\n");
        let flat = h.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(short), "{verb}: {h}");
        for leak in ["errata", "SeedArgs", "E53", "not by clap"] {
            assert!(!h.contains(leak), "{verb} leaks {leak:?}: {h}");
        }
    }
}

#[test]
fn jf3_r1_string_numbering_is_one_convention() {
    // M4: the chunk-set refusals counted strings from 1 while the other
    // string refusals count from 0 (as `mr repair` does): "string 1" was a
    // different string in each. Both say the base once, beside a string
    // above 0.
    let fx = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let card = fx.strings();
    assert!(card.len() >= 2);
    let alt = Fx::new("wsh(multi(3,@0,@1,@2,@3,@4))")
        .fully_keyed()
        .strings();
    assert!(alt.len() >= 2);
    // Two strings of different sets: the second is string 1.
    let mixed = vec![card[0].clone(), alt[1].clone()];
    let o = mr(&args("verify", &mixed, &["--network", "testnet"]));
    code(&o, 2);
    let e = err(&o);
    let note = "(strings count from 0, as in `mr repair`)";
    assert!(
        e.contains(&format!("string 1 {note} is of the chunk set")),
        "{e}"
    );
    assert!(!e.contains("string 2"), "{e}");
    assert!(!e.contains("string 1 of the set"), "{e}");
    // A damaged string 1 of one card uses the same base and note.
    let mut bad = card.clone();
    let mut c: Vec<char> = bad[1].chars().collect();
    let n = c.len();
    for k in 0..8 {
        c[n - 1 - k] = if c[n - 1 - k] == 'q' { 'p' } else { 'q' };
    }
    bad[1] = c.into_iter().collect();
    let o = mr(&args("verify", &bad, &["--network", "testnet"]));
    code(&o, 2);
    assert!(err(&o).contains(&format!("string 1 {note}")), "{}", err(&o));
}

#[test]
fn jf3_r1_kit_note_reorder_only_warns_until_it_has_changed_at_the_tip() {
    // M5 (J4 N9): the kit note said "slot 1: a hand-out needs --reorder-slot,
    // --open-slot" while `member --slot 1 --open-slot` went through with a
    // warning, the order not yet changed at the tip. Spec PR 32 (owner
    // 2026-10-04 22:41 "Refuse at hand-out", kept at 22:59: "Let's keep
    // warning at every hand out") makes a hand-out refuse an inversion for a
    // later deposit too, so this preset's `classic` rows need
    // `--reorder-slot` at every hand-out, and the note names it among the
    // needs again (the test keeps its row name; its subject is now that
    // rule). The cap stopped the row at epoch 15 (spec §6 "How far `create`
    // checks").
    let o = c13::Cr::preset("3of5-2heirs")
        .table(&["--preset", "classic"])
        .with(&[
            "--reorder-slot",
            "--lockup-slot",
            "--lockup-no-window",
            "--far-slot",
            "--accept-deadline",
            "--accept-set-end",
        ])
        .run();
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    let l = t
        .lines()
        .find(|l| l.trim().starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{t}"))
        .trim()
        .to_owned();
    assert_eq!(
        l,
        "slot 1: a hand-out needs `--reorder-slot`, `--open-slot`, which the card does not record, checked to epoch 18; a later epoch is checked at hand-out"
    );
    assert!(!l.contains("only warns"), "{l}");
}

#[test]
fn jf3_r1_upgrade_remint_line_follows_the_keys_that_prove_plates() {
    // M7 (J5 N-3): when `upgrade` adds fingerprints the line is printed
    // (spec L10786-10788); only mk1 plates that all carry their fingerprint
    // already verify. A record always carries one, and says nothing of the
    // plates engraved from it.
    let remint = "re-mint every mk1 plate with its origin fingerprint: this card declares fingerprints, and a plate without one fails `verify --keys` (§4)";
    let keyed = "this card now declares fingerprints (the md1 declared none) and every key given is an mk1 plate that carries its own: those plates verify";
    let u = m13b_common::Up {
        md1_fps: false,
        ..m13b_common::Up::new(OH)
    };
    // Records: the line is printed.
    let o = mr(&u.args());
    code(&o, 0);
    assert!(out(&o).contains(remint), "{}", out(&o));
    assert!(!out(&o).contains(keyed), "{}", out(&o));
    // Plates that all carry their fingerprint: nothing to re-mint.
    let plates_args = |fps: [bool; 2]| {
        let mut a = u.args();
        for i in 0..2u8 {
            let k = a
                .iter()
                .position(|x| x.starts_with(&format!("@{i}=")))
                .unwrap();
            a[k] = format!("@{i}={}", u.plate(i, fps[usize::from(i)]));
        }
        a
    };
    let o = mr(&plates_args([true, true]));
    code(&o, 0);
    assert!(out(&o).contains(keyed), "{}", out(&o));
    assert!(!out(&o).contains(remint), "{}", out(&o));
    // One plate without one (the seeds give the fingerprint): the line.
    let refs: Vec<&mr_codec::corpus_m10a::SeedSpec> = u.owners.iter().collect();
    let mut a = u.args();
    a.extend(["--seeds".to_owned(), seeds_arg(&refs)]);
    let k = a.iter().position(|x| x.starts_with("@0=")).unwrap();
    a[k] = format!("@0={}", u.plate(0, false));
    let o = mr(&a);
    code(&o, 0);
    assert!(out(&o).contains(remint), "{}", out(&o));
    assert!(!out(&o).contains(keyed), "{}", out(&o));
}

#[test]
fn jf3_r1_placeholders_are_capitals_in_the_needs_the_keys_remedies() {
    // Nit 1: `<mk1…>` and `<mk1 plate or …>` are redirections in every
    // shell.
    let fx = Fx::new(OH);
    let o = mr(&args(
        "address",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--height",
            "1000000",
            "--time",
            "1900000000",
        ],
    ));
    code(&o, 2);
    assert!(
        err(&o).contains("address needs the keys: --keys MK1_PLATES or --seeds -"),
        "{}",
        err(&o)
    );
    lacks(&o, "<mk1");
    let o = export_tip(&fx, &[]);
    code(&o, 2);
    assert!(
        err(&o).contains("export needs the keys: --keys MK1_PLATES or --seeds -"),
        "{}",
        err(&o)
    );
    let mut c = c13::Cr::new(OH);
    c.no_key = vec![0, 1];
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("--keys @j=KEY … (KEY: an mk1 plate or a [fingerprint/path]xpub record)"),
        "{e}"
    );
    assert!(!e.contains("<mk1"), "{e}");
}

/// A plate of seat `i` of `c` at `path`, on `card`'s stub, with `fp`.
fn plate_at(card: &[String], c: &c13::Cr, i: u32, path: &str, fp: &str) -> String {
    use std::str::FromStr;
    let cd = mr_codec::chunked::decode_strings(card, mr_codec::Network::Testnet).expect("card");
    let stub = mr_codec::plates::card_stub(cd.descriptor()).expect("stub");
    let seed = c.owners[i as usize].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed
        .xpub_at(&path, mr_codec::Network::Testnet)
        .expect("xpub");
    let fp = bitcoin::bip32::Fingerprint::from_str(fp).expect("fp");
    let kc = mk_codec::KeyCard::new(vec![stub], Some(fp), path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

#[test]
fn jf3_r1_mb_later_round_plate_is_not_called_earlier() {
    // Nit 3: a plate whose path is the seat's in a LATER round was called
    // "a plate of an earlier set".
    let later = {
        let mut c = c13::Cr::preset("owner-heir");
        c.rounds.insert(1, 1);
        c
    };
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let stale = plate_at(&card, &later, 1, "m/270028'/1'/33'", &later.record(1)[1..9]);
    let s = ms1_of(&c.owners[0]);
    let o = run_read("verify", &card, &["--seeds", &s, "--keys", &stale]);
    code(&o, 2);
    has(
        &o,
        "plate 1 is a plate of a later set: its path m/270028'/1'/33' is seat @1's in round 1, and this card's seat @1 is at round 0 (m/270028'/1'/1')",
    );
    lacks(&o, "of an earlier set");
}

#[test]
fn jf3_r1_mb_fingerprint_at_an_unrelated_path_is_another_key() {
    // Nit 3: the owner's ordinary account key carries the seat's
    // fingerprint at a path no seat has; it is another key of the seed,
    // not necessarily a plate of an earlier set.
    let c = c13::Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let other = plate_at(&card, &c, 1, "m/84'/1'/0'", &c.record(1)[1..9]);
    let s = ms1_of(&c.owners[0]);
    let o = run_read("verify", &card, &["--seeds", &s, "--keys", &other]);
    code(&o, 2);
    has(
        &o,
        "its path m/84'/1'/0' is none of this card's: another key of that seed, perhaps a plate of an earlier set; give this set's plate",
    );
}

#[test]
fn jf3_r1_mt_one_slot_card_remint_note_names_preset_none() {
    // Nit 6: a card of slot 0 alone lists no rows, and `create` has no
    // default slot table (spec §5b).
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    let text = all(&o).replace("\r\n", "\n");
    let note = text
        .lines()
        .find(|l| l.contains("to re-mint this card if it is lost"))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(
        note.contains(
            "a card of slot 0 alone (`create` takes `--preset none`; it has no default slot table)"
        ),
        "{note}"
    );
    // A card with rows lists them instead.
    let o = c13::Cr::preset("owner-heir")
        .table(&["--preset", "classic"])
        .with(&[
            "--reorder-slot",
            "--lockup-slot",
            "--lockup-no-window",
            "--far-slot",
            "--accept-deadline",
            "--accept-set-end",
        ])
        .run();
    code(&o, 0);
    let text = all(&o).replace("\r\n", "\n");
    let note = text
        .lines()
        .find(|l| l.contains("to re-mint this card if it is lost"))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(!note.contains("slot 0 alone"), "{note}");
}

// ---- JF3 Minors review fold r2 (`agent-reports/whole-diff-mr-JF3-minors-r2.md`)

#[test]
fn jf3_r2_upgrade_remint_line_when_a_seed_supplies_the_hot_seat() {
    // M-1: a seat a seed supplies (the hot seat's child key, `None` among
    // the keys given) proves no plate: an earlier plate of it, if any,
    // still fails `verify --keys` once the card declares fingerprints. With
    // a plate (and its fingerprint) for the other seat the re-mint line is
    // printed. Plates alone suppress it (the row above).
    let remint = "re-mint every mk1 plate with its origin fingerprint: this card declares fingerprints, and a plate without one fails `verify --keys` (§4)";
    let keyed = "this card now declares fingerprints (the md1 declared none) and every key given is an mk1 plate that carries its own: those plates verify";
    let u = m13b_common::Up {
        md1_fps: false,
        ..m13b_common::Up::new(OH)
    }
    .hot(0, mr_codec::corpus_m10a::SeedSpec::tag(0, m13b_common::TAG))
    .roles(&["alice=creator:A", "bob=heir:B"]);
    let mut a = u.args();
    let k = a.iter().position(|x| x.starts_with("@1=")).unwrap();
    a[k] = format!("@1={}", u.plate(1, true));
    let o = c13::run_with_stdin(&a, "Alice's phone\n");
    code(&o, 0);
    assert!(out(&o).contains(remint), "{}", out(&o));
    assert!(!out(&o).contains(keyed), "{}", out(&o));
}

#[test]
fn jf3_r2_kit_note_later_reorder_alone_is_not_called_no_consent() {
    // N3: with no other need and a reorder that comes only later, the note
    // read "needs no consent; ... and then needs `--reorder-slot`".
    let f = rows_file("n3", "keep keep shift:+1\n");
    let o = c13::Cr::new(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(20000)),and_v(v:pkh(@2),after(1260000)))))",
    )
    .table(&["--slots", &f])
    .with(&[
        "--delta-blocks",
        "10000",
        "--small-delta",
        "--accept-deadline",
        "--accept-set-end",
        "--reorder-slot",
    ])
    .run();
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    let l = t
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{t}"));
    // Spec PR 32: the hand-out at the first receivable epoch refuses this
    // later-deposit inversion, so `--reorder-slot` is a need today, not a
    // later one (the "no consent at present" form is
    // `pr32_create_kit_note_later_epochs`); the line still never reads
    // "needs no consent; …".
    assert_eq!(
        l,
        "slot 1: a hand-out needs `--reorder-slot`, which the card does not record, checked to epoch 94; a later epoch is checked at hand-out"
    );
    assert!(!t.contains("needs no consent;"), "{t}");
}

#[test]
fn jf3_r2_remaining_remedies_print_capital_placeholders() {
    // The `<...>` remedies that stayed after the fold of the nit 1 (the
    // fence on `member.rs` is lifted): `member`'s needs-the-keys text, the
    // `--first-hot-child` remedy, and the `--next` target grammar.
    let fx = Fx::new(OH);
    let o = mr(&args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--height",
            "1000000",
            "--time",
            "1900000000",
        ],
    ));
    code(&o, 2);
    assert!(
        err(&o).contains("member needs the keys: --keys MK1_PLATES or --seeds -"),
        "{}",
        err(&o)
    );
    lacks(&o, "<mk1");
    // `--first-hot-child` without `--hot-child`.
    let o = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560", "--first-hot-child", "A"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .run();
    code(&o, 64);
    assert!(
        err(&o).contains("`--first-hot-child A` needs `--hot-child A:WORDS` (WORDS: 12 or 24)"),
        "{}",
        err(&o)
    );
    lacks(&o, "<12|24>");
    // A `--next` target that is neither an entry nor a member.
    let o = export_tip(&fx, &["--next", "1:zz"]);
    assert!(
        err(&o).contains("a target is an entry (`held:PURPOSE:N`"),
        "{}",
        err(&o)
    );
    lacks(&o, "<L>");
}

#[test]
fn jf3_r2_current_finds_an_open_row_by_is_open_row() {
    // N4: the row that compares `is_open_row` with the migration line cannot
    // see which of the two the CLI calls. `mr current` reads the open-row
    // condition from the library function and never from the line's text.
    let cli = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/current.rs"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(cli.contains("current::is_open_row("), "the CLI calls it");
    assert!(
        !cli.contains("is an open row at epoch"),
        "the CLI matches no part of the migration line"
    );
    let lib = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mr-codec/src/current.rs"
    ))
    .unwrap()
    .replace("\r\n", "\n");
    assert_eq!(
        lib.matches("is_open_row(ev, e, s, tip, consent)").count(),
        1,
        "the migration line is built from it"
    );
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";

#[test]
fn later_shape_mint_error_names_shape() {
    use crate::fj1_common::{N_BLOCKS, create_output, n_args, with_shapes};
    let mut locks = "older(500)".to_owned();
    for n in 1..=98 {
        locks = format!("and_v(v:older({n}),{locks})");
    }
    let later = format!("wsh(or_d(pk(@0),and_v(v:pk(@1),{locks})))");
    let o = create_output(&with_shapes(n_args(&[]), &[N_BLOCKS[0], &later]));
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(
        err(&o).contains("shape 1: not sane miniscript"),
        "{}",
        err(&o)
    );
}

#[test]
fn mixed_template_precedes_policy_overrides() {
    use crate::fj1_common::{N_BLOCKS, create_output, n_args, with_shapes};
    let mixed = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:older(4),older(4194305)))))";
    let o = create_output(&with_shapes(n_args(&[]), &[N_BLOCKS[0], mixed]));
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(
        err(&o).contains("shape 1: a template spending path") && !err(&o).contains("override:"),
        "{}",
        err(&o)
    );
}

#[test]
fn procedure_decode_network_is_explicit() {
    let help = out(&mr(&["--help"]));
    assert!(help.matches("mr decode MR1_CARD --network NETWORK").count() >= 2);
}

#[test]
fn three_stdin_readers_are_all_named() {
    let fx = Fx::new("wsh(multi(2,@0,@1,@2))");
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--seeds", "-", "--keys-file", "-", "--seat-lines", "-"],
    ));
    assert_eq!(o.status.code(), Some(64), "{}", err(&o));
    let e = err(&o);
    assert!(
        ["--seeds", "--keys-file", "--seat-lines", "leaving stdin"]
            .iter()
            .all(|s| e.contains(s)),
        "{e}"
    );
}
