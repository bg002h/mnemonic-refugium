//! Fold I, phase FI-6 (plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3
//! FI-6; spec §5c *Root mode* L13650–14090, §7 `create` *Shapes and root
//! mode* L20611–20993): `create --root -`, item (6).
//!
//! The cards are the plan's §6 journeys (`root_fixtures`): each root is a
//! fixture root, never a spec vector (the published-tail rows build the
//! spec's draws at run time), and each seat's key is its root child's, made
//! as the sitting's signers export them. The expected texts are the spec's,
//! written here; the values (fingerprints, paths, ms1 strings) come from
//! `mr_codec`'s FI-2 functions. A text that ends with <the procedure
//! pointer> is built whole with `ptr(…)` and asserted through
//! `assert_text`, the rows of plan D2's list.

use std::process::Output;

use bitcoin::secp256k1::Secp256k1;
use mr_codec::Network;
use mr_codec::root::{
    Source, base, coin, draws_entropy, read_root, root_master, root_plate_string,
};
use mr_codec::seeds::{Seed, SeedLanguage};

use crate::m11_common::{code, err, out};
use crate::m13a_common::{card_strings, run_with_stdin};
use crate::root_fixtures::{
    self, Cause, FX1, FX2, FX3, FX4, FX5, FX6, FX7, FixtureRoot, J1x, J3c, Journey, KeyRun,
    assert_text, ptr,
};

// ---- the spec's texts --------------------------------------------------------

/// Spec §7 `create` *Root mode: stdin*: the prompts, root `n`.
fn prompt_root(n: usize) -> String {
    format!(
        "root {n}: type its 24 words or its ms1 string, on one line or several, then an empty line to end:"
    )
}
fn prompt_pass_1(n: usize) -> String {
    format!("root {n}'s passphrase (empty for none; not shown):")
}
fn prompt_pass_2(n: usize) -> String {
    format!("root {n}'s passphrase again:")
}

/// Spec §7 `create` *Shapes and root mode*: a `--root` run's report starts.
const FIRST_LINE: &str = "root mode: run this only on the offline computer, in a shell with history off, and end with the wipe line";

/// Spec §7 `create` *Shapes and root mode*: `--root`'s value is usage.
fn value_not_dash(n: usize) -> String {
    format!("`--root` value {n}: type the root at its prompt, never on the command line")
}

/// Spec §5c *Root mode*: the passphrase given as an argument.
const PASSPHRASE_ARG: &str =
    "a root's passphrase is typed at the prompt, never on the command line";

/// Spec §3 *Shapes* (T2).
const T2: &str = "root mode needs fingerprints on the card: a wrong root passphrase gives children with the right letters and other keys";

/// Spec §5c *Root mode* (T16).
const T16: &str = "a `--root` run takes `--seat-map` with every cold seat's letter (`hot` for the hot seat: `create` prints the letter the search took)";

/// Spec §5c *Root mode* (the hot token, misused).
fn hot_elsewhere(k: usize) -> String {
    format!("`--seat-map`: item {k} is `hot`, but that seat is not this run's hot seat")
}

/// Spec §5c *Root mode* (T7: the build's text, FI-3).
fn t7(n: usize) -> String {
    format!("root {n}'s passphrase and its repeat differ")
}

/// Spec §5c: the published-tail refusal, root `n`.
fn published(n: usize) -> String {
    format!(
        "root {n} is made from a published test vector's draws: its words are guessable from the spec; make a new root from new draws"
    )
}

/// Spec §5c: the root-form refusal, root `n`.
fn root_form(n: usize) -> String {
    format!(
        "root {n} is not a 24-word English root (words, or its ms1 string): `mr` takes English roots only"
    )
}

/// Spec §5c: the root-refusal tail, ended by the procedure pointer "When
/// create refuses a root".
fn tail_of(pointer: &str) -> String {
    format!(
        "nothing is minted: keep this root's paper, destroy nothing, and never wipe a signer that holds someone else's seed; {pointer}"
    )
}

/// Spec §5c: the sitting wipe clause T20r carries.
const SITTING_WIPE: &str = "Do not wipe the offline computer yet: at this sitting it is wiped once, at its end, after the closing checklist.";

/// Spec §5c: T23.
const T23: &str = "If this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys.";

/// Spec §5c: the default label.
const DEFAULT_LABEL: &str = "may hold funds at nonstandard derivation paths; keep it; never load it on a signer or online device";

fn on_no_signer(n: usize) -> String {
    format!(
        "root {n} is on no signer: if you made it on one, first make sure that every other seed on that signer is written down elsewhere; only then wipe it there, before you deposit"
    )
}

fn fp_line(n: usize, fp: &str, net: &str, base: u32) -> String {
    format!("root {n}'s fingerprint with this passphrase: {fp}; network {net}, base index {base}")
}

fn passphrase_line(n: usize) -> String {
    format!(
        "if root {n} has a passphrase, it is your secret alone; no heir needs it (an heir needs only the passphrase their own seed was given, if any); with the root plate it spends every shape at once; keep it apart from every plate and every kit"
    )
}

/// Spec §5c: T22's root form.
const T22_ROOT: &str = "warning: passphrases are hard to remember over years. Forget this one and the root plate restores nothing: the seeds it made then live only on your signers (and heirs' plates), and are lost when those signers are; nothing can recover it, not `mr`, not a plate, not a kit. `mr` writes it nowhere: keep it apart from every plate and every kit, and rehearse typing it every year (your kit's yearly `mr child --check` line tests it)";

/// Spec §5c: T24, root `n`.
fn t24(n: usize) -> String {
    format!(
        "warning: `--root-label-set-id` puts this card's set id on root {n}'s label and says plainly that the plate is a seed-set root that holds no coins itself. The label then destroys the root plate's plausible deniability: it tells a finder what the plate is, and the set id moves with the root's passphrase, so anyone holding the plate and its label can test a guessed passphrase offline, and learn whether it has one. It might help with future spending if the information elsewhere (every card copy and the first card's notes) is lost. Without this flag the label is ambiguous (\"{DEFAULT_LABEL}\") and carries no set id, and only the bare plate is deniable"
    )
}

/// Spec §7 `create` *Root mode: keys*: T20c's head and ruled-out sentences.
#[allow(clippy::too_many_arguments)]
fn t20c(
    i: usize,
    l: char,
    path_i: &str,
    j: usize,
    m: char,
    fp: &str,
    net: &str,
    base: u32,
) -> String {
    format!(
        "seat @{i} (letter {l}) is root 1's child {l}, but the key given is not its key at {path_i}. Seat @{j} (letter {m}) matched with this root (fingerprint {fp}), its passphrase and the network ({net}, base index {base}), so none of them is the cause: a mistyped passphrase gives these same letters with other keys on every seat."
    )
}

/// Spec §7 `create` *Root mode: keys*: the fact line, without its period.
#[allow(clippy::too_many_arguments)]
fn fact(
    i: usize,
    m: char,
    l: char,
    path_i: &str,
    who_l: &str,
    j: usize,
    path_j: &str,
    who_m: &str,
) -> String {
    format!(
        "seat @{i}'s key is root 1's child {m}'s; with this `--seat-map`, seat @{i} (path {path_i}) is letter {l}, listed by {who_l}, and letter {m} is at seat @{j} (path {path_j}), listed by {who_m}"
    )
}

/// Spec §7 `create` *Root mode: keys*: T20r's head (seats, letters), its
/// fingerprint sentence and T23.
fn t20r_head(seats: &[usize], letters: &str, fp: &str, net: &str, base: u32) -> String {
    let s: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
    format!(
        "seat(s) {} (root 1's children {letters}) do not match the keys given. This run's root fingerprint is {fp}, network {net}, base index {base}: compare them with what `mr child` printed. {T23}",
        s.join(", ")
    )
}

// ---- runs and values ----------------------------------------------------------

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

fn net_of(network: &str) -> Network {
    match network {
        "main" => Network::Main,
        "signet" => Network::Signet,
        other => panic!("network {other}"),
    }
}

/// `create` of `j` on `network`, `--root -` per root, the roots typed with
/// `passes` (one passphrase per root, empty when not given), then `after`
/// (the answers to the questions that follow the roots).
fn run_after(j: &Journey, network: &str, passes: &[&str], after: &str) -> Output {
    let stdin = format!("{}{after}", j.stdin(passes));
    run_with_stdin(&j.create_args(network, true), &stdin)
}

fn run(j: &Journey, network: &str, passes: &[&str]) -> Output {
    run_after(j, network, passes, "")
}

/// `args` without `flag` and its value.
fn without(args: &[String], flag: &str) -> Vec<String> {
    let mut a = args.to_vec();
    let at = a.iter().position(|x| x == flag).expect("the flag");
    a.drain(at..at + 2);
    a
}

fn entropy_of(r: &FixtureRoot) -> zeroize::Zeroizing<[u8; 32]> {
    read_root(1, r.words).expect("a fixture root")
}

/// Root `r`'s master fingerprint with `pass`.
fn root_fp(r: &FixtureRoot, pass: &str) -> String {
    root_master(&entropy_of(r), pass)
        .expect("master")
        .fingerprint(&Secp256k1::new())
        .to_string()
}

/// The convention path of seat `i` (round 0) on `network`.
fn path_of(i: u8, network: &str) -> String {
    mr_codec::card::path_text(
        &mr_codec::card::convention_path(i, 0, net_of(network)).expect("a convention path"),
    )
}

fn base_of(network: &str) -> u32 {
    base(coin(net_of(network)))
}

/// The first three words of `words`: a stdout that holds them holds the
/// words.
fn head3(words: &str) -> String {
    words
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every `ms1` string in `text`.
fn ms1_strings(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() > 20 && t.to_ascii_lowercase().starts_with("ms1"))
        .map(str::to_owned)
        .collect()
}

/// The ms1 string a line of `text` starting `prefix` ends with.
#[track_caller]
fn plate_after(text: &str, prefix: &str) -> String {
    let line = text
        .lines()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line starting {prefix:?} in:\n{text}"));
    line[prefix.len()..].trim().to_owned()
}

/// The entropy an ms1 string carries (the `0x00` form).
fn ms1_entropy(s: &str) -> Vec<u8> {
    match &mut ms_codec::decode(s).expect("a valid ms1 string") {
        (_, ms_codec::Payload::Entr(e)) => std::mem::take(e),
        other => panic!("not an entr payload: {other:?}"),
    }
}

/// The 24 words of `entropy`.
fn words_of(entropy: &[u8]) -> String {
    Seed::from_entropy(SeedLanguage::English, entropy, "")
        .expect("words")
        .words_text()
        .to_string()
}

#[track_caller]
fn contains(o: &Output, stream: &str, needle: &str) {
    let text = if stream == "out" { out(o) } else { err(o) };
    assert!(
        text.contains(needle),
        "{stream} lacks {needle:?}:\nstdout:\n{}\nstderr:\n{}",
        out(o),
        err(o)
    );
}

#[track_caller]
fn lacks(o: &Output, stream: &str, needle: &str) {
    let text = if stream == "out" { out(o) } else { err(o) };
    assert!(
        !text.contains(needle),
        "{stream} holds {needle:?}:\nstdout:\n{}\nstderr:\n{}",
        out(o),
        err(o)
    );
}

/// The ordinary seat-key signers' records of `j` on `network`, replaced:
/// seat `i`'s record taken from `seed` at the convention path.
fn with_record(mut j: Journey, i: usize, seed: &Seed, network: Network) -> Journey {
    let rec = format!("@{i}={}", root_fixtures::record(seed, i, network));
    if let Some(k) = j.keys.iter().position(|k| k.starts_with(&format!("@{i}="))) {
        j.keys[k] = rec;
    } else {
        j.keys.push(rec);
    }
    j
}

/// Seat `i`'s record with its fingerprint written `00000000`.
fn zero_fp(mut j: Journey, i: usize) -> Journey {
    let k = j
        .keys
        .iter()
        .position(|k| k.starts_with(&format!("@{i}=")))
        .expect("the seat's key");
    let (head, rest) = j.keys[k].split_once("=[").expect("a record");
    let (_, tail) = rest.split_once('/').expect("a record");
    j.keys[k] = format!("{head}=[00000000/{tail}");
    j
}

/// A journey as `base` with `roots`, `roles`, `seat_map`.
fn variant(
    base: Journey,
    roots: &[&'static FixtureRoot],
    roles: &[&str],
    seat_map: &str,
) -> Journey {
    Journey {
        roots: roots.to_vec(),
        roles: roles.iter().map(|s| (*s).to_owned()).collect(),
        seat_map: seat_map.to_owned(),
        ..base
    }
}

// ---- usage: the flags ---------------------------------------------------------

#[test]
fn fi_create_root_value_not_dash_usage_by_position() {
    // Spec §7 `create`: "anything but `-` after `--root` is refused, usage,
    // naming it by position only".
    let mut j = root_fixtures::j1();
    j.roots = vec![&FX1, &FX1];
    j.keys_from_children(Network::Main, "");
    let word = "hunter2words";
    for k in [1usize, 2] {
        let mut a = j.create_args("main", true);
        let at: Vec<usize> = a
            .iter()
            .enumerate()
            .filter(|(_, x)| *x == "--root")
            .map(|(i, _)| i)
            .collect();
        a[at[k - 1] + 1] = word.to_owned();
        let o = run_with_stdin(&a, "");
        code(&o, 8);
        contains(&o, "err", &value_not_dash(k));
        lacks(&o, "err", word);
        lacks(&o, "out", word);
        lacks(&o, "err", &prompt_root(1));
    }
}

#[test]
fn fi_create_root_passphrase_flag_refused() {
    // Spec §5c *Root mode*: "`--passphrase root…` is refused, usage".
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    for value in ["root=hunter2", "root1=hunter2", "Root=hunter2", "root"] {
        let mut a = j.create_args("main", true);
        a.extend(args(&["--passphrase", value]));
        let o = run_with_stdin(&a, &j.stdin(&[""]));
        code(&o, 8);
        contains(&o, "err", PASSPHRASE_ARG);
        lacks(&o, "err", "hunter2");
        lacks(&o, "err", &prompt_root(1));
    }
}

#[test]
fn fi_create_root_label_set_id_usage_without_root() {
    // Spec §5c: "usage without `--root -`: `--root-label-set-id` labels a
    // root plate: give it with `--root -`".
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let mut a = j.create_args("main", false);
    a.push("--root-label-set-id".into());
    let o = run_with_stdin(&a, "");
    code(&o, 64);
    contains(
        &o,
        "err",
        "`--root-label-set-id` labels a root plate: give it with `--root -`",
    );
}

#[test]
fn fi_create_root_t2_no_fingerprints_refused() {
    // Spec §3 *Shapes* (T2): `--no-fingerprints` with `--root` is refused.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let mut a = j.create_args("main", true);
    a.push("--no-fingerprints".into());
    let o = run_with_stdin(&a, &j.stdin(&[""]));
    code(&o, 2);
    contains(&o, "err", &format!("mr: {T2}"));
    // Refused before any root is asked for.
    lacks(&o, "err", &prompt_root(1));
}

#[test]
fn fi_create_root_capacity_omits_no_fingerprints_lever() {
    // Spec §3 *Shapes*: "§7's capacity refusal omits its `--no-fingerprints`
    // lever in a `--root` run".
    let f = big_rows();
    let big = big_template(18);
    let letters = "BCDEFGHBCDEFGHBC";
    let seat_map: Vec<String> = letters.chars().map(|c| c.to_string()).collect();
    let j = Journey {
        template: big,
        shapes_file: None,
        roots: vec![&FX2],
        roles: args(&["alice=creator:B,C,D,E,F,G,H"]),
        seat_map: seat_map.join(","),
        keys: Vec::new(),
        extra_args: args(&["--slots", &f]),
    };
    let mut root = j;
    root.keys_from_children(Network::Main, "");
    let a = without(&root.create_args("main", true), "--preset");
    let o = run_with_stdin(&a, &root.stdin(&[""]));
    code(&o, 2);
    contains(
        &o,
        "err",
        "over the chunked capacity of 64 × 45 = 2,880 bytes",
    );
    contains(
        &o,
        "err",
        "shrink the slot table (fewer rows or the `classic` preset)",
    );
    lacks(&o, "err", "--no-fingerprints");
    lacks(&o, "err", "Fingerprints TLV");
    // Without `--root` the lever stays.
    let mut plain = root.clone();
    plain.roots = Vec::new();
    // Sixteen seeds of sixteen letters (one seed to a letter).
    plain.seat_map = "A,B,C,D,E,F,G,H,I,J,K,L,M,N,O,P".into();
    plain.keys_from_children(Network::Main, "");
    let a = without(&plain.create_args("main", false), "--preset");
    let o = run_with_stdin(&a, "");
    code(&o, 2);
    contains(&o, "err", "with `--no-fingerprints`");
}

/// A template of 16 tap leaves, each `pk(@k)` under `locks` `older()`
/// locks (as `m13a_create_core.rs`'s `big`).
fn big_template(locks: usize) -> String {
    let mut leaves = Vec::new();
    for k in 0..16 {
        let mut inner = format!("pk(@{k})");
        for m in 0..locks {
            inner = format!("and_v(v:older({}),{inner})", 60000 + k * 100 + m);
        }
        leaves.push(inner);
    }
    fn tree(v: &[String]) -> String {
        if v.len() == 1 {
            return v[0].clone();
        }
        let mid = v.len() / 2;
        format!("{{{},{}}}", tree(&v[..mid]), tree(&v[mid..]))
    }
    format!("tr(UNSPENDABLE(liana),{})", tree(&leaves))
}

/// 31 set-wait rows over 16 units, in a file of the test target's temp dir.
fn big_rows() -> String {
    let rows: Vec<String> = (1..=31)
        .map(|s| vec![format!("set-wait:{}", 1000 + s); 16].join(" "))
        .collect();
    root_fixtures::write_shapes_file(&rows.join("\n"))
}

#[test]
fn fi_create_root_t16_seat_map_required() {
    // Spec §5c (T16, usage): a `--root` run takes `--seat-map`.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let a = without(&j.create_args("main", true), "--seat-map");
    let o = run_with_stdin(&a, &j.stdin(&[""]));
    code(&o, 64);
    contains(&o, "err", T16);
    lacks(&o, "err", &prompt_root(1));
    // Before the keys are read: with no keys either.
    let mut j = root_fixtures::j1();
    j.keys.clear();
    let a = without(&j.create_args("main", true), "--seat-map");
    let o = run_with_stdin(&a, &j.stdin(&[""]));
    code(&o, 64);
    contains(&o, "err", T16);
}

// ---- the hot token ---------------------------------------------------------------

/// J4's arguments without `--root`: the seeds B and D of FX1's children on
/// testnet give the hot parent (as FI-4's `hot_args`), the seat map as the
/// journey writes it.
fn j4_plain(seat_map: &str) -> (Vec<String>, String) {
    let net = Network::Testnet;
    let mut j = root_fixtures::j4();
    j.keys_from_children(net, "");
    j.seat_map = seat_map.to_owned();
    let b = root_fixtures::child_seed(&FX1, 'B', net, "", "");
    let d = root_fixtures::child_seed(&FX1, 'D', net, "", "");
    let mut a = j.create_args("testnet", false);
    a.extend(args(&["--seeds"]));
    a.push(format!("{},{}", &*b.words_text(), &*d.words_text()));
    (a, "Alice's phone\n".to_owned())
}

#[test]
fn fi_create_seat_map_hot_token() {
    // Spec §5c: `hot`, "in any case", at the `--hot` seat's position, with
    // or without `--root`; elsewhere, or with no hot seat, usage.
    let (a, dev) = j4_plain("B,D,hot");
    let o = run_with_stdin(&a, &dev);
    code(&o, 0);
    // The re-mint sheet prints `--seat-map` as given.
    contains(&o, "out", "--seat-map B,D,hot");
    for case in ["B,D,HOT", "B,D,Hot"] {
        let (a, dev) = j4_plain(case);
        let o = run_with_stdin(&a, &dev);
        code(&o, 0);
    }
    // `hot` at another position is usage.
    let (a, dev) = j4_plain("hot,D,hot");
    let o = run_with_stdin(&a, &dev);
    code(&o, 2);
    contains(&o, "err", &hot_elsewhere(1));
    // A run with no hot seat refuses it.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    j.seat_map = "B,hot".into();
    let o = run_with_stdin(&j.create_args("main", false), "");
    code(&o, 2);
    contains(&o, "err", &hot_elsewhere(2));
    // And in a `--root` run, J4: accepted at the hot seat's position.
    let mut j = root_fixtures::j4();
    j.keys_from_children(Network::Main, "");
    let o = run_after(&j, "main", &[""], "Alice's phone\n");
    code(&o, 0);
    contains(&o, "out", "--seat-map B,D,hot");
    lacks(&o, "out", "--seat-map B,D,*");
}

// ---- stdin, prompts, refusals before the passphrase ------------------------------

#[test]
fn fi_create_root_prompts_and_stdin_order() {
    // Spec §7 `create` *Root mode: stdin*: per root, in command-line order,
    // its words, an empty line, its passphrase twice; the prompts on stderr,
    // the passphrase prompts only after the root is accepted; the roots'
    // lines before the questions that follow (the device's name).
    let mut j = root_fixtures::j3b();
    j.keys_from_children(Network::Main, "");
    let o = run(&j, "main", &["", ""]);
    code(&o, 0);
    let e = err(&o);
    let marks = [
        prompt_root(1),
        prompt_pass_1(1),
        prompt_pass_2(1),
        prompt_root(2),
        prompt_pass_1(2),
        prompt_pass_2(2),
    ];
    // FIX stdio contract D1: run off a terminal, so no question text is
    // printed (the answers were read in order all the same: exit 0).
    for m in &marks {
        assert!(
            !e.contains(m.as_str()),
            "{m:?} on stderr off a terminal:\n{e}"
        );
        assert!(!out(&o).contains(m.as_str()), "{m:?} on stdout");
    }
    // Roots are numbered by their place on stdin: typed in the other order,
    // FX4 is root 1, and the keys (matched by letter) still pass.
    let swapped = format!("{}\n\n\n\n{}\n\n\n\n", FX4.words, FX3.words);
    let o = run_with_stdin(&j.create_args("main", true), &swapped);
    code(&o, 0);
    contains(
        &o,
        "err",
        &fp_line(1, &root_fp(&FX4, ""), "main", base_of("main")),
    );
    // A root's words over two lines, then the empty line: accepted.
    let mut j1 = root_fixtures::j1();
    j1.keys_from_children(Network::Main, "");
    let words: Vec<&str> = FX1.words.split(' ').collect();
    let two_lines = format!(
        "{}\n{}\n\n\n\n",
        words[..12].join(" "),
        words[12..].join(" ")
    );
    let o = run_with_stdin(&j1.create_args("main", true), &two_lines);
    code(&o, 0);
    // The root, then the hot device's name (J4).
    let mut j4 = root_fixtures::j4();
    j4.keys_from_children(Network::Main, "");
    let o = run_after(&j4, "main", &[""], "Alice's phone\n");
    code(&o, 0);
    contains(&o, "out", "Alice's phone");
    let e = err(&o);
    assert!(
        !e.contains(&prompt_pass_2(1)),
        "no question text off a terminal:\n{e}"
    );
}

#[test]
fn fi_create_root_refused_root_asks_no_passphrase() {
    // Spec §7 `create`: the root-form refusal and the published-tail
    // refusal run "before its passphrase prompts, so a refused root asks no
    // passphrase".
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let b = root_fixtures::own_seed('B', 0, "").words_text().to_string();
    let twelve = words_of(&entropy_of(&FX1)[..16]);
    let published_words = {
        let rolls = "123456".repeat(16) + "123";
        let e = draws_entropy(Source::Dice, &rolls, 0x6000).expect("the spec's rolls");
        words_of(&e[..])
    };
    for (stdin, want) in [
        (format!("{twelve}\n\n\n\n"), root_form(1)),
        (format!("{published_words}\n\n\n\n"), published(1)),
    ] {
        let o = run_with_stdin(&j.create_args("main", true), &stdin);
        code(&o, 2);
        contains(&o, "err", &format!("mr: {want}"));
        assert!(
            !err(&o).contains("passphrase"),
            "a passphrase is asked after a refused root:\n{}",
            err(&o)
        );
        lacks(&o, "out", "card:");
    }
    // G10a (W-14 stage 3): a letter-B root is read with a warning, which
    // comes before the passphrase prompts; the prompts are asked.
    let o = run_with_stdin(&j.create_args("main", true), &format!("{b}\n\n\n\n"));
    let e = err(&o);
    let w = "warning: root 1 has letter B: a root has letter A by convention, and only a letter-A plate's words 1–2 name letters; this plate names none";
    assert!(e.contains(w), "{e}");
    assert!(!e.contains("root 1's passphrase"), "{e}");
}

#[test]
fn fi_create_root_t7_passphrase_mismatch_mints_nothing() {
    // Spec §5c (T7): a mismatch mints nothing.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let stdin = format!("{}\n\nhorse\nhorsf\n", FX1.words);
    let o = run_with_stdin(&j.create_args("main", true), &stdin);
    code(&o, 2);
    contains(&o, "err", &format!("mr: {}", t7(1)));
    lacks(&o, "out", "card:");
    lacks(&o, "out", "set id:");
    lacks(&o, "err", "horse");
    assert!(ms1_strings(&err(&o)).is_empty(), "{}", err(&o));
}

#[test]
fn fi_create_root_ms1_string_accepted() {
    // Spec §5c: a root is read "as either the 24 English words or one ms1
    // string", the codex32 checksum checked; a `0x02` ms1 is refused.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let e = entropy_of(&FX1);
    let plate = root_plate_string(&e).expect("the root plate");
    let o = run_with_stdin(&j.create_args("main", true), &format!("{plate}\n\n\n\n"));
    code(&o, 0);
    // The same card as when the 24 words are typed.
    let o_words = run(&j, "main", &[""]);
    code(&o_words, 0);
    assert_eq!(card_strings(&o), card_strings(&o_words));
    // A mistyped string is refused by its checksum.
    let mut bad = plate.clone();
    let last = bad.pop().expect("a char");
    bad.push(if last == 'q' { 'p' } else { 'q' });
    let o = run_with_stdin(&j.create_args("main", true), &format!("{bad}\n\n\n\n"));
    code(&o, 2);
    contains(&o, "err", "mr: root 1: ");
    assert!(!err(&o).contains(&prompt_pass_1(1)), "{}", err(&o));
    // A `0x02` ms1, English or not, is the root-form refusal.
    let mnem = ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Mnem {
            language: 0,
            entropy: e.to_vec(),
        },
    )
    .expect("a 0x02 plate");
    let o = run_with_stdin(&j.create_args("main", true), &format!("{mnem}\n\n\n\n"));
    code(&o, 2);
    contains(&o, "err", &format!("mr: {}", root_form(1)));
}

#[test]
fn fi_create_root_published_tail_refused_mainnet_signet() {
    // Spec §5c: "a published root's children never reach a signer": the
    // dice vector's rolls with another mask (`--letters B,C`) are refused on
    // mainnet and signet.
    let rolls = "123456".repeat(16) + "123";
    let e = draws_entropy(Source::Dice, &rolls, 0x6000).expect("the spec's rolls, mask B, C");
    let words = words_of(&e[..]);
    for network in ["main", "signet"] {
        let mut j = root_fixtures::j1();
        j.keys_from_children(net_of(network), "");
        let o = run_with_stdin(&j.create_args(network, true), &format!("{words}\n\n\n\n"));
        code(&o, 2);
        contains(&o, "err", &format!("mr: {}", published(1)));
        lacks(&o, "out", "card:");
    }
}

// ---- T5, T6, T11m, the mask checks -----------------------------------------------

#[test]
fn fi_create_root_t5_root_fills_a_seat() {
    // Spec §5c (T5, P, no override): a root whose master fingerprint, with
    // its passphrase or bare, is a seat's on any key given to the run.
    for (pass, signer_pass) in [("", ""), ("pw", ""), ("pw", "pw")] {
        let mut j = root_fixtures::j1();
        j.keys_from_children(Network::Main, pass);
        let root_seed =
            Seed::from_entropy(SeedLanguage::English, &entropy_of(&FX1)[..], signer_pass)
                .expect("the root as a signer's seed");
        let j = with_record(j, 0, &root_seed, Network::Main);
        let o = run(&j, "main", &[pass]);
        code(&o, 2);
        contains(
            &o,
            "err",
            "mr: root 1 fills seat @0 of key record: a root may go on no signer; choose another root",
        );
        lacks(&o, "out", "card:");
        assert!(ms1_strings(&err(&o)).is_empty(), "{}", err(&o));
    }
    t5_given_card();
}

/// T5 over a card given to the run: a seat of a given card (`--sibling`)
/// whose fingerprint is the root's.
fn t5_given_card() {
    let root_seed = Seed::from_entropy(SeedLanguage::English, &entropy_of(&FX1)[..], "")
        .expect("the root as a signer's seed");
    let mut other = variant(
        root_fixtures::j1(),
        &[&FX1],
        &["alice=creator:A,D", "bob=heir:D"],
        "A,D",
    );
    other.keys_from_children(Network::Main, "");
    let other = with_record(other, 0, &root_seed, Network::Main);
    let o = run_with_stdin(&other.create_args("main", false), "");
    code(&o, 0);
    let strings = card_strings(&o);
    let set_id = mr_codec::chunked::decode_strings(&strings, Network::Main)
        .expect("the card")
        .set_id()
        .to_hex();
    // A card on other paths (round 1), given as `--sibling`.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let mut a = j.create_args("main", true);
    a.retain(|x| x != "--no-other-cards-on-these-paths");
    a.extend(args(&["--sibling", &strings.join(" ")]));
    let o = run_with_stdin(&a, &j.stdin(&[""]));
    code(&o, 2);
    contains(
        &o,
        "err",
        &format!(
            "mr: root 1 fills seat @0 of set {set_id}: a root may go on no signer; choose another root"
        ),
    );
}

#[test]
fn fi_create_root_t6_both_forms_end_with_tail() {
    // Spec 3.3 (W-14 stage 3): T6 is a warning (a plate's letter on a
    // co-signer's seat), and the seat grown from the root is G5's overridable
    // refusal, which prints no root-refusal tail and no pointer.
    let want = |i: usize, l: char, name: &str| {
        format!("warning: root 1's plate names {l}, which is co-signer {name}'s seat @{i}")
    };
    let g5 = |i: usize, l: char, name: &str| {
        format!(
            "mr: seat @{i} (letter {l}) is co-signer {name}'s, and it is grown from root 1: whoever holds root 1's plate signs for {name} too, so the quorum is weaker than it looks\nwhy: a co-signer's seed should be their own\noverride: --accept-grown-cosigner"
        )
    };
    // J2, Dan's letter B (FX7 {B, D}).
    let mut j = root_fixtures::j2('B');
    j.keys_from_children(Network::Main, "");
    let o = run(&j, "main", &[""]);
    // G5 is a guardrail `--accept-grown-cosigner` lifts: 8 (errata E105).
    code(&o, 8);
    contains(&o, "err", &want(1, 'B', "dan"));
    // J2 gives alice and dan letter B on seats @0 and @1: G5 names the last
    // seat of the letter, once, as the co-signer-seat warning does (spec 4.3).
    contains(&o, "err", &g5(1, 'B', "dan"));
    lacks(&o, "err", "mr: seat @0 (letter B)");
    lacks(&o, "err", "nothing is minted");
    lacks(&o, "out", "card:");
    // With the override (and `--same-seed`, as seats @0 and @1 hold one
    // seed): one warning, for the same seat.
    j.extra_args = vec!["--accept-grown-cosigner".into(), "--same-seed".into()];
    let o = run(&j, "main", &[""]);
    code(&o, 0);
    let e = err(&o);
    let w: Vec<&str> = e
        .lines()
        .filter(|l| l.starts_with("warning: co-signer dan's seat @"))
        .collect();
    assert_eq!(
        w,
        [
            "warning: co-signer dan's seat @1 is grown from root 1 (--accept-grown-cosigner): whoever holds root 1's plate signs for dan too"
        ],
        "{e}"
    );
    // G6 likewise: an executor's letter on seats @0 and @1, one warning.
    let mut j = root_fixtures::j2('B');
    j.roles[2] = "dan=executor:B".into();
    j.extra_args = vec!["--same-seed".into()];
    j.keys_from_children(Network::Main, "");
    let o = run(&j, "main", &[""]);
    code(&o, 0);
    let e = err(&o);
    let w: Vec<&str> = e
        .lines()
        .filter(|l| l.starts_with("warning: executor dan's seat @"))
        .collect();
    assert_eq!(
        w,
        [
            "warning: executor dan's seat @1 (letter B) is grown from root 1: whoever holds root 1's plate can sign as the executor too"
        ],
        "{e}"
    );
    // FX5 {B}: Dan's seed is the root's only letter.
    let mut j = variant(
        root_fixtures::j1(),
        &[&FX5],
        &["alice=creator:C", "dan=cosigner:B"],
        "C,B",
    );
    j.keys_from_children(Network::Main, "");
    let o = run(&j, "main", &[""]);
    // G5 is a guardrail `--accept-grown-cosigner` lifts: 8 (errata E105).
    code(&o, 8);
    contains(&o, "err", &want(1, 'B', "dan"));
    contains(&o, "err", &g5(1, 'B', "dan"));
    for bad in [
        "make a new root",
        "wipe each",
        "wipe it",
        "mr root --letters",
    ] {
        lacks(&o, "err", bad);
    }
    // Dan's letter C (in no mask) or A: nothing refuses (J2).
    for dan in ['A', 'C'] {
        let mut j = root_fixtures::j2(dan);
        j.keys_from_children(Network::Main, "");
        code(&run(&j, "main", &[""]), 0);
    }
}

#[test]
fn fi_create_root_t6_no_role_form() {
    // Spec 3.3 (W-14 stage 3): T6's no-role form is a warning, "root <n>'s
    // plate names <L>, which seat @<i> has, and no role lists it"; the seat
    // named is the last that holds the letter. A seat no role lists is then
    // refused where master refuses it, by `build_kits`' `SeatUnlisted`, which
    // is no root refusal: no tail, no pointer.
    let want = |i: usize, l: char| {
        format!("warning: root 1's plate names {l}, which seat @{i} has, and no role lists it")
    };
    let warned = |j: Journey, want: String| {
        let mut j = j;
        j.keys_from_children(Network::Main, "");
        let o = run(&j, "main", &[""]);
        contains(&o, "err", &want);
        lacks(&o, "err", "nothing is minted");
        lacks(&o, "out", "card:");
        for bad in [
            "make a new root",
            "wipe each",
            "wipe it",
            "mr root --letters",
        ] {
            lacks(&o, "err", bad);
        }
    };
    // J1 (FX1 {B, D}) with no role listing D, seat @1's letter.
    warned(
        variant(root_fixtures::j1(), &[&FX1], &["alice=creator:B"], "B,D"),
        want(1, 'D'),
    );
    // FX5 {B}: B, at seat @1, is the root's only letter.
    warned(
        variant(root_fixtures::j1(), &[&FX5], &["alice=creator:C"], "C,B"),
        want(1, 'B'),
    );
    // J2's template with D at seats @1 and @3 and no role listing D: the
    // last, @3.
    warned(
        variant(
            root_fixtures::j2('C'),
            &[&FX7],
            &["alice=creator:B", "eve=cosigner:E"],
            "B,D,E,D",
        ),
        want(3, 'D'),
    );
}

#[test]
fn fi_create_root_t11m_general_and_no_seat_forms() {
    // Spec 3.3 (W-14 stage 3): T11m general is a warning; the no-seat form
    // is the refusal "no seat of this card is grown from root <n> (its plate
    // names letters <list>): …", with the root-refusal tail and its pointer.
    let pointer = ptr("When create refuses a root");
    let general = |l: char| {
        format!(
            "warning: root 1's plate names {l}, which no seat of this card takes: if a seat should hold root 1's child {l}, check `--seat-map` and the roles; otherwise the plate's list is out of date from here on, and this card and its kit notes list the letters root 1 grows"
        )
    };
    // J1 with `--seat-map B,E` (meant `B,D`).
    let mut j = root_fixtures::j1();
    j.seat_map = "B,E".into();
    j.keys_from_children(Network::Main, "");
    let o = run(&j, "main", &[""]);
    contains(&o, "err", &general('D'));
    for bad in ["make a new root", "wipe every signer", "correct it"] {
        lacks(&o, "err", bad);
    }
    // J3c: the plate names I, which no seat takes.
    let mut j = root_fixtures::j3c(J3c::LetterINoSeat);
    j.keys_from_children(Network::Main, "");
    let o = run(&j, "main", &[""]);
    contains(&o, "err", &general('I'));
    // The no-seat form: no seat of the card takes any of the root's
    // letters (FX5 {B}, `--seat-map C,D`).
    let mut j = variant(
        root_fixtures::j1(),
        &[&FX5],
        &["alice=creator:C,D", "bob=heir:D"],
        "C,D",
    );
    j.keys_from_children(Network::Main, "");
    let o = run(&j, "main", &[""]);
    code(&o, 2);
    assert_text(
        &err(&o),
        &format!(
            "mr: no seat of this card is grown from root 1 (its plate names letters B): every root grows at least one seat on its first card. {}",
            tail_of(&pointer)
        ),
    );
    lacks(&o, "err", "mr root --letters");
}

#[test]
fn fi_create_root_disjoint_masks_refused() {
    // Spec 3.3 (W-14 stage 3): two roots whose plates name one letter get a
    // warning, "the key match says whose child is seated"; no refusal.
    let mut j = root_fixtures::j3b();
    j.roots = vec![&FX3, &FX2];
    j.keys_from_children(Network::Main, "");
    let o = run(&j, "main", &["", ""]);
    contains(
        &o,
        "err",
        "warning: roots 1 and 2 both name letter B: the key match says whose child is seated",
    );
    lacks(&o, "err", "nothing is minted");
}

#[test]
fn fi_create_root_seeds_letter_in_mask_refused_unless_child() {
    // Spec 3.3 (W-14 stage 3): a `--seeds` seed whose letter a plate names and
    // whose fingerprint is not that child's is a warning, no refusal; the
    // child's own words give none. (J3c's old C, on FX2 {B … H}, every letter
    // taken by a seat.)
    let mut j = root_fixtures::j3c(J3c::OldCInSeeds);
    j.roots = vec![&FX2];
    j.keys_from_children(Network::Main, "");
    let o = run(&j, "main", &[""]);
    // The run goes on to master's refusal of two seeds at one letter, which
    // is no root refusal: no tail.
    code(&o, 2);
    lacks(&o, "err", "nothing is minted");
    contains(
        &o,
        "err",
        "warning: seed 1 has letter C, which root 1's plate names, and is not root 1's child C: the plate's list is stale from here on; the card governs",
    );
    // The child's own words pass, as on a re-mint, with no warning.
    let child_c = root_fixtures::child_seed(&FX2, 'C', Network::Main, "", "");
    let w = child_c.words_text();
    j.extra_args = args(&["--seeds", w.as_str()]);
    let o = run(&j, "main", &[""]);
    code(&o, 0);
    lacks(&o, "err", "is not root 1's child C");
}

#[test]
fn fi_create_root_t20c_cases() {
    let pointer = ptr("When create refuses a root");
    let net = "main";
    let base = base_of(net);
    let fp = root_fp(&FX1, "");
    let p0 = path_of(0, net);
    let one = t20c(0, 'B', &p0, 1, 'D', &fp, net, base);
    // J1x: Alice's signer took a passphrase before `create`.
    let j = root_fixtures::j1x(J1x::SignerPassphraseAtCreate);
    let o = run(&j, net, &[""]);
    code(&o, 2);
    assert_text(&err(&o), &format!("mr: {one} {}", tail_of(&pointer)));
    lacks(&o, "out", "card:");
    assert!(ms1_strings(&err(&o)).is_empty(), "{}", err(&o));
    // Other words: seat @0's key is another seed's.
    let mut j = root_fixtures::j1();
    j.keys_for(
        Network::Main,
        "",
        &KeyRun {
            own_seed: vec![0],
            ..KeyRun::default()
        },
    );
    let o = run(&j, net, &[""]);
    code(&o, 2);
    assert_text(&err(&o), &format!("mr: {one} {}", tail_of(&pointer)));
    // A `00000000` record: right (accepted), and wrong (T20c).
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    code(&run(&zero_fp(j.clone(), 0), net, &[""]), 0);
    let mut wrong = root_fixtures::j1();
    wrong.keys_for(
        Network::Main,
        "",
        &KeyRun {
            own_seed: vec![0],
            ..KeyRun::default()
        },
    );
    let o = run(&zero_fp(wrong, 0), net, &[""]);
    code(&o, 2);
    assert_text(&err(&o), &format!("mr: {one} {}", tail_of(&pointer)));
    // J3c's Carol brings her own G by `--keys @6=` (FX3 {B, C, D, G, H}).
    let mut j = variant(
        root_fixtures::j3(),
        &[&FX3],
        &["alice=creator:B,C,D,E,F,G,H", "bob=heir:D", "carol=heir:G"],
        "B,C,E,D,F,H,G",
    );
    j.keys_for(
        Network::Main,
        "",
        &KeyRun {
            own_seed: vec![6],
            ..KeyRun::default()
        },
    );
    let o = run(&j, net, &[""]);
    code(&o, 2);
    let fp3 = root_fp(&FX3, "");
    let want = t20c(6, 'G', &path_of(6, net), 0, 'B', &fp3, net, base);
    assert_text(&err(&o), &format!("mr: {want} {}", tail_of(&pointer)));
    for bad in ["wipe it", "load", "make a new root"] {
        lacks(&o, "err", bad);
    }
}

fn run_journey(j: &Journey, network: &str, passes: &[&str]) -> Output {
    run(j, network, passes)
}

#[test]
fn fi_create_root_t20c_only_beside_a_matching_seat() {
    // Spec §7 `create`: T20c is "printed only beside a matching child seat
    // of the same root" (J1: B right, D's signer holds a passphrase).
    let pointer = ptr("When create refuses a root");
    let net = "main";
    let mut j = root_fixtures::j1();
    let mut sp = std::collections::BTreeMap::new();
    sp.insert(1, root_fixtures::J1X_SIGNER_PASSPHRASE.to_owned());
    j.keys_for(
        Network::Main,
        "",
        &KeyRun {
            signer_passphrase: sp,
            ..KeyRun::default()
        },
    );
    let o = run(&j, net, &[""]);
    code(&o, 2);
    let want = t20c(
        1,
        'D',
        &path_of(1, net),
        0,
        'B',
        &root_fp(&FX1, ""),
        net,
        base_of(net),
    );
    assert_text(&err(&o), &format!("mr: {want} {}", tail_of(&pointer)));
    assert!(
        !err(&o).contains("seat(s)"),
        "T20r beside a matching seat:\n{}",
        err(&o)
    );
}

#[test]
fn fi_create_root_t20c_fact_line_byte_identical_three_causes() {
    // Spec §7 `create`: a map typo, two swapped `--keys` arguments and two
    // signers loaded crosswise give `create` the same keys, so the text
    // names the facts that tell them apart and no remedy. J3, D and G
    // swapped: one input, three stories.
    let pointer = ptr("When create refuses a root");
    let net = "main";
    let mut j = root_fixtures::j3();
    // The keys of the swapped map (seat 3 holds G, seat 6 holds D) …
    j.seat_map = "B,C,E,G,F,H,D".into();
    j.keys_from_children(Network::Main, "");
    // … given with the map the plan writes.
    j.seat_map = "B,C,E,D,F,H,G".into();
    let o = run(&j, net, &[""]);
    code(&o, 2);
    let e = err(&o);
    let fp = root_fp(&FX2, "");
    let (p3, p6) = (path_of(3, net), path_of(6, net));
    let who = |l: char| match l {
        'D' => "alice (creator), bob (heir)",
        'G' => "alice (creator), carol (heir)",
        _ => unreachable!(),
    };
    let base = base_of(net);
    for (i, l, m, j2, pi, pj) in [(3, 'D', 'G', 6, &p3, &p6), (6, 'G', 'D', 3, &p6, &p3)] {
        let head = t20c(i, l, pi, 0, 'B', &fp, net, base);
        let f = fact(i, m, l, pi, who(l), j2, pj, who(m));
        assert_text(&e, &format!("{head} {f}. {}", tail_of(&pointer)));
    }
    for bad in [
        "make a new root",
        "wipe each",
        "fix `--seat-map`",
        "the wrong order",
    ] {
        assert!(!e.contains(bad), "{bad:?} in:\n{e}");
    }
    lacks(&o, "out", "card:");
}

#[test]
fn fi_create_root_t20c_j2_no_fact_line() {
    // Spec §7 `create`: a co-signer's seed at a mask letter gets T20c
    // without the fact line (J2 with `--seat-map B,D,E,C` typed for
    // `B,C,E,D`; `dan=cosigner:C`, so D lands on Dan's seat).
    let pointer = ptr("When create refuses a root");
    let net = "main";
    let mut j = root_fixtures::j2('C');
    j.keys_from_children(Network::Main, "");
    j.seat_map = "B,D,E,C".into();
    let o = run(&j, net, &[""]);
    code(&o, 2);
    let want = t20c(
        1,
        'D',
        &path_of(1, net),
        0,
        'B',
        &root_fp(&FX7, ""),
        net,
        base_of(net),
    );
    assert_text(&err(&o), &format!("mr: {want} {}", tail_of(&pointer)));
    lacks(&o, "err", "'s key is root 1's child");
    lacks(&o, "err", "listed by");
}

#[test]
fn fi_create_root_t20r_three_causes() {
    // Spec §7 `create` (T20r, P): no child seat of the root matches; its
    // causes (a) the root words or passphrase differ from `mr child`'s,
    // (b) the network differs, (c) the signers hold other words or a
    // passphrase. J1x's three.
    let pointer = ptr("When create refuses a root");
    let net = "main";
    let base = base_of(net);
    let want = |fp: &str| {
        format!(
            "{} {SITTING_WIPE} {}",
            t20r_head(&[0, 1], "B, D", fp, net, base),
            tail_of(&pointer)
        )
    };
    // (a) one passphrase typed into `mr child`, another into `create`.
    let j = root_fixtures::j1x(J1x::TwoPassphrases);
    let o = run_journey(&j, net, &[root_fixtures::J1X_CREATE_PASSPHRASE]);
    code(&o, 2);
    let fp_a = root_fp(&FX1, root_fixtures::J1X_CREATE_PASSPHRASE);
    assert_text(&err(&o), &format!("mr: {}", want(&fp_a)));
    // (b) `mr child` on signet against `create` on mainnet.
    let j = root_fixtures::j1x(J1x::ChildOnSignet);
    let o = run_journey(&j, net, &[""]);
    code(&o, 2);
    assert_text(&err(&o), &format!("mr: {}", want(&root_fp(&FX1, ""))));
    // (c) both signers hold a passphrase out of habit.
    let mut j = root_fixtures::j1();
    let mut sp = std::collections::BTreeMap::new();
    for i in [0, 1] {
        sp.insert(i, root_fixtures::J1X_SIGNER_PASSPHRASE.to_owned());
    }
    j.keys_for(
        Network::Main,
        "",
        &KeyRun {
            signer_passphrase: sp,
            ..KeyRun::default()
        },
    );
    let o = run_journey(&j, net, &[""]);
    code(&o, 2);
    assert_text(&err(&o), &format!("mr: {}", want(&root_fp(&FX1, ""))));
    for bad in [
        "make a new root",
        "wipe each",
        "wipe it",
        "without `--root`",
    ] {
        lacks(&o, "err", bad);
    }
    // No T20c beside it.
    assert!(
        !err(&o).contains("but the key given is not its key"),
        "{}",
        err(&o)
    );
}

#[test]
fn fi_create_root_t20r_mask_b_each_cause() {
    // Spec §7 `create`: a mask {B} root (one child seat) gets T20r for each
    // cause (FX5).
    let pointer = ptr("When create refuses a root");
    let net = "main";
    let base = base_of(net);
    for cause in [Cause::A, Cause::B, Cause::C] {
        let j = root_fixtures::j1x(J1x::MaskBOnly(cause));
        let pass = match cause {
            Cause::A => root_fixtures::J1X_CREATE_PASSPHRASE,
            _ => "",
        };
        let o = run_journey(&j, net, &[pass]);
        code(&o, 2);
        let want = format!(
            "{} {SITTING_WIPE} {}",
            t20r_head(&[0], "B", &root_fp(&FX5, pass), net, base),
            tail_of(&pointer)
        );
        assert_text(&err(&o), &format!("mr: {want}"));
        assert!(!err(&o).contains("but the key given is not its key"));
    }
}

#[test]
fn fi_create_root_t20r_fact_line_mask_bd_map_db() {
    // Spec §7 `create`: T20r carries T20c's fact line "for the seats it
    // names": a mask {B, D} root with `--seat-map D,B`.
    let pointer = ptr("When create refuses a root");
    let net = "main";
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    j.seat_map = "D,B".into();
    let o = run(&j, net, &[""]);
    code(&o, 2);
    let (p0, p1) = (path_of(0, net), path_of(1, net));
    let f0 = fact(
        0,
        'B',
        'D',
        &p0,
        "alice (creator), bob (heir)",
        1,
        &p1,
        "alice (creator)",
    );
    let f1 = fact(
        1,
        'D',
        'B',
        &p1,
        "alice (creator)",
        0,
        &p0,
        "alice (creator), bob (heir)",
    );
    let want = format!(
        "{} {f0}. {f1}. {SITTING_WIPE} {}",
        t20r_head(&[0, 1], "D, B", &root_fp(&FX1, ""), net, base_of(net)),
        tail_of(&pointer)
    );
    assert_text(&err(&o), &format!("mr: {want}"));
}

#[test]
fn fi_create_root_t20r_heir_key_at_mask_d() {
    // Spec §7 `create`: a mask {D} root with an heir's own key at D gets
    // T20r (FX6), the root-refusal tail and no remedy of its own.
    let pointer = ptr("When create refuses a root");
    let net = "main";
    let mut j = variant(
        root_fixtures::j1(),
        &[&FX6],
        &["alice=creator:B", "bob=heir:D"],
        "B,D",
    );
    j.keys_for(
        Network::Main,
        "",
        &KeyRun {
            own_seed: vec![1],
            ..KeyRun::default()
        },
    );
    let o = run(&j, net, &[""]);
    code(&o, 2);
    let want = format!(
        "{} {SITTING_WIPE} {}",
        t20r_head(&[1], "D", &root_fp(&FX6, ""), net, base_of(net)),
        tail_of(&pointer)
    );
    assert_text(&err(&o), &format!("mr: {want}"));
    for bad in ["wipe each", "make a new root", "mr root --letters"] {
        lacks(&o, "err", bad);
    }
    assert!(
        err(&o).contains("never wipe a signer that holds someone else's seed"),
        "{}",
        err(&o)
    );
}

// ---- the dry run, the missing key ---------------------------------------------------

#[test]
fn fi_create_root_no_keys_prints_every_path() {
    // Spec §7 `create`: the "has no key" refusal is "moved before the key
    // checks, so a dry run with no `--keys` prints every seat's path".
    let net = "main";
    let j = root_fixtures::j1();
    let o = run_journey(&j, net, &[""]);
    code(&o, 2);
    let e = err(&o);
    assert!(e.contains("mr: create needs a key for every seat"), "{e}");
    for (j, i) in [(0, 0), (1, 1)] {
        assert!(
            e.contains(&format!("typed @{j} at {}", path_of(i, net))),
            "{e}"
        );
    }
    assert!(e.contains("`mr` never generates a seed"), "{e}");
    assert!(!e.contains("seat(s)"), "T20r is not the dry run's:\n{e}");
    lacks(&o, "out", "card:");
}

#[test]
fn fi_create_root_has_no_key_tail() {
    // Spec §7 `create` *Root mode: keys*: the "has no key" refusal in a
    // `--root` run has, for a seat whose letter is in a mask, its tail, whose
    // `mr child` names `--letters <L>` (W-14 stage 1).
    let net = "main";
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    j.keys.truncate(1);
    let o = run_journey(&j, net, &[""]);
    code(&o, 2);
    let p1 = path_of(1, net);
    let want = format!(
        "@1 has no key: give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at {p1}; `mr` never generates a seed: on the offline computer, `mr child --network {net} --letters D`, root 1 typed at its prompt, prints root 1's child D's words; load them on a new or empty signer for this seat, and on no other unless its own seed is backed up, with no passphrase and export the key at {p1}; do not wipe the offline computer yet: at this sitting it is wiped once, at its end, after the closing checklist (the wipe line, its last step)"
    );
    contains(&o, "err", &format!("mr: {want}"));
    // Run what you print (no card), the root typed at its prompt: exit 0,
    // D's words only.
    let e = err(&o);
    let spans: Vec<&str> = e
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|x| x.starts_with("mr child "))
        .collect();
    assert_eq!(spans.len(), 1, "{e}");
    let mut args = crate::fj1_common::shell_words(spans[0]);
    assert_eq!(args.remove(0), "mr");
    let r = run_with_stdin(&args, &format!("{}\n\n\n\n", FX1.words));
    code(&r, 0);
    let words = |l: char| {
        root_fixtures::child_seed(&FX1, l, Network::Main, "", "")
            .words_text()
            .to_string()
    };
    let all = format!("{}{}", out(&r), err(&r));
    assert!(all.contains(&words('D')), "{all}");
    assert!(!all.contains(&words('B')), "{all}");
    // A seat whose letter is in no mask keeps today's text.
    let mut j = variant(
        root_fixtures::j1(),
        &[&FX5],
        &["alice=creator:B", "bob=heir:D"],
        "B,D",
    );
    j.keys_from_children(Network::Main, "");
    j.keys.truncate(1);
    let o = run_journey(&j, net, &[""]);
    code(&o, 2);
    let plain = format!(
        "@1 has no key: give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at {p1}; `mr` never generates a seed"
    );
    contains(&o, "err", &format!("mr: {plain}"));
    lacks(&o, "err", "on the offline computer, `mr child");
    // The spec's "`mr` never generates a seed" (TRACE `m13a_create_never_generates_seed`).
}

#[test]
fn fi_create_root_zero_replaced_names_root_child() {
    // Spec §7 `create`: a `00000000` record that T20c accepts "gets the
    // child's fingerprint through the same `zero_replaced` print as a given
    // seed's".
    let net = "main";
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let child_b = root_fixtures::child_seed(&FX1, 'B', Network::Main, "", "");
    let fp = child_b.master_fingerprint();
    let o = run_journey(&zero_fp(j, 0), net, &[""]);
    code(&o, 0);
    let want = format!(
        "seat @0: the key's fingerprint 00000000 is replaced by root 1's child B's {fp}; mint any mk1 plate of this seat with `mk encode --origin-fingerprint {fp}`, as the `mk encode` lines printed here do, never from the record; in the closing checklist's `verify` line, write {fp} in place of 00000000"
    );
    contains(&o, "out", &want);
    // The card declares the child's fingerprint for it.
    let c = mr_codec::chunked::decode_strings(&card_strings(&o), Network::Main).expect("the card");
    assert_eq!(
        c.card_seats().fingerprints[0].map(|f| f.to_string()),
        Some(fp.to_string())
    );
}

// ---- the fingerprint line, the plate strings, what stdout holds -----------------------

#[test]
fn fi_create_root_fingerprint_line_on_stderr() {
    // Spec §5c: "root <n>'s fingerprint with this passphrase: <fp>; network
    // <net>, base index <b>", on stderr only, before the checks.
    for (network, pass) in [("main", ""), ("main", "pw"), ("signet", "")] {
        let mut j = root_fixtures::j1();
        j.keys_from_children(net_of(network), pass);
        let o = run_journey(&j, network, &[pass]);
        code(&o, 0);
        let want = fp_line(1, &root_fp(&FX1, pass), network, base_of(network));
        contains(&o, "err", &want);
        lacks(&o, "out", &root_fp(&FX1, pass));
        lacks(&o, "out", "fingerprint with this passphrase");
    }
    // On a refused run too: it comes before the checks.
    let j = root_fixtures::j1x(J1x::ChildOnSignet);
    let o = run_journey(&j, "main", &[""]);
    code(&o, 2);
    contains(
        &o,
        "err",
        &fp_line(1, &root_fp(&FX1, ""), "main", base_of("main")),
    );
    // Two roots: each its own line.
    let mut j = root_fixtures::j3b();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &["", ""]);
    code(&o, 0);
    for (n, r) in [(1, &FX3), (2, &FX4)] {
        contains(
            &o,
            "err",
            &fp_line(n, &root_fp(r, ""), "main", base_of("main")),
        );
    }
}

#[test]
fn fi_create_root_plate_string_after_every_check() {
    // Spec §5c: once root <n> passes every check of the run, `create`
    // prints "root <n>'s plate: engrave this ms1 string: <string>" on
    // stderr's seed-print channel only; a refused run prints none.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    let s = plate_after(&err(&o), "root 1's plate: engrave this ms1 string:");
    assert!(s.starts_with("ms1"), "{s}");
    // The string decodes (ms-codec) to the root's entropy, in the `0x00`
    // form.
    assert_eq!(ms1_entropy(&s), entropy_of(&FX1).to_vec());
    assert_eq!(s, root_plate_string(&entropy_of(&FX1)).expect("plate"));
    lacks(&o, "out", &s);
    // T8 given it exits 0.
    let card = card_strings(&o);
    let mut a = vec!["child".to_owned(), "--check".into()];
    a.extend(card);
    let o8 = run_with_stdin(&a, &format!("{s}\n\n\n\n"));
    code(&o8, 0);
    // `mr root`'s output holds no ms1 string (FI-3), and a refused run
    // prints none.
    for (refused, pass) in [
        (
            root_fixtures::j1x(J1x::TwoPassphrases),
            root_fixtures::J1X_CREATE_PASSPHRASE,
        ),
        (root_fixtures::j1x(J1x::SignerPassphraseAtCreate), ""),
    ] {
        let o = run_journey(&refused, "main", &[pass]);
        code(&o, 2);
        assert!(ms1_strings(&err(&o)).is_empty(), "{}", err(&o));
        lacks(&o, "err", "engrave this ms1 string");
    }
}

#[test]
fn fi_create_root_heir_plate_string_on_stderr() {
    // Spec §5c: "kit <name>, ms1 plate of <L>: engrave this ms1 string:
    // <string>" for an heir's child's plate, on stderr; these replace the
    // `ms encode` mint lines for those plates.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    let s = plate_after(
        &err(&o),
        "kit bob, ms1 plate of D: engrave this ms1 string:",
    );
    let child = root_fixtures::child_seed(&FX1, 'D', Network::Main, "", "");
    assert_eq!(
        ms1_entropy(&s),
        mr_codec::root::words_entropy(&child.words_text())
            .expect("its entropy")
            .to_vec()
    );
    lacks(&o, "out", &s);
    // No `ms encode` line for a plate a root made.
    let all = format!("{}{}", out(&o), err(&o));
    assert!(
        !all.contains("kit bob, ms1 plate of seed D: to mint it"),
        "{all}"
    );
    assert!(
        !all.lines()
            .any(|l| l.starts_with("kit bob") && l.contains("ms encode")),
        "{all}"
    );
    // The creator's seeds are the root plate's: no plate string of hers.
    assert!(!err(&o).contains("kit alice, ms1 plate of"), "{}", err(&o));
}

#[test]
fn fi_create_root_stdout_holds_no_secret_or_root_fingerprint() {
    // Spec §5c *Where secrets print*: "every secret root mode prints goes
    // to stderr's seed-print channel only, never to stdout"; the
    // root-fingerprint lines too.
    for pass in ["", "pw"] {
        let mut j = root_fixtures::j1();
        j.keys_from_children(Network::Main, pass);
        let o = run_journey(&j, "main", &[pass]);
        code(&o, 0);
        let so = out(&o);
        assert!(
            ms1_strings(&so).is_empty(),
            "an ms1 string on stdout:\n{so}"
        );
        assert!(
            !so.contains(&head3(FX1.words)),
            "the root's words on stdout"
        );
        for l in ['B', 'D'] {
            let c = root_fixtures::child_seed(&FX1, l, Network::Main, pass, "");
            assert!(
                !so.contains(&head3(&c.words_text())),
                "child {l}'s words on stdout"
            );
        }
        for p in ["", "pw"] {
            assert!(
                !so.contains(&root_fp(&FX1, p)),
                "a root fingerprint on stdout"
            );
        }
        // stderr holds the plate strings.
        assert!(ms1_strings(&err(&o)).len() >= 2, "{}", err(&o));
    }
}

#[test]
fn fi_create_root_report_first_line() {
    // Spec §7 `create` *Shapes and root mode*: "a `--root` run's report
    // starts" with the root-mode line.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    assert_eq!(out(&o).lines().next(), Some(FIRST_LINE), "{}", out(&o));
    // A refused run's report starts with it too.
    let stdin = format!("{}\n\nhorse\nhorsf\n", FX1.words);
    let o = run_with_stdin(&j.create_args("main", true), &stdin);
    code(&o, 2);
    assert_eq!(out(&o).lines().next(), Some(FIRST_LINE), "{}", out(&o));
    // A run without `--root` has no such line.
    let o = run_with_stdin(&j.create_args("main", false), "");
    code(&o, 0);
    lacks(&o, "out", "root mode: run this only");
}

// ---- letter A, the report, the passphrase line, the warnings --------------------------

#[test]
fn fi_create_root_letter_a_lines() {
    // Spec §5c: another letter-A seed "is not refused": `create` prints
    // "seed <n> (seat @<i>) has letter A, like root <n>: tell the plates
    // apart by their labels" and, when the creator lists it, labels its
    // plate "seed A (your own seed, not a root)".
    let line = |n: usize, i: usize| {
        format!(
            "seed {n} (seat @{i}) has letter A, like root 1: tell the plates apart by their labels"
        )
    };
    // J2, Dan's letter A: the labels line, nothing refuses.
    let mut j = root_fixtures::j2('A');
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    contains(&o, "out", &line(1, 1));
    // The creator lists her own A (seat @2): its plate's label.
    let mut j = variant(
        root_fixtures::j1c(),
        &[&FX1],
        &["alice=creator:A,B,D", "bob=heir:D"],
        "B,D,A",
    );
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    contains(&o, "out", &line(1, 2));
    contains(
        &o,
        "out",
        "kit alice: label the plate \"seed A (your own seed, not a root)\"",
    );
    // The hot child lands on A (FX1 with the passphrase `p4`, parent B) and
    // a role lists `hot`: the creator's kit holds the root plate and a second
    // letter-A plate.
    let mut j = root_fixtures::j4();
    j.roles = args(&["alice=creator:B,D,hot", "bob=heir:D"]);
    j.keys_from_children(Network::Main, "p4");
    let o = run_after(&j, "main", &["p4"], "Alice's phone\n");
    code(&o, 0);
    contains(
        &o,
        "out",
        "kit alice: two letter-A plates in this kit: only the hot child's goes on a hot device",
    );
    assert!(!err(&o).contains("kit bob, ms1 plate of A"), "{}", err(&o));
    let plate = plate_after(
        &err(&o),
        "kit alice, ms1 plate of A: engrave this ms1 string:",
    );
    assert!(plate.starts_with("ms1"), "{plate}");
    // A run with no letter-A seat prints neither.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    lacks(&o, "out", "has letter A, like root");
}

#[test]
fn fi_create_root_on_no_signer_line() {
    // Spec §5c: `create` prints "root <n> is on no signer: if you made it
    // on one, wipe it there before you deposit" (P), per root.
    let mut j = root_fixtures::j3b();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &["", ""]);
    code(&o, 0);
    for n in [1, 2] {
        contains(&o, "out", &on_no_signer(n));
    }
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    contains(&o, "out", &on_no_signer(1));
    lacks(&o, "out", &on_no_signer(2));
}

#[test]
fn fi_create_root_report_per_shape_and_one_root_lines() {
    // Spec §7 `create` *Root mode: report*: "root <n>'s children alone
    // spend shape <k> at once" where true; "after <delay>, root <n> alone
    // spends shape <k>'s <path>" where true; with one root the one-root
    // report line; "root <n> has now made letters <list>; it makes no other
    // card".
    let one_root = |n: usize| {
        format!(
            "every seed of yours on this card comes from root {n}: whoever holds its plate and passphrase spends every shape, every hot wallet of these seeds included; keep it as you would keep all your seeds together, in your kit at a place apart from the card and from the first card's notes, which stay with a card copy"
        )
    };
    let made = |n: usize, list: &str| {
        format!("root {n} has now made letters {list}; it makes no other card")
    };
    // J2: the root makes the creator's @0 and Bob's @3; Dan's and Eve's
    // seats are not its: the heir path only, after 52560 blocks.
    let mut j = root_fixtures::j2('C');
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    contains(
        &o,
        "out",
        "after 52,560 blocks (328 to 402 days), root 1 alone spends shape 0's heir path",
    );
    lacks(&o, "out", "alone spend shape 0 at once");
    contains(&o, "out", &made(1, "B and D"));
    contains(&o, "out", &one_root(1));
    // J3: seven children make every seat, so the root's children alone
    // spend shapes 0, 1 and 2 at once.
    let mut j = root_fixtures::j3();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    contains(
        &o,
        "out",
        "root 1's children alone spend shapes 0, 1 and 2 at once",
    );
    for k in 0..3 {
        contains(
            &o,
            "out",
            &format!(
                "after 52,560 blocks (328 to 402 days), root 1 alone spends shape {k}'s heir path"
            ),
        );
    }
    contains(&o, "out", &made(1, "B, C, D, E, F, G and H"));
    // J1: the owner's key alone spends at once.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    contains(&o, "out", "root 1's children alone spend shape 0 at once");
    // Two roots (J3b): no one-root line, one "has now made" line each.
    let mut j = root_fixtures::j3b();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &["", ""]);
    code(&o, 0);
    contains(&o, "out", &made(1, "B, C, D, G and H"));
    contains(&o, "out", &made(2, "E and F"));
    lacks(
        &o,
        "out",
        "every seed of yours on this card comes from root",
    );
    // A creator who also lists a seed no root made (J1c): not "every seed".
    let mut j = root_fixtures::j1c();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    lacks(
        &o,
        "out",
        "every seed of yours on this card comes from root",
    );
}

#[test]
fn fi_create_root_passphrase_line_every_root_run() {
    // Spec §5c: the passphrase line prints "in every `--root` run", worded
    // conditionally, the same with and without a root passphrase.
    let mut outs = Vec::new();
    for pass in ["", "pw"] {
        let mut j = root_fixtures::j1();
        j.keys_from_children(Network::Main, pass);
        let o = run_journey(&j, "main", &[pass]);
        code(&o, 0);
        contains(&o, "out", &passphrase_line(1));
        outs.push(o);
    }
    // The line is the same in both runs.
    let line = |o: &Output| {
        out(o)
            .lines()
            .filter(|l| l.contains("it is your secret alone"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(line(&outs[0]), line(&outs[1]));
    // Two roots: one line each.
    let mut j = root_fixtures::j3b();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &["", ""]);
    code(&o, 0);
    contains(&o, "out", &passphrase_line(1));
    contains(&o, "out", &passphrase_line(2));
    // A run without `--root` prints none.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_with_stdin(&j.create_args("main", false), "");
    code(&o, 0);
    lacks(&o, "out", "it is your secret alone");
}

#[test]
fn fi_create_root_t22_root_form() {
    // Spec §5c (T22, root form, W, stderr): printed whenever a non-empty
    // root passphrase is typed and its repeat matches; not after an empty
    // one.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "pw");
    let o = run_journey(&j, "main", &["pw"]);
    code(&o, 0);
    contains(&o, "err", T22_ROOT);
    lacks(&o, "out", "passphrases are hard to remember");
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    lacks(&o, "err", "passphrases are hard to remember");
    // A mismatched repeat prints it not.
    let stdin = format!("{}\n\nhorse\nhorsf\n", FX1.words);
    let o = run_with_stdin(&j.create_args("main", true), &stdin);
    lacks(&o, "err", "passphrases are hard to remember");
}

#[test]
fn fi_create_root_t24_on_stderr_quotes_default_label() {
    // Spec §5c (T24, W): with `--root-label-set-id`, `create` prints the
    // label warning on stderr before its checks; its last sentence quotes
    // the default label.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    j.extra_args.push("--root-label-set-id".into());
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    contains(&o, "err", &t24(1));
    lacks(&o, "out", "plausible deniability");
    assert!(
        err(&o).contains(&format!("(\"{DEFAULT_LABEL}\")")),
        "{}",
        err(&o)
    );
    // Before its checks: a refused run (T20r) prints it too.
    let mut j = root_fixtures::j1x(J1x::ChildOnSignet);
    j.extra_args.push("--root-label-set-id".into());
    let o = run_journey(&j, "main", &[""]);
    code(&o, 2);
    contains(&o, "err", &t24(1));
    // Without the flag, none.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_journey(&j, "main", &[""]);
    code(&o, 0);
    lacks(&o, "err", "puts this card's set id on root");
    // Two roots, one warning each.
    let mut j = root_fixtures::j3b();
    j.keys_from_children(Network::Main, "");
    j.extra_args.push("--root-label-set-id".into());
    let o = run_journey(&j, "main", &["", ""]);
    code(&o, 0);
    contains(&o, "err", &t24(1));
    contains(&o, "err", &t24(2));
}

// ---- the order of the run, the re-run ---------------------------------------------------

#[test]
fn fi_create_root_order_of_the_run() {
    // Spec §7 `create` *Root mode: order of the run* (fold J slice J2's
    // wording): usage checks (T25, §5e; then T14, T16); keys read; seeds; per
    // root its lines, the root-form refusal, T4, T4m, the published tail, its
    // passphrase prompts (T7); T5; the mask checks (disjoint masks, T11m, T6,
    // a `--seeds` letter in a mask); the chain; T10; the "has no key"
    // refusal; T20r per root, else T20c; the letter checks; the hot search
    // and the rest.
    let net = "main";
    // T25 (AT23, usage) before T16: no `--root-first-card` and no map.
    let j = root_fixtures::j1();
    let a: Vec<String> = without(&j.create_args(net, true), "--seat-map")
        .into_iter()
        .filter(|x| x != "--root-first-card")
        .collect();
    let o = run_with_stdin(&a, &j.stdin(&[""]));
    code(&o, 8);
    contains(
        &o,
        "err",
        "mr: `--root` makes the first card of a new seed set, and only that card. Type `--root-first-card` to confirm that no card has ever been made from root 1 on main (a re-run at the first card's sitting is the same first card). `mr` cannot check this: it is your statement. If it is false, `create` makes again every seed root 1 made before, at the same letters: a holder who has left, or a thief who took one of those seeds' plates or signers, then holds a key to the new set, and the new set shares seeds with the old one. To add to an existing set use `mr create --addendum-to` with ordinary seeds; a new root joins a set only on a successor that replaces every seat the old root made (`--supersedes --root - --root-first-card --replace …`)",
    );
    lacks(&o, "err", T16);
    // T16 (usage) before the keys: no map, no keys.
    let j = root_fixtures::j1();
    let a = without(&j.create_args(net, true), "--seat-map");
    let o = run_with_stdin(&a, &j.stdin(&[""]));
    code(&o, 64);
    contains(&o, "err", T16);
    // T2 before any root is asked for.
    let mut jk = root_fixtures::j1();
    jk.keys_from_children(Network::Main, "");
    let mut a = jk.create_args(net, true);
    a.push("--no-fingerprints".into());
    let o = run_with_stdin(&a, &jk.stdin(&[""]));
    code(&o, 2);
    contains(&o, "err", T2);
    assert!(!err(&o).contains(&prompt_root(1)), "{}", err(&o));
    // A root refusal (T4) before the passphrase prompt, before T11m.
    let mut j = root_fixtures::j1();
    j.seat_map = "B,E".into();
    j.keys_from_children(Network::Main, "");
    let b = root_fixtures::own_seed('B', 0, "").words_text().to_string();
    let o = run_with_stdin(&j.create_args(net, true), &format!("{b}\n\n\n\n"));
    code(&o, 2);
    contains(&o, "err", "root 1 has letter B");
    // T7 before T5: the repeat differs and the key is the root's.
    let root_seed =
        Seed::from_entropy(SeedLanguage::English, &entropy_of(&FX1)[..], "").expect("root seed");
    let mut j5 = with_record(jk.clone(), 0, &root_seed, Network::Main);
    j5.roots = vec![&FX1];
    let o = run_with_stdin(
        &j5.create_args(net, true),
        &format!("{}\n\nhorse\nhorsf\n", FX1.words),
    );
    code(&o, 2);
    contains(&o, "err", &t7(1));
    // T5 before the mask checks (T11m: `--seat-map B,E`).
    let mut j = with_record(jk.clone(), 0, &root_seed, Network::Main);
    j.seat_map = "B,E".into();
    let o = run_journey(&j, net, &[""]);
    code(&o, 2);
    contains(&o, "err", "root 1 fills seat @0 of key record");
    // The mask checks (warnings since W-14 stage 3) before the "has no key"
    // refusal: T11m with a key missing.
    let mut j = jk.clone();
    j.seat_map = "B,E".into();
    j.keys.truncate(1);
    let o = run_journey(&j, net, &[""]);
    code(&o, 2);
    contains(
        &o,
        "err",
        "warning: root 1's plate names D, which no seat of this card takes",
    );
    contains(&o, "err", "@1 has no key");
    // The "has no key" refusal before T20r/T20c: seat @1 missing, seat @0's
    // key wrong.
    let mut j = root_fixtures::j1();
    j.keys_for(
        Network::Main,
        "",
        &KeyRun {
            own_seed: vec![0],
            ..KeyRun::default()
        },
    );
    j.keys.truncate(1);
    let o = run_journey(&j, net, &[""]);
    code(&o, 2);
    contains(&o, "err", "@1 has no key");
    lacks(&o, "err", "but the key given is not its key");
}

#[test]
fn fi_create_root_rerun_prints_the_same_strings() {
    // Spec §7 `create`: "a re-run of that run's command line at its
    // sitting to print a plate's string again" is the same first card: the
    // same root and heir ms1 strings, the same card.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "pw");
    let first = run_journey(&j, "main", &["pw"]);
    let second = run_journey(&j, "main", &["pw"]);
    code(&first, 0);
    code(&second, 0);
    assert_eq!(card_strings(&first), card_strings(&second));
    for prefix in [
        "root 1's plate: engrave this ms1 string:",
        "kit bob, ms1 plate of D: engrave this ms1 string:",
    ] {
        assert_eq!(
            plate_after(&err(&first), prefix),
            plate_after(&err(&second), prefix)
        );
    }
    assert_eq!(out(&first), out(&second));
    // Another root passphrase is another card and other strings.
    let mut other = root_fixtures::j1();
    other.keys_from_children(Network::Main, "");
    let third = run_journey(&other, "main", &[""]);
    assert_ne!(card_strings(&first), card_strings(&third));
    assert_ne!(
        plate_after(
            &err(&first),
            "kit bob, ms1 plate of D: engrave this ms1 string:"
        ),
        plate_after(
            &err(&third),
            "kit bob, ms1 plate of D: engrave this ms1 string:"
        )
    );
    // The root plate is the root's, passphrase or not.
    assert_eq!(
        plate_after(&err(&first), "root 1's plate: engrave this ms1 string:"),
        plate_after(&err(&third), "root 1's plate: engrave this ms1 string:")
    );
}

#[test]
fn fi_create_root_no_fp_known_names_no_refused_flag() {
    // Spec §5c (FIX xr create shapes item 5): in a `--root` run (T2 refuses
    // `--no-fingerprints`) the "no master fingerprint known" refusal leaves
    // out its `--no-fingerprints` clause. J2 on signet, eve's seat @2 given
    // as a privacy-preserving mk1 plate of her own key, as `mk encode
    // --privacy-preserving` mints it.
    use std::str::FromStr;
    let mut j = root_fixtures::j2('A');
    j.keys_from_children(Network::Signet, "");
    let rec = j
        .keys
        .iter()
        .find(|k| k.starts_with("@2="))
        .expect("eve's key")
        .clone();
    let xpub =
        bitcoin::bip32::Xpub::from_str(rec.split(']').nth(1).expect("record")).expect("xpub");
    let path = bitcoin::bip32::DerivationPath::from_str("m/270028'/1'/2'").expect("path");
    // Before the letter is known `create`'s
    // `mk encode` lines name another wallet: this plate is untied.
    let kc = mk_codec::KeyCard::new(Vec::new(), None, path, xpub);
    let plate = mk_codec::encode(&kc).expect("mk1").join(" ");
    j.keys = j
        .keys
        .iter()
        .map(|k| {
            if k.starts_with("@2=") {
                format!("@2={plate}")
            } else {
                k.clone()
            }
        })
        .collect();
    let args = j.create_args("signet", true);
    let stdin = j.stdin(&[""]);
    let o = run_with_stdin(&args, &stdin);
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("mr: seat 2: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint"),
        "the refusal: {e}"
    );
    // The clause's rerun, run as the base printed it, meets T2.
    let mut again = args.clone();
    again.push("--no-fingerprints".into());
    let e2 = err(&run_with_stdin(&again, &stdin));
    assert!(
        !(e2.contains("root mode needs fingerprints on the card")
            && e.contains("`--no-fingerprints`")),
        "the refusal offers `--no-fingerprints`, and the rerun it prints is refused by T2:\nfirst: {e}\nrerun: {e2}"
    );
}

/// `create --root -` of J1 on signet, its root's passphrase `TREZOR` and a
/// space, with `extra` flags.
fn create_edge(extra: &[&str]) -> Output {
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Signet, "TREZOR ");
    let mut a = j.create_args("signet", true);
    a.extend(extra.iter().map(|s| (*s).to_owned()));
    run_with_stdin(&a, &format!("{}\n\nTREZOR \nTREZOR \n", FX1.words))
}

/// Errata E120.
#[test]
fn edge_space_create_root_refuses() {
    let o = create_edge(&[]);
    code(&o, 8);
    assert!(
        err(&o).contains("the passphrase from the prompt begins or ends with spaces, tabs or a byte-order mark, so it was not used."),
        "{}",
        err(&o)
    );
    assert!(!out(&o).contains("mr1"), "no card minted: {}", out(&o));
    let o = create_edge(&["--passphrase-exact"]);
    code(&o, 0);
    // Errata E196: every reader needs the flag too, which the run says.
    let e = err(&o);
    assert_eq!(e.matches(EDGE_MADE_WORDS).count(), 1, "{e}");
    assert!(e.contains(&edge_made("root 1's")), "{e}");
}

/// `create --root -` takes a passphrase of 1 to 100 printable ASCII
/// characters, and no flag lifts that. What the refusal says to do instead, done.
#[test]
fn passphrase_limit_create_root_refuses() {
    let p = "TRE\tZOR";
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Signet, p);
    let stdin = format!("{}\n\n{p}\n{p}\n", FX1.words);
    for exact in [&[][..], &["--passphrase-exact"][..]] {
        let mut a = j.create_args("signet", true);
        a.extend(exact.iter().map(|s| (*s).to_owned()));
        let o = run_with_stdin(&a, &stdin);
        code(&o, 8);
        assert!(
            err(&o).contains("mr: root 1's passphrase holds a character at place 4 that is not printable ASCII, so it was not used. A new card takes a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces. If this root already has this passphrase, leave out `--root` and `--root-first-card`, and give its seats' keys from their signers with `--keys`."),
            "{}",
            err(&o)
        );
        assert!(!out(&o).contains("mr1"), "no card minted: {}", out(&o));
    }
    // The same command without the two flags; its keys are given already.
    let o = run_with_stdin(&j.create_args("signet", false), "");
    code(&o, 0);
    // The root still grows the children of that card.
    let mut a: Vec<String> = ["child", "--check", "--network", "signet"]
        .map(str::to_owned)
        .to_vec();
    a.extend(card_strings(&o));
    let o = run_with_stdin(&a, &stdin);
    code(&o, 0);
    assert!(out(&o).contains("letter B: matched"), "{}", out(&o));
    assert!(!err(&o).contains("cannot go on a plate"), "{}", err(&o));
}

/// The words of errata E196's note on a passphrase that is made.
const EDGE_MADE_WORDS: &str = "passphrase begins or ends with spaces";

/// Errata E196's note on a passphrase that is made, for `whose`.
fn edge_made(whose: &str) -> String {
    format!(
        "note: {whose} passphrase begins or ends with spaces, tabs or a byte-order mark. Write that down with it. Every mr command that reads it needs --passphrase-exact; without that flag mr removes those characters, and another wallet opens."
    )
}

/// Errata E196's note on a passphrase read at a prompt, after `mr: `.
const EDGE_REMOVED: &str = "mr: the passphrase from the prompt began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command.";

/// `child --check` of `card` with `flags` and the root's passphrase typed as
/// `first` and `again`.
fn child_check(card: &[String], flags: &[&str], first: &str, again: &str) -> Output {
    let mut a: Vec<String> = ["child", "--check", "--network", "signet"]
        .map(str::to_owned)
        .to_vec();
    a.extend(flags.iter().map(|s| (*s).to_owned()));
    a.extend(card.iter().cloned());
    run_with_stdin(&a, &format!("{}\n\n{first}\n{again}\n", FX1.words))
}

/// Errata E196, superseding E120 here: `child --check` takes the passphrase
/// as typed only with `--passphrase-exact`; without it the space is removed,
/// with a note, and the root is then another one.
#[test]
fn edge_space_child_check_reads_as_typed() {
    let o = create_edge(&["--passphrase-exact"]);
    code(&o, 0);
    let card = card_strings(&o);
    let o = child_check(&card, &["--passphrase-exact"], "TREZOR ", "TREZOR ");
    code(&o, 0);
    assert!(out(&o).contains("letter B: matched"), "{}", out(&o));
    assert!(!err(&o).contains("began or ended with"), "{}", err(&o));
    assert!(!err(&o).contains(EDGE_MADE_WORDS), "{}", err(&o));
    let o = child_check(&card, &[], "TREZOR ", "TREZOR ");
    code(&o, 1);
    assert_eq!(err(&o).matches(EDGE_REMOVED).count(), 1, "{}", err(&o));
    assert!(!err(&o).contains("TREZOR"), "{}", err(&o));
}

/// Errata E196: the root's two entries of `child --check` lose the characters
/// at their ends before they are compared; one that holds nothing else is
/// refused.
#[test]
fn edge_space_child_check_strips() {
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Signet, "TREZOR");
    let o = run_with_stdin(
        &j.create_args("signet", true),
        &format!("{}\n\nTREZOR\nTREZOR\n", FX1.words),
    );
    code(&o, 0);
    let card = card_strings(&o);
    let o = child_check(&card, &[], "TREZOR ", "TREZOR");
    code(&o, 0);
    assert!(out(&o).contains("letter B: matched"), "{}", out(&o));
    assert_eq!(err(&o).matches(EDGE_REMOVED).count(), 1, "{}", err(&o));
    let o = child_check(&card, &[], "  ", "  ");
    code(&o, 8);
    assert!(
        err(&o).contains("mr: the passphrase from the prompt held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, answer with an empty line."),
        "{}",
        err(&o)
    );
}

/// EOF at root 1’s passphrase prompt exits 2 and mints no card.
#[test]
fn create_root_passphrase_end_of_input_refused() {
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Signet, "");
    let stdin = format!("{}\n\n", FX1.words);
    let o = run_with_stdin(&j.create_args("signet", true), &stdin);
    code(&o, 2);
    assert!(
        err(&o).contains("root 1's passphrase was asked for on stdin, and none was given"),
        "{}",
        err(&o)
    );
    assert!(!out(&o).contains("mr1"), "no card minted: {}", out(&o));
}
