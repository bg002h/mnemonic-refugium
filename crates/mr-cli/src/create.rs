//! `mr create (<template> | --scheme <name>) … --role … (--sibling
//! … | --no-other-cards-on-these-paths)` (spec §7 `create`): issue a new
//! `mr1` card from a template, its keys, a slot table and a tip.
//!
//! The rules are the library's (template, rows, guardrails, letters, kits,
//! the hot child and its history); this module reads the flags, runs them in
//! the spec's order, writes the card through the admitting encoder's check
//! ([`mr_codec::card::mint_check`]) and prints the closing report.
//!
//! **Numbering** (spec §4 "Placeholders out of first-appearance order"):
//! every flag that names a seat (`--keys @j=`, `--round @j=`, `--word1 @j=`,
//! `--accept-typed-letter @j`, `--hot @j`) takes the numbering the template
//! was typed in; every print uses the stored numbering, with the typed `@j`
//! beside each stored `@i` that differs ([`Numbering::seat`]).
//! `mr`'s part of this module; the rest is `mr_codec::app::create`.

#[allow(unused_imports)]
pub use mr_codec::app::create::*;

use std::path::PathBuf;

use clap::Args;
use mr_codec::Network;

use crate::common::{Failure, Report};
use crate::handout::parse_days;
use crate::request::CreateRequest;
use crate::seat::{KeyArgs, SeedArgs};
use std::mem::take;

/// `create`'s arguments (spec §7 `create`). **Secret**: `--seeds`,
/// `--passphrase` and `--word1` carry seed material, so this has no `Clone`
/// and no derived `Debug`, and the passphrases and words are scrubbed on
/// drop (the seeds by [`SeedArgs`]).
#[derive(Args, Default)]
// `--keys` is bound here, not optionally as in the read verbs' shared help
// (errata E52 R2-8, journey J1 N4).
#[command(mut_arg("keys", |a| a.help("Keys, each bound `@j=`, in the numbering the template was typed in (`--keys @0=KEY @1=KEY …`): mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records")))]
#[command(group(clap::ArgGroup::new("later_card").args(["addendum_to", "supersedes"])))]
// W1 phase 0 (spec §14.1): one source of roots, `--root -` or `--root-record`;
// `--root-first-card` and `--accept-grown-cosigner` need one of them.
#[command(group(clap::ArgGroup::new("root_source").args(["root", "root_record"]).multiple(true)))]
pub struct CreateArgs {
    /// The template (BIP 388 form, `@j` placeholders in any order).
    #[arg(value_name = "template")]
    pub template: Option<String>,
    /// A named wallet scheme instead of a template: owner-heir, 2of3-heir,
    /// 3of5-2heirs, or any of them with `-tr` (taproot under
    /// `UNSPENDABLE(liana)`).
    // `--template-preset` stays a hidden alias (errata E108).
    #[arg(
        long = "scheme",
        alias = "template-preset",
        value_name = "name",
        conflicts_with = "template"
    )]
    pub template_preset: Option<String>,
    /// The card's shapes, one block per shape (`template` in card seats or
    /// `preset`, `slots`, `epochs`, `delta-*`, `anchor-*`, `own-wallet`,
    /// `name`; blocks separated by an empty line), in place of the
    /// template and its table flags. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long, value_name = "file", conflicts_with_all = ["template", "template_preset", "slots", "preset", "epochs", "delta_blocks", "delta_seconds", "anchor_height", "anchor_time", "own_wallet"])]
    pub shapes: Option<PathBuf>,
    // The slots kept for later shapes: AT19 (spec §7 `create`), its text
    // `mr_codec::chain_text::ROOM_HELP`, in both forms of help.
    #[arg(long, value_name = "n", help = mr_codec::chain_text::ROOM_HELP)]
    pub room: Option<u16>,
    /// Make an addendum of the live base card given, its shapes from
    /// `--shapes` (required; spec §5d).
    #[arg(long = "addendum-to", value_name = "mr1", value_parser = crate::common::CardString { mr1_only: true, md1: false }, requires = "shapes", conflicts_with_all = ["supersedes", "root_record", "round", "template", "template_preset", "hot_child", "hot", "hot_on", "hot_record", "hot_key", "hot_parent_passphrase", "hot_parent_fp", "retire_child", "first_hot_child", "compromised", "accept_disproved_card", "bundle_card", "bundle_account", "horizon", "room"])]
    pub addendum_to: Option<String>,
    /// Make a successor of the live base card given: a carry-over
    /// successor without `--room`, a room successor with it (spec §5d).
    #[arg(long, value_name = "mr1", value_parser = crate::common::CardString { mr1_only: true, md1: false }, conflicts_with_all = ["round", "hot", "hot_on", "bundle_card", "bundle_account"])]
    pub supersedes: Option<String>,
    /// A seat the successor replaces, in card seats (repeatable; only with
    /// `--supersedes`).
    #[arg(
        long,
        value_name = "@i",
        requires = "supersedes",
        conflicts_with = "addendum_to"
    )]
    pub replace: Vec<String>,
    /// Keep a seat whose seed `--replace` takes off another seat, the seed
    /// still being safe (`@i`, in card seats; repeatable; only with
    /// `--supersedes`).
    #[arg(
        long,
        value_name = "@i",
        requires = "supersedes",
        conflicts_with = "addendum_to"
    )]
    pub accept_kept_seed: Vec<String>,
    /// Another card of the chain: each addendum of the live base card and
    /// any retired card (repeatable; one card per value, a chunked card's
    /// strings in one value separated by spaces).
    #[arg(long = "card", value_name = "mr1", value_parser = crate::common::CardString { mr1_only: true, md1: false }, requires = "later_card")]
    pub card: Vec<String>,
    /// Attest that the live base card has no addendum (required when no
    /// `--card` is an addendum of it).
    #[arg(long, requires = "later_card")]
    pub no_other_addenda: bool,
    /// Attest that every retired card of the chain is given with `--card`
    /// (required when the live base card is a successor).
    #[arg(long, requires = "later_card")]
    pub no_other_retired_cards: bool,
    /// The flags a carry-over successor refuses, in command-line order
    /// (spec §5d *The shapes a room successor takes*: "the first such flag
    /// on the command line"), recorded by [`CreateArgs::record_order`].
    #[arg(skip)]
    pub shape_flag_order: Vec<String>,
    /// A root, typed at its prompt (fold I, spec §7 `create`): give `-` once
    /// per root; its words or ms1 string go on stdin, never an argument.
    #[arg(long, value_name = "-")]
    pub root: Vec<String>,
    // ST-RR-14 (spec §15), in both forms of help.
    #[arg(long, value_name = "file", conflicts_with_all = ["root", "supersedes"], help = mr_codec::chain_text::ROOT_RECORD_HELP)]
    pub root_record: Option<PathBuf>,
    /// Put the card's set id on every root plate's label (only with
    /// `--root -` or `--root-record`).
    #[arg(long)]
    pub root_label_set_id: bool,
    // AT24 (spec §5e *`--root-first-card`*), in both forms of help; without
    // `--root` the parser's missing-requirement text (deferred minor r1 M5).
    #[arg(long, requires = "root_source", help = mr_codec::chain_text::ROOT_FIRST_CARD_HELP)]
    pub root_first_card: bool,
    // W-14 stage 3, spec 3.3 (G5): the help text keeps its final period.
    #[arg(
        long,
        requires = "root_source",
        help = "Accept a co-signer's seat grown from a root (whoever holds that root's plate signs for the co-signer too)."
    )]
    pub accept_grown_cosigner: bool,
    // Spec §5e *Root-made seats: `--root-letters`* (W-14 stage 1):
    // repeatable, one value per flag, the bare list or `<n>:<letters>` (the
    // parser's two reasons for any other value); only on a later card (the
    // parser's missing-requirement text, deferred minor r1 M5).
    #[arg(long, value_name = "[N:]L,…", requires = "later_card", value_parser = mr_codec::chain_text::parse_root_letters, help = mr_codec::chain_text::ROOT_LETTERS_HELP)]
    pub root_letters: Vec<(Option<usize>, std::collections::BTreeSet<u8>)>,
    // Spec §5e *`--grown none`* (W-14 stage 1): `none` only (the parser's
    // reason for any other value); only on a later card, as `--root-letters`.
    #[arg(long, value_name = "none", requires = "later_card", value_parser = mr_codec::chain_text::parse_grown, help = mr_codec::chain_text::GROWN_HELP)]
    pub grown: Vec<mr_codec::chain_text::GrownValue>,
    /// Admit a delta that no slot uses (anchor-only epochs).
    #[arg(long)]
    pub epochs: bool,
    /// The height delta Δ in blocks (a preset's default: 52,560).
    #[arg(long, value_name = "N")]
    pub delta_blocks: Option<u32>,
    /// The time delta Δ in seconds.
    #[arg(long, value_name = "S")]
    pub delta_seconds: Option<u32>,
    /// The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`).
    #[arg(long, value_name = "H", value_parser = crate::common::parse_height)]
    pub height: Option<u32>,
    /// The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`).
    #[arg(long, value_name = "T", value_parser = crate::common::parse_time)]
    pub time: Option<u32>,
    #[command(flatten)]
    pub keys: KeyArgs,
    /// Every seat's key round (`<r>`), or one seat's (`@j=<r>`, typed
    /// numbering); default 0.
    #[arg(long, value_name = "r|@j=r")]
    pub round: Vec<String>,
    /// An existing card of the owner's on these origin paths, or a hot-child
    /// history card (a chunked card's strings in one value, separated by
    /// spaces); repeat for each card.
    #[arg(long, value_name = "mr1|md1", value_parser = crate::common::SiblingCard)]
    pub sibling: Vec<String>,
    /// The keys of the `--sibling` or `--bundle-card` before it (mk1 plates
    /// or records), for the collision test.
    #[arg(long, value_name = "keys", num_args = 1..)]
    pub sibling_keys: Vec<String>,
    /// Attest that no other card of yours is on these origin paths.
    #[arg(long)]
    pub no_other_cards_on_these_paths: bool,
    /// The minimum lead, in days (default 30; 0 admitted).
    #[arg(long, value_name = "L", value_parser = parse_days, default_value = mr_codec::current::DEFAULT_MIN_LEAD_DAYS)]
    pub min_lead: u32,
    /// Accept a deadline already past or closer than --min-lead.
    #[arg(long)]
    pub accept_deadline: bool,
    /// Accept a delta below 16,384 blocks or 9,830,400 s.
    #[arg(long)]
    pub small_delta: bool,
    /// Take key plates that name another wallet than the one the keys make.
    #[arg(long)]
    pub accept_tie_mismatch: bool,
    /// Accept a tip whose height and time disagree with this release's
    /// anchor by more than 180 days.
    #[arg(long)]
    pub accept_tip: bool,
    /// The slot table as a rows file: one row per line, one operation per
    /// unit in `mr units` order. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long, value_name = "file", conflicts_with = "preset")]
    pub slots: Option<PathBuf>,
    /// The slot table as a preset: none or classic.
    #[arg(long, value_name = "none|classic")]
    pub preset: Option<String>,
    /// The height anchor (a height delta with no template height after()).
    #[arg(long, value_name = "A")]
    pub anchor_height: Option<u32>,
    /// The time anchor (a time delta with no template time after()).
    #[arg(long, value_name = "A")]
    pub anchor_time: Option<u32>,
    /// One seed letter per stored seat, comma-separated (e.g. A,C,F).
    #[arg(long, value_name = "letters")]
    pub seat_map: Option<String>,
    /// One seat's letter from its seed's first word (`@j=<word>`, typed
    /// numbering).
    #[arg(long, value_name = "@j=word")]
    pub word1: Vec<String>,
    /// Admit a typed letter nothing confirms where a wrong one cannot be
    /// corrected at recovery: on a card without fingerprints, or at a seat
    /// the card declares `00000000` for and does not key (`@j`, typed
    /// numbering).
    #[arg(long, value_name = "@j")]
    pub accept_typed_letter: Vec<String>,
    /// Accept two seats of the template filled by one seed.
    #[arg(long)]
    pub same_seed: bool,
    /// Accept a lock-up slot (no path spends without a lock).
    #[arg(long)]
    pub lockup_slot: bool,
    /// Accept a lock-up window shorter than --min-lead.
    #[arg(long)]
    pub lockup_no_window: bool,
    /// Accept a row whose paths open in another order than at slot 0.
    #[arg(long)]
    pub reorder_slot: bool,
    /// Accept a row whose path opens 5 years or more after slot 0's.
    #[arg(long)]
    pub far_slot: bool,
    /// Accept an open own-wallet row (sets its open-consent bit).
    #[arg(long)]
    pub open_slot: bool,
    /// Accept a slot or time delta that ends before the tip plus the
    /// horizon.
    #[arg(long)]
    pub accept_set_end: bool,
    /// Accept an anchor before the tip or beyond the tip plus the horizon.
    #[arg(long)]
    pub accept_anchor: bool,
    /// Accept a path that opens in 2046 to 2140 by the earliest estimate.
    #[arg(long)]
    pub accept_late_unlock: bool,
    /// Mark rows as their own wallets (slots, comma-separated).
    #[arg(long, value_name = "s,…", value_delimiter = ',')]
    pub own_wallet: Vec<usize>,
    /// Run the reorder and lock-up window tests to each row's last valid
    /// epoch, not two horizons past the tip.
    #[arg(long)]
    pub check_all_epochs: bool,
    /// A participant: `<name>=creator|heir|cosigner|executor:<seeds>`,
    /// `<name>=creator`, `<name>=executor` or `<name>=helper`; one per
    /// participant and role.
    #[arg(long, value_name = "name=role:seeds")]
    pub role: Vec<String>,
    /// An heir role's card mode, one per name:
    /// `<name>=sealed|executor:<helper>|open` (default `sealed`: the card
    /// and the kit's mk1 plates in a tamper-evident bag in the kit).
    #[arg(long, value_name = "name=sealed|executor:helper|open")]
    pub heir_card: Vec<String>,
    #[command(flatten)]
    pub seeds: SeedArgs,
    /// A seed's BIP-39 passphrase, asked on stdin, twice (echo off on a terminal): give
    /// `<n>=-` (`<n>` its input position) or `<letter>=-` (a letter one given seed has),
    /// never the passphrase itself
    #[arg(long, value_name = "n>=<-", allow_hyphen_values = true)]
    pub passphrase: Vec<String>,
    /// Take every passphrase of this command exactly as typed, a space at its start or
    /// end included (without this, such a passphrase is refused)
    #[arg(long)]
    pub passphrase_exact: bool,
    /// Accept 12-word seed n.
    #[arg(long, value_name = "n")]
    pub accept_12_word: Vec<usize>,
    /// Leave out the Fingerprints TLV.
    #[arg(long)]
    pub no_fingerprints: bool,
    /// The heir's default scan horizon in years (11 … 63; 10 is the default,
    /// written by omitting the field).
    #[arg(long, value_name = "years")]
    pub horizon: Option<u32>,
    /// The minimum sensible deposit to print, in sat.
    #[arg(long, value_name = "sats")]
    pub min_deposit: Option<u64>,
    /// A bundle card (mr1 or md1): the list names it, and it is a sibling
    /// too; repeat for each.
    #[arg(long, value_name = "mr1|md1", value_parser = crate::common::SiblingCard)]
    pub bundle_card: Vec<String>,
    /// A bundle account `<seed>:<purpose>:<n>` (a letter or `held`).
    #[arg(long, value_name = "seed:purpose:n")]
    pub bundle_account: Vec<String>,
    /// Derive the hot child from the seed with this letter: `<letter>:<12|24>`.
    #[arg(long, value_name = "letter:12|24")]
    pub hot_child: Option<String>,
    /// The hot seat (`@j`, typed numbering): the hot child fills it.
    #[arg(long, value_name = "@j", requires = "hot_child")]
    pub hot: Option<String>,
    /// Share the hot device with a given card (its set id or 32-bit
    /// prefix); without `--hot`, name that card's cheap hot wallet on this
    /// card (the sharing form).
    #[arg(long, value_name = "set-id", requires = "hot_child")]
    pub hot_on: Vec<String>,
    /// The hot child's public record in place of its parent seed:
    /// `<letter>/<12|24>/<i>=<child>`, the child's letter A … P or its word 1 (repeat for each
    /// child tried and not used; the highest index at `--hot-child`'s
    /// length is the hot child).
    #[arg(
        long,
        value_name = "letter/12|24/i=child",
        requires_all = ["hot_child", "hot_key", "hot_parent_passphrase"],
        value_parser = parse_hot_record
    )]
    pub hot_record: Vec<String>,
    /// The hot child's `[fingerprint/path]xpub` records, one per path: its
    /// BIP 86, 84, 49 and 44 accounts and the hot seat's path.
    #[arg(long, value_name = "record", num_args = 1.., requires = "hot_record", value_parser = parse_hot_key)]
    pub hot_key: Vec<String>,
    /// Whether seed L had a passphrase when the hot child was made.
    #[arg(long, value_name = "yes|no", requires = "hot_record", value_parser = ["yes", "no"])]
    pub hot_parent_passphrase: Option<String>,
    /// Seed L's master fingerprint, with the passphrase the child was made
    /// with, as its signer shows it (eight hex digits).
    #[arg(long, value_name = "fp", requires = "hot_record", value_parser = parse_hot_parent_fp)]
    pub hot_parent_fp: Option<String>,
    /// A retired child of the parent: `<letter>/<12|24>/<i>`.
    #[arg(long, value_name = "letter/12|24/i")]
    pub retire_child: Vec<String>,
    /// Attest that this is the parent's first hot child.
    #[arg(long, value_name = "letter")]
    pub first_hot_child: Vec<String>,
    /// Declare a given card compromised (its set id or 32-bit prefix).
    #[arg(long, value_name = "set-id")]
    pub compromised: Vec<String>,
    /// Accept, beside `--first-hot-child`, a given card whose child entry
    /// the parent does not derive (its set id or 32-bit prefix).
    #[arg(long, value_name = "set-id")]
    pub accept_disproved_card: Vec<String>,
    /// Accept one seed on both a short single-key path and a quorum path,
    /// even in different shapes. This check covers this card only.
    /// Compare the other live cards separately.
    #[arg(long)]
    pub hot_cold_seed: bool,
    /// Admit an heir role listing `hot` whose slot-0 spend-today test fires
    /// only with the hot seat.
    #[arg(long)]
    pub heir_holds_hot_path: bool,
    /// The given cards in command-line order: (`--bundle-card`?, index in
    /// its flag's list). Filled by [`CreateArgs::record_order`].
    #[arg(skip)]
    pub card_order: Vec<(bool, usize)>,
    /// For each `--sibling-keys` value, the index in `card_order` of the
    /// card flag before it (`None`: before any card flag).
    #[arg(skip)]
    pub key_owner: Vec<Option<usize>>,
}

impl crate::create::CreateArgs {
    /// B1-2: moves every field into a `CreateRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> CreateRequest {
        let crate::create::CreateArgs {
            template,
            template_preset,
            shapes,
            room,
            addendum_to,
            supersedes,
            replace,
            accept_kept_seed,
            card,
            no_other_addenda,
            no_other_retired_cards,
            shape_flag_order,
            root,
            root_record,
            root_label_set_id,
            root_first_card,
            accept_grown_cosigner,
            root_letters,
            grown,
            epochs,
            delta_blocks,
            delta_seconds,
            height,
            time,
            keys,
            round,
            sibling,
            sibling_keys,
            no_other_cards_on_these_paths,
            min_lead,
            accept_deadline,
            small_delta,
            accept_tie_mismatch,
            accept_tip,
            slots,
            preset,
            anchor_height,
            anchor_time,
            seat_map,
            word1,
            accept_typed_letter,
            same_seed,
            lockup_slot,
            lockup_no_window,
            reorder_slot,
            far_slot,
            open_slot,
            accept_set_end,
            accept_anchor,
            accept_late_unlock,
            own_wallet,
            check_all_epochs,
            role,
            heir_card,
            seeds,
            passphrase,
            passphrase_exact,
            accept_12_word,
            no_fingerprints,
            horizon,
            min_deposit,
            bundle_card,
            bundle_account,
            hot_child,
            hot,
            hot_on,
            hot_record,
            hot_key,
            hot_parent_passphrase,
            hot_parent_fp,
            retire_child,
            first_hot_child,
            compromised,
            accept_disproved_card,
            hot_cold_seed,
            heir_holds_hot_path,
            card_order,
            key_owner,
        } = self;
        CreateRequest {
            template: take(template),
            template_preset: take(template_preset),
            shapes: take(shapes),
            room: take(room),
            addendum_to: take(addendum_to),
            supersedes: take(supersedes),
            replace: take(replace),
            accept_kept_seed: take(accept_kept_seed),
            card: take(card),
            no_other_addenda: take(no_other_addenda),
            no_other_retired_cards: take(no_other_retired_cards),
            shape_flag_order: take(shape_flag_order),
            root: take(root),
            root_record: take(root_record),
            root_label_set_id: take(root_label_set_id),
            root_first_card: take(root_first_card),
            accept_grown_cosigner: take(accept_grown_cosigner),
            root_letters: take(root_letters),
            grown: take(grown),
            epochs: take(epochs),
            delta_blocks: take(delta_blocks),
            delta_seconds: take(delta_seconds),
            height: take(height),
            time: take(time),
            keys: keys.take_request(),
            round: take(round),
            sibling: take(sibling),
            sibling_keys: take(sibling_keys),
            no_other_cards_on_these_paths: take(no_other_cards_on_these_paths),
            min_lead: take(min_lead),
            accept_deadline: take(accept_deadline),
            small_delta: take(small_delta),
            accept_tie_mismatch: take(accept_tie_mismatch),
            accept_tip: take(accept_tip),
            slots: take(slots),
            preset: take(preset),
            anchor_height: take(anchor_height),
            anchor_time: take(anchor_time),
            seat_map: take(seat_map),
            word1: take(word1),
            accept_typed_letter: take(accept_typed_letter),
            same_seed: take(same_seed),
            lockup_slot: take(lockup_slot),
            lockup_no_window: take(lockup_no_window),
            reorder_slot: take(reorder_slot),
            far_slot: take(far_slot),
            open_slot: take(open_slot),
            accept_set_end: take(accept_set_end),
            accept_anchor: take(accept_anchor),
            accept_late_unlock: take(accept_late_unlock),
            own_wallet: take(own_wallet),
            check_all_epochs: take(check_all_epochs),
            role: take(role),
            heir_card: take(heir_card),
            seeds: seeds.take_request(),
            passphrase: take(passphrase),
            refuse_edge_passphrase: !take(passphrase_exact),
            accept_12_word: take(accept_12_word),
            no_fingerprints: take(no_fingerprints),
            horizon: take(horizon),
            min_deposit: take(min_deposit),
            bundle_card: take(bundle_card),
            bundle_account: take(bundle_account),
            hot_child: take(hot_child),
            hot: take(hot),
            hot_on: take(hot_on),
            hot_record: take(hot_record),
            hot_key: take(hot_key),
            hot_parent_passphrase: take(hot_parent_passphrase),
            hot_parent_fp: take(hot_parent_fp),
            retire_child: take(retire_child),
            first_hot_child: take(first_hot_child),
            compromised: take(compromised),
            accept_disproved_card: take(accept_disproved_card),
            hot_cold_seed: take(hot_cold_seed),
            heir_holds_hot_path: take(heir_holds_hot_path),
            card_order: take(card_order),
            key_owner: take(key_owner),
        }
    }
}

/// Runs `mr create` on its parsed flags (design/SPEC_mr_codec_api.md section 4.3).
pub fn run_args(a: &mut CreateArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    let seeds_given = !a.seeds.seeds.is_empty();
    crate::common::ask_passphrases(&mut a.passphrase, seeds_given, true, a.passphrase_exact)?;
    let o = mr_codec::api::create(
        a.take_request(),
        network,
        &mut crate::terminal::TerminalIo::default(),
    );
    *r = o.report;
    o.result.map(|(code, _)| code)
}

impl CreateArgs {
    /// Records the order of the card flags and `--sibling-keys` values
    /// (spec §7 `create`: `--sibling <card> [--sibling-keys …]`).
    pub fn record_order(&mut self, m: &clap::ArgMatches) {
        (self.card_order, self.key_owner) = card_order(m);
        self.shape_flag_order = shape_flag_order(m);
    }
}

/// The ids of [`CARRY_OVER_FLAGS`] given on the command line, in
/// command-line order (each by its first index). A default value has an
/// index too (`--epochs` is a `SetTrue` flag whose default `false` clap
/// indexes), so only a value typed on the command line counts.
pub(crate) fn shape_flag_order(m: &clap::ArgMatches) -> Vec<String> {
    let mut v: Vec<(usize, &str)> = CARRY_OVER_FLAGS
        .iter()
        .filter(|(id, _)| m.value_source(id) == Some(clap::parser::ValueSource::CommandLine))
        .filter_map(|(id, _)| m.index_of(id).map(|i| (i, *id)))
        .collect();
    v.sort_unstable();
    v.into_iter().map(|(_, id)| id.to_owned()).collect()
}

/// A `--hot-record` value's syntax (spec §5c (a), §9 Q43): a usage error
/// when malformed; the reason quotes no part of it (its word is the
/// child's word 1).
pub(crate) fn parse_hot_record(s: &str) -> Result<String, String> {
    mr_codec::hotrecord::split_value(s, true).map(|_| s.to_owned())
}

/// A `--hot-key` value: one `[fingerprint/path]xpub` record (spec §5c (a)),
/// else a usage error; a record whose xpub is not at the path it names is
/// check (d)'s refusal (exit 1).
pub(crate) fn parse_hot_key(s: &str) -> Result<String, String> {
    const HEAD: &str = "not a `[fingerprint/path]xpub` record: ";
    match mr_codec::plates::parse_record(1, s.trim()) {
        Err(mr_codec::Error::KeyInput { reason, .. }) if reason.starts_with(HEAD) => Err(format!(
            "not one `[fingerprint/path]xpub` record ({})",
            &reason[HEAD.len()..]
        )),
        _ => Ok(s.to_owned()),
    }
}

/// A `--hot-parent-fp` value: eight hex digits, either case (spec §5c,
/// spec PR 47), printed in lower case.
pub(crate) fn parse_hot_parent_fp(s: &str) -> Result<String, String> {
    mr_codec::hotrecord::parse_parent_fp(s).map(|f| f.to_string())
}

/// The order of the card flags (`--sibling`, `--bundle-card`) and, for
/// each `--sibling-keys` value, the card flag before it (spec §7 `create`,
/// `upgrade`: `--sibling <card> [--sibling-keys …]`).
pub(crate) fn card_order(m: &clap::ArgMatches) -> (Vec<(bool, usize)>, Vec<Option<usize>>) {
    {
        let idx =
            |id: &str| -> Vec<usize> { m.indices_of(id).map(|i| i.collect()).unwrap_or_default() };
        let mut cards: Vec<(usize, bool, usize)> = idx("sibling")
            .into_iter()
            .enumerate()
            .map(|(k, at)| (at, false, k))
            .chain(
                idx("bundle_card")
                    .into_iter()
                    .enumerate()
                    .map(|(k, at)| (at, true, k)),
            )
            .collect();
        cards.sort();
        let order = cards.iter().map(|(_, b, k)| (*b, *k)).collect();
        let owner = idx("sibling_keys")
            .into_iter()
            .map(|at| cards.iter().rposition(|(c, _, _)| *c < at))
            .collect();
        (order, owner)
    }
}

impl Drop for CreateArgs {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.passphrase.zeroize();
        self.word1.zeroize();
        self.hot_record.zeroize();
    }
}
