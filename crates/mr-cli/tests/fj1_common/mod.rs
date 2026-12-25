//! Fold J slice J1's CLI fixtures: TRACE section "Fold J, slice J1",
//! **Fixtures** (plan `design/PLAN_build_fold-j1.md`, step 1). Every card
//! is made by `mr create` exactly as TRACE writes its command; every seed
//! is `root_fixtures::own_seed(L, i, "")` for its seat i.

#![allow(dead_code)]

pub use crate::m11_common::{all, err, mr, out};
use crate::m13a_common::{card_strings, record_of as record_of_, run_with_stdin};
use crate::root_fixtures::{J1_TEMPLATE, J4_SHAPE_1, own_seed, tip_args, write_shapes_file};
use mr_codec::Network;
use mr_codec::header::ChildLength;
use mr_codec::seeds::Seed;
use std::process::Output;

/// The hand-built cards of the chain-wide checks, shared with the codec rows
/// (`crates/mr-codec/tests/fj1_codec/hand.rs`).
#[path = "../../../mr-codec/tests/fj1_codec/hand.rs"]
pub mod hand;

/// Every fixture's network.
pub const NET: Network = Network::Testnet;

/// The seat label of a seed that fills no seat of its fixture (HS's E, a
/// new hot parent): TRACE's `own_seed(L, i, "")` names no seat for it.
pub const NO_SEAT: usize = 31;

/// The stdin of every `create` run: the hot device's label (a run that
/// asks nothing ignores it).
pub const DEVICE: &str = "Alice's phone\n";

/// N's shapes (TRACE `N.shapes`), in card seats.
pub const N_BLOCKS: [&str; 2] = [
    "wsh(multi(2,@0,@1,@2))",
    "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))",
];

/// Seed `l` of seat `seat`: `own_seed(l, seat, "")`.
pub fn seed(l: char, seat: usize) -> Seed {
    own_seed(l, seat, "")
}

/// Seed `l` of seat `seat`'s words, one string.
pub fn words(l: char, seat: usize) -> String {
    seed(l, seat).words_text().to_string()
}

/// Seed `l` of seat `seat`'s first word (`L1` in TRACE).
pub fn word1(l: char, seat: usize) -> String {
    seed(l, seat).word1().to_owned()
}

/// The convention path of `seat` at `round` on testnet:
/// `m/270028'/1'/(32·round + seat)'`.
pub fn path(seat: u8, round: u32) -> String {
    format!("m/270028'/1'/{}'", 32 * round + u32::from(seat))
}

/// `seed`'s `[fingerprint/path]xpub` record at `seat`'s path at `round`
/// (TRACE `fj1_common::record_at`).
pub fn record_at(seed: &Seed, seat: u8, round: u32) -> String {
    record_of_(seed, &path(seat, round), NET)
}

/// TRACE's `L<i>r<r>`: seed `l` of seat `i`'s record at seat `i`, round `r`.
pub fn rec(l: char, seat: u8, round: u32) -> String {
    record_at(&seed(l, usize::from(seat)), seat, round)
}

/// `--keys` value `@<seat>=<rec(l, seat, round)>`.
pub fn key(l: char, seat: u8, round: u32) -> String {
    format!("@{seat}={}", rec(l, seat, round))
}

/// A seed's master fingerprint, 8 lower-case hex digits.
pub fn fp(s: &Seed) -> String {
    s.master_fingerprint().to_string()
}

/// A seed's ms1 plate (`ms encode --phrase -` of its words), computed in
/// process with ms-codec.
pub fn ms1(s: &Seed) -> String {
    let e = mr_codec::root::words_entropy(&s.words_text()).expect("a seed's words");
    ms_codec::encode(ms_codec::Tag::ENTR, &ms_codec::Payload::Entr(e.to_vec())).expect("ms1")
}

/// `parent`'s BIP-85 24-word child at `index` (X0 = `child(&seed('B', 0), 0)`,
/// X1 = `child(&seed('B', 0), 1)`, Y0 = `child(&seed('E', NO_SEAT), 0)`).
pub fn child(parent: &Seed, index: u32) -> Seed {
    parent
        .bip85_child(ChildLength::Words24, index)
        .expect("child")
}

/// The xpub of a `[fingerprint/path]xpub` record.
pub fn xpub_of(record: &str) -> String {
    record.split(']').nth(1).expect("a record").to_owned()
}

/// A `--shapes` file of `blocks` (each `template <t>`, then `slots none`
/// unless the block holds its own `slots` line).
pub fn shapes(blocks: &[&str]) -> String {
    let text: Vec<String> = blocks
        .iter()
        .map(|b| {
            let b = if b.starts_with("template ") {
                (*b).to_owned()
            } else {
                format!("template {b}")
            };
            if b.lines().any(|l| l.starts_with("slots ")) {
                b
            } else {
                format!("{b}\nslots none")
            }
        })
        .collect();
    write_shapes_file(&(text.join("\n\n") + "\n"))
}

/// A kit's notes without its refuges block (W-14 stage 2, spec §5c *The
/// refuges in the kit notes*): the block opens "this card holds " and sits
/// right before the first of AT72, AT52 and AT73 the kit prints, so a test
/// that pins what ends the notes reads them with the block taken out (the
/// block's own lines are `w14s2_cli.rs`' rows). Panics when the block is
/// absent or not followed by one of those lines.
pub fn without_refuges(notes: &[String]) -> Vec<String> {
    let at = notes
        .iter()
        .position(|l| l.starts_with("this card holds "))
        .unwrap_or_else(|| panic!("no refuges block in:\n{}", notes.join("\n")));
    let end = notes[at..]
        .iter()
        .position(|l| {
            l.starts_with("Yearly: run `mr export`")
                || l.starts_with("If any plate or signer of yours is lost or stolen")
                || l.contains("'s journal is kept with ")
        })
        .unwrap_or_else(|| {
            panic!(
                "no AT72, AT52 or AT73 after the block in:\n{}",
                notes.join("\n")
            )
        });
    let mut v = notes[..at].to_vec();
    v.extend_from_slice(&notes[at + end..]);
    v
}

/// Strings of `v`.
pub fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// Runs `mr` with `args`.
pub fn run(args: &[String]) -> Output {
    mr(args)
}

/// A card a fixture `create` made.
#[derive(Debug, Clone)]
pub struct Made {
    /// The `create` arguments.
    pub args: Vec<String>,
    /// Its stdout.
    pub stdout: String,
    /// Its stderr.
    pub stderr: String,
    /// The card's strings.
    pub strings: Vec<String>,
    /// Its card digest, 16 hex digits.
    pub digest: String,
    /// Its set id, 16 hex digits.
    pub set_id: String,
}

impl Made {
    /// The card as one flag value (`--card`, `--addendum-to`,
    /// `--supersedes`, `--sibling`): its strings joined by one space.
    pub fn value(&self) -> String {
        self.strings.join(" ")
    }

    /// The card decoded.
    pub fn card(&self) -> mr_codec::card::Card {
        mr_codec::chunked::decode_strings(&self.strings, NET).expect("the card decodes")
    }

    /// Stdout's lines.
    pub fn lines(&self) -> Vec<String> {
        self.stdout.lines().map(str::to_owned).collect()
    }

    /// Kit `name`'s block: the lines after "kit \<name\> (" up to the next
    /// line that does not start with two spaces.
    pub fn kit(&self, name: &str) -> Vec<String> {
        let head = format!("kit {name} (");
        let ls = self.lines();
        let at = ls
            .iter()
            .position(|l| l.starts_with(&head))
            .unwrap_or_else(|| panic!("no kit {name} in:\n{}", self.stdout));
        ls[at + 1..]
            .iter()
            .take_while(|l| l.starts_with("  "))
            .cloned()
            .collect()
    }

    /// Kit `name`'s notes: its block's lines after "  notes:", each with
    /// its four-space indent removed.
    pub fn notes(&self, name: &str) -> Vec<String> {
        let k = self.kit(name);
        let at = k
            .iter()
            .position(|l| l == "  notes:")
            .unwrap_or_else(|| panic!("kit {name} has no notes"));
        k[at + 1..]
            .iter()
            .map(|l| l.strip_prefix("    ").unwrap_or(l).to_owned())
            .collect()
    }

    /// The `--seat-check` values kit `name`'s block gives (sheet and
    /// notes), in order, each `<set-id>:@<i>=sc:<x>`.
    pub fn seat_checks(&self, name: &str) -> Vec<String> {
        let mut v = Vec::new();
        for l in self.kit(name) {
            let mut rest = l.as_str();
            while let Some(at) = rest.find("`--seat-check ") {
                let tail = &rest[at + "`--seat-check ".len()..];
                let end = tail.find('`').expect("a closed value");
                let x = tail[..end].to_owned();
                if is_seat_check(&x) && !v.contains(&x) {
                    v.push(x);
                }
                rest = &tail[end..];
            }
        }
        v
    }

    /// Kit `name`'s `--seat-check` values as arguments.
    pub fn seat_check_args(&self, name: &str) -> Vec<String> {
        self.seat_checks(name)
            .into_iter()
            .flat_map(|x| ["--seat-check".to_owned(), x])
            .collect()
    }

    /// The `mk encode …` command of this card's stdout line beginning
    /// `prefix` (e.g. "kit mk1 plate for seat @0:"), between its first
    /// pair of backticks.
    pub fn mk_line(&self, prefix: &str) -> String {
        let l = self
            .lines()
            .into_iter()
            .find(|l| l.starts_with(prefix))
            .unwrap_or_else(|| panic!("no line {prefix:?} in:\n{}", self.stdout));
        let a = l.find('`').expect("a command") + 1;
        let b = a + l[a..].find('`').expect("a closed command");
        l[a..b].to_owned()
    }

    /// The mk1 plate the "kit mk1 plate for seat @\<seat\>:" line's command
    /// prints, as one `--keys` value (its strings joined by a space).
    pub fn plate(&self, seat: u8) -> String {
        plate_of(&self.mk_line(&format!("kit mk1 plate for seat @{seat}:")))
    }
}

/// The plate `mk encode` prints for `cmd` (`mk encode --xpub X
/// [--origin-fingerprint F | --privacy-preserving] --origin-path "P"
/// --tie T … | --untied`; XPUB filled), computed in process with mk-codec,
/// its strings joined by a space.
pub fn plate_of(cmd: &str) -> String {
    let w: Vec<&str> = cmd.split_whitespace().collect();
    assert_eq!(&w[..2], ["mk", "encode"], "{cmd}");
    let mut xpub = None;
    let mut fpr = None;
    let mut path = None;
    let (mut ties, mut untied) = (Vec::new(), false);
    let mut i = 2;
    while i < w.len() {
        match w[i] {
            "--xpub" => xpub = Some(w[i + 1].parse::<bitcoin::bip32::Xpub>().expect("xpub")),
            "--origin-fingerprint" => {
                fpr = Some(w[i + 1].parse::<bitcoin::bip32::Fingerprint>().expect("fp"))
            }
            "--origin-path" => {
                path = Some(
                    w[i + 1]
                        .trim_matches('"')
                        .parse::<bitcoin::bip32::DerivationPath>()
                        .expect("path"),
                )
            }
            "--tie" => {
                let h = w[i + 1];
                let b: Vec<u8> = (0..4)
                    .map(|k| u8::from_str_radix(&h[2 * k..2 * k + 2], 16).expect("hex"))
                    .collect();
                ties.push([b[0], b[1], b[2], b[3]]);
            }
            "--privacy-preserving" => {
                i += 1;
                continue;
            }
            "--untied" => {
                assert!(!untied, "--untied twice in {cmd}");
                untied = true;
                i += 1;
                continue;
            }
            x => panic!("unexpected {x} in {cmd}"),
        }
        i += 2;
    }
    assert_eq!(
        ties.is_empty(),
        untied,
        "--tie or --untied, not both: {cmd}"
    );
    let kc = mk_codec::KeyCard::new(ties, fpr, path.expect("a path"), xpub.expect("an xpub"));
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// `plate`'s key, fingerprint and path on a plate that names no wallet.
pub fn untied_of(plate: &str) -> String {
    let c = mk_codec::decode(&plate.split(' ').collect::<Vec<_>>()).expect("a plate");
    let kc = mk_codec::KeyCard::new(Vec::new(), c.origin_fingerprint, c.origin_path, c.xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// Runs `mr create` with `args`, then `--network testnet` unless given,
/// `--no-other-cards-on-these-paths` unless a `--sibling` is given, and the
/// tip, with [`DEVICE`] on stdin: the output, unchecked.
pub fn create_output(args: &[String]) -> Output {
    create_output_after(args, "")
}

/// [`create_output`] with `before` on stdin ahead of [`DEVICE`]: the
/// answers of each `--passphrase N=-` (the passphrase, twice), in flag
/// order.
pub fn create_output_after(args: &[String], before: &str) -> Output {
    let mut a = vec!["create".to_owned()];
    a.extend(args.iter().cloned());
    if !args.iter().any(|x| x == "--network") {
        a.extend(s(&["--network", "testnet"]));
    }
    if !args.iter().any(|x| x == "--sibling") {
        a.push("--no-other-cards-on-these-paths".to_owned());
    }
    a.extend(tip_args("testnet"));
    run_with_stdin(&a, &format!("{before}{DEVICE}"))
}

/// [`create_output`], asserted to exit 0, read as a [`Made`].
pub fn create(args: &[String]) -> Made {
    create_after(args, "")
}

/// [`create_output_after`], asserted to exit 0, read as a [`Made`].
pub fn create_after(args: &[String], before: &str) -> Made {
    let o = create_output_after(args, before);
    made_from(args, &o)
}

/// A successful run's card read as a [`Made`] (`args` as given).
pub fn made_from(args: &[String], o: &Output) -> Made {
    assert_eq!(o.status.code(), Some(0), "run {args:?}:\n{}", all(o));
    let strings = card_strings(o);
    let c = mr_codec::chunked::decode_strings(&strings, NET).expect("the made card decodes");
    Made {
        args: args.to_vec(),
        stdout: out(o),
        stderr: err(o),
        strings,
        digest: c.digest().to_hex(),
        set_id: c.set_id().to_hex(),
    }
}

/// `--role` arguments of `roles`.
pub fn roles(rs: &[&str]) -> Vec<String> {
    rs.iter()
        .flat_map(|r| ["--role".to_owned(), (*r).to_owned()])
        .collect()
}

/// N's roles: alice creator:B, bob heir:C, carol cosigner:F.
pub const N_ROLES: [&str; 3] = ["alice=creator:B", "bob=heir:C", "carol=cosigner:F"];
/// A's roles: N's and dan cosigner:G.
pub const A_ROLES: [&str; 4] = [
    "alice=creator:B",
    "bob=heir:C",
    "carol=cosigner:F",
    "dan=cosigner:G",
];

/// A2's roles: A's, with alice creator:B,G (she holds A2's seat @3).
pub const A2_ROLES: [&str; 4] = [
    "alice=creator:B,G",
    "bob=heir:C",
    "carol=cosigner:F",
    "dan=cosigner:G",
];
/// AX's roles: N's, with alice creator:B,F (she holds AX's seat @2).
pub const AX_ROLES: [&str; 3] = ["alice=creator:B,F", "bob=heir:C", "carol=cosigner:F"];

/// N's command's arguments (TRACE fixture N), `extra` appended.
pub fn n_args(extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    a.extend(roles(&N_ROLES));
    a.push("--hot-cold-seed".to_owned());
    a.extend(s(extra));
    a
}

/// Fixture N (first card; K = 2, S_total 18, room 16).
pub fn n() -> Made {
    create(&n_args(&[]))
}

/// Fixture NP: N's command with `--no-fingerprints` and
/// `--accept-typed-letter @0 @1 @2`.
pub fn np() -> Made {
    create(&n_args(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ]))
}

/// Fixture X (another set's first card): N's command with seeds K, L, M.
pub fn x() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "K,L,M",
        "--keys",
    ]);
    a.extend([key('K', 0, 0), key('L', 1, 0), key('M', 2, 0)]);
    a.extend(roles(&[
        "alice=creator:K",
        "bob=heir:L",
        "carol=cosigner:M",
    ]));
    a.push("--hot-cold-seed".to_owned());
    create(&a)
}

/// A's command's arguments on `parent` (TRACE fixture A), `extra` appended.
pub fn a_args(parent: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--addendum-to",
        &parent.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('G', 3, 0)]);
    a.extend(roles(&A_ROLES));
    a.extend(s(extra));
    a
}

/// Fixture A (addendum of N: σ_base 2, n_new 1, m 4).
pub fn a(n: &Made) -> Made {
    create(&a_args(n, &[]))
}

/// Fixture AP: A's command with `--addendum-to NP`.
pub fn ap(np: &Made) -> Made {
    create(&a_args(np, &[]))
}

/// A2's command's arguments: `--addendum-to <parent> --card <a>`.
pub fn a2_args(parent: &Made, a: &Made, extra: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--addendum-to",
        &parent.value(),
        "--card",
        &a.value(),
        "--shapes",
        &shapes(&["wsh(multi(2,@1,@3))"]),
        "--keys",
    ]);
    v.extend([key('C', 1, 0), key('G', 3, 0)]);
    v.extend(roles(&A2_ROLES));
    v.extend(s(extra));
    v
}

/// Fixture A2 (σ_base 3, n_new 0): alice holds seat @3's letter G, so the
/// run needs no consent.
pub fn a2(n: &Made, a: &Made) -> Made {
    create(&a2_args(n, a, &[]))
}

/// Fixture A2P: A2's command with `--addendum-to NP --card AP`.
pub fn a2p(np: &Made, ap: &Made) -> Made {
    create(&a2_args(np, ap, &[]))
}

/// AX's command's arguments on `n` (made without A; overlaps A).
pub fn ax_args(n: &Made) -> Vec<String> {
    let mut v = s(&[
        "--addendum-to",
        &n.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@1,@2))"]),
        "--keys",
    ]);
    v.extend([key('C', 1, 0), key('F', 2, 0)]);
    v.extend(roles(&AX_ROLES));
    v
}

/// Fixture AX (made without A; overlaps A).
pub fn ax(n: &Made) -> Made {
    create(&ax_args(n))
}

/// S's command's arguments on `n` with the chain flags `chain` (TRACE: S
/// takes `--no-other-addenda`; SA `--card A`), `extra` appended.
pub fn s_args(n: &Made, chain: &[String], role_b: &str, extra: &[&str]) -> Vec<String> {
    let mut v = s(&["--supersedes", &n.value()]);
    v.extend(chain.iter().cloned());
    v.extend(s(&[
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('H', 2)),
        "--keys",
    ]));
    v.extend([key('B', 0, 0), key('C', 1, 0), key('H', 2, 1)]);
    v.extend(roles(&["alice=creator:B", role_b, "carol=cosigner:H"]));
    v.push("--hot-cold-seed".to_owned());
    v.extend(s(extra));
    v
}

/// Fixture S (carry-over successor of N; seat @2 letter H, round 1).
pub fn s_(n: &Made) -> Made {
    create(&s_args(n, &s(&["--no-other-addenda"]), "bob=heir:C", &[]))
}

/// Fixture SE: S with `--role erin=heir:C` in place of `--role bob=heir:C`;
/// asserts its strings equal `s`'s.
pub fn se(n: &Made, s_card: &Made) -> Made {
    let m = create(&s_args(n, &s(&["--no-other-addenda"]), "erin=heir:C", &[]));
    assert_eq!(m.strings, s_card.strings, "SE's strings equal S's");
    m
}

/// Fixture SA: S with `--card A`, `@3=G3r0` and `--role dan=cosigner:G`.
pub fn sa(n: &Made, a: &Made) -> Made {
    let mut v = s(&["--supersedes", &n.value(), "--card", &a.value()]);
    v.extend(s(&[
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('H', 2)),
        "--keys",
    ]));
    v.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('H', 2, 1),
        key('G', 3, 0),
    ]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:H",
        "dan=cosigner:G",
    ]));
    v.push("--hot-cold-seed".to_owned());
    create(&v)
}

/// R's command's arguments (room successor of `n`), `extra` appended.
pub fn r_args(n: &Made, extra: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &shapes(&N_BLOCKS),
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('C', 1, 1), key('F', 2, 1)]);
    v.extend(roles(&N_ROLES));
    v.push("--hot-cold-seed".to_owned());
    v.extend(s(extra));
    v
}

/// Fixture R (room successor of N; every seat round 1).
pub fn r(n: &Made) -> Made {
    create(&r_args(n, &[]))
}

/// Fixture N1P (one seat, no Fingerprints TLV).
pub fn n1p() -> Made {
    let mut v = s(&[
        "--shapes",
        &shapes(&["wsh(pk(@0))"]),
        "--seat-map",
        "B",
        "--keys",
    ]);
    v.push(key('B', 0, 0));
    v.extend(roles(&["alice=creator:B"]));
    v.extend(s(&["--no-fingerprints", "--accept-typed-letter", "@0"]));
    create(&v)
}

/// Fixture S1P (carry-over successor of N1P; seat @0 letter H, round 1).
pub fn s1p(n1p: &Made) -> Made {
    let mut v = s(&[
        "--supersedes",
        &n1p.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", word1('H', 0)),
        "--keys",
    ]);
    v.push(key('H', 0, 1));
    v.extend(roles(&["alice=creator:H"]));
    create(&v)
}

/// HN's shapes: journey J4's two blocks.
pub fn hn_shapes() -> String {
    shapes(&[J1_TEMPLATE, J4_SHAPE_1])
}

/// HN's command's arguments (hot seat @2, child 24/0 of B), the roles
/// `rs`, `extra` appended.
pub fn hn_args(rs: &[&str], extra: &[&str]) -> Vec<String> {
    let mut v = s(&[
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
        "--seeds",
        &words('B', 0),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(roles(rs));
    v.extend(s(extra));
    v
}

/// HN's roles.
pub const HN_ROLES: [&str; 2] = ["alice=creator:B,D", "bob=heir:D"];
/// HNE's roles: HN's, erin cosigner:D,hot, eve cosigner:hot.
pub const HNE_ROLES: [&str; 4] = [
    "alice=creator:B,D",
    "bob=heir:D",
    "erin=cosigner:D,hot",
    "eve=cosigner:hot",
];

/// Fixture HN.
pub fn hn() -> Made {
    create(&hn_args(&HN_ROLES, &[]))
}

/// Fixture HNE; asserts its strings equal `hn`'s.
pub fn hne(hn: &Made) -> Made {
    let m = create(&hn_args(&HNE_ROLES, &[]));
    assert_eq!(m.strings, hn.strings, "HNE's strings equal HN's");
    m
}

/// Fixture HS's arguments (HN with the hot parent E, which fills no seat),
/// the roles `rs` (HS's own: `alice=creator:B,D,E`, `bob=heir:D`).
pub fn hs_args(rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--shapes",
        &hn_shapes(),
        "--seat-map",
        "B,D,hot",
        "--hot-child",
        "E:24",
        "--hot",
        "@2",
        "--first-hot-child",
        "E",
        "--seeds",
        &words('E', NO_SEAT),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(roles(rs));
    v
}

/// Fixture HS: HN with the hot parent E, which fills no seat.
pub fn hs() -> Made {
    create(&hs_args(&["alice=creator:B,D,E", "bob=heir:D"]))
}

/// HN1's command's arguments (`fj1_hot_at80_flags_run`'s `--seeds` run)
/// on `hn`, the roles `rs`.
pub fn hn1_args(hn: &Made, rs: &[&str], extra: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--supersedes",
        &hn.value(),
        "--no-other-addenda",
        "--replace",
        "@2",
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(s(&["--hot-child", "B:24", "--seeds", &words('B', 0)]));
    v.extend(roles(rs));
    v.extend(s(extra));
    v
}

/// Fixture HN1.
pub fn hn1(hn: &Made) -> Made {
    create(&hn1_args(hn, &HN_ROLES, &[]))
}

/// Fixture HN1E; asserts its strings equal `hn1`'s.
pub fn hn1e(hn: &Made, hn1: &Made) -> Made {
    let m = create(&hn1_args(hn, &HNE_ROLES, &[]));
    assert_eq!(m.strings, hn1.strings, "HN1E's strings equal HN1's");
    m
}

/// The start of `verify`'s passing line that names the seats no plate, record
/// or seed was compared at, before " seat @1" or " seats @1, @2".
pub const NO_KEY_AT: &str = "verify: passed, but no plate, record or seed was compared at";

/// AH's command's arguments (addendum of HN), `extra` appended.
pub fn ah_args(hn: &Made, extra: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--addendum-to",
        &hn.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('G', 3, 0)]);
    v.extend(roles(&[
        "alice=creator:B,D",
        "bob=heir:D",
        "dan=cosigner:G",
    ]));
    // @0 spends alone on HN and sits in a quorum here.
    v.push("--hot-cold-seed".to_owned());
    v.extend(s(extra));
    v
}

/// Fixture AH (addendum of HN; HN is two strings).
pub fn ah(hn: &Made) -> Made {
    assert_eq!(hn.strings.len(), 2, "HN reads as 2 strings");
    create(&ah_args(hn, &[]))
}

/// The hot children: X0 and X1 (B's 24/0 and 24/1), Y0 (E's 24/0); each
/// asserted to differ from the seeds B, C, D, E, F, G, H, J and K at their
/// TRACE seats (a collision fails the fixture).
pub fn hot_children() -> (Seed, Seed, Seed) {
    let b = seed('B', 0);
    let x0 = child(&b, 0);
    let x1 = child(&b, 1);
    let y0 = child(&seed('E', NO_SEAT), 0);
    let others = [
        seed('B', 0),
        seed('C', 1),
        seed('D', 1),
        seed('E', NO_SEAT),
        seed('F', 2),
        seed('G', 3),
        seed('H', 2),
        seed('J', 2),
        seed('K', 0),
    ];
    for c in [&x0, &x1, &y0] {
        for o in &others {
            assert!(!c.same_seed(o), "a hot child collides with a fixture seed");
        }
    }
    // A new seed a row gives HN (A at @0, K at @1) must be fresh on HN,
    // which names X0's letter; HS's new parent J must be fresh on HS,
    // which names Y0's letter (J1 plan review r1 s4-6 I-2).
    for l in ['A', 'K'] {
        assert_ne!(
            x0.letter(),
            l as u8 - b'A',
            "X0's letter is a new seed's on HN"
        );
    }
    assert_ne!(y0.letter(), b'J' - b'A', "Y0's letter is HS's new parent's");
    (x0, x1, y0)
}

/// A filled seat-check value `<16 hex>:@<i>=sc:<32 hex in groups of 4>`
/// (a note's placeholder form, such as `<set-id>:@I=sc:X`, is not one).
pub fn is_seat_check(x: &str) -> bool {
    let Some((id, rest)) = x.split_once(":@") else {
        return false;
    };
    let Some((seat, sc)) = rest.split_once("=sc:") else {
        return false;
    };
    id.len() == 16
        && id.bytes().all(|b| b.is_ascii_hexdigit())
        && !seat.is_empty()
        && seat.bytes().all(|b| b.is_ascii_digit())
        && sc.len() == 39
        && sc.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// `cmd` split into arguments by POSIX shell quoting: whitespace
/// separates words; a double-quoted run is one word part (`\"` and `\\`
/// inside it read as `"` and `\`); a single-quoted run is one word part,
/// verbatim. A printed command is split with this before it is run.
pub fn shell_words(cmd: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut w = String::new();
    let mut started = false;
    let mut it = cmd.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                started = true;
                while let Some(d) = it.next() {
                    match d {
                        '"' => break,
                        '\\' if matches!(it.peek(), Some('"') | Some('\\')) => {
                            w.push(it.next().expect("escaped"));
                        }
                        d => w.push(d),
                    }
                }
            }
            '\'' => {
                started = true;
                for d in it.by_ref() {
                    if d == '\'' {
                        break;
                    }
                    w.push(d);
                }
            }
            c if c.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut w));
                    started = false;
                }
            }
            c => {
                started = true;
                w.push(c);
            }
        }
    }
    if started {
        words.push(w);
    }
    words
}

/// The first backticked command of the stdout line of `made` that begins
/// with `prefix`, split by [`shell_words`].
pub fn printed_command(made: &Made, prefix: &str) -> Vec<String> {
    shell_words(&made.mk_line(prefix))
}

/// A hot child's `--hot-key` records: at its four account paths
/// (m/86'/1'/0', m/84'/1'/0', m/49'/1'/0', m/44'/1'/0', in that order),
/// then at `seat_path`, as `jf7_rr.rs`'s `hot_keys` builds them.
pub fn hot_key_records(child: &Seed, seat_path: &str) -> Vec<String> {
    [
        "m/86'/1'/0'",
        "m/84'/1'/0'",
        "m/49'/1'/0'",
        "m/44'/1'/0'",
        seat_path,
    ]
    .iter()
    .map(|p| record_of_(child, p, NET))
    .collect()
}

/// Fixture X2 (`fj1_hot_at85_compromised_forms` (ii)): another set's
/// first card holding child B/24/3 of B, made with `--sibling HN`;
/// asserts its child entry is B/24/3.
pub fn x2(hn: &Made) -> Made {
    let mut v = s(&["--shapes", &hn_shapes(), "--seat-map", "K,L,hot", "--keys"]);
    v.extend([key('K', 0, 0), key('L', 1, 0)]);
    v.extend(s(&[
        "--hot",
        "@2",
        "--hot-child",
        "B:24",
        "--seeds",
        &words('B', 0),
        "--retire-child",
        "B/24/2",
        "--sibling",
        &hn.value(),
    ]));
    v.extend(roles(&["alice=creator:K,L,B"]));
    let m = create(&v);
    holds(&m.stdout, "child 24/3 of seed B");
    m
}

/// The full text of `o` (stdout then stderr).
pub fn text(o: &Output) -> String {
    all(o)
}

/// Asserts `o` exited `want`.
#[track_caller]
pub fn exit(o: &Output, want: i32) {
    assert_eq!(o.status.code(), Some(want), "exit, in:\n{}", all(o));
}

/// The lines of `t`.
pub fn lines(t: &str) -> Vec<String> {
    t.lines().map(str::to_owned).collect()
}

/// Asserts some line of `t` is exactly `line`.
pub fn has_line(t: &str, line: &str) {
    assert!(t.lines().any(|l| l == line), "no line {line:?} in:\n{t}");
}

/// Asserts `t` contains `part`.
pub fn holds(t: &str, part: &str) {
    assert!(t.contains(part), "no {part:?} in:\n{t}");
}

/// Asserts `t` does not contain `part`.
pub fn lacks(t: &str, part: &str) {
    assert!(!t.contains(part), "{part:?} found in:\n{t}");
}

/// Asserts a clap argument-conflict usage error (exit 2).
pub fn clap_conflict(o: &Output) {
    exit(o, 64);
    holds(&err(o), "cannot be used with");
}

/// N's blocks with block 0 given an epoch axis (`epochs`, `delta-blocks
/// 52560`, `anchor-height 1000000`): a first card's `--horizon` needs an
/// epoch axis (`create.rs:2261-2265`), which N's blocks lack (J1 plan Q3).
pub const NT_BLOCKS: [&str; 2] = [
    "template wsh(multi(2,@0,@1,@2))\nslots none\nepochs\ndelta-blocks 52560\nanchor-height 1000000",
    "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))",
];

/// NT's command's arguments: N's with `NT_BLOCKS`, `--horizon 20` and
/// `--bundle-account B:84:0`, `extra` appended.
pub fn nt_args(extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--shapes",
        &shapes(&NT_BLOCKS),
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    a.extend(roles(&N_ROLES));
    a.extend(s(&[
        "--hot-cold-seed",
        "--horizon",
        "20",
        "--bundle-account",
        "B:84:0",
    ]));
    a.extend(s(extra));
    a
}

/// Fixture NT (N with an epoch axis, horizon 20 and one bundle account;
/// J1 plan Q3 and Q15).
pub fn nt() -> Made {
    create(&nt_args(&[]))
}

/// A's block with an epoch axis of Δ = 26,280 blocks, half NT's (J1 plan
/// Q15, case 1: fixture AQ).
pub const AQ_BLOCK: &str = "wsh(multi(2,@0,@3))\nepochs\ndelta-blocks 26280\nanchor-height 1000000";

/// A's block with an epoch axis of Δ = 52,560 blocks (J1 plan Q15, case 2:
/// fixture AE).
pub const AE_BLOCK: &str = "wsh(multi(2,@0,@3))\nepochs\ndelta-blocks 52560\nanchor-height 1000000";

/// `args` with the value after `--shapes` replaced by a `--shapes` file of
/// `blocks`.
pub fn with_shapes(args: Vec<String>, blocks: &[&str]) -> Vec<String> {
    let at = args
        .iter()
        .position(|x| x == "--shapes")
        .expect("a --shapes flag")
        + 1;
    let mut a = args;
    a[at] = shapes(blocks);
    a
}

/// Fixture AQ (J1 plan Q15, case 1): A's command with `--addendum-to NT`
/// and its block `AQ_BLOCK`.
pub fn aq(nt: &Made) -> Made {
    create(&with_shapes(a_args(nt, &[]), &[AQ_BLOCK]))
}

/// Fixture AE (J1 plan Q15, case 2): A's command on N with its block
/// `AE_BLOCK`.
pub fn ae(n: &Made) -> Made {
    create(&with_shapes(a_args(n, &[]), &[AE_BLOCK]))
}

/// Fixture HSP: HS's command with `--no-fingerprints` and
/// `--accept-typed-letter @0 @1` (no Fingerprints TLV, the hot parent E
/// fills no seat; row `fj1_hot_room_keeps_unconfirmed_child_then_runs`, J1 plan
/// Q8 = A). One string.
pub fn hsp() -> Made {
    let mut v = s(&[
        "--shapes",
        &hn_shapes(),
        "--seat-map",
        "B,D,hot",
        "--hot-child",
        "E:24",
        "--hot",
        "@2",
        "--first-hot-child",
        "E",
        "--seeds",
        &words('E', NO_SEAT),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(roles(&["alice=creator:B,D,E", "bob=heir:D"]));
    v.extend(s(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ]));
    create(&v)
}

/// The fixture tip (`--height`, `--time`) as arguments.
pub fn tip() -> Vec<String> {
    tip_args("testnet")
}

/// A command line under construction: the verb, then whatever the row
/// writes, in the order it writes it (the CLI rows of `fj1_read`,
/// `fj1_gate`, `fj1_add`, `fj1_succ`, `fj1_hot` and `fj1_kits`).
#[derive(Debug, Clone)]
pub struct Cmd(pub Vec<String>);

impl Cmd {
    /// `mr <verb>`.
    pub fn new(verb: &str) -> Self {
        Cmd(vec![verb.to_owned()])
    }

    /// Appends `a`, each one argument.
    pub fn with(mut self, a: &[&str]) -> Self {
        self.0.extend(a.iter().map(|x| (*x).to_owned()));
        self
    }

    /// Appends `a`, each one argument.
    pub fn vals(mut self, a: &[String]) -> Self {
        self.0.extend(a.iter().cloned());
        self
    }

    /// Appends `card`'s strings, one argument each (a card given
    /// positionally).
    pub fn card(self, card: &Made) -> Self {
        self.vals(&card.strings)
    }

    /// Appends `--card <card>` (one value, the strings joined by a space).
    pub fn flag_card(self, card: &Made) -> Self {
        self.with(&["--card", &card.value()])
    }

    /// Appends `--network testnet`.
    pub fn net(self) -> Self {
        self.with(&["--network", "testnet"])
    }

    /// Appends the fixture tip.
    pub fn tip(self) -> Self {
        let t = tip();
        self.vals(&t)
    }

    /// Appends `--seeds` and one quoted value per seed words string; none
    /// for an empty slice (the run is then given no `--seeds`).
    pub fn seeds(self, seeds: &[String]) -> Self {
        if seeds.is_empty() {
            return self;
        }
        self.with(&["--seeds"]).vals(seeds)
    }

    /// Appends `--keys` and one value per key.
    pub fn keys(self, keys: &[String]) -> Self {
        self.with(&["--keys"]).vals(keys)
    }

    /// Appends one `--seat-check <v>` per value.
    pub fn checks(mut self, values: &[String]) -> Self {
        for v in values {
            self.0.push("--seat-check".to_owned());
            self.0.push(v.clone());
        }
        self
    }

    /// Runs it.
    pub fn go(&self) -> Output {
        run(&self.0)
    }

    /// Runs it with `stdin` as its standard input.
    pub fn go_stdin(&self, stdin: &str) -> Output {
        run_with_stdin(&self.0, stdin)
    }
}

/// Every filled `--seat-check` value a `create` run's stdout prints (sheets
/// and notes), keyed by (set id, seat), the value the whole
/// `<set-id>:@<i>=sc:<x>` argument (J1 plan step 8, rows homed at X).
pub fn sheet_values(stdout: &str) -> std::collections::BTreeMap<(String, u8), String> {
    let mut m = std::collections::BTreeMap::new();
    for l in stdout.lines() {
        let mut rest = l;
        while let Some(at) = rest.find("`--seat-check ") {
            let tail = &rest[at + "`--seat-check ".len()..];
            let end = tail.find('`').expect("a closed value");
            let x = &tail[..end];
            if is_seat_check(x) {
                let (id, r) = x.split_once(":@").expect("a set id");
                let seat: u8 = r
                    .split_once('=')
                    .expect("a seat")
                    .0
                    .parse()
                    .expect("a seat number");
                m.entry((id.to_owned(), seat))
                    .or_insert_with(|| x.to_owned());
            }
            rest = &tail[end..];
        }
    }
    m
}

/// The value `sheet_values` holds for `card`'s seat `seat`.
pub fn sheet_value(card: &Made, seat: u8) -> String {
    sheet_values(&card.stdout)
        .remove(&(card.set_id.clone(), seat))
        .unwrap_or_else(|| panic!("no seat-check value for seat @{seat} in:\n{}", card.stdout))
}

/// N with `--room 0` (TRACE's "N0", the room-0 card; J1 plan review r4 M-8).
pub fn n_room0() -> Made {
    create(&n_args(&["--room", "0"]))
}

/// Stderr's lines.
pub fn stderr_lines(o: &Output) -> Vec<String> {
    err(o).lines().map(str::to_owned).collect()
}

/// Asserts stderr is exactly `want`, one line each.
pub fn stderr_is(o: &Output, want: &[String]) {
    assert_eq!(stderr_lines(o), want, "stderr, in:\n{}", all(o));
}

/// Stderr's lines but for the "seed N read as <language>: <words>" lines (a
/// line starting "seed " and containing " read as ").
pub fn stderr_lines_but_seed_prints(o: &Output) -> Vec<String> {
    stderr_lines(o)
        .into_iter()
        .filter(|l| !(l.starts_with("seed ") && l.contains(" read as ")))
        .collect()
}

/// Stderr's first line other than a seed print (STOP 5 ruling).
pub fn first_line_but_seed_prints(o: &Output) -> Option<String> {
    stderr_lines_but_seed_prints(o).into_iter().next()
}

/// Like `stderr_is`, but the "seed N read as <language>: <words>" lines (a
/// line starting "seed " and containing " read as ") are left out first.
pub fn stderr_is_but_seed_prints(o: &Output, want: &[String]) {
    let got = stderr_lines_but_seed_prints(o);
    assert_eq!(got, want, "stderr but for the seed prints, in:\n{}", all(o));
}

/// `args` with every argument equal to `from` replaced by `to`.
pub fn swap(args: Vec<String>, from: &str, to: &str) -> Vec<String> {
    args.into_iter()
        .map(|x| if x == from { to.to_owned() } else { x })
        .collect()
}

/// `args` without `flag` and the `values` arguments after it.
pub fn drop_flag(args: Vec<String>, flag: &str, values: usize) -> Vec<String> {
    let at = args
        .iter()
        .position(|x| x == flag)
        .unwrap_or_else(|| panic!("no {flag} in {args:?}"));
    let mut a = args;
    a.drain(at..=at + values);
    a
}

/// The address a successful `address` run prints: the last word of its
/// stdout line beginning "address (".
pub fn address_of(o: &Output) -> String {
    out(o)
        .lines()
        .find(|l| l.starts_with("address ("))
        .unwrap_or_else(|| panic!("no address line in:\n{}", all(o)))
        .rsplit(' ')
        .next()
        .expect("an address")
        .to_owned()
}

/// Receive address 0 of the member whose template (in card seats) is
/// `template`, each `@<i>` replaced by `keys`' record of seat i followed by
/// `/<chain;chain+1>/*`, derived with miniscript (`fj1_add_member_chain_formula`).
pub fn derive_receive0(template: &str, keys: &[(u8, String)], chain: u32) -> String {
    use miniscript::{Descriptor, DescriptorPublicKey};
    let b = template.as_bytes();
    let mut desc = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'@' {
            let mut j = i + 1;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let seat: u8 = template[i + 1..j].parse().expect("a seat");
            let rec = &keys
                .iter()
                .find(|(x, _)| *x == seat)
                .unwrap_or_else(|| panic!("no key for @{seat}"))
                .1;
            desc.push_str(&format!("{rec}/<{chain};{}>/*", chain + 1));
            i = j;
        } else {
            desc.push(b[i] as char);
            i += 1;
        }
    }
    let d: Descriptor<DescriptorPublicKey> = desc.parse().unwrap_or_else(|e| panic!("{desc}: {e}"));
    let singles = d.into_single_descriptors().expect("a multipath descriptor");
    singles[0]
        .derive_at_index(0)
        .expect("index 0")
        .address(miniscript::bitcoin::Network::Testnet)
        .expect("an address")
        .to_string()
}

/// The arguments of an addendum of `base` (with `cards` given by `--card`,
/// else `--no-other-addenda`) whose one block is `wsh(multi(2,@keep,@s…))`
/// over the kept seat `keep` (letter, seat) and the new seats `seats`
/// (letter, seat; word 1 and key at round 0 each), `roles` its roles
/// (`fj1_add_no_free_letter_refused`'s chain, and the hot rows' over HS).
pub fn add_seats_args(
    base: &Made,
    cards: &[&Made],
    keep: (char, u8),
    seats: &[(char, u8)],
    rs: &[&str],
) -> Vec<String> {
    let mut v = s(&["--addendum-to", &base.value()]);
    if cards.is_empty() {
        v.push("--no-other-addenda".to_owned());
    }
    for c in cards {
        v.extend(s(&["--card", &c.value()]));
    }
    let mut block = format!("wsh(multi(2,@{}", keep.1);
    for (_, i) in seats {
        block.push_str(&format!(",@{i}"));
    }
    block.push_str("))");
    v.extend(s(&["--shapes", &shapes(&[&block])]));
    for (l, i) in seats {
        v.extend(s(&[
            "--word1",
            &format!("@{i}={}", word1(*l, usize::from(*i))),
        ]));
    }
    v.push("--keys".to_owned());
    v.push(key(keep.0, keep.1, 0));
    for (l, i) in seats {
        v.push(key(*l, *i, 0));
    }
    v.extend(roles(rs));
    v
}

/// The sixteen-letter chain over X (`fj1_add_no_free_letter_refused`): X
/// names K, L, M at @0 … @2; three addenda add A … E at @3 … @7, F … J at
/// @8 … @12 and N, O, P at @13 … @15.
pub fn full_chain() -> (Made, Made, Made, Made) {
    let x = x();
    let r1 = [
        "alice=creator:K,A,B,C,D,E",
        "bob=heir:L",
        "carol=cosigner:M",
    ];
    let a1 = create(&add_seats_args(
        &x,
        &[],
        ('K', 0),
        &[('A', 3), ('B', 4), ('C', 5), ('D', 6), ('E', 7)],
        &r1,
    ));
    let r2 = [
        "alice=creator:K,A,B,C,D,E,F,G,H,I,J",
        "bob=heir:L",
        "carol=cosigner:M",
    ];
    let a2 = create(&add_seats_args(
        &x,
        &[&a1],
        ('K', 0),
        &[('F', 8), ('G', 9), ('H', 10), ('I', 11), ('J', 12)],
        &r2,
    ));
    let r3 = [
        "alice=creator:K,A,B,C,D,E,F,G,H,I,J,N,O,P",
        "bob=heir:L",
        "carol=cosigner:M",
    ];
    let a3 = create(&add_seats_args(
        &x,
        &[&a1, &a2],
        ('K', 0),
        &[('N', 13), ('O', 14), ('P', 15)],
        &r3,
    ));
    (x, a1, a2, a3)
}

/// The card strings a `create` run printed.
pub fn card_strings_of(o: &Output) -> Vec<String> {
    card_strings(o)
}

/// The 65 bytes (chain code, then compressed key) of the xpub of a
/// `[fingerprint/path]xpub` record, as an md1 Pubkeys entry holds them.
pub fn xpub_bytes(record: &str) -> [u8; 65] {
    let x: bitcoin::bip32::Xpub = xpub_of(record).parse().expect("an xpub");
    let mut b = [0u8; 65];
    b[..32].copy_from_slice(x.chain_code.as_bytes());
    b[32..].copy_from_slice(&x.public_key.serialize());
    b
}

/// UK's md1: `wsh(multi(2,@0,@1,@2))` at the convention's paths, a
/// Fingerprints TLV and a Pubkeys TLV keying every seat with the xpubs of
/// B0r0, C1r0 and F2r0 (as `m13b_upgrade_keyed_md1`'s fully keyed card).
pub fn uk_md1() -> Vec<String> {
    use mr_codec::corpus_m6 as c6;
    let seeds = [seed('B', 0), seed('C', 1), seed('F', 2)];
    let decl = mr_codec::card::convention_path_decl(3, None, NET).expect("the convention");
    let mut d = c6::with_decl(&c6::raw_keyless("wsh(multi(2,@0,@1,@2))"), decl);
    d.tlv.fingerprints = Some(
        seeds
            .iter()
            .enumerate()
            .map(|(i, x)| (i as u8, x.master_fingerprint().to_bytes()))
            .collect(),
    );
    d.tlv.pubkeys = Some(
        (0..3u8)
            .map(|i| (i, xpub_bytes(&rec(['B', 'C', 'F'][usize::from(i)], i, 0))))
            .collect(),
    );
    mr_codec::card::md1_card(&d).expect("md1 card").strings
}

/// UK: `mr upgrade --network testnet --room 4` of [`uk_md1`], roles as N
/// (J1 plan review r1 I-7); it carries a Pubkeys TLV.
pub fn uk() -> Made {
    let mut a = vec!["upgrade".to_owned()];
    a.extend(uk_md1());
    a.extend(s(&[
        "--network",
        "testnet",
        "--room",
        "4",
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
        "--seat-map",
        "B,C,F",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ]));
    a.extend(roles(&N_ROLES));
    a.extend(tip());
    let o = run_with_stdin(&a, DEVICE);
    made_from(&a, &o)
}

/// The words of a printed command line: the backticked span of `line` that
/// begins with `prefix` (such as "mr address "), split by [`shell_words`],
/// without its leading "mr".
pub fn span_args(line: &str, prefix: &str) -> Vec<String> {
    let line = &crate::seeds_stdin::old_form(line);
    let at = line
        .find(&format!("`{prefix}"))
        .unwrap_or_else(|| panic!("no `{prefix}` span in:\n{line}"))
        + 1;
    let end = line[at..].find('`').expect("a closed span") + at;
    let mut w = shell_words(&line[at..end]);
    assert_eq!(w.remove(0), "mr");
    w
}

/// `words` with each argument equal to a key of `fills` replaced by that
/// key's values; a key filled with nothing also drops the `--keys` or
/// `--seeds` flag just before it (a printed command's "leaving it out").
pub fn fill(words: &[String], fills: &[(&str, Vec<String>)]) -> Vec<String> {
    let mut out_: Vec<String> = Vec::new();
    for w in words {
        match fills.iter().find(|(k, _)| *k == w) {
            Some((_, vs)) if vs.is_empty() => {
                if matches!(out_.last().map(String::as_str), Some("--keys" | "--seeds")) {
                    out_.pop();
                }
            }
            Some((_, vs)) => out_.extend(vs.iter().cloned()),
            None => out_.push(w.clone()),
        }
    }
    out_
}

/// `values` as `--seat-check <v>` pairs, flattened.
pub fn check_args(values: &[String]) -> Vec<String> {
    values
        .iter()
        .flat_map(|v| ["--seat-check".to_owned(), v.clone()])
        .collect()
}

/// The fills of a printed AT4 or AT5 command: epoch, slot, index, the
/// tip's height and time, and the kit's seeds, plates and seat checks.
pub fn kit_fills(
    seeds: &[String],
    plates: &[String],
    checks: &[String],
) -> Vec<(&'static str, Vec<String>)> {
    vec![
        ("E", s(&["0"])),
        ("S", s(&["0"])),
        ("I", s(&["0"])),
        ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
        ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
        ("KIT_SEEDS", seeds.to_vec()),
        ("KIT_PLATES", plates.to_vec()),
        ("KIT_SEAT_CHECKS", check_args(checks)),
    ]
}

/// Kit `name`'s notes in `create`'s or `upgrade`'s stdout, each without
/// its four-space indent (as `m13a_create_kits.rs`'s helper). `stdout` is a
/// fixture's `Made::stdout`, or `crate::m11_common::out(&o)` of a run.
pub fn kit_notes(stdout: &str, name: &str) -> Vec<String> {
    let ls: Vec<String> = stdout
        .replace("\r\n", "\n")
        .split('\n')
        .map(str::to_owned)
        .collect();
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name}:\n{stdout}"));
    let notes = at
        + ls[at..]
            .iter()
            .position(|l| l == "  notes:")
            .expect("notes");
    ls[notes + 1..]
        .iter()
        .take_while(|l| l.starts_with("    "))
        .map(|l| l[4..].to_owned())
        .collect()
}

/// The stdout lines of `made` that contain `needle`.
pub fn lines_with(made: &Made, needle: &str) -> Vec<String> {
    made.lines()
        .into_iter()
        .filter(|l| l.contains(needle))
        .collect()
}

/// The stdout lines of `made` that start with `prefix` (unindented: `create`'s
/// own lines, not a kit note's copy).
pub fn lines_starting(made: &Made, prefix: &str) -> Vec<String> {
    made.lines()
        .into_iter()
        .filter(|l| l.starts_with(prefix))
        .collect()
}

/// The wallet ties `create` printed for `m`'s shapes, in shape order; "not"
/// for one it does not know. A card whose shapes all have one tie: that one.
pub fn ties_of(m: &Made) -> Vec<String> {
    let l = m
        .stdout
        .lines()
        .find(|l| l.starts_with("wallet tie: "))
        .unwrap_or_else(|| panic!("no tie line in:\n{}", m.stdout));
    l["wallet tie: ".len()..]
        .split("; ")
        .next()
        .expect("the ties")
        .split(", ")
        .map(|p| p.split(' ').next().expect("a tie").to_owned())
        .collect()
}

/// `--tie <t>` for each tie, one space apart; `--untied` for none.
pub fn tie_flags(ties: &[String]) -> String {
    if ties.is_empty() {
        return "--untied".to_owned();
    }
    ties.iter()
        .map(|t| format!("--tie {t}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first backticked `mk encode …` command of `line`.
pub fn mk_cmd_of(line: &str) -> String {
    let at = line
        .find("`mk encode --xpub")
        .expect("an mk encode command")
        + 1;
    let end = line[at..].find('`').expect("a closed command") + at;
    line[at..end].to_owned()
}

/// The plate `crate::jf8_b_advice::follow` makes of `cmd` with its XPUB
/// replaced by the xpub of `record` (run under mk where mk is present, and
/// in process always), its strings joined by a space.
pub fn mk_plate(cmd: &str, record: Option<&str>) -> String {
    let cmd = match record {
        Some(r) => cmd.replace("XPUB", &xpub_of(r)),
        None => cmd.to_owned(),
    };
    crate::jf8_b_advice::follow(&cmd)
}

/// The stdout line of `made` that begins with `prefix`.
pub fn line_with_prefix(made: &Made, prefix: &str) -> String {
    made.lines()
        .into_iter()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line starting {prefix:?} in:\n{}", made.stdout))
}

/// `made`'s AT5 line for shape `k` and seat `seat`.
pub fn at5_line(made: &Made, k: usize, seat: u8) -> String {
    line_with_prefix(
        made,
        &format!("to sign for shape {k} with the signer holding seat @{seat} "),
    )
}

/// `made`'s AT4 line for shape `k` (a card of one shape names no shape).
pub fn at4_line(made: &Made, k: Option<usize>) -> String {
    let want = match k {
        Some(k) => format!("--shape {k} --epoch E"),
        None => "--epoch E".to_owned(),
    };
    made.lines()
        .into_iter()
        .find(|l| l.starts_with("no address is printed for this card yet") && l.contains(&want))
        .unwrap_or_else(|| panic!("no AT4 line for {k:?} in:\n{}", made.stdout))
}

/// The number of stdout lines of `o` that begin "address (".
pub fn address_lines(o: &Output) -> usize {
    out(o)
        .lines()
        .filter(|l| l.starts_with("address ("))
        .count()
}

/// `seed`'s `[fingerprint/path]xpub` record at `path` on testnet.
pub fn record_of(seed: &Seed, path: &str, network: Network) -> String {
    record_of_(seed, path, network)
}

/// SA's command's arguments on `n` with `a` (TRACE fixture SA), `extra`
/// appended.
pub fn sa_args(n: &Made, a: &Made, extra: &[&str]) -> Vec<String> {
    let mut v = s(&["--supersedes", &n.value(), "--card", &a.value()]);
    v.extend(s(&[
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('H', 2)),
        "--keys",
    ]));
    v.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('H', 2, 1),
        key('G', 3, 0),
    ]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:H",
        "dan=cosigner:G",
    ]));
    v.push("--hot-cold-seed".to_owned());
    v.extend(s(extra));
    v
}

/// S′: S with `--word1 @2=` the word 1 of seed J and `@2=J2r1`, roles
/// naming J (`fj1_chain_two_successors_*`).
pub fn s_prime_args(n: &Made) -> Vec<String> {
    let mut v = s_args(n, &s(&["--no-other-addenda"]), "bob=heir:C", &[]);
    v = swap(
        v,
        &format!("@2={}", word1('H', 2)),
        &format!("@2={}", word1('J', 2)),
    );
    v = swap(v, &key('H', 2, 1), &key('J', 2, 1));
    swap(v, "carol=cosigner:H", "carol=cosigner:J")
}

/// S′ (see [`s_prime_args`]).
pub fn s_prime(n: &Made) -> Made {
    create(&s_prime_args(n))
}

/// R2: a room successor of N whose shapes file holds N's block 0 and a new
/// block `template wsh(multi(2,@0,@1))`.
pub fn r2(n: &Made) -> Made {
    create(&with_shapes(
        r_args(n, &[]),
        &[N_BLOCKS[0], "wsh(multi(2,@0,@1))"],
    ))
}

/// R4: `--supersedes N --no-other-addenda --room 15 --shapes N3.shapes`,
/// N3.shapes N's blocks plus block 2 `template wsh(multi(2,@0,@1))` (S_total
/// 18); keys at round 1, roles as N.
pub fn r4(n: &Made) -> Made {
    let a = swap(r_args(n, &[]), "16", "15");
    let m = create(&with_shapes(
        a,
        &[N_BLOCKS[0], N_BLOCKS[1], "wsh(multi(2,@0,@1))"],
    ));
    assert_eq!(m.card().header.s_total(), 18, "R4's S_total");
    m
}

/// R5: a room successor of N over `wsh(multi(2,@0,@1))` and
/// `wsh(multi(2,@1,@2))`, keys at round 1, roles as N.
pub fn r5(n: &Made) -> Made {
    let mut a = with_shapes(
        r_args(n, &[]),
        &["wsh(multi(2,@0,@1))", "wsh(multi(2,@1,@2))"],
    );
    // alice holds seat @2's letter F, so refuge 1 needs no consent.
    for x in a.iter_mut() {
        if x == "alice=creator:B" {
            *x = "alice=creator:B,F".to_owned();
        }
    }
    create(&a)
}

/// SC's command's arguments: `--supersedes N --no-other-addenda --replace
/// @0 --replace @1 --replace @2 --word1 @0=B1 --word1 @1=C1 --word1 @2=F1
/// --keys @0=B0r1 @1=C1r1 @2=F2r1`, roles as N.
pub fn sc_args(n: &Made) -> Vec<String> {
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
        "--replace",
        "@1",
        "--replace",
        "@2",
        "--word1",
        &format!("@0={}", word1('B', 0)),
        "--word1",
        &format!("@1={}", word1('C', 1)),
        "--word1",
        &format!("@2={}", word1('F', 2)),
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('C', 1, 1), key('F', 2, 1)]);
    v.extend(roles(&N_ROLES));
    v.push("--hot-cold-seed".to_owned());
    v
}

/// SC: every seat replaced by its own seed (privacy replacements); its
/// strings equal R's.
pub fn sc(n: &Made, r: &Made) -> Made {
    let m = create(&sc_args(n));
    assert_eq!(m.strings, r.strings, "SC's strings equal R's");
    m
}

/// SC2: SC with seed replacements (H, J, G at @0, @1, @2).
pub fn sc2(n: &Made) -> Made {
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
        "--replace",
        "@1",
        "--replace",
        "@2",
        "--word1",
        &format!("@0={}", word1('H', 0)),
        "--word1",
        &format!("@1={}", word1('J', 1)),
        "--word1",
        &format!("@2={}", word1('G', 2)),
        "--keys",
    ]);
    v.extend([key('H', 0, 1), key('J', 1, 1), key('G', 2, 1)]);
    v.extend(roles(&[
        "alice=creator:H",
        "bob=heir:J",
        "carol=cosigner:G",
    ]));
    v.push("--hot-cold-seed".to_owned());
    create(&v)
}

/// A card's seat letters as characters.
pub fn letters_of(m: &Made) -> Vec<char> {
    m.card()
        .seat_letters
        .iter()
        .map(|&l| mr_codec::header::letter_char(l))
        .collect()
}

/// U: the journey card `upgrade-bip48`: `mr upgrade` of the owner-heir md1
/// at m/48'/1'/i'/2' per seat (test seeds A, B of tag m13b, with the md1's
/// Fingerprints TLV), `--delta-blocks 65536`, preset none, testnet; the
/// `Up` it was made from comes with it.
pub fn u() -> (Made, crate::m13b_common::Up) {
    let up = crate::m13b_common::Up::new(crate::m13b_common::OH);
    let o = up.run();
    (made_from(&up.args(), &o), up)
}

/// U's shapes file block: its template in card seats, no slots, its axis.
pub const U_BLOCK: &str =
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\nslots none\ndelta-blocks 65536";

/// The display ids `mr decode` prints for `m`'s shapes, in shape order
/// (TRACE's <idS0>, <idS1>, …): each `shape <k> (id <id>)` line of
/// `mr decode <m> --network testnet`.
pub fn shape_ids(m: &Made) -> Vec<String> {
    let o = Cmd::new("decode").card(m).net().go();
    exit(&o, 0);
    out(&o)
        .lines()
        .filter(|l| l.starts_with("shape ") && l.contains("(id "))
        .filter(|l| !l.contains(':'))
        .map(|l| {
            let at = l.find("(id ").expect("an id") + 4;
            l[at..at + 8].to_owned()
        })
        .collect()
}

/// Every descriptor `importdescriptors` calls of an `export` run import.
pub fn imported_descriptors(stdout: &str) -> Vec<String> {
    crate::m12_common::calls(stdout, "importdescriptors")
        .iter()
        .flat_map(|c| c.as_array().expect("an array").clone())
        .map(|o| o["desc"].as_str().expect("a desc").to_owned())
        .collect()
}

/// Asserts the lines `wants` are each a line of `text`, their first
/// positions ascending ("in this order").
pub fn in_order(text: &str, wants: &[String]) {
    let ls: Vec<&str> = text.lines().collect();
    let mut last = 0;
    for w in wants {
        let at = ls
            .iter()
            .position(|l| l == w)
            .unwrap_or_else(|| panic!("no line {w:?} in:\n{text}"));
        assert!(at >= last, "{w:?} is out of order in:\n{text}");
        last = at;
    }
}

/// The line after the first line of `text` equal to `line`.
pub fn line_after(text: &str, line: &str) -> String {
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| *l == line)
        .unwrap_or_else(|| panic!("no line {line:?} in:\n{text}"));
    ls.get(at + 1).map(|l| (*l).to_owned()).unwrap_or_default()
}

/// How many lines of `text` equal `line`.
pub fn count_line(text: &str, line: &str) -> usize {
    text.lines().filter(|l| *l == line).count()
}

/// A card's hot entry (its child entry of the bundle list): (parent letter
/// char, child words, child index, child's letter 0 … 15).
pub fn hot_entry(m: &Made) -> Option<(char, u32, u8, u8)> {
    m.card()
        .header
        .bundle
        .as_ref()?
        .iter()
        .find_map(|e| match e {
            mr_codec::header::BundleEntry::Account {
                seed:
                    mr_codec::header::AccountSeed::Letter {
                        letter,
                        child: Some(c),
                    },
                ..
            } => Some((
                mr_codec::header::letter_char(*letter),
                match c.length {
                    ChildLength::Words12 => 12,
                    ChildLength::Words24 => 24,
                },
                c.index,
                c.child_letter,
            )),
            _ => None,
        })
}

/// Chain `base` with addenda, each over one block `wsh(multi(<k>,@a,@b,…))`
/// of its `groups`' new seats (letter, seat) (`--word1` and a round-0 key
/// for each, roles `rs`): the first `--addendum-to base --no-other-addenda`,
/// each later one `--addendum-to base --card <the earlier ones>`; returns
/// the addenda (the rows of the sixteen-letter chains over HS and HN).
pub fn grow_chain(base: &Made, rs: &[&str], groups: &[(usize, Vec<(char, u8)>)]) -> Vec<Made> {
    let mut made: Vec<Made> = Vec::new();
    for (k, seats) in groups {
        let mut block = format!("wsh(multi({k}");
        for (_, i) in seats {
            block.push_str(&format!(",@{i}"));
        }
        block.push_str("))");
        let mut v = s(&["--addendum-to", &base.value()]);
        if made.is_empty() {
            v.push("--no-other-addenda".to_owned());
        }
        for c in &made {
            v.extend(s(&["--card", &c.value()]));
        }
        v.extend(s(&["--shapes", &shapes(&[&block])]));
        for (l, i) in seats {
            v.extend(s(&[
                "--word1",
                &format!("@{i}={}", word1(*l, usize::from(*i))),
            ]));
        }
        v.push("--keys".to_owned());
        for (l, i) in seats {
            v.push(key(*l, *i, 0));
        }
        // Each addendum's roles list the letters of its own and the earlier
        // addenda only: a role may not list a seed no seat of the card uses.
        let later: Vec<char> = groups
            .iter()
            .skip(made.len() + 1)
            .flat_map(|(_, g)| g.iter().map(|(l, _)| *l))
            .collect();
        let rs_here: Vec<String> = rs
            .iter()
            .map(|r| match r.split_once(':') {
                Some((head, letters)) => {
                    let kept: Vec<&str> = letters
                        .split(',')
                        .filter(|l| !l.chars().next().is_some_and(|c| later.contains(&c)))
                        .collect();
                    format!("{head}:{}", kept.join(","))
                }
                None => (*r).to_owned(),
            })
            .collect();
        let rs_refs: Vec<&str> = rs_here.iter().map(String::as_str).collect();
        v.extend(roles(&rs_refs));
        let m = create(&v);
        made.push(m);
    }
    made
}

/// The letters `names` as 0 … 15 values.
pub fn letter_values(names: &[char]) -> Vec<u8> {
    names.iter().map(|c| *c as u8 - b'A').collect()
}
