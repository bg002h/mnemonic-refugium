//! Public declarations and conditional facts for a prospective first card.
//!
//! A plan does not verify keys, admit a card or authorize creation. Identity,
//! missing-input distinctions and fact meanings follow API specification 3.8
//! and `design/SPEC_w14_stage2_plan_analysis.md`.
use super::typed::{Opens, Who};

/// Opaque caller identity; equality has meaning only within its namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlanId(pub u64);

/// Unentered is different from an explicitly empty, independent or default choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanInput<T> {
    /// Required declaration has not been entered; no default is implied.
    Unentered,
    /// Explicit caller choice, including permitted empty or pending values.
    Declared(T),
}

/// Every value is conditional on the public plan; no variant admits a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanFact<T> {
    /// Exact conditional result; an empty value is a real result.
    KnownUnderPlan(T),
    /// Required declarations are missing; issues are nonempty.
    Incomplete(Vec<PlanIssue>),
    /// Entered data contradicts the structural domain; issues are nonempty.
    Invalid(Vec<PlanIssue>),
    /// Unsupported context/dependency or exhausted analysis; issues are nonempty.
    Unavailable(Vec<PlanIssue>),
}

/// Requested card lifecycle; only FirstCard is supported by this analyzer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanContext {
    /// Supported prospective first card.
    FirstCard,
    /// Unsupported addendum context.
    Addendum,
    /// Unsupported successor context.
    Successor,
    /// Unsupported upgrade context.
    Upgrade,
}

/// Caller-identified immutable public text, already resolved without file access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanText {
    /// Source identity; reuse requires identical content.
    pub id: PlanId,
    /// Resolved public content, preserved byte-for-byte in the request basis.
    pub text: String,
}

/// Caller-identified chain-tip snapshot in block-height and Unix-time units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanTip {
    /// Identity of this caller-provided tip snapshot.
    pub id: PlanId,
    /// Observed block height.
    pub height: u32,
    /// Observed median time past, in Unix seconds.
    pub median_time: u32,
}

/// No keys, seed words, paths to files, admitted cards, trees or Io.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRequest {
    /// Caller identity for this request, including zero.
    pub id: PlanId,
    /// Explicit lifecycle selection; never inferred from other declarations.
    pub context: PlanInput<PlanContext>,
    /// Explicit public chain-tip snapshot.
    pub tip: PlanInput<PlanTip>,
    /// Explicit layout, lead-time and tip-warning policy.
    pub policy: PlanInput<PlanPolicy>,
    /// One through eight ordered refuge declarations for a complete plan.
    pub refuges: Vec<PlanRefuge>,
    /// Stable IDs for exactly the effective typed seat bindings.
    pub seats: PlanInput<Vec<PlanSeat>>,
    /// Intended phrase groups, deduplicated only by their IDs.
    pub groups: PlanInput<Vec<PlanGroup>>,
    /// Unique person IDs and names.
    pub people: PlanInput<Vec<PlanPerson>>,
    /// Roles in declaration order; holdings are direct declarations.
    pub roles: PlanInput<Vec<PlanRole>>,
}

/// None selects create's default for room/horizon; lead is always explicit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanPolicy {
    /// Reserved slots; None selects 16, while Some(0) is explicit zero.
    pub room: Option<u16>,
    /// Omitted default is ten years; explicit values must be 11 through 63.
    pub horizon: Option<u32>,
    /// Explicit minimum lead, including zero, widened before unit conversion.
    pub min_lead_days: u32,
    /// Explicit consent for the existing overridable tip warnings.
    pub accept_tip: bool,
}

/// The ten supported catalogue templates, in existing preset order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanCatalogue {
    /// Owner/heir witness-script preset.
    OwnerHeir,
    /// Owner/heir Taproot preset.
    OwnerHeirTr,
    /// Two-of-three plus heir witness-script preset.
    TwoOfThreeHeir,
    /// Two-of-three plus heir Taproot preset.
    TwoOfThreeHeirTr,
    /// Three-of-five plus two heirs witness-script preset.
    ThreeOfFiveTwoHeirs,
    /// Three-of-five plus two heirs Taproot preset.
    ThreeOfFiveTwoHeirsTr,
}

/// Public placeholder script source, before keys are bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanTemplate {
    /// Expand the named existing preset, retaining catalogue defaults.
    Catalogue(PlanCatalogue),
    /// Parse resolved custom placeholder text without catalogue defaults.
    Custom(PlanText),
}

/// Explicit choice of slot-0-only, classic, or resolved custom rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanSlots {
    /// Implicit slot 0 only.
    None,
    /// Existing classic rows preset.
    Classic,
    /// Resolved immutable rows text for slots 1 onward.
    Rows(PlanText),
}

/// Absent blocks uses the catalogue default only for a catalogue template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanAxis {
    /// Block delta, with a catalogue-only default when absent.
    pub delta_blocks: Option<u32>,
    /// Time delta in seconds, without an implicit default.
    pub delta_seconds: Option<u32>,
    /// Height anchor when a block delta has no height after() lock.
    pub anchor_height: Option<u32>,
    /// Time anchor when a time delta has no time after() lock.
    pub anchor_time: Option<u32>,
    /// Allows an otherwise unused delta; does not select an epoch.
    pub epochs: bool,
}

/// One ordered shape and its public normalization declarations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRefuge {
    /// Stable refuge identity within this request.
    pub id: PlanId,
    /// Explicit optional name, preserved exactly and unique when present.
    pub name: PlanInput<Option<String>>,
    /// Catalogue or custom placeholder template.
    pub template: PlanInput<PlanTemplate>,
    /// Explicit rows selection; no implicit table default.
    pub slots: PlanInput<PlanSlots>,
    /// Explicit epoch-axis options and anchors.
    pub axis: PlanInput<PlanAxis>,
    /// Declared own-wallet rows; excludes implicit slot 0.
    pub own_wallet: PlanInput<Vec<usize>>,
}

/// Stable seat identity and its typed placeholder binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanSeat {
    /// Stable seat identity, independent of typed/stored position.
    pub id: PlanId,
    /// Placeholder number used in the input templates.
    pub typed: u8,
    /// Intended phrase-group ID bound to this seat.
    pub group: PlanInput<PlanId>,
}

/// Earlier is a declaration of source origin, not an admitted chain context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanOrigin {
    /// Source is declared current, even if its index is pending.
    Current,
    /// Source is declared earlier; no admitted history is imported.
    Earlier,
}

/// Whether a deterministic child index has been selected by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanIndex {
    /// Explicitly pending selection, compatible with conditional topology facts.
    Undetermined,
    /// Supplied index, checked against the network/type-specific window.
    Declared(u32),
}

/// Dependency kinds reserved for later stages and unavailable here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanDependency {
    /// General seat-grown children are outside this stage.
    SeatGrown,
    /// General grandchildren are outside this stage.
    Grandchild,
    /// Own-root extensions are outside this stage.
    OwnRoot,
}

/// Declared phrase provenance; no relationship or secret is verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanSeedOrigin {
    /// Declared independent phrase; this does not prove distinct entropy.
    Independent,
    /// Unseated creator root source with no letter.
    Root {
        /// Current or earlier source declaration, without importing admitted history.
        origin: PlanOrigin,
    },
    /// Root-made non-hot seat phrase, using existing 24-word derivation.
    RootChild {
        /// Declared Root group ID.
        root: PlanId,
        /// Current or earlier source declaration, without importing admitted history.
        origin: PlanOrigin,
        /// Declared child index or explicit pending selection.
        index: PlanIndex,
    },
    /// Held-hot child with one supported parent and one structural hot seat.
    HotChild {
        /// Independent or seated RootChild parent group ID.
        parent: PlanId,
        /// Current or earlier source declaration, without importing admitted history.
        origin: PlanOrigin,
        /// Hot derivation length, either 12 or 24 words.
        words: u8,
        /// Declared child index or explicit pending selection.
        index: PlanIndex,
    },
    /// Explicitly deferred dependency kind; never approximate its closure.
    Unsupported(PlanDependency),
}

/// None is a root's lack of seat letter or a hot child's pending letter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanGroup {
    /// Stable phrase-group identity; equal letters never merge different IDs.
    pub id: PlanId,
    /// Explicit letter, absent for roots or a hot child awaiting selection.
    pub letter: PlanInput<Option<char>>,
    /// Explicit independence or supported parent/root relationship.
    pub origin: PlanInput<PlanSeedOrigin>,
}

/// Stable person identity with an exact, unique role-name string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanPerson {
    /// Stable person identity within this request.
    pub id: PlanId,
    /// Nonempty role name without whitespace or comma, colon, hash or equals.
    pub name: String,
}

/// One role attributed to a declared person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanRoleKind {
    /// The sole creator role; its person has no other role.
    Creator,
    /// Heir with nonempty direct holdings.
    Heir,
    /// Cosigner with nonempty direct holdings.
    Cosigner,
    /// Executor; explicit empty holdings are allowed.
    Executor,
    /// Helper with no held groups.
    Helper,
}

/// A role in request order and its explicitly declared direct holdings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRole {
    /// Declared person ID.
    pub person: PlanId,
    /// Role attributed to that person.
    pub kind: PlanRoleKind,
    /// Explicit direct phrase-group holdings; roots are implicit creator sources.
    pub held_groups: PlanInput<Vec<PlanId>>,
}

/// Why an effective normalization value was selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanValueSource {
    /// Supplied explicitly, including permitted absence.
    Explicit,
    /// Existing create policy default.
    CreateDefault,
    /// Default applied because the template is a catalogue choice.
    CatalogueDefault,
}

/// An effective value together with its default or explicit provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanValue<T> {
    /// Effective value used by normalization.
    pub value: T,
    /// Explicit input or the particular default that supplied the value.
    pub source: PlanValueSource,
}

/// Total typed-to-stored seat binding, joined through a stable seat ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanMapping {
    /// Stable seat ID.
    pub id: PlanId,
    /// Input placeholder number.
    pub typed: u8,
    /// Effective card seat number; mappings are returned in this order.
    pub stored: u8,
}

/// No layout supplied by a caller can override these derived values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanLayout {
    /// Derived first-card base, always zero.
    pub base: u32,
    /// Effective reserved slots and their provenance.
    pub room: PlanValue<u16>,
    /// Sum of all shape slots and reserved room, at most 256.
    pub total_slots: u16,
    /// Effective horizon in years and its provenance.
    pub horizon: PlanValue<u32>,
    /// Explicit lead policy from the request.
    pub min_lead_days: u32,
    /// Checked widened lead in blocks, using 144 per day.
    pub lead_blocks: i64,
    /// Checked widened lead in seconds, using 86400 per day.
    pub lead_seconds: i64,
}

/// Canonical public shape and slot metadata in request shape order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanNormalizedRefuge {
    /// Stable input refuge ID.
    pub id: PlanId,
    /// Zero-based shape index in request order.
    pub shape: usize,
    /// Validated optional name.
    pub name: Option<String>,
    /// Placeholder template in shape-local numbering; never a keyed descriptor.
    pub template: String,
    /// Stored seat for each shape-local placeholder.
    pub local_to_stored: Vec<u8>,
    /// Sum of preceding shapes’ slot counts.
    pub slot_base: u16,
    /// Shape slots including implicit slot 0, from 1 through 32.
    pub slot_count: u8,
    /// Canonical rows 1 onward; slot 0 is implicit and is not an own-wallet row.
    pub rows: Vec<String>,
    /// Effective optional block delta with explicit/catalogue provenance.
    pub delta_blocks: PlanValue<Option<u32>>,
    /// Effective optional time delta in seconds.
    pub delta_seconds: Option<u32>,
    /// Validated optional height anchor.
    pub anchor_height: Option<u32>,
    /// Validated optional time anchor.
    pub anchor_time: Option<u32>,
    /// Whether otherwise-unused deltas were explicitly allowed.
    pub epochs: bool,
    /// Validated row indices, ascending without duplicates.
    pub own_wallet: Vec<usize>,
}

/// Provisional first-receivable epoch selection without an invented fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanEpoch {
    /// Exact selected provisional first-receivable epoch.
    Selected(u64),
    /// No epoch qualifies; dependent paths are unavailable.
    NoQualifyingEpoch,
}

/// Validated tip and epoch selection for one normalized refuge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanTiming {
    /// Validated caller tip snapshot used for epoch selection.
    pub tip: PlanTip,
    /// Selected provisional epoch or the explicit absence of one.
    pub epoch: PlanEpoch,
    /// The existing codec's duration text; absent when the axis is absent.
    pub delta_blocks_duration: Option<String>,
    /// Existing codec duration text, absent without a time delta.
    pub delta_seconds_duration: Option<String>,
}

/// Raw conditions retain reached absolute locks as well as per-deposit waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanCondition {
    /// Absolute height lock, retained even when reached.
    Height {
        /// Absolute block-height lock.
        block: u32,
        /// Whether the caller tip has already reached this absolute lock.
        reached: bool,
    },
    /// Absolute time lock, retained even when reached.
    Time {
        /// Absolute Unix-time lock.
        seconds: u32,
        /// Whether the caller tip has already reached this absolute lock.
        reached: bool,
    },
    /// Per-deposit relative block wait.
    WaitBlocks(u32),
    /// Per-deposit relative wait in seconds.
    WaitSeconds(u32),
}

/// One exact collapsed slot-0 path at the selected epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanPath {
    /// One-based path number in current member_paths order.
    pub number: usize,
    /// Stable seat IDs in ascending stored-seat order.
    pub seats: Vec<PlanId>,
    /// Exact fewest signing seats, not a people or independent-entropy count.
    pub quorum: usize,
    /// RequiredWith carries stored seat numbers, as in actual typed reporting.
    pub who: Who,
    /// Raw absolute locks and per-deposit waits.
    pub conditions: Vec<PlanCondition>,
    /// Existing typed display projection of the path’s timing conditions.
    pub opens: Vec<Opens>,
}

/// One role-order attribution of a person to a seat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanHolder {
    /// Stable person ID.
    pub person: PlanId,
    /// Zero-based request role index; not a durable consent identity.
    pub role: usize,
}

/// Seat identity, bound phrase group, declared holders and path membership.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanSeatView {
    /// Stable seat ID.
    pub seat: PlanId,
    /// Effective stored seat number.
    pub stored: u8,
    /// Bound phrase-group ID, including the child for a hot seat.
    pub group: PlanId,
    /// Every matching person/role attribution in request role order.
    pub holders: Vec<PlanHolder>,
    /// One-based path numbers containing this seat.
    pub paths: Vec<usize>,
}

/// Exact spending relationship for one person and one path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanAloneCell {
    /// This person’s closed holdings satisfy the path.
    Alone,
    /// Fewest collaborators, lexicographically first in role-person order on ties.
    With(Vec<PlanId>),
    /// Exact negative after disjointness or an exhaustive impossibility proof.
    Never,
}

/// A person’s conditional spending facts in first-role person order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanAloneRow {
    /// Stable person ID.
    pub person: PlanId,
    /// True exactly when the closed holdings miss every refuge seat.
    pub signs_nothing: bool,
    /// One fact per path, or empty when signs_nothing; limits affect one cell.
    pub cells: Vec<PlanFact<PlanAloneCell>>,
}

/// Root-attributed letters, ordered within one declared root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRootLetters {
    /// Declared root group ID; root associations follow declaration order.
    pub root: PlanId,
    /// Root-attributed retained letters in ascending order.
    pub letters: Vec<char>,
}

/// One inclusion-minimal witness for a person satisfying a quorum-at-least-two path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanNeeds {
    /// One-based path number; rows are path-major then person-minor.
    pub path: usize,
    /// Exact fewest signing seats for the path, at least two.
    pub quorum: usize,
    /// Person whose closed seats satisfy the path.
    pub person: PlanId,
    /// Retained non-root-attributed seat groups in stored-seat order, once each.
    /// A hot witness names its child, even when its parent grants access.
    /// These are not necessarily directly held phrases or independent entropy.
    pub held_groups: Vec<PlanId>,
    /// Creator-only root attribution for retained witness seats.
    pub from_roots: Vec<PlanRootLetters>,
}

/// Conditional creator classification, distinct from quorum satisfaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanCreator {
    /// At least one held seat in this refuge; this does not imply alone quorum.
    Holds,
    /// A nonempty whole path is contained in root-augmented closed holdings.
    Regrow {
        /// First one-based path wholly contained in the creator’s closed seats.
        path: usize,
        /// Root/letter associations for that complete path.
        roots: Vec<PlanRootLetters>,
    },
    /// Exact absence of both a held seat and a qualifying full-path regrowth.
    NoHeldSeatOrRegrowPath,
}

/// Independently available facts for one refuge, even when other facts fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRefugeAnalysis {
    /// Input refuge ID; duplicate IDs retain index-qualified issues.
    pub id: PlanId,
    /// Canonical public shape metadata.
    pub normalized: PlanFact<PlanNormalizedRefuge>,
    /// Tip validation and provisional epoch selection.
    pub timing: PlanFact<PlanTiming>,
    /// Exact collapsed slot-0 paths, independent of person/group holdings.
    pub paths: PlanFact<Vec<PlanPath>>,
    /// Seat bindings and role-holder attributions.
    pub seats: PlanFact<Vec<PlanSeatView>>,
    /// Person spending rows, including independently unavailable cells.
    pub alone: PlanFact<Vec<PlanAloneRow>>,
    /// Inclusion-minimal retained witnesses for qualifying paths and people.
    pub needs: PlanFact<Vec<PlanNeeds>>,
    /// Holds, complete-path Regrow, or an exact negative classification.
    pub creator: PlanFact<PlanCreator>,
}

/// Independent declaration counts and the exact aggregate collapsed-path count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanCounts {
    /// Declared refuge count when list identities/names are valid.
    pub refuges: PlanFact<usize>,
    /// Total collapsed paths only when every refuge’s paths are known.
    pub paths: PlanFact<usize>,
    /// Unique declared people, independent of timing.
    pub people: PlanFact<usize>,
    /// Unique intended phrase groups, independent of provenance completeness.
    pub groups: PlanFact<usize>,
}

/// Diagnostics are for display; callers branch on code and fact variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanIssue {
    /// Stable issue category for caller branching.
    pub code: PlanIssueCode,
    /// Refuge ID when unambiguously attributable.
    pub refuge: Option<PlanId>,
    /// Dot-separated request field path; indices are stored separately.
    pub field: String,
    /// Zero-based input-list index where needed to locate the declaration.
    pub input_index: Option<usize>,
    /// Source snapshot ID for a text diagnostic.
    pub source: Option<PlanId>,
    /// One-based source line for a text diagnostic.
    pub line: Option<usize>,
    /// Human-readable diagnostic, never a machine predicate or consent basis.
    pub detail: String,
}

/// Machine-readable category of a blocking declaration or analysis issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanIssueCode {
    /// Required declaration is unentered.
    Missing,
    /// Declared lifecycle is not a supported first card.
    UnsupportedContext,
    /// A list reuses an identity.
    DuplicateId,
    /// A unique-name list repeats a name.
    DuplicateName,
    /// Template parsing, typing or structural admission failed.
    InvalidTemplate,
    /// Seat numbering or the required binding is invalid.
    InvalidMapping,
    /// Rows fail grammar, table or member checks.
    InvalidRows,
    /// Delta, anchor or epoch-axis declaration is invalid.
    InvalidAxis,
    /// Layout, horizon or lead policy is invalid.
    InvalidPolicy,
    /// Tip validation refuses the explicit snapshot.
    InvalidTip,
    /// People, roles or their references are invalid.
    InvalidPeople,
    /// Phrase identities, letters, holdings or references are invalid.
    InvalidGroups,
    /// Root provenance, masks or child restrictions conflict.
    InvalidRoot,
    /// Hot provenance, uniqueness or structural seat restrictions conflict.
    InvalidHot,
    /// A declared dependency kind belongs to a later stage.
    UnsupportedDependency,
    /// No provisional first-receivable epoch qualifies.
    NoQualifyingEpoch,
    /// Exact collapsed-path enumeration reached its bound.
    CollapsedPathLimit,
    /// An exact quorum/counting answer could not be established.
    CountingUnavailable,
    /// The bounded collaborator search cannot yet prove an exact answer.
    CollaboratorLimit,
    /// A private normalization or analysis invariant failed.
    InternalInvariant,
}

/// Upper bound per person/path collaborator search, not a false-negative result.
pub const PLAN_COLLABORATOR_STEPS: u32 = 65_536;

/// Conditional public-plan facts with the exact request and network comparison basis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanAnalysis {
    /// Exact public input snapshot, including unentered/default distinctions.
    pub basis: PlanRequest,
    /// Exact explicit network argument; there is no default.
    pub network: super::Network,
    /// Validated lifecycle context.
    pub context: PlanFact<PlanContext>,
    /// Validated caller tip and policy outcome.
    pub tip: PlanFact<PlanTip>,
    /// Derived aggregate first-card layout.
    pub layout: PlanFact<PlanLayout>,
    /// Complete typed-to-stored seat bindings in stored-seat order.
    pub mappings: PlanFact<Vec<PlanMapping>>,
    /// Independently computed declaration/path counts.
    pub counts: PlanCounts,
    /// One entry per input refuge, preserving order and failed entries.
    pub refuges: Vec<PlanRefugeAnalysis>,
    /// Non-blocking tip notes, with current codec wording and order.
    pub notes: Vec<String>,
}
