# W-14 stage 3: root plates name letters; the card governs

Status: **draft for review r1.** Base: mnemonic-refugium `e329ab29`
(origin/master). `SPEC_refugium_mr1.md` stays normative; this document is
stage 3's delta to it, with errata E70-E77 (`SPEC_ERRATA_mr_v0_1.md`).
Gate: `scripts/w14s3-spec-gate.sh` (cites, printed commands, section 9's
rows against `mr` built at the base). Section 12 records the architect's
rulings on the author's STOPs (`design/agent-reports/architect-w14s3-spec-stops.md`).

Every line cite has the form `FILE@COMMIT:Lnnnn`; a cite followed by a
quoted text is checked by the gate (the text occurs in those lines). The
toolkit manual is `docs/manual/src/40-cli-reference/45-mr.md` at toolkit
`21241e0a` (this tree's `ci/toolkit-manual.rev`).

## 1. Problem, authority and scope

On master a root's words fix the letters it makes. `mr root --letters`
writes a mask into words 1-2; `mr child` grows only mask letters and
refuses any other (AT20, `crates/mr-cli/src/child.rs@e329ab29:L118-134`);
`create --root` refuses every card whose root-made seats differ from the
mask (T6, T11m, the disjoint-mask and `--seeds`-in-mask refusals,
`crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L347-482`); an empty
mask is refused (T4m, `crates/mr-codec/src/root.rs@e329ab29:L55-57` "if mask == 0 {").
W-14 makes the mask a **plan**: the plate names the letters its holder plans
to grow; the first card and its kit notes say which letters were grown
(C3, "the card governs").

**Authority, in order.**

1. The architect report `coordinator/agent-reports/architect-w14-stage3-mustdecides.md`
   (Q1-Q5, 2026-11-07) binds and overrides anything older. Its Q1 list
   "Stays in stage 3" plus its one "Added" item is this spec's whole scope.
2. The walk report `coordinator/agent-reports/walk-w14-stage3.md` (W1-W9)
   binds where the architect does not change it: W1 (`none` allowed, with a
   warning), W2 ("PLAN" in capitals), W3 (manual-only, deniability framing),
   W5 (a card letter not grown from this plate is information; only a
   `--letters` letter fails), W6.
3. The design note `design/DESIGN_w14_refugium_roles_seeds.md` (frozen at
   `97019092`) §2.6, §2.7, §3.3, §3.4, §4.4, §4.5, §4.6, for the texts the
   two reports name.
4. `SPEC_refugium_mr1.md` at `e329ab29` for everything this spec does not
   change.

**In scope** (the architect's list):

- S1. `mr root --letters none`; G14; T4m removed; T4 becomes the warning G10a.
- S2. The words 1-2 reading aid (C6) and the "Recovery without mr"
  sentence; G10a and G10b.
- S3. `mr child`: AT20 deleted; the default walk covers every card letter
  (C3), with the hint lines and the "not grown from this plate" line; the
  no-card usage refusal; the no-card heading addition; the MD12 (a) exit
  rule; AT27 becomes a failure with a new text; the `--letters` domain is
  B to P.
- S4. `create --root` on a first card: the expected set per root (MD11
  (a)); the mask checks become warnings, T11m's general text rewritten;
  the no-seat form stays a refusal with a new text; AT26 "has now made".
- S5. The root index line's three stage-3 entries, on first cards and (the
  entry without the root) on later cards.
- S6. Procedure pages: the first sitting (steps 2, 3, 7),
  when-create-refuses-a-root, restoring-from-the-root-plate,
  recovery-without-mr, rehearsing-the-root.
- S7. **Added:** G1's root form, with G5 and G6 in their `root <n>` forms.
- S8. `FailureKind` gains no variant and is marked `#[non_exhaustive]`
  (`crates/mr-codec/src/api/typed.rs@e329ab29:L254-256` "pub enum FailureKind {").

### 1a. Deferred to the own-root form (W4, W7, W8, W9)

Each item below is decided in the design note and built with the own-root
form (`create --root -` on a later card), a later stage; stage 3 changes
none of its master text.

| Deferred item | Where it goes |
|---|---|
| AT21's deletion (AT21 stays as printed) | own-root form; carried M3 of stage 1 (spec §11.1) goes with it |
| G21, G22, G23, G24, G27 | own-root form (note §4.8) |
| T25, AT23, AT24 rewrites; `--root-first-card`'s new meaning | own-root form (note §4.8) |
| `--root -` on `--addendum-to` and own-root `--supersedes` | own-root form |
| AT26b/AT87c `--root-letters` help, AT22's tail, AT29's own-root clause (carried M2) | own-root form |
| MD46 (d)'s later-card expected set; the entry "(index <i>, added on an earlier card: its date is in that card's notes)" | own-root form (note §4.5, §4.6) |
| §3.7's route sentence; the adding-a-person-addendum page; G27's sentence in the-root-plate-is-stolen | own-root form |
| M4, M5, M6, M8 | own-root form (M6 needs no stage-3 text: W-REGROW keys on seats, `crates/mr-codec/src/kits/refuges.rs@e329ab29:L741-748`) |
| CUT (RF L233 (2)): `--root-letters none` and `<n>:none`, the no-seat warning, the skipped T8 and rehearsal lines, "it has grown no letter yet", "has made no letter" | never built |
| G14's "later" clause | restored with the own-root form (E73) |
| AT26's tail "; it makes no other card" | dropped with the own-root form (section 12, STOP 5) |
| MD11 (a)'s "expected of the run's roots together" set (note §4.5) | not built in stage 3 (section 12, STOP 1); FOLLOWUPS `w14s3-spec-4` |

M7 is decided: AT25 is unchanged. M9 and M10 are confirmed as master
behaviour. The stage-1 carried Minor M1 ("a wrong root plate exits 2" at
rehearsing the root, AT28 and the successor's rehearsal line) is closed by
section 4.2's exit rule: a wrong plate now exits 1 under T23, which every
one of those texts' "if it fails" branch covers; no text is added.

## 2. Policy and terms

- **The plate names letters.** A root plate's words 1-2 hold its mask
  (spec §5c *The letter mask*). Stage 3 calls the mask's letters the
  letters the plate **names**: the letters its maker planned. A plate may
  name no letter (`mr root --letters none`). A plate whose letter is not A
  names no letter (G10a).
- **Root-made seat.** A non-hot seat of the card being made whose key is
  root n's child at the seat's own letter (walk 2b, all 15 letters B to P)
  is **made by root n**, whatever root n's plate names. `create` computes
  every root's 15 children. The root-made seats feed `root_made`
  (W-REGROW, the T8 and rehearsal letters, the restore line, AT28's
  letters, the index line, AT26).
- **Expected seat of root n** (MD11 (a), per root only; the note's
  "together" set is not built, section 12 STOP 1): a non-hot keyed seat whose letter root n's plate names, unless
  (a) a `cosigner` or `executor` role lists the letter, (b) no role lists
  the letter, or (c) a `--seeds` seed has the letter. Exclusions (a)-(c)
  are the seats the mask warnings (section 3.3) speak of; a seat warned
  about is never refused for the same fact. T20c/T20r check the expected
  seats only. A keyed seat whose letter no plate names and whose key no
  root's child is, is an independent seed, whoever lists it (CARD2's seat
  C, row `w14s3_gate_create_unnamed_creator_letter`).
- **Walked letters** (`mr child` with a card): the letters of every seat
  of the card but the hot seat and seats with letter A, together with the
  letters `--letters` names.
- **Matched letter**: some seat with that letter matches this root's child,
  and no seat with that letter is checked and fails (master's rule,
  `design/SPEC_refugium_mr1.md@e329ab29:L30313-30315` "seat with that letter matches and no seat with that letter is checked").
- **Lists.** "<list>" in a sentence is the "B and D" / "B, D and E" form
  (`crates/mr-cli/src/root.rs@e329ab29:L70` "pub fn mask_letters(mask: u16) -> String {");
  in a printed `--letters` value it is the "B,D" form.

## 3. Exact texts

Every text below is printed exactly; `<…>` are slots. "stderr" lines that
`mr` prints through `Failure` start "mr: ".

### 3.1 mr root

- **`--letters` help** (replaces `crates/mr-cli/src/root.rs@e329ab29:L48` "The letters the root makes (its mask), B to P, comma-separated."):
  "The letters this root's plate names: the letters you plan to grow from it, B to P, comma-separated, or `none` for a plate that names no letter (its first card and kit notes list every letter it grows)"
- **The `none` warning** (stderr, the run's first line, before the
  history-off line and the draw prompt; exit unchanged, 0):
  "warning: `--letters none`: this plate will name no letter, so the plate alone tells no one which letters it grows: without a card of this Refugium or its kit notes, `mr child` grows only the letters typed in `--letters`, and the plate's words 1–2 name nothing. Its first card must still grow at least one seat from it"
- **`none` with a letter** (usage, exit 2, before any other output):
  "mr: `--letters none` names no letter: give it alone"
- **G14** (stdout, replaces `crates/mr-cli/src/root.rs@e329ab29:L126` "this root makes letters {}"):
  - "this plate names letters <list>: the letters you PLAN to grow from it; its first card may grow any letter B … P from it, and that card and its kit notes list every letter it grows"
  - with `none`: "this plate names no letter: its first card may grow any letter B … P from it, and that card and its kit notes list every letter it grows"

### 3.2 mr child

- **First line** (stdout, replaces `crates/mr-cli/src/child.rs@e329ab29:L157` "this root makes letters {}"):
  "this plate names letters <list>" / "this plate names no letter" /
  "this plate is not letter A: it names no letters".
- **G10a** (stderr, a plate whose letter is not A; replaces T4,
  `crates/mr-codec/src/error.rs@e329ab29:L4727-4729` "root {root} has letter {letter}: a root is made with letter A"):
  "warning: root <n> has letter <L>: a root has letter A by convention, and only a letter-A plate's words 1–2 name letters; this plate names none"
  (`mr child` reads its plate as root 1, as master's T4 did.)
- **No-card heading addition** (stderr seed-print channel, its own line
  right after the "not checked against any card: …" heading; STOP 6 (d)):
  "this plate names only the letters planned when it was made; its first card may have grown others: bring a card of this Refugium, or give `--letters` from the kit notes"
- **No-card usage refusal** (exit 2; placed as section 4.2 says, STOP 6 (c)):
  "mr: this plate names no letter: give a card of this set (MR1_CARD), or `--letters` from the kit notes' index line, or `--letters B,C,D,E,F,G,H,I,J,K,L,M,N,O,P` to grow every letter and keep those a card names"
- **Not grown from this plate** (stdout, a walked letter `--letters` does
  not name that matches no seat; never changes the exit code):
  "letter <L>: not grown from this plate (an independent seed, or one grown from another parent): no words printed; if the card grew it from this plate, name it in `--letters`"
- **No fingerprint, default walk** (stdout, in section 4.2's per-letter block, a walked letter not named in `--letters` whose seats carry no fingerprint, in the default walk):
  "letter <L>: no fingerprint on this card: not checked, no words printed; name it in `--letters` to print its words unchecked"
- **Nothing to walk** (exit 1, a plain `Failure` on stderr; with a card, no
  `--letters`, the walked set empty):
  "mr: nothing to check: every seat of this card is letter A or the hot seat, and no root grows either: bring another card of this Refugium, or run without a card and give `--letters`"
- **AT27, a later card** (stdout, a failure; replaces
  `crates/mr-codec/src/chain_text.rs@e329ab29:L2135-2137` "letter {}: replaced on this card"):
  "letter <L> is on no seat of this card: a successor of this set replaced it, or no card of this set seated it; name in `--letters` only letters this card's seats have"
- **Hint lines** (stdout, with a card, after the per-letter lines; each
  only when its list is not empty; STOP 6 (a)):
  - "letters on this card grown from this plate but not named on it: <list>"
  - "letters named on this plate but on no seat of this card: <list> (planned and never seated, or seated on another card of this Refugium)"
- **`--letters` help** (drafted; replaces "The letters to print or check,
  comma-separated (default: every letter of the root's mask)"):
  "The letters to print or check, B to P, comma-separated (default: with a card, every letter of its seats but A and the hot seat's; without a card, the letters the plate names)"
- **Unchanged texts**: the per-seat lines, "letter <L>: matched", T17
  "letter <L> is on no seat of this card" (first card), "letter <L> (seat
  @<i>): not a child of this root as read: no words printed", the
  no-fingerprint heading, T23 and "nothing to check: this card carries no
  fingerprints" (`crates/mr-cli/src/child.rs@e329ab29:L259-276` "nothing to check: this card carries no fingerprints").

### 3.3 `create --root` (a first card, and the new root of a `--supersedes` run)

- **G10a** (stderr, per root whose letter is not A, as the root is read;
  replaces the T4 refusal): the text of section 3.2.
- **Mask warnings** (stderr, each one line; they replace the refusals of
  `crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L347-482`):
  - two roots: "warning: roots <n> and <m> both name letter <L>: the key match says whose child is seated"
  - T11m, general: "warning: root <n>'s plate names <L>, which no seat of this card takes: if a seat should hold root <n>'s child <L>, check `--seat-map` and the roles; otherwise the plate's list is out of date from here on, and this card and its kit notes list the letters root <n> grows"
  - co-signer seat: "warning: root <n>'s plate names <L>, which is co-signer <name>'s seat @<i>"
  - executor seat (drafted, the co-signer form's executor wording as master's T6 has it): "warning: root <n>'s plate names <L>, which is executor <name>'s seat @<i>"
  - no role: "warning: root <n>'s plate names <L>, which seat @<i> has, and no role lists it"
  - a `--seeds` seed: "warning: seed <s> has letter <L>, which root <n>'s plate names, and is not root <n>'s child <L>: the plate's list is stale from here on; the card governs"
- **The no-seat refusal** (exit 1, a plain `Failure`; replaces
  `crates/mr-codec/src/error.rs@e329ab29:L473-480` "no seat of this card is root {root}'s (it makes {list})"):
  "mr: no seat of this card is grown from root <n> (its plate names letters <list>): every root grows at least one seat on its first card. <the root-refusal tail>"
  - a plate naming no letter: "(its plate names no letter)" in place of the parenthesis.
  - the root-refusal tail is master's (`crates/mr-codec/src/error.rs@e329ab29:L381-388` "nothing is minted: keep this root's paper, destroy nothing").
- **G1** (stdout, per root-made seat that is not an expected seat of its
  root; right before "root <n> makes seats …", STOP 6 (b)):
  "seat @<i> (letter <L>): grown from root <n> at BIP-85 index <idx>"
- **G5** (overridable refusal, exit 1; a co-signer's seat made by root n;
  the override flag `--accept-grown-cosigner`, STOP 11, whose `create`
  help reads "Accept a co-signer's seat grown from a root (whoever holds
  that root's plate signs for the co-signer too)."):
  - "mr: seat @<i> (letter <L>) is co-signer <name>'s, and it is grown from root <n>: whoever holds root <n>'s plate signs for <name> too, so the quorum is weaker than it looks"
  - "why: a co-signer's seed should be their own"
  - "override: --accept-grown-cosigner"
  - with the override (stderr, exit 0): "warning: co-signer <name>'s seat @<i> is grown from root <n> (--accept-grown-cosigner): whoever holds root <n>'s plate signs for <name> too"
  - G11 (usage, exit 2, the override given and no co-signer's seat root-made): "mr: `--accept-grown-cosigner`: no co-signer's seat is grown in this run"; G11 is for `--root` runs only: without `--root` the flag is a parse error (the argument parser's missing-requirement text naming `--root`, exit 2, before any prompt), as `--root-first-card`.
- **G6** (stderr warning, exit 0; an executor's seat made by root n):
  "warning: executor <name>'s seat @<i> (letter <L>) is grown from root <n>: whoever holds root <n>'s plate can sign as the executor too"
- **G10b** (stderr warning, root runs only; once per letter-A seed that
  a `creator` role lists, never the hot seat; master's stdout letter-A
  line, `crates/mr-codec/src/error.rs@e329ab29:L616-620` "has letter A, like root {root}",
  still prints beside it; only a creator's kit labels the plate so; STOP 7): "warning: seed <n> (letter A) fills seat @<i>: letter A is the letter roots have by convention; its plate's label says \"seed A (your own seed, not a root)\""
- **AT26** (stdout; text unchanged, STOP 5; master
  `crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L849` "root {} has now made letters {}; it makes no other card"):
  "root <n> has now made letters <list>; it makes no other card", <list>
  the root's root-made letters (G1 seats included).
- **The has-no-key refusal's root tail** keeps its text
  (`crates/mr-codec/src/error.rs@e329ab29:L409-411` "for a seat whose letter `letter` root `root` makes"); its
  condition "a seat whose letter is in a mask" reads "a non-hot seat whose
  letter root n's plate names, unless (a), (b) or (c) of section 2
  excludes it": the expected-seat test without "keyed", since the seat has
  no key yet. When two plates name the letter, the tail names the
  lower-numbered root.

### 3.4 Kit notes: the root index line

Replaces `crates/mr-codec/src/error.rs@e329ab29:L666-677` "root {n} made letters {}"
(in the creator's kit notes):

- **With the root** (a first card; a `--supersedes` run's new root):
  "root <n>: its plate names letters <list>; it has grown letters <entries> (BIP-85 BIP-39 application, English, 24 words, from the root's words and root <n>'s passphrase, typed from memory, none if it has none; it is written in no kit)",
  or "its plate names no letter" in place of "its plate names letters <list>".
- **Entries**, comma-separated, ascending by letter, one per root-made letter:
  - "<L> (index <i>, named on the plate)": the plate names <L>
    (STOP 8);
  - "<L> (index <i>, added <date>)": the plate does not name <L> (a G1
    seat); <date> is this run's `--time` as a UTC date, YYYY-MM-DD.
- **Without the root** (an `--addendum-to` or `--supersedes` run given
  `--root-letters` and no `--root -`; one line per `--root-letters` value,
  root <n> from its `<n>:` and a bare list as root 1; right before the
  later-card line, STOP 6 (e)):
  "root <n>: it has grown letters <entries> (BIP-85 BIP-39 application, English, 24 words, from the root's words and root <n>'s passphrase, typed from memory, none if it has none; it is written in no kit)",
  each entry "<L> (index and date in the notes of the card that grew it)".
  A `--supersedes` run in the new-root form prints no such line for its
  `--root-letters` values (they name replaced roots); it prints its new
  root's line as above.
- The T8 line, the rehearsal line, the restore line and AT28 keep their
  texts; their `--letters` values are the root's root-made letters, which
  may now include letters the plate does not name and omit letters it
  names.

### 3.5 Procedure pages (`mr procedure …`, `crates/mr-codec/src/root_procedures.in`, the spec's §5c pages and the toolkit manual alike)

Section 11's items 18-22 give each page's old text and new text.

- **The first sitting, step 2**: "LETTERS the letters the root makes (step 1)" becomes
  "LETTERS the letters you PLAN to grow from the root (step 1), or `none` for a plate that names no letter: the plate names them, and the first card and its kit notes list the letters it grows".
- **Step 3**: "LETTERS as at step 2" becomes "LETTERS the letters step 1 plans for the root (yours and your heirs')"
  (it prints `mr child --network NET --letters LETTERS`). The CUT skip
  sentence is not added.
- **Step 7** (two roots): "it prints \"this root makes letters …\", which must be the letters the notes list for that root" becomes
  "it prints \"this plate names letters …\", which must be what the notes' line \"root N: its plate names letters …\" says for that root".
- **When create refuses a root**: section 11 item 19.
- **Restoring from the root plate** (more than one plate; the command it
  prints, `mr child --check --network NET --letters LETTERS MR1_CARD`, is
  unchanged): section 11 item 20; the "**If it exits 2**" paragraph is
  deleted.
- **Recovery without mr**: section 11 item 21 (step 3's index-line quote,
  the C6 reading aid).
- **Rehearsing the root**: no text change (item 22).

## 4. Behaviour

### 4.1 `mr root`

1. `--letters` takes B to P and `none`, comma-separated, case-insensitive
   (the flag's existing `ignore_case`, so `NONE` is `none`); A or any
   other value is master's parse error (exit 2), whose possible-values
   list gains `none` last: "[possible values: B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, none]".
2. `none` together with any letter: the usage refusal of 3.1, exit 2,
   before any output. `none,none` is `none` (as `B,B` is `B` today).
3. `none` alone: the warning of 3.1 first, then master's run unchanged
   (history-off line, draw prompt, checks, passphrase), with mask 0 in
   words 1-2 (word 1 is `abandon`, word 2 one of the first 8 words). T4m
   is gone from `root_from_draws` and `check_root`
   (`crates/mr-codec/src/root.rs@e329ab29:L185-197` "if mask_of(entropy) == 0 {"), and
   `Error::RootMaskEmpty` is deleted. Stdout's G14 line replaces the mask
   line; exit 0.

### 4.2 `mr child`

Order of a run: argument parsing (an A in `--letters` is a parse error,
exit 2, before the root prompt); the passphrase-argument refusal; the
card read and the chain checks; the root prompt; the root read (the
root-form and published-tail refusals unchanged); G10a if the plate's
letter is not A (the plate then names no letter); **with no card and no
`--letters`, a plate naming no letter meets the no-card usage refusal
here, before the passphrase prompt** (STOP 6 (c)); the
passphrase; the fingerprint line (stderr); all 15 children (walk 2b); the
first line (3.2); then:

**Without a card.** The letters are `--letters`, or, with none given,
the letters the plate names. The heading "not checked against any card:
…", the heading addition (3.2), then each letter's words (any letter B
to P). Exit 0.

**With a card.**

1. Per-seat lines, in seat order, for every seat whose letter is walked
   (section 2), master's three forms; the "its fingerprint is this root's
   child <M>" fact now reads all 15 children.
2. Per-letter lines, ascending, for each walked letter:

| The letter | `--letters` names it | default walk (no `--letters`) | `--letters` given, letter not named |
|---|---|---|---|
| matched | its words, or "letter <L>: matched" with `--check` | the same | nothing (STOP 2) |
| every seat fails | "letter <L> (seat @<i>): not a child of this root as read: no words printed" | "letter <L>: not grown from this plate (…)" | "letter <L>: not grown from this plate (…)" |
| one seat matches, another fails | the failure line | the failure line | the failure line (STOP 2) |
| no seat carries a fingerprint | its words under the "not checked against this card (no fingerprint) …" heading (no words with `--check`) | "letter <L>: no fingerprint on this card: not checked, no words printed; name it in `--letters` to print its words unchecked" | nothing (STOP 2) |
| on no seat (first card) | T17 "letter <L> is on no seat of this card" | — | — |
| on no seat (later card) | AT27's new text | — | — |
| only on the hot seat | the hot seat is checked as any seat whose letter `--letters` names (master's walk skips no seat): its per-seat line, then this table's row for its result; a hot child is no root's child, so with a fingerprint it is "every seat fails" (STOP 4) | — | — |

3. The hint lines (3.2), then master's refusals: "nothing to check: this
   card carries no fingerprints" (no fingerprint on the card, exit 1) and
   T23 (some walked seat fails and none matches, STOP 3; exit 1).
   The nothing-to-walk refusal (3.2; the walked set empty, exit 1) comes
   ahead of both of master's.
4. **Exit code** (MD12 (a), owner 2026-11-07): 0 when at least one walked
   letter matched, no letter matched one seat and failed another, and
   every letter of `--letters` matched; 1 otherwise. A letter whose seats
   carry no fingerprint (or `00000000`) is not matched. A walked letter
   that `--letters` does not name, and that matches no seat, never changes
   the exit code.

### 4.3 `create --root`

1. Each root is read; T4 is now G10a (warning; the root's plate names no
   letter); T4m is gone; the published-tail refusal and T5 are unchanged.
2. The mask warnings (3.3) print where master's mask checks ran, in
   master's order: two roots (one line per pair and shared letter,
   ascending), T11m general (per root, per named letter no non-hot seat
   takes, ascending), co-signer and executor seats, no-role seats, then
   (after the children are computed) `--seeds` seeds.
3. Every root's 15 children are computed (walk 2b; T3g unchanged).
4. The seat→root map: each non-hot keyed seat whose key is root n's child
   at its letter is made by root n (two roots cannot both match one key).
5. T20c/T20r run over each root's expected seats (section 2), as master
   runs them over its mask seats. A seat whose letter two roots' plates
   name is expected of the root whose child its key is; if neither's,
   of the lower-numbered root (STOP 10).
6. G5 (co-signer seat made by a root; refused unless the override), G6
   (executor seat made by a root; warning). G11 when the override is given
   and no co-signer seat is root-made (STOP 11); without `--root`, see 3.3.
   A letter on several root-made seats is named once, at its last seat, as
   the co-signer-seat warning names it (the creator's seat comes first).
7. The no-seat refusal for each root with no root-made seat, after all
   key matching, lowest root first.
8. G1 for each root-made seat that is not an expected seat; the seat is
   root-made in every later output (the role table's "(grown from root n,
   index i)", the extra plate's "(root n's child)", the per-seat kit line,
   W-REGROW, the seats lines, AT26, the T8, rehearsal and restore lines,
   AT28, the index line).
9. **Which letters each master reader of a root takes.** Master reads a
   root's mask through `RootRun::lists`, `RootRun::letters`,
   `RootRun::child`, `RootRun::children` and `KitRoot::letters`. With 15
   children (item 3), each reader takes one of these sets:
   - **All 15 children**: the seat→root map (item 4), and T10's AT25 test
     (`crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L206-209` "find(|r| r.children.iter().any(|c| c.seed.master_fingerprint() == f))").
   - **The letters its plate names**: the mask warnings (3.3; the `--seeds`
     form compares a seed with root n's child only at a letter the plate
     names, `crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L468` "if let Some(c) = r.child(s.letter()) {"),
     the expected seats (section 2; `signer_check`, item 5), the
     has-no-key root tail's condition (3.3), the no-seat refusal's list
     and the index line's "its plate names letters <list>".
   - **The root-made seats and letters** (item 4): every other reader.
     `seat_children`; `root_made`; `seats_lines` and `report_lines` (the
     seats root n made); the one-root line, which prints when every letter
     a `creator` role lists is root-made
     (`crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L836` "With one root: every seed of the creator's comes from it.");
     `join_seed_set`, which joins each root's root-made children only, so
     a child that no seat takes never meets the unnamed-seed refusal
     (`crates/mr-codec/src/app/create.rs@e329ab29:L1481-1497` "fills no seat of this card, and no bundle entry or role names letter");
     `plate_lines`, which prints an heir's child plate only at a root-made
     letter (`crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L883` "find_map(|r| r.child(s.letter))")
     and the hot child's plate only when the hot parent's letter is
     root-made (`crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L890` "if roots.iter().any(|r| r.lists(*parent))");
     `prints_words` (`crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L917` "roots.iter().any(|r| r.child(letter).is_some())");
     the T8 line (`checklist_lines`); and `kit_root`. `KitRoot::letters`
     holds the root-made letters with their indexes, and `KitRoot` gains
     the letters its plate names, for the index line. The heir check
     lines' words-printed set
     (`crates/mr-codec/src/app/create.rs@e329ab29:L4483-4486` "x.kit_root().letters.into_iter()")
     and the extra plate's "(root n's child)"
     (`crates/mr-codec/src/kits.rs@e329ab29:L2318` "r.letters.iter().any(|(l, _)| *l == x.seed.letter)")
     follow from it.
   - **AT80's deferred check**
     (`crates/mr-codec/src/app/create.rs@e329ab29:L2172` "if !roots.iter().any(|r| r.lists(q)) {")
     stays where master runs it. The seat→root map is built right after
     item 3, before the check. The check refuses unless the hot parent's
     seat `@<p>` is root-made, or `@<p>` has no key and a root's plate
     names its letter `<P'>`; in that case the has-no-key refusal, with
     its root tail, refuses next.

### 4.4 Interfaces

`FailureKind` gains no variant (the no-seat refusal is a plain
`Failure::fail`) and is marked `#[non_exhaustive]`.

## 5. Spec text changes (errata E70-E77)

The errata file gives each change's justification. The spec sentences they
amend: `design/SPEC_refugium_mr1.md@e329ab29:L14794-14795` "mask = 0 is refused (T4m",
`design/SPEC_refugium_mr1.md@e329ab29:L14799-14800` "the root plate alone tells `mr child` which children to",
`design/SPEC_refugium_mr1.md@e329ab29:L14860-14861` "offline computer is the one way (*default*).",
`design/SPEC_refugium_mr1.md@e329ab29:L14936-14939` "seed with letter A and a non-empty mask",
`design/SPEC_refugium_mr1.md@e329ab29:L27818-27836` "**Root mode: mask checks** (*default*)",
`design/SPEC_refugium_mr1.md@e329ab29:L27868-27869` "root <n> has now made letters <list>; it makes no other",
`design/SPEC_refugium_mr1.md@e329ab29:L27917-27920` "made letters <L> (BIP-85 BIP-39 application, English, 24 words, index",
`design/SPEC_refugium_mr1.md@e329ab29:L30302-30306` "is a usage refusal: \"this root's mask does not list <L>\"",
`design/SPEC_refugium_mr1.md@e329ab29:L30323-30326` "**Exit code** (E45's closed scheme",
and the §5c procedure pages of section 3.5. The "one way" sentence reads
"`mr root` on the offline computer is the one way (*default*); the layout
below is for reading a plate, not for making one" (the Sitting build is
stage 4 and is not named yet).

## 6. 5a interfaces

Interface #3 (the seat→parent map) is filled for roots by 4.3 item 4.
#4 and #5 change as the architect's Q1 says (no own-root identity routine;
no " `--root -`" in part 1b). #7: section 4.4. #1, #2, #6, #8 are unchanged.

## 7. Delivery

One `mr` PR (CLI and mr-codec), and its toolkit manual PR merged first,
then `ci/toolkit-manual.rev` bumped (the lockstep rule). No GUI change; no
wire or card-format change; no new command. One new flag,
`--accept-grown-cosigner` (STOP 11). `fj1_base` and `fj2_base`
`runs.json` are re-captured (item 25).

## 8. Acceptance rows and tests that change

### 8.1 New test rows (mr-cli `tests/w14s3_cli.rs` and mr-codec unit tests)

New fixtures are signet, from `mr root` on fixed coin flips, as section 9
builds them.

| Test row | Kind | Required result |
|---|---|---|
| `w14s3_root_none_warns_first` | CLI | `mr root --letters none --from coins`: stderr line 1 is the `none` warning; then the history-off line; stdout holds the G14 `none` line; exit 0; words 1-2 decode to mask 0. |
| `w14s3_root_none_with_letter_usage` | CLI | `--letters none,B` and `--letters B,none`: stderr "mr: `--letters none` names no letter: give it alone"; no other line; exit 2. |
| `w14s3_root_g14_line` | CLI | `--letters B,D`: stdout's first line is G14's letters form with "B and D". |
| `w14s3_root_t4m_gone` | unit | `root_from_draws` with mask 0 returns Ok; `check_root` on a mask-0 letter-A root returns Ok; `Error::RootMaskEmpty` does not exist (compile-time: the m9_guard list loses it). |
| `w14s3_g10a_child_and_create` | CLI | a plate of letter B typed to `mr child --letters B` prints G10a on stderr before the passphrase prompt and "this plate is not letter A: it names no letters" on stdout; exit 0. The same plate as root 1 in `create --root -` on `w14s3_gate_create_first_card`'s command prints G10a and goes on to the no-seat refusal in its "(its plate names no letter)" form, exit 1. |
| `w14s3_child_letters_domain` | CLI | `mr child --letters A`: parse error, exit 2, no root prompt; possible values B to P. |
| `w14s3_child_default_walk` | CLI | section 9 `w14s3_gate_default_walk_independent`. |
| `w14s3_child_unnamed_letter_grown` | CLI | section 9 `w14s3_gate_child_hint_lines`. |
| `w14s3_child_letter_outside_plate_with_card` | CLI | section 9 `w14s3_gate_child_letter_on_no_seat`. |
| `w14s3_child_no_card_usage` | CLI | section 9 `w14s3_gate_none_nocard_usage`. |
| `w14s3_child_no_card_every_letter` | CLI | section 9 `w14s3_gate_none_nocard_every_letter`. |
| `w14s3_child_exit_rule` | CLI | the 4.2 table, each cell one case, exit codes as 4.2 item 4; includes a no-fingerprint `--letters` letter (exit 1) and a mixed letter (exit 1); and a card whose seats are letter A and the hot seat only, the hot seat fingerprinted, no `--letters`: stderr has the nothing-to-walk text, no per-seat or per-letter line, not 'nothing to check: this card carries no fingerprints', exit 1. With ROOT1 (its plate names B and D) as the root: stderr has 'root fingerprint with this passphrase:' before the refusal, and stdout has 'this plate names letters B and D' and 'letters named on this plate but on no seat of this card: B and D (planned and never seated, or seated on another card of this Refugium)' (4.2's order: the passphrase, the first line, the hint lines, then the refusal). |
| `w14s3_child_at27_later_card` | CLI | on an addendum fixture (`fj2` family), `--letters` naming a letter on no seat prints AT27's new text and exits 1. |
| `w14s3_create_mask_warnings` | CLI | each warning of 3.3 in its own run, exit 0, the card minted. |
| `w14s3_create_no_seat` | CLI | section 9 `w14s3_gate_create_no_seat`; and a `none` plate with no root-made seat: "(its plate names no letter)". |
| `w14s3_create_g1_root_form` | CLI | section 9 `w14s3_gate_create_g1`. |
| `w14s3_create_g5_g6_root_form` | CLI | G5 refused (exit 1, why and override lines); with the override, the warning and exit 0; G11 exit 2; G6 warning exit 0; `create --help` lists `--accept-grown-cosigner` with 3.3's help text. `create --accept-grown-cosigner` without `--root`: exit 2, stderr contains 'the following required arguments were not provided' and '--root', no prompt. |
| `w14s3_create_unnamed_creator_letter` | CLI | section 9 `w14s3_gate_create_unnamed_creator_letter` (STOP 1: per-root expected sets only). |
| `w14s3_create_g10b_creator_letter_a` | CLI | a root run whose `creator` role lists a letter-A seed: stderr holds G10b once and stdout master's letter-A line; a letter-A seed only an `heir` lists: master's line, no G10b (STOP 7). |
| `w14s3_index_line_first_card` | CLI | section 9 `w14s3_gate_create_first_card` and `w14s3_gate_create_g1`. |
| `w14s3_index_line_later_card` | CLI | an addendum given `--root-letters B,D`: the creator's notes hold "root 1: it has grown letters B (index and date in the notes of the card that grew it), D (index and date in the notes of the card that grew it) (BIP-85 …)" right before the later-card line. |
| `w14s3_failure_kind_non_exhaustive` | unit | a doc-test or trybuild-free check that `FailureKind` carries `#[non_exhaustive]` (source grep in a test). |
| `w14s3_proc_pages` | CLI | `mr procedure` for the five pages prints section 11's new texts and none of the old ones. |

### 8.2 Tests that change (by name, at `e329ab29`)

Each changes only in the lines this spec changes. A test this list does
not name that fails after the build changes the same way only when each
assertion it fails checks an old text that section 3 or 11 replaces, or a
refusal that section 3.3 makes a warning; the build's report names each
such test and its reason. Any other test that fails after the build is a
STOP.

- `crates/mr-cli/tests/fi3_root_child.rs`: `fi_mr_root_words_and_fingerprint_on_stderr_only` (G14),
  `fi_mr_child_refused_root_asks_no_passphrase` (T4 → G10a: the run now asks the passphrase),
  `fi_mr_child_letters_default_every_mask_letter` (default walk), `fi_mr_child_letter_outside_mask_usage` (AT20 deleted; becomes the T17/exit-1 case),
  `fi_mr_child_t17_letter_on_no_seat`, `fi_mr_child_no_seat_matched_exit_1_t23` (first line).
- `crates/mr-codec/tests/fi2_root.rs`: `fi_root_t4_letter_not_a_refused` (G10a), `fi_root_t4m_empty_mask_refused` (deleted; replaced by `w14s3_root_t4m_gone`).
- `crates/mr-cli/tests/fi6_create_root.rs`: `fi_create_root_refused_root_asks_no_passphrase`, `fi_create_root_t6_both_forms_end_with_tail`,
  `fi_create_root_t6_no_role_form`, `fi_create_root_t11m_general_and_no_seat_forms`, `fi_create_root_disjoint_masks_refused`,
  `fi_create_root_seeds_letter_in_mask_refused_unless_child`, `fi_create_root_report_per_shape_and_one_root_lines`, `fi_create_root_order_of_the_run`.
- `crates/mr-cli/tests/fi7_kits.rs`: `fi_kits_creator_summary_and_notes_list_no_root_made_ms1_plate` (index line).
- `crates/mr-cli/tests/fj2_guard.rs`: `fj2_root_outputs_gain_only_j2_lines`.
- `crates/mr-cli/tests/fi7_kits.rs`: the helper `index_line` (3.4's first-card form), so `fi_kits_index_line` and
  `fi_kits_named_lines_identical_with_and_without_passphrase`; `fi_kits_passphrase_line`,
  `fi_kits_named_lines_identical_with_and_without_passphrase` and `fi_kits_no_passphrase_in_any_kit_output` find the
  index line by its start, now `root <n>:`.
- `crates/mr-cli/tests/fi10_pointer.rs`: `tail_refusals` keeps three runs: "t11m no seat", renamed "no seat" (FX5
  names B and no seat is grown from it: the no-seat refusal, which ends with the root-refusal tail), "t20c" and
  "t20r"; it drops "t6", "t6 only letter", "t11m general", "disjoint masks" and "seeds in mask" (3.3 makes their
  refusals warnings, and a run that still refuses ends without the tail). So `fi_root_refusal_tail_byte_for_byte_and_no_remedy_words`
  (8 runs become 3) and `fi_t23_kept_verbatim_and_after_the_mr_child_clause`, which iterate it, and, through
  `journey_outputs`, `fi_every_printed_pointer_names_a_section`, `fi_no_text_holds_the_pointer_placeholder` and
  `fi_shortened_texts_hold_no_branch_words`. `fi_no_mr_sheet_holds_no_ids_or_card_values` finds the index line by
  its start, now `root 1:`. `fi_pointer_rows_all_assert_the_full_pointer` asserts 35 rows ("FI-6 9"; next item).
- `crates/mr-cli/tests/root_fixtures/mod.rs`: `POINTER_ROWS` drops `fi_create_root_t6_both_forms_end_with_tail`,
  `fi_create_root_disjoint_masks_refused` and `fi_create_root_seeds_letter_in_mask_refused_unless_child` (their
  refusals are warnings now and print no pointer); `fi_create_root_t11m_general_and_no_seat_forms` stays (its
  no-seat form ends with the tail and its pointer).
- `crates/mr-cli/tests/fj3_common/mod.rs`: `o_signer_form` (section 11 item 17's AT42 text), so `fj3_los.rs`
  `fj3_out_at42_forms` and `fj3_out_at42_item_kinds`.
- `crates/mr-cli/tests/w14s1_cli.rs`: `w14s1_page_first_steps_root_letters` (section 11 item 17's first-steps text).
- `crates/mr-cli/tests/fj2_root.rs`: `fj2_at26_report_line`, `fj2_root_letters_every_kit_line`, `fj2_at80_new_root_lacks_hot_parent`.
- `crates/mr-cli/tests/fj2_t21.rs`: `fj2_t21_at28_successor_runs`, `fj2_child_at27_successor`, `fj2_child_at27_addendum`,
  `fj2_child_at20_text` (deleted with AT20), `fj2_t21_two_roots`, `fj2_t21_unused_root_plate`.
- `crates/mr-cli/tests/fj3_kits.rs`: `fj3_capture_kit_base`.
- `crates/mr-cli/tests/m12_fold_e45.rs`: `m12_fold_usage_error_closed_list` (AT20 leaves the usage list; the two new usage texts join it).
- `crates/mr-cli/tests/w14s1_cli.rs`: `w14s1_t8_line_names_letters`, `w14s1_proc_restoring_two_root_plates`,
  `w14s1_proc_restoring_own_letters_only`, `w14s1_at26b_values`, `w14s1_at28_root_off_card_not_named`,
  `w14s1_successor_rehearsal_line_per_root`, `w14s1_j11_line_per_root`, `w14s1_j11_line_root_without_own_letters`,
  `w14s1_proc_restoring_one_command_per_plate`.
- `crates/mr-cli/tests/w14s2_cli.rs`: `w14s2_wregrow_two_roots_runs`, `w14s2_t6_new_tokens`, `w14s2_wregrow_one_root_runs`.
- `crates/mr-codec` `w14s2_plan` tests: `w14s2_plan_root_hot`.
- `m9_guard`: drops `Error::RootMaskEmpty` and `Error::RootLetter`.
- `crates/mr-cli/tests/fj2_common/mod.rs` helpers that read "this root makes letters".

## 9. Gate rows

Run by `scripts/w14s3-spec-gate.sh` (header: its modes and what it does
not cover). Fixtures, all signet, built by the gate in `$SCRATCH`:
ROOT1 (`--letters B,D`), ROOT2 (`B,D`, other flips), ROOT3 (`B,D,E`),
ROOT4 (`E`), ROOT5 (`none`, build-owed); R<k><L> root k's child L (R1C
build-owed); CARD1 = j1's template `wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))`,
`--role alice=creator:B,D --role bob=heir:D --seat-map B,D`, keys from
ROOT1's B and D; CARD2 = `wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(52560))))`,
seats B, C, D, C an independent signet test seed (`cactus` ×23 `bitter`);
CARD5 (build-owed) = CARD2's template with seat C ROOT1's child C,
`--role alice=creator:B,D --role bob=heir:C`. `stdin` gives the root, an
empty line and the passphrase twice (empty unless shown). ROOT1's
children: B at index 274127, D at 274132.

```text
row: w14s3_gate_root_g14
today: run
cmd: mr root --network signet --letters B,D --from coins
stdin: FLIPS1{nl}{nl}{nl}{nl}
exit: 0
today-stdout-has: this root makes letters B and D
built-stdout-has: this plate names letters B and D: the letters you PLAN to grow from it; its first card may grow any letter B … P from it, and that card and its kit notes list every letter it grows
```

```text
row: w14s3_gate_root_none
today: run
cmd: mr root --network signet --letters none --from coins
stdin: FLIPS1{nl}{nl}{nl}{nl}
today-exit: 2
built-exit: 0
today-stderr-has: error: invalid value for '--letters <L,…>' at position 5 (not echoed)
built-stderr-has: warning: `--letters none`: this plate will name no letter, so the plate alone tells no one which letters it grows: without a card of this Refugium or its kit notes, `mr child` grows only the letters typed in `--letters`, and the plate's words 1–2 name nothing. Its first card must still grow at least one seat from it
built-stdout-has: this plate names no letter: its first card may grow any letter B … P from it, and that card and its kit notes list every letter it grows
```

```text
row: w14s3_gate_root_none_with_letter
today: run
cmd: mr root --network signet --letters none,B --from coins
stdin: FLIPS1{nl}{nl}{nl}{nl}
exit: 2
today-stderr-has: error: invalid value for '--letters <L,…>' (not echoed)
built-stderr-has: mr: `--letters none` names no letter: give it alone
stdout-lacks-part: this
```

```text
row: w14s3_gate_root_letter_a
today: run
cmd: mr root --network signet --letters A --from coins
stdin: FLIPS1{nl}{nl}{nl}{nl}
exit: 2
stderr-has: error: invalid value for '--letters <L,…>' at position 5 (not echoed)
today-stderr-has:   [possible values: B, C, D, E, F, G, H, I, J, K, L, M, N, O, P]
built-stderr-has:   [possible values: B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, none]
```

```text
row: w14s3_gate_t8_first_card
today: run
cmd: mr child --check --network signet --letters B,D CARD1
stdin: ROOT1{nl}{nl}{nl}{nl}
exit: 0
today-stdout-has: this root makes letters B and D
built-stdout-has: this plate names letters B and D
stdout-has: seat @0 letter B: child of this root at index 274127: matches
stdout-has: seat @1 letter D: child of this root at index 274132: matches
stdout-has: letter B: matched
stdout-has: letter D: matched
stdout-lacks-part: letters on this card grown
```

```text
row: w14s3_gate_restore_line
today: run
cmd: mr child --network signet --letters B CARD1
stdin: ROOT1{nl}{nl}{nl}{nl}
exit: 0
stdout-has: seat @0 letter B: child of this root at index 274127: matches
today-stdout-lacks-part: seat @1
built-stdout-has: seat @1 letter D: child of this root at index 274132: matches
today-stdout-lacks-part: letter D
stdout-lacks-part: R1D
stderr-lacks-part: R1D
stderr-has: these words carry no passphrase: load them with none, and export their keys with none
```

```text
row: w14s3_gate_t23_wrong_passphrase
today: run
cmd: mr child --check --network signet --letters B,D CARD1
stdin: ROOT1{nl}{nl}wrong{nl}wrong{nl}
exit: 1
stdout-has: letter B (seat @0): not a child of this root as read: no words printed
stderr-has: mr: the root words or passphrase given differ from those used for `mr child` at the sitting, or the network: this root made no seat of this card; if this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys
```

```text
row: w14s3_gate_other_root_plate
today: run
cmd: mr child --check --network signet --letters B,D CARD1
stdin: ROOT2{nl}{nl}{nl}{nl}
exit: 1
stdout-has: seat @0 letter B: not a child of this root
stderr-has: mr: the root words or passphrase given differ from those used for `mr child` at the sitting, or the network: this root made no seat of this card; if this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys
```

```text
row: w14s3_gate_default_walk_independent
today: run
cmd: mr child --check --network signet CARD2
stdin: ROOT1{nl}{nl}{nl}{nl}
exit: 0
stdout-has: seat @0 letter B: child of this root at index 274127: matches
stdout-has: seat @2 letter D: child of this root at index 274132: matches
stdout-has: letter B: matched
stdout-has: letter D: matched
today-stdout-lacks-part: letter C
built-stdout-has: seat @1 letter C: not a child of this root
built-stdout-has: letter C: not grown from this plate (an independent seed, or one grown from another parent): no words printed; if the card grew it from this plate, name it in `--letters`
stdout-lacks-part: letters named on this plate
```

```text
row: w14s3_gate_child_letter_a
today: run
cmd: mr child --network signet --letters A
stdin: ROOT1{nl}{nl}{nl}{nl}
exit: 2
today-stderr-has: root: type its 24 words or its ms1 string, on one line or several, then an empty line to end: 
built-stderr-has:   [possible values: B, C, D, E, F, G, H, I, J, K, L, M, N, O, P]
built-stderr-lacks-part: root: type its 24 words
```

```text
row: w14s3_gate_child_nocard_outside_plate
today: run
cmd: mr child --network signet --letters E
stdin: ROOT1{nl}{nl}{nl}{nl}
today-exit: 2
built-exit: 0
today-stderr-re: mr: this root's mask does not list E: .*
built-stdout-has: this plate names letters B and D
built-stderr-has: this plate names only the letters planned when it was made; its first card may have grown others: bring a card of this Refugium, or give `--letters` from the kit notes
```

```text
row: w14s3_gate_child_letter_on_no_seat
today: run
cmd: mr child --check --network signet --letters B,D,E CARD1
stdin: ROOT1{nl}{nl}{nl}{nl}
today-exit: 2
built-exit: 1
built-stdout-has: letter B: matched
built-stdout-has: letter E is on no seat of this card
```

```text
row: w14s3_gate_nocard_heading
today: run
cmd: mr child --network signet --letters B,D
stdin: ROOT1{nl}{nl}{nl}{nl}
exit: 0
stderr-has: not checked against any card: at a first card's sitting, `create --root` checks the keys exported from them before any card exists; otherwise check them, on the offline computer, before any use: see "Restoring from the root plate" in `mr --help`
built-stderr-has: this plate names only the letters planned when it was made; its first card may have grown others: bring a card of this Refugium, or give `--letters` from the kit notes
```

```text
row: w14s3_gate_none_nocard_usage
today: build-owed
note: STOP 6 (c), placement before the passphrase prompt
cmd: mr child --network signet
stdin: ROOT5{nl}{nl}{nl}{nl}
exit: 2
stderr-has: mr: this plate names no letter: give a card of this set (MR1_CARD), or `--letters` from the kit notes' index line, or `--letters B,C,D,E,F,G,H,I,J,K,L,M,N,O,P` to grow every letter and keep those a card names
stderr-lacks-part: passphrase (empty for none
```

```text
row: w14s3_gate_none_nocard_every_letter
today: build-owed
cmd: mr child --network signet --letters B,C,D,E,F,G,H,I,J,K,L,M,N,O,P
stdin: ROOT5{nl}{nl}{nl}{nl}
exit: 0
stdout-has: this plate names no letter
stderr-has: this plate names only the letters planned when it was made; its first card may have grown others: bring a card of this Refugium, or give `--letters` from the kit notes
```

```text
row: w14s3_gate_create_first_card
today: run
note: STOP 5 keeps the AT26 tail; STOP 8 the entry form
cmd: mr create wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560)))) --network signet --height 1000000 --time 1900000000 --root - --root-first-card --keys @0=KEYS1.0 --keys @1=KEYS1.1 --role alice=creator:B,D --role bob=heir:D --seat-map B,D --preset none --no-other-cards-on-these-paths
stdin: ROOT1{nl}{nl}{nl}{nl}
exit: 0
stdout-has: root 1 makes seats @0 and @1
stdout-has: root 1 has now made letters B and D; it makes no other card
stdout-has:     on the offline computer, with root 1 read from its plate, run `mr child --check --network signet --letters B,D MR1_CARD` at this sitting, typing the plate's ms1 string at its prompt; it exits 0 only when every letter of `--letters` matches its seat (it prints the per-seat lines, no words). If it passes: go on to the closing checklist, without wiping the offline computer or destroying anything yet. If it does not: deposit nothing, destroy nothing and keep the paper root; see "When a day-0 check fails" in `mr --help`
today-stdout-re:     root 1 made letters B \(BIP-85 .*
built-stdout-has:     root 1: its plate names letters B and D; it has grown letters B (index 274127, named on the plate), D (index 274132, named on the plate) (BIP-85 BIP-39 application, English, 24 words, from the root's words and root 1's passphrase, typed from memory, none if it has none; it is written in no kit)
stdout-lacks-part: grown from root 1 at BIP-85 index
```

```text
row: w14s3_gate_create_t11m_warning
today: run
cmd: mr create wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560)))) --network signet --height 1000000 --time 1900000000 --root - --root-first-card --keys @0=KEYS3.0 --keys @1=KEYS3.1 --role alice=creator:B,D --role bob=heir:D --seat-map B,D --preset none --no-other-cards-on-these-paths
stdin: ROOT3{nl}{nl}{nl}{nl}
today-exit: 1
built-exit: 0
today-stderr-has: mr: root 1's mask lists E, which no seat of this card takes: a root makes exactly the letters its first card uses; root 1 makes B, D and E. nothing is minted: keep this root's paper, destroy nothing, and never wipe a signer that holds someone else's seed; see "When create refuses a root" in `mr --help`
built-stderr-has: warning: root 1's plate names E, which no seat of this card takes: if a seat should hold root 1's child E, check `--seat-map` and the roles; otherwise the plate's list is out of date from here on, and this card and its kit notes list the letters root 1 grows
built-stdout-has: root 1 has now made letters B and D; it makes no other card
built-stdout-re:     root 1: its plate names letters B, D and E; it has grown letters B \(index \d+, named on the plate\), D \(index \d+, named on the plate\) \(BIP-85 BIP-39 application, .*
built-stdout-re: .*`mr child --check --network signet --letters B,D MR1_CARD`.*
```

```text
row: w14s3_gate_create_no_seat
today: run
note: STOP 6 (f), the T11m warning prints before the refusal
cmd: mr create wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560)))) --network signet --height 1000000 --time 1900000000 --root - --root-first-card --keys @0=KEYS4.0 --keys @1=KEYS4.1 --seeds R2B,R2D --role alice=creator:B,D --role bob=heir:D --seat-map B,D --preset none --no-other-cards-on-these-paths
stdin: ROOT4{nl}{nl}{nl}{nl}
exit: 1
today-stderr-has: mr: no seat of this card is root 1's (it makes E). nothing is minted: keep this root's paper, destroy nothing, and never wipe a signer that holds someone else's seed; see "When create refuses a root" in `mr --help`
built-stderr-has: warning: root 1's plate names E, which no seat of this card takes: if a seat should hold root 1's child E, check `--seat-map` and the roles; otherwise the plate's list is out of date from here on, and this card and its kit notes list the letters root 1 grows
built-stderr-has: mr: no seat of this card is grown from root 1 (its plate names letters E): every root grows at least one seat on its first card. nothing is minted: keep this root's paper, destroy nothing, and never wipe a signer that holds someone else's seed; see "When create refuses a root" in `mr --help`
```

```text
row: w14s3_gate_create_no_seat_remedy
today: run
note: the no-seat remedy followed as printed on a one-root run: row w14s3_gate_create_no_seat without `--root -` and `--root-first-card`
cmd: mr create wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560)))) --network signet --height 1000000 --time 1900000000 --keys @0=KEYS4.0 --keys @1=KEYS4.1 --seeds R2B,R2D --role alice=creator:B,D --role bob=heir:D --seat-map B,D --preset none --no-other-cards-on-these-paths
exit: 0
stderr-lacks-part: required arguments
```

```text
row: w14s3_gate_create_g1
today: build-owed
cmd: mr create wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(52560)))) --network signet --height 1000000 --time 1900000000 --root - --root-first-card --keys @0=KEYS5.0 --keys @1=KEYS5.1 --keys @2=KEYS5.2 --role alice=creator:B,D --role bob=heir:C --seat-map B,C,D --preset none --no-other-cards-on-these-paths
stdin: ROOT1{nl}{nl}{nl}{nl}
exit: 0
stdout-re: seat @1 \(letter C\): grown from root 1 at BIP-85 index \d+
stdout-has: root 1 makes seats @0, @1 and @2
stdout-has: root 1 has now made letters B, C and D; it makes no other card
stdout-re:     root 1: its plate names letters B and D; it has grown letters B \(index 274127, named on the plate\), C \(index \d+, added 2030-03-17\), D \(index 274132, named on the plate\) \(BIP-85 BIP-39 application, .*
stdout-re: .*`mr child --check --network signet --letters B,C,D MR1_CARD`.*
```

```text
row: w14s3_gate_create_unnamed_creator_letter
today: run
note: STOP 1, per-root expected sets only: the creator's own seed C, given by `--keys` alone at a letter no plate names, is minted as an independent seed
cmd: mr create wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(52560)))) --network signet --height 1000000 --time 1900000000 --root - --root-first-card --keys @0=KEYS2.0 --keys @1=KEYS2.1 --keys @2=KEYS2.2 --role alice=creator:B,C,D --role bob=heir:D --seat-map B,C,D --preset none --no-other-cards-on-these-paths
stdin: ROOT1{nl}{nl}{nl}{nl}
exit: 0
stdout-has: root 1 has now made letters B and D; it makes no other card
stdout-lacks-part: grown from root 1 at BIP-85 index
built-stdout-re:     root 1: its plate names letters B and D; it has grown letters B \(index 274127, named on the plate\), D \(index 274132, named on the plate\) \(BIP-85 BIP-39 application, .*
```

```text
row: w14s3_gate_child_hint_lines
today: build-owed
cmd: mr child --check --network signet CARD5
stdin: ROOT1{nl}{nl}{nl}{nl}
exit: 0
stdout-has: this plate names letters B and D
stdout-re: seat @1 letter C: child of this root at index \d+: matches
stdout-has: letter C: matched
stdout-has: letters on this card grown from this plate but not named on it: C
stdout-lacks-part: letters named on this plate but on no seat
```

```text
row: w14s3_gate_proc_restoring
today: run
cmd: mr procedure restoring-from-the-root-plate
exit: 0
today-stdout-has:    --network NET --letters LETTERS MR1_CARD` with each, LETTERS the
today-stdout-has:    **If it exits 2** ("this root's mask does not list L"): this plate is
built-stdout-lacks-part: If it exits 2
built-stdout-re: .*this plate names letters .*
```

```text
row: w14s3_gate_proc_when_create_refuses
today: run
cmd: mr procedure when-create-refuses-a-root
exit: 0
today-stdout-has:    - **The only-letter remedy**, when the letter at fault is the root's
built-stdout-lacks-part: only-letter remedy
built-stdout-lacks-part: The mask refusal
built-stdout-has: | The no-seat refusal ("no seat of this card is grown from root N") | 3, then 2, then 7; if none applies, 5, 6 (the no-seat remedy) |
built-stdout-lacks-part: The root-key refusal only
built-stdout-re: \s*2\. \*\*The root-key refusal and the no-seat refusal only: the root and the network\.\*\* .*
```

```text
row: w14s3_gate_proc_recovery
today: run
cmd: mr procedure recovery-without-mr
exit: 0
today-stdout-has:    the first card's notes list for that letter ("root N made letters L
built-stdout-re: \s*Example: anxiety \(80 = 1010000\) abandon \(0\): letters B and D\.
built-stdout-re: \s*Words 1–2 of a plate whose letter is not A name nothing\.
```

## 10. Printed commands

Every `mr` command a section-3 text prints, and how the gate runs it.

| Printed command | Printed by | Gate |
|---|---|---|
| `mr child --network NET --letters LETTERS` | first sitting step 3 | row `w14s3_gate_nocard_heading` |
| `mr child --check --network NET --letters LETTERS MR1_CARD` | restoring page (unchanged); T8; rehearsal | row `w14s3_gate_t8_first_card` |
| `mr child` | the `none` warning (names the verb only) | row `w14s3_gate_none_nocard_every_letter` |
| `mr root --letters none` | the `mr root` help and the first sitting step 2 | row `w14s3_gate_root_none` |
| `mr root` | the C6 aid's context (Recovery without mr) | row `w14s3_gate_root_g14` |
| `mr procedure …` | section 3.5's heading (the pages) | row `w14s3_gate_proc_restoring` |
| `mr create …` without this root's `--root -` and, with none left, without `--root-first-card` | when create refuses a root, the no-seat remedy (section 11 item 19) | row `w14s3_gate_create_no_seat_remedy` |

The no-card usage refusal prints `--letters B,C,D,E,F,G,H,I,J,K,L,M,N,O,P`
as a flag, not a whole command; row `w14s3_gate_none_nocard_every_letter`
runs it (build-owed). NOT RUN: the restore line and AT28 on a later card
(no later-card fixture; their texts are unchanged and their Rust tests
`fj2_t21_at28_successor_runs`, `w14s1_at28_root_off_card_not_named` run
them).

## 11. Build impact

Each item becomes one FOLLOWUPS line `owed-to-build`, closed by its GREEN
commit.

**Code (mr-cli, mr-codec).**

1. `mr root --letters`: the domain B to P plus `none`; the help text,
   warning, usage refusal and G14 of 3.1 (`crates/mr-cli/src/root.rs@e329ab29:L24-60`).
2. T4m removed: `root_from_draws`, `check_root`, `Error::RootMaskEmpty`
   and its `for_root` arm (`crates/mr-codec/src/error.rs@e329ab29:L4823` "Error::RootMaskEmpty(_) => Error::RootMaskEmpty(n),").
3. T4 → G10a: `read_root` keeps its signature and no longer refuses a
   non-A root (`crates/mr-codec/src/root.rs@e329ab29:L151-155` "check_root(n, &e)?;");
   a new `root::plate_letters(n, &entropy)` returns the plate's mask (0 for a
   non-A plate: it names no letter) and the G10a warning for the caller to
   print; `Error::RootLetter` and its `for_root` arm are deleted.
4. `mr child`: the `--letters` domain B to P; AT20 and `chain_text::at20`
   deleted (`crates/mr-codec/src/chain_text.rs@e329ab29:L2141-2148` "this root's mask does not list {}");
   the walk, per-letter table, hints, the no-card refusal and heading
   addition, the exit rule of 4.2; all 15 children computed
   (`crates/mr-cli/src/child.rs@e329ab29:L148-157` "every mask letter's child").
5. AT27's new text, a failure (`crates/mr-codec/src/chain_text.rs@e329ab29:L2135-2137`;
   `crates/mr-cli/src/child.rs@e329ab29:L226-238` "letter on no seat was replaced: AT27, neither failed nor checked").
6. `create --root`: `mask_checks` emits warnings (3.3) instead of
   refusals; the no-seat refusal moves after key matching with its new
   text; T6's, T11m's, the disjoint-mask and seed-not-child texts are
   deleted from `error.rs` (`crates/mr-codec/src/error.rs@e329ab29:L428-497`).
7. 15 children per root (`crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L440-452` "Walk 2b: each root's children, one mask letter at a time").
8. The seat→root map and the expected set: `seat_children`, `root_made`
   and `prints_words` read the map, not
   `RootRun::lists`/`letters` (`crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L601-625` "roots.iter().flat_map(RootRun::letters).collect()"); `t21_letters`
   (`crates/mr-codec/src/app/create/chainrun.rs@e329ab29:L2316-2320`) and the kit readers
   (`crates/mr-codec/src/kits.rs@e329ab29:L3383-3388` "out.push(error::root_index_line(x.n, &x.letters));") take root-made letters.
   `signer_check`'s seat list is the expected seats. Every other mask
   reader is as 4.3 item 9 sorts it: `join_seed_set`, `kit_root` and
   `KitRoot`'s new named-letters field, the one-root line, `plate_lines`,
   `seats_lines`, `report_lines`, `checklist_lines`, the heir check lines'
   words-printed set, T10's `made_by` and AT80's deferred check.
9. G1, G5, G6, G10b, G11 and the flag `--accept-grown-cosigner` with 3.3's help text.
10. AT26, text unchanged (STOP 5), from root-made letters (`crates/mr-codec/src/app/create/rootrun.rs@e329ab29:L849`).
11. The root index line (3.4), first card and later card
    (`crates/mr-codec/src/kits.rs@e329ab29:L3326-3330` "later_card_line(&card.later_card_roots)").
12. The has-no-key root tail's condition (3.3).
13. `FailureKind` `#[non_exhaustive]`.
14. Procedure pages in `crates/mr-codec/src/root_procedures.in` (items 18-22).

**Spec.**

15. `SPEC_refugium_mr1.md`: the sentences of section 5, the §5c pages of
    3.5, §7 `mr root` and `mr child`, §7 `create` *Root mode* (mask
    checks, report, kits), rewritten to this spec's texts at build time;
    one §11 pointer line now (this commit).
16. `SPEC_mr_codec_api.md`: `FailureKind` `#[non_exhaustive]`;
    `Error::RootMaskEmpty` removed.

**Toolkit manual** (`45-mr.md`, lockstep PR before the mr PR; each old
text is a quoted cite at `21241e0a`).

17. Reference and texts sections:
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L5286-5290` "mask of the letters the root makes (B to P; letter A is the root's own)" → "letters its plate names (B to P, or `none`; letter A is the root's own)".
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L5309-5314` "this root makes letters" → the G14 lines of 3.1; "a flip count, an unknown letter or source" gains ", `none` with a letter".
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L5326` "The letters the root makes (its mask), B to P, comma-separated" → 3.1's help text.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L5335-5363` (the `mr child` description and exit codes) → 4.2's walk, table and exit rule; "T4, T4m" → "G10a (a warning)"; "a letter outside the mask is a usage error" → deleted; "this root makes letters <list>" → "this plate names letters <list>"; usage list "(a letter outside the mask, …)" → "(an A in `--letters`, a plate naming no letter with no card and no `--letters`, …)".
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L5378` "default: every letter of the root's mask" → 3.2's help text.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7310-7312` and `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7343-7345` "this root makes letters" → "The plate line": 3.1's G14 lines, 3.2's three first lines.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7354-7359` "replaced on this card" → AT27's new text (a failure), plus the not-grown, no-fingerprint and hint lines of 3.2.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7361-7363` (the no-card heading) gains the addition line.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7369-7371` "this root's mask does not list" → deleted; the no-card usage refusal and "`--letters none` names no letter: give it alone" added.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7383-7389` T4 and T4m → G10a (warning); T4m deleted; the `none` warning added.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7439-7463` (T6, T11m, two roots, seed not the child) → the warnings and the no-seat refusal of 3.3.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7478` "a seat whose letter a mask lists" → "an expected seat of a root".
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7511-7513` AT26: text unchanged (STOP 5); its list is the root's root-made letters.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7557-7559` "root \<n\> made letters \<L\>" → 3.4's three forms.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L7561` "its mask's letters, which are its seats' letters on this card" → "its root-made letters on this card".
    - G1, G5, G6, G10b, G11 added to the create Root-mode texts.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L3819-3839` (create's Root mode section) "mask checks refuse" → "mask checks warn"; the G1 sentence added.
    - `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L3588-3589` "(a seat whose letter is in the mask of a root given with `--root -`, or in a `--root-letters` value on a later card)" → "(a seat grown from a root given with `--root -`, whether or not its plate names the seat's letter, or a seat whose letter is in a `--root-letters` value on a later card)".
    - The kit line that three mr texts name as the mark of a set made with a root, `"root <n> made letters …"` (`"root … made letters …"` on the pages), becomes `"root <n>: … it has grown letters …" or "root <n> made letters …"` (`"root …: … it has grown letters …" or "root … made letters …"` on the pages; the old form stays because kits made before the build keep it), in mr, the normative spec and the manual alike, in one commit (`fj3_pages.rs` compares each page with the spec's copy): AT42's `signer@<i>` form, `crates/mr-codec/src/lost_text.rs@e329ab29:L398` "if a root made {letter} (your kit notes' line", `design/SPEC_refugium_mr1.md@e329ab29:L24413` "if a root made <L> (your kit", `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L5824` "if a root made <L> (your kit notes' line"; the page "Something is lost or stolen: first steps", `crates/mr-codec/src/fold_j_pages.in@e329ab29:L206-207` "On a set made with a root (its kit notes have a line", `design/SPEC_refugium_mr1.md@e329ab29:L24767-24768` "On a set made with a root (its kit notes have a line", `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L6451-6452` "On a set made with a root (its kit notes have a line"; the page "A lost item, kept as lost", `crates/mr-codec/src/fold_j_pages.in@e329ab29:L346-347` "for a seed a root made (your kit notes' line", `design/SPEC_refugium_mr1.md@e329ab29:L24900-24901` "for a seed a root made (your kit notes' line", `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L6619-6620` "for a seed a root made (your kit notes' line".
18. **The first sitting** (`docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L674-676` "LETTERS the letters the root makes (step 1)";
    `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L696-697` "LETTERS as at step 2";
    `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L726-728` "which must be the letters the notes list for that root"): 3.5's three texts.
19. **When create refuses a root**:
    - step 4, `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L844-845` "No refusal asks a co-signer to change a seed (the mask refusal: a root makes no co-signer's seed)" → deleted whole (STOP 9: G5's row asks for a co-signer's own seed); the bullet ends "it is the root that must change.".
    - step 6 lead, `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L851-853` "The mask is fixed by the root's words" → (drafted) "6. **The root's remedy.** A root is replaced, never edited (its words are fixed by its draws, and the old draws with another letter list would give the same tail):".
    - its first bullet, `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L854-861` → "- **A new root from new draws**, `mr root --letters …` without the letter at fault (the key-check refusal, the root-key refusal). Then destroy the old root's paper, the words `mr child` printed from it and its draw record (it was never engraved), and start again at sitting step 2."
    - its second bullet, `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L862-869` "**The only-letter remedy**" → "- **The no-seat remedy** (the no-seat refusal), when no seat of yours is meant to hold this root's child: every seat has a seed of its own, so run `create` again without this root's `--root -` (and, if no `--root -` is left, without `--root-first-card`, which needs one), and destroy this root's paper and its draw record (it was never engraved)."
    - step 2 lead, `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L818-819` "The root-key refusal only: the root and the network." → "2. **The root-key refusal and the no-seat refusal only: the root and the network.** `create` showed this run's root fingerprint, network and base index as it read each root, on the line that starts `root N's fingerprint with this passphrase:`; the root-key refusal shows them again."
    - the table, `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L878-883` "| The mask refusal (" → its six rows replaced by the one row "| The no-seat refusal (\"no seat of this card is grown from root N\") | 3, then 2, then 7; if none applies, 5, 6 (the no-seat remedy) |", and the G5 row "| The grown co-signer refusal (\"is co-signer …'s, and it is grown from root N\") | 3; if the seat map is right, 5, then give that co-signer a seed of their own |" (STOP 9).
20. **Restoring from the root plate**, `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L1160-1170` "with each, LETTERS the" → "with each, LETTERS the letters your notes' line \"root N: … it has grown letters …\" gives for the root you want: that root's plate exits 0 and prints no words, and its first line \"this plate names letters …\" is what that line says the plate names; another root's plate exits 1 (\"not a child of this root\"). Give each plate only the letters your notes give for its root. Only when every root plate fails is the passphrase in doubt." The paragraph "**If it exits 2** (\"this root's mask does not list L\"): this plate is another root's; check as just said and try the other root plate." is deleted.
21. **Recovery without mr**, step 3, `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L1312-1317` "the first card's notes list for that letter (\"root N made letters L" → "the notes of the card that grew that letter give it (\"root N: … it has grown letters L (index I, …)\")"; and the C6 reading aid added after step 2's entropy paragraph:

    ```
    A root plate (letter A) names letters in its first two words:
      n1 = word 1's place in the English list (0 … 127: block A)
      n2 = word 2's place in the list (0 … 2047), divided by 8, rounded down (0 … 255)
      write n1 as 7 binary digits:  B C D E F G H   (a 1 names that letter)
      write n2 as 8 binary digits:  I J K L M N O P
    Example: anxiety (80 = 1010000) abandon (0): letters B and D.
    Words 1–2 of a plate whose letter is not A name nothing.
    ```

    (W3: the manual alone carries the fact that words 1-2 are
    recognisable, in deniability terms, citing `design/SPEC_refugium_mr1.md@e329ab29:L19961`; it never says
    the layout "narrows the search".)
22. **Rehearsing the root**, `docs/manual/src/40-cli-reference/45-mr.md@21241e0a:L1358-1364` "kit notes' rehearsal line gives for root N": unchanged (its stage-3 skip sentence is CUT).

**Tests and fixtures.**

23. Section 8.1's new rows; section 8.2's changed tests.
24. `scripts/w14s3-spec-gate.sh --built` passes on the build.
25. `fj1_base` and `fj2_base` `runs.json` re-captured for the changed
    first lines, index lines and mask texts; the re-capture diff holds
    only those lines.

## 12. Rulings on the author's STOPs

The architect ruled each STOP (`design/agent-reports/architect-w14s3-spec-stops.md`);
the texts and rows above carry the rulings.

1. **The "together" expected set (MD11 (a)): not built in stage 3.**
   Expected seats are per root only (section 2). The together set would
   refuse a creator's own independent seed given by `--keys` alone at a
   letter no plate names (CARD2's seat C, the second creator seat of one
   quorum, MD44 (a)) with T20c's "is root 1's child C", and "When create
   refuses a root" would then send the holder to replace a good root. A
   root child loaded with a passphrase at an unnamed letter is minted as
   an independent seed; the closing checklist's `verify` line, given the
   words `mr child` printed, fails before any deposit. FOLLOWUPS
   `w14s3-spec-4`.
2. **`--letters` given, an unnamed walked letter**: matched and
   unfingerprinted print nothing (their per-seat lines say it); mixed
   prints the failure line and the run exits 1.
3. **T23's condition**: over all walked seats (some fails, none matches).
4. **A `--letters` letter whose only seat is the hot seat**: that seat is
   checked as any seat `--letters` names (master's walk skips no seat);
   T17 would say the letter is on no seat, which the card contradicts.
5. **AT26's "; it makes no other card"**: kept (true while the own-root
   form is deferred); it goes with that form (section 1a).
6. **Line orders**: (a) the hint lines after the per-letter lines; (b)
   the G1 lines right before "root <n> makes seats …"; (c) the no-card
   usage refusal right after the root is read, before the passphrase;
   (d) the heading addition as its own line right after the heading; (e)
   the later-card index line right before the later-card line; (f) the
   T11m warning prints even when the same root then meets the no-seat
   refusal.
7. **G10b**: root runs only, once per letter-A seed a `creator` role
   lists (never the hot seat), beside master's stdout letter-A line,
   which the saved report keeps. Only a creator's kit labels that plate
   "seed A (your own seed, not a root)" (`crates/mr-codec/src/kits.rs@e329ab29:L2260-2270` "k.role == Role::Creator"),
   so G10b never prints for another letter-A seed.
8. **A named letter grown on the first card**: "(index <i>, named on the
   plate)".
9. **A when-create-refuses row for G5**: added (section 11 item 19), and
   step 4's sentence "No refusal asks a co-signer to change a seed (…)"
   is deleted whole, since that row asks for one.
10. **A seat whose letter two plates name and whose key is neither's
    child**: expected of the lower-numbered root.
11. **`--accept-grown-cosigner` and G11**: added in stage 3, G5 as the
    note writes it (D4; MD18 (b)).
12. **`--accept-grown-cosigner` without `--root`**: the parser's `requires`, as
    `--root-first-card` (architect w14s3-plan-stops Q1).
13. **Empty walked set**: the nothing-to-walk refusal (architect
    w14s3-plan-stops Q2).

## 13. What this spec does not cover

The own-root form (section 1a); the GUI (stage 4's Sitting build); seat
seeds as parents (stage 5's `--grown`); the frozen design note's text;
later-card rows in the gate (no fixture; Rust rows cover them).
