//! The inputs of `create`, `verify`, `export` and `address`
//! (design/SPEC_mr_codec_api.md section 3.6).

use crate::app::common::{Failure, Report};
use crate::app::export::ChildArg;
use mr_codec::seeds::{SeedOptions, SeedSet};

/// `mr create`'s inputs (spec §7 `create`), one field per flag of `CreateArgs`, same
/// names and types. **Secret**: `passphrase`, `word1` and `hot_record` carry seed
/// material, so this has no `Clone` and no `Debug`, and they are scrubbed on drop
/// (the seeds by `SeedRequest`).
pub struct CreateRequest {
    /// The template (BIP 388 form, `@j` placeholders in any order).
    pub template: Option<String>,
    /// A named wallet scheme instead of a template (`--scheme`; field
    /// name kept from `--template-preset`): owner-heir, 2of3-heir,
    /// 3of5-2heirs, or any of them with `-tr` (taproot under
    /// `UNSPENDABLE(liana)`).
    pub template_preset: Option<String>,
    /// The card's shapes, one block per shape (`template` in card seats or
    /// `preset`, `slots`, `epochs`, `delta-*`, `anchor-*`, `own-wallet`,
    /// `name`; blocks separated by an empty line), in place of the
    /// template and its table flags. `-` reads stdin; a file named `-` is `./-`.
    pub shapes: Option<std::path::PathBuf>,
    /// The slots kept for later shapes (`--room`).
    pub room: Option<u16>,
    /// Make an addendum of the live base card given, its shapes from
    /// `--shapes` (required; spec §5d).
    pub addendum_to: Option<String>,
    /// Make a successor of the live base card given: a carry-over
    /// successor without `--room`, a room successor with it (spec §5d).
    pub supersedes: Option<String>,
    /// A seat the successor replaces, in card seats (repeatable; only with
    /// `--supersedes`).
    pub replace: Vec<String>,
    /// Keep a seat whose seed `--replace` takes off another seat, the seed
    /// still being safe (`@i`, in card seats; repeatable; only with
    /// `--supersedes`; errata E163).
    pub accept_kept_seed: Vec<String>,
    /// Another card of the chain: each addendum of the live base card and
    /// any retired card (repeatable; one card per value, a chunked card's
    /// strings in one value separated by spaces).
    pub card: Vec<String>,
    /// Attest that the live base card has no addendum (required when no
    /// `--card` is an addendum of it).
    pub no_other_addenda: bool,
    /// Attest that every retired card of the chain is given with `--card`
    /// (required when the live base card is a successor).
    pub no_other_retired_cards: bool,
    /// The flags a carry-over successor refuses, in command-line order
    /// (spec §5d *The shapes a room successor takes*: "the first such flag
    /// on the command line"), recorded by `CreateArgs::record_order`.
    pub shape_flag_order: Vec<String>,
    /// A root, typed at its prompt (fold I, spec §7 `create`): give `-` once
    /// per root; its words or ms1 string go on stdin, never an argument.
    pub root: Vec<String>,
    /// The hand-back file the roots come from (`--root-record`, spec §14):
    /// in place of `--root -`, no root is typed.
    pub root_record: Option<std::path::PathBuf>,
    /// Put the card's set id on every root plate's label (only with
    /// `--root -` or `--root-record`).
    pub root_label_set_id: bool,
    /// Confirm that no card was ever made from the roots given (`--root-first-card`).
    pub root_first_card: bool,
    /// Accept a co-signer's seat grown from a root (`--accept-grown-cosigner`).
    pub accept_grown_cosigner: bool,
    /// The values of `--root-letters` on a later card, as parsed, one entry
    /// per value in command-line order: `None` for the bare list, `Some(n)`
    /// for `<n>:`, with its letters B … P (1 … 15), each once; empty when
    /// not given (spec §5e *Root-made seats: `--root-letters`*; W-14 stage
    /// 1).
    pub root_letters: Vec<(Option<usize>, std::collections::BTreeSet<u8>)>,
    /// The values of `--grown` on a later card, one entry per value; empty
    /// when not given (spec §5e *`--grown none`*; W-14 stage 1).
    pub grown: Vec<mr_codec::chain_text::GrownValue>,
    /// Admit a delta that no slot uses (anchor-only epochs).
    pub epochs: bool,
    /// The height delta Δ in blocks (a preset's default: 52,560).
    pub delta_blocks: Option<u32>,
    /// The time delta Δ in seconds.
    pub delta_seconds: Option<u32>,
    /// The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`).
    pub height: Option<u32>,
    /// The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`).
    pub time: Option<u32>,
    /// The keys (`--keys`, `--keys-file`).
    pub keys: KeyRequest,
    /// Every seat's key round (`<r>`), or one seat's (`@j=<r>`, typed
    /// numbering); default 0.
    pub round: Vec<String>,
    /// An existing card of the owner's on these origin paths, or a hot-child
    /// history card (a chunked card's strings in one value, separated by
    /// spaces); repeat for each card.
    pub sibling: Vec<String>,
    /// The keys of the `--sibling` or `--bundle-card` before it (mk1 plates
    /// or records), for the collision test.
    pub sibling_keys: Vec<String>,
    /// Attest that no other card of yours is on these origin paths.
    pub no_other_cards_on_these_paths: bool,
    /// The minimum lead, in days (default 30; 0 admitted).
    pub min_lead: u32,
    /// Accept a deadline already past or closer than --min-lead.
    pub accept_deadline: bool,
    /// Accept a delta below 16,384 blocks or 9,830,400 s.
    pub small_delta: bool,
    /// Take key plates that name another wallet than the one the keys make.
    pub accept_tie_mismatch: bool,
    /// Accept a tip whose height and time disagree with this release's
    /// anchor by more than 180 days.
    pub accept_tip: bool,
    /// The slot table as a rows file: one row per line, one operation per
    /// unit in `mr units` order. `-` reads stdin; a file named `-` is `./-`.
    pub slots: Option<std::path::PathBuf>,
    /// The slot table as a preset: none or classic.
    pub preset: Option<String>,
    /// The height anchor (a height delta with no template height after()).
    pub anchor_height: Option<u32>,
    /// The time anchor (a time delta with no template time after()).
    pub anchor_time: Option<u32>,
    /// One seed letter per stored seat, comma-separated (e.g. A,C,F).
    pub seat_map: Option<String>,
    /// One seat's letter from its seed's first word (`@j=<word>`, typed
    /// numbering).
    pub word1: Vec<String>,
    /// Admit a typed letter nothing confirms on a card without fingerprints,
    /// at a seat the card declares `00000000` for and does not key, or, in
    /// `upgrade`, at two or more seats whose letters no given seed checks
    /// (errata E139) (`@j`, typed numbering).
    pub accept_typed_letter: Vec<String>,
    /// Accept two seats of the template filled by one seed.
    pub same_seed: bool,
    /// Accept a lock-up slot (no path spends without a lock).
    pub lockup_slot: bool,
    /// Accept a lock-up window shorter than --min-lead.
    pub lockup_no_window: bool,
    /// Accept a row whose paths open in another order than at slot 0.
    pub reorder_slot: bool,
    /// Accept a row whose path opens 5 years or more after slot 0's.
    pub far_slot: bool,
    /// Accept an open own-wallet row (sets its open-consent bit).
    pub open_slot: bool,
    /// Accept a slot or time delta that ends before the tip plus the
    /// horizon.
    pub accept_set_end: bool,
    /// Accept an anchor before the tip or beyond the tip plus the horizon.
    pub accept_anchor: bool,
    /// Accept a path that opens in 2046 to 2140 by the earliest estimate.
    pub accept_late_unlock: bool,
    /// Mark rows as their own wallets (slots, comma-separated).
    pub own_wallet: Vec<usize>,
    /// Run the reorder and lock-up window tests to each row's last valid
    /// epoch, not two horizons past the tip.
    pub check_all_epochs: bool,
    /// A participant: `<name>=creator|heir|cosigner|executor:<seeds>`,
    /// `<name>=creator`, `<name>=executor` or `<name>=helper`; one per
    /// participant and role.
    pub role: Vec<String>,
    /// An heir role's card mode, one per name:
    /// `<name>=sealed|executor:<helper>|open` (default `sealed`: the card
    /// and the kit's mk1 plates in a tamper-evident bag in the kit).
    pub heir_card: Vec<String>,
    /// The seeds and their per-seed flags (`--seeds`, `--seed-language`, `--accept-seed-language`).
    pub seeds: SeedRequest,
    /// A seed's BIP-39 passphrase, by input position (`<n>=…`) or by a letter
    /// one given seed has.
    pub passphrase: Vec<String>,
    /// Refuse a root's passphrase that begins or ends with a space (`mr
    /// create` sets it unless `--passphrase-exact`; the seeds' passphrases
    /// are judged where they are asked). One outside 1 to 100 printable ASCII
    /// characters is refused either way. Default: false.
    pub refuse_edge_passphrase: bool,
    /// Accept 12-word seed n.
    pub accept_12_word: Vec<usize>,
    /// Leave out the Fingerprints TLV.
    pub no_fingerprints: bool,
    /// The heir's default scan horizon in years (11 … 63; 10 is the default,
    /// written by omitting the field).
    pub horizon: Option<u32>,
    /// The minimum sensible deposit to print, in sat.
    pub min_deposit: Option<u64>,
    /// A bundle card (mr1 or md1): the list names it, and it is a sibling
    /// too; repeat for each.
    pub bundle_card: Vec<String>,
    /// A bundle account `<seed>:<purpose>:<n>` (a letter or `held`).
    pub bundle_account: Vec<String>,
    /// Derive the hot child from the seed with this letter: `<letter>:<12|24>`.
    pub hot_child: Option<String>,
    /// The hot seat (`@j`, typed numbering): the hot child fills it.
    pub hot: Option<String>,
    /// Share the hot device with a given card (its set id or 32-bit
    /// prefix); without `--hot`, name that card's cheap hot wallet on this
    /// card (the sharing form).
    pub hot_on: Vec<String>,
    /// The hot child's public record in place of its parent seed:
    /// `<letter>/<12|24>/<i>=<word>`, the child's word 1 (repeat for each
    /// child tried and not used; the highest index at `--hot-child`'s
    /// length is the hot child).
    pub hot_record: Vec<String>,
    /// The hot child's `[fingerprint/path]xpub` records, one per path: its
    /// BIP 86, 84, 49 and 44 accounts and the hot seat's path.
    pub hot_key: Vec<String>,
    /// Whether seed L had a passphrase when the hot child was made.
    pub hot_parent_passphrase: Option<String>,
    /// Seed L's master fingerprint, with the passphrase the child was made
    /// with, as its signer shows it (eight hex digits).
    pub hot_parent_fp: Option<String>,
    /// A retired child of the parent: `<letter>/<12|24>/<i>`.
    pub retire_child: Vec<String>,
    /// Attest that this is the parent's first hot child.
    pub first_hot_child: Vec<String>,
    /// Declare a given card compromised (its set id or 32-bit prefix).
    pub compromised: Vec<String>,
    /// Accept, beside `--first-hot-child`, a given card whose child entry
    /// the parent does not derive (its set id or 32-bit prefix).
    pub accept_disproved_card: Vec<String>,
    /// Accept one seed on both a short single-key path and a quorum path,
    /// even in different shapes. This check covers this card only.
    /// Compare the other live cards separately.
    pub hot_cold_seed: bool,
    /// Admit an heir role listing `hot` whose slot-0 spend-today test fires
    /// only with the hot seat.
    pub heir_holds_hot_path: bool,
    /// The given cards in command-line order: (`--bundle-card`?, index in
    /// its flag's list). Filled by `CreateArgs::record_order`.
    pub card_order: Vec<(bool, usize)>,
    /// For each `--sibling-keys` value, the index in `card_order` of the
    /// card flag before it (`None`: before any card flag).
    pub key_owner: Vec<Option<usize>>,
}

impl Default for CreateRequest {
    fn default() -> Self {
        CreateRequest {
            template: Default::default(),
            template_preset: Default::default(),
            shapes: Default::default(),
            room: Default::default(),
            addendum_to: Default::default(),
            supersedes: Default::default(),
            replace: Default::default(),
            accept_kept_seed: Default::default(),
            card: Default::default(),
            no_other_addenda: Default::default(),
            no_other_retired_cards: Default::default(),
            shape_flag_order: Default::default(),
            root: Default::default(),
            root_record: Default::default(),
            root_label_set_id: Default::default(),
            root_first_card: Default::default(),
            accept_grown_cosigner: Default::default(),
            root_letters: Default::default(),
            grown: Default::default(),
            epochs: Default::default(),
            delta_blocks: Default::default(),
            delta_seconds: Default::default(),
            height: Default::default(),
            time: Default::default(),
            keys: Default::default(),
            round: Default::default(),
            sibling: Default::default(),
            sibling_keys: Default::default(),
            no_other_cards_on_these_paths: Default::default(),
            min_lead: 30,
            accept_deadline: Default::default(),
            small_delta: Default::default(),
            accept_tie_mismatch: Default::default(),
            accept_tip: Default::default(),
            slots: Default::default(),
            preset: Default::default(),
            anchor_height: Default::default(),
            anchor_time: Default::default(),
            seat_map: Default::default(),
            word1: Default::default(),
            accept_typed_letter: Default::default(),
            same_seed: Default::default(),
            lockup_slot: Default::default(),
            lockup_no_window: Default::default(),
            reorder_slot: Default::default(),
            far_slot: Default::default(),
            open_slot: Default::default(),
            accept_set_end: Default::default(),
            accept_anchor: Default::default(),
            accept_late_unlock: Default::default(),
            own_wallet: Default::default(),
            check_all_epochs: Default::default(),
            role: Default::default(),
            heir_card: Default::default(),
            seeds: Default::default(),
            passphrase: Default::default(),
            refuse_edge_passphrase: Default::default(),
            accept_12_word: Default::default(),
            no_fingerprints: Default::default(),
            horizon: Default::default(),
            min_deposit: Default::default(),
            bundle_card: Default::default(),
            bundle_account: Default::default(),
            hot_child: Default::default(),
            hot: Default::default(),
            hot_on: Default::default(),
            hot_record: Default::default(),
            hot_key: Default::default(),
            hot_parent_passphrase: Default::default(),
            hot_parent_fp: Default::default(),
            retire_child: Default::default(),
            first_hot_child: Default::default(),
            compromised: Default::default(),
            accept_disproved_card: Default::default(),
            hot_cold_seed: Default::default(),
            heir_holds_hot_path: Default::default(),
            card_order: Default::default(),
            key_owner: Default::default(),
        }
    }
}

impl Drop for CreateRequest {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.passphrase.zeroize();
        self.word1.zeroize();
        self.hot_record.zeroize();
    }
}

/// `mr verify`'s inputs, one field per flag of `VerifyArgs`. **Secret**: `hot_record`
/// may carry the child's word 1 and `passphrase` is seed L's, so this has no `Clone`
/// and no `Debug`, and both are scrubbed on drop.
#[derive(Default)]
pub struct VerifyRequest {
    /// The card's strings (one, or each chunk of a chunked card).
    pub card: Vec<String>,
    /// Check `--seeds` against the seat-key lines of a sealed or
    /// executor-mode heir's kit, reading no card: a file, or the text
    /// itself; only lines that begin "seat key:" are read. `-` reads stdin; a file named `-` is `./-`.
    pub seat_lines: Option<String>,
    /// Fails unless the card's set id is ID (16 hex digits).
    pub set_id: Option<String>,
    /// Fails unless the card digest is D (16 hex digits, not `export`'s
    /// 8-digit `[card …]` prefix): proves this engraving.
    pub digest: Option<String>,
    /// Checks that member (0, 0) matches this md1 card (its strings in one
    /// value, separated by spaces).
    pub against: Option<String>,
    /// The keys (`--keys`, `--keys-file`).
    pub keys: KeyRequest,
    /// The seeds and their per-seed flags (`--seeds`, `--seed-language`, `--accept-seed-language`).
    pub seeds: SeedRequest,
    /// The `--seat-check` values.
    pub seat_checks: SeatCheckRequest,
    /// The other cards of the chain (`--card`).
    pub chain: ChainRequest,
    /// The parentage form: the hot child's public record this card was
    /// minted from, `<letter>/<12|24>/<i>[=<word>]` (its word 1 optional).
    pub hot_record: Option<String>,
    /// The hot child's `[fingerprint/path]xpub` records, as the mint was
    /// given them.
    pub hot_key: Vec<String>,
    /// Whether seed L had a passphrase when the hot child was made.
    pub hot_parent_passphrase: Option<String>,
    /// Seed L's BIP-39 passphrase, by its input position (`<n>=…`) or its
    /// letter, in place of the prompt (the parentage form; it stays in the
    /// shell's history). In the card form (neither `seat_lines` nor
    /// `hot_record`) it is read as `create` reads `--passphrase`: a seed's
    /// passphrase by `seeds` position or letter (W1T §T19.4); `mr verify`'s
    /// CLI still requires `--hot-record` with it.
    pub passphrase: Vec<zeroize::Zeroizing<String>>,
    /// The flag that gave `passphrase` entry k (`"--passphrase-stdin"` or
    /// `"--passphrase-file"`); an entry with no flag at its index is
    /// `--passphrase`'s.
    pub passphrase_flag: Vec<&'static str>,
    /// Seed L's master fingerprint, as the mint was given it.
    pub hot_parent_fp: Option<String>,
    /// A history card the mint was given with `--sibling` (a chunked
    /// card's strings in one value, separated by spaces).
    pub sibling: Vec<String>,
    /// The keys of the `--sibling` or `--bundle-card` before it.
    pub sibling_keys: Vec<String>,
    /// A history card the mint was given with `--bundle-card`.
    pub bundle_card: Vec<String>,
    /// A retired child of the parent, as the mint was given it.
    pub retire_child: Vec<String>,
    /// A given card declared compromised, as the mint was given it.
    pub compromised: Vec<String>,
    /// `--first-hot-child`, as the mint was given it.
    pub first_hot_child: Vec<String>,
    /// `--hot-on`, as the mint was given it.
    pub hot_on: Vec<String>,
    /// The given cards in command-line order (`create`'s
    /// `crate::app::create::CreateArgs::card_order`).
    pub card_order: Vec<(bool, usize)>,
    /// For each `--sibling-keys` value, the card flag before it.
    pub key_owner: Vec<Option<usize>>,
}

impl Drop for VerifyRequest {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.hot_record.zeroize();
        self.passphrase.zeroize();
    }
}

/// `mr export`'s inputs, one field per flag of `ExportArgs`. Holds a `SeedRequest`,
/// so no `Clone` and no `Debug`.
#[derive(Default)]
pub struct ExportRequest {
    /// The card's strings (one, or each chunk of a chunked card).
    pub card: Vec<String>,
    /// Another card of the bundle or of this set's chain, scanned with the
    /// same keys or seeds (a chunked card's strings in one value, separated
    /// by spaces); repeat for each card.
    pub more: Vec<String>,
    /// The keys (`--keys`, `--keys-file`).
    pub keys: KeyRequest,
    /// The seeds and their per-seed flags (`--seeds`, `--seed-language`, `--accept-seed-language`).
    pub seeds: SeedRequest,
    /// A seed's BIP-39 passphrase, each entry `<n>=<passphrase>` (n the
    /// seed's input position or a letter one given seed has), read and
    /// checked by the caller (spec §18 item 8).
    pub passphrase: Vec<zeroize::Zeroizing<String>>,
    /// The flag that gave `passphrase` entry k (`"--passphrase-stdin"` or
    /// `"--passphrase-file"`), which the refusals of that entry name; an
    /// entry with no flag at its index is `--passphrase`'s.
    pub passphrase_flag: Vec<&'static str>,
    /// The tip's block height (with --time; `blocks` in your node's
    /// `bitcoin-cli getblockchaininfo`): the default scan, epochs 0 … e_hi.
    pub height: Option<u32>,
    /// The tip's median time past, unix seconds (with --height; `mediantime`
    /// in your node's `bitcoin-cli getblockchaininfo`).
    pub time: Option<u32>,
    /// The horizon in years (default: the card's horizon field, else 10).
    pub horizon: Option<u32>,
    /// Scan epochs a … b (inclusive) instead of the default range.
    pub epochs: Option<(u64, u64)>,
    /// Scan every valid epoch.
    pub exhaustive: bool,
    /// Emit window k of the run (k ≥ 1, or 0 with a target; at most
    /// 2,147,482), optionally narrowed to targets, repeated with one k:
    /// `[<digest prefix>:]<e>/<s>`, or a bundle entry (`held:84:0`,
    /// `C:84:0`, `A/24/0:86:0`). SAME_ARGUMENTS, in a command `export`
    /// prints, is this run's arguments less its --next, --heir-file and
    /// --history values.
    pub next: Vec<mr_codec::export::Next>,
    /// Check history, spent or not: the gap-20 address-index output and the
    /// Core rescan, instead of the quick scan.
    pub history: bool,
    /// Declare given seed n to be the child `<letter>/<len>/<i>` a bundle
    /// entry names (e.g. `2=A/24/0`), as a `hot` kit's child plate reads.
    pub child: Vec<ChildArg>,
    /// Export every seating of the undecided seats, up to K! of them
    /// (default K = 4, i.e. 24).
    pub try_seatings: Option<u32>,
    /// Also write window 0's calls, headed by the set id, card digest, tip,
    /// horizon and epoch range, to this file: a pre-exported fallback whose
    /// scan calls need no `mr` and whose spend lines run `mr member` (it
    /// holds every descriptor, so every address).
    pub heir_file: Option<std::path::PathBuf>,
    /// Leave out the child discovery scan (account 0 of each given seed's
    /// BIP-85 children 0 … 15, both lengths, four purposes).
    pub no_child_discovery: bool,
    /// Use seeds nothing on the card confirms.
    pub accept_unconfirmed_seeds: bool,
    /// The `--seat-check` values.
    pub seat_checks: SeatCheckRequest,
}

/// `mr address`'s inputs, one field per flag of `AddressArgs`. Holds a `SeedRequest`,
/// so no `Clone` and no `Debug`.
#[derive(Default)]
pub struct AddressRequest {
    /// The card's strings (one, or each chunk of a chunked card).
    pub card: Vec<String>,
    /// The epoch E.
    pub epoch: u64,
    /// The slot S.
    pub slot: usize,
    /// The shape k of a card with two or more shapes (0 … K − 1; default
    /// 0).
    pub shape: Option<usize>,
    /// The address index I (unhardened: 0 … 2,147,483,647).
    pub index: u32,
    /// The keys (`--keys`, `--keys-file`).
    pub keys: KeyRequest,
    /// The seeds and their per-seed flags (`--seeds`, `--seed-language`, `--accept-seed-language`).
    pub seeds: SeedRequest,
    /// A seed's BIP-39 passphrase, each entry `<n>=<passphrase>` (n the
    /// seed's input position or a letter one given seed has), read and
    /// checked by the caller (spec §18 item 8).
    pub passphrase: Vec<zeroize::Zeroizing<String>>,
    /// The flag that gave `passphrase` entry k (`"--passphrase-stdin"` or
    /// `"--passphrase-file"`), which the refusals of that entry name; an
    /// entry with no flag at its index is `--passphrase`'s.
    pub passphrase_flag: Vec<&'static str>,
    /// The tip (`--height`, `--time`, `--accept-tip`).
    pub tip: TipRequest,
    /// The change chain (/c+1/*) instead of the receive chain.
    pub change: bool,
    /// The guardrail consents and `--min-lead`.
    pub guards: GuardRequest,
    /// Go on with key plates that name another wallet than the one the keys make.
    pub accept_tie_mismatch: bool,
    /// Use seeds nothing on the card confirms.
    pub accept_unconfirmed_seeds: bool,
    /// The `--seat-check` values.
    pub seat_checks: SeatCheckRequest,
    /// The minimum sensible deposit to print, in sat (replaces the
    /// reference figure).
    pub min_deposit: Option<u64>,
    /// Declare this card's hot device lost or stolen (§7a): refuses at every
    /// row.
    pub compromised: bool,
    /// The other cards of the chain (`--card`).
    pub chain: ChainRequest,
    /// The card's digest (16 hex digits), given only once every holder has
    /// told you that `mr verify --digest` passed at their kit: an address of
    /// an addendum or a successor needs it.
    pub kits_updated: Option<String>,
}

/// `mr member`'s inputs, one field per flag of `MemberArgs` less `--as` and
/// `--for-spend`. Holds a `SeedRequest`, so no `Clone` and no `Debug`.
#[derive(Default)]
pub struct MemberRequest {
    /// The card's strings (one, or each chunk of a chunked card).
    pub card: Vec<String>,
    /// The epoch E.
    pub epoch: u64,
    /// The shape k of a card with two or more shapes (0 … K − 1; default
    /// 0).
    pub shape: Option<usize>,
    /// The slot S.
    pub slot: usize,
    /// The keys (`--keys`, `--keys-file`).
    pub keys: KeyRequest,
    /// The seeds and their per-seed flags (`--seeds`, `--seed-language`, `--accept-seed-language`).
    pub seeds: SeedRequest,
    /// A seed's BIP-39 passphrase, each entry `<n>=<passphrase>` (n the
    /// seed's input position or a letter one given seed has), read and
    /// checked by the caller (spec §18 item 8).
    pub passphrase: Vec<zeroize::Zeroizing<String>>,
    /// The flag that gave `passphrase` entry k (`"--passphrase-stdin"` or
    /// `"--passphrase-file"`), which the refusals of that entry name; an
    /// entry with no flag at its index is `--passphrase`'s.
    pub passphrase_flag: Vec<&'static str>,
    /// The tip (`--height`, `--time`, `--accept-tip`).
    pub tip: TipRequest,
    /// The guardrail consents and `--min-lead`.
    pub guards: GuardRequest,
    /// Go on with key plates that name another wallet than the one the keys make.
    pub accept_tie_mismatch: bool,
    /// Use seeds nothing on the card confirms.
    pub accept_unconfirmed_seeds: bool,
    /// The `--seat-check` values.
    pub seat_checks: SeatCheckRequest,
    /// The minimum sensible deposit to print, in sat (replaces the
    /// reference figure).
    pub min_deposit: Option<u64>,
    /// Declare this card's hot device lost or stolen (§7a): refuses unless
    /// --for-spend, which prints the destination rule.
    pub compromised: bool,
    /// The other cards of the chain (`--card`).
    pub chain: ChainRequest,
    /// `--next k`, with --for-spend: the window of `export --next k`; the
    /// JSON's range then ends at that window's end. `None`: window 0.
    pub next: Option<u64>,
    /// The card's digest (16 hex digits), given only once every holder has
    /// told you that `mr verify --digest` passed at their kit: a member of
    /// an addendum or a successor needs it (not with --for-spend).
    pub kits_updated: Option<String>,
}

/// `--keys` and `--keys-file` (`KeyArgs`).
#[derive(Debug, Default, Clone)]
pub struct KeyRequest {
    /// Keys: mk1 plates (in groups or not, as `mk encode` prints them; a
    /// chunked plate's strings in one value, separated by spaces, or as
    /// values one after another) or `[fingerprint/path]xpub` records, each
    /// optionally `@i=`-bound.
    pub keys: Vec<String>,
    /// A file of keys: one key per line (a plate or a record, with its
    /// `@i=` binding where it has one), a chunked plate's strings as
    /// consecutive lines. `-` reads stdin; a file named `-` is `./-`.
    pub keys_file: Option<std::path::PathBuf>,
}

/// `--seeds` and its per-seed flags (`SeedArgs`). **Secret**: the seeds are ms1
/// strings or BIP-39 words, so this has no `Clone`, its `Debug` shows only how many
/// seeds were given, and the strings are scrubbed on drop.
#[derive(Default)]
pub struct SeedRequest {
    /// Seeds, seed 1 first: each an ms1 plate or BIP-39 words; a seed's
    /// words separated by spaces, seeds separated by commas.
    pub seeds: Vec<String>,
    /// The wordlist of seed n: `<n>=<lang>` (english, japanese, korean,
    /// spanish, chinese-simplified, chinese-traditional, french, italian,
    /// czech, portuguese).
    pub seed_language: Vec<(usize, mr_codec::seeds::SeedLanguage)>,
    /// Consent to use seed n in a language other than English.
    pub accept_seed_language: Vec<usize>,
}

impl std::fmt::Debug for SeedRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeedRequest")
            .field("seeds", &format_args!("[{} seeds]", self.seeds.len()))
            .field("seed_language", &self.seed_language)
            .field("accept_seed_language", &self.accept_seed_language)
            .finish()
    }
}

impl Drop for SeedRequest {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.seeds.zeroize();
    }
}

/// The seeds of a `SeedArgs` or a `SeedRequest`, borrowed: `seat.rs`'s seed reading
/// (the moved `impl SeedArgs` block, rule B1-4) runs on it, so neither twin copies
/// a seed.
#[derive(Clone, Copy)]
pub struct SeedView<'a> {
    /// The `--seeds` values, as given.
    pub seeds: &'a [String],
    /// The `--seed-language` values.
    pub seed_language: &'a [(usize, mr_codec::seeds::SeedLanguage)],
    /// The `--accept-seed-language` values.
    pub accept_seed_language: &'a [usize],
}

impl std::fmt::Debug for SeedView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeedView")
            .field("seeds", &format_args!("[{} seeds]", self.seeds.len()))
            .field("seed_language", &self.seed_language)
            .field("accept_seed_language", &self.accept_seed_language)
            .finish()
    }
}

impl SeedRequest {
    /// The seeds, borrowed.
    pub fn view(&self) -> SeedView<'_> {
        SeedView {
            seeds: &self.seeds,
            seed_language: &self.seed_language,
            accept_seed_language: &self.accept_seed_language,
        }
    }

    /// `SeedView::read`.
    pub fn read(&self, r: &mut Report) -> Result<Option<SeedSet>, Failure> {
        self.view().read(r)
    }

    /// `SeedView::read_mapped`.
    pub fn read_mapped(
        &self,
        r: &mut Report,
        map: impl Fn(mr_codec::Error) -> Failure,
    ) -> Result<Option<SeedSet>, Failure> {
        self.view().read_mapped(r, map)
    }

    /// `SeedView::read_with`.
    pub fn read_with(
        &self,
        r: &mut Report,
        base: SeedOptions,
        map: impl Fn(mr_codec::Error) -> Failure,
    ) -> Result<Option<SeedSet>, Failure> {
        self.view().read_with(r, base, map)
    }
}

/// `--seat-check` (`SeatCheckArgs`).
#[derive(Debug, Default, Clone)]
pub struct SeatCheckRequest {
    /// A seat's seat check as its holder compared it, as the kit notes give
    /// it: the card's set id (or its 8-hex-digit prefix) and a colon
    /// (optional on a run of one card), then `@i=sc:` and the 32 hex
    /// digits; ties a seat nothing on the card ties, and refuses a
    /// different key. Repeatable.
    pub seat_check: Vec<mr_codec::seatcheck::SeatCheckArg>,
}

/// `--card` on `verify` and `address`: the other cards of the chain (`ChainArgs`).
#[derive(Debug, Default, Clone)]
pub struct ChainRequest {
    /// Another card of this set's chain, one card per value (a chunked
    /// card's strings in one value, separated by spaces); repeat for each
    /// card.
    pub card: Vec<String>,
}

/// `--height H --time T [--accept-tip]` (`TipArgs`).
#[derive(Debug, Default, Clone, Copy)]
pub struct TipRequest {
    /// The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`).
    pub height: u32,
    /// The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`).
    pub time: u32,
    /// Accept a tip whose height and time disagree with this release's
    /// anchor by more than 180 days.
    pub accept_tip: bool,
}

/// `api::first_receivable_epoch`'s inputs (API §3.10): the card, its chain, the
/// shape, the tip and the minimum lead. No field is secret.
#[derive(Debug, Clone)]
pub struct FirstReceivableEpochRequest {
    /// The card's strings (one, or each chunk of a chunked card).
    pub card: Vec<String>,
    /// The other cards of the chain (`--card`).
    pub chain: ChainRequest,
    /// The shape k of a card with two or more shapes (0 … K − 1; default
    /// 0).
    pub shape: Option<usize>,
    /// The tip (`--height`, `--time`, `--accept-tip`).
    pub tip: TipRequest,
    /// The minimum lead, in days (default 30).
    pub min_lead: u32,
}

impl Default for FirstReceivableEpochRequest {
    fn default() -> Self {
        FirstReceivableEpochRequest {
            card: Default::default(),
            chain: Default::default(),
            shape: Default::default(),
            tip: Default::default(),
            min_lead: 30,
        }
    }
}

/// The guardrail consents and `--min-lead` (`GuardArgs`).
#[derive(Debug, Clone)]
pub struct GuardRequest {
    /// Hand out an open member (some key spends sooner than the template
    /// allows).
    pub open_slot: bool,
    /// Accept a lock clamped at its minimum by a shift, to-deadline or
    /// add-deadline (prints "spendable immediately by").
    pub accept_clamped: bool,
    /// Accept a member whose paths open in another order than at slot 0.
    pub reorder_slot: bool,
    /// Hand out a lock-up slot (no path spends without a lock).
    pub lockup_slot: bool,
    /// Accept a lock-up window shorter than --min-lead.
    pub lockup_no_window: bool,
    /// Accept a deadline already past or closer than --min-lead.
    pub accept_deadline: bool,
    /// Hand out a member beyond the heir's default scan.
    pub beyond_horizon: bool,
    /// The minimum lead, in days (default 30).
    pub min_lead: u32,
    /// Whether the caller chose `min_lead` (`--min-lead` typed): a text that
    /// names it then leaves off "(the default)" and offers another value.
    pub min_lead_given: bool,
}

impl Default for GuardRequest {
    fn default() -> Self {
        GuardRequest {
            open_slot: Default::default(),
            accept_clamped: Default::default(),
            reorder_slot: Default::default(),
            lockup_slot: Default::default(),
            lockup_no_window: Default::default(),
            accept_deadline: Default::default(),
            beyond_horizon: Default::default(),
            min_lead: 30,
            min_lead_given: Default::default(),
        }
    }
}
