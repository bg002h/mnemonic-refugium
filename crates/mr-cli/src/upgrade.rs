//! `mr upgrade <md1 card> … --role … (--sibling … |
//! --no-other-cards-on-these-paths) [--witness-md1 <keyed md1> |
//! --witness-descriptor <desc> | --funded-address <addr> --index I
//! [--change]]` (spec §7 `upgrade`): issue an `mr1` card whose member
//! (0, 0) is an existing md1 wallet.
//!
//! The flags are `create`'s, less the template, `--scheme`,
//! `--round` and `--min-deposit`, plus the md1 card and its witness; the
//! run is `create`'s over the md1's descriptor in its stored numbering
//! ([`crate::create::run_upgrade`]; errata E48). Every `@i` a flag names
//! (`--keys @i=`, `--word1 @i=`, `--accept-typed-letter @i`, `--hot @i`)
//! is the md1 card's own.

use std::path::PathBuf;

use clap::Args;
use mr_codec::Network;

use crate::common::{Failure, Report};
use crate::create::CreateArgs;
use crate::create::uprun::UpgradeRaw;
use crate::handout::parse_days;
use crate::seat::{KeyArgs, SeedArgs};

/// `upgrade`'s arguments (spec §7 `upgrade`). **Secret**: `--seeds`,
/// `--passphrase` and `--word1` carry seed material, so this has no `Clone`
/// and no derived `Debug`, and the passphrases and words are scrubbed on
/// drop (the seeds by [`SeedArgs`]).
#[derive(Args, Default)]
// `--keys` is bound here, not optionally as in the read verbs' shared help
// (errata E52 R2-8, journey J1 N4).
#[command(mut_arg("keys", |a| a.help("Keys, each bound `@i=`, in the md1 card's numbering (`--keys @0=KEY @1=KEY …`): mk1 plates (in groups or not, as `mk encode` prints them; a chunked plate's strings in one value, separated by spaces, or as values one after another) or `[fingerprint/path]xpub` records")))]
pub struct UpgradeArgs {
    /// The md1 card: its string, or each string of its chunk set.
    #[arg(required = true, num_args = 1.., value_name = "md1 card", value_parser = crate::common::Md1String)]
    pub md1: Vec<String>,
    // The slots kept for later shapes: AT19 (spec §7 `create`), its text
    // `mr_codec::chain_text::ROOM_HELP`, in both forms of help.
    #[arg(long, value_name = "n", help = mr_codec::chain_text::ROOM_HELP)]
    pub room: Option<u16>,
    /// Admit a delta that no slot uses (anchor-only epochs).
    #[arg(long)]
    pub epochs: bool,
    /// The height delta Δ in blocks.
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
    /// An existing card of the owner's on these origin paths, or a hot-child
    /// history card (a chunked card's strings in one value, separated by
    /// spaces); repeat for each card. The md1 being upgraded is not its own
    /// sibling.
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
    /// The seating witness: a keyed md1 card of the wallet (a chunked
    /// card's strings in one value, separated by spaces).
    #[arg(long, value_name = "keyed md1", value_parser = crate::common::Md1String, conflicts_with_all = ["witness_descriptor", "funded_address"])]
    pub witness_md1: Option<String>,
    /// The seating witness: the wallet's descriptor (either chain of a
    /// split-chain pair, or the `<0;1>` pair).
    #[arg(long, value_name = "desc", value_parser = crate::common::parse_witness_descriptor, conflicts_with = "funded_address")]
    pub witness_descriptor: Option<String>,
    /// The seating witness: a funded address of the wallet, at `--index`.
    #[arg(long, value_name = "addr", value_parser = crate::common::parse_funded_address, requires = "index")]
    pub funded_address: Option<String>,
    /// The funded address's index.
    #[arg(long, value_name = "I", value_parser = crate::common::parse_index, requires = "funded_address", conflicts_with_all = ["witness_md1", "witness_descriptor"])]
    pub index: Option<u32>,
    /// The funded address is on the change chain (default: receive).
    #[arg(long, requires = "funded_address", conflicts_with_all = ["witness_md1", "witness_descriptor"])]
    pub change: bool,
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
    /// One seed letter per seat, comma-separated (e.g. A,C,F).
    #[arg(long, value_name = "letters")]
    pub seat_map: Option<String>,
    /// One seat's letter from its seed's first word (`@i=<word>`).
    #[arg(long, value_name = "@i=word")]
    pub word1: Vec<String>,
    /// Admit a typed letter nothing confirms where a wrong one cannot be
    /// corrected at recovery: on a card without fingerprints, or at a seat
    /// the card declares `00000000` for and does not key; or where no seed
    /// given checks the letters of two or more seats: if a letter is wrong
    /// or two are swapped there, a seat asks for the wrong person's seed at
    /// recovery (`@i`).
    #[arg(long, value_name = "@i")]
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
    /// participant and role (a shared letter's seeds as
    /// `<letter>#<fingerprint>`).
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
    /// Leave out the Fingerprints TLV (refused for an md1 card that has
    /// one, and for a wallet whose seeds share a letter).
    #[arg(long)]
    pub no_fingerprints: bool,
    /// The heir's default scan horizon in years (11 … 63; 10 is the default,
    /// written by omitting the field).
    #[arg(long, value_name = "years")]
    pub horizon: Option<u32>,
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
    /// The hot seat (`@i`): the hot child fills it.
    #[arg(long, value_name = "@i", requires = "hot_child")]
    pub hot: Option<String>,
    /// Share the hot device with a given card (its set id or 32-bit prefix).
    #[arg(long, value_name = "set-id", requires = "hot")]
    pub hot_on: Vec<String>,
    /// The hot child's public record in place of its parent seed:
    /// `<letter>/<12|24>/<i>=<child>`, the child's letter A … P or its word 1 (repeat for each
    /// child tried and not used).
    #[arg(
        long,
        value_name = "letter/12|24/i=child",
        requires_all = ["hot_child", "hot_key", "hot_parent_passphrase"],
        value_parser = crate::create::parse_hot_record
    )]
    pub hot_record: Vec<String>,
    /// The hot child's `[fingerprint/path]xpub` records, one per path.
    #[arg(long, value_name = "record", num_args = 1.., requires = "hot_record", value_parser = crate::create::parse_hot_key)]
    pub hot_key: Vec<String>,
    /// Whether seed L had a passphrase when the hot child was made.
    #[arg(long, value_name = "yes|no", requires = "hot_record", value_parser = ["yes", "no"])]
    pub hot_parent_passphrase: Option<String>,
    /// Seed L's master fingerprint, with the passphrase the child was made
    /// with, as its signer shows it (eight hex digits).
    #[arg(long, value_name = "fp", requires = "hot_record", value_parser = crate::create::parse_hot_parent_fp)]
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
    /// Admit an heir role listing `hot` whose spend-today test fires only
    /// with the hot seat.
    #[arg(long)]
    pub heir_holds_hot_path: bool,
    /// The given cards in command-line order (see
    /// [`CreateArgs::card_order`]).
    #[arg(skip)]
    pub card_order: Vec<(bool, usize)>,
    /// For each `--sibling-keys` value, the card flag before it.
    #[arg(skip)]
    pub key_owner: Vec<Option<usize>>,
}

impl UpgradeArgs {
    /// Records the order of the card flags and `--sibling-keys` values, as
    /// `create` does.
    pub fn record_order(&mut self, m: &clap::ArgMatches) {
        (self.card_order, self.key_owner) = crate::create::card_order(m);
    }

    /// `create`'s arguments and `upgrade`'s own, the secrets moved (never
    /// copied).
    fn split(&mut self) -> (CreateArgs, UpgradeRaw) {
        use std::mem::take;
        let a = CreateArgs {
            shapes: None,
            room: self.room,
            addendum_to: None,
            supersedes: None,
            replace: Vec::new(),
            accept_kept_seed: Vec::new(),
            card: Vec::new(),
            no_other_addenda: false,
            no_other_retired_cards: false,
            shape_flag_order: Vec::new(),
            root: Vec::new(),
            root_record: Default::default(),
            root_label_set_id: false,
            root_first_card: false,
            accept_grown_cosigner: false,
            root_letters: Vec::new(),
            grown: Vec::new(),
            epochs: self.epochs,
            delta_blocks: self.delta_blocks,
            delta_seconds: self.delta_seconds,
            height: self.height,
            time: self.time,
            keys: take(&mut self.keys),
            sibling: take(&mut self.sibling),
            sibling_keys: take(&mut self.sibling_keys),
            no_other_cards_on_these_paths: self.no_other_cards_on_these_paths,
            min_lead: self.min_lead,
            accept_deadline: self.accept_deadline,
            small_delta: self.small_delta,
            accept_tie_mismatch: self.accept_tie_mismatch,
            accept_tip: self.accept_tip,
            slots: take(&mut self.slots),
            preset: take(&mut self.preset),
            anchor_height: self.anchor_height,
            anchor_time: self.anchor_time,
            seat_map: take(&mut self.seat_map),
            word1: take(&mut self.word1),
            accept_typed_letter: take(&mut self.accept_typed_letter),
            same_seed: self.same_seed,
            lockup_slot: self.lockup_slot,
            lockup_no_window: self.lockup_no_window,
            reorder_slot: self.reorder_slot,
            far_slot: self.far_slot,
            open_slot: self.open_slot,
            accept_set_end: self.accept_set_end,
            accept_anchor: self.accept_anchor,
            accept_late_unlock: self.accept_late_unlock,
            own_wallet: take(&mut self.own_wallet),
            check_all_epochs: self.check_all_epochs,
            role: take(&mut self.role),
            heir_card: take(&mut self.heir_card),
            seeds: take(&mut self.seeds),
            passphrase: take(&mut self.passphrase),
            passphrase_exact: self.passphrase_exact,
            accept_12_word: take(&mut self.accept_12_word),
            no_fingerprints: self.no_fingerprints,
            horizon: self.horizon,
            bundle_card: take(&mut self.bundle_card),
            bundle_account: take(&mut self.bundle_account),
            hot_child: take(&mut self.hot_child),
            hot: take(&mut self.hot),
            hot_on: take(&mut self.hot_on),
            hot_record: take(&mut self.hot_record),
            hot_key: take(&mut self.hot_key),
            hot_parent_passphrase: take(&mut self.hot_parent_passphrase),
            hot_parent_fp: take(&mut self.hot_parent_fp),
            retire_child: take(&mut self.retire_child),
            first_hot_child: take(&mut self.first_hot_child),
            compromised: take(&mut self.compromised),
            accept_disproved_card: take(&mut self.accept_disproved_card),
            hot_cold_seed: self.hot_cold_seed,
            heir_holds_hot_path: self.heir_holds_hot_path,
            card_order: take(&mut self.card_order),
            key_owner: take(&mut self.key_owner),
            // `upgrade` has none of these: the md1 is the template, its
            // paths give the rounds, and it prints no minimum deposit.
            template: None,
            template_preset: None,
            round: Vec::new(),
            min_deposit: None,
        };
        let raw = UpgradeRaw {
            md1: take(&mut self.md1),
            witness_md1: take(&mut self.witness_md1),
            witness_descriptor: take(&mut self.witness_descriptor),
            funded_address: take(&mut self.funded_address),
            index: self.index,
            change: self.change,
        };
        (a, raw)
    }
}

impl Drop for UpgradeArgs {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.passphrase.zeroize();
        self.word1.zeroize();
        self.hot_record.zeroize();
    }
}

/// Runs `upgrade`.
pub fn run(a: &mut UpgradeArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    let (mut ca, raw) = a.split();
    let seeds_given = !ca.seeds.seeds.is_empty();
    crate::common::ask_passphrases(&mut ca.passphrase, seeds_given, false, ca.passphrase_exact)?;
    crate::create::run_upgrade(
        &ca.take_request(),
        &raw,
        network,
        r,
        &mut crate::terminal::TerminalIo::default(),
    )
}
