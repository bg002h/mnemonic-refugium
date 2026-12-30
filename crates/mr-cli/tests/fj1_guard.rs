//! Fold J, slice J1: the guard rows (spec "Fold J, slice J1", Build impact
//! (18); TRACE `fj1_first_card_bytes_unchanged` and
//! `fj1_first_card_outputs_gain_only_j1_lines`), against the base outputs
//! `fj1_capture_base` wrote at the J1 build's RED commit
//! (`tests/fj1_base/`; plan `design/PLAN_build_fold-j1.md`, step 1).
//!
//! The guard cards: the eight cards of `m15_offline_presets_and_q13` (the
//! M15 `GOLDEN` rows' cards, made as that test makes them, keys given inline)
//! and fold I's journeys J1, J3 and J4 (root mode, testnet). Each card's
//! runs: `create`, `decode`, `verify --seeds`, `member --for-spend --as
//! policy --seeds` and `address --index 0 --seeds` at its `GOLDEN` member,
//! `current --lead 2y` and `export --seeds`.

use crate::m11_common::{err, mr, out, scratch};
use crate::m13a_common::{card_strings, run_with_stdin};
use crate::m15_offline as m15;
use crate::root_fixtures::{self as rf, Journey};
use mr_codec::Network;
use std::collections::BTreeMap;

/// The device name every guard `create` reads when it asks for one.
const DEV: &str = "Alice's phone\n";

/// `create`'s slot-table line before fold J (spec §5a).
const OLD_SLOT_LINE: &str = "the slot table can never change for this set: a new slot needs a new set on new origin paths (new mk1 plates and a new card, §4, §5)";

/// `create`'s slot-table line from fold J, slice J1 (spec §5a), copied from
/// the spec.
const NEW_SLOT_LINE: &str = "the slot table can never change for this set: a new slot needs a new shape, on an addendum card while the set has room, or a room successor or a new set on new origin paths (new mk1 plates and a new card, §4, §5d)";

/// One guard card.
struct GuardCard {
    name: String,
    network: &'static str,
    tip: Vec<String>,
    create: Vec<String>,
    stdin: String,
    seeds: Vec<String>,
    member: (u32, u32),
    hand: Vec<String>,
}

/// One run's exit code, stdout and stderr, each normalised by [`norm`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    /// The base record of run `name`: an `export` run's stdout (hundreds
    /// of kilobytes of descriptors) as the SHA-256 of [`canon`] of its
    /// lines and their count, every other stream as its text.
    fn json(&self, name: &str) -> serde_json::Value {
        if name.ends_with("/export") {
            let lines: Vec<String> = self.stdout.lines().map(was).collect();
            serde_json::json!({
                "code": self.code,
                "stdout_sha256": sha(&canon(&lines)),
                "stdout_lines": lines.len(),
                "stderr": self.stderr,
            })
        } else {
            serde_json::json!({"code": self.code, "stdout": self.stdout, "stderr": self.stderr})
        }
    }
}

/// Lines joined by "\n" (no final "\n").
fn canon<S: AsRef<str>>(lines: &[S]) -> String {
    lines
        .iter()
        .map(AsRef::as_ref)
        .collect::<Vec<_>>()
        .join("\n")
}

/// SHA-256, hex.
fn sha(text: &str) -> String {
    use bitcoin::hashes::{Hash, sha256};
    sha256::Hash::hash(text.as_bytes()).to_string()
}

/// A base line as J1 prints it: the slot-table line J1 rewords (spec §5a)
/// in its J1 form.
/// A base line as the head prints it: the slot-table line §5a rewords, and
/// (J2-PLAN-OPEN Q2 = B, the S1 fold) the heir plate check's `--seeds` and
/// `--keys` (`fj2_common::heir_line_q2`).
fn was(line: &str) -> String {
    crate::fj2_common::heir_line_q2(&line.replace(OLD_SLOT_LINE, NEW_SLOT_LINE))
}

/// The base's "seed <n> read as <L>: <words>" line as the head prints it
/// when the words were typed in full (secmn-mr-1, architect R5: "as given";
/// every guard run types full words).
fn read_as_given(line: String) -> String {
    match line.strip_prefix("seed ") {
        Some(r) if r.contains(" read as ") => match line.split_once(": ") {
            Some((head, _)) => format!("{head}: as given"),
            None => line,
        },
        _ => line,
    }
}

/// The later-card line of a `--root` run's creator kit notes before fold J
/// slice J2 (spec §7 `create` *Root mode: kits* at the J1 build), as the
/// base's stdout prints it (a kit note, four spaces in).
const OLD_LATER_CARD_LINE: &str = "    later cards follow today's rules; root-made seeds are ordinary seeds given by their words (`mr child` on the offline computer prints them from the root plate: see \"Restoring from the root plate\" in `mr --help`) or their keys";

/// Fold J slice J2's two kit lines in its place (J2 plan step C; spec §7
/// `create` *Root mode: kits*'s reworded later-card line, \<list\> the
/// run's mask letters, then §5e *T12*'s AT31), copied from the spec: the
/// `(run, list)` of each guard run whose base stdout holds the old line.
const LATER_CARD_LINES: [(&str, &str); 3] = [
    ("j1/create", "B,D"),
    ("j3/create", "B,C,D,E,F,G,H"),
    ("j4/create", "B,D"),
];

/// The reworded later-card line for \<list\> `list` and AT31, as a kit note
/// prints them.
fn new_later_card_lines(list: &str) -> [String; 2] {
    [
        format!(
            "    later cards are addenda or successors, with ordinary seeds; root-made seeds stay ordinary seeds given by their words (`mr child` on the offline computer prints them from the root plate: see \"Restoring from the root plate\" in `mr --help`) or their keys; give `create` `--root-letters {list}` on every later card of this set"
        ),
        "    later cards of this set keep fingerprints: `mr child` checks nothing without them, and the move check cannot pass".to_owned(),
    ]
}

// ---- W-14 stage 1 (spec §11.1 items 3 and 5): the texts it rewords in the
// fold J guards' runs. Each head text is built from the spec's stage-1 text;
// each base text is fold J's, copied from the bases' outputs (re-captured
// under walk 2b, spec §11.1 *Vectors and tests that change*). Used by this
// file, `fj2_guard.rs` and `fj3_kits.rs`.

/// Spec §5c *The procedure pointer*: `<the procedure pointer "NAME">`,
/// printed `see "NAME" in `mr --help``.
pub(crate) fn g_pointer(name: &str) -> String {
    format!("see \"{name}\" in `mr --help`")
}

/// Spec §5c *The history-off line and the wipe line*: the wipe line.
pub(crate) const G_WIPE_LINE: &str = "wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down";

/// T8 for root `n` on network `net` before W-14 stage 1 (no `--letters`),
/// as the bases print it.
pub(crate) fn g_t8_base(n: usize, net: &str) -> String {
    format!(
        "on the offline computer, with root {n} read from its plate, run `mr child --check --network {net} MR1_CARD` at this sitting, typing the plate's ms1 string at its prompt; it exits 0 only when every letter the plate's mask lists matches its seat (it prints the per-seat lines, no words). If it passes: go on to the closing checklist, without wiping the offline computer or destroying anything yet. If it does not: deposit nothing, destroy nothing and keep the paper root; {}",
        g_pointer("When a day-0 check fails")
    )
}

/// T8 for root `n` on `net` at W-14 stage 1 (spec §7 `create` *Root mode:
/// day-0 checks*, T8; errata E59 item 3), `letters` its \<letters\>.
pub(crate) fn g_t8_head(n: usize, net: &str, letters: &str) -> String {
    format!(
        "on the offline computer, with root {n} read from its plate, run `mr child --check --network {net} --letters {letters} MR1_CARD` at this sitting, typing the plate's ms1 string at its prompt; it exits 0 only when every letter of `--letters` matches its seat (it prints the per-seat lines, no words). If it passes: go on to the closing checklist, without wiping the offline computer or destroying anything yet. If it does not: deposit nothing, destroy nothing and keep the paper root; {}",
        g_pointer("When a day-0 check fails")
    )
}

/// The root rehearsal line for root `n` on `net` before W-14 stage 1, as
/// the bases print it.
pub(crate) fn g_root_rehearsal_base(n: usize, net: &str) -> String {
    format!(
        "rehearse yearly, on the offline computer: `mr child --check --network {net} MR1_CARD`, typing root {n}'s plate (its ms1 string) at its prompt and its passphrase from memory (none if it has none), must exit 0 (it prints no words); it tests root {n}'s passphrase too, if it has one. If it fails, or you cannot recall the passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; {}. Then wipe the offline computer: {G_WIPE_LINE}",
        g_pointer("Rehearsing the root")
    )
}

/// The root rehearsal line for root `n` on `net` at W-14 stage 1 (spec §7
/// `create` *Root mode: kits*), `letters` as T8's.
pub(crate) fn g_root_rehearsal_head(n: usize, net: &str, letters: &str) -> String {
    format!(
        "rehearse yearly, on the offline computer: `mr child --check --network {net} --letters {letters} MR1_CARD`, typing root {n}'s plate (its ms1 string) at its prompt and its passphrase from memory (none if it has none), must exit 0 (it prints no words); it tests root {n}'s passphrase too, if it has one. If it fails, or you cannot recall the passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; {}. Then wipe the offline computer: {G_WIPE_LINE}",
        g_pointer("Rehearsing the root")
    )
}

/// The later-card line at W-14 stage 1 (spec §5e *The later-card line on
/// every card*, §7 `create` *Root mode: kits*): `lists` the roots' lists,
/// root 1 first.
pub(crate) fn g_later_card_head(lists: &[&str]) -> String {
    let values = if lists.len() == 1 {
        format!("--root-letters {}", lists[0])
    } else {
        lists
            .iter()
            .enumerate()
            .map(|(i, l)| format!("--root-letters {}:{l}", i + 1))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (n, word) = (lists.len(), if lists.len() == 1 { "root" } else { "roots" });
    format!(
        "later cards are addenda or successors, with ordinary seeds; root-made seeds stay ordinary seeds given by their words (`mr child` on the offline computer prints them from the root plate: {}) or their keys; this set has {n} {word}: give `create` on every later card of this set these flags, as printed: `{values} --grown none`, and `mr lost-or-stolen` on this set the same flags",
        g_pointer("Restoring from the root plate")
    )
}

/// The successor's root rehearsal line at W-14 stage 1 (spec §5e *The
/// successor's root rehearsal line*) on `net`: `roots` (root \<n\>, its
/// letters as AT28's), ascending \<n\>.
pub(crate) fn g_successor_rehearsal_head(net: &str, roots: &[(usize, &str)]) -> String {
    let cmds = roots
        .iter()
        .map(|(n, l)| {
            format!(
                "with root {n}'s plate, `mr child --check --network {net} --letters {l} MR1_CARD`"
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "rehearse yearly, on the offline computer, each root plate named here in turn, its ms1 string at the prompt and that root's passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none): {cmds}; each run must exit 0 (it prints no words). If a run fails, or you cannot recall a passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; {}. Then wipe the offline computer: {G_WIPE_LINE}",
        g_pointer("Rehearsing the root")
    )
}

/// The (base, head) pairs of a first-card `--root` run on `net` whose
/// roots' \<letters\> are `lists` (root 1 first): per root, T8 as a kit note
/// (four spaces in) and in the closing checklist (`  - `), and the root
/// rehearsal line (a kit note).
pub(crate) fn g_root_run_pairs(net: &str, lists: &[&str]) -> Vec<(String, String)> {
    let mut v = Vec::new();
    for (i, l) in lists.iter().enumerate() {
        let n = i + 1;
        for p in ["    ", "  - "] {
            v.push((
                format!("{p}{}", g_t8_base(n, net)),
                format!("{p}{}", g_t8_head(n, net, l)),
            ));
        }
        v.push((
            format!("    {}", g_root_rehearsal_base(n, net)),
            format!("    {}", g_root_rehearsal_head(n, net, l)),
        ));
    }
    v
}

/// The one index of `lines` equal to `line`; fails (naming `what`) unless
/// `line` is there exactly once.
pub(crate) fn g_once<S: AsRef<str>>(lines: &[S], line: &str, what: &str) -> usize {
    let at: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].as_ref() == line)
        .collect();
    assert_eq!(at.len(), 1, "{what}: want exactly one line {line:?}");
    at[0]
}

/// The no-`mr` sheet's step 5 ("Recovery without mr", a creator's kit
/// notes) as the bases print it (K86), each line its list indent in.
pub(crate) const G_K86_BASE: &str = "   signer, with no passphrase.";

/// The same step's lines at phase 0 (`SPEC_mr_sitting.md` §14.10, B49:
/// ST-C-16 in every run that prints the sheet), re-wrapped as
/// `root_procedures.in` holds them.
pub(crate) const G_ST_C16_HEAD: [&str; 2] = [
    "   signer, with the passphrase that seed was given when it was made, or with",
    "   none if it was given none.",
];

/// ST-C-16 in a base run's lines `base`: K86's line (`indent` the kit
/// notes' indent) once in `base`, ST-C-16's two lines once and in turn in
/// `head`; the base line is replaced by them.
pub(crate) fn g_st_c16<S: AsRef<str>>(
    base: &mut Vec<String>,
    head: &[S],
    indent: &str,
    name: &str,
) {
    let [h0, h1] = G_ST_C16_HEAD.map(|l| format!("{indent}{l}"));
    let at = g_once(
        base,
        &format!("{indent}{G_K86_BASE}"),
        &format!("{name}: base (K86)"),
    );
    let h = g_once(head, &h0, &format!("{name}: head (ST-C-16)"));
    assert_eq!(
        head.get(h + 1).map(AsRef::as_ref),
        Some(h1.as_str()),
        "{name}: ST-C-16's second line"
    );
    base.splice(at..=at, [h0, h1]);
}

/// W-14 stage 1: the run's roots' \<letters\> (root 1 first) for each
/// `--root` run of this guard: j1's and j4's root makes B and D, j3's B to H
/// (`root_fixtures` j1, j3, j4: one root each, its mask).
const G_ROOT_RUNS: [(&str, &[&str]); 3] = [
    ("j1/create", &["B,D"]),
    ("j3/create", &["B,C,D,E,F,G,H"]),
    ("j4/create", &["B,D"]),
];

/// The six lines the guard allows to differ from the base besides J1's own
/// (`(run, base line, head line)`): the "seat @<i>: xpub text ...; seat
/// check sc:..." notes of `j3/member` (four) and `j4/member` (two), stderr.
/// STOP 6 Q1 (Brian 2026-10-15, commit f0095c89): `mr member --as policy`
/// takes a non-identity shape's seat checks over the card's own seats
/// (`Bip388Policy::into_card_seats`), where the base computed them over the
/// shape's keys at the shape's local index; the xpub text and the first half
/// of each value are the base's, the wallet half is the card's seat check.
/// STOP 10 ruling (Brian 2026-10-15).
/// The base's stdout lines that the J3 plan's step M re-pins (J3 Build
/// impact (14): `decode`'s deadline lines name a later shape's paths by
/// their card seats): (run, base line, head line). Fixture J3's shape 1
/// maps its own `@5` to card seat @6, its shape 2 its own `@2` to card seat
/// @3.
const J3_CARD_SEAT_LINES: [(&str, &str, &str); 2] = [
    (
        "j3/decode",
        "  slot 0 at epoch 0: the @5 path: deadline = each UTXO's confirmation + 52,560 blocks (≈ 328 days)",
        "  slot 0 at epoch 0: the @6 path: deadline = each UTXO's confirmation + 52,560 blocks (≈ 328 days)",
    ),
    (
        "j3/decode",
        "  slot 0 at epoch 0: the @2 path: deadline = each UTXO's confirmation + 52,560 blocks (≈ 328 days)",
        "  slot 0 at epoch 0: the @3 path: deadline = each UTXO's confirmation + 52,560 blocks (≈ 328 days)",
    ),
];

/// The base's stdout lines of a run the base keeps only as a hash that the
/// J3 plan's step M re-pins (J3 Build impact (14): `export`'s member labels
/// name a later shape's seats by their card seats): (run, base line, head
/// line). Each head line is put back to its base line before the hash is
/// compared.
const J3_CARD_SEAT_HASHED_LINES: [(&str, &str, &str); 2] = [
    (
        "j3/export",
        "member (0, 0) [card 7e462606]: chain 2, change chain 3; 3 of @0, @1, @2, @3, @4 any time; @5 each UTXO's confirmation + 52,560 blocks; shape 1 (id 58a70f8f)",
        "member (0, 0) [card 7e462606]: chain 2, change chain 3; 3 of @0, @1, @2, @4, @5 any time; @6 each UTXO's confirmation + 52,560 blocks; shape 1 (id 58a70f8f)",
    ),
    (
        "j3/export",
        "member (0, 0) [card 7e462606]: chain 4, change chain 5; @0, @1 any time; @2 each UTXO's confirmation + 52,560 blocks; shape 2 (id 7d2e71fc)",
        "member (0, 0) [card 7e462606]: chain 4, change chain 5; @4, @5 any time; @3 each UTXO's confirmation + 52,560 blocks; shape 2 (id 7d2e71fc)",
    ),
];

/// Step (3) of the spend recipe on a `tr()` card with script paths (errata
/// E167): the base's line, the head's.
const E167_LINES: [(&str, &str, &str); 3] = [
    (
        "tr/member",
        r#"(3) sweep with `sendall`, the simpler no-change sweep: one command per path below, under that path's lock fields (DESTINATION is the address `mr address` gave; the wallet only watches, so `psbt` makes it return a PSBT to sign; FEE_RATE is the fee rate in sat/vB, which `sendall` needs on a node with no fee estimates). In `sendall`, write in `inputs` one object per UTXO of the member (step (2)'s `txid` and `vout`, the `sequence` as printed): without `inputs`, `sendall` sweeps every UTXO of the wallet, other members' too. Or build the spend by hand with `walletcreatefundedpsbt`, every UTXO of the member an input ("add_inputs": false) and one output with "subtractFeeFromOutputs": [0], so there is no change, with a "fee_rate" in sat/vB (a node with no fee estimates refuses the call without one), passing the chosen path's lock fields explicitly (Core defaults `locktime` to 0, which fails every after() path):"#,
        r#"(3) sweep with no change: one command per path below, under that path's lock fields (DESTINATION is the address `mr address` gave; the wallet only watches, so each command returns a PSBT to sign; FEE_RATE is the fee rate in sat/vB). Write in `inputs` one object per UTXO of the member (step (2)'s `txid` and `vout`, the rest as printed). A path through a script has `walletcreatefundedpsbt`, with each input's `weight`: Core takes every taproot input for a smaller one, a key path's, so with `sendall` you would pay a lower fee rate than you type. In it, TOTAL is the sum of the `amount`s step (2) lists for those UTXOs, in BTC: Core refuses a TOTAL that is too high, and with one that is too low the rest goes to DESTINATION as a second output. To raise the fee of a sweep through a script before it confirms, run the same `walletcreatefundedpsbt` command with a higher FEE_RATE and sign again; do not use `psbtbumpfee` for it, which takes those inputs for smaller ones too. The commands:"#,
    ),
    (
        "tr/member",
        r#"    bitcoin-cli -signet -rpcwallet=WALLET_NAME -named sendall recipients='["DESTINATION"]' options='{"inputs":[{"txid":"TXID","vout":VOUT}],"psbt":true,"fee_rate":FEE_RATE}'"#,
        r#"    bitcoin-cli -signet -rpcwallet=WALLET_NAME -named walletcreatefundedpsbt inputs='[{"txid":"TXID","vout":VOUT,"weight":332}]' outputs='{"DESTINATION":TOTAL}' options='{"add_inputs":false,"subtractFeeFromOutputs":[0],"changeAddress":"DESTINATION","fee_rate":FEE_RATE}'"#,
    ),
    (
        "tr/member",
        r#"    bitcoin-cli -signet -rpcwallet=WALLET_NAME -named sendall recipients='["DESTINATION"]' options='{"inputs":[{"txid":"TXID","vout":VOUT}],"locktime":1260000,"psbt":true,"fee_rate":FEE_RATE}'"#,
        r#"    bitcoin-cli -signet -rpcwallet=WALLET_NAME -named walletcreatefundedpsbt inputs='[{"txid":"TXID","vout":VOUT,"weight":337}]' outputs='{"DESTINATION":TOTAL}' locktime=1260000 options='{"add_inputs":false,"subtractFeeFromOutputs":[0],"changeAddress":"DESTINATION","fee_rate":FEE_RATE}'"#,
    ),
];

const SEAT_CHECK_LINES: [(&str, &str, &str); 6] = [
    (
        "j3/member",
        "seat @0: xpub text tpubDDRuiB29HVogz1wCrrALXBNvuun7njxd2X2acJVqaGVGPLZo4jZsJ5HLkBhfimnTSgMpdzuZGkFYv5ZjRVpyzGCCR93P6YvxbW5zF7Txq2a; seat check sc:a1fc-a99c-afe5-c7b8-6729-d88d-a070-e5a6",
        "seat @0: xpub text tpubDDRuiB29HVogz1wCrrALXBNvuun7njxd2X2acJVqaGVGPLZo4jZsJ5HLkBhfimnTSgMpdzuZGkFYv5ZjRVpyzGCCR93P6YvxbW5zF7Txq2a; seat check sc:62d7-efa1-ef8b-d112-0945-38f1-de61-96f5",
    ),
    (
        "j3/member",
        "seat @1: xpub text tpubDCwom2f9c1jpJz26r2veM4R2afgkr7q9m1FpXhAmyJxJ6uXMrNdshYqKMssERUoav9NhzeAcULnmgtwaXCV4Wqv4LpUEcF327yLtjVan282; seat check sc:2f65-4e04-9141-329a-ae6b-2b60-6af5-7a81",
        "seat @1: xpub text tpubDCwom2f9c1jpJz26r2veM4R2afgkr7q9m1FpXhAmyJxJ6uXMrNdshYqKMssERUoav9NhzeAcULnmgtwaXCV4Wqv4LpUEcF327yLtjVan282; seat check sc:5382-9679-5f7a-ea19-23cb-8607-1ef0-e147",
    ),
    (
        "j3/member",
        "seat @2: xpub text tpubDDj6DiyEkPVwKmxHKHG9K2LFbZrVAmkDYPHdPrGRduymgMt4xLxPnBPXFv44UAk8YZhFwBUvzAAg3SCcP9D3ux58r78ZXwPPVBg3eWCXoSa; seat check sc:7db4-a6a8-04cb-030b-32e5-18e0-b0aa-10bf",
        "seat @2: xpub text tpubDDj6DiyEkPVwKmxHKHG9K2LFbZrVAmkDYPHdPrGRduymgMt4xLxPnBPXFv44UAk8YZhFwBUvzAAg3SCcP9D3ux58r78ZXwPPVBg3eWCXoSa; seat check sc:fb8b-48a0-045b-b585-8b7e-bc42-d4ba-1f72",
    ),
    (
        "j3/member",
        "seat @3: xpub text tpubDCnVmXwkSsptWjeBBVPE2Dw5nqkVa4jLarZXasGPVUYwkYzxbuZPgCTmPeBhmUhvGPeHxvoNq2WHSsw7EnW4WBPGEXogjUwiiBsUdrCt5m1; seat check sc:d356-2cc1-dc68-d6f9-8d45-b7f5-9761-f3ce",
        "seat @3: xpub text tpubDCnVmXwkSsptWjeBBVPE2Dw5nqkVa4jLarZXasGPVUYwkYzxbuZPgCTmPeBhmUhvGPeHxvoNq2WHSsw7EnW4WBPGEXogjUwiiBsUdrCt5m1; seat check sc:48a2-bf81-fb46-3dbd-a042-dc77-1cda-0794",
    ),
    (
        "j4/member",
        "seat @0: xpub text tpubDCp3wZvQmRg5iEaY56JPt1xnX7nEE8xFzn8fX5yZmwTC8Qp5NAp52KnE9tbqYqSeV76iHe9TLZtQKD6xoVbwBM9jyJLNiGUEoU8Anv3saCV; seat check sc:0ae2-c785-a7c7-4699-ed73-e034-c542-286f",
        "seat @0: xpub text tpubDCp3wZvQmRg5iEaY56JPt1xnX7nEE8xFzn8fX5yZmwTC8Qp5NAp52KnE9tbqYqSeV76iHe9TLZtQKD6xoVbwBM9jyJLNiGUEoU8Anv3saCV; seat check sc:6d80-8294-9111-5636-6e1d-5053-c8aa-5b9b",
    ),
    (
        "j4/member",
        "seat @1: xpub text tpubDC6dDj85nGwmN9agYt8kWTn5nXp59M1UEXJjT5VcsYys4XSnmxZS3YD3ygHsXLWuGh48yS34DJHg3GCcyVg146Xdddzyc2KN6rzbwxjB6VH; seat check sc:bf89-233a-29c4-45f2-18fb-1181-a1df-8154",
        "seat @1: xpub text tpubDC6dDj85nGwmN9agYt8kWTn5nXp59M1UEXJjT5VcsYys4XSnmxZS3YD3ygHsXLWuGh48yS34DJHg3GCcyVg146Xdddzyc2KN6rzbwxjB6VH; seat check sc:0ff7-67cb-0e7d-608d-dcad-c100-561c-02e4",
    ),
];

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// A path this machine's build chose, written as a placeholder.
fn norm(s: &str) -> String {
    crate::seeds_stdin::base_form(s)
        .replace(env!("CARGO_TARGET_TMPDIR"), "<TMP>")
        .replace(env!("CARGO_MANIFEST_DIR"), "<DIR>")
}

/// An M15 card as `m15_offline_presets_and_q13` makes it (signet, its tip),
/// its keys given inline.
fn m15_card(
    name: &str,
    words: &[&str],
    template: &[&str],
    roles: &[&str],
    extra: &[String],
    member: (u32, u32),
    hand: &[&str],
) -> GuardCard {
    let tip = vec![
        "--height".to_owned(),
        m15::TIP.0.to_string(),
        "--time".to_owned(),
        m15::TIP.1.to_string(),
    ];
    let letters: Vec<String> = words
        .iter()
        .map(|w| char::from(m15::PARTITION.iter().find(|p| p.0 == *w).expect("word").2).to_string())
        .collect();
    let mut a = vec!["create".to_owned(), "--network".into(), "signet".into()];
    a.extend(strs(template));
    a.push("--keys".into());
    a.extend(
        words
            .iter()
            .enumerate()
            .map(|(j, w)| m15::record(w, j as u8).2),
    );
    a.push("--no-other-cards-on-these-paths".into());
    for r in roles {
        a.extend(strs(&["--role", r]));
    }
    a.extend(strs(&["--seat-map", &letters.join(",")]));
    a.extend(extra.iter().cloned());
    a.extend(tip.iter().cloned());
    let mut seeds: Vec<String> = Vec::new();
    for w in words {
        let phrase = m15::seed(w).words_text().to_string();
        if !seeds.contains(&phrase) {
            seeds.push(phrase);
        }
    }
    GuardCard {
        name: name.into(),
        network: "signet",
        tip,
        create: a,
        stdin: DEV.into(),
        seeds,
        member,
        hand: strs(hand),
    }
}

/// A fold I journey in root mode on testnet: its keys from the roots'
/// children, every seat's seed (a root's child, else the owner's own seed,
/// as [`Journey::keys_for`] picks it; the hot seat none).
fn journey_card(name: &str, mut j: Journey) -> GuardCard {
    j.keys_from_children(Network::Testnet, "");
    let mut seeds = Vec::new();
    for (i, l) in j.seat_map.split(',').enumerate() {
        if l == "hot" {
            continue;
        }
        let letter = l.chars().next().expect("a letter");
        let seed = match j.roots.iter().find(|r| r.letters.contains(letter)) {
            Some(r) => rf::child_seed(r, letter, Network::Testnet, "", ""),
            None => rf::own_seed(letter, i, ""),
        };
        seeds.push(seed.words_text().to_string());
    }
    GuardCard {
        name: name.into(),
        network: "testnet",
        tip: rf::tip_args("testnet"),
        create: j.create_args("testnet", true),
        stdin: format!("{}{DEV}", j.stdin(&[""])),
        seeds,
        member: (0, 0),
        hand: Vec::new(),
    }
}

/// The eleven guard cards, in this order.
fn guard_cards() -> Vec<GuardCard> {
    let classic = strs(&["--preset", "classic"]);
    let pruned = scratch("fj1-guard-pruned.txt", "keep off\n");
    let addwait = scratch("fj1-guard-addwait.txt", "add-wait:3 keep\n");
    let heir_tmpl = format!(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after({}))))",
        m15::TIP.0 + 20
    );
    let bz = ["bacon", "zebra"];
    let oh = ["--scheme", "owner-heir"];
    let p35_roles = [
        "owner=creator:B,F,G",
        "cosigner4=cosigner:M",
        "cosigner5=cosigner:N",
        "heir1=heir:O",
        "heir2=heir:P",
    ];
    vec![
        m15_card("oh", &bz, &oh, &m15::OWNER_HEIR, &classic, (0, 0), &[]),
        m15_card(
            "tr",
            &bz,
            &["--scheme", "owner-heir-tr"],
            &m15::OWNER_HEIR,
            &classic,
            (0, 0),
            &[],
        ),
        m15_card(
            "p23",
            &["bacon", "flag", "gas", "zebra"],
            &["--scheme", "2of3-heir"],
            &["owner=creator:B,F,G", "heir=heir:P"],
            &classic,
            (0, 0),
            &[],
        ),
        m15_card(
            "p35",
            &["bacon", "flag", "gas", "slice", "summer", "they", "zebra"],
            &["--scheme", "3of5-2heirs"],
            &p35_roles,
            &strs(&["--preset", "classic", "--reorder-slot"]),
            (0, 0),
            &[],
        ),
        m15_card(
            "pruned",
            &bz,
            &oh,
            &m15::OWNER_HEIR,
            &["--slots".to_owned(), pruned],
            (0, 1),
            &[],
        ),
        m15_card(
            "addwait",
            &bz,
            &oh,
            &m15::OWNER_HEIR,
            &["--slots".to_owned(), addwait, "--lockup-slot".to_owned()],
            (0, 1),
            &["--lockup-slot"],
        ),
        m15_card(
            "twoseat",
            &["bacon", "bacon", "gas", "zebra"],
            &["--scheme", "2of3-heir"],
            &["owner=creator:B,G", "heir=heir:P"],
            &strs(&["--preset", "classic", "--same-seed"]),
            (0, 1),
            &[],
        ),
        m15_card(
            "heir",
            &bz,
            &[heir_tmpl.as_str()],
            &m15::OWNER_HEIR,
            &strs(&[
                "--preset",
                "none",
                "--delta-blocks",
                "16384",
                "--small-delta",
            ]),
            (0, 0),
            &["--accept-deadline"],
        ),
        journey_card("j1", rf::j1()),
        journey_card("j3", rf::j3()),
        journey_card("j4", rf::j4()),
    ]
}

fn run(args: &[String], stdin: Option<&str>) -> Run {
    let o = match stdin {
        Some(s) => run_with_stdin(args, s),
        None => mr(args),
    };
    Run {
        code: o.status.code().expect("an exit code"),
        stdout: norm(&out(&o)),
        stderr: norm(&err(&o)),
    }
}

/// Card `c`'s `create` run and the card's strings.
fn create_run(c: &GuardCard) -> (Run, Vec<String>) {
    let o = run_with_stdin(&c.create, &c.stdin);
    let strings = card_strings(&o);
    (
        Run {
            code: o.status.code().expect("an exit code"),
            stdout: norm(&out(&o)),
            stderr: norm(&err(&o)),
        },
        strings,
    )
}

/// Every run of card `c`, `("<card>/<verb>", run)`, `create` first.
fn card_runs(c: &GuardCard) -> Vec<(String, Run)> {
    let (create, strings) = create_run(c);
    let mut v = vec![(format!("{}/create", c.name), create)];
    let base = |verb: &str| {
        let mut a = vec![verb.to_owned()];
        a.extend(strings.iter().cloned());
        a.extend(["--network".to_owned(), c.network.to_owned()]);
        a
    };
    let (e, s) = (c.member.0.to_string(), c.member.1.to_string());
    let mut seeds = vec!["--seeds".to_owned()];
    seeds.extend(c.seeds.iter().cloned());
    let decode = base("decode");
    let mut verify = base("verify");
    verify.extend(seeds.iter().cloned());
    let mut member = base("member");
    member.extend(strs(&[
        "--epoch",
        &e,
        "--slot",
        &s,
        "--for-spend",
        "--as",
        "policy",
    ]));
    member.extend(seeds.iter().cloned());
    member.extend(c.hand.iter().cloned());
    member.extend(c.tip.iter().cloned());
    let mut address = base("address");
    address.extend(strs(&["--epoch", &e, "--slot", &s, "--index", "0"]));
    address.extend(seeds.iter().cloned());
    address.extend(c.hand.iter().cloned());
    address.extend(c.tip.iter().cloned());
    let mut current = base("current");
    current.extend(strs(&["--lead", "2y"]));
    current.extend(c.tip.iter().cloned());
    let mut export = base("export");
    export.extend(seeds.iter().cloned());
    export.extend(c.tip.iter().cloned());
    for (verb, a) in [
        ("decode", decode),
        ("verify", verify),
        ("member", member),
        ("address", address),
        ("current", current),
        ("export", export),
    ] {
        v.push((format!("{}/{verb}", c.name), run(&a, None)));
    }
    v
}

/// Every guard card's runs, the cards run in parallel.
fn all_runs() -> BTreeMap<String, Run> {
    let cards = guard_cards();
    std::thread::scope(|sc| {
        let hs: Vec<_> = cards.iter().map(|c| sc.spawn(|| card_runs(c))).collect();
        hs.into_iter()
            .flat_map(|h| h.join().expect("a guard card's runs"))
            .collect()
    })
}

/// Card `strings`' identity: strings, set id, digest, display ids.
fn identity(strings: &[String], network: &str) -> serde_json::Value {
    let net: Network = network.parse().expect("network");
    let c = mr_codec::chunked::decode_strings(strings, net).expect("the card decodes");
    let ids: Vec<String> = (0..c.shape_count())
        .map(|k| c.shape(k).expect("shape").display_hex())
        .collect();
    serde_json::json!({
        "strings": strings,
        "set_id": c.set_id().to_hex(),
        "digest": c.digest().to_hex(),
        "display_ids": ids,
    })
}

/// SHA-256 (hex) of the committed `fold_i_identity.json`.
fn fold_i_vectors_hash() -> String {
    use bitcoin::hashes::{Hash, sha256};
    let text = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mr-codec/tests/vectors/fold_i_identity.json"
    ))
    .expect("fold_i_identity.json");
    sha256::Hash::hash(&text).to_string()
}

fn base_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fj1_base")
}

fn read_json(name: &str) -> serde_json::Value {
    let t = std::fs::read_to_string(base_dir().join(name))
        .unwrap_or_else(|e| panic!("tests/fj1_base/{name}: {e} (step 1 captures it)"));
    serde_json::from_str(&t).expect("json")
}

/// Whether `line` is a line spec section 16 (W-14 stage 2 S2) adds to a
/// run's output: item 4's epoch-move line (stdout), item 2's per-coin order
/// warning and item 3's heir after() warning (stderr). The base's outputs
/// have none; the `re-expect:` commit adds them to this expectation by
/// pattern (here and in `fj3_kits::g_unstage_s2`).
pub(crate) fn s2_line(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("epoch move: from block ")
        || (t.starts_with("warning: refuge ")
            && (t.contains(": spending path ") && t.contains(" opens before spending path ")
                || t.contains(", spending path ") && t.contains(": its after() opens ")))
        || e181_line(t)
}

/// Whether `t` is a line of the errata E181 to E186, which the frozen bases
/// do not have: the yearly move, a wallet without `mr`, who can spend without
/// the creator, a path's second command.
fn e181_line(t: &str) -> bool {
    t.starts_with("Yearly: move your coins ")
        || t.starts_with("without `mr`, shape ")
        || (t.starts_with("spending path ") && t.contains(" can be spent without "))
        || (t.starts_with("bitcoin-cli ") && t.ends_with(" psbt_version=0"))
}

/// The paragraph errata E182 adds to the sheet "Recovery without mr".
const LATER_EPOCHS: &str = "\
**The words bring back the keys, not the wallet.** Every epoch and every
slot of a card is a wallet of its own, with other key numbers and other
locks. A signer's standard wallet, or a wallet made from the card's
template as it is written, can show nothing while coins lie in a later
epoch: that does not mean that they are gone. If you can get `mr`
anywhere, `mr export` looks in all of them. If not, make these wallets
one after another in a program that takes descriptors, as the lines
\"without `mr`, shape …\" in the creator's kit notes of each card say.";

/// The words the errata E186 and E188 change inside a line, and what
/// stood there before.
const LATER_WORDS: [(&str, &str); 9] = [
    (
        " Each path has two commands that make the same sweep: run one. Core 32 and later return a PSBT of version 2 from the first, and some signers and programs refuse that, Core 31 and earlier among them; the second, with `psbt_version=0`, returns a version 0 PSBT. Core 31 and earlier do not know `psbt_version`: there run the first, which returns version 0.",
        "",
    ),
    (
        " In the second, TOTAL is the sum of the `amount`s step (2) lists for those UTXOs, in BTC: Core refuses a TOTAL that is too high, and with one that is too low the rest goes to DESTINATION as a second output.",
        "",
    ),
    ("two commands per path below", "one command per path below"),
    (
        "In both commands, write in `inputs`",
        "In `sendall`, write in `inputs`",
    ),
    (
        "The key path has `sendall` first: ",
        "The key path has `sendall`: ",
    ),
    (
        "`walletcreatefundedpsbt` in both, with ",
        "`walletcreatefundedpsbt`, with ",
    ),
    ("In every `walletcreatefundedpsbt`, TOTAL", "In it, TOTAL"),
    (
        mr_codec::kits::NEVER_STORE_ROOT,
        mr_codec::kits::NEVER_STORE,
    ),
    (
        mr_codec::kits::EXTRA_PLATES_NOTE_ROOT,
        mr_codec::kits::EXTRA_PLATES_NOTE,
    ),
];

/// Whether `line` is the empty-window line PR 298 adds to a non-heir
/// `export` run's quick-scan calls (the base's outputs have none).
fn window_line(line: &str, seen: &mut bool) -> bool {
    if *seen
        || line.trim_start()
            != "if the window is empty, higher indexes may still hold funds; stop after two empty windows in a row (past them, run `--history`). To search the next index window: mr export SAME_ARGUMENTS --next 1"
    {
        return false;
    }
    *seen = true;
    true
}

#[test]
fn fj1_window_filter_keeps_changed_and_repeated_lines() {
    let line = "if the window is empty, higher indexes may still hold funds; stop after two empty windows in a row (past them, run `--history`). To search the next index window: mr export SAME_ARGUMENTS --next 1";
    let changed = format!("{line} extra");
    let mut seen = false;
    assert!(!window_line(&changed, &mut seen));
    assert!(window_line(line, &mut seen));
    assert!(!window_line(line, &mut seen));
}

/// `export`'s READ_RESULTS line as the base printed it, before E114 added
/// its empty-window exception; the head's line reads back as this one.
const BASE_READ_RESULTS: &str = "run each call on its own and read its `success` and `unspents`: a main call with \"success\": true lists the funds found in `unspents` (with `total_amount`); a probe call with \"success\": true and an empty `unspents` array means this window was the last needed";

/// A head line as the base printed it (E114's READ_RESULTS change).
fn as_base(line: &str) -> &str {
    if line == mr_codec::export::READ_RESULTS {
        BASE_READ_RESULTS
    } else {
        line
    }
}

/// One block wait of spec section 17 ("<N> blocks (<A> to <B> <unit>)", "1
/// block (...)") found in a line: its byte span and N.
fn e88_wait_at(line: &str, from: usize) -> Option<(usize, usize, i128)> {
    let b = line.as_bytes();
    let num = |i: usize| -> usize {
        let mut j = i;
        while j < b.len() && (b[j].is_ascii_digit() || b[j] == b',') {
            j += 1;
        }
        j
    };
    let mut i = from;
    while i < b.len() {
        if b[i].is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_digit() || b[i - 1] == b',')) {
            let j = num(i);
            let n: i128 = line[i..j].replace(',', "").parse().ok()?;
            let rest = &line[j..];
            let head = if rest.starts_with(" blocks (") {
                " blocks (".len()
            } else if rest.starts_with(" block (") {
                " block (".len()
            } else {
                i = j;
                continue;
            };
            let a = j + head;
            let a_end = num(a);
            if a_end > a && line[a_end..].starts_with(" to ") {
                let c = a_end + " to ".len();
                let c_end = num(c);
                for unit in ["minutes)", "hours)", "days)"] {
                    if c_end > c && line[c_end..].starts_with(&format!(" {unit}")) {
                        return Some((i, c_end + 1 + unit.len(), n));
                    }
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

/// Spec section 17 (errata E88): puts every E88 text of the head's output
/// back to the text it had before, N read from <W>, by the whole context of
/// its row of item 3's table (its Today column), as W-14 stages 1 to 3 and
/// W1 phase 0 did (`g_unstage1`, `g_unstage_s2`, `g_unstage_s3`,
/// `g_unstage_c8`). Row 16 ("after <W>, root ...") goes before row 8
/// ("after <W>"). A block wait that no row here owns fails the test, so a
/// new E88 text never passes unchecked. Pure text: the days family is
/// `hot::days_text` at 540 s a block, the thousands separators
/// `tip::fmt_int`, the years the far-lock note's (one decimal, 58,440 blocks
/// a year, rounded half up).
/// FIX stdio contract D1 (§6j J12): a line the base printed as a question
/// label. The base ran off a terminal and printed each label and a line end;
/// the head prints none, so the guards remove these from the base's stderr
/// before comparing. A line that starts with one of the question texts the
/// guard runs ask: the root's words, its passphrase twice, and the hot
/// device's name.
pub(crate) fn g_question_line(line: &str) -> bool {
    if line.starts_with("name of the device that will hold child 24/") {
        return true;
    }
    let Some(rest) = line.strip_prefix("root ") else {
        return false;
    };
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.starts_with(
        ": type its 24 words or its ms1 string, on one line or several, then an empty line to end:",
    ) || rest.starts_with("'s passphrase (empty for none; not shown):")
        || rest.starts_with("'s passphrase again:")
}

/// `text` without its `g_question_line` lines.
pub(crate) fn g_drop_questions(text: &str) -> String {
    text.split('\n')
        .filter(|l| !g_question_line(l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Errata E150: the line `create` prints above a seat's letter line for a
/// fingerprint that nothing in the run checks. The bases have none.
fn g_unchecked_fp_line(line: &str) -> bool {
    line.starts_with("seat ")
        && line.contains(": the key given for it says fingerprint ")
        && line.ends_with(
            ", and nothing in this run checks that: its holder's check below is the only check",
        )
}

pub(crate) fn g_unstage_e88(text: &str) -> String {
    text.split('\n')
        .filter(|l| !g_unchecked_fp_line(l))
        .map(|l| g_unstage_e88_line(&g_unstage_e119_line(l)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Errata E119: the kit notes' `mr decode MR1_CARD --network <test network>`
/// put back to the bases' `mr decode MR1_CARD`.
fn g_unstage_e119_line(line: &str) -> String {
    ["signet", "testnet", "regtest"]
        .iter()
        .fold(line.to_owned(), |l, net| {
            l.replace(
                &format!("`mr decode MR1_CARD --network {net}` lists"),
                "`mr decode MR1_CARD` lists",
            )
        })
}

fn g_unstage_e88_line(line: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    while let Some((s, e, n)) = e88_wait_at(line, at) {
        out.push_str(&line[at..s]);
        let (before, after) = (&line[..s], &line[e..]);
        // The line's start, past its indent and any `shape <k>: ` prefix.
        let lead = before.trim_start();
        let lead = match lead.strip_prefix("shape ").and_then(|r| r.split_once(": ")) {
            Some((k, rest)) if k.bytes().all(|b| b.is_ascii_digit()) => rest,
            _ => lead,
        };
        let plural = |n: i128| {
            if n == 1 {
                "1 block".to_owned()
            } else {
                format!("{} blocks", mr_codec::tip::fmt_int(n))
            }
        };
        let days = || mr_codec::hot::days_text(n * 540);
        let today = if before.ends_with("confirmation + ") && before.contains(" path: deadline = ")
        {
            // Row 9 (`decode`'s per-UTXO deadline): "+ <N> blocks (≈ <N
            // days>)", N with separators.
            format!("{} (≈ {})", plural(n), days())
        } else if before.ends_with("confirmation + ") {
            // Row 12 (and row 9's first form): "<N> blocks", with separators.
            plural(n)
        } else if before.ends_with("after ") && after.starts_with(", root ") {
            // Row 16, before row 8: "<N> blocks", without separators.
            format!("{n} blocks")
        } else if before.ends_with("after ")
            || (before.ends_with("slot 0 ") && after == " after it)")
        {
            // Rows 8 and 11: the "after N days" family.
            days()
        } else if (before.contains("spending path ") || before.ends_with("alone, "))
            && before.ends_with(", ")
            && after.starts_with(" after each deposit")
        {
            // Row 10: "<N days> after each deposit" in a refuge's spending
            // path lines and its alone-spend table.
            days()
        } else if before.contains("spending paths at (")
            && after.starts_with(" after each deposit confirms")
        {
            // Row 7 (the shape summary): "<N> blocks", with separators.
            plural(n)
        } else if lead.starts_with("path ")
            && after.starts_with(" after each deposit confirms")
            && !before.ends_with("opens ")
        {
            // Row 6 (`lock_words`, "this row leaves these paths"): "<who>
            // <N days> after each deposit confirms".
            days()
        } else if lead.starts_with("path ")
            && before.ends_with("opens ")
            && after.starts_with(" after each deposit confirms: ")
        {
            // Row 1 (`current`'s relative-lock line): "opens about <N days>",
            // and "opens less than 1 hour" under an hour.
            if n * 540 < 3_600 {
                days()
            } else {
                format!("about {}", days())
            }
        } else if (before.ends_with("opens ") && after.starts_with(" after each deposit, before "))
            || before.ends_with("within ")
        {
            // Row 2 (`current`'s lead warning): "opens <N days> after each
            // deposit" and "refresh each UTXO within <N days>".
            days()
        } else if lead.starts_with("path ")
            && (before.ends_with("opens ") || before.ends_with(", then "))
            && after.starts_with(" after each UTXO confirms")
        {
            // Row 3: `member --for-spend`'s "opens <N days> after each UTXO
            // confirms" and ", then <N days> after each UTXO confirms".
            days()
        } else if before.ends_with("opens ") && after.starts_with(" after each deposit: ") {
            // Row 13: "<N> blocks", with separators.
            plural(n)
        } else if before.ends_with(", ") && before.contains("(block ") && after.starts_with(')') {
            // Rows 4 and 5, Form P: "(block <H>, <y> years)", the years to
            // one decimal at 58,440 blocks a year, rounded half up.
            let tenths = (2 * n * 10 + 58_440).div_euclid(2 * 58_440);
            // Row 4 (`member --for-spend`'s path list) says days under a
            // year; row 5 (the far-lock note) always years.
            let list = lead.starts_with("path ") && before.contains("; is estimated to open");
            if list && tenths < 10 {
                days()
            } else {
                format!("{}.{} years", tenths / 10, tenths % 10)
            }
        } else {
            panic!("g_unstage_e88: no Today form for the block wait in: {line}");
        };
        out.push_str(&today);
        at = e;
    }
    out.push_str(&line[at..]);
    out
}

/// Whether `line` is a line fold J, slice J1 adds to a first card's
/// output (Build impact (18)): AT1 or AT2, AT11, AT13, AT53 or AT54, after
/// any indent and any `shape <k>: ` prefix.
fn j1_line(line: &str) -> bool {
    let t = line.trim_start();
    let t = match t.strip_prefix("shape ") {
        Some(r) => match r.split_once(": ") {
            Some((k, rest)) if k.bytes().all(|b| b.is_ascii_digit()) => rest,
            _ => t,
        },
        None => t,
    };
    const STARTS: [&str; 5] = [
        "this set may have addenda: ",
        "this set may have more addenda: ",
        "if a scan below finds nothing in a shape: ",
        "When a newer card for this set reaches you: ",
        "If a shape shows no funds: ",
    ];
    if STARTS.iter().any(|s| t.starts_with(s)) {
        return true;
    }
    // Fold J slice J3 (plan step K, Build impact (9)): AT72, AT52 and AT73,
    // kit notes four spaces in (`fj3_kit_outputs_gain_only_j3_lines` pins
    // where they stand).
    if crate::fj3_common::k_j3_kit_line(line) {
        return true;
    }
    // Fold J slice J2 (plan step F, Build impact (17)): AT26, "root <n>: you
    // attested this is its first card on <network>", after each root's
    // "has now made letters" line.
    if let Some((n, net)) = t
        .strip_prefix("root ")
        .and_then(|r| r.split_once(": you attested this is its first card on "))
    {
        return !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit())
            && ["main", "testnet", "signet", "regtest"].contains(&net);
    }
    // AT11: "seat @<i> (letter <L>): sits in shape <k>", "… sits in shapes
    // <list>", "… sits in no shape of this card".
    let Some(rest) = t.strip_prefix("seat @") else {
        return false;
    };
    let Some((i, rest)) = rest.split_once(" (letter ") else {
        return false;
    };
    let Some((l, rest)) = rest.split_once("): sits in ") else {
        return false;
    };
    i.bytes().all(|b| b.is_ascii_digit())
        && l.len() == 1
        && l.bytes().all(|b| (b'A'..=b'P').contains(&b))
        && (rest.starts_with("shape ")
            || rest.starts_with("shapes ")
            || rest == "no shape of this card")
}

/// Captures the base outputs: run once, at step 1 of the J1 plan, with
/// `FJ1_CAPTURE=1`, before any GREEN step (the RED commit changes no
/// output).
#[test]
#[ignore = "capture only: step 1 of design/PLAN_build_fold-j1.md, FJ1_CAPTURE=1"]
fn fj1_capture_base() {
    assert_eq!(
        std::env::var("FJ1_CAPTURE").as_deref(),
        Ok("1"),
        "set FJ1_CAPTURE=1 to capture"
    );
    let runs = all_runs();
    let mut cards = serde_json::Map::new();
    for c in guard_cards() {
        let (_, strings) = create_run(&c);
        cards.insert(c.name.clone(), identity(&strings, c.network));
    }
    cards.insert(
        "fold_i_identity_sha256".into(),
        serde_json::Value::String(fold_i_vectors_hash()),
    );
    std::fs::create_dir_all(base_dir()).expect("tests/fj1_base");
    std::fs::write(
        base_dir().join("runs.json"),
        serde_json::to_string_pretty(&serde_json::Value::Object(
            runs.iter().map(|(k, r)| (k.clone(), r.json(k))).collect(),
        ))
        .expect("json")
            + "\n",
    )
    .expect("runs.json");
    std::fs::write(
        base_dir().join("cards.json"),
        serde_json::to_string_pretty(&cards).expect("json") + "\n",
    )
    .expect("cards.json");
}

#[test]
fn fj1_first_card_bytes_unchanged() {
    // Spec §3 *Shapes* (fold J, slice J1): a first card's bytes, set id,
    // digest and display ids are those it had before fold J. Each guard
    // card made at HEAD equals the base literals; fold I's identity vectors
    // are the committed file the codec row
    // `fi_card_identity_matches_independent_script` rebuilds with the
    // build, unchanged since the base.
    let base = read_json("cards.json");
    let cards = guard_cards();
    let got: Vec<(String, serde_json::Value)> = std::thread::scope(|sc| {
        let hs: Vec<_> = cards
            .iter()
            .map(|c| {
                sc.spawn(|| {
                    let (r, strings) = create_run(c);
                    assert_eq!(r.code, 0, "{}: create:\n{}", c.name, r.stderr);
                    (c.name.clone(), identity(&strings, c.network))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("a card")).collect()
    });
    assert_eq!(got.len(), 11, "the eleven guard cards");
    for (name, v) in got {
        assert_eq!(v, base[&name], "{name}: bytes, set id, digest, display ids");
    }
    assert_eq!(
        serde_json::Value::String(fold_i_vectors_hash()),
        base["fold_i_identity_sha256"],
        "fold_i_identity.json unchanged since the base"
    );
}

/// What later releases add inside a line of a frozen output, taken out: the
/// import and scan calls wait for their answer (the frozen calls had
/// bitcoin-cli's 15-minute limit), the re-mint sheet names the network, the
/// record item says when a re-mint may be recorded, the root made on a
/// signer is wiped there only once that signer's other seeds are safe, and a
/// seed goes on no signer whose own seed is not backed up.
pub fn g_unstage_later(text: &str) -> String {
    let mut t = text
        .replace(
            "and, on a new or empty signer and on no other unless its own seed is backed up, use the signer's import",
            "and use the signer's import",
        )
        .replace(
            "restore it from its words on a new or empty signer, and on no other unless its own seed is backed up:",
            "restore it on the signer from its words:",
        )
        .replace(
            "on a new or empty device, and on no other unless its own seed is backed up and it holds no other `mr` hot child",
            "on a device that holds no other `mr` hot child",
        )
        .replace("-rpcclienttimeout=0 ", "")
        .replace(mr_codec::guard::RECORD_REMINT, "")
        .replace(
            "first make sure that every other seed on that signer is written down elsewhere; only then wipe it there, before",
            "wipe it there before",
        );
    // The cost lines give the count of a path's keys.
    t = t
        .split_inclusive('\n')
        .map(|l| {
            if l.contains(" vB; fee at ") {
                crate::fj3_kits::g_unstage_quorum(l)
            } else {
                l.to_owned()
            }
        })
        .collect();
    for net in ["testnet", "signet", "regtest"] {
        t = t.replace(
            &format!("`--network {net}`, and `--sibling` with the cards"),
            "and `--sibling` with the cards",
        );
    }
    for (new, old) in LATER_WORDS {
        t = t.replace(new, old);
    }
    // The sheet's new paragraph goes with the empty line after it.
    let ls: Vec<&str> = t.split('\n').collect();
    let new: Vec<&str> = LATER_EPOCHS.lines().collect();
    let mut kept = Vec::new();
    let mut i = 0;
    while i < ls.len() {
        if ls[i..]
            .iter()
            .take(new.len())
            .map(|l| l.trim())
            .eq(new.iter().copied())
        {
            i += new.len() + 1;
        } else {
            kept.push(ls[i]);
            i += 1;
        }
    }
    crate::m11_common::without_commit(&kept.join("\n"))
}

#[test]
fn fj1_first_card_outputs_gain_only_j1_lines() {
    // Build impact (18): every guard run's stdout and stderr equal the
    // base's but for the lines J1 adds (AT1 or AT2, AT11, AT13, AT53, AT54)
    // and the slot-table line §5a rewords; the exit code is the base's.
    // W-14 stage 1 (spec §11.1 items 3 and 5): in each `--root` run
    // (`G_ROOT_RUNS`), T8 (kit note and closing checklist) and the root
    // rehearsal line name `--letters`, and the later-card line is stage 1's.
    let base = read_json("runs.json");
    let base = base.as_object().expect("runs.json");
    // Spec §17 (errata E88): the head's block waits put back to their text
    // before E88 (`g_unstage_e88`), the base's outputs not re-captured.
    let head: BTreeMap<String, Run> = all_runs()
        .into_iter()
        .map(|(k, mut r)| {
            // Keep the frozen baseline's earlier card-check wording.
            r.stdout = g_unstage_later(&g_unstage_e88(&r.stdout)).replace(
                "correct the input that differs. On every run, read the role table",
                "correct the input that differs; otherwise, read the role table",
            );
            r.stderr = g_unstage_later(&g_unstage_e88(&r.stderr));
            (k, r)
        })
        .collect();
    assert_eq!(
        head.keys().collect::<Vec<_>>(),
        base.keys().collect::<Vec<_>>(),
        "the same runs"
    );
    for (name, h) in &head {
        let b = &base[name];
        assert_eq!(
            i64::from(h.code),
            b["code"].as_i64().expect("code"),
            "{name}: exit code"
        );
        for (what, hs) in [("stdout", &h.stdout), ("stderr", &h.stderr)] {
            let mut seen_window = what != "stdout" || !name.ends_with("/export");
            let kept: Vec<&str> = hs
                .lines()
                .filter(|l| !j1_line(l) && !s2_line(l) && !window_line(l, &mut seen_window))
                .map(as_base)
                .collect();
            match b[what].as_str() {
                Some(bs) => {
                    let bs = &g_drop_questions(bs);
                    let mut was: Vec<String> = bs.lines().map(was).map(read_as_given).collect();
                    if what == "stdout" {
                        for (run, base_line, head_line) in J3_CARD_SEAT_LINES {
                            if run != name {
                                continue;
                            }
                            let at: Vec<usize> = was
                                .iter()
                                .enumerate()
                                .filter(|(_, l)| l.as_str() == base_line)
                                .map(|(i, _)| i)
                                .collect();
                            assert_eq!(at.len(), 1, "{name}: base line absent: {base_line}");
                            assert!(
                                hs.lines().any(|l| l == head_line),
                                "{name}: head line absent: {head_line}"
                            );
                            was[at[0]] = head_line.to_owned();
                        }
                        for (run, list) in LATER_CARD_LINES {
                            if run != name {
                                continue;
                            }
                            let at: Vec<usize> = was
                                .iter()
                                .enumerate()
                                .filter(|(_, l)| l.as_str() == OLD_LATER_CARD_LINE)
                                .map(|(i, _)| i)
                                .collect();
                            assert_eq!(at.len(), 1, "{name}: the base's later-card line");
                            let [line, at31] = new_later_card_lines(list);
                            was[at[0]] = line;
                            was.insert(at[0] + 1, at31);
                        }
                        // W-14 stage 1 (spec §11.1 items 3 and 5): J2's
                        // later-card line becomes stage 1's, and T8 and the
                        // root rehearsal line name `--letters`, per root;
                        // each base line once in the base, each head line
                        // once in the head.
                        let hl: Vec<&str> = hs.lines().collect();
                        for (run, lists) in G_ROOT_RUNS {
                            if run != name {
                                continue;
                            }
                            let [j2, _] = new_later_card_lines(&lists.join(","));
                            let mut pairs = g_root_run_pairs("testnet", lists);
                            pairs.push((j2, format!("    {}", g_later_card_head(lists))));
                            for (from, to) in pairs {
                                let at = g_once(&was, &from, &format!("{name}: base"));
                                g_once(&hl, &to, &format!("{name}: head"));
                                was[at] = to;
                            }
                            // ST-C-16 (`SPEC_mr_sitting.md` §14.10, B49): the
                            // no-`mr` sheet's step 5, a kit note.
                            g_st_c16(&mut was, &hl, "    ", name);
                        }
                    }
                    if what == "stderr" {
                        for (run, base_line, head_line) in
                            SEAT_CHECK_LINES.into_iter().chain(E167_LINES)
                        {
                            if run != name {
                                continue;
                            }
                            let at: Vec<usize> = was
                                .iter()
                                .enumerate()
                                .filter(|(_, l)| l.as_str() == base_line)
                                .map(|(i, _)| i)
                                .collect();
                            assert_eq!(at.len(), 1, "{name}: base line absent: {base_line}");
                            assert!(
                                hs.lines().any(|l| l == head_line),
                                "{name}: head line absent: {head_line}"
                            );
                            was[at[0]] = head_line.to_owned();
                        }
                    }
                    crate::seeds_stdin::same_wallet_lines(&mut was, &kept);
                    assert_eq!(
                        kept,
                        was.iter().map(String::as_str).collect::<Vec<_>>(),
                        "{name}: {what} differs from the base by more than J1's lines"
                    );
                }
                None => {
                    let mut kept = kept;
                    if what == "stdout" {
                        for (run, base_line, head_line) in J3_CARD_SEAT_HASHED_LINES {
                            if run != name {
                                continue;
                            }
                            let at: Vec<usize> = kept
                                .iter()
                                .enumerate()
                                .filter(|(_, l)| **l == head_line)
                                .map(|(i, _)| i)
                                .collect();
                            assert_eq!(at.len(), 1, "{name}: head line absent: {head_line}");
                            kept[at[0]] = base_line;
                        }
                    }
                    assert_eq!(
                        kept.len() as u64,
                        b["stdout_lines"].as_u64().expect("stdout_lines"),
                        "{name}: {what}: line count without J1's lines"
                    );
                    assert_eq!(
                        sha(&canon(&kept)),
                        b["stdout_sha256"].as_str().expect("stdout_sha256"),
                        "{name}: {what} differs from the base by more than J1's lines"
                    );
                }
            }
        }
    }
    // STOP 6 Q1's lines: each new seat check equals that seat's own seat
    // check for the card, as the card's kit run `mr verify --seeds` prints it
    // ("seed <n> -> seat @<i>, sc:..."), run by the fixtures above.
    for (run, _, head_line) in SEAT_CHECK_LINES {
        let card = run.split('/').next().expect("card");
        let seat = head_line
            .strip_prefix("seat @")
            .and_then(|r| r.split_once(": "))
            .expect("seat")
            .0;
        let value = head_line.rsplit_once("seat check ").expect("check").1;
        let kit = format!("{card}/verify");
        assert!(
            head[&kit].stdout.lines().any(|l| l.starts_with("seed ")
                && l.contains(&format!("\u{2192} seat @{seat},"))
                && l.ends_with(&format!(", {value}"))),
            "{run}: seat @{seat}: {value} is not the seat check {kit} prints:\n{}",
            head[&kit].stdout
        );
    }
    // Not vacuous: the J1 lines are there (a card with room 16).
    for (run, start) in [
        (
            "oh/decode",
            "this set may have addenda: 16 slots of room are free",
        ),
        ("oh/create", NEW_SLOT_LINE),
        (
            "oh/create",
            "    When a newer card for this set reaches you: ",
        ),
        ("oh/export", "if a scan below finds nothing in a shape: "),
        ("oh/verify", "seat @0 (letter B): sits in shape 0"),
    ] {
        let r = &head[run];
        assert!(
            r.stdout.lines().any(|l| l.starts_with(start)),
            "{run}: no line starting {start:?} in:\n{}",
            r.stdout
        );
    }
    assert!(
        head["oh/current"]
            .stderr
            .starts_with("this set may have addenda: 16 slots of room are free"),
        "oh/current: AT1 first on stderr:\n{}",
        head["oh/current"].stderr
    );
}
