//! Spec PR 54 ("Build readings of PRs 51 and 52", §4 status entry and its
//! Build impact) at the CLI: `export`'s coin-type warning tagged per card
//! in a run of several cards (item 4), and the hand-out deadline
//! guardrail's note and override line picked by the open test's verdict
//! (item 5). Items 1, 3 and 6 sit beside the rows they extend
//! (`pr51_build.rs`, `pr45_build.rs`, `pr52_build.rs`). Each test is one
//! TRACE row (its name is the row's).

use crate::m11_common;
use crate::m12_common;

use std::process::Output;

use m11_common::*;
use m12_common::seeds;
use mr_codec::Network;
use mr_codec::rows::Preset;

/// Stderr's lines.
fn err_lines(o: &Output) -> Vec<String> {
    err(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_owned)
        .collect()
}

// ---- item 4: the coin-type warning in a run of several cards ---------------------

/// The coin-type warning of a card at coin type 0' read on signet (§7).
const COIN: &str = "this card's origin paths carry coin type 0' (mainnet), but --network is signet: the card is read on signet, as given; if the wallet is on mainnet, rerun with `--network main`";

/// A card of `template` whose seats share the origin path
/// `m/48'/<coin>'/0'/2'` (an `upgrade`-issued card's md1 paths), its strings
/// encoded for `network`: the strings and the card digest's first 8 hex
/// digits.
pub(crate) fn coin_card(template: &str, coin: u32, network: Network) -> (Vec<String>, String) {
    let mut fx = Fx::new(template);
    fx.shared_path = true;
    let (mut d, letters) = fx.descriptor();
    let h = |value: u32| md_codec::PathComponent {
        hardened: true,
        value,
    };
    d.path_decl.paths = md_codec::PathDeclPaths::Shared(md_codec::OriginPath {
        components: vec![h(48), h(coin), h(0), h(2)],
    });
    let header = fx.header(&d, &letters);
    let strings =
        mr_codec::chunked::encode_card_strings(&header, &d, network).expect("card encodes");
    let card = mr_codec::chunked::decode_strings(&strings, network).expect("decodes");
    let d8 = card.digest().to_hex()[..8].to_owned();
    (strings, d8)
}

/// A card of `template` whose seats share mainnet's origin path
/// `m/48'/0'/0'/2'` (coin type 0', an `upgrade`-issued card's md1 paths),
/// encoded for signet: its strings and the card digest's first 8 hex digits.
pub(crate) fn coin0(template: &str) -> (Vec<String>, String) {
    coin_card(template, 0, Network::Signet)
}

/// `mr export` of `cards` read with `--network signet`, epochs `0..0`,
/// the default owners' seeds given (the cards share them).
fn export_signet(cards: &[&Vec<String>]) -> Output {
    let owners: Vec<mr_codec::corpus_m10a::SeedSpec> = (0..3)
        .map(|i| mr_codec::corpus_m10a::SeedSpec::tag(i, TAG))
        .collect();
    let refs: Vec<&mr_codec::corpus_m10a::SeedSpec> = owners.iter().collect();
    let sd = seeds_arg(&refs);
    let mut a = args("export", cards[0], &["--network", "signet", "--seeds", &sd]);
    for c in &cards[1..] {
        a.extend(["--card".to_owned(), c.join(" ")]);
    }
    a.extend(["--epochs", "0..0"].map(str::to_owned));
    mr(&a)
}

#[test]
fn pr54_export_coin_type_warning_tagged_per_card() {
    // §4, §7 (build readings of PRs 51 and 52, item 4): in an `export` of
    // two cards whose origin paths carry coin type 0', read with
    // `--network signet`, the coin-type warning prints once per card, each
    // "warning: card <c> [<d8>]: …", never untagged; a one-card run
    // prints it untagged.
    let (a, da) = coin0("wsh(multi(2,@0,@1,@2))");
    let (b, db) = coin0("wsh(multi(1,@0,@1,@2))");
    assert_ne!(da, db);
    let o = export_signet(&[&a, &b]);
    code(&o, 0);
    let lines = err_lines(&o);
    for (c, d) in [(1, &da), (2, &db)] {
        let want = format!("warning: card {c} [{d}]: {COIN}");
        let n = lines.iter().filter(|l| **l == want).count();
        assert_eq!(n, 1, "{want}\n{}", err(&o));
    }
    let untagged = format!("warning: {COIN}");
    assert!(!lines.contains(&untagged), "{}", err(&o));
    // A one-card run: untagged.
    let o = export_signet(&[&a]);
    code(&o, 0);
    let lines = err_lines(&o);
    assert_eq!(
        lines.iter().filter(|l| **l == untagged).count(),
        1,
        "{}",
        err(&o)
    );
    lacks(&o, "warning: card 1 [");
}

// ---- item 5: the hand-out deadline guardrail on a lock that `open` set ------------

/// The note of a deadline refusal of only `open` locks when the open test
/// passed the member (§6).
const NOTE_PASSED: &str = "(a lock that `open` set: `--open-slot` lifts this)";

/// The note when the open test refused it (§6).
const NOTE_REFUSED: &str = "(the open row's lock: `--open-slot` lifts this too)";

/// The spend line (§6).
const SPEND: &str = "to spend from this member rather than hand it out, run `mr member` with `--for-spend`, which skips this guardrail";

/// `mr address --epoch 0 --slot <slot> --index 0` of `fx` at [`TIP`] on
/// testnet, every owner's seed given, and `extra`.
fn address(fx: &Fx, slot: usize, extra: &[&str]) -> Output {
    let all: Vec<usize> = (0..fx.owners.len()).collect();
    let sd = seeds(fx, &all);
    let s = slot.to_string();
    let mut a = args("address", &fx.strings(), &["--network", "testnet"]);
    a.extend(tip_args());
    a.extend(["--epoch", "0", "--slot", &s, "--index", "0", "--seeds", &sd].map(str::to_owned));
    a.extend(extra.iter().map(|x| (*x).to_owned()));
    mr(&a)
}

/// Asserts `o` is the deadline refusal of only an `open` lock that the
/// open test passed: the note, then the spend line, then "why:", then
/// "override: --open-slot", exit 8 (errata E105), with no open-test refusal and no
/// `--accept-deadline` override.
#[track_caller]
fn refused_open_lock_only(o: &Output) {
    code(o, 8);
    let lines = err_lines(o);
    let at = |t: &str| {
        lines
            .iter()
            .position(|l| l == t)
            .unwrap_or_else(|| panic!("no line {t:?} in:\n{}", err(o)))
    };
    let note = at(NOTE_PASSED);
    // The manual's example block opens with this line, directly above the note.
    assert_eq!(
        lines[note - 1],
        "mr: deadline: height 1 (any time, an open row): already past",
        "{}",
        err(o)
    );
    assert_eq!(at(SPEND), note + 1, "{}", err(o));
    assert!(lines[note + 2].starts_with("why: "), "{}", err(o));
    assert_eq!(lines[note + 3], "override: --open-slot", "{}", err(o));
    assert_eq!(
        lines
            .iter()
            .filter(|l| *l == "override: --open-slot")
            .count(),
        1,
        "{}",
        err(o)
    );
    lacks(o, NOTE_REFUSED);
    lacks(o, "override: --accept-deadline");
    // The open test did not refuse: its "why: in an open member" is absent.
    lacks(o, "why: in an open member");
}

#[test]
fn pr54_address_open_lock_deadline_open_test_passed_after_only() {
    // §6 (item 5): `mr address --epoch 0 --slot 15` on a `classic` card of
    // a template with only `after()` locks, once epoch 0's deadline has
    // passed: slot 15 opens every lock, so the path opens no earlier than
    // slot 0's (whose deadline is past) and the open test passes; the
    // deadline guardrail refuses the opened lock alone, with the
    // passed-test note and its own "override: --open-slot", exit 1.
    // `--open-slot` hands it out.
    let mut fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(900000))))");
    fx.preset = Some(Preset::Classic);
    let o = address(&fx, 15, &[]);
    refused_open_lock_only(&o);
    code(&address(&fx, 15, &["--open-slot"]), 0);
    // §6: "override: --accept-deadline", which still passes it: alone, it
    // hands the member out (the open test passed it).
    code(&address(&fx, 15, &["--accept-deadline"]), 0);
}

#[test]
fn pr54_address_open_lock_deadline_open_test_passed_nested() {
    // §6 (item 5, review r221 M-1, M-2): `or_d(pk(@0), and_v(v:after(D),
    // or_i(and_v(v:pk(@1), older(N1)), and_v(v:pk(@2), older(N2)))))`: by
    // §5a's walk its units are branch 0, branches 1 and 2 (the `or_i`'s
    // alternatives, each with its own `older()`) and the root unit holding
    // only `after(D)` (L = 3), so `classic` row 18 opens `after(D)` alone.
    // With N1, N2 over the short-delay threshold (2,016 blocks) and D(0)
    // at most min(N1, N2) plus that threshold after the tip, the open test
    // passes slot 18 and the deadline guardrail refuses the opened lock
    // alone: the passed-test note and "override: --open-slot", exit 1.
    let mut fx = Fx::new(
        "wsh(or_d(pk(@0),and_v(v:after(1003000),or_i(and_v(v:pk(@1),older(4000)),and_v(v:pk(@2),older(5000))))))",
    );
    fx.preset = Some(Preset::Classic);
    assert_eq!(fx.card().header.slots, 19);
    let o = address(&fx, 18, &[]);
    refused_open_lock_only(&o);
    // Row 18 opens `after(D)` alone: every absolute lock of member (0, 18)
    // is one `open` set, and the two `older()`s stay as written.
    use mr_codec::paths::{LockKind, LockOrigin};
    let card = fx.card();
    let mut rel: Vec<i64> = Vec::new();
    for p in card.evaluator().member_paths(0, 18).expect("paths") {
        for l in p.locks {
            if l.kind.is_absolute() {
                assert_eq!(l.origin, LockOrigin::Open, "{l:?}");
            } else {
                assert_eq!(l.kind, LockKind::Blocks, "{l:?}");
                rel.push(l.value);
            }
        }
    }
    rel.sort_unstable();
    rel.dedup();
    assert_eq!(rel, vec![4000, 5000]);
    code(&address(&fx, 18, &["--open-slot"]), 0);
}
