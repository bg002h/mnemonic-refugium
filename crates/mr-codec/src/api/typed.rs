//! Structured public facts from create reports (API specification section 3.7).
//! String fields preserve stdout text and order without its terminating newline.
//! Hidden seed notes contribute only their public placeholder.

/// A kit's role, as its header prints it (`kit <name> (<role>)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleKind {
    /// `creator`.
    Creator,
    /// `heir`.
    Heir,
    /// `cosigner`.
    Cosigner,
    /// `executor`; `letters` when its role lists letters (a co-signer's kit).
    Executor {
        /// The role lists letters.
        letters: bool,
    },
    /// `helper`.
    Helper,
}

/// An heir's card mode (spec §5c *Heir card modes*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardModeView {
    /// `sealed`: the card in the kit's bag.
    Sealed,
    /// `open`.
    Open,
    /// `executor:<name>`: the card in that kit.
    Executor(String),
}

/// One kit (one `--role` value; spec §5c *Kits by role*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitView {
    /// The role's name.
    pub name: String,
    /// The role.
    pub role: RoleKind,
    /// One engraved letter per plate in `Kit::ms1`, ascending, retaining
    /// equal letters for distinct plates. Use `Ms1Plate::letter()`
    /// converted to its letter character: a `HotChild` contributes its
    /// child's own letter, not its parent's. `lines` retains the full
    /// printed plate descriptions.
    pub ms1_plates: Vec<char>,
    /// The card seats whose mk1 plates the kit holds, ascending.
    pub mk1_plates: Vec<u8>,
    /// The roots whose plates the kit holds, by number, ascending.
    pub root_plates: Vec<usize>,
    /// The card mode of an heir kit; `None` for any other.
    pub card_mode: Option<CardModeView>,
    /// The kit block's lines after its header and before its
    /// `"  notes:"` line, each as `create` prints it (its leading spaces
    /// kept), in order.
    pub lines: Vec<String>,
    /// The plate lines that name this kit (the plate lines: the stdout
    /// lines after the last kit's notes, through the line
    /// `"if this set replaces another, keep the old set's extra plates …"`):
    /// each that begins `"kit <name>, "`, `"kit <name>: "` or
    /// `"for <name>'s kit: "`, or names it in `"(kit <name>)"` or
    /// `"(kits <names>: one plate each)"`, `<name>` as the plate lines
    /// write it (`"<name> (<role>)"` for a name of two or more roles),
    /// each as printed, in order.
    pub plate_lines: Vec<String>,
    /// The kit's stdout notes, with their leading spaces, in order;
    /// excludes the `"  notes:"` heading. A secret-channel note contributes
    /// its stdout placeholder here, not the secret-channel line.
    pub notes: Vec<String>,
    /// The refuges block of the notes, one per shape (spec §5c).
    pub refuges: Vec<RefugeView>,
}

/// One refuge (one shape) of the card, as the refuges block prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefugeView {
    /// The shape number k.
    pub shape: usize,
    /// The display id.
    pub display_id: String,
    /// Its `--shapes` block's `name`.
    pub name: Option<String>,
    /// E, the epoch the tables read.
    pub epoch: u64,
    /// The spending paths, numbered from 1.
    pub paths: Vec<PathView>,
    /// The @i table's rows, in its order.
    pub seats: Vec<SeatView>,
    /// The alone-spend table's rows, in its order.
    pub alone: Vec<AloneRow>,
    /// The `"needs <m> keys, yet <name> alone can spend it"` lines.
    pub needs: Vec<NeedsLine>,
    /// Whether, and how, the creator can spend it: the refuge's verdict,
    /// the same in every kit's `RefugeView` (W-REGROW's and W-LOUD's
    /// texts print on stderr and in the creator's kit notes only).
    pub creator: CreatorVerdict,
}

/// One spending path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathView {
    /// Its number j, from 1.
    pub number: usize,
    /// Its seats (card seats), ascending, each with its holders' names.
    pub seats: Vec<(u8, Vec<String>)>,
    /// m, the fewest of its seats that sign it.
    pub quorum: usize,
    /// The form its `<who>` takes.
    pub who: Who,
    /// When it opens: empty for "any time", else each lock it names, in
    /// `<when>`'s order.
    pub opens: Vec<Opens>,
}

/// The form of a path's `<who>` (spec §5c *The refuges in the kit
/// notes*; the role table's reading of its signing sets, errata E51
/// item 13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    /// One seat: `"@<i> (<holders>) alone"`.
    Alone,
    /// Every seat signs it: `"… together"`.
    Together,
    /// Every set of `quorum` of its seats signs it: `"<m> of …"`.
    AnyOf,
    /// The seats every signing set holds, with every set of `of` of the
    /// others: `"<required> with <r> of <others>"`.
    RequiredWith {
        /// The required seats, ascending.
        required: Vec<u8>,
        /// r.
        of: usize,
    },
    /// Any other path: `"…, at least <m> of them as its script
    /// requires (…)"`.
    AtLeast,
}

/// One part of a path's `<when>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opens {
    /// A height lock above the tip: its band (spec §6).
    Band {
        /// The block.
        block: u32,
        /// The early date, `YYYY-MM-DD` (or "after the year 9999").
        early: String,
        /// The late date.
        late: String,
    },
    /// A time lock above the tip's time: its date, `YYYY-MM-DD`.
    TimeLock(String),
    /// A relative lock: its words, as `"<N> after each deposit"` prints `<N>`.
    AfterEachDeposit(String),
}

/// One row of the @i table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatView {
    /// The card seat i.
    pub seat: u8,
    /// The (name, role) holding it; `None` for "(no role lists it)".
    pub holder: Option<(String, RoleKind)>,
    /// The seed column.
    pub seed: SeedForm,
    /// The fingerprint qualifier of the printed seed reference, when present.
    /// Taken from KitCard::seat_seed(seat).fingerprint; retain 00000000 when
    /// printed. This is a display qualifier, not evidence that a seed was verified.
    pub seed_fingerprint: Option<bitcoin::bip32::Fingerprint>,
    /// The spending paths that hold the seat, ascending.
    pub paths: Vec<usize>,
}

/// The @i table's seed column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeedForm {
    /// `"<L> (own)"`.
    Own(char),
    /// `"<L> (grown from root <n>, index <i>)"`, or with `index: None`
    /// `"<L> (grown from root <n> on an earlier card)"`.
    Root {
        /// The letter.
        letter: char,
        /// The root's number.
        root: usize,
        /// Its BIP-85 index, when this run grew it.
        index: Option<u32>,
    },
    /// `"hot (seed <P>'s hot child <len>/<i>)"`.
    Hot {
        /// The parent's letter.
        parent: char,
        /// The child's length in words.
        len: u8,
        /// The child's index.
        index: u32,
    },
}

/// One row of the alone-spend table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AloneRow {
    /// The name.
    pub person: String,
    /// One cell per spending path; empty when the row reads "signs nothing".
    pub cells: Vec<AloneCell>,
}

/// One alone-spend cell (its `<when>` is the path's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AloneCell {
    /// `"alone, <when>"`.
    Alone,
    /// `"with <names>, <when>"`.
    With(Vec<String>),
    /// "never".
    Never,
}

/// One "spending path `<j>` of refuge `<k>` needs `<m>` keys, yet `<name>` alone
/// can spend it: `<reason>`" line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeedsLine {
    /// j.
    pub path: usize,
    /// m.
    pub keys: usize,
    /// The name.
    pub person: String,
    /// The letters the reason names as held.
    pub held: Vec<char>,
    /// Per root, ascending, the letters the reason names as regrown from it.
    pub from_roots: Vec<(usize, Vec<char>)>,
}

/// The creator's verdict on a refuge (spec §5c *A refuge the creator
/// holds no seat of*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreatorVerdict {
    /// The creator holds a seat of it: neither text prints, on stderr or
    /// in any kit.
    Holds,
    /// W-REGROW: path `path` regrown, one `--letters` per root, roots ascending.
    Regrow {
        /// j, the lowest qualifying path.
        path: usize,
        /// (root n, root n's letters as `--letters` takes them).
        letters_per_root: Vec<(usize, String)>,
    },
    /// W-LOUD: the creator can never spend it; the run warns.
    Never,
}

/// A refusal the GUI tells apart (stages 3 and 5 add kinds).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FailureKind {
    /// A `--shapes` `name` refusal at this file line.
    ShapesLine {
        /// The file's line, from 1.
        line: usize,
        /// The block, from 0.
        block: usize,
    },
    /// The selected refusal for a path whose earliest estimated opening
    /// is on or after 2046-01-01; `--accept-late-unlock` can override it.
    LateUnlock {
        /// The zero-based shape number (0 for a one-shape card).
        shape: usize,
    },
    /// The selected refusal for a path whose earliest estimated opening
    /// is on or after 2141-01-01; no flag overrides it.
    Past2140 {
        /// The zero-based shape number (0 for a one-shape card).
        shape: usize,
    },
}

/// One row's hand-out needs, as the creator's kit note states them (API M0R
/// spec §6.1).
///
/// `needs` is what the line says: a hand-out from this row needs these
/// flags, by `create`'s own verdicts, up to `checked_to`. It is not a record
/// that anyone consented.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowNeeds {
    /// The shape k.
    pub shape: usize,
    /// The card has two or more shapes (the line begins `shape <k>: `).
    pub shape_tagged: bool,
    /// The slot.
    pub slot: usize,
    /// The flags the line names, in its order. That is the kit line's
    /// order, not the printed order of `HandOutRun::refusals`: compare the
    /// two as sets.
    pub needs: Vec<&'static str>,
    /// `Some`: the line has the clause "at … the order of paths changes",
    /// these its epochs; `None`: no such clause.
    pub reorder_later: Option<Vec<u64>>,
    /// c of ", checked to epoch \<c\>"; `None` when the cap did not stop the
    /// row.
    pub checked_to: Option<u64>,
    /// The line ends with the short-lock-up-window tail.
    pub window_may_refuse_later: bool,
    /// The kit-note line, as printed (before the kit's indent).
    pub line: String,
}

/// Which part of mr1 §7 *The closing checklist* an item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChecklistSource {
    /// The lines of the set not yet engraved (`guard::Unengraved`).
    UnengravedSet,
    /// A `--root` run's day-0 checks.
    RootCheck,
    /// A seed-language consent line.
    SeedLanguageConsent,
    /// The Jade 16-registration line.
    Jade16,
    /// The Coldcard first-match line.
    ColdcardFirstMatch,
    /// §7a's migrate-on-spend text (not on an epoch-less card).
    MigrateOnSpend,
    /// The hot device and parentage checks.
    HotCheck,
    /// The seat-check step.
    SeatCheckStep,
    /// A sealed or executor-mode heir's cardless-run line.
    HeirSeatLine,
    /// The signer-screen line, one per shape.
    SignerScreen,
    /// The destroy line of a `--root` run.
    DestroyRoot,
}

/// One item of the closing checklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistItem {
    /// Which part of the checklist it is.
    pub source: ChecklistSource,
    /// `Some(k)` for `SignerScreen`, else `None`.
    pub shape: Option<usize>,
    /// The printed line less its leading `"  - "`.
    pub text: String,
}
