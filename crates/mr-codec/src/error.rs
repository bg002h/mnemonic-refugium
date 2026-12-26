//! `mr_codec::Error`: one variant per refusal class, each carrying the text
//! the spec (or, where the spec is silent, the plan) pins.
//!
//! M1 holds the classes the scaffold touches; each later phase adds the
//! classes of its rules, with the spec's text, and the exact text is part of
//! the Go port's contract (plan §4).

/// \<the seat-key pointer\> (spec §5c *If a seat's key is in doubt*; the spec
/// fold "Seat advice simplified", ruled "Simplify first", 2026-10-07): where
/// `mr` cannot prove which key a seat holds, or at which seat a key belongs,
/// its refusal names the seat or seats and the reason and ends with this,
/// with no remedy of its own.
pub const SEAT_KEY_POINTER: &str = "see \"If a seat's key is in doubt\" in `mr --help`";

/// The procedure [`SEAT_KEY_POINTER`] names, which `mr --help` prints after
/// its list of verbs: spec §5c *If a seat's key is in doubt*, word for word,
/// its lines as the spec wraps them.
pub const SEAT_KEY_PROCEDURE: &str = r#"If a seat's key is in doubt

`mr` stopped because it cannot prove which key a seat holds. A
fingerprint, a letter, an `@j=` number or a seat map you type is not
evidence of a seat, so never change one of them just to get past the
stop. For each seat it names:

1. The seat's holder loads their own seed, with the passphrase the
   wallet uses, on their own signer (the seed itself; in root mode
   the root's child, loaded on your signer from the words `mr child
   … MR1_CARD` prints on the offline computer, never the root; a
   conventional BIP-85 child only for the hot seat) and exports the
   key at the seat's origin
   path: the path `mr`'s refusal names as the seat's ("this seat's
   path"), the role table prints, or `md inspect MD1_STRINGS` prints
   for an md1. That export, the `[fingerprint/path]xpub` record, is
   the seat's key and its master fingerprint. A path decides no key:
   take no key and no fingerprint for the seat from another card,
   plate, record or note, or from `mr`'s messages. An export made
   without the passphrase, or with a wrong one, is another key, and
   the holder's own `mr verify`, run the same way, passes it: in `mr
   upgrade` step 3's `pubkeys` check shows it, or at a seat the md1
   does not key the witness refuses it; in a first `mr create` nothing
   shows it, and the card is made for the key exported, so export it
   as the wallet will be used. A holder who cannot load the seat's
   seed (lost, or sealed for an heir) exports nothing. In `mr upgrade`
   of an md1 that keys every seat, step 3 encodes the md1 again with
   its own key there and no `--fingerprint` at all. On an md1 that
   does not key the seat, nothing replaces the export: the seat's
   plate fills it, and the witness checks it.
2. Compare the export with what the run used for the seat: the plate
   or record given, and in `mr upgrade` the md1's own key and
   fingerprint for the seat (`md inspect MD1_STRINGS` prints its
   fingerprint and origin path). Compare the keys, never xpub text:
   one key's xpub text differs from device to device and from md's (an
   xpub carries its parent's fingerprint, which md, not storing it,
   leaves 00000000). For an md1, the comparison is step 3's: encode it
   again with the export's xpub at this seat (at a seat whose holder
   cannot export, with the md1's own: nothing is compared there, the
   key being the md1's) and compare the `pubkeys` `md inspect --json`
   prints (at a seat the md1 does not key, only the fingerprint, the
   witness checking the key). For a plate or
   record, compare the seat check `mr` prints for it with the one `mr
   verify --keys` prints for the export. An heir who cannot ask the
   holder compares the plate's seat check, which `mr`'s refusal prints
   (or `mr verify --keys` beside the plate's seat where it is seated),
   with the `--seat-check` value the kit notes or bag sheet give. If
   their key halves (the first 16 hex digits) differ, the plate is not
   this seat's key: use the seat's plate from another kit, or its
   seed. If the values match, the plate holds the seat's key and only
   its fingerprint is missing or wrong: `mr export` and `mr member
   --for-spend` take it with a warning. Never mint a plate with the
   card's fingerprint.
3. Fix what differs, from the export (an heir without one stops at
   step 2's reading; an md1's seat whose holder cannot export takes
   the md1's own key, below), never by typing a value:
   - a plate or record: give the export in its place, or mint the mk1
     plate again from it with `mk encode --xpub XPUB
     --origin-fingerprint FP --origin-path "PATH" --policy-id-stub
     STUB`, XPUB and PATH the export's, FP the export's or the
     `00000000` the card declares for the seat, STUB the one `mr
     decode` prints for the card (on a card without fingerprints,
     `--privacy-preserving` in place of `--origin-fingerprint FP`);
   - an md1 whose fingerprint for the seat is missing or differs from
     the export's: encode the md1 again with md, `md encode "TEMPLATE"
     --key @i=XPUB_i --fingerprint @i=FP_i … --network NETWORK`,
     NETWORK `mainnet`, `testnet`, `signet` or `regtest` (md's names:
     md refuses `mr`'s `main`), TEMPLATE the template
     `md inspect MD1_STRINGS` prints with each `@i` followed by its
     origin path without `m/`
     (`@0/48'/0'/0'/2'/<0;1>/*`), in double quotes, one `--key` for
     each seat the md1 keys, XPUB_i, for the seat being fixed, the
     xpub of its holder's export (where its holder cannot export, a
     lost or sealed seed, the md1's own, and then no `--fingerprint`
     at all), and for every other seat the md1 keys the md1's own as
     `md descriptor MD1_STRINGS --network NETWORK` prints it (on an
     md1 that keys only some seats, which md prints no xpub of, each
     such seat's holder's export; the check below proves each export
     is the md1's key), and each FP_i from that seat's holder's export
     (a declared `00000000` kept), or no `--fingerprint` at all. Then
     run `md inspect --json` on the old md1 and on the new: if their
     `pubkeys` differ in any entry, discard the new md1, since an xpub
     was not the md1's (for that seat, the next case applies); with
     the md1's own xpub at every seat they match by construction, and
     the new md1, given no `--fingerprint`, declares no fingerprints.
     When the `pubkeys` match, this changes no script and moves no
     funds;
   - an md1 whose key for the seat is not the export's: find whose
     export at that path it is, comparing keys as step 2 says (the
     `pubkeys` check above, with that holder's export at this seat).
     The seed whose export it is holds that seat (one seed in two
     seats takes one letter); a conventional (0 … 15) BIP-85 child's
     key at a cold seat cannot be kept (the hot/cold guardrail): move
     the funds with `mr
     create`; a key no holder's export gives is another wallet's: do
     not upgrade with this md1;
   - in `mr create`, a seat's holder is the one your template, as you
     typed it, puts there: bind each holder's export by that typed
     number (`--keys "@j=RECORD"`), exported at the path `mr`'s
     refusal names as that seat's path; a kit plate `mr` printed is
     bound by the typed number its kit line names ("seat @i (typed
     @j)"); a seat map gives one letter per stored seat, in the order
     `mr units` prints (a map from your kit notes is in that order
     already).
4. Rerun `mr` with each seat's key given as its holder's export, each
   record in double quotes, or with the holder's seed in `--seeds`,
   which also gives the seat's letter.
5. Before any deposit, check the card: each holder runs, with their
   own seed, the `mr verify` line the run's closing checklist or their
   kit notes give; a re-minted card must show the digest its kit
   notes give (`mr verify MR1_CARD --digest DIGEST`, never the digest
   the re-mint prints); and a first `mr create` is read against your
   own plan in its role table."#;

// ---- root mode's shared texts (spec §5c *Root mode*; plan fold I D2, D7) --

/// The thirteen procedures of spec §5c *Root mode* (the procedure
/// pointer's closed list, numbered 1 to 13, in the spec's order).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Procedure {
    /// 1. "The offline computer".
    TheOfflineComputer,
    /// 2. "Choosing a root passphrase".
    ChoosingARootPassphrase,
    /// 3. "The first sitting".
    TheFirstSitting,
    /// 4. "When create refuses a root".
    WhenCreateRefusesARoot,
    /// 5. "When a day-0 check fails".
    WhenADay0CheckFails,
    /// 6. "Where each item is stored".
    WhereEachItemIsStored,
    /// 7. "Restoring from the root plate".
    RestoringFromTheRootPlate,
    /// 8. "Re-minting a lost card".
    ReMintingALostCard,
    /// 9. "Recovery without mr".
    RecoveryWithoutMr,
    /// 10. "Rehearsing the root".
    RehearsingTheRoot,
    /// 11. "Rehearsing a seed's passphrase".
    RehearsingASeedsPassphrase,
    /// 12. "A forgotten passphrase".
    AForgottenPassphrase,
    /// 13. "An heir spending".
    AnHeirSpending,
}

impl Procedure {
    /// The section's name, fixed by the spec (§5c, the procedure pointer's
    /// closed list).
    pub fn name(self) -> &'static str {
        match self {
            Procedure::TheOfflineComputer => "The offline computer",
            Procedure::ChoosingARootPassphrase => "Choosing a root passphrase",
            Procedure::TheFirstSitting => "The first sitting",
            Procedure::WhenCreateRefusesARoot => "When create refuses a root",
            Procedure::WhenADay0CheckFails => "When a day-0 check fails",
            Procedure::WhereEachItemIsStored => "Where each item is stored",
            Procedure::RestoringFromTheRootPlate => "Restoring from the root plate",
            Procedure::ReMintingALostCard => "Re-minting a lost card",
            Procedure::RecoveryWithoutMr => "Recovery without mr",
            Procedure::RehearsingTheRoot => "Rehearsing the root",
            Procedure::RehearsingASeedsPassphrase => "Rehearsing a seed's passphrase",
            Procedure::AForgottenPassphrase => "A forgotten passphrase",
            Procedure::AnHeirSpending => "An heir spending",
        }
    }
}

/// <the procedure pointer "NAME"> (spec §5c *The procedure pointer*), printed
/// `see "NAME" in `mr --help``: the one builder of a root-mode pointer.
pub fn procedure_pointer(p: Procedure) -> String {
    format!("see \"{}\" in `mr --help`", p.name())
}

/// The thirteen procedure sections, `(name, body)` in the spec's order, as
/// spec §5c carries them (cleaned per the owner's O2 ruling). Generated from
/// the spec copy by `scripts/fold-i-clean-procedures.py --rust`; `mr --help`
/// prints them after [`SEAT_KEY_PROCEDURE`] ([`help_procedures`]) and the
/// creator's kit notes print section 9, "Recovery without mr", from here.
pub const ROOT_PROCEDURES: [(&str, &str); 13] = include!("root_procedures.in");

/// The fold J pages, `(title, body)`: "For a co-signer", "For an heir" and
/// "The journal" (spec §5d *Kit notes and pages*), then "Adding a person
/// (addendum)", "Replacing a seat" and "A new set when letters run out"
/// (spec §5e *`mr procedure`: J2's pages*, "Replacing a seat" with the
/// parenthesis spec §5f *What J3 changes*, item 2, rewords), then
/// "Something is lost or stolen: first steps", "A seed plate or signer is
/// stolen", "The root plate is stolen", "A card copy or an mk1 plate copy
/// is lost or stolen", "A lost item, kept as lost", "An heir finds a chain
/// in the kit" and "The journal: first pages" (spec §5f *`mr procedure`:
/// J3's pages*). Generated from the spec's §5d, §5e and §5f by
/// `scripts/fold-i-clean-procedures.py --fold-j`; `mr --help` prints them
/// after the thirteen sections ([`help_procedures`]) and `mr procedure`
/// lists them last ([`procedure_pages`]).
pub const FOLD_J_PAGES: [(&str, &str); 13] = include!("fold_j_pages.in");

/// Every page `mr procedure` lists and `mr --help` prints after its list of
/// verbs, `(title, body)`, in their order (spec §5d *Kit notes and pages*):
/// [`SEAT_KEY_PROCEDURE`] (its first line the title, then an empty line,
/// then its body), the thirteen [`ROOT_PROCEDURES`], then [`FOLD_J_PAGES`].
pub fn procedure_pages() -> Vec<(&'static str, &'static str)> {
    let (title, body) = SEAT_KEY_PROCEDURE
        .split_once("\n\n")
        .unwrap_or((SEAT_KEY_PROCEDURE, ""));
    let mut v = vec![(title, body.trim_end())];
    v.extend(ROOT_PROCEDURES);
    v.extend(FOLD_J_PAGES);
    v
}

/// A page's name (spec §5d *Kit notes and pages*): its title in lower case,
/// each run of characters other than a-z and 0-9 replaced by one "-", with
/// no "-" at either end ("If a seat's key is in doubt" is
/// `if-a-seat-s-key-is-in-doubt`).
pub fn page_name(title: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in title.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c);
        } else {
            dash = true;
        }
    }
    out
}

/// What `mr --help` prints after its list of verbs (spec §5c, §5d): fold H's
/// [`SEAT_KEY_PROCEDURE`], a blank line, then the thirteen sections and the
/// thirteen [`FOLD_J_PAGES`], each its name, a blank line, its body, the
/// sections separated by a blank line.
pub fn help_procedures() -> String {
    let mut t = SEAT_KEY_PROCEDURE.trim_end().to_owned();
    for (name, body) in ROOT_PROCEDURES.into_iter().chain(FOLD_J_PAGES) {
        t.push_str("\n\n");
        t.push_str(name);
        t.push_str("\n\n");
        t.push_str(body);
    }
    t
}

/// The no-`mr` sheet (spec §5c *Root mode*): section 9, "Recovery without
/// mr", as the lines of the creator's kit notes: its name, an empty line,
/// then its body, one note per line.
pub fn no_mr_sheet() -> Vec<String> {
    let (name, body) = ROOT_PROCEDURES[8];
    let mut v = vec![name.to_owned(), String::new()];
    v.extend(body.lines().map(str::to_owned));
    v
}

/// The seed rehearsal line's reference in a kit that holds its card loose
/// (the creator, a co-signer, an open heir) on a card with fingerprints
/// (spec §7 `create` *Root mode: kits*, `<REFERENCE>`, by kit mode), `net`
/// the card's network. Off mainnet the command names it (errata E119): run
/// without it, `mr decode` shows the card as a mainnet card.
pub fn rehearsal_ref_loose(net: crate::Network) -> String {
    let on = if net == crate::Network::Main {
        String::new()
    } else {
        format!(" --network {net}")
    };
    format!(
        "the master fingerprint `mr decode MR1_CARD{on}` lists for its seat (a hot child's parent that fills no seat: the one these notes give for it)"
    )
}

/// The reference in a sealed or executor-mode heir's kit, on a card with
/// fingerprints.
pub const REHEARSAL_REF_CLOSED: &str = "the master fingerprint this kit's seat-key line for its seat gives, never the card in the bag (or with the executor)";

/// The reference in a sealed or executor-mode heir's kit, on a card without
/// fingerprints (the kit's seat-key lines; `closed_own_seat_note`'s check).
pub const REHEARSAL_REF_CLOSED_NO_FP: &str = "the xpub the signer shows at each of this kit's seat-key lines' origin path, matched against that line";

/// The reference in a kit that holds its card loose, on a card without
/// fingerprints: the device-record check, `net` the card's network.
pub fn rehearsal_ref_loose_no_fp(net: &str) -> String {
    format!(
        "the record the signer exports at the seat's origin path (this kit's 'seat @<i> (letter <L>): origin path' line) with the passphrase entered, given to `mr verify MR1_CARD --network {net}` with `--keys`, beside this kit's mk1 plates and the `--seat-check` values these notes give: it passes when it prints a line beginning `record <k> → seat @<i>`"
    )
}

/// The seed rehearsal line (spec §7 `create` *Root mode: kits*), in the
/// notes of every kit that holds an ms1 plate of a seed other than a root
/// plate, on every card, printed unconditionally with respect to passphrases.
/// `root_run` adds "(never a root plate …)" (a `--root` run only);
/// `reference` is the kit mode's `<REFERENCE>`.
pub fn seed_rehearsal_line(root_run: bool, reference: &str) -> String {
    format!(
        "if a seed in this kit{} has a passphrase of its own, rehearse it every year on the signer that holds the seed, never wiping or re-importing the seed for this check; check it against {reference}. If you cannot recall it: deposit nothing more to this card's shapes, and never power off or update a signer that still has it; {}",
        if root_run {
            " (never a root plate: the root's check is `mr child --check`)"
        } else {
            ""
        },
        procedure_pointer(Procedure::RehearsingASeedsPassphrase)
    )
}

/// **T22, seed form** (spec §5c *Root mode*, the passphrase warning), seed
/// `n`: printed on stderr whenever `create` or `upgrade` is given a seed's
/// own non-empty passphrase.
pub fn t22_seed_form(n: usize) -> String {
    format!(
        "warning: passphrases are hard to remember over years. Forget this one and seed {n}'s plate restores nothing (another wallet), and on most signers, which ask for it at each start, this seat can no longer sign: its coins then spend only through the card's other paths, while they can; nothing can recover it, not `mr`, not a plate, not a kit. `mr` writes it nowhere: keep it apart from every plate and every kit, and rehearse it every year on the signer that holds the seed, never wiping or re-importing the seed for this check: your kit's yearly line gives the reference to check it against; {}",
        procedure_pointer(Procedure::RehearsingASeedsPassphrase)
    )
}

/// The history-off line (spec §5c *Root mode*), printed first by `mr root`
/// and in the notes before the first `mr child` line.
pub const HISTORY_OFF_LINE: &str = "on the offline computer, before typing a root or any words: start a shell that keeps no history (bash or zsh: `unset HISTFILE` as its first command; fish: start it as `fish --private`; dash keeps none), or use a live system with no persistent storage";

/// The wipe line (spec §5c *Root mode*): the sitting's last line and the
/// last step of every standalone procedure, at its end.
pub const WIPE_LINE: &str = "wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down";

/// The destroy line (spec §7 `mr root`) up to its pointer, which is
/// <the procedure pointer "The first sitting"> ([`destroy_line`]). The
/// same line is the `--root` closing checklist's last line.
pub const DESTROY_LINE_BODY: &str = "destroy nothing until the root check (`mr child --check`) has passed on each root's kept plate and the closing checklist's `verify` lines pass; then destroy this paper root, every paper copy of its children's words, the record of your flips, rolls or draws, for each root every plate of it but the one that passed the root check, every heir plate that failed its check (grind or cut through every character), and any copy of an ms1 string `create` printed that is written on paper, photographed or saved in a file (never a plate this line keeps: each root's plate that passed the root check, each heir's plate that passed its check, and the hot child's plate where a role lists `hot`): each is this root or a seed it made; ";

/// The destroy line whole: [`DESTROY_LINE_BODY`] and its pointer.
pub fn destroy_line() -> String {
    format!(
        "{DESTROY_LINE_BODY}{}",
        procedure_pointer(Procedure::TheFirstSitting)
    )
}

/// **T22, root form** (spec §5c *Root mode*, the passphrase warning): printed
/// on stderr whenever a non-empty root passphrase is typed and its repeat
/// matches (`mr root`, `mr child`, `create --root -`).
pub const T22_ROOT_FORM: &str = "warning: passphrases are hard to remember over years. Forget this one and the root plate restores nothing: the seeds it made then live only on your signers (and heirs' plates), and are lost when those signers are; nothing can recover it, not `mr`, not a plate, not a kit. `mr` writes it nowhere: keep it apart from every plate and every kit, and rehearse typing it every year (your kit's yearly `mr child --check` line tests it)";

/// **T23** (spec §5c *Root mode*): every root mismatch message names the
/// possibility of a passphrase.
pub const T23: &str = "if this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys";

/// The end of every root child's words print (ST-C-01, E79): in the place
/// of K13's "these words carry no passphrase", for a child may have been
/// given a passphrase of its own (spec `design/SPEC_mr_sitting.md` §14.9).
pub const CHILD_WORDS_END: &str = "load these words with the passphrase this seed was given when it was made, or with none if it was given none, and export their keys with the same";

/// ST-C-03: `mr child` asks a failing letter's own passphrase (§14.9 item 3).
pub fn child_pass_prompt(letter: char) -> String {
    format!("seed {letter}'s own passphrase, if it was given one (empty for none; not shown):")
}

/// ST-C-04: the letter still does not match with the passphrase typed
/// (§14.9 item 4), `seat` the first checked seat of the letter whose
/// fingerprint is not the re-check's.
pub fn child_pass_still_no_match(letter: char, seat: usize) -> String {
    format!(
        "letter {letter} (seat @{seat}): not a child of this root with the passphrase typed for seed {letter} either; a mistyped passphrase gives another fingerprint: run again and type it"
    )
}

/// The procedure-end wipe clause (spec §5c *Root mode*) that ends every `mr
/// child` run, with its pointer, <the procedure pointer "The offline
/// computer">.
pub fn procedure_end_clause() -> String {
    format!(
        "do not wipe the offline computer in the middle of a procedure: at a first card's sitting it is wiped once, at its end, after the closing checklist; {} says when each other procedure ends",
        procedure_pointer(Procedure::TheOfflineComputer)
    )
}

/// What a `--check` run adds to [`procedure_end_clause`] (spec §5c *Root
/// mode*): the lone check wipes at once.
pub fn check_now_line() -> String {
    format!("after this check on its own (the yearly rehearsal): now: {WIPE_LINE}")
}

// ---- root mode's `create` texts (spec §5c *Root mode*, §7 `create`) --------

/// The root-refusal tail's head (spec §5c *Root mode*, "The root-refusal
/// tail"): ended by <the procedure pointer "When create refuses a root">
/// ([`root_refusal_tail`]). Used by T6, T11m in both forms, the
/// disjoint-mask and `--seeds`-in-mask refusals, T20c and T20r.
pub const ROOT_REFUSAL_TAIL_HEAD: &str = "nothing is minted: keep this root's paper, destroy nothing, and never wipe a signer that holds someone else's seed; ";

/// The root-refusal tail whole: [`ROOT_REFUSAL_TAIL_HEAD`] and its pointer.
pub fn root_refusal_tail() -> String {
    format!(
        "{ROOT_REFUSAL_TAIL_HEAD}{}",
        procedure_pointer(Procedure::WhenCreateRefusesARoot)
    )
}

/// The default root-plate label (spec §5c *Root mode*, "Label"; T24 quotes
/// it, and the creator's kit notes print it as the plate's label).
pub const DEFAULT_LABEL: &str = "may hold funds at nonstandard derivation paths; keep it; never load it on a signer or online device";

/// A `--root` run's report starts with it (spec §7 `create` *Shapes and
/// root mode*).
pub const ROOT_MODE_FIRST_LINE: &str = "root mode: run this only on the offline computer, in a shell with history off, and end with the wipe line";

/// **T2** (spec §3 *Shapes*): `--no-fingerprints` with `--root`.
pub const T2_NO_FINGERPRINTS: &str = "root mode needs fingerprints on the card: a wrong root passphrase gives children with the right letters and other keys";

/// The sitting wipe clause (spec §5c *Root mode*) T20r carries.
pub const SITTING_WIPE_CLAUSE: &str = "Do not wipe the offline computer yet: at this sitting it is wiped once, at its end, after the closing checklist.";

/// T23 as a sentence (spec §5c *Root mode*), as T20r carries it.
pub const T23_SENTENCE: &str = "If this root was made with a passphrase, run again and type it; a mistyped one gives these same letters with other keys.";

/// The "has no key" refusal's root tail (spec §7 `create` *Root mode:
/// keys*), for a seat whose letter `letter` root `root` makes, to export at
/// `path`: its `mr child` names `--letters <L>` (W-14 stage 1).
pub fn has_no_key_root_tail(network: &str, root: usize, letter: char, path: &str) -> String {
    format!(
        "`mr` never generates a seed: on the offline computer, `mr child --network {network} --letters {letter}`, root {root} typed at its prompt, prints root {root}'s child {letter}'s words; load them on this seat's signer with no passphrase and export the key at {path}; do not wipe the offline computer yet: at this sitting it is wiped once, at its end, after the closing checklist (the wipe line, its last step)"
    )
}

/// **T5** (spec §5c *Root mode*): root `n` is a seat's, on `what` (a card id
/// or "key record").
pub fn t5_root_fills_a_seat(root: usize, seat: u8, what: &str) -> String {
    format!(
        "root {root} fills seat @{seat} of {what}: a root may go on no signer; choose another root"
    )
}

/// **Mask warning, two roots** (W-14 stage 3, section 3.3): roots `n` and
/// `m` both name letter `letter`; stderr.
pub fn roots_share_warning(n: usize, m: usize, letter: char) -> String {
    format!(
        "warning: roots {n} and {m} both name letter {letter}: the key match says whose child is seated"
    )
}

/// **G1** (W-14 stage 3, section 3.3; stdout): a root-made seat that is not an
/// expected seat of its root.
pub fn g1_line(seat: u8, letter: char, root: usize, index: u32) -> String {
    format!("seat @{seat} (letter {letter}): grown from root {root} at BIP-85 index {index}")
}

/// **G5** (W-14 stage 3, section 3.3; exit 8, overridable): a co-signer's seat
/// made by a root.
pub fn g5_refusal(seat: u8, letter: char, name: &str, root: usize) -> String {
    format!(
        "seat @{seat} (letter {letter}) is co-signer {name}'s, and it is grown from root {root}: whoever holds root {root}'s plate signs for {name} too, so the quorum is weaker than it looks\nwhy: a co-signer's seed should be their own\noverride: --accept-grown-cosigner"
    )
}

/// **G5 with the override** (stderr).
pub fn g5_override_warning(name: &str, seat: u8, root: usize) -> String {
    format!(
        "warning: co-signer {name}'s seat @{seat} is grown from root {root} (--accept-grown-cosigner): whoever holds root {root}'s plate signs for {name} too"
    )
}

/// **G11** (invalid input, exit 2): the override given and no co-signer's seat grown.
pub const G11_TEXT: &str = "`--accept-grown-cosigner`: no co-signer's seat is grown in this run";

/// **G6** (stderr): an executor's seat made by a root.
pub fn g6_warning(name: &str, seat: u8, letter: char, root: usize) -> String {
    format!(
        "warning: executor {name}'s seat @{seat} (letter {letter}) is grown from root {root}: whoever holds root {root}'s plate can sign as the executor too"
    )
}

/// **G10b** (stderr): a creator's letter-A seed in a root run; without the
/// "warning: " prefix, which `Report::warn` adds.
pub fn g10b_warning(ordinal: usize, seat: u8) -> String {
    format!(
        "seed {ordinal} (letter A) fills seat @{seat}: letter A is the letter roots have by convention; its plate's label says \"seed A (your own seed, not a root)\""
    )
}

/// **T11m warning** (W-14 stage 3, section 3.3): root `root`'s plate names
/// `letter`, which no non-hot seat of the card takes; stderr.
pub fn t11m_warning(root: usize, letter: char) -> String {
    format!(
        "warning: root {root}'s plate names {letter}, which no seat of this card takes: if a seat should hold root {root}'s child {letter}, check `--seat-map` and the roles; otherwise the plate's list is out of date from here on, and this card and its kit notes list the letters root {root} grows"
    )
}

/// **Mask warning, a co-signer's or executor's seat** (W-14 stage 3, section
/// 3.3): `holder` is "co-signer" or "executor"; stderr.
pub fn cosigner_seat_warning(
    root: usize,
    letter: char,
    holder: &str,
    name: &str,
    seat: u8,
) -> String {
    format!("warning: root {root}'s plate names {letter}, which is {holder} {name}'s seat @{seat}")
}

/// **Mask warning, no role** (W-14 stage 3, section 3.3): root `root`'s
/// plate names `letter`, which seat `seat` has and no role lists; stderr.
pub fn no_role_seat_warning(root: usize, letter: char, seat: u8) -> String {
    format!(
        "warning: root {root}'s plate names {letter}, which seat @{seat} has, and no role lists it"
    )
}

/// **Mask warning, a `--seeds` seed** (W-14 stage 3, section 3.3): seed
/// `seed` has letter `letter`, which root `root`'s plate names, and is not
/// that child; stderr.
pub fn seed_stale_warning(seed: usize, letter: char, root: usize) -> String {
    format!(
        "warning: seed {seed} has letter {letter}, which root {root}'s plate names, and is not root {root}'s child {letter}: the plate's list is stale from here on; the card governs"
    )
}

/// **The no-seat refusal** (W-14 stage 3, section 3.3), a plain failure:
/// no seat of the card is grown from root `root`; `list` is the letters its
/// plate names ("B and D"), empty for a plate that names none.
pub fn no_seat_grown(root: usize, list: &str) -> String {
    let named = if list.is_empty() {
        "its plate names no letter".to_owned()
    } else {
        format!("its plate names letters {list}")
    };
    format!(
        "no seat of this card is grown from root {root} ({named}): every root grows at least one seat on its first card. {}",
        root_refusal_tail()
    )
}

/// **T20c** (spec §7 `create` *Root mode: keys*): seat `seat` (letter
/// `letter`) of root `root` has a key that is not its child's at `path`;
/// seat `matched` (letter `matched_letter`) matched with the root
/// (`fingerprint`), its passphrase and the network (`network`, base index
/// `base`). `fact` is the fact line, when seat `seat`'s key is another child
/// of the root.
#[allow(clippy::too_many_arguments)]
pub fn t20c(
    seat: u8,
    letter: char,
    root: usize,
    path: &str,
    matched: u8,
    matched_letter: char,
    fingerprint: &str,
    network: &str,
    base: u32,
    fact: Option<&str>,
) -> String {
    format!(
        "seat @{seat} (letter {letter}) is root {root}'s child {letter}, but the key given is not its key at {path}. Seat @{matched} (letter {matched_letter}) matched with this root (fingerprint {fingerprint}), its passphrase and the network ({network}, base index {base}), so none of them is the cause: a mistyped passphrase gives these same letters with other keys on every seat. {}{}",
        fact.map(|f| format!("{f}. ")).unwrap_or_default(),
        root_refusal_tail()
    )
}

/// The fact line of T20c and T20r (spec §7 `create` *Root mode: keys*):
/// seat `seat`'s key is root `root`'s child `child`'s; with the seat map,
/// seat `seat` (path `path`) is letter `letter`, listed by `who_letter`, and
/// letter `child` is at seat `at` (path `at_path`), listed by `who_child`.
#[allow(clippy::too_many_arguments)]
pub fn t20_fact_line(
    seat: u8,
    root: usize,
    child: char,
    path: &str,
    letter: char,
    who_letter: &str,
    at: u8,
    at_path: &str,
    who_child: &str,
) -> String {
    format!(
        "seat @{seat}'s key is root {root}'s child {child}'s; with this `--seat-map`, seat @{seat} (path {path}) is letter {letter}, listed by {who_letter}, and letter {child} is at seat @{at} (path {at_path}), listed by {who_child}"
    )
}

/// **T20r** (spec §7 `create` *Root mode: keys*): no child seat of root
/// `root` that was given a key matches. `seats` and `letters` are the failing
/// seats and their letters; `facts` the fact lines of those seats whose key
/// is another child of the root.
pub fn t20r(
    root: usize,
    seats: &[u8],
    letters: &[char],
    fingerprint: &str,
    network: &str,
    base: u32,
    facts: &[String],
) -> String {
    let seats: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
    let letters: Vec<String> = letters.iter().map(char::to_string).collect();
    let facts: String = facts.iter().flat_map(|f| [f.as_str(), ". "]).collect();
    format!(
        "seat(s) {} (root {root}'s children {}) do not match the keys given. This run's root fingerprint is {fingerprint}, network {network}, base index {base}: compare them with what `mr child` printed. {T23_SENTENCE} {facts}{SITTING_WIPE_CLAUSE} {}",
        seats.join(", "),
        letters.join(", "),
        root_refusal_tail()
    )
}

/// A `00000000` record a root child's key replaces (spec §7 `create` *Root
/// mode: keys*): `seat` is the seat as the prints name it.
pub fn zero_replaced_root_child(seat: &str, root: usize, letter: char, fp: &str) -> String {
    format!(
        "seat {seat}: the key's fingerprint 00000000 is replaced by root {root}'s child {letter}'s {fp}; mint any mk1 plate of this seat with `mk encode --origin-fingerprint {fp}`, as the `mk encode` lines printed here do, never from the record; in the closing checklist's `verify` line, write {fp} in place of 00000000"
    )
}

/// "root \<n> is on no signer: …" (spec §5c *Root mode*).
pub fn root_on_no_signer(root: usize) -> String {
    format!("root {root} is on no signer: if you made it on one, wipe it there before you deposit")
}

/// **G10a** (W-14 stage 3, section 3.2): root `root`'s plate has letter
/// `letter`, not A, so it names no letter; stderr.
pub fn g10a_warning(root: usize, letter: char) -> String {
    format!(
        "warning: root {root} has letter {letter}: a root has letter A by convention, and only a letter-A plate's words 1\u{2013}2 name letters; this plate names none"
    )
}

/// The root-fingerprint line (spec §5c *Root mode*), stderr only.
pub fn root_fingerprint_line(root: usize, fingerprint: &str, network: &str, base: u32) -> String {
    format!(
        "root {root}'s fingerprint with this passphrase: {fingerprint}; network {network}, base index {base}"
    )
}

/// The passphrase line (ST-C-02, E79; K16's place), printed in every `--root`
/// run.
pub fn root_passphrase_line(root: usize) -> String {
    format!(
        "if root {root} has a passphrase, it is your secret alone; no heir needs it (an heir needs only the passphrase their own seed was given, if any); with the root plate it spends every shape at once; keep it apart from every plate and every kit"
    )
}

/// **T24** (spec §5c *Root mode*): the label warning, root `root`.
pub fn t24_label_warning(root: usize) -> String {
    format!(
        "warning: `--root-label-set-id` puts this card's set id on root {root}'s label and says plainly that the plate is a seed-set root that holds no coins itself. The label then destroys the root plate's plausible deniability: it tells a finder what the plate is, and the set id moves with the root's passphrase, so anyone holding the plate and its label can test a guessed passphrase offline, and learn whether it has one. It might help with future spending if the information elsewhere (every card copy and the first card's notes) is lost. Without this flag the label is ambiguous (\"{DEFAULT_LABEL}\") and carries no set id, and only the bare plate is deniable"
    )
}

/// The root plate's string line (spec §5c *Root mode*), stderr's seed-print
/// channel only.
pub fn root_plate_line(root: usize, ms1: &str) -> String {
    format!("root {root}'s plate: engrave this ms1 string: {ms1}")
}

/// A root-made seed's plate line (spec §5c *Root mode*), stderr's seed-print
/// channel only.
pub fn root_made_plate_line(kit: &str, letter: char, ms1: &str) -> String {
    format!("kit {kit}, ms1 plate of {letter}: engrave this ms1 string: {ms1}")
}

/// The letter-A line (spec §5c *Root mode*): seed `n` at seat `seat` has
/// letter A, like root `root`.
pub fn letter_a_like_root(n: usize, seat: u8, root: usize) -> String {
    format!(
        "seed {n} (seat @{seat}) has letter A, like root {root}: tell the plates apart by their labels"
    )
}

/// The label of a creator's own letter-A plate in a `--root` run (spec §5c
/// *Root mode*).
pub const OWN_A_LABEL: &str = "seed A (your own seed, not a root)";

/// Added when the hot child lands on A and a role lists `hot` (spec §5c
/// *Root mode*).
pub const TWO_LETTER_A_PLATES: &str =
    "two letter-A plates in this kit: only the hot child's goes on a hot device";

// ---- root mode's kit texts (spec §5c *Root mode*, §7 `create` *Root mode:
// kits* and *Re-mint lines on a shapes or root-mode card*; plan fold I FI-7) --

/// The plain label of root `n`'s plate under `--root-label-set-id` (spec §5c
/// *Root mode*, "Label"), `set_id` the card's.
pub fn plain_label(n: usize, set_id: &str) -> String {
    format!(
        "root {n}, letter A, of seed set {set_id}: a seed-set root; it holds no coins itself and rebuilds the set's seeds, by `mr child` on the offline computer; keep it while any card uses them; it is no card's plate and is never retired with one; never load it on a signer or hot device, and never decode it into one: use `mr child`; this plate restores keys, not the wallet: a card copy (any kit's) or this kit's re-mint sheet is also needed; first card only (a re-run at the first card's sitting, after a failed check or to print a plate's string again, is the same first card): never give this to `create` again"
    )
}

/// The label root `n`'s plate carries: the plain label when the set id is
/// given (`--root-label-set-id`), else the default label.
pub fn root_plate_label(n: usize, set_id: Option<&str>) -> String {
    match set_id {
        Some(id) => plain_label(n, id),
        None => DEFAULT_LABEL.to_owned(),
    }
}

/// The root-plate note of root `n` (spec §5c *Root mode*), in the creator's
/// first card's kit notes; its first pointer is <the procedure pointer
/// "Restoring from the root plate">, its second the sheet printed in these
/// notes. It carries the label's two moved sentences.
pub fn root_plate_note(n: usize) -> String {
    format!(
        "root {n}'s plate is an ms1 string but is no signer's seed: never decode it into a signer, never type its words into one, and never use a signer's codex32 import (a Coldcard's Import Codex32 or any other) on this plate (the ms1 restore note in these notes, if any, is for your other ms1 plates, never this one). On the offline computer, `mr child`, the plate typed at its prompt, prints the words of the seeds it made, which are what you load: {}; without `mr`: see \"Recovery without mr\", the sheet printed in these notes (also in the toolkit manual's `mr` chapter). A wallet that reads root {n}'s plate at standard paths shows nothing: never judge it worthless from that. Never give it to `create` after this first card's sitting (a re-run at that sitting, after a failed check or to print a plate's string again, is the same first card)",
        procedure_pointer(Procedure::RestoringFromTheRootPlate)
    )
}

/// The index line of root `n` on a first card (W-14 stage 3, section 3.4):
/// the letters its plate `named`, and each letter it grew (`letters`, with the
/// BIP-85 index of its child on the run's network); a letter the plate does
/// not name was added on `date` (a UTC date).
pub fn root_index_line(n: usize, named: &[u8], letters: &[(u8, u32)], date: &str) -> String {
    let names = if named.is_empty() {
        "its plate names no letter".to_owned()
    } else {
        let v: Vec<String> = named
            .iter()
            .map(|l| crate::header::letter_char(*l).to_string())
            .collect();
        format!("its plate names letters {}", crate::seeds::and_list(&v))
    };
    let parts: Vec<String> = letters
        .iter()
        .map(|(l, i)| {
            let how = if named.contains(l) {
                "named on the plate".to_owned()
            } else {
                format!("added {date}")
            };
            format!("{} (index {i}, {how})", crate::header::letter_char(*l))
        })
        .collect();
    format!(
        "root {n}: {names}; it has grown letters {} (BIP-85 BIP-39 application, English, 24 words, from the root's words and root {n}'s passphrase, typed from memory, none if it has none; it is written in no kit)",
        parts.join(", ")
    )
}

/// The index line of root `n` on a later card given `--root-letters` and no
/// `--root -` (W-14 stage 3, section 3.4).
pub fn root_index_line_later(n: usize, letters: &[u8]) -> String {
    let parts: Vec<String> = letters
        .iter()
        .map(|l| {
            format!(
                "{} (index and date in the notes of the card that grew it)",
                crate::header::letter_char(*l)
            )
        })
        .collect();
    format!(
        "root {n}: it has grown letters {} (BIP-85 BIP-39 application, English, 24 words, from the root's words and root {n}'s passphrase, typed from memory, none if it has none; it is written in no kit)",
        parts.join(", ")
    )
}

/// The one-root print (spec §7 `create` *Root mode: report* and *kits*).
pub fn one_root_line(n: usize) -> String {
    format!(
        "every seed of yours on this card comes from root {n}: whoever holds its plate and passphrase spends every shape, every hot wallet of these seeds included; keep it as you would keep all your seeds together, in your kit at a place apart from the card and from the first card's notes, which stay with a card copy"
    )
}

/// **T8** (spec §7 `create` *Root mode: day-0 checks*), root `n` on `net`,
/// `letters` root `n`'s mask letters as `mr child --letters` takes them
/// ("B,D": `chain_text::letters_csv`; W-14 stage 1), ended by <the procedure
/// pointer "When a day-0 check fails">; also the kit notes' T8 line.
pub fn t8_line(n: usize, net: &str, letters: &str) -> String {
    format!(
        "on the offline computer, with root {n} read from its plate, run `mr child --check --network {net} --letters {letters} MR1_CARD` at this sitting, typing the plate's ms1 string at its prompt; it exits 0 only when every letter of `--letters` matches its seat (it prints the per-seat lines, no words). If it passes: go on to the closing checklist, without wiping the offline computer or destroying anything yet. If it does not: deposit nothing, destroy nothing and keep the paper root; {}",
        procedure_pointer(Procedure::WhenADay0CheckFails)
    )
}

// ---- root mode's closing checklist (spec §6 "Unengraved sets", §7 `create`
// *Root mode: day-0 checks*) -------------------------------------------------

/// The first line's opening in a `--root` run (spec §6 "Unengraved sets").
pub const ROOT_OPENING: &str =
    "this set is unrecoverable until this card is engraved and the `verify` line below passes";

/// The words prefix (spec §5c *Root mode*), printed before every
/// closing-checklist line that types words.
pub const WORDS_PREFIX: &str = "on the offline computer, in the shell you started with history off (bash or zsh: `unset HISTFILE` first; fish: `fish --private`), never on your everyday computer: this line types seeds' words";

/// **T20, the `verify` line of a `--root` run** (spec §7 `create` *Root mode:
/// day-0 checks*), on `net` for the set `set_id`, ended by <the procedure
/// pointer "When a day-0 check fails">.
pub fn t20_line(net: &str, set_id: &str) -> String {
    t20_line_chain(net, set_id, &[])
}

/// T20's `verify` line on a new-root successor (spec §5e *It is that
/// root's first card*: each `mr verify` line it prints ends with \<chain
/// cards\>, AT4's): [`t20_line`] with `chain_text::chain_cards` of `chain`
/// before the command's closing backtick; `chain` empty gives [`t20_line`].
pub fn t20_line_chain(net: &str, set_id: &str, chain: &[Vec<String>]) -> String {
    let cards = if chain.is_empty() {
        String::new()
    } else {
        format!(" {}", crate::chain_text::chain_cards(chain))
    };
    format!(
        "after `create`, export each seat's key again now from its loaded signer (a co-signer exports again from theirs; not the file given to `create`, which `create` already checked; a seat whose signer is not at this sitting: its mk1 plate) and run `mr verify MR1_CARD --network {net} --set-id {set_id} --seeds - --keys \"KEY_1\" \"KEY_2\"{cards}` (at its seeds prompt, SEEDS_YOU_HOLD), MR1_CARD being this card's strings, SEEDS_YOU_HOLD every word set `mr child` printed for this card, and every other seed your role lists: its ms1 plate or its words, one seed per line, and KEY_1, KEY_2 and so on those fresh records and plates, one quoted value each (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds): it passes when it exits 0 and prints, for your seat, a line beginning `record <k> → seat @<i>` (a `, sc:…` suffix follows; it is the seat check, not a failure). If your signer's export has no fingerprint (you wrote `00000000` for `create`), write in its place the fingerprint `create` printed for that seat, as `[<fp>/<path>]XPUB`: a record left at `00000000` always fails this line. Deposit nothing until it passes. Never leave a seed out of `--seeds` to make this line pass. If it fails, never wipe a signer that holds someone else's seed (an heir's, a co-signer's, or yours from before); for a word set `mr child` printed (`mr child`, on the offline computer, and its prompt are where the root's passphrase is typed, never this line or a signer): {T23}; {}",
        procedure_pointer(Procedure::WhenADay0CheckFails)
    )
}

/// The heir plate check of heir `name` (spec §7 `create` *Root mode: day-0
/// checks*, as J2-PLAN-OPEN Q2 = B and the J2 plan's S1 fold reword it):
/// the placeholders are `<NAME>_PLATES`, that bag's ms1 plates, and
/// `<NAME>_BAG_MK1_PLATE_1`, `<NAME>_BAG_MK1_PLATE_2` and so on, that bag's
/// mk1 plates, one quoted value each; [`heir_plate_check_chain`] with no
/// \<chain cards\>.
pub fn heir_plate_check(name: &str, net: &str, set_id: &str) -> String {
    heir_plate_check_chain(name, net, set_id, &[])
}

/// The heir plate check on a later card (spec §5e *New seats and replaced
/// seats*, "The heir plate check on a later card"; a new-root successor's
/// day-0 heir line, §5e *It is that root's first card*): today's
/// [`heir_plate_check`] with \<chain cards\> (`chain_text::chain_cards`
/// of `chain`) before its closing backtick; `chain` empty gives today's
/// line exactly. The command's `--keys` is one quoted placeholder per mk1
/// plate of the bag (J2-PLAN-OPEN Q2 = B; one value holding several plates
/// is refused by `mr verify`) and its `--seeds` every ms1 plate of the bag
/// (the S1 fold: an heir on two or more seats holds one per seed, and one
/// plate alone is refused), both glossed after the closing backtick.
pub fn heir_plate_check_chain(
    name: &str,
    net: &str,
    set_id: &str,
    chain: &[Vec<String>],
) -> String {
    let up = name.to_uppercase();
    let cards = if chain.is_empty() {
        String::new()
    } else {
        format!(" {}", crate::chain_text::chain_cards(chain))
    };
    let keys = format!(" --keys \"{up}_BAG_MK1_PLATE_1\" \"{up}_BAG_MK1_PLATE_2\"");
    let gloss = format!(
        ", and {up}_BAG_MK1_PLATE_1, {up}_BAG_MK1_PLATE_2 and so on that bag's mk1 plates, one quoted value each"
    );
    format!(
        "before sealing {name}'s bag: `mr verify MR1_CARD --network {net} --set-id {set_id} --seeds -{keys}{cards}`, {up}_PLATES, typed at its seeds prompt, that bag's ms1 plates, one seed per line{gloss}"
    )
}

/// The heir-plate re-run branch of heir `name`, ended by <the procedure
/// pointer "When a day-0 check fails">.
pub fn heir_plate_rerun(name: &str) -> String {
    format!(
        "if `create`'s print for kit {name} is gone, or this check fails: keep the paper root and destroy nothing yet; {}",
        procedure_pointer(Procedure::WhenADay0CheckFails)
    )
}

/// The signer-screen line of shape `k`, named `label` ("shape k (id x)")
/// (spec §7 `create` *Root mode: day-0 checks*, "Signer-screen line per
/// shape"): printed once per shape, on every card.
pub fn signer_screen_line(k: usize, label: &str) -> String {
    format!(
        "before the first deposit to {label}, register shape {k}'s policy on a signer and check its first `mr address --shape {k}` on the screen"
    )
}

/// The root rehearsal line of root `n` (spec §7 `create` *Root mode: kits*),
/// `letters` as [`t8_line`]'s (W-14 stage 1).
pub fn root_rehearsal_line(n: usize, net: &str, letters: &str) -> String {
    format!(
        "rehearse yearly, on the offline computer: `mr child --check --network {net} --letters {letters} MR1_CARD`, typing root {n}'s plate (its ms1 string) at its prompt and its passphrase from memory (none if it has none), must exit 0 (it prints no words); it tests root {n}'s passphrase too, if it has one. If it fails, or you cannot recall the passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; {}. Then wipe the offline computer: {WIPE_LINE}",
        procedure_pointer(Procedure::RehearsingTheRoot)
    )
}

/// "export each root child's key with no passphrase" (spec §7 `create`
/// *Root mode: kits*).
pub const EXPORT_NO_PASSPHRASE: &str = "export each root child's key with no passphrase";

/// The layout note of root `n` (spec §5c *Root mode*).
pub fn layout_note(n: usize) -> String {
    format!(
        "if root {n} has a passphrase: never write it, any part of it or a note of how its characters are typed (its keyboard layout) in a kit; keep any such note with the passphrase itself, never in a kit; {}",
        procedure_pointer(Procedure::ChoosingARootPassphrase)
    )
}

/// The offline-guessing note of root `n` (spec §7 `create` *Root mode:
/// kits*); with `--root-label-set-id` it adds its labelled-plate clause
/// before the pointer.
pub fn offline_guessing_note(n: usize, label_set_id: bool) -> String {
    let labelled = if label_set_id {
        format!(
            "this run put the set id on root {n}'s label: the labelled plate is not deniable either; "
        )
    } else {
        String::new()
    };
    format!(
        "any copy of this card (every kit holds one), these notes (each child's index, the set id and the digest move with the passphrase), a saved `create` report or `mr child` output, the extra plates' seat checks and any other plate of a seed root {n} made (an heir's or the hot child's ms1 plate, the mk1 plate of a root seat) let a holder of root {n}'s plate learn whether it has a passphrase and test any guess offline: only the bare root plate is deniable. Keep these notes with a card copy and every one of these apart from root {n}'s plate; if root {n} has a passphrase, keep it apart from every plate and every kit; {labelled}{}",
        procedure_pointer(Procedure::WhereEachItemIsStored)
    )
}

/// The J11 line (spec §7 `create` *Root mode: kits*; W-14 stage 1, errata
/// E59 item 8): the creator's restore line. `roots` each named root's number
/// and the creator's own letters it makes (her role's root-made letters less
/// every heir's), non-empty, each list non-empty; `one_root` the run has one
/// root: then `roots` is that root alone and the line is the one-root form,
/// else one command per named root, ascending.
pub fn j11_line(net: &str, roots: &[crate::chain_text::RootCardLetters], one_root: bool) -> String {
    let p = procedure_pointer(Procedure::RestoringFromTheRootPlate);
    if one_root {
        return format!(
            "if every signer of yours is lost or broken: your restore line is `mr child --network {net} --letters {} MR1_CARD`, on the offline computer, the root plate typed at its prompt; it prints your own letters' words only, never an heir's; {p}",
            crate::chain_text::letters_csv(&roots[0].1)
        );
    }
    let mut rs: Vec<&crate::chain_text::RootCardLetters> = roots.iter().collect();
    rs.sort_by_key(|(n, _)| *n);
    let commands = rs
        .iter()
        .map(|(n, ls)| {
            format!(
                "with root {n}'s plate, `mr child --network {net} --letters {} MR1_CARD`",
                crate::chain_text::letters_csv(ls)
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "if every signer of yours is lost or broken: your restore line has one command per root plate named here, each run on the offline computer with that plate typed at its prompt: {commands}; each prints your own letters' words only, never an heir's; {p}"
    )
}

/// The later-card line (spec §5e *The later-card line on every card*; §7
/// `create` *Root mode: kits*; W-14 stage 1): `roots` each root's number
/// and its letters (in a `--root` run the roots given, each with its mask
/// letters; in a run without `--root -` the run's `--root-letters` values,
/// one root per value), non-empty. \<root values\> is, with one root,
/// "--root-letters \<list\>", and with two or more one "--root-letters
/// \<n\>:\<list\>" per root, ascending \<n\>, joined by spaces; each
/// \<list\> as `chain_text::letters_csv` prints it ("B,D").
pub fn later_card_line(roots: &[(usize, Vec<u8>)]) -> String {
    let mut rs: Vec<&(usize, Vec<u8>)> = roots.iter().collect();
    rs.sort_by_key(|(n, _)| *n);
    let values: Vec<String> = if rs.len() == 1 {
        vec![format!(
            "--root-letters {}",
            crate::chain_text::letters_csv(&rs[0].1)
        )]
    } else {
        rs.iter()
            .map(|(n, l)| format!("--root-letters {n}:{}", crate::chain_text::letters_csv(l)))
            .collect()
    };
    let word = if rs.len() == 1 { "root" } else { "roots" };
    format!(
        "later cards are addenda or successors, with ordinary seeds; root-made seeds stay ordinary seeds given by their words (`mr child` on the offline computer prints them from the root plate: {}) or their keys; this set has {} {word}: give `create` on every later card of this set these flags, as printed: `{} --grown none`, and `mr lost-or-stolen` on this set the same flags",
        procedure_pointer(Procedure::RestoringFromTheRootPlate),
        rs.len(),
        values.join(" ")
    )
}

/// **AT31** (spec §5e *T12, later cards keep fingerprints*): the line right
/// after the later-card line in every `--root` run's creator kit notes.
pub const AT31: &str = "later cards of this set keep fingerprints: `mr child` checks nothing without them, and the move check cannot pass";

/// The key-source gloss for letter `l` (spec §7 `create` *Root mode:
/// kits*), wherever a print in the creator's kit names her root-made seed as
/// a key source.
pub fn key_source_gloss(l: char) -> String {
    format!(
        "the ms1 plate of {l}, or the plate of the root that made it (its words: `mr child` on the offline computer, the plate typed at its prompt; {})",
        procedure_pointer(Procedure::RestoringFromTheRootPlate)
    )
}

/// The second card copy's kit line (spec §7 `create` *Root mode: kits*).
pub const SECOND_CARD_COPY: &str = "a second copy of this card: at the extras' place, apart from the card kept with these notes and from every root plate";

/// The storage line of an extra plate in a `--root` run (spec §7 `create`
/// *Root mode: kits*).
pub const EXTRAS_STORAGE: &str =
    "store it at the extras' place, apart from every root plate and every ms1 plate of yours";

/// The first line of the creator's re-mint sheet of a `--root` card (spec
/// §7 re-mint lines).
pub const REMINT_FIRST_ROOT: &str = "a re-mint replaces only the card: check its digest, then keep your kit exactly as the first card's notes list it; engrave nothing else this run names: no ms1 plate of a root child (the root plate stands in for them) and no new extra plate (the first card's extras stay at the extras' place)";

/// The first line of every other re-mint sheet of a shapes or root-mode
/// card (spec §7 re-mint lines).
pub const REMINT_FIRST_OTHER: &str =
    "a re-mint replaces only the card: check its digest; engrave nothing else this run names";

/// [`REMINT_FIRST_OTHER`] on the sheet of a kit that lacks the hot child's
/// parent seed: the card it can make has the same set id and another digest.
pub const REMINT_FIRST_SAME_WALLET: &str = "the card this sheet makes replaces only the card: check its set id; engrave nothing else this run names";

/// "`--root` is never given to a re-mint" (spec §7 re-mint lines: "its notes
/// say so"; the spec words no sentence, so this is the plainest).
pub const REMINT_NO_ROOT: &str = "`--root` is never given to a re-mint";

/// A root child's seat source in the creator's re-mint sheet (spec §7
/// re-mint lines): root `n`, letter `l`, on `net`, exported at `path`.
pub fn remint_child_source(n: usize, net: &str, l: char, path: &str) -> String {
    format!(
        "child of root {n}: words from `mr child --network {net} --letters {l}` on the offline computer, the root plate typed at its prompt, given in `--seeds`; key: the seat's extra plate, or a signer loaded with those words (no passphrase), exported at {path}; {}",
        procedure_pointer(Procedure::ReMintingALostCard)
    )
}

/// The re-mint's mismatch line (spec §7 re-mint lines), `net` and the base
/// index `base` of the run.
pub fn remint_mismatch_line(net: &str, base: u32) -> String {
    format!(
        "if the digest differs or `create` refuses a child's words: never drop the seed, and wipe nothing before the digest matches; for the words `mr child` printed (`mr child`, on the offline computer, and its prompt are where the root's passphrase is typed, never `create`: these words carry none): {T23}; this re-mint's network is {net}, base index {base}; {}",
        procedure_pointer(Procedure::ReMintingALostCard)
    )
}

// ---- `--root-record` (W1 phase 0, `design/SPEC_mr_sitting.md` §14, §15) -------
//
// ST-RR-07 … ST-RR-19. A text that the spec words as a shipped text "with
// spans changed" is built from the shipped function's output, each span
// replaced once, so the two never drift.

/// `text` with its first `from` replaced by `to` (the span must occur).
fn span(text: String, from: &str, to: &str) -> String {
    assert!(text.contains(from), "a shipped text lost the span {from:?}");
    text.replacen(from, to, 1)
}

/// ST-RR-12: a `--root-record` run's report starts with it (K40's place).
pub const ROOT_RECORD_FIRST_LINE: &str = "root mode from a mr-sitting hand-back: this run reads no root and no seed; every closing-checklist line that types words runs on the offline computer, in a shell with history off";

/// ST-RR-09: in K44's place.
pub const EXPORT_PASSPHRASE_AS_MADE: &str = "export each root child's key with the passphrase that seed was given when it was made, or with none if it was given none";

// File names are user-controlled and may contain terminal control characters.
fn root_record_label(path: &str) -> &'static str {
    if path == "-" { "-" } else { "file" }
}

/// ST-RR-01.
pub fn rr_cannot_read(path: &str, os: &str) -> String {
    let path = root_record_label(path);
    format!("`--root-record` {path}: cannot read the file: {os}")
}

/// ST-RR-02: the parser's line and reason.
pub fn rr_does_not_parse(path: &str, line: usize, reason: &str) -> String {
    let path = root_record_label(path);
    format!("`--root-record` {path} line {line}: {reason}")
}

/// ST-RR-03.
pub fn rr_wrong_network(path: &str, file_net: &str, run_net: &str) -> String {
    let path = root_record_label(path);
    format!(
        "`--root-record` {path}: this hand-back is for network {file_net}; this run is on {run_net}"
    )
}

/// ST-RR-04.
pub fn rr_no_root(path: &str) -> String {
    let path = root_record_label(path);
    format!(
        "`--root-record` {path}: this hand-back has no root: give its keys with `--keys-file`, without `--root-record` and `--root-first-card`"
    )
}

/// ST-RR-05: `what` is one of its six forms.
pub fn rr_not_together(path: &str, line: usize, what: &str) -> String {
    let path = root_record_label(path);
    format!("`--root-record` {path} line {line}: the hand-back does not hold together: {what}")
}

/// ST-RR-06: `why` is one of its three forms.
pub fn rr_record_check(path: &str, seat: u32, letter: char, root: usize, why: &str) -> String {
    let path = root_record_label(path);
    format!(
        "seat @{seat} (letter {letter}) is root {root}'s child {letter} by the hand-back {path}, but the key given for seat @{seat} is not the hand-back's: {why}. Give each seat of a root's seed the key of the hand-back's record line for that seat"
    )
}

/// ST-RR-07: root `n`'s plate is not checked (K41's place, `verified no`).
pub fn rr_not_verified(n: usize) -> String {
    format!(
        "root {n}'s plate is not checked yet: the hand-back says verified no. Before any deposit, on the computer that ran the sitting, type the plate as engraved into `mr-sitting verify --plan PLAN --hand-back HAND_BACK --root {n}`, PLAN and HAND_BACK being that sitting's files; it must exit 0. If it does not: deposit nothing, destroy nothing and keep the plate; {}",
        procedure_pointer(Procedure::WhenADay0CheckFails)
    )
}

/// ST-RR-08: K42's text (a first card) with its three spans changed.
pub fn rr_t20_line(net: &str, set_id: &str) -> String {
    let k42 = t20_line_chain(net, set_id, &[]);
    let a = span(
        k42,
        "not the file given to `create`, which `create` already checked",
        "not the hand-back's records given to `create`",
    );
    let b = span(
        a,
        "SEEDS_YOU_HOLD every word set `mr child` printed for this card, and every other seed your role lists",
        "SEEDS_YOU_HOLD every seed your role lists",
    );
    let from = "for a word set `mr child` printed";
    let end_mark = "with other keys";
    let at = b.find(from).expect("K42's third span starts");
    let end = at + b[at..].find(end_mark).expect("K42's third span ends") + end_mark.len();
    format!(
        "{}for a seed a root made, check that root's plate with `mr-sitting verify`, typing it from the steel, with that sitting's plan and hand-back{}",
        &b[..at],
        &b[end..]
    )
}

/// ST-RR-10: in K46's place.
pub fn rr_kit_letter_line(name: &str, letter: char) -> String {
    format!(
        "for {name}'s kit: letter {letter}; load it with the passphrase it was given when it was made, or with none if it was given none"
    )
}

/// ST-RR-11: the "has no key" refusal's root tail. `holds` is whether key
/// `letter`'s block holds a `record @<seat>` line.
pub fn rr_has_no_key_tail(path: &str, seat: u32, letter: char, holds: bool) -> String {
    let path = root_record_label(path);
    if holds {
        format!(
            "`mr` never generates a seed: the hand-back {path} holds seat @{seat}'s key in key {letter}'s record lines; give it to `create` with the other records"
        )
    } else {
        format!(
            "`mr` never generates a seed: the hand-back {path} has no record for seat @{seat}: that sitting's plan did not seat key {letter} there; re-plan in mr-gui"
        )
    }
}

/// ST-RR-13: in K45's place (the closing checklist's and the kit notes').
pub fn rr_destroy_line() -> String {
    format!(
        "destroy nothing until the closing checklist's `verify` lines pass; then destroy every paper copy of words or of an ms1 string the mr-sitting session showed, and every plate that failed its check and was engraved again (grind or cut through every character); never a plate that passed its check, in the session or later (each root's plate, each seed's own plate, the hot child's plate): each is a root or a seed of this set; {}",
        procedure_pointer(Procedure::TheFirstSitting)
    )
}

/// ST-RR-15: K63's text with its span changed.
pub fn rr_root_rehearsal_line(n: usize, net: &str, letters: &str) -> String {
    span(
        root_rehearsal_line(n, net, letters),
        "at its prompt and its passphrase from memory (none if it has none), must exit 0",
        "at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none), must exit 0",
    )
}

/// ST-RR-16: K66's text, either form, with its span changed.
pub fn rr_j11_line(
    net: &str,
    roots: &[crate::chain_text::RootCardLetters],
    one_root: bool,
) -> String {
    span(
        j11_line(net, roots, one_root),
        "typed at its prompt",
        "typed at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none)",
    )
}

/// ST-RR-17: K68's text with its span changed.
pub fn rr_remint_mismatch_line(net: &str, base: u32) -> String {
    span(
        remint_mismatch_line(net, base),
        "these words carry none",
        "give each with the passphrase that seed was given when it was made, in `--passphrase <n>=-`, or with none if it was given none",
    )
}

/// ST-RR-18: K67's text with its two spans changed.
pub fn rr_remint_child_source(n: usize, net: &str, l: char, path: &str) -> String {
    let a = span(
        remint_child_source(n, net, l, path),
        " given in `--seeds`; ",
        " given in `--seeds` (with `--passphrase <n>=-` if that seed was given its own passphrase); ",
    );
    span(
        a,
        "(no passphrase)",
        "(with the passphrase that seed was given when it was made, or with none if it was given none)",
    )
}

/// ST-RR-19.
pub fn rr_hot_search_refused(path: &str, letter: char, root: usize) -> String {
    let path = root_record_label(path);
    format!(
        "`--root-record` {path}: seed {letter} is root {root}'s child: this run makes no hot child of it; give the one the sitting made, from the hand-back's `hot` block, with `--hot-record`, `--hot-key`, `--hot-parent-passphrase` and `--hot-parent-fp`"
    )
}

/// Every refusal `mr-codec` can return.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A hand-out (`address`, or `member` without `--for-spend`), a `member
    /// --for-spend` or an `export` (spec PR 39, §9 Q47, r147 M-2) from a
    /// card with the path-convention flag that fills a seat from its Pubkeys
    /// TLV, with `--network` not given (spec §7 `--network`, spec PR 35,
    /// *default*, review r132 I-1, r133 M-3): neither the card nor a TLV xpub
    /// records a network, so the default must not choose mainnet for it.
    /// Exit 1, before any seat is filled. `seats` are the stored seats the
    /// TLV keys, ascending.
    #[error(
        "this card keys seats {} by xpub, and neither the card nor its xpubs record a network: rerun with the network its kit notes name (`--network main`, `--network signet`, `--network testnet` or `--network regtest`)",
        seats.iter().map(|s| format!("@{s}")).collect::<Vec<_>>().join(", ")
    )]
    TlvHandoutNetworkNotGiven {
        /// The stored seats the Pubkeys TLV keys.
        seats: Vec<u8>,
    },

    /// A `--network` value other than the four the spec names (§7: "mainnet
    /// by default, or signet, testnet, regtest"), spelled `main` (or its
    /// alias `mainnet`), `signet`, `testnet` or `regtest`.
    #[error("unknown network \"{0}\": use main, signet, testnet or regtest")]
    UnknownNetwork(String),

    /// The vector corpus was marked final while a vector still depends on an
    /// open layout question (plan §4: v0.1.0 requires no Q1 or Q11 tag; both
    /// are closed, and Q1's tag is retired).
    #[error(
        "the vector corpus cannot be final while vectors depend on an open layout question: {0}"
    )]
    CorpusStillProvisional(String),

    /// The vector corpus manifest is malformed.
    #[error("vector corpus manifest: {0}")]
    Manifest(String),

    // ---- Seeds (spec §1a, §5c; plan M10a) ----
    //
    // No variant carries a word, a passphrase or entropy: a seed input is
    // named by its position n in `--seeds` (from 1).
    /// A `0x03` ms1 plate (spec §1a: "this ms1 plate holds a hashlock
    /// preimage, not a seed").
    #[error("seed {0}: this ms1 plate holds a hashlock preimage, not a seed")]
    SeedMs1Preimage(usize),

    /// One share of a K-of-N ms1 set (spec §1a).
    #[error(
        "seed {0}: this is one share of a K-of-N ms1 set: combine the shares first with `ms combine --to ms1 -` (after entering the shares, one per line, press Enter, then ctrl+d, or ctrl+z then Enter on Windows) and give the result"
    )]
    SeedMs1Share(usize),

    /// The secret share (index `s`) of a K-of-N ms1 set (spec §1a).
    #[error(
        "seed {n}: this is the secret share of a K-of-N ms1 set (threshold '{threshold}', index 's'); it is the secret itself, not a distributed share, and `ms combine` does not take it; combine {threshold} of the set's distributed shares with `ms combine --to ms1 -` (after entering the shares, one per line, press Enter, then ctrl+d, or ctrl+z then Enter on Windows) and give the result"
    )]
    SeedMs1SecretShare {
        /// The input position.
        n: usize,
        /// The string's threshold digit, '2' … '9', as decoded.
        threshold: char,
    },

    /// A BIP 93 master seed (spec §1a: `mr` builds this refusal from
    /// ms-codec's `inspect` and its error kinds).
    #[error("seed {0}: this is a BIP 93 master seed, not a Refugium ms1 BIP-39 entropy plate")]
    SeedMs1MasterSeed(usize),

    /// Any other ms1 failure, printed as ms-codec reports it (spec §1a);
    /// ms-codec's text never echoes the secret.
    #[error("seed {n}: {reason}")]
    SeedMs1 {
        /// The input position.
        n: usize,
        /// ms-codec's text.
        reason: String,
    },

    /// An ms1 string of a version or a kind this release does not read: the
    /// version rule's text (ms-codec's, numbers only).
    #[error("seed {n}: {reason}")]
    SeedMs1Unread {
        /// The input position.
        n: usize,
        /// ms-codec's text.
        reason: String,
    },

    /// Typed words no list validates (spec §5c: "they are refused as invalid
    /// words").
    /// The second field says why, naming no word (errata E51 "fix-list
    /// Minors and Nits"): the word count, the positions of the words not in
    /// the list most of them are in, or a failed checksum.
    #[error("seed {0}: these words are not a valid BIP-39 phrase in any wordlist: {1}")]
    SeedWordsInvalid(usize, String),

    /// A seed with no words, a stray comma in `--seeds` (errata E54 nits;
    /// journey J1 N-c).
    #[error("seed {0} is empty: a stray comma? remove it, or give the seed's words")]
    SeedEmpty(usize),

    /// 12 or more consecutive `--seeds` inputs of one word each, every one a
    /// BIP-39 list word: one seed's words joined by commas, which `--seeds`
    /// reads as one seed per comma (errata E52 R2-9, journey J2 N7). Names
    /// positions only, no word (E47).
    #[error(
        "seeds {first} to {last} are one word each, every one a BIP-39 list word: these look like one seed's words joined by commas; separate a seed's words with spaces, and seeds with commas"
    )]
    SeedWordsCommaJoined {
        /// The run's first input position.
        first: usize,
        /// Its last.
        last: usize,
    },

    /// 12 or more consecutive `--seeds` inputs of one word each, every one a
    /// BIP-39 list word, that arrived as separate values: a seed's words
    /// split into several values (errata E53 M-k; journeys r3 J2 N2, J7
    /// M-4). `mr` never raises it (its seeds come from a prompt or a file,
    /// one value); a library caller that passes several values can. Names
    /// positions only, no word (E47), and advises no command line.
    #[error(
        "seeds {first} to {last} are one word each, every one a BIP-39 list word, and arrived as separate values: one seed's words were split; give each seed's words as one value, separating its words with spaces, and seeds with commas"
    )]
    SeedWordsShellSplit {
        /// The run's first input position.
        first: usize,
        /// Its last.
        last: usize,
    },

    /// A `--seeds` value that is a key or a card, not a seed (errata E53
    /// M-l; journey J7 M-5): named by its kind, never echoed.
    #[error("seed {n}: this value is {what}: {remedy}")]
    SeedIsKey {
        /// The input position.
        n: usize,
        /// What it is ("an mk1 plate", …).
        what: &'static str,
        /// The flag it belongs to.
        remedy: &'static str,
    },

    /// Typed words valid in several lists that give different seeds (spec
    /// §5c L2847).
    #[error(
        "seed {n}: these words are valid in {lists}, which give different seeds: add `--seed-language {n}=LANGUAGE`"
    )]
    SeedWordsAmbiguous {
        /// The input position.
        n: usize,
        /// The lists, by display name ("English, French").
        lists: String,
    },

    /// Typed words valid in several lists with one canonical sentence whose
    /// readings give different letters (errata E29 §1, the M10a fold of AB
    /// M-2: the letter would depend on the reading; *default*).
    #[error(
        "seed {n}: these words are valid in {lists}: one seed, but letters {letters}: add `--seed-language {n}=LANGUAGE`"
    )]
    SeedWordsLetterAmbiguous {
        /// The input position.
        n: usize,
        /// The lists, by display name.
        lists: String,
        /// The readings' letters, `K and L` (spec §5c, r43 M-11).
        letters: String,
    },

    /// Two inputs that are one seed (equal derived BIP-39 seeds) whose
    /// entropies give different letters: one sentence read in two lists
    /// (errata E29 §1, the M10a fold of AB M-2; *default*).
    #[error(
        "seeds {first} and {n} are one seed read in two lists, with letters {a} and {b}: give only one of them, or read the typed words in the other input's list with `--seed-language N=LANGUAGE` (a 0x02 plate's list is fixed)"
    )]
    SeedMergeLetters {
        /// The first input's position.
        first: usize,
        /// The later input's position.
        n: usize,
        /// The first input's letter.
        a: char,
        /// The later input's letter.
        b: char,
    },

    /// Typed words not valid in the list `--seed-language` names (*default*).
    #[error(
        "seed {n}: these words are not a valid {language} BIP-39 phrase (`--seed-language {n}={token}`)"
    )]
    SeedWordsNotInLanguage {
        /// The input position.
        n: usize,
        /// The list's display name.
        language: &'static str,
        /// Its token.
        token: &'static str,
    },

    /// `--seed-language` for a `0x02` plate, which names its own language
    /// (*default*).
    #[error(
        "seed {n}: this `0x02` ms1 plate names its language ({language}): drop `--seed-language {n}`"
    )]
    SeedLanguageOnMnemPlate {
        /// The input position.
        n: usize,
        /// The plate's language token.
        language: &'static str,
    },

    /// An unknown `--seed-language` token.
    #[error(
        "unknown wordlist language \"{0}\": use english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech or portuguese"
    )]
    SeedLanguageUnknown(String),

    /// A non-English seed without its consent (spec §1a L1091: "refuses a
    /// seed it would derive in another language … unless given
    /// `--accept-seed-language <n>`").
    #[error(
        "seed {n} is a {language} BIP-39 phrase: some signers take English words only; pass `--accept-seed-language {n}` to use it"
    )]
    SeedLanguageConsent {
        /// The input position.
        n: usize,
        /// The display name.
        language: &'static str,
    },

    /// A 12-word seed given to `create` or `upgrade` without
    /// `--accept-12-word <n>` (spec §5c L2896).
    #[error(
        "seed {0} has 12 words: a chosen word 1 leaves 117 random bits: make a 24-word seed instead, or pass `--accept-12-word {0}` only if its word 1 came at random"
    )]
    Seed12Word(usize),

    /// Several 12-word seeds given to `create` or `upgrade` without their
    /// `--accept-12-word` flags, named in one refusal (errata E51 "fix-list
    /// Minors and Nits", journey J1).
    #[error(
        "seeds {seeds} have 12 words: a chosen word 1 leaves 117 random bits: make 24-word seeds \
         instead, or pass `{flags}` only for a seed whose word 1 came at random"
    )]
    Seeds12Word {
        /// The seeds' positions ("1 and 2").
        seeds: String,
        /// Their flags, in one command fragment.
        flags: String,
    },

    /// More than 16 seeds after merging (spec §5c L3514).
    #[error("{} seeds after merging: a run takes at most 16 seeds (spec §5c)", grp(*.0))]
    SeedCount(usize),

    /// A per-seed flag naming no given seed (*default*).
    #[error("`{flag} {n}`: there is no seed {n} ({} given)", grp(*count))]
    SeedFlagPosition {
        /// The flag.
        flag: &'static str,
        /// Its position.
        n: usize,
        /// How many seeds were given.
        count: usize,
    },

    /// `--passphrase <letter>=` when not exactly one given seed has that
    /// letter (spec §5c L3334).
    #[error(
        "`--passphrase {letter}=`: {} given seeds have letter {letter}; give it by position, `--passphrase N=`",
        grp(*count)
    )]
    PassphraseLetter {
        /// The letter.
        letter: char,
        /// How many given seeds have it.
        count: usize,
    },

    /// `--passphrase-stdin <letter>` or `--passphrase-file <letter>=…` when
    /// not exactly one given seed has that letter (spec §18 item 3 (i)).
    #[error(
        "`{flag} {letter}`: {} given seeds have letter {letter}; give it by position, `{flag} N{}`",
        grp(*count),
        if *flag == "--passphrase-file" { "=PATH" } else { "" }
    )]
    PassphraseLetterFlag {
        /// The flag that gave the entry.
        flag: &'static str,
        /// The letter.
        letter: char,
        /// How many given seeds have it.
        count: usize,
    },

    /// Two passphrases for one seed (*default*).
    #[error("seed {0} is given two passphrases")]
    PassphraseTwice(usize),

    /// A `--word1` word outside the BIP-39 English list (spec §5c L2980),
    /// naming the nearest words.
    #[error("`--word1 @{j}`: the word is not in the BIP-39 English list; nearest: {nearest}")]
    Word1NotInList {
        /// The typed placeholder.
        j: u32,
        /// The nearest list words.
        nearest: String,
    },

    /// A `--word1` whose letter disagrees with `--seat-map` or with the
    /// given seed that fills the seat (spec §5c L2975, L2982; on a template
    /// typed out of order, §4's form: both numberings and both causes, spec
    /// PR 64 item (1)).
    #[error(
        "{}",
        crate::seating::word1_refusal(*j, *stored, *at, *word1, other, *letter)
    )]
    Word1Disagrees {
        /// The typed placeholder.
        j: u32,
        /// Its stored seat, given on a template typed out of order (errata
        /// E58 Part A: a tie refusal there names both numberings).
        stored: Option<u8>,
        /// The typed seat the other `--word1` or the map ties the seed's
        /// letter to, where one does: "the key bound here belongs at typed
        /// @x".
        at: Option<u32>,
        /// The word 1's letter.
        word1: char,
        /// `--seat-map` or `seed <n>`.
        other: String,
        /// That source's letter.
        letter: char,
    },

    /// `create`/`upgrade`: a `0x00` plate that the run shows holds a
    /// non-English seed (spec §1a L1052, r34 M-5: "re-back up seed \<n\> as a
    /// `0x02` plate …").
    #[error(
        "seed {n}: re-back up seed {n} as a `0x02` plate with ms-cli from ms-codec 0.3.0 on, so the plate names its language; or keep this plate with `--seed-language {n}={token}`"
    )]
    SeedPlateNotEnglish {
        /// The plate's input position.
        n: usize,
        /// The language the run shows, as a `--seed-language` token.
        token: &'static str,
    },

    /// A BIP-85 derivation failed (an index BIP 32 cannot harden).
    #[error("BIP-85: {0}")]
    Bip85(String),

    /// The reserved-child search (spec §1a: "the first index from 16 on
    /// whose child's letter is free") when no letter can be free, or none
    /// was found within [`crate::bip85::FREE_SEARCH_LIMIT`] indexes (the
    /// M10a fold of AB I-1).
    #[error(
        "no child of seed {parent} from index 16 on has a free letter ({} of the 16 letters are taken, the parent's own included)",
        grp(*taken)
    )]
    ReservedChildNoFreeLetter {
        /// The parent's letter.
        parent: char,
        /// How many letters are taken.
        taken: usize,
    },

    /// A key derivation failed (a path BIP 32 cannot derive).
    #[error("key derivation: {0}")]
    Derivation(String),

    // ---- The hot seat and the guardrails (spec §5c; plan M10a) ----
    /// A seat that fails the hot-seat test (spec §5c L3684, rules 1-4).
    #[error("seat @{seat} fails the hot-seat test (rule {rule}): {}", crate::hot::rule_text(*rule))]
    HotSeatTest {
        /// The stored seat.
        seat: u8,
        /// The rule it fails (1-4).
        rule: u8,
    },

    /// A child entry whose child letter is a seat's that fails the hot-seat
    /// test (spec §3 L1555, D).
    #[error(
        "the bundle's child entry has child letter {letter}, which is seat @{seat}'s, and seat @{seat} fails the hot-seat test (rule {rule}): a BIP-85 child fills only the hot seat"
    )]
    BundleChildSeatNotHot {
        /// The child letter.
        letter: char,
        /// The seat.
        seat: u8,
        /// The rule it fails.
        rule: u8,
    },

    /// `--hot @j` without `--hot-child` (spec §7 `create` L5226).
    #[error(
        "`--hot @j` needs `--hot-child LETTER:12` or `LETTER:24`: the hot seed is always a BIP-85 child of a cold seed"
    )]
    HotNeedsHotChild,

    /// `--hot @j` naming no placeholder of the template (the M10a fold of
    /// AB N-1; *default*).
    #[error("`--hot @{0}`: the template has no placeholder @{0}")]
    HotPlaceholderUnknown(u32),

    /// A seat with no letter at `create`/`upgrade` (spec §5c: "`create` and
    /// `upgrade` refuse without a letter for every seat").
    #[error(
        "seat @{0} has no letter: give its seed in `--seeds`, or `--seat-map`, or `--word1 @{0}=WORD`"
    )]
    SeatNoLetter(u8),

    /// The base hot-child search found no free letter (spec §5c L3872).
    #[error(
        "no free letter among seed {0}'s children of this length: try the other length, or give another cold seed as parent"
    )]
    HotChildNoFreeLetter(char),

    // ---- The hot-child floor and history (spec §5c; plan M10b) ----
    /// The search above a floor below 15 found no free letter (spec §5c
    /// "When the 16 indexes run out", r27 N-8).
    #[error(
        "no free hot child of seed {parent} at {words} words: indexes 0 … {floor} are used by earlier or retired children of either length, and the rest have letters taken on this card: try the other length, whose children above the floor have other letters, or give another cold seed as parent"
    )]
    HotChildExhaustedFloor {
        /// The parent's letter.
        parent: char,
        /// The child length's word count.
        words: u32,
        /// The floor (0 … 14).
        floor: u32,
    },

    /// The floor is 15: no index is left at either length (spec §5c: "only
    /// "give another cold seed as parent" when the floor is 15"; the
    /// shortened text is a *default*, errata E44).
    #[error(
        "no free hot child of seed {parent} at {words} words: indexes 0 … 15 are used by earlier or retired children of either length: give another cold seed as parent"
    )]
    HotChildExhaustedAll {
        /// The parent's letter.
        parent: char,
        /// The child length's word count.
        words: u32,
    },

    /// No history input for the hot child's parent (spec §5c "The history
    /// input is mandatory").
    #[error(
        "seed {0}'s hot-child history is missing: give your newest card with a hot child of seed {0} (`--sibling` or `--bundle-card`), or, if that card is lost, `--retire-child` with the newest child of seed {0} your kit notes list; if seed {0} has never issued a hot child, pass `--first-hot-child {0}`"
    )]
    HotChildHistoryMissing(char),

    /// No history input for the hot child's parent while a given card's
    /// child entry names that parent and is disproved by it (errata E53
    /// R3-5, journey J6 N1): the parent's passphrase forgotten or wrong is
    /// named, and `--first-hot-child`, which would mint a child of another
    /// seed than that card's, is not offered.
    #[error(
        "seed {letter}'s hot-child history is missing: set {id}'s child entry {entry} is not seed {seed}'s child, so it is no history for seed {letter}: seed {seed} is not that card's parent, or {}; give the right seed and passphrase, or your newest card with a hot child of seed {letter} (`--sibling` or `--bundle-card`)",
        if *.passphrase {
            "the passphrase given for it is wrong".to_owned()
        } else {
            format!("its passphrase is missing: give it with `--passphrase {seed}=-`")
        }
    )]
    HotChildHistoryDisproved {
        /// The parent's letter.
        letter: char,
        /// The disproved card's set id.
        id: String,
        /// Its child entry ("A/24/1").
        entry: String,
        /// The parent's position in `--seeds`.
        seed: usize,
        /// Whether the parent was given with a passphrase.
        passphrase: bool,
    },

    /// `--first-hot-child <L>` beside another history input for L (spec §5c:
    /// "It is refused beside any other history input for L"; the text is a
    /// *default*, errata E44).
    #[error(
        "`--first-hot-child {letter}` attests that seed {letter} never issued a hot child, but {by}: drop `--first-hot-child {letter}`"
    )]
    FirstHotChildContradicted {
        /// The attested letter.
        letter: char,
        /// The contradicting input ("set \<id\>'s child entry names …" or
        /// "`--retire-child …` names one").
        by: String,
    },

    /// `--first-hot-child <L>` beside a given card whose child entry names a
    /// child of L the given parent does not derive, that no
    /// `--accept-disproved-card` names (errata E113, owner ruling
    /// 2026-11-25, overturning E53 R3-5's warning).
    #[error(
        "`--first-hot-child {letter}` beside set {id}, whose child entry {entry} is not seed {seed}'s child: if that card is yours, seed {seed} is not its parent or {} (a BIP-85 child depends on its parent's passphrase), and this run would make a child of another seed than that card's; give the right seed and passphrase and drop `--first-hot-child {letter}`, or, if set {id} is not a card of this seed, add `--accept-disproved-card {id}`",
        if *.passphrase {
            "the passphrase given for it is wrong".to_owned()
        } else {
            format!("its passphrase is missing: give it with `--passphrase {seed}=-`")
        }
    )]
    FirstHotChildBesideDisprovedCard {
        /// The parent's letter.
        letter: char,
        /// The disproved card's set id.
        id: String,
        /// Its child entry ("A/24/1").
        entry: String,
        /// The parent's position in `--seeds`.
        seed: usize,
        /// Whether the parent was given with a passphrase.
        passphrase: bool,
    },

    /// `--accept-disproved-card` without `--first-hot-child` (errata E113).
    #[error(
        "`--accept-disproved-card {0}` needs `--first-hot-child`: it accepts a given card that disproves the parent `--first-hot-child` attests, and this run has none: drop `--accept-disproved-card`"
    )]
    AcceptDisprovedNeedsFirstHotChild(String),

    /// `--accept-disproved-card <id>` naming no card given with `--sibling`
    /// or `--bundle-card` (errata E113).
    #[error(
        "`--accept-disproved-card {0}` names a card that is not given: it accepts only a card given as `--sibling` or `--bundle-card`"
    )]
    AcceptDisprovedCardNotGiven(String),

    /// `--accept-disproved-card <id>` naming a given card the parent does
    /// not disprove (errata E113).
    #[error(
        "`--accept-disproved-card {id}`: set {id} is not disproved by seed {letter}: the flag names only a given card whose child entry names a child of seed {letter} that seed {letter} does not derive; drop `--accept-disproved-card {id}`"
    )]
    AcceptDisprovedCardNotDisproved {
        /// The set id.
        id: String,
        /// The parent's letter.
        letter: char,
    },

    /// `--first-hot-child` naming a seed other than the `--hot-child` parent
    /// (*default*, errata E44).
    #[error(
        "`--first-hot-child {letter}` names seed {letter}, but the hot child's parent is seed {parent}: the attestation is for the `--hot-child` parent only"
    )]
    FirstHotChildOtherParent {
        /// The attested letter.
        letter: char,
        /// The `--hot-child` parent's letter.
        parent: char,
    },

    /// `--retire-child` without `--hot-child` (spec §5c: "one without
    /// `--hot-child` is refused"; the text is a *default*, errata E44).
    #[error(
        "`--retire-child {0}` needs `--hot-child`: it raises the floor of a hot-child search, and this run has none"
    )]
    RetireChildNeedsHotChild(String),

    /// A `--retire-child` value that is not `<letter>/<12|24>/<i>` with i in
    /// 0 … 15 (*default*, errata E44).
    #[error(
        "`--retire-child {0}`: write LETTER/12/I or LETTER/24/I, with a letter A … P and an index 0 … 15"
    )]
    RetireChildSyntax(String),

    /// `--compromised` in `create`/`upgrade` without `--hot-child` (spec §5c:
    /// "like `--retire-child`, without `--hot-child`"; *default* text).
    #[error(
        "`--compromised {0}` needs `--hot-child` in `create` and `upgrade`: it declares a card compromised for a hot-child search, and this run has none"
    )]
    CompromisedNeedsHotChild(String),

    /// `--compromised <id>` naming no card given with `--sibling` or
    /// `--bundle-card` (spec §5c; *default* text). The remedy names
    /// `--sibling` (§7a step (3)) and what `--bundle-card` would do (§5c
    /// L7003; errata E51 item 6).
    #[error(
        "`--compromised {0}` names a card that is not given: give set {0} as `--sibling` too (§7a step (3); `--bundle-card` would also list it on this card's bundle for good, §3)"
    )]
    CompromisedCardNotGiven(String),

    /// `--compromised` or `--hot-on` given a given card's card digest
    /// (prefix), which `export` prints as `[card <digest>]`, where the set id
    /// goes (errata E55 nits; journey J6 F5; exit 2).
    #[error("`{flag} {id}` is the card digest of the given set {set}: `{flag}` takes the set id")]
    FlagGivenCardDigest {
        /// The flag.
        flag: &'static str,
        /// The value given.
        id: String,
        /// The given card's set id.
        set: String,
    },

    /// `--hot-on <id>` naming no card given with `--sibling` or
    /// `--bundle-card` (spec §5c: "which must also be given as `--sibling`
    /// or `--bundle-card`"; *default* text, errata E44).
    #[error(
        "`--hot-on {0}` names a card that is not given: give set {0} as `--sibling` or `--bundle-card` too"
    )]
    HotOnCardNotGiven(String),

    /// `--hot-on <id>` naming a card with no hot seat (spec §5c: "the child
    /// entry whose child letter is a seat's letter there"; *default* text).
    #[error(
        "set {0} has no hot seat (no child entry whose child letter is a seat's letter there): `--hot-on` names a card whose hot seat this device's child fills"
    )]
    HotOnNoHotSeat(String),

    /// `--hot-on <id>` whose card's hot seat fails the hot-seat test on
    /// that card's template (spec §5c; *default* text).
    #[error(
        "set {id}'s seat @{seat}, which its hot child fills, fails the hot-seat test (rule {rule}): {}",
        crate::hot::rule_text(*rule)
    )]
    HotOnSeatFailsTest {
        /// The card's set id.
        id: String,
        /// Its hot seat (stored).
        seat: u8,
        /// The rule it fails (1-4).
        rule: u8,
    },

    /// `--hot-on <id>` naming a card given with `--compromised` (spec §5c,
    /// no override).
    #[error("set {0} is compromised: its hot child is the thief's key; never pass `--hot-on {0}`")]
    HotOnCompromised(String),

    /// The `--hot-on` child's letter is not free on this card (spec §5c,
    /// stress-2 FACTCHECK M3, r38 N-4; no override).
    #[error(
        "hot child {words}/{index}'s letter {letter} is {what} on this card: choose a cold seed of another letter for that seat, or drop `--hot-on`"
    )]
    HotOnLetterNotFree {
        /// The child length's word count.
        words: u32,
        /// The child's index.
        index: u32,
        /// The child's letter.
        letter: char,
        /// What takes it: "seat @j's" or "lettered entry \<entry\>'s".
        what: String,
    },

    /// Another given card names a higher index than the `--hot-on` card's
    /// child (spec §5c, r28; no override).
    #[error(
        "set {newer}'s hot child {newer_child} is newer than set {id}'s hot child {child}: set {id}'s device is not seed {parent}'s newest hot device and cannot serve a new set; let the search take a new child"
    )]
    HotOnNewerChild {
        /// The card with the newer child.
        newer: String,
        /// Its child, `<len>/<i>`.
        newer_child: String,
        /// The `--hot-on` card.
        id: String,
        /// Its child, `<len>/<i>`.
        child: String,
        /// The parent's letter.
        parent: char,
    },

    /// Another given card names the other length at the `--hot-on` card's
    /// index (spec §5c: "or, at the same index, "… shares index \<i\> with
    /// …"").
    #[error(
        "set {other}'s hot child {other_child} shares index {index} with set {id}'s hot child {child}: set {id}'s device is not seed {parent}'s newest hot device and cannot serve a new set; let the search take a new child"
    )]
    HotOnSharesIndex {
        /// The card with the other child.
        other: String,
        /// Its child, `<len>/<i>`.
        other_child: String,
        /// The shared index.
        index: u32,
        /// The `--hot-on` card.
        id: String,
        /// Its child, `<len>/<i>`.
        child: String,
        /// The parent's letter.
        parent: char,
    },

    /// A child named by `--retire-child` sits at or above the `--hot-on`
    /// card's index (spec §5c, r29 N-3; no override).
    #[error(
        "set {id}'s hot child {child} is at or below child {retired} named by `--retire-child`: if set {id}'s hot device was ever lost or stolen, this is the thief's key"
    )]
    HotOnRetired {
        /// The `--hot-on` card.
        id: String,
        /// Its child, `<len>/<i>`.
        child: String,
        /// The retired child, `<len>/<i>`.
        retired: String,
    },

    /// A compromised card's child sits at the `--hot-on` card's index
    /// (spec §5c: a retired child "at that index or any above it"; the text
    /// is a *default* modelled on the `--retire-child` one, errata E44).
    #[error(
        "set {id}'s hot child {child} is at or below the hot child {retired} of compromised set {other}: if set {id}'s hot device was ever lost or stolen, this is the thief's key"
    )]
    HotOnRetiredCompromised {
        /// The `--hot-on` card.
        id: String,
        /// Its child, `<len>/<i>`.
        child: String,
        /// The compromised card.
        other: String,
        /// Its child, `<len>/<i>`.
        retired: String,
    },

    /// A given card whose hot seat is this same child is not named by
    /// `--hot-on` (spec §5c, r28 N-5).
    #[error("set {0}'s hot seat is this same child: name it with `--hot-on {0}` too")]
    HotOnSameChildNameToo(String),

    /// `--hot-child`'s letter or length differs from the `--hot-on` card's
    /// hot entry (spec §5c, r22 M6; *default* text).
    #[error(
        "set {id}'s hot child is {entry}, but `--hot-child {letter}:{words}` names seed {letter}'s {words}-word children: `--hot-on` takes that card's child as it is"
    )]
    HotOnLetterLengthMismatch {
        /// The `--hot-on` card.
        id: String,
        /// Its hot entry's child, `<L>/<len>/<i>`.
        entry: String,
        /// The `--hot-child` letter.
        letter: char,
        /// The `--hot-child` length's word count.
        words: u32,
    },

    /// The derived child is not the `--hot-on` card's hot-seat key (spec
    /// §5c, r22 M6).
    #[error(
        "seed {letter} is not the parent of set {id}'s hot child: give that card's parent seed"
    )]
    HotOnParentMismatch {
        /// The `--hot-child` parent's letter.
        letter: char,
        /// The `--hot-on` card.
        id: String,
    },

    /// Neither `--sibling-keys` nor a Fingerprints TLV confirms the
    /// `--hot-on` card's hot child (spec §5c, r22 M6).
    #[error("cannot confirm the hot child of set {0}: pass its `--sibling-keys`")]
    HotOnCannotConfirm(String),

    /// The `--hot-on` card's hot seat was filled with its path's other
    /// undistinguished seats by `--sibling-keys` given unbound, and no
    /// fingerprint confirms its hot child (review M13b r6 I-1).
    #[error(
        "cannot confirm the hot child of set {0}: its `--sibling-keys` fill its hot seat's origin path without telling which seat each is: {pointer}",
        pointer = SEAT_KEY_POINTER
    )]
    HotOnCannotConfirmUnbound(String),

    /// A room successor's kept hot child that the card it replaces cannot
    /// confirm (spec §5d; J1 plan Q8 = A): the text is
    /// [`crate::chain_text::kept_child_unconfirmed`]'s.
    #[error("{0}")]
    HotOnKeptUnconfirmed(String),

    /// Two `--hot-on` cards whose hot entries name different children (spec
    /// §5c, r22 M6; *default* text).
    #[error(
        "`--hot-on {a}` and `--hot-on {b}` name different hot children, {a_child} and {b_child}: a device holds one child, so name only the cards that share it"
    )]
    HotOnConflicting {
        /// The first card.
        a: String,
        /// Its child, `<L>/<len>/<i>`.
        a_child: String,
        /// The second card.
        b: String,
        /// Its child, `<L>/<len>/<i>`.
        b_child: String,
    },

    /// The hot child is the seed of a cold seat of a given card (spec §5c
    /// hot/cold guardrail, r30 M-3; no override).
    #[error(
        "hot child {words}/{index} of seed {parent} fills set {id}'s seat @{seat}: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child {parent}/{words}/{index}`"
    )]
    HotChildOnSiblingSeat {
        /// The child length's word count.
        words: u32,
        /// The child's index.
        index: u32,
        /// The parent's letter.
        parent: char,
        /// The given card.
        id: String,
        /// Its seat (stored).
        seat: u8,
    },

    /// The hot child derives one of the `--sibling-keys` keys that filled a
    /// path's undistinguished seats of a given card, none of them that
    /// card's hot seat (spec §5c hot/cold guardrail, review M13b r6 I-1;
    /// no override).
    #[error(
        "hot child {words}/{index} of seed {parent} fills one of set {id}'s seats {seats}, none of them its hot seat: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child {parent}/{words}/{index}`"
    )]
    HotChildOnSiblingSeats {
        /// The child length's word count.
        words: u32,
        /// The child's index.
        index: u32,
        /// The parent's letter.
        parent: char,
        /// The given card.
        id: String,
        /// Its seats, "@0 or @1".
        seats: String,
    },

    /// The hot child derives one of the `--sibling-keys` keys that filled a
    /// path's undistinguished seats of a given card, that card's hot seat
    /// among them: nothing tells whether it fills the hot seat or a cold
    /// one (spec §5c, review M13b r6 I-1; no override).
    #[error(
        "hot child {words}/{index} of seed {parent} fills one of set {id}'s seats {seats} at one origin path, its hot seat @{hot} among them, and its `--sibling-keys` do not tell which: {}",
        SEAT_KEY_POINTER
    )]
    HotChildSeatUndecided {
        /// The child length's word count.
        words: u32,
        /// The child's index.
        index: u32,
        /// The parent's letter.
        parent: char,
        /// The given card.
        id: String,
        /// Its seats, "@1 or @2".
        seats: String,
        /// Its hot seat (stored).
        hot: u8,
    },

    /// The hot child is the seed of a seat of a given md1 card, every one
    /// of whose seats is cold (spec §5c hot/cold guardrail, "any card
    /// given with `--sibling` or `--bundle-card`"; review M13b r8 I-1; no
    /// override). `id` is the md1's 32-bit policy (or template) id prefix.
    #[error(
        "hot child {words}/{index} of seed {parent} fills md1 {id}'s seat @{seat}: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child {parent}/{words}/{index}`"
    )]
    HotChildOnMd1Seat {
        /// The child length's word count.
        words: u32,
        /// The child's index.
        index: u32,
        /// The parent's letter.
        parent: char,
        /// The md1's id prefix (8 hex digits).
        id: String,
        /// Its seat (stored).
        seat: u8,
    },

    /// The hot child derives one of the `--sibling-keys` keys that filled a
    /// path's undistinguished seats of a given md1 card, every one of them
    /// cold (spec §5c, review M13b r8 I-1; no override, and no `--hot-on`
    /// route: an md1 card has no hot seat).
    #[error(
        "hot child {words}/{index} of seed {parent} fills one of md1 {id}'s seats {seats}, none of them a hot seat: a BIP-85 child may fill only the hot seat; let the search take another child: pass `--retire-child {parent}/{words}/{index}`"
    )]
    HotChildOnMd1Seats {
        /// The child length's word count.
        words: u32,
        /// The child's index.
        index: u32,
        /// The parent's letter.
        parent: char,
        /// The md1's id prefix (8 hex digits).
        id: String,
        /// Its seats, "@0, @1 or @2".
        seats: String,
    },

    /// `upgrade`: a given md1 card has the payload of the md1 being
    /// upgraded, but its `--sibling-keys` fill, unbound, seats at one
    /// origin path that its payload does not tell apart (no declared
    /// fingerprint, or equal ones): it is byte for byte another wallet's
    /// card with those keys in other seats, so it is neither set aside as
    /// the md1 nor read as another wallet (spec §7 `upgrade`: "refuses
    /// otherwise … never a guess"; review M13b r10 I-1; exit 2). `flag` is
    /// `--sibling` or `--bundle-card`, `id` the md1's 32-bit id prefix.
    #[error(
        "`{flag}` md1 {id} has the payload of the md1 being upgraded, but its `--sibling-keys` fill its seats {seats} at {path} unbound, so nothing tells it from another wallet with those keys in other seats: leave the card out, or {}",
        SEAT_KEY_POINTER
    )]
    UpgradedMd1SeatsUndecided {
        /// The flag that gave the card.
        flag: String,
        /// The md1's id prefix (8 hex digits).
        id: String,
        /// Its seats, "@0 and @1" (all of them: only which key sits in
        /// which is undecided, review M13b r11 n-1).
        seats: String,
        /// Their origin path, `m/…`.
        path: String,
    },

    /// `upgrade`: a given md1 card with the template and origin paths of the
    /// md1 being upgraded, declaring no fingerprint, whose `--sibling-keys`
    /// fill, unbound, seats at one origin path: nothing tells it from
    /// another wallet with those keys in other seats, so it is neither set
    /// aside nor read as a collision to move away from (errata E55 R5-15
    /// (a); journey J5 M4; exit 2). `flag` is `--sibling` or
    /// `--bundle-card`.
    #[error(
        "`{flag}` md1 {id} has the md1 being upgraded's template and origin paths and declares no fingerprints, and its `--sibling-keys` fill its seats {seats} at {path} unbound, so nothing tells it from another wallet with those keys in other seats: leave the card out, or {}",
        SEAT_KEY_POINTER
    )]
    UpgradedMd1BareSeatsUndecided {
        /// The flag that gave the card.
        flag: String,
        /// The md1's id prefix (8 hex digits).
        id: String,
        /// Its seats, "@0 and @1".
        seats: String,
        /// Their origin path, `m/…`.
        path: String,
    },

    /// A seed of this card derives one of the `--sibling-keys` keys that
    /// filled a given card's hot seat's path, undistinguished: nothing
    /// tells whether it is that card's hot child (spec §5c, the reverse
    /// order, review M13b r6 I-1; no override).
    #[error(
        "seed {letter} fills one of set {id}'s seats {seats} at one origin path, among them the seat of its hot child {words}/{index}, and its `--sibling-keys` do not tell which: {}",
        SEAT_KEY_POINTER
    )]
    SeedSiblingHotSeatUndecided {
        /// The seed's letter on this card.
        letter: char,
        /// The given card.
        id: String,
        /// Its seats, "@1 or @2".
        seats: String,
        /// The child length's word count.
        words: u32,
        /// The child's index.
        index: u32,
    },

    /// A seed of this card is the hot child a given card's child entry
    /// names (spec §5c, the reverse order, r29 M-2, r30 M-3; no override).
    #[error(
        "seed {letter} is set {id}'s hot child {words}/{index}: a BIP-85 child may fill only the hot seat"
    )]
    SeedIsSiblingHotChild {
        /// The seed's letter on this card.
        letter: char,
        /// The given card.
        id: String,
        /// The child length's word count.
        words: u32,
        /// The child's index.
        index: u32,
    },

    /// The hot child's parent is not in `--seeds` (spec §5c L3865).
    #[error(
        "`--hot-child {letter}:{words}` derives the hot seed from the cold seed with letter {letter}, which must be given in `--seeds`"
    )]
    HotChildParentMissing {
        /// The parent letter.
        letter: char,
        /// The child's word count.
        words: u32,
    },

    /// The hot child's parent is itself a detected BIP-85 child (spec §5c
    /// L4234: the parent is a cold seed).
    #[error(
        "seed {letter} is child {words}/{index} of seed {parent}: a hot child's parent must be a cold seed, never a BIP-85 child"
    )]
    HotParentIsChild {
        /// The would-be parent's letter.
        letter: char,
        /// Its length as a child.
        words: u32,
        /// Its index.
        index: u32,
        /// The seed it is a child of.
        parent: char,
    },

    /// The hot child's parent letter names more than one seed (spec §5c
    /// L4242).
    #[error(
        "seeds of letter {0} are told apart only by fingerprint, and the hot entry names its parent by letter: choose a parent whose letter no other seed has"
    )]
    HotParentSharedLetter(char),

    /// The same-seed guardrail (spec §5c L3642).
    #[error(
        "seats @{a} and @{b} hold one seed ({how}) inside one {fragment}: one seed then supplies several of the signatures the path requires, so the quorum is weaker than it looks; pass `--same-seed` to accept"
    )]
    SameSeed {
        /// The first seat.
        a: u8,
        /// The second seat.
        b: u8,
        /// `thresh`, multi fragment or conjunction.
        fragment: &'static str,
        /// What decided it.
        how: &'static str,
    },

    /// A BIP-85 child on a cold seat (spec §5c L3665, no override).
    #[error(
        "seat @{seat} is child {words}/{index} of seed {parent}: a BIP-85 child may fill only the hot seat"
    )]
    ChildOnColdSeat {
        /// The seat.
        seat: u8,
        /// The child's word count.
        words: u32,
        /// Its index.
        index: u32,
        /// The parent's letter.
        parent: char,
    },

    /// The hot letter on another seat (spec §5c L3750, no override).
    #[error(
        "the hot seat's letter {letter} also fills seat @{seat}: a hot device holds its whole seed, so its thief would hold that seat's key in every wallet of this card"
    )]
    HotLetterOtherSeat {
        /// The hot letter.
        letter: char,
        /// The other seat.
        seat: u8,
    },

    /// The hot key as the `tr()` internal key (spec §5c L3752, no override).
    #[error(
        "seat @{0} is the `tr()` internal key: a hot key there is a key path no row can constrain"
    )]
    HotInternalKey(u8),

    /// One seed on a short single-key path and in a multi-key quorum (spec
    /// §5c L3782, `--hot-cold-seed`).
    #[error(
        "seat @{single}'s seed alone spends {when}, and the same seed sits in a multi-key quorum at seat @{quorum}: whoever holds its device holds that quorum key too; pass `--hot-cold-seed` to accept"
    )]
    HotColdSeed {
        /// The single-key seat.
        single: u8,
        /// The quorum seat.
        quorum: u8,
        /// `now` or `after N days`.
        when: String,
    },

    // ---- Keys, plates and seating (spec §2 "mk1 binding", §4 seating,
    // §5c precedence; plan M10a). Texts in quotes are the spec's; the rest
    // are *defaults* (errata E29), pinned here for the Go port.
    /// A `--keys` input is neither an mk1 plate nor a `[fingerprint/path]xpub`
    /// record, or does not decode.
    #[error("key {position}: {reason}")]
    KeyInput {
        /// Its position among the keys (from 1).
        position: usize,
        /// Why.
        reason: String,
    },
    /// An mk1 plate of a version or a type this release does not read, or
    /// with a reserved bit set: the version rule's text (mk-codec's, numbers
    /// only; [`mk_version_text`]).
    #[error("key {position}: not a valid mk1 plate: {text}")]
    KeyUnread {
        /// Its position among the keys (from 1).
        position: usize,
        /// mk-codec's text.
        text: String,
    },
    /// A string of an mk1 plate whose BCH checksum does not verify (spec §3
    /// L4011-4016: a reading verb "verifies only and refuses a string that
    /// is not a valid codeword; it never corrects silently"; errata E52
    /// R2-5). mk-codec's decoder corrects up to 4 substitutions; `mr` reads
    /// a plate only when each string is a codeword as typed, and names `mk
    /// repair`. Names the key and the string by position (errata E47).
    #[error(
        "key {position}, string {string} of {of}: the mk1 checksum does not verify{}",
        plate_checksum_tail(*.uncorrectable)
    )]
    PlateChecksum {
        /// The key's position among the keys (from 1).
        position: usize,
        /// The string's place in the plate (from 1).
        string: usize,
        /// The plate's number of strings.
        of: usize,
        /// Beyond the code's correction (more than 4 substitutions, or a
        /// character left out or added).
        uncorrectable: bool,
    },
    /// A character outside the codex32 alphabet in an mk1 plate's string,
    /// named by the string and its place counting `mk1` from 1 (journeys r7
    /// R7-10: mk-codec's "at position N" counted from 0 after the `mk1` of a
    /// string it did not name). The character is never shown.
    #[error(
        "key {position}, string {string} of {of}: character {character} (counting `mk1`, not counting spaces or hyphens) is not in the codex32 alphabet (qpzry9x8gf2tvdw0s3jn54khce6mua7l; `b`, `i`, `o` and a `1` after the `mk1` never occur): check it against the plate"
    )]
    PlateCharacter {
        /// The key's position among the keys (from 1).
        position: usize,
        /// The string's place in the plate (from 1).
        string: usize,
        /// The plate's number of strings.
        of: usize,
        /// The character's place in the string, `mk1` counted, from 1.
        character: usize,
    },
    /// A record given to a verb that takes mk1 plates only (spec §2).
    #[error(
        "record {position}: `{verb}` takes mk1 plates as keys; a `[fingerprint/path]xpub` record is a key only in `create`, `upgrade` and `verify`, and confirms a seed in `member` and `address`: give the seat's mk1 plate{}",
        record_not_a_key_tail(mint)
    )]
    RecordNotAKey {
        /// Its position among the keys.
        position: usize,
        /// The verb.
        verb: &'static str,
        /// The ready `mk encode` command that mints the record's plate
        /// (the card's stub, the record's key, fingerprint and path); empty
        /// when the stub is not known (errata E53 batch N1, M-j). For a
        /// record at no seat path of the card, a note on its path in place
        /// of the command (journeys r7 R7-12: a plate minted there is
        /// refused in turn).
        mint: String,
    },
    /// A record given to a verb that takes mk1 plates only, which is the
    /// key a given seed already fills its seat with (journeys r8 R8-8, J8
    /// N2): nothing to mint, the record is dropped.
    #[error(
        "record {position}: `{verb}` takes mk1 plates as keys, and record {position} is seat @{seat}'s key, which seed {seed} already fills: drop record {position} (in `member` and `address` a record confirms a seed; `{verb}` needs none)"
    )]
    RecordSeedFills {
        /// The record's position among the keys.
        position: usize,
        /// The verb.
        verb: &'static str,
        /// The seat whose key the record is.
        seat: u8,
        /// The given seed that fills it (its position).
        seed: usize,
    },
    /// The plates' stubs do not match the card's (0, 0) stub (spec §2).
    /// A plate whose fingerprint is none the card declares either is named
    /// as looking like another card's, in `verify`'s words (errata E52
    /// R2-17, "Minors M1: review r1 fold" N-1).
    #[error(
        "the mk1 plates are not bound to this card: its (0, 0) stub is {expected}; {plates}: {}",
        if foreign.is_empty() { advice.clone() } else { format!("{}; if it is this card's, {advice}", foreign_plate_text(foreign)) }
    )]
    StubMismatch {
        /// The card's stub, 8 hex digits.
        expected: String,
        /// Each mismatching plate and its stubs ("plate 2 carries 1a2b3c4d").
        plates: String,
        /// What the refusing verb offers, naming only its own flags
        /// ([`crate::plates::stub_advice`], review M11 m-6).
        advice: String,
        /// The mismatching plates whose fingerprint the card does not
        /// declare either, as [`Error::StubMismatchVerify`]'s; empty when
        /// none.
        foreign: String,
    },
    /// `verify` fails on a stub mismatch at (0, 0), with no override (spec
    /// §2, r43 I-3, r44 M-3): a mismatched plate must be re-minted before
    /// engraving.
    /// A plate whose fingerprint is none the card declares too is named as
    /// looking like another card's (errata E52 R2-17, journey J7 N5).
    #[error(
        "verify fails: the mk1 plates are not bound to this card: its (0, 0) stub is {expected}; {plates}: {}",
        if foreign.is_empty() { format!("for a kept seat, retry with --card PREDECESSOR first. Otherwise re-mint {} before engraving", if plates.contains("; ") { "those plates" } else { "that plate" }) } else { format!("{}; re-mint a plate only if it is this card's", foreign_plate_text(foreign)) }
    )]
    StubMismatchVerify {
        /// The card's stub, 8 hex digits.
        expected: String,
        /// Each mismatching plate and its stubs ("plate 2 carries 1a2b3c4d").
        plates: String,
        /// The mismatching plates whose fingerprint the card does not
        /// declare either, each "plate k looks like another card's plate
        /// (stub …, fp …): check that you hold this card's kit"; empty when
        /// none.
        foreign: String,
    },
    /// Two keys are the same key (spec §4: "Duplicate keys are refused (BIP
    /// 388)").
    #[error("{a} and {b} carry the same key: the same key is given twice; drop one")]
    DuplicatePlateKey {
        /// The first input ("plate 1").
        a: String,
        /// The second.
        b: String,
    },
    /// The §4 seating rule fails; the gap is named (spec §4).
    #[error("the seating rule fails: {gap}; `mr export --try-seatings` tries every seating")]
    SeatingRule {
        /// The gap: a missing plate, a surplus plate or a conflicting
        /// fingerprint.
        gap: String,
    },
    /// The §4 seating rule fails at a seat that declares `00000000` with a
    /// plate that does not carry it: no seating seats it there, so no
    /// `--try-seatings` (errata E51 "fix-list Minors and Nits").
    #[error("the seating rule fails: {gap}")]
    SeatingRuleZeroFingerprint {
        /// The gap.
        gap: String,
    },
    /// The §4 seating rule fails at a plate that no seat there declares or
    /// holds (a plate of another card, a mistyped fingerprint, a foreign
    /// key at a seat the card keys), or at a record whose fingerprint the
    /// card contradicts (`export` takes no record): no seating seats it, so
    /// no `--try-seatings` (errata E53 batch N1, M-e, M-f; E57 review r1
    /// N5; spec §4).
    #[error("the seating rule fails: {gap}")]
    SeatingRulePlate {
        /// The gap.
        gap: String,
    },
    /// Seatings above the bound K! (spec §7 `export --try-seatings`).
    #[error(
        "{} seatings exceed the bound {k}! = {}: raise K with `--try-seatings K`",
        grp(*count),
        grp(*bound)
    )]
    TooManySeatings {
        /// The number of seatings.
        count: u128,
        /// K.
        k: u32,
        /// K!.
        bound: u128,
    },
    /// A binding differs from the heir's rule in `member` or `address` (spec
    /// §4).
    #[error(
        "`@{seat}={bound}` differs from the seating rule, which seats {rule} there: every address handed out must be one the heir's default scan derives"
    )]
    BindingDiffers {
        /// The stored seat.
        seat: u8,
        /// The bound input.
        bound: String,
        /// What the rule seats there.
        rule: String,
    },
    /// `create` or `upgrade`: the heir's rule would seat a key differently
    /// (spec §4).
    #[error(
        "the heir's seating rule seats {rule} at @{seat}, not {bound}: an heir would seat it wrong and scan scripts that never held funds"
    )]
    RuleSeatsDifferently {
        /// The stored seat.
        seat: u8,
        /// The bound input.
        bound: String,
        /// What the rule seats there.
        rule: String,
    },
    /// A bound key does not satisfy its slot (spec §4).
    #[error("`@{seat}={bound}`: its key does not satisfy seat @{seat} ({why}){tail}")]
    BindingNotSatisfying {
        /// The stored seat.
        seat: u8,
        /// The bound input.
        bound: String,
        /// The origin path or fingerprint it lacks.
        why: String,
        /// The remedy after the parenthesis, with its ": " (spec §7
        /// `upgrade`, spec PR 69 (3), (4)), or empty.
        tail: String,
    },
    /// (a0): a plate bound to keyed seat `seat` is not its key but exactly
    /// another keyed seat's (spec §5c; errata E54 R4-11, journey J5 M3):
    /// the seat it belongs to is named.
    #[error(
        "seat {seat}: the card carries its xpub, and {input} is not it: {input} is exactly seat @{right}'s key (the card's xpub there): bind it `@{right}=`"
    )]
    KeyedSeatOtherSeat {
        /// The stored seat the key was bound to.
        seat: u8,
        /// `plate k`.
        input: String,
        /// The seat whose xpub the card carries and the key equals.
        right: u8,
    },
    /// (a0): an input for a keyed seat derives another key (spec §5c).
    #[error(
        "seat {seat}: the card carries its xpub and {input} derives another: a wrong plate, a wrong seed or a wrong passphrase (drop it or fix it), or the card's key at this seat is not {input}'s (the card is wrong: deposit nothing to it)"
    )]
    KeyedSeatMismatch {
        /// The stored seat.
        seat: u8,
        /// `plate k` or `seed n`.
        input: String,
    },

    /// An `@i=` binding that names no given key, no slot, or a key already
    /// bound to another seat (the M10a fold of CD m-3; *default*).
    #[error("`@{seat}=`: {reason}")]
    BindingRefused {
        /// The stored seat.
        seat: u8,
        /// Why.
        reason: String,
    },
    /// A seat of a card with fingerprints that no given seed of its letter
    /// matches (spec §5c). The seed of its letter that was given is named
    /// with both fingerprints, and in `verify`, `member` and `address`,
    /// which take no passphrase yet, what to give instead (errata E52 R2-6,
    /// R2-7; FOLLOWUP `mr-m11-passphrase-prompt`).
    #[error(
        "seat @{seat}, letter {letter}: no given seed has its fingerprint{}",
        seat_no_fp_seed_tail(*.seat, *.seed, .seed_fp, .card_fp, *.no_passphrase, *.given, .mint, .language)
    )]
    SeatNoFingerprintSeed {
        /// The stored seat.
        seat: u8,
        /// Its letter.
        letter: char,
        /// The given seed of its letter (its position; 0 when none).
        seed: usize,
        /// That seed's master fingerprint.
        seed_fp: String,
        /// The fingerprint the card declares for the seat.
        card_fp: String,
        /// `verify`, `member` or `address`: the verb names the passphrase
        /// check in the tail (spec §18 item 4).
        no_passphrase: bool,
        /// Whether `seed` was given a passphrase (`--passphrase-stdin` or
        /// `--passphrase-file`): the tail says "a passphrase was given" or
        /// "no passphrase was given".
        given: bool,
        /// The ready `mk encode` command that mints the seat's plate, when
        /// a key for the seat is at hand (errata E53 batch N1, M-j); empty
        /// when none.
        mint: String,
        /// The wordlist the seed was read in when it is not English (it was
        /// given `--seed-language`, or its plate names one): the wrong
        /// language is a cause too (errata E54 nits; journey J4 N3). Empty
        /// for English.
        language: String,
    },
    /// A seat whose declared fingerprint is `00000000` that only seeds were
    /// given for: `00000000` decides nothing, and only a plate carrying it
    /// seats the seat (spec §4 step (1), §9 Q38; errata E51 "fix-list Minors
    /// and Nits").
    #[error(
        "seat @{seat}, letter {letter}: the card declares master fingerprint 00000000 for it, which matches no seed (§4): give the seat's mk1 plate minted from its key record, which carries 00000000, with `--keys`"
    )]
    SeatZeroFingerprint {
        /// The stored seat.
        seat: u8,
        /// Its letter.
        letter: char,
    },
    /// A given seed that derives a seat's key but whose master fingerprint
    /// is not the one declared for the seat (the card's Fingerprints TLV,
    /// or on a card without one the seat's plate's origin fingerprint), the
    /// declared one not `00000000`: it was mistyped, and signers, which
    /// match keys by master fingerprint, would refuse the policy or not
    /// sign (errata E53 R3-2; journey J1 N2). Refused in `verify`, `member`
    /// and `address`; a warning in `export` and `member --for-spend`.
    #[error("{}", fp_mistyped_text(*.seat, .who, .seed_fp, .declared, .plate, false))]
    DeclaredFingerprintMistyped {
        /// The stored seat.
        seat: u8,
        /// The seed that derives the key ("seed 1", "child 24/0 of seed
        /// 1").
        who: String,
        /// The seed's master fingerprint.
        seed_fp: String,
        /// The declared fingerprint.
        declared: String,
        /// The plate or record that declares it on a card without
        /// fingerprints ("plate 1"); empty when the card declares it.
        plate: String,
    },
    /// A `0x00` ms1 plate given without `--seed-language` whose English
    /// reading has no seat's fingerprint while its reading in another list
    /// has seat `seat`'s (spec §1a L3159-3168: the recovery hint; errata
    /// E53 R3-7, journey J7 I-1): refused in `verify`, `member` and
    /// `address`, which print the hint as the refusal.
    #[error(
        "seed {seed} matches seat {seat} when read as {language}: rerun with `--seed-language {seed}={token} --accept-seed-language {seed}`{}; read in English, the default for a `0x00` ms1 plate, it is another seed (an ms1 plate made before ms-codec 0.3.0 may hold any language's words, §1a)",
        if also.is_empty() { String::new() } else { format!("; it also matches: {}; name the list the plate was made in", also.join("; ")) }
    )]
    SeedLanguageHint {
        /// The seed's position.
        seed: usize,
        /// The stored seat its other reading matches.
        seat: u8,
        /// The list's name ("Spanish").
        language: String,
        /// The list's `--seed-language` token ("spanish").
        token: String,
        /// Every other list that matches (a 2^-32 event), each as the
        /// hint (`seed 1 matches seat 1 when read as Portuguese: rerun
        /// with …`), in order (errata E53 batch N1, review m6).
        also: Vec<String>,
    },
    /// A seat nothing fills (spec §5c).
    /// Its remedy names the flags, and a record given at the seat's path,
    /// which never supplies a key in `member` or `address` (errata E51
    /// "fix-list Minors and Nits"). Every other seat nothing fills is named
    /// with it (errata E53 batch N1, M-a), a plate of an earlier round of
    /// the seat that was set aside is named (M-b), and a lost kit plate is
    /// said to be held by the other kits (spec §1a).
    #[error(
        "{}",
        seat_missing_text(*.seat, *.letter, *.record, .also, .notes, .also_notes, .mint, .hot, .lead)
    )]
    SeatMissing {
        /// The stored seat.
        seat: u8,
        /// Its letter.
        letter: char,
        /// A record given at the seat's path (its position among the keys).
        record: Option<usize>,
        /// The other seats nothing fills (stored seat, letter), in order.
        also: Vec<(u8, char)>,
        /// Plates and records given that are of an earlier round of a
        /// missing seat, each a sentence naming the seat (empty when none).
        notes: Vec<String>,
        /// The same for the other missing seats ([`Error::SeatMissing::also`]),
        /// in seat order: said after "missing too", not inside the first
        /// seat's sentence (errata E56 "Nits batch B"; journey J1 N-1).
        also_notes: Box<Vec<String>>,
        /// The ready `mk encode` command for the seat's plate when a record
        /// at its path gives the key (empty when none).
        mint: Box<str>,
        /// For the hot seat, its child as the card names it ("child 24/0 of
        /// seed A"), whose remedy is the child's words, the parent seed or
        /// the hot seat's mk1 plate; empty for every other seat
        /// (errata E54 R4-13).
        hot: Box<str>,
        /// The round lead, said before the first seat's sentence (spec §4
        /// *Missing and misplaced keys*, journeys round 6 fix-list items,
        /// item 4): "\<keys\> are round \<x\>'s, and this card's seats \<seats\>
        /// are at round \<y\>: give this set's \<kind\> of those seats; ", or
        /// empty. (`mint`, `hot` and `lead` are boxed: [`Error`] stays within
        /// clippy's large-error size.)
        lead: Box<str>,
    },
    /// (d) on a card without fingerprints: two candidates for the hot seat
    /// (spec §5c).
    #[error(
        "seat @{seat}, letter {letter}: {first} and {second} both have this letter: rerun without the one that is not this card's"
    )]
    SeatCandidates {
        /// The stored seat.
        seat: u8,
        /// Its letter.
        letter: char,
        /// The first candidate ("child 24/0 of seed 1").
        first: String,
        /// The second ("seed 4").
        second: String,
    },
    /// (c): two given seeds share a letter the seat map uses, on a card
    /// without fingerprints (spec §5c).
    #[error(
        "seeds {a} and {b} both carry letter {letter} (word 1 in {letter}'s block of 128); on this card the seats of letter {letter} are filled by one seed. The owner made two seeds with one letter, or one of these belongs to another card or wallet. Run again with one of them"
    )]
    SharedLetterNoFingerprints {
        /// The first seed's position.
        a: usize,
        /// The second's.
        b: usize,
        /// The letter.
        letter: char,
    },
    /// (e) in `verify`, `member` or `address` (spec §5c).
    #[error(
        "card letter {card_letter} for seat {seat}, seed {seed} has letter {seed_letter} and this seat's fingerprint: the card's seat map is wrong for this seat; re-engrave the card before any deposit"
    )]
    FingerprintOverLetter {
        /// The stored seat.
        seat: u8,
        /// The card's letter for it.
        card_letter: char,
        /// The seed's position.
        seed: usize,
        /// The seed's letter.
        seed_letter: char,
    },
    /// A seed and a plate give one seat different keys, outside `export` and
    /// `member --for-spend` (spec §5c: "the two must agree").
    #[error(
        "{}",
        seed_plate_disagree_text(*.seat, *.seed, kind, *.plate, *.no_passphrase, *.given, .same_fp, .fp_differs)
    )]
    SeedPlateDisagree {
        /// The stored seat.
        seat: u8,
        /// The seed's position.
        seed: usize,
        /// "plate" or "record": what filled the seat (review JF r1 N3).
        kind: &'static str,
        /// The plate's or record's position.
        plate: usize,
        /// `verify`, `member` or `address`: the verb names the passphrase
        /// check in the tail (spec §18 item 4).
        no_passphrase: bool,
        /// Whether `seed` was given a passphrase.
        given: bool,
        /// The seed, the card and the {kind} share one master fingerprint,
        /// so the seed and the card are right and the {kind}'s key is from
        /// another path: that fingerprint and the seat's path (errata E53
        /// batch N1, M-c).
        same_fp: Option<(String, String)>,
        /// The seed's master fingerprint is not the one the card declares
        /// for the seat: the seed's, the card's and the {kind}'s own
        /// (empty when it carries none), so the text leads with the
        /// fingerprint, which the run knows (journeys r8 R8-20, J1 N-1).
        fp_differs: Option<Box<(String, String, String)>>,
    },
    /// `member` and `address`: a given record, which there only confirms, is
    /// not the key that fills the seat at its path, or gives that key another
    /// master fingerprint. No consent lifts it: the record disproves the seed
    /// or plate (or the reverse).
    #[error("{text}")]
    RecordDisproves {
        /// The seat, what fills it, the record and what to check.
        text: String,
    },
    /// A given seed that fills no seat and agrees with none, outside
    /// `export` and `member --for-spend`, or in `create` and `upgrade` one
    /// whose letter a seat takes (spec §5c precedence (a), "Checking the
    /// letters at `create`"; errata E50). Names only public values.
    #[error(
        "seed {seed} (letter {letter}, fp {fingerprint}) derives no seat's key{}",
        fills_no_seat_cause(*.seed, .letter, .sibling, *.given, *.seat)
    )]
    SeedFillsNoSeat {
        /// The seed's position.
        seed: usize,
        /// Its letter.
        letter: char,
        /// Its master fingerprint (with its passphrase).
        fingerprint: String,
        /// `verify`, `member` and `address`: the seed may be another card's
        /// of this letter, so the text names that cause and its remedy
        /// (review JF r2 m1); `false` in `create` and `upgrade`.
        sibling: bool,
        /// Whether `seed` was given a passphrase (the `sibling` text says so).
        given: bool,
        /// `create` and `upgrade`: the seat, typed `@j`, that no seed and
        /// no `--seat-map` gives a letter, when this seed may be its seed
        /// without its passphrase (errata E52 R2-6).
        seat: Option<u32>,
    },
    /// `create` and `upgrade`: a given seed carries a seat's fingerprint but
    /// does not derive the key given for that seat at the seat's path
    /// (journey J4 N3; errata E52 R2-3). The seed is right; the key given
    /// for the seat was exported at another path (or its xpub with another
    /// passphrase), and the seat could never sign (spec §7 `create`
    /// L8805-8808). Names only public values: the seed's position, letter
    /// and fingerprint, the typed seat and its path. In `upgrade`, for a
    /// seat whose xpub the md1 carries, the key is the md1's, which
    /// `upgrade` keeps (`--keys` cannot replace it), so the text names the
    /// md1 and what the user can check instead (errata E52, review r1 fold
    /// M-1).
    ///
    /// In `upgrade`, where the md1 keys the seat and the seed derives
    /// another seat @\<k\>'s key (`derives`), the md1's fingerprint for the
    /// seat may be the wrong one, and the text ends with the seat-key
    /// pointer (spec §7 `upgrade` *Keys*, review r266 I-1; spec fold "Seat
    /// advice simplified").
    #[error(
        "seed {seed} (letter {letter}, fp {fingerprint}) has seat @{seat}'s fingerprint, but {}",
        seed_key_other_path_cause(*.md1_key, .path, *.seat, *.derives)
    )]
    SeedKeyOtherPath {
        /// The seed's position.
        seed: usize,
        /// Its letter.
        letter: char,
        /// Its master fingerprint.
        fingerprint: String,
        /// The seat, typed `@j`.
        seat: u32,
        /// The seat's origin path.
        path: String,
        /// `upgrade`: the md1 carries this seat's xpub.
        md1_key: bool,
        /// The seat whose key the seed derives instead, if any (typed `@k`).
        derives: Option<u32>,
    },
    /// `upgrade`: a given seed derives a seat's key and its master
    /// fingerprint differs from the one the md1 declares there, neither
    /// `00000000` (spec §5c *A seed that disproves a declared fingerprint*,
    /// §7 `upgrade`; spec PR 70 (1), final review A I-1, review r265 I-1),
    /// at the lowest such seat: the seed proves its fingerprint, so the text
    /// is kept by the spec fold "Seat advice simplified", with \<the md
    /// route\> filled in (`giving`: "\<F\> for seat @\<i\>", or each such
    /// seat's; `tail`: "; then give seat @\<i\>'s key as …" where a binding
    /// there carries the md1's fingerprint).
    #[error(
        "seat @{seat}: seed {seed}, which derives its key, has master fingerprint {fingerprint}, but the md1 card declares {declared} for it: the md1 was encoded with a wrong one, and signers match keys by master fingerprint, so a card declaring {declared} would fail at every signer: re-encode it, giving {giving} and every other seat its declared fingerprint: {route}{tail}"
    )]
    SeedDisprovesMd1Fingerprint {
        /// The stored seat.
        seat: u8,
        /// The seed's position.
        seed: usize,
        /// The seed's master fingerprint.
        fingerprint: bitcoin::bip32::Fingerprint,
        /// The md1's declared fingerprint.
        declared: bitcoin::bip32::Fingerprint,
        /// "\<F\> for seat @\<i\>", or each disproved seat's, "\<F\> for seat
        /// @\<i\>, \<F′\> for seat @\<k\>".
        giving: String,
        /// \<the md route\>, filled in.
        route: String,
        /// The binding's ending, or empty.
        tail: String,
    },
    /// A given seed of the hot entry's parent letter that fills no seat and
    /// agrees with none, outside `export` and `member --for-spend`: a wrong
    /// parent or a wrong passphrase, never exempt as a seed of a letter no
    /// seat uses (spec §5c "The parent's letter must name one seed on the
    /// card"; errata E50, review JF r1 I1). The heir may hold another
    /// card's seed of that letter (spec §5c L6239), which looks the same
    /// (review JF r2 m1).
    #[error(
        "seed {seed} (letter {letter}, fp {fingerprint}) has the hot entry's parent letter, but its child {child} gives no seat's key: a wrong parent, a wrong passphrase, another card's seed of letter {letter}, or a card minted from another child's record? drop it or fix it, and verify each card with the seeds of its own seats; {}{}",
        no_passphrase_note(*.given, "give the hot child's own words in its place"),
        seed_not_hot_parent_check(*.letter, child)
    )]
    SeedNotHotParent {
        /// The seed's position.
        seed: usize,
        /// Its letter.
        letter: char,
        /// Its master fingerprint (with its passphrase).
        fingerprint: String,
        /// The hot entry's child, `<words>/<index>`.
        child: String,
        /// Whether `seed` was given a passphrase.
        given: bool,
    },
    /// `verify`, `member` and `address`: seeds were given and none fills a
    /// seat or agrees with what fills it (errata E50 reading 2, option A:
    /// a seed of a letter no seat uses is only warned of, but a run that
    /// checks no seed at all is refused).
    #[error(
        "no given seed fills a seat of this card or agrees with what fills it: a wrong seed, a wrong passphrase, or another card's seed? verify each card with the seeds of its own seats"
    )]
    NoSeedChecked,
    /// A given seed that derives a filled seat's key, the card giving that
    /// seat another letter, outside `export` and `member --for-spend` (spec
    /// §5c "a seat map that swaps two letters"; errata E50, and E152 for
    /// a seed that fills the seat of its own letter too).
    #[error(
        "seed {seed} (letter {letter}, fp {fingerprint}) derives seat {seat}'s key, but the card gives seat {seat} letter {card_letter}: {}",
        match of {
            Some(of) => format!("the plate or record given for seat {seat} is seat {of}'s, or the card's seat map is wrong for seat {seat}; run this again with seat {seat}'s own plate or record, given as `@{seat}=`, and if it says the same, re-engrave the card before any deposit"),
            None => "the card's seat map is wrong for this seat; re-engrave the card before any deposit".to_owned(),
        }
    )]
    SeedLetterNotSeat {
        /// The seed's position.
        seed: usize,
        /// Its letter.
        letter: char,
        /// Its master fingerprint (with its passphrase).
        fingerprint: String,
        /// The stored seat whose key it derives.
        seat: u8,
        /// The card's letter for that seat.
        card_letter: char,
        /// The seat of the seed's letter at the same path, when a plate or
        /// record filled `seat`: it may be that seat's.
        of: Option<u8>,
    },
    /// `member` or `address`: a seed-supplied seat nothing confirms (spec
    /// §5c).
    #[error(
        "{} {seats} {} unconfirmed: nothing on this card checks {}; give {} or device \
         records, or your kit notes' `--seat-check` values, or pass `--accept-unconfirmed-seeds`",
        if seats.contains(',') { "seats" } else { "seat" },
        if seats.contains(',') { "are" } else { "is" },
        if seats.contains(',') { "their seeds" } else { "its seed" },
        if seats.contains(',') { "their plates" } else { "its plate" }
    )]
    SeatsUnconfirmed {
        /// The seats ("@1, @2").
        seats: String,
    },
    /// `export`: a seat a given seed fills, or a `00000000` seat given
    /// seeds are tried at, that nothing confirms (spec §18 item 6): `member`'s
    /// text without "or device records", which `export` refuses.
    #[error(
        "{} {seats} {} unconfirmed: nothing on this card checks {}; give {}, or your kit notes' `--seat-check` values, or pass `--accept-unconfirmed-seeds`",
        if seats.contains(',') { "seats" } else { "seat" },
        if seats.contains(',') { "are" } else { "is" },
        if seats.contains(',') { "their seeds" } else { "its seed" },
        if seats.contains(',') { "their plates" } else { "its plate" }
    )]
    ExportSeatsUnconfirmed {
        /// The seats ("@1, @2"), in seat order.
        seats: String,
    },
    /// `create` or `upgrade` with fingerprints: a seat whose master
    /// fingerprint nothing gives (spec §5c).
    #[error(
        "seat {0}: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint, or pass `--no-fingerprints`"
    )]
    SeatNoFingerprintKnown(u8),
    /// [`Error::SeatNoFingerprintKnown`] where the same inputs with
    /// `--no-fingerprints` would meet the no-TLV letter refusal at any pair
    /// of one letter (this seat's included) or `upgrade`'s refusal of two
    /// seeds sharing a letter: the flag is no remedy there (spec §5c).
    /// `upgrade`'s §4 rule on a card without fingerprints is asked by its
    /// caller, which prints this text for that case too.
    #[error(
        "seat {0}: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint"
    )]
    SeatNoFingerprintKnownLetterShared(u8),
    /// `create`: two different seeds with one letter (spec §5c).
    #[error(
        "{a} and {b} are two different seeds with letter {letter}: make a new seed for one of them with a free letter; an heir holding both could not tell them apart"
    )]
    LetterTwoSeeds {
        /// The first ("seat @0" or "seed 2").
        a: String,
        /// The second.
        b: String,
        /// The letter.
        letter: char,
    },
    /// `create` or `upgrade` of a card without the Fingerprints TLV: two
    /// seats of one letter that no given seed and no two real master
    /// fingerprints show are one seed (spec §5c; architect xr-codec-refusals
    /// c3 C-A, xr-nofp-one-letter s1 Q1 and Q3). `create_letters` returns
    /// `follows: false`; `create`'s chain runs set it.
    #[error(
        "seat @{a} and seat @{b} have letter {letter}, but `{verb}` cannot tell whether they are one seed: no given seed derives both keys, and a record's `00000000` is no fingerprint to compare; a card without fingerprints reads one letter as one seed, {remedy}",
        verb = if *.upgrade { "upgrade" } else { "create" },
        remedy = no_tlv_letter_remedy(*.a, *.b, *.follows)
    )]
    LetterNotComparedNoFingerprints {
        /// The first seat.
        a: u8,
        /// The second seat.
        b: u8,
        /// The letter.
        letter: char,
        /// `upgrade` rather than `create`.
        upgrade: bool,
        /// An addendum or a carry-over of a card without the TLV, which
        /// writes none whatever `--no-fingerprints` says.
        follows: bool,
    },
    /// A seat map that disagrees with the keys' origin fingerprints (spec
    /// §5c).
    #[error("seats @{a} and @{b}: {why}")]
    LetterFingerprintDisagree {
        /// The first seat.
        a: u8,
        /// The second.
        b: u8,
        /// What disagrees.
        why: String,
    },
    /// `upgrade --no-fingerprints` of a wallet whose seeds share a letter
    /// (spec §5c).
    #[error(
        "seats {seats} have different seeds of letter {letter}: `upgrade` with `--no-fingerprints` cannot seat two seeds that share a letter; keep the Fingerprints TLV"
    )]
    UpgradeSharedLetterNoFingerprints {
        /// The seats ("@1, @2").
        seats: String,
        /// The letter.
        letter: char,
    },
    /// `--seat-map` gives a seat another letter than the seed that derives
    /// its key (spec §5c: the seed's letter is the seat's). On a template
    /// typed out of order, §4's form: both numberings and both causes, the
    /// map counted in the other order or the key bound at another seat, and
    /// no map offered (spec PR 64 item (1); errata E58 Part A review r2 fold,
    /// M-1).
    #[error(
        "{}",
        crate::seating::map_refusal(*seat, *typed, *out_of_order, *at, *map, seed, *letter)
    )]
    SeatMapDisagreesSeed {
        /// The stored seat.
        seat: u8,
        /// Its typed number.
        typed: u32,
        /// Whether the template was typed out of order.
        out_of_order: bool,
        /// The typed seat the map gives the seed's letter, if any.
        at: Option<u32>,
        /// The seat map's letter.
        map: char,
        /// The seed as the run names it: "seed 2", or for a hot child
        /// "child 24/0 of seed 1" (it has no position of its own; errata E56
        /// "Nits batch B", journey J3 N-C).
        seed: String,
        /// The seed's letter.
        letter: char,
    },
    /// A typed letter no seed and no `--word1` confirms, on a card without
    /// fingerprints, or no seed confirms at a seat a card with the
    /// Fingerprints TLV declares `00000000` for and does not key (spec §5c;
    /// spec PR 67 (10), PR 69 (1)): there `--word1` lifts nothing, so the
    /// remedy names no `--word1` (`word1` false).
    #[error(
        "seat {seat}: letter {letter} typed, not checked against a seed (block `{first}` … `{last}`): on this card a wrong letter cannot be corrected at recovery; give its seed{}, or pass `--accept-typed-letter @{typed}`",
        if *.word1 { " or `--word1`" } else { "" }
    )]
    LetterTypedUnconfirmed {
        /// The stored seat.
        seat: u8,
        /// The typed numbering of the seat.
        typed: u32,
        /// The letter.
        letter: char,
        /// Its block's first word.
        first: &'static str,
        /// Its block's last word.
        last: &'static str,
        /// Whether `--word1` would lift the refusal (a card without
        /// fingerprints).
        word1: bool,
    },

    /// Several typed letters nothing confirms, named in one refusal (errata
    /// E51 "fix-list Minors and Nits", journey J4 F9).
    #[error(
        "seats {seats}: letters typed, not checked against a seed: on this card a wrong letter \
         cannot be corrected at recovery; give their seeds{}, or pass `{flags}`",
        if *.word1 { " or `--word1`" } else { "" }
    )]
    LettersTypedUnconfirmed {
        /// The stored seats with their letters ("@0 (letter A) and @1
        /// (letter B)").
        seats: String,
        /// The flags, in the typed numbering, in one command fragment.
        flags: String,
        /// Whether `--word1` would lift the refusal: in `create`, a card
        /// without fingerprints (every seat it names is such a card's, or
        /// every one a `00000000` seat of a card with the TLV, never a mix);
        /// never in `upgrade` (errata E139).
        word1: bool,
    },

    /// `upgrade`: typed letters that no given seed checks, at two or more
    /// seats, whatever their paths (spec §5c, errata E139), with the
    /// `00000000` seats of the same run that need the consent too, in one
    /// refusal ([`crate::seating::create_letters`]).
    #[error("{what}; give {seeds}, or pass `{flags}`")]
    LettersTypedTwoSeats {
        /// The seats with their letters, the path that seats share (nothing
        /// where none do), and what goes wrong.
        what: String,
        /// The seeds that lift the refusal ("the seed of one of the two").
        seeds: &'static str,
        /// The flags still missing, in one command fragment.
        flags: String,
    },
    // ---- Kits by role (spec §5c "Kits by role"; plan M10a) ----
    //
    // The texts the spec quotes are kept; the rest are *defaults* (errata
    // E29), pinned in `tests/m10a_kits.rs`.
    /// A `--role` value that is not `<name>=<role>[:<letters>]` (spec §5c).
    #[error("`--role {token}`: {why}; write `--role NAME=ROLE[:LETTERS]`")]
    RoleGrammar {
        /// The value given.
        token: String,
        /// What is wrong with it.
        why: String,
    },
    /// A refusal of the role set, carrying its whole text (spec §5c): two
    /// `--role` values for one name and token, two creators, a creator with
    /// or another role.
    #[error("{0}")]
    RoleDuplicate(String),
    /// A `--heir-card` value refused (spec §5c *Heir card modes*, in the
    /// spec's order): named by its position, never quoted (errata E47).
    #[error("`--heir-card` value {n}: {why}")]
    HeirCard {
        /// The value's position among the `--heir-card` values, from 1.
        n: usize,
        /// What is wrong with it, in the spec's words.
        why: String,
    },
    /// `verify --seat-lines` found no line beginning "seat key:" (spec §7
    /// `verify`, heir card modes).
    #[error("no seat-key line given")]
    SeatLinesNone,
    /// A line beginning "seat key:" that does not read as one (*default*:
    /// named by its line number, never quoted).
    #[error(
        "`--seat-lines` line {line}: not a seat-key line (`seat key: seat @I (letter L): origin path m/…, xpub …`, as the kit notes print it){}",
        seat_line_why(.why)
    )]
    SeatLineMalformed {
        /// The line's number in the text given, from 1.
        line: usize,
        /// The part of the line that does not read, with a next step (never
        /// the line's own text, errata E47); empty when the line's shape
        /// does not read (errata E55 R5-4 (b)).
        why: &'static str,
    },
    /// No given seed has a seat-key line's letter (spec §7 `verify`).
    #[error(
        "seat @{seat}, letter {letter}: no given seed has this letter; give this kit's own seed for this letter (its ms1 plate is labelled {letter})"
    )]
    SeatLineNoSeed {
        /// The line's seat.
        seat: u8,
        /// The line's letter (the hot child's own for the hot seat).
        letter: char,
    },
    /// No given seed has the letter of a seat-key line, but a given seed has
    /// the line's fingerprint and derives its xpub (or, on a line with no
    /// fingerprint, derives its xpub): the card, or this copy of its line,
    /// gives the seat a wrong letter, which `mr decode` tells apart (journeys
    /// r8 R8-9, J3 F3: "give this kit's own seed for this letter" sent the
    /// holder of that very seed in a loop; review JF8-D r1 M-1: a line alone
    /// does not show the card wrong).
    #[error(
        "seat @{seat}, letter {letter}: no given seed has this letter; seed {seed} (letter {seed_letter}) {has}: the card, or this copy of its line, gives seat @{seat} the wrong letter {letter}, and that seed's letter is {seed_letter}: `mr decode MR1_CARD` with this run's `--network` prints the card's seat map (MR1_CARD the card's strings; a sealed heir's card stays in its bag: ask the creator); if the card gives seat @{seat} letter {letter}, the creator mints the card again with `--seat-map` giving that seat letter {seed_letter} (and that seat holder's `--role` with letter {seed_letter}), and replaces it in every kit before any deposit; if it gives {seed_letter}, this copy of the line is mistyped: give the line as the kit prints it"
    )]
    SeatLineWrongLetter {
        /// The line's seat.
        seat: u8,
        /// The line's letter.
        letter: char,
        /// The given seed's position.
        seed: usize,
        /// The given seed's own letter.
        seed_letter: char,
        /// "has the line's fingerprint and derives its xpub", or, on a line
        /// with no fingerprint, "derives the line's xpub".
        has: &'static str,
    },
    /// No given seed has the letter of a hot seat's line: the hot child's
    /// own words are what the line takes (errata E55 R5-4 (d); journey J6
    /// F6).
    #[error(
        "seat @{seat}, letter {letter}: no given seed has this letter; seat @{seat} is a hot child: give the hot child's own words (from its ms1 plate in your kit), not its parent seed's"
    )]
    SeatLineNoHotSeed {
        /// The line's seat.
        seat: u8,
        /// The hot child's letter.
        letter: char,
    },
    /// A fingerprint a seat-key line gives that no given seed of its letter
    /// has (spec §7 `verify`; the text *default*).
    #[error(
        "seat @{seat}: no given seed of letter {letter} has the line's fingerprint {fingerprint}: a wrong seed or passphrase, or a line copied wrong ({})",
        seat_line_check(*.given)
    )]
    SeatLineFingerprint {
        /// The line's seat.
        seat: u8,
        /// The line's letter.
        letter: char,
        /// The line's fingerprint.
        fingerprint: String,
        /// Whether item 1 gave a passphrase to a given seed of the line's
        /// letter (spec section 18 item 7 (f)).
        given: bool,
    },
    /// A line no given seed agrees with (spec §7 `verify`): one failure line
    /// per seed it could take, the one its fingerprint picks or, on a line
    /// without one, each of its letter (spec PR 37, *default*, r138 N-3,
    /// r140 N-1), joined by line breaks.
    #[error(
        "{}",
        seat_line_xpub_text(*.seat, .seeds, .given)
    )]
    SeatLineXpub {
        /// The line's seat.
        seat: u8,
        /// The input positions of the seeds the line could take, in order.
        seeds: Vec<usize>,
        /// For each of `seeds`, whether item 1 gave it a passphrase (spec
        /// section 18 item 7 (f)).
        given: Vec<bool>,
    },
    /// A seat-key line's xpub or origin-path coin type of another network
    /// than `--network` (spec §7 `verify`; the text *default*).
    #[error(
        "seat @{seat}: the line's {what} is for {theirs}, but `--network` is {network}: give the network of the kit's card (a kit with no card, an executor-mode heir's, names it on its `network:` line)"
    )]
    SeatLineNetwork {
        /// The line's seat.
        seat: u8,
        /// "xpub" or "origin path's coin type".
        what: &'static str,
        /// The networks the line's value is for.
        theirs: &'static str,
        /// `--network`.
        network: String,
    },
    /// A creator, heir or co-signer role without letters (spec §5c: "letters
    /// mandatory").
    #[error(
        "role {name}={role} lists no seed: its letters are mandatory (`{name}={role}:LETTERS`)"
    )]
    RoleLettersMandatory {
        /// The participant.
        name: String,
        /// The role.
        role: &'static str,
    },
    /// A helper role with letters (spec §5c: "helper … no letters").
    #[error("role {name}=helper lists seeds: a helper holds no seed; give it another role")]
    HelperLetters {
        /// The participant.
        name: String,
    },
    /// A role that lists the hot child's own letter (spec §5c L3069).
    #[error(
        "role {name} lists letter {letter}, the hot child's own: list `hot` to hold child {child} of seed {parent}"
    )]
    RoleChildLetter {
        /// The participant.
        name: String,
        /// The child's letter.
        letter: char,
        /// `<len>/<i>`.
        child: String,
        /// The parent's letter.
        parent: char,
    },
    /// A role on an addendum that lists the live base card's hot child
    /// letter (fold J, slice J1; J1 build addendum U7): an addendum cannot
    /// change the hot seat.
    #[error(
        "role {name} lists letter {letter}, the hot child's own: an addendum cannot change the hot seat (child {child} of seed {parent}), so leave {letter} out of this role, or the role out when {letter} is all it lists"
    )]
    RoleChildLetterAddendum {
        /// The participant.
        name: String,
        /// The child's letter.
        letter: char,
        /// `<len>/<i>`.
        child: String,
        /// The parent's letter.
        parent: char,
    },
    /// A bare letter two seeds of the card share (spec §5c L3015).
    #[error(
        "role {name} lists letter {letter}, which seats {seats} share with different fingerprints: write it `{letter}#FINGERPRINT`"
    )]
    RoleSharedLetterBare {
        /// The participant.
        name: String,
        /// The shared letter.
        letter: char,
        /// The seats of that letter (`@1, @2`).
        seats: String,
    },
    /// A letter a role lists that no seat uses and no bundle entry names,
    /// on a card without a `held` entry (spec §5c L3221).
    #[error(
        "role {name} lists seed {seed}, which no seat of this card uses and no bundle entry names; the seats of this card use letters {used}: a seed's letter is the block its word 1 falls in (`letter X: word 1 …`)"
    )]
    ListedLetterUnused {
        /// The participant.
        name: String,
        /// `L` or `L#FINGERPRINT`.
        seed: String,
        /// The letters the card's seats use ("A, B, C"; errata E52 R2-39).
        used: String,
    },
    /// A role letter written `L#<8 hex>` whose letter fills no cold seat
    /// but that the card names (the hot child's parent, a bundle entry's
    /// letter, a seed a `held` entry covers): such a letter is written bare
    /// (spec §5c, the role grammar). A letter nothing on the card names is
    /// [`Self::ListedLetterUnused`].
    #[error(
        "role {name} lists seed {seed}, but seed {letter} fills no seat of this card, so no seat's fingerprint can confirm it: write `{letter}`, the letter alone"
    )]
    ListedFingerprintNoSeat {
        /// The participant.
        name: String,
        /// `L#FINGERPRINT`.
        seed: String,
        /// Its letter.
        letter: char,
    },
    /// A seat whose seed no role lists (spec §5c L3215).
    #[error(
        "no kit holds seed {0}: add it to the role that keeps it, as `--role NAME=heir:{0}` for an heir's seed, `--role NAME=cosigner:{0}` for a co-signer's, or `creator:{0}` for the creator's kit"
    )]
    SeatUnlisted(String),
    /// A `--hot-child` parent that no role lists (spec §5c L3218, r23 M8).
    #[error(
        "no kit holds seed {0}, the hot child's parent: add it to the role that keeps it, as `--role NAME=creator:{0}`"
    )]
    HotParentUnlisted(char),
    /// A run without a creator (spec §5c L3223).
    #[error(
        "no role is the creator: add `--role NAME=creator:LETTERS`, or, when `--root` or `--root-letters` lets the creator regrow a spending path of every refuge, `--role NAME=creator`"
    )]
    NoCreator,
    /// An heir whose kit would hold every seat (spec §5c L3075, Q26).
    #[error("heir {0}'s kit would hold every seat: the heir never holds every seed")]
    HeirEverySeat(String),
    /// An heir whose kit spends at slot 0 today (spec §5c L3079, r21 I3):
    /// no override.
    #[error(
        "heir {name}'s kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch {epoch} ({path}): the heir never holds a path that spends today{seat_map}"
    )]
    HeirSpendsToday {
        /// The participant.
        name: String,
        /// The first receivable epoch.
        epoch: u64,
        /// The path's keys (`@0` or `@1 + @2`).
        path: String,
        /// The seat-map clause (spec §5c, journeys r6 R6-8), " (seat @0 has
        /// letter B, …)", or "" when no letter of the path's seats came from
        /// `--seat-map`.
        seat_map: String,
    },
    /// A `--seat-check` value for a seat past the card's last (spec §7,
    /// journeys r6 R6-1, review r199 M-5, N-3): refused once the card is
    /// read, as a slot the card lacks is.
    #[error("`--seat-check` value {p}: the card has no seat @{seat}")]
    SeatCheckNoSeat {
        /// The value's position among the `--seat-check` values.
        p: usize,
        /// The seat as typed.
        seat: u32,
    },
    /// A `--seat-check` set id prefix that two given cards share (spec §7,
    /// review r201 M-3), as `export --next` refuses one.
    #[error(
        "`--seat-check` value {p}: its set id prefix is that of cards {first} and {second}: give the full set id"
    )]
    SeatCheckSharedPrefix {
        /// The value's position among the `--seat-check` values.
        p: usize,
        /// One card's set id.
        first: String,
        /// The other's.
        second: String,
    },
    /// A `--seat-check` value of 20 hex digits naming a given card (spec
    /// §5c, journeys r7 R7-2, review r234 M-4, r235 M-3, r236 M-4): the
    /// former one-key value or review r233's 40-bit halves, never compared;
    /// `leave_out` in `export` and `member --for-spend`.
    #[error(
        "`--seat-check` value {p} is a seat check in a former form (20 hex digits): re-print your kit notes from the kit's re-mint note (`create` or `upgrade` again, which gives the same card), and give the new value{}",
        leave_out_text(.leave_out)
    )]
    SeatCheckFormer {
        /// The value's position among the `--seat-check` values.
        p: usize,
        /// Whether the verb runs without the value (`export`, `member
        /// --for-spend`).
        leave_out: bool,
    },
    /// An heir role listing `hot` whose slot-0 spend-today test, rerun with
    /// the hot seat held, fires (spec §5c "Listing `hot`", owner ruling
    /// 2026-09-29 "Require a flag"): `create` refuses it unless given
    /// `--heir-holds-hot-path`.
    #[error(
        "heir {name}'s kit would spend deposits at slot 0 today through the hot child: rerun with `--heir-holds-hot-path` to hand it the hot path, or drop `hot`"
    )]
    HeirHotPath {
        /// The heir.
        name: String,
    },
    /// A `--hot-child` parent that an heir lists (spec §5c L4255, r22 I2):
    /// no override.
    #[error("heir {name} lists seed {parent}, the hot child's parent: {reason}")]
    HotParentHeir {
        /// The heir.
        name: String,
        /// The parent's letter.
        parent: char,
        /// With `--hot`, "that heir would hold the hot path through the
        /// parent"; without it, the cheap-wallet reason.
        reason: String,
    },

    // ---- String layer (spec §3 "String layer and checksum"; plan M2) ----
    //
    // The spec pins the refusals, not their wording; the texts below are
    // *defaults*, pinned here for the Go port.
    /// A string mixes upper and lower case (spec §3: "all lower or all upper
    /// case (mixed case refused)"; BIP 173).
    #[error(
        "the string mixes upper and lower case (BIP 173 forbids mixed case): type it again in one case (all lower case, as `mr create` prints it)"
    )]
    MixedCase,

    /// A string does not start with the prefix `mr1` (spec §3: "HRP `mr`,
    /// separator `1`").
    #[error("the string does not start with the prefix mr1")]
    WrongPrefix,

    /// A character after `mr1` is outside the BIP 173 data alphabet.
    #[error("character {0:?} is not in the codex32 alphabet (qpzry9x8gf2tvdw0s3jn54khce6mua7l)")]
    InvalidCharacter(char),

    /// The data part (the symbols after `mr1`) is longer than the regular
    /// code's 93 symbols (spec §3: "over 93 symbols, 80 data plus 13
    /// checksum"). Refused before any checksum work.
    #[error(
        "the string has {} symbols after mr1; the regular code allows at most 93 \
         (80 data plus 13 checksum)",
        grp(*.0)
    )]
    TooManySymbols(usize),

    /// The data part is shorter than the 13-symbol checksum.
    #[error(
        "the string has {} symbol{} after mr1; it needs at least the 13-symbol checksum",
        grp(*.0),
        if *.0 == 1 { "" } else { "s" }
    )]
    TooFewSymbols(usize),

    /// More data symbols than one string carries (spec §3: "at most 80 data
    /// symbols").
    #[error(
        "{} data symbols do not fit one mr1 string; the regular code carries at most 80",
        grp(*.0)
    )]
    TooManyDataSymbols(usize),

    /// A value handed to the string encoder is not a 5-bit symbol.
    #[error("{0} is not a 5-bit symbol")]
    SymbolOutOfRange(u8),

    /// The string is not a valid codeword (spec §3: a reading verb "refuses a
    /// string that is not a valid codeword; it never corrects silently").
    #[error("the mr1 checksum does not verify (mr repair corrects up to 4 substituted characters)")]
    ChecksumInvalid,

    /// `repair` found more substitutions than the code corrects (spec §3:
    /// "corrects up to **4 substitutions per string**"). A character left
    /// out or added reads so too, and the text says so (errata E51
    /// "fix-list Minors and Nits", journey J7 F6).
    #[error(
        "more than 4 substitutions, or a character left out or added (which `mr repair` does \
         not correct); the string cannot be corrected: count its characters and check each \
         against the engraving"
    )]
    Uncorrectable,

    /// `repair` was given no strings.
    #[error("no strings to repair")]
    NoStrings,

    /// A refusal of one string of a set, with its 0-based index in the set
    /// (`repair` is atomic over the set: one failure fails the whole call).
    #[error("string {index}: {error}")]
    InString {
        /// The string's 0-based index in the caller's list.
        index: usize,
        /// The refusal.
        error: Box<Error>,
    },

    // ---- Template lexer, unit walk and member evaluator (spec §5, §5a;
    // plan D4, D11; M3). Texts are *defaults* unless the spec pins one.
    /// A template in which one placeholder occurs more than once (spec §4
    /// step (4), a D rule, and §7 `create`: owner ruling E32 "Refuse", r44
    /// M-1, r45 M-3). The lexer refuses it before any miniscript parse, in
    /// `wsh()` and `tr()` alike, and decode refuses a carried md1 tree that
    /// repeats an index with the same text. The text is the spec's.
    #[error(
        "placeholder @{index} occurs {} times: no BIP 388 signer can register this set's members; give each occurrence its own seat (two seats of one seed are two keys under the path convention, §3)",
        grp(*count)
    )]
    RepeatedPlaceholder {
        /// The placeholder (typed `@j` in a template, stored `@i` on a card).
        index: u32,
        /// How many times it occurs.
        count: usize,
    },

    /// A template with a hash fragment (spec §4, r45 M-2, r46 M-2): `create`
    /// and `upgrade` refuse it with no override. The text is the spec's; the
    /// field is the first fragment in text order (`sha256`, `hash256`,
    /// `ripemd160` or `hash160`).
    #[error("this template has a hash fragment ({0}): hashlocks are deferred in this release")]
    HashFragment(&'static str),

    /// A malformed `@j` placeholder or template.
    #[error("template: {0}")]
    PlaceholderSyntax(String),

    /// `UNSPENDABLE(liana)` somewhere other than the root `tr()`'s internal
    /// key.
    #[error(
        "UNSPENDABLE(liana) is only a tr() internal key: write it as tr(UNSPENDABLE(liana),...)"
    )]
    MarkerPosition,

    /// No key was given for a typed `@j`.
    #[error("no key for @{0}")]
    MissingKey(u32),

    /// md-codec cannot carry the template's shape.
    #[error("md1 cannot carry this template: {0}")]
    TemplateShape(String),

    /// More than 16 units (spec §5a, §4 D).
    #[error("the template has {} units; a card allows at most 16 (spec §5a)", grp(*.0))]
    TooManyUnits(usize),

    /// S outside 1 … 32 (spec §5, §4 D).
    #[error("a card declares 1 to 32 slots, slot 0 and at most 31 `--slots` rows; this table has slot 0 and {} row{}, {} slots", grp((*.0).saturating_sub(1)), if *.0 == 2 { "" } else { "s" }, grp(*.0))]
    SlotCount(usize),

    /// A row with the wrong number of operations.
    #[error(
        "slot {slot}: the row has {} operation{} for {} unit{}",
        grp(*got),
        if *got == 1 { "" } else { "s" },
        grp(*want),
        if *want == 1 { "" } else { "s" }
    )]
    RowWidth {
        /// The slot.
        slot: usize,
        /// Operations given.
        got: usize,
        /// Units.
        want: usize,
    },

    /// A row's operation text does not parse.
    #[error("not a row operation: \"{0}\"")]
    RowSyntax(String),

    /// An operation the unit cannot take (spec §5a, §4 D).
    #[error("slot {slot}, unit {unit}: {op}: {reason}")]
    OpRefused {
        /// The slot.
        slot: usize,
        /// The unit.
        unit: usize,
        /// The operation.
        op: String,
        /// Why.
        reason: String,
    },

    /// A row removes every spending path (spec §5a: "If there is none, the
    /// row has no spending path and is refused").
    #[error("slot {slot}: the row leaves no spending path")]
    NoSpendingPath {
        /// The slot.
        slot: usize,
    },

    /// A bare `sh()` whose body is not a plain `pk`, `pkh`, `multi` or
    /// `sortedmulti` (spec §5a *A bare `sh()` holds only what Core parses
    /// there*, build readings of PRs 48 and 49, item 10): the slot's own
    /// refusal, the same at every epoch, as a recovery verb names it (slot 0
    /// counting as a row).
    #[error(
        "slot {slot}: its bare `sh()` body is not a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core cannot scan it"
    )]
    BareShBody {
        /// The slot.
        slot: usize,
    },

    /// `create` or `upgrade` given a template whose bare `sh()` body is not a
    /// plain `pk`, `pkh`, `multi` or `sortedmulti` (spec §5a).
    #[error(
        "slot 0: the template's bare `sh()` body is not a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core cannot scan it: {}",
        if *.upgrade {
            "`upgrade` makes no card of it; move its funds to a set whose template is in `wsh()`"
        } else {
            "write the template in `wsh()`"
        }
    )]
    BareShTemplate {
        /// Whether `upgrade` refuses it (the template is the md1's).
        upgrade: bool,
    },

    /// `create` or `upgrade` given a row that would make a bare `sh()` body
    /// other than a plain `pk`, `pkh`, `multi` or `sortedmulti` (spec §5a:
    /// any lock does); `create` names the `--slots` line before it.
    #[error(
        "slot {slot}: its bare `sh()` body would not be a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core could not scan it: a bare `sh()` takes no lock; {}",
        if *.upgrade {
            "use `--preset none`, or move to a set whose template is in `wsh()`"
        } else {
            "write the template in `wsh()`"
        }
    )]
    BareShRow {
        /// The slot.
        slot: usize,
        /// Whether `upgrade` refuses it.
        upgrade: bool,
    },

    /// A lock kind some slot produces has no delta (spec §4 D).
    #[error("a {0} after() needs its delta, and the header carries none")]
    DeltaMissing(&'static str),

    /// Epoch ≥ 1 on a card with no epoch axis (spec §5 "No epoch axis").
    #[error(
        "epoch {0} does not exist: this card has no epoch axis, so only epoch 0 exists (spec §5)"
    )]
    NoEpochAxis(u64),

    /// An epoch past the index limit or past every deadline function's range.
    #[error("epoch {0} does not exist on this card (spec §5)")]
    EpochDoesNotExist(u64),

    /// An epoch past the card's last valid epoch, which the refusal names
    /// (errata E52 R2-34; [`Error::EpochDoesNotExist`] when no epoch of
    /// the card is valid).
    #[error(
        "epoch {epoch} does not exist on this card: the last valid epoch is {} (spec §5)",
        grp(*last)
    )]
    EpochPastEnd {
        /// The epoch asked for.
        epoch: u64,
        /// The card's last valid epoch.
        last: u64,
    },

    /// A slot outside the table.
    #[error(
        "slot {slot} does not exist: the card has {} slot{}; {}",
        grp(*slots),
        if *slots == 1 { "" } else { "s" },
        slot_range(*slots)
    )]
    SlotOutOfRange {
        /// The slot asked for.
        slot: usize,
        /// S.
        slots: usize,
    },

    /// A template `older()` with bits outside the value field and type flag,
    /// or a zero value field (spec §4 D).
    #[error(
        "older({0}) sets bits outside the 16-bit value field and the type flag, or has a zero value"
    )]
    OlderBits(u32),

    /// rust-miniscript could not type a fragment.
    #[error("miniscript typing: {0}")]
    Typing(String),

    /// md-codec refused a conversion.
    #[error("md-codec: {0}")]
    Md(String),

    /// An `export` refusal: a `--next` target, a `--child` declaration or a
    /// range the run cannot use (spec §7 `export`; plan M12). The text is
    /// the refusal.
    #[error("{0}")]
    Export(String),

    /// A refusal of a hot child's public record (spec §5c *Minting from the
    /// hot child's public record*, §7 `verify`'s parentage form; §9 Q43):
    /// its online checks and the sitting's. The text is the refusal, built
    /// from public values only (letters, indexes, paths, fingerprints, set
    /// ids).
    #[error("{0}")]
    HotRecord(String),

    /// A `--hot-record` value whose word 1 is not in the BIP-39 English
    /// list (spec §5c: the letter computed "as `--word1` does (a word
    /// outside the English list refused the same way)"), naming the nearest
    /// words.
    #[error(
        "`--hot-record` value {k}: its word is not in the BIP-39 English list; nearest: {nearest}"
    )]
    HotRecordWordNotInList {
        /// The value's position among the `--hot-record` values (from 1).
        k: usize,
        /// The nearest list words.
        nearest: String,
    },

    /// Rendering a member failed.
    #[error("rendering the member: {0}")]
    MemberRender(String),

    /// `member --as md1` for a Liana-key member other than (0, 0) (spec §4:
    /// "md1 refuses this internal key on any use site but `<0;1>`").
    #[error(
        "md1 carries the UNSPENDABLE(liana) internal key only at <0;1>: only member (0, 0) of this set has an md1 card; use --as descriptor or --as policy"
    )]
    LianaMd1OnlyAtOrigin,

    /// `member --as policy` on a bare NUMS internal key (spec §7 presets,
    /// text pinned there).
    #[error(
        "a bare NUMS internal key is not a BIP 388 key: Ledger and BitBox02 cannot register this policy; use `UNSPENDABLE(liana)`"
    )]
    NumsNotBip388,

    // ---- M3 whole-diff review fold (plan §13). Texts are *defaults*.
    /// An output route (`render_member`, `bip388_policy`, `member_md1`) was
    /// given an invalid member (spec §5: "Recovery verbs skip an invalid
    /// member and name it; hand-out verbs refuse it").
    #[error(
        "member ({epoch}, {slot}) is invalid: a lock is outside its kind's range, so it has no script (spec §5)"
    )]
    InvalidMember {
        /// Epoch e.
        epoch: u64,
        /// Slot s.
        slot: usize,
    },

    /// An output route was given a key-path-only `tr()` member whose internal
    /// key is unspendable (NUMS or `UNSPENDABLE(liana)`): it has no spending
    /// path, and funds sent to it are burned (spec §5a "removing every leaf
    /// leaves a key-path-only `tr()`").
    #[error(
        "member ({epoch}, {slot}) is a key-path-only tr() with an unspendable internal key: it has no spending path"
    )]
    UnspendableKeyPathOnly {
        /// Epoch e.
        epoch: u64,
        /// Slot s.
        slot: usize,
    },

    /// An absolute lock value outside its kind's range reached a writer (spec
    /// §5a: "a lock's kind always comes from the lock …, never from the
    /// number"): it is refused, never written or saturated.
    #[error("a {kind} after({value}) is outside its kind's range and cannot be written")]
    LockOutOfRange {
        /// `height` or `time`.
        kind: &'static str,
        /// The value.
        value: i64,
    },

    /// A zero delta (the header decoder refuses one too, M4).
    #[error("the {0} delta is zero: an epoch axis needs a positive delta")]
    DeltaZero(&'static str),

    /// A seated xpub handed to `bip388_policy` is not the card's key at that
    /// seat (key and chain code, or the depth, child number, parent
    /// fingerprint or network the card's origin fixes).
    #[error("card @{key}: the seated xpub is not the card's key: {reason}")]
    SeatedXpubMismatch {
        /// The card's stored `@i`.
        key: u8,
        /// What differs.
        reason: String,
    },

    /// Two typed placeholders given the same key (BIP 388 requires distinct
    /// keys; md-codec would merge them into one placeholder).
    #[error("@{first} and @{second} are given the same key: each placeholder needs its own key")]
    DuplicateKey {
        /// The first typed `@j`.
        first: u32,
        /// The second.
        second: u32,
    },

    // ---- M3 whole-diff review r2 fold (plan §13); RA stage C (spec §7
    // `member`, "Registrability is decided per signing device").
    /// A BIP 388 policy asked for registration while **no** seat it carries
    /// comes from a seed or plate with a known master fingerprint (see
    /// `render::Bip388Policy::seats`): no signer finds a key of its own.
    /// The text names the seats in the registration note's words (spec §7
    /// `member`, r43 M-3; [`crate::render::Bip388Policy::registration_note`]).
    #[error(
        "this policy cannot be registered on a signer: no seat it carries comes from a seed or plate with a known master fingerprint; {}",
        lines.join("; ")
    )]
    NotRegistrable {
        /// The carried card-only seats (stored `@i`).
        card_only: Vec<u8>,
        /// The carried seats given a seed or plate whose master fingerprint
        /// is unknown (errata E34).
        no_origin: Vec<u8>,
        /// The seats given a seed or plate whose key the member drops.
        dropped: Vec<u8>,
        /// The registration note's lines naming them.
        lines: Vec<String>,
    },

    /// [`crate::render::Bip388Policy::for_registration`] of a policy with a
    /// seat whose mk1 plate carries another fingerprint than the card
    /// declares (spec §4: a loud warning in a recovery verb, never a block;
    /// spec §7 `member`, r43 I-1, r44 N-3: the **whole** policy is offered
    /// for display only). One sentence per seat, the spec's text.
    #[error(
        "{}",
        seats.iter().map(|s| format!("seat {s} is fingerprint-disputed: the policy is offered for display only")).collect::<Vec<_>>().join("; ")
    )]
    NotRegistrableFingerprint {
        /// The disputed keys (stored `@i`).
        seats: Vec<u8>,
    },

    // ---- Epoch header (spec §3 "The card"; plan M4). Texts are *defaults*
    // unless the spec pins one (the reserved-flag text is pinned).
    /// The header's version field holds a version this release does not read
    /// (spec §3 "Versioning": "A decoder refuses an unknown `mr` version").
    /// Checked before any flag.
    #[error("mr1 version {0} is not one this release reads (it reads {v})", v = crate::layout::VERSION)]
    UnknownVersion(u64),

    /// The content of a chunk set says another version than its strings.
    #[error("mr1: the strings say version {outer} and their content says version {inner}")]
    VersionDisagrees {
        /// The version the chunk headers carry.
        outer: u8,
        /// The version the reassembled content starts with.
        inner: u8,
    },

    /// A reserved flag set on a v1 card (spec §3 "Reserved flags (D)"). Fold
    /// J, slice J1 defines the successor and addendum flags, and W-14 stage 1
    /// spends fold I's floor flag as the horizon's high bit, so no decode
    /// returns it; it stays for the tests that name it. The displayed text is
    /// exactly the spec's pinned text; the field names the flag and is not
    /// displayed.
    #[error("malformed: reserved flag set on a v1 card")]
    ReservedFlag(&'static str),

    /// Fold J, slice J1, canonical rule 1 (spec §3 *Shapes*, the decode
    /// texts): the successor and addendum flags both set, refused when the
    /// addendum flag (card flag bit 2) is read.
    #[error("malformed: the successor and addendum flags are both set")]
    SuccessorAndAddendum,

    /// Canonical rule 1: the addendum flag without the shape-table flag,
    /// refused when the shape-table flag (bit 3) is read.
    #[error("malformed: an addendum card without the shape table")]
    AddendumWithoutShapeTable,

    /// Canonical rule 1: the successor flag without the path-convention
    /// flag, refused when the path-convention flag (bit 5) is read.
    #[error("malformed: a successor card without the path convention")]
    SuccessorWithoutConvention,

    /// Canonical rule 1: the addendum flag without the path-convention flag,
    /// refused when the path-convention flag (bit 5) is read.
    #[error("malformed: an addendum card without the path convention")]
    AddendumWithoutConvention,

    /// Canonical rule 1 (owner ruling 2026-10-13, J1 Q4): the bundle flag
    /// on an addendum, refused when the bundle flag (bit 4) is read.
    #[error("malformed: an addendum card with a bundle list")]
    AddendumWithBundle,

    /// Canonical rule 2 on an addendum: `σ_base` = 0, refused when the
    /// field is read.
    #[error("malformed: σ_base is 0 on an addendum card")]
    SigmaBaseZero,

    /// Canonical rule 2 on an addendum: S_total < σ_base + Σ S_k, refused
    /// once every S_k is read; `last` is σ_base + Σ S_k − 1.
    #[error("malformed: S_total is {total}, below the addendum's slots {first} … {last}")]
    AddendumSlotsBeyondTotal {
        /// S_total.
        total: u32,
        /// σ_base.
        first: u32,
        /// σ_base + Σ S_k − 1.
        last: u32,
    },

    /// Canonical rule 5 on an addendum: `n_new` > m, refused when m is read
    /// (or worked out under seat = letter).
    #[error("malformed: an addendum card adds {n_new} seats but has {m}")]
    AddendumNewSeats {
        /// `n_new`.
        n_new: u8,
        /// m.
        m: usize,
    },

    /// AT10 (spec §5d *The stub check across a chain*): a run on an
    /// addendum without its parent card, a plate at seat `.0`'s path
    /// failing the stub check (the lowest such seat).
    #[error("{}", crate::chain_text::at10(*.0))]
    AddendumPlateNoStub(u8),

    /// The header ends inside a field. Inside the purpose number field the
    /// text adds the re-mint sentence, as the other two pre-release forms do
    /// (spec §3 *Purpose number on the card*, journeys round 6 fix-list
    /// items, item 7).
    #[error("the card header ends inside its {0} field{tail}", tail = truncated_tail(.0))]
    HeaderTruncated(&'static str),

    /// A card's purpose number is not the version's (spec §3 *Purpose
    /// number on the card*, *default*, review r132 M-2, M-3): every release
    /// of version 0 writes 270028 ([`crate::layout::PURPOSE_NUMBER`]), and a
    /// decoder refuses any other value.
    #[error("purpose number {0}: this version's cards carry 270028; {why}", why = PRE_RELEASE_REMINT)]
    PurposeNumber(u32),

    /// A header varint is not in its minimal LP4-ext form (spec §3
    /// "Canonical bytes (D)": "a non-minimal varint").
    #[error("the header's {0} varint is not minimal; {why}", why = non_minimal_why(.0))]
    NonMinimalVarint(&'static str),

    /// A pad bit after the header is not zero (spec §3 "Canonical bytes
    /// (D)": "a non-zero padding bit").
    #[error("a padding bit after the card header is not zero; no release writes it")]
    NonZeroPad,

    /// `anchor_height` outside 1 … 499,999,999 (spec §4 D).
    #[error("anchor_height {} is outside 1 … 499,999,999 (spec §4)", crate::tip::fmt_int(i128::from(*.0)))]
    AnchorHeightRange(u32),

    /// `anchor_time` outside 500,000,000 … 0x7FFF_FFFF (spec §3, §4 D).
    #[error("anchor_time {} is outside 500,000,000 … 2,147,483,647 (spec §3, §4)", crate::tip::fmt_int(i128::from(*.0)))]
    AnchorTimeRange(u32),

    /// A horizon of 0 … 10 (spec §3 *Horizon*: "a value of 0 … 10 is refused,
    /// once both parts are read").
    #[error("a horizon of {0} years is refused: absent means 10, so a written horizon is 11 to 63")]
    HorizonTooSmall(u8),

    /// The U field is outside 1 … 16 (spec §3: "U, the unit count (5 bits,
    /// 1…16").
    #[error("the header's U field gives {0} units; a card has 1 to 16")]
    UnitCountField(u8),

    /// A preset id no preset has (spec §5b: two presets).
    #[error("preset id {0} names no preset")]
    UnknownPreset(u8),

    /// The own-wallet flag on a one-slot card (spec §3: "the flag is refused
    /// when S = 1").
    #[error("the own-wallet field is refused on a card with one slot")]
    OwnWalletSingleSlot,

    /// The own-wallet flag with every mark clear (spec §3: "the flag with
    /// every mark bit clear is refused (absent means all clear)").
    #[error("the own-wallet field marks no row; absent means all clear")]
    OwnWalletNoMarks,

    /// A seat map written out although it is the identity (spec §3: "a card
    /// with the flag clear whose written seat map is the identity is refused
    /// as non-canonical").
    #[error(
        "the seat map is written out although it is the identity; the seat-letter flag replaces it (non-canonical)"
    )]
    WrittenIdentityMap,

    /// A bundle entry of kind 3 (spec §3: "**3** is refused (D), for a later
    /// version").
    #[error("bundle entry kind {0} is refused: it is reserved for a later version")]
    BundleKind(u8),

    /// A bundle entry equal to an earlier one (spec §3: "a repeated entry …
    /// refused").
    #[error("bundle entry {0} repeats an earlier entry")]
    BundleRepeat(usize),

    /// A child entry whose child letter is its parent's letter (spec §3; rests
    /// on the §9 Q25 spec note).
    #[error(
        "a bundle child entry has child letter {}, its parent's own letter",
        crate::header::letter_char(*.0)
    )]
    BundleChildLetterIsParent(u8),

    /// A kind-0 bundle entry naming the card's own set id (spec §3: "a kind-0
    /// entry equal to the card's own set id prefix" is refused, D). The text
    /// is a *default* (errata E24).
    #[error(
        "bundle entry {index} names this card's own set id (prefix {prefix:08x}): a card cannot list itself"
    )]
    BundleSelfReference {
        /// The entry's position in the list (from 0).
        index: usize,
        /// The card's own set-id prefix (its first 32 bits).
        prefix: u32,
    },

    /// A second kind-2 entry with the child flag (spec §3: "at most one entry
    /// carries it").
    #[error("the bundle list has a second child entry; at most one entry names a child")]
    BundleTwoChildEntries,

    /// A bundle entry not above the entry before it in the order of their
    /// encoded bits (spec §3 "Entry order (D)": "A decoder refuses entries
    /// not in strictly ascending order"). The index is the first entry out
    /// of order (from 0). The text is a *default*.
    #[error(
        "bundle entry {0} is not above the entry before it: entries are written in strictly ascending order of their encoded bits"
    )]
    BundleOrder(usize),

    /// The rounds flag without the path-convention flag (spec §3).
    #[error("the rounds field is refused on a card without the path convention")]
    RoundsWithoutConvention,

    /// A rounds seat not above the one before it (spec §3: "seats strictly
    /// ascending").
    #[error("rounds seat {0} is not above the seat before it; seats are strictly ascending")]
    RoundsUnsorted(u8),

    /// A round of 0 in the rounds field (spec §3: "absent means 0").
    #[error("seat {0} is listed at round 0; a seat at round 0 is left out of the rounds field")]
    RoundZero(u8),

    /// 32·r + i ≥ 2²⁹ (spec §3: "so r is at most 16,777,215").
    #[error(
        "seat {seat} at round {round}: 32·r + i reaches 2^29, which an md1 path component cannot carry"
    )]
    RoundOverflow {
        /// The seat i.
        seat: u8,
        /// The round r.
        round: u32,
    },

    /// A header the writer cannot write as given.
    #[error("cannot write the header: {0}")]
    HeaderEncode(String),

    /// A rows-form table met a header codec with no row codec (M5 supplies
    /// it).
    #[error(
        "this reader has no row codec: the rows form of a slot table cannot be read or written"
    )]
    RowCodecMissing,

    // ---- Rows and slot-table presets (spec §5a, §5b; plan M5). The spec
    // names these refusals, not their wording; the texts are *defaults*,
    // pinned here for the Go port.
    /// A row opcode of 10 … 15 (spec §4 D: "a decoder refuses codes 10–15, and
    /// a new operation needs a new version").
    #[error(
        "row opcode {0} is refused: codes 10 to 15 are unused in this version, and a new operation needs a new version"
    )]
    UnusedOpcode(u8),

    /// A row argument out of its range (spec §4 D: "scale k = 0 or |k| > 15, a
    /// wait of 0 or above 65,535, shift j = 0 or |j| > 65,535, |j| > 65,535 for
    /// to-deadline and add-deadline").
    #[error("row operation {op}: {reason}")]
    RowArgument {
        /// The operation as read.
        op: String,
        /// Why it is refused.
        reason: String,
    },

    /// The rows form with S = 1 (spec §5b: "rows form with S = 1 equals
    /// `none`'s expansion and is refused (D").
    #[error(
        "a slot table in rows form with S = 1 is preset none written out; the preset form is canonical, so no release writes it"
    )]
    RowsFormSingleSlot,

    /// Rows equal to a preset's expansion (spec §3 "Canonical bytes (D)":
    /// "rows that equal a preset's expansion written out (the preset form is
    /// canonical)").
    #[error(
        "the rows equal preset {0}'s expansion written out; the preset form is canonical, so no release writes it"
    )]
    RowsEqualPreset(&'static str),

    /// A preset whose own S differs from the card's (spec §3 "Canonical bytes
    /// (D)": "an S that disagrees with the preset's own S").
    #[error("preset {preset} has S = {}; the card says S = {slots}", grp(*expected))]
    PresetSlotMismatch {
        /// The preset's name.
        preset: &'static str,
        /// S as the card writes it.
        slots: u8,
        /// The preset's own S (`none`: 1 on every template; `classic`:
        /// 16 + L on the template the card carries).
        expected: usize,
    },

    /// A rows-form table whose row count is not S − 1.
    #[error("S = {slots} needs S - 1 rows; the table has {}", grp(*rows))]
    RowCount {
        /// S.
        slots: u8,
        /// Rows given.
        rows: usize,
    },

    /// `create`/`upgrade` given an all-keep row (spec §5a: "an all-keep row is
    /// refused"; its member is slot 0's at every epoch, §5a "a row that
    /// produces the same script as slot 0").
    #[error(
        "slot {slot}: the row is all keep, so its members are slot 0's at every epoch and the heir would scan it for nothing: drop the row, or give it an operation (`mr units` lists them)"
    )]
    AllKeepRow {
        /// The slot.
        slot: usize,
    },

    /// `create`/`upgrade` asked for `classic` on a template with no lock
    /// (spec §5b: "`create` and `upgrade` refuse `classic` (P) when the
    /// template has no lock (L = 0) … The refusal points to `none`, or to
    /// explicit add-wait or add-deadline rows").
    #[error(
        "preset classic needs a lock: this template has none, so its 15 rows would all be slot 0 again; use preset none, or add-wait or add-deadline rows to give it locks"
    )]
    ClassicNoLock,

    /// `classic` on a bare `sh()` template, which takes no lock row (spec
    /// §5b, review r211 M-4): the refusal points to `none` and `wsh()` only.
    #[error(
        "`classic` gives this template no locks: use `--preset none`, or write it in `wsh()` to add locks"
    )]
    ClassicNoLockBareSh,

    // ---- The embedded payload, P⁺ and the decode checklist (spec §3, §4;
    // plan M6). The spec names these refusals, not their wording; the texts
    // are *defaults*, pinned here for the Go port.
    /// A convention card carries a path declaration other than the empty
    /// shared one (spec §3: "a card with the flag and any other path
    /// declaration is refused (D)").
    #[error(
        "a card with the path convention carries no origin path, and this one carries a path declaration (spec §3)"
    )]
    CarriedPathUnderConvention,

    /// An OriginPathOverrides TLV (0x03) on a convention card (spec §3: "On a
    /// card with the path-convention flag, OriginPathOverrides is refused too
    /// (D): the convention decides every path").
    #[error(
        "the OriginPathOverrides TLV (0x03) is refused on a card with the path convention: the convention decides every path"
    )]
    OriginOverrideUnderConvention,

    /// A UseSitePathOverrides TLV (0x00) (spec §4: "including any
    /// `UseSitePathOverrides` TLV (tag 0x00, refused whatever it carries").
    #[error(
        "the UseSitePathOverrides TLV (0x00) is refused whatever it carries: every key's use site is exactly /<0;1>/* (spec §4)"
    )]
    UseSiteOverrideTlv,

    /// A carried md1 field with a tag this release does not know: md-codec's
    /// own refusal (the version rule).
    #[error("{}", md_codec::Error::UnknownTlv { tag: *.0 })]
    UnknownTlv(u8),

    /// A use-site path other than exactly `/<0;1>/*` (spec §4).
    #[error("the use-site path is {0}; every key's use site is exactly /<0;1>/* (spec §4)")]
    UseSiteNotStandard(String),

    /// An md1 payload version md-codec does not read (spec §3 "Versioning": "A
    /// decoder refuses … an unknown md1 payload version").
    #[error("{}", md_codec::Error::WireVersionMismatch { got: *.0 })]
    UnknownMd1Version(u8),

    /// A payload with an unresolved origin (spec §3: "a payload with an
    /// unresolved origin (\"supply on restore\", `MissingExplicitOrigin`) is
    /// refused (D)").
    #[error(
        "the payload leaves @{0}'s origin path unresolved (\"supply on restore\"): an mr1 card carries every origin (spec §3)"
    )]
    MissingOrigin(u8),

    /// md-codec's strict decoder refuses the embedded payload.
    #[error("the embedded md1 payload does not decode: {0}")]
    PayloadDecode(String),

    /// The carried bits are not P, the structural re-serialisation of the
    /// decoded payload (spec §3: "Its bits must equal **P**").
    #[error(
        "the embedded md1 payload is not its canonical form P (md-codec's unadmitted re-serialisation of it); no release writes it"
    )]
    PayloadNotCanonical,

    /// More zero bits after P than the card's form admits (spec §3: 0 to 4
    /// on a single string, at most 7 chunked).
    #[error(
        "{} padding bits follow the payload; this form allows at most {}, so no release writes it",
        grp(*bits),
        grp(*max)
    )]
    PayloadPadding {
        /// The zero bits after P.
        bits: usize,
        /// The form's maximum.
        max: usize,
    },

    /// P or P⁺ longer than md1's maximum (spec §3: "`total_bits` ≤ 20,480
    /// (D), for P and, under the path convention, for P⁺").
    #[error("{which} is {} bits long; total_bits is at most 20,480 (spec §3)", grp(*bits))]
    TotalBitsCap {
        /// `P` or `P⁺`.
        which: &'static str,
        /// Its length.
        bits: usize,
    },

    /// A flag-clear card whose paths are the convention written out (spec
    /// §3: "is refused (D): it is the convention written out").
    #[error(
        "the card's origin paths are the Refugium path convention written out: such a card sets the path-convention flag and carries no path (spec §3)"
    )]
    ConventionWrittenOut,

    /// The seat-letter flag with n > 16 (spec §3: "no letter for seat 16 on").
    #[error(
        "the seat-letter flag is refused on a card with {0} keys: no letter exists for seat 16 or above (spec §3)"
    )]
    SeatLetterFlagTooManySeats(u8),

    /// A written seat map whose m differs from md1's n (spec §3).
    #[error("the seat map has {} seats, but the payload has {n} keys", grp(*m))]
    SeatCountMismatch {
        /// m, the seat map's length.
        m: usize,
        /// md1's n.
        n: u8,
    },

    /// The header's U differs from the walk's unit count (spec §3).
    #[error("the header says U = {header} units, but the template has {}", grp(*walk))]
    UnitCountMismatch {
        /// U as the header writes it.
        header: u8,
        /// The walk's unit count.
        walk: usize,
    },

    /// A rounds seat not below n (spec §3: "a seat not below n, checked after
    /// the payload").
    #[error("the rounds field lists seat {seat}, but the payload has {n} keys (seats 0 to n - 1)")]
    RoundsSeatNotBelowN {
        /// The seat.
        seat: u8,
        /// md1's n.
        n: u8,
    },

    /// A bundle child letter that two seats carry (spec §3: "or is the letter
    /// of two seats of the seat map").
    #[error(
        "the bundle child letter {} is the letter of two seats; the hot child fills one seat",
        crate::header::letter_char(*.0)
    )]
    BundleChildTwoSeats(u8),

    /// Two same-letter placeholders whose paths are the same key or publicly
    /// derivable from one another (spec §5c "Admission").
    #[error(
        "@{a} and @{b} have the same letter {} and origin paths of which one is the other followed only by unhardened steps: the same key, or one derivable from the other (spec §5c)",
        crate::header::letter_char(*letter)
    )]
    SameLetterPaths {
        /// The first seat.
        a: u8,
        /// The second seat.
        b: u8,
        /// Their letter.
        letter: u8,
    },

    /// A horizon on a card with no epoch axis (spec §3).
    #[error("the horizon field is refused on a card with no epoch axis: there is no e_hi to move")]
    HorizonNoEpochAxis,

    /// An anchor without its delta (spec §3).
    #[error("anchor_{0} is present without its delta")]
    AnchorWithoutDelta(&'static str),

    /// An anchor beside a template `after()` of its kind (spec §3).
    #[error("anchor_{0} is present although the template has a {0} after(), which is the anchor")]
    AnchorBesideTemplateAfter(&'static str),

    /// A delta with neither an anchor nor a template `after()` of its kind
    /// (spec §3).
    #[error("the {0} delta is present with neither an anchor nor a template after() of its kind")]
    DeltaWithoutAnchor(&'static str),

    /// A template spending path mixing lock kinds (spec §4, BIP 379).
    #[error(
        "a template spending path has both a height and a time after(), or both a block and a time older() (BIP 379 timelock mixing)"
    )]
    TimelockMixing,

    /// A slot whose member at epoch 0 is invalid (spec §4, §5).
    #[error("slot {slot} has no valid epoch: its member at epoch 0 is invalid{cause} (spec §5)")]
    Epoch0Invalid {
        /// The slot.
        slot: usize,
        /// The lock that makes it invalid, as ": its `after(N)` is …"
        /// (empty when none is known).
        cause: String,
    },

    // ---- Chunked cards (spec §3, §9 Q11; plan M8) ----
    //
    // The chunk layout is ruled (spec §3 *Chunked form*, `layout::CHUNK_*`);
    // the texts are *defaults*, pinned here for the Go port. A
    // refusal of one chunk comes wrapped in [`Error::InString`] with the
    // chunk's position in the caller's list; a refusal of the set does not.
    /// A chunked card was given as fewer than two strings (errata E25: one
    /// string is always a single-string card).
    #[error(
        "a chunked card is a set of at least 2 chunks, but one string was given; read one string as a single-string card"
    )]
    ChunkSetTooSmall,

    /// A chunk too short for its 38-bit chunk header: fewer than 8 data
    /// symbols (spec §3 *Chunked form*, §4 step (0)).
    #[error(
        "the chunk has {} data symbols, too few for its 38-bit chunk header",
        grp(*.0)
    )]
    ChunkTooShort(usize),

    /// A chunk header whose chunked flag is clear.
    #[error("the chunk header's chunked flag is clear")]
    ChunkFlagClear,

    /// A chunk index not below the chunk count: a set rule, after the ids
    /// and counts, wrapped in [`Error::InString`] with the string's position.
    #[error(
        "the chunk header gives index {index} in a set of {count} chunks (indexes 0 to {})",
        count.saturating_sub(1)
    )]
    ChunkIndexOutOfRange {
        /// The index field.
        index: u8,
        /// The count field.
        count: u8,
    },

    /// A chunk whose symbol padding is not the zero bits up to the next
    /// symbol boundary (0 to 4) after its whole bytes.
    #[error(
        "the chunk ends in {} bits after its last whole byte; a chunk ends with the 0 to 4 zero bits up to a symbol boundary, so no release writes it",
        grp(*.0)
    )]
    ChunkPadding(usize),

    /// Two chunks of the set carry different chunk-set ids (md-codec's T2g):
    /// chunks of different cards.
    #[error(
        "string {index}{} is of the chunk set that begins `{}`, but string {first_index} of the set that begins `{}`: these strings are not one card",
        from_zero_note(*index),
        engraved_set_prefix(*got, *got_count),
        engraved_set_prefix(*expected, *expected_count)
    )]
    ChunkSetIdMismatch {
        /// Original position of the chunk used as the reference.
        first_index: usize,
        /// The string's position in the caller's list.
        index: usize,
        /// The first chunk's chunk-set id.
        expected: u32,
        /// This chunk's.
        got: u32,
        /// The first chunk's count.
        expected_count: u8,
        /// This chunk's count.
        got_count: u8,
    },

    /// Two chunks of the set carry different counts (md-codec's T2e).
    #[error("string {index}{} says the card has {got} chunks, but string {first_index} says {expected}", from_zero_note(*index))]
    ChunkCountMismatch {
        /// Original position of the chunk used as the reference.
        first_index: usize,
        /// The string's position in the caller's list.
        index: usize,
        /// The first chunk's count.
        expected: u8,
        /// This chunk's.
        got: u8,
    },

    /// Two chunks with one index.
    #[error(
        "chunk {0} is given twice: give each of the card's chunks once (chunks are numbered from 0)"
    )]
    ChunkDuplicate(u8),

    /// Two chunks with one index and a chunk missing (errata E53 M-n;
    /// journey J7 M-2): the repeat names the lowest missing chunk too.
    #[error(
        "chunk {index} is given twice and chunk {missing} not at all: give all {count} chunks of the card, each once (chunks are numbered from 0)"
    )]
    ChunkDuplicateMissing {
        /// The repeated index.
        index: u8,
        /// The lowest index not given.
        missing: u8,
        /// The count field.
        count: u8,
    },

    /// A set with an index gap: chunks are missing (md-codec's T2f). The
    /// refusal names the lowest missing index (spec §3 *Chunked form*, r49
    /// m4).
    #[error("the chunk set lacks chunk {index} of {count} (indexes from 0)")]
    ChunkMissing {
        /// The lowest missing index.
        index: u8,
        /// The count field.
        count: u8,
    },

    /// Chunk sizes other than the ones the writer gives the card's content:
    /// a count other than max(2, ⌈len / 45⌉) (spec §3 *Chunked form*, r36
    /// N-5), or another slicing at that count.
    #[error("{}", chunk_sizes_text(got, want, *total, *count))]
    ChunkSizes {
        /// The content bytes of each chunk, by index.
        got: Vec<usize>,
        /// What the writer gives: the slices at the canonical count
        /// (`want.len()` chunks).
        want: Vec<usize>,
        /// The content's length in bytes.
        total: usize,
        /// The chunk count.
        count: u8,
    },

    /// The reassembled content hashes to a chunk-set id other than the one
    /// every chunk carries (md-codec's derived-id check): chunks of different
    /// cards, or a changed header.
    #[error(
        "the chunks carry chunk set id {field:05x}, but the card they reassemble to has {derived:05x}: these chunks are not one card"
    )]
    ChunkSetIdContent {
        /// The id every chunk header carries.
        field: u32,
        /// The id of the reassembled content.
        derived: u32,
    },

    /// A chunked card's padding after P is not the zero bits to the next
    /// byte boundary (spec §3 *Chunked form*: "0 to 7, exact; any other
    /// padding is refused").
    #[error(
        "{} padding bits follow the payload; a chunked card pads to a whole byte, here {} bits, so no release writes it",
        grp(*bits),
        grp(*want)
    )]
    ChunkedPadding {
        /// The zero bits after P.
        bits: usize,
        /// The layout's padding for this card.
        want: usize,
    },

    /// A card whose content needs more than 64 chunks (a writer refusal: the
    /// count field is 6 bits).
    #[error(
        "the card's content is {} bytes, which needs {} chunks; a chunked card has at most 64",
        grp(*bytes),
        grp(*needed)
    )]
    ChunkCountOverMax {
        /// The content's length in bytes.
        bytes: usize,
        /// The chunks it needs.
        needed: usize,
    },

    /// A chunk count asked of the writer that it cannot use.
    #[error(
        "a card of {} bytes cannot be written in {} chunks: every chunk carries 1 to 45 bytes, and there are 2 to 64 chunks",
        grp(*bytes),
        grp(*count)
    )]
    ChunkCountUnusable {
        /// The content's length in bytes.
        bytes: usize,
        /// The count asked for.
        count: usize,
    },

    /// A chunk header asked of [`crate::chunked::ChunkHeader::write`] with
    /// a count outside 2 … 64.
    #[error("a chunk header's count must be 2 to 64, not {0}")]
    ChunkCountRange(u8),

    /// The content of a chunk set has its own chunk flag set: the strings
    /// carry a chunk and not a card (md1's sentence for the same fault).
    #[error("malformed header: a chunk where a card header belongs")]
    ChunkAsContent,

    /// One string given as a card that does not decode as one, but reads as
    /// a chunk of a chunked card (errata E25, M8 review m2).
    #[error(
        "this string is chunk {index} of a {count}-chunk card (chunks are numbered from 0), not a card on its own: {}; give all {count} chunks together",
        lone_missing(*.index, *.count)
    )]
    LoneChunk {
        /// The chunk's index.
        index: u8,
        /// Its set's count.
        count: u8,
    },

    /// Strings given as one chunked card that are not a chunk set, but each
    /// decode as a single-string card on its own (errata E25, M8 review m2).
    #[error(
        "these {n} strings are {n} separate single-string cards, not one chunk set: give one card per run (`export` takes the others with `--card`)",
        n = grp(*.0)
    )]
    SeparateCards(usize),

    /// A single-string card among a chunk set's strings (errata E51
    /// "fix-list Minors and Nits", journey J7 F4): its chunk flag is clear,
    /// so it is named rather than refused as a chunk header.
    #[error(
        "string {}{} is a single-string card, not a chunk of a chunk set: \
         read it on its own, and give the chunk set without it",
        .0,
        from_zero_note(*.0)
    )]
    NotAChunk(usize),

    /// Arguments after an `mr1` string that do not begin `mr1`: the groups
    /// of one string the shell split at its spaces (errata E51 "fix-list
    /// Minors and Nits", journey J7 F15).
    #[error(
        "the arguments after `mr1` look like the groups of one mr1 string that the shell split \
         at its spaces: quote the whole string ('mr1… … …') or give it without spaces"
    )]
    GroupsSplit,

    /// A chunked card asked of an entry point that reads symbols or a bare
    /// payload run: its content is bits, with the padding fixed by where P
    /// starts (errata E25, M8 review n4).
    #[error(
        "a chunked card is decoded from its chunk set's content bits (chunked::decode_chunks, or card::decode_card_bits), not from symbols or a bare payload run"
    )]
    ChunkedFormNeedsBits,

    // ---- Guardrails and the member row check (spec §4, §5, §5a, §6, §7;
    // plan M9) ----
    /// A guardrail refused, and its override flag was not given (spec §6:
    /// "Every refusal below names its override flag and prints why it
    /// exists"). The text is the verdict's lines, then why the guardrail
    /// exists, then "override: \<flag\>".
    #[error("{text}")]
    Guardrail {
        /// The guardrail's name.
        guard: &'static str,
        /// Its override flag.
        flag: &'static str,
        /// The whole refusal text.
        text: String,
    },

    /// A range test would walk more epochs than [`crate::guard::MAX_GUARD_EPOCHS`]
    /// for one row (a bound on work; errata E26).
    #[error(
        "slot {slot}: the guardrails would test {} epochs, more than this release walks for one row (at most {}); use a delta at least {} times the one given (slot 0 is not range-walked)",
        grp(*epochs),
        grp(crate::guard::MAX_GUARD_EPOCHS),
        range_factor(*epochs)
    )]
    GuardRangeTooLarge {
        /// The slot.
        slot: usize,
        /// The epochs it would walk.
        epochs: u64,
    },

    /// The member row check refused a member (spec §5a "Rows must yield
    /// valid members (P)").
    #[error("slot {slot}, epoch {epoch}: the member is not valid miniscript policy: {reason}")]
    RowCheck {
        /// The slot.
        slot: usize,
        /// The epoch.
        epoch: u64,
        /// What the check found.
        reason: String,
    },

    /// The member row check refused a member whose script is over the size
    /// limit (spec §5a "Rows must yield valid members (P)": "the row
    /// check's, for a script over the size limit, is \"its P2WSH script is
    /// over 3,600 bytes, which is not standard\", never \"not
    /// well-typed\""; spec PR 44, review r171 M-4). The size grows with the
    /// epoch, so recovery skips the slot's members from the first epoch
    /// over it ([`crate::guard::row_check_skip`]).
    #[error(
        "slot {slot}, epoch {epoch}: its P2WSH script is over 3,600 bytes, which is not standard"
    )]
    RowScriptSize {
        /// The slot.
        slot: usize,
        /// The epoch.
        epoch: u64,
    },

    /// The member row check refused a member whose bare `sh()` body is over
    /// the 520-byte limit a spend may push (`MAX_SCRIPT_ELEMENT_SIZE`,
    /// consensus; rust-miniscript's `MaxRedeemScriptSizeExceeded`): spec §5a
    /// "That size's cause is \"its P2SH script is over 520 bytes, the most
    /// a spend may push\", never \"not well-typed\"" (spec PR 48 (2),
    /// review r188 M-2). As for [`Error::RowScriptSize`], the size grows
    /// with the epoch, so recovery skips the slot's members from the first
    /// epoch over it.
    #[error(
        "slot {slot}, epoch {epoch}: its P2SH script is over 520 bytes, the most a spend may push"
    )]
    RowScriptSizeP2sh {
        /// The slot.
        slot: usize,
        /// The epoch.
        epoch: u64,
    },

    /// The written form of member (e, s) (spec §5a "Cheapest form of an
    /// added lock") fails to type-check or is not sane where its checked
    /// form passes: an implementation error (r147 I-2, r148 M-4, r149 N-2),
    /// never a refusal of the row at `create` and never a fallback to the
    /// checked form. The text is the spec's (*default* wording, spec PR 40
    /// (3)); `main` prints it after "mr: ", and `member` and `address` exit
    /// 1 with it; a recovery verb skips the member and prints the same line
    /// with "note: " in place of "mr: " ([`crate::guard::written_form_notes`]).
    /// The check run once per slot, with every lock at its kind's minimum
    /// (types and sanity, the script limits aside, do not depend on lock
    /// values, spec PR 41 (2)), fails as [`Error::WrittenFormInvalidSlot`],
    /// which [`crate::eval::Evaluator::member`] turns into this error for
    /// the member asked for; the row check, run per member at its epoch's
    /// values (script limits included), fails as this error directly.
    /// rust-miniscript's reason is kept for `Debug` and tests and not
    /// printed.
    #[error(
        "internal error (a bug): the written form of the member at epoch {epoch}, slot {slot} fails its type or sanity check; please report it"
    )]
    WrittenFormInvalid {
        /// The epoch.
        epoch: u64,
        /// The slot.
        slot: usize,
        /// What the check found.
        reason: String,
    },

    /// The written form of every valid member of slot s fails its type or
    /// sanity check, found by the check run once per slot (spec §5a
    /// "Cheapest form of an added lock", spec PR 41 (1)): "mr: internal error
    /// (a bug): the written form of every valid member of slot `<s>` fails
    /// its type or sanity check; please report it". `create` and `upgrade` exit
    /// 1 with it; recovery notes it, "note: " in place of "mr: ", and skips
    /// the slot; [`crate::eval::Evaluator::member`] names the member asked
    /// for ([`Error::WrittenFormInvalid`]). rust-miniscript's reason is kept
    /// for `Debug` and tests and not printed.
    #[error(
        "internal error (a bug): the written form of every valid member of slot {slot} fails its type or sanity check; please report it"
    )]
    WrittenFormInvalidSlot {
        /// The slot.
        slot: usize,
        /// What the check found.
        reason: String,
    },

    /// A row creates same-type timelock mixing on a path (spec §4: "A row can
    /// create such a mix … `create` refuses that row").
    #[error(
        "slot {slot}, epoch {epoch}: the row creates timelock mixing on a path (a height and a time after(), or a block and a time older(); BIP 379)"
    )]
    RowCreatesMix {
        /// The slot.
        slot: usize,
        /// The epoch.
        epoch: u64,
    },

    /// A row that produces the same script as slot 0 or another row at every
    /// epoch (spec §5a: "since the heir would scan it for nothing").
    #[error(
        "slot {slot} produces the same script as slot {same_as} at every epoch, so the heir would scan it for nothing: drop the row, or change it so that it differs from slot {same_as} (`--slots`)"
    )]
    DuplicateRow {
        /// The slot.
        slot: usize,
        /// The slot it duplicates.
        same_as: usize,
    },

    /// A slot whose last valid epoch is below the first receivable epoch
    /// (spec §5: "since nothing could be handed out from it").
    #[error(
        "slot {slot}: its last valid epoch {last} is below the first receivable epoch {first}, so nothing could be handed out from it"
    )]
    SlotEndsBeforeReceivable {
        /// The slot.
        slot: usize,
        /// Its last valid epoch.
        last: u64,
        /// The first receivable epoch.
        first: u64,
    },

    /// No existing epoch is receivable at the tip (every deadline is past or
    /// within the lead).
    #[error(
        "no epoch of this set is receivable at this tip: every deadline is past or within --min-lead"
    )]
    NoReceivableEpoch,

    /// A member with more spending paths than [`crate::paths::MAX_PATHS`].
    #[error(
        "the member has more than {n} spending paths; this release bounds path enumeration at {n} as a work limit, not a rule of the format (errata E26): write a k-of-n of single keys as `multi(k, …)`, which is one spending path, not one per set of k keys",
        n = grp(*.0)
    )]
    TooManyPaths(usize),

    /// A tip below the anchor's height (spec §7: "refuse a tip whose height is
    /// below the anchor's", with no override).
    #[error(
        "tip height {} is below this release's anchor height {}, which is impossible for a current tip",
        grp(*height),
        grp(*anchor_height)
    )]
    TipBelowAnchor {
        /// The tip's height.
        height: i64,
        /// The anchor's height.
        anchor_height: i64,
    },

    /// A tip height at or past 500,000,000, Bitcoin Core's
    /// `LOCKTIME_THRESHOLD`, from which an nLockTime is a unix time (BIP 65,
    /// BIP 113): no block height (errata E51 item 8).
    #[error(
        "tip height {} is not a block height: a block height is below 500,000,000, and a value \
         from 500,000,000 on is a unix time; did you swap `--height` and `--time`? give the \
         tip's block height as `--height` and its median time past as `--time`",
        grp(*height)
    )]
    TipNotAHeight {
        /// The height as given.
        height: i64,
    },

    /// A tip time before the network's genesis block: no tip's median time
    /// past (errata E51 item 8).
    #[error(
        "tip time {} ({}) is before this network's genesis block ({}, time {}): did you swap \
         `--height` and `--time`? give the tip's median time past, unix seconds, as `--time`",
        grp(*time),
        crate::tip::format_date(*time),
        crate::tip::format_date(*genesis),
        grp(*genesis)
    )]
    TipBeforeGenesis {
        /// The time as given.
        time: i64,
        /// The network's genesis block time.
        genesis: i64,
    },

    /// The spending-cost self-check failed (spec §7: "a mismatch is a bug,
    /// never printed as a figure").
    #[error(
        "spending cost self-check: the largest path weighs {} WU, max_weight_to_satisfy gives {} WU",
        grp(*largest),
        grp(*max_weight)
    )]
    CostSelfCheck {
        /// The largest path's weight.
        largest: u64,
        /// rust-miniscript's figure.
        max_weight: u64,
    },

    /// A tip plus the lead overflows (review m2): a tip no chain reaches,
    /// refused rather than wrapped.
    #[error(
        "the {kind} tip {} plus the lead {} overflows; no chain reaches such a tip",
        grp(*tip),
        grp(*lead)
    )]
    TipLeadOverflow {
        /// `height` or `time`.
        kind: &'static str,
        /// The tip's height or time.
        tip: i64,
        /// The lead in blocks or seconds.
        lead: i64,
    },

    /// A guardrail's exact comparison overflowed: a tip or lock far outside
    /// any chain (errata E28).
    #[error("a guardrail comparison overflowed: the tip or a lock is outside any chain's range")]
    GuardArithmetic,

    /// The spending-cost planner could not cost a member.
    #[error("spending cost: {0}")]
    CostPlan(String),

    /// A path the planner cannot satisfy without malleability: a standard
    /// signer could not sign it either (errata E28, review r3 m1).
    #[error(
        "the {path} path has no non-malleable satisfaction: a standard signer could not sign it either, so this release cannot cost it (errata E28)"
    )]
    CostUnsignable {
        /// The path, named by its keys and locks.
        path: String,
    },

    /// `create` minting a payload md-codec's admitting encoder refuses, or
    /// whose admitted bytes differ from the unadmitted ones the card carries
    /// (spec §3: "`create` still mints through the admitting encoder, whose
    /// bytes are the same"; FOLLOWUPS `mr-m13a-create-mints-admitting`).
    #[error("md-codec's mint policy refuses this card's payload: {0}")]
    MintRefused(String),

    /// A card whose content exceeds the chunked capacity, 64 chunks × 45
    /// bytes (spec §7 `create`: the refusal prints the header bytes, the
    /// payload bytes P, the bound and the lever).
    #[error(
        "this card's content is {} bytes (header and pad {} bytes, payload P {} bytes), {} bytes over the chunked capacity of 64 × 45 = 2,880 bytes: shrink the slot table (fewer rows or the `classic` preset){}",
        grp(*content_bytes),
        grp(*header_bytes),
        grp(*payload_bytes),
        grp(content_bytes.saturating_sub(2880)),
        if *fingerprints { ", or leave out the Fingerprints TLV (4 bytes a seat) with `--no-fingerprints`" } else { "" }
    )]
    CardOverCapacity {
        /// The content's length in bytes.
        content_bytes: usize,
        /// The content less the payload's whole bytes: the header's field
        /// bits and the pad, so that the two parts sum to the content
        /// (errata E51 "fix-list Minors and Nits", journey J2 F13).
        header_bytes: usize,
        /// The payload P's bits, as whole bytes (rounded up).
        payload_bytes: usize,
        /// Whether the card is to carry a Fingerprints TLV (the lever
        /// `--no-fingerprints` is then named).
        fingerprints: bool,
    },

    /// `upgrade` of an md1 card whose origin is unspecified ("supply on
    /// restore", md-codec's `MissingExplicitOrigin`; spec §7 `upgrade`: "it
    /// refuses an md1 card whose origin is unspecified").
    #[error(
        "the md1 card leaves @{0}'s origin path unspecified (\"supply on restore\"): `upgrade` works only when it is unambiguous; the fix is a new md1 card or `create` on a new account, never a guess (§7)"
    )]
    Md1OriginUnspecified(u8),

    /// `upgrade` given something md-codec's strict decoder does not read as
    /// an md1 card (its quoted parts left out, errata E47).
    #[error("not an md1 card `upgrade` can read: {0}")]
    Md1Unreadable(String),

    /// An md1 card `upgrade` is given whose strings say one version and whose
    /// content says another (the version rule; md-codec's own text).
    #[error(
        "not an md1 card `upgrade` can read: {}",
        md_codec::Error::VersionDisagrees { outer: *.outer, inner: *.inner }
    )]
    Md1VersionDisagrees {
        /// The version in the string headers.
        outer: u8,
        /// The version in the content.
        inner: u8,
    },

    /// `upgrade` of an md1 card whose paths are the Refugium path convention
    /// written out for another network's coin type (spec §3: "`upgrade`
    /// names both causes when it refuses such a card").
    #[error(
        "the md1 card's origin paths are the Refugium path convention written out with coin type {coin}', not {network}'s: with the path-convention flag clear the card would be that convention written out (§3), and with the flag set its rebuilt paths would use {network}'s coin type and member (0, 0) would not be this md1's wallet; the fix is a new md1 card or `create` on a new account"
    )]
    Md1ConventionOtherNetwork {
        /// The coin type the md1's paths use.
        coin: u32,
        /// The run's network.
        network: String,
    },

    /// `upgrade` of a mixed md1: its Fingerprints TLV declares fingerprints
    /// for some seats only (spec §5c *Fingerprints on every card*, §7
    /// `upgrade`'s order of admission; spec PR 67 (10), ruled "Refuse mixed
    /// md1"): the seats it leaves out, the reason, the seats it declares one
    /// for, as data, and the seat-key pointer (spec fold "Seat advice
    /// simplified", ruled "Simplify first", review r277 I-1).
    #[error(
        "the md1's Fingerprints TLV declares no fingerprint for {}: `upgrade` keeps an md1's fingerprints, so it takes an md1 that declares one for every seat or one without the TLV ({}): {}",
        seats_list(.seats),
        declared_list(.declared),
        SEAT_KEY_POINTER
    )]
    Md1FingerprintsMixed {
        /// The stored seats the TLV leaves out.
        seats: Vec<u8>,
        /// The stored seats it declares a fingerprint for.
        declared: Vec<u8>,
    },

    /// `upgrade` of an md1 card with an unkeyed seat and no seating witness
    /// (spec §4, §7 `upgrade`: "that is keyless and comes with no seating
    /// witness").
    #[error(
        "the md1 card carries no xpub for seats {0}: `upgrade` needs a witness of the funded seating, `--witness-md1 KEYED_MD1`, `--witness-descriptor DESCRIPTOR` or `--funded-address ADDRESS --index I`, since the same template and policy id at (0, 0) prove nothing about seating (§4)"
    )]
    UpgradeNoWitness(String),

    /// `upgrade`: member (0, 0) of the new card does not decode to the md1
    /// card's descriptor (spec §7 `upgrade`).
    #[error(
        "member (0, 0) of the new card does not decode to the md1 card's descriptor: {0} differs; `upgrade` works only when it is unambiguous, and the fix is a new md1 card or `create` on a new account, never a guess (§7)"
    )]
    Upgrade00Mismatch(String),

    /// A seating witness `upgrade` cannot read (never echoed, errata E47).
    #[error(
        "{0} is not a witness `upgrade` can read (not echoed): give the wallet's descriptor, a keyed md1 card of it, or a funded address with its index"
    )]
    UpgradeWitnessUnreadable(String),

    /// A `--witness-descriptor` whose `#checksum` does not match its
    /// descriptor (never echoed, errata E47; errata E53 batch N3, journey
    /// J5 N-2).
    #[error(
        "`--witness-descriptor`: the descriptor's `#checksum` does not match the descriptor (not echoed): a character of one of them is mistyped; copy both again, or drop the `#` and the checksum after it"
    )]
    UpgradeWitnessChecksum,

    /// A seating witness that is not member (0, 0) under the rule's seating
    /// (spec §7 `upgrade`: "the refusal prints the witnessed seating beside
    /// the rule's"), with the remedy its shape gives (errata E51 item 16):
    /// a flag to fix where a typo fits the witness, else the spec's "new
    /// md1 card or `create` on a new account" ([`crate::upgrade::check_witness`]).
    #[error(
        "the witness ({witness}) is not member (0, 0) under the heir's seating rule: witnessed seating {witnessed}; the rule's seating {rule}; {fix}"
    )]
    UpgradeWitnessMismatch {
        /// The witness, by its flag.
        witness: String,
        /// The seating that fits the witness, or "no seating of the given
        /// keys".
        witnessed: String,
        /// The rule's seating.
        rule: String,
        /// The remedy.
        fix: String,
    },

    /// A seating witness that gives another master fingerprint than the new
    /// card would declare, for the same key (errata E121;
    /// [`crate::upgrade::check_witness_fingerprints`]). `mr` cannot tell
    /// which of the two is wrong.
    #[error(
        "the witness ({witness}) gives another master fingerprint than this card would declare, for the same key: {seats}. One of the two is wrong, and a signer finds its key by this fingerprint. If the witness's is wrong, {fix}. If the card's may be wrong, {pointer}",
        pointer = SEAT_KEY_POINTER
    )]
    UpgradeWitnessFingerprint {
        /// The witness, by its flag.
        witness: String,
        /// Each such seat with both fingerprints, joined by "; ".
        seats: String,
        /// What to do when the witness is the wrong one.
        fix: &'static str,
    },

    /// `upgrade`, `create`: a seat's fingerprint is its own xpub's, although its
    /// path is below the master key (errata E135, E150;
    /// [`crate::upgrade::check_card_fingerprints`]).
    #[error(
        "seat @{seat}: this card would declare master fingerprint {fingerprint}, but that is the fingerprint of the seat's own xpub, which is not the master key: its path is {path}. A signer finds its key by the master fingerprint; {pointer}",
        pointer = SEAT_KEY_POINTER
    )]
    UpgradeFingerprintOfXpub {
        /// The stored seat.
        seat: u8,
        /// The fingerprint.
        fingerprint: String,
        /// The seat's origin path, written with its `m/`.
        path: String,
    },

    /// `upgrade`: two seats at one origin path with one master fingerprint
    /// and two keys, which no seed gives (errata E135;
    /// [`crate::upgrade::check_card_fingerprints`]).
    #[error(
        "seats @{a} and @{b}: this card would declare master fingerprint {fingerprint} for both, at one path, {path}, but their keys differ, and one seed has one key at one path: the fingerprint is wrong for at least one of them; {pointer}",
        pointer = SEAT_KEY_POINTER
    )]
    UpgradeOneFingerprintTwoKeys {
        /// The lower stored seat.
        a: u8,
        /// The other.
        b: u8,
        /// The fingerprint.
        fingerprint: String,
        /// The origin path, written with its `m/`.
        path: String,
    },

    /// `export`: one scan or import object whose call alone is longer than
    /// [`crate::export::MAX_CALL_JSON_BYTES`], Core's request cap less room
    /// for the request (errata E51 item 4, review r1-N-1). With at most 32
    /// seats an object is about 4.5 kB, so no card reaches it; the refusal
    /// keeps the bound an invariant.
    #[error(
        "one scan object makes a call of {} bytes, more than the {} one Bitcoin Core request may carry (32 MiB, `MAX_SIZE`, less room for the request around it): `export` does not print a call that cannot run",
        grp(*bytes),
        grp(crate::export::MAX_CALL_JSON_BYTES)
    )]
    CallObjectTooLarge {
        /// The call's bytes.
        bytes: usize,
    },

    /// `export`: a call's JSON holds a `'`, a `\` or a line break, which the
    /// printed call (`printf '%s\n' '<json>' | bitcoin-cli …`, errata E51
    /// item 4, review r3-I-1) cannot carry in every shell: inside single
    /// quotes fish reads `\'` and `\\` as escapes, and a line break would
    /// make two stdin lines. The objects `export` builds hold none (hardened
    /// steps are written `h`); the refusal keeps that an invariant.
    #[error(
        "a call's JSON holds a `'`, a `\\` or a line break, which the printed call `printf '%s\\n' '<json>' | bitcoin-cli …` cannot carry in every shell (inside single quotes fish reads `\\'` and `\\\\` as escapes): `export` does not print a call that cannot run"
    )]
    CallNotShellSafe,

    /// T13 (spec §7 `create`, among the shape checks; spec §3 *Shapes*: "The
    /// hot seat is in exactly one shape").
    #[error("seat @{seat} is the hot seat and appears in shapes {j} and {k}")]
    HotSeatTwoShapes {
        /// The hot seat (card seat).
        seat: u8,
        /// The first shape that uses it.
        j: usize,
        /// The second.
        k: usize,
    },

    /// A shape past the card's last (spec §3 *Shapes*, T14's head: "this
    /// card has \<K> shapes: give `--shape` 0 … \<K−1>"; the display ids and
    /// seats it lists are the verbs', FI-4).
    #[error("this card has {shapes} shapes: give `--shape` 0 … {}", shapes.saturating_sub(1))]
    ShapeIndex {
        /// The shape asked for.
        k: usize,
        /// K.
        shapes: usize,
    },

    /// Canonical rule 2 (spec §3 *Shapes*): the shape-table flag on a card
    /// with one shape and no room (K = 1, S_total = S_0).
    #[error(
        "malformed: the shape table is written on a card with one shape and no room (non-canonical)"
    )]
    ShapeTableNotCanonical,

    /// Canonical rule 2: S_total below the sum of the shapes' slot counts.
    #[error("malformed: S_total is {}, below the shapes' {} slots", grp(*total), grp(*sum))]
    SlotTotalBelowShapes {
        /// S_total as written.
        total: u32,
        /// Σ S_k.
        sum: u32,
    },

    /// Canonical rule 2: the shape-table flag with the path-convention
    /// flag clear (spec §3: "Shapes need the path convention").
    #[error("malformed: the shape table is written on a card without the path convention")]
    ShapeTableWithoutConvention,

    /// More shapes than a card carries, or S_total above 256 (spec §3
    /// *Shapes*: "K shapes (1 … 8)", "S_total ≤ 256").
    #[error(
        "a card carries 1 to 8 shapes and at most 256 slots in all; this one has {} shapes and {} slots",
        grp(*shapes),
        grp(*slots)
    )]
    ShapeCapacity {
        /// K.
        shapes: usize,
        /// S_total.
        slots: u32,
    },

    /// Canonical rule 4: two equal mapping entries in a shape k ≥ 1.
    #[error("malformed: shape {shape} maps two of its seats to card seat @{seat}")]
    ShapeMappingRepeat {
        /// The shape.
        shape: usize,
        /// The card seat mapped twice.
        seat: u8,
    },

    /// Canonical rule 4: n_k is not P_k's md1 n.
    #[error("malformed: shape {shape} declares {written} seats, but its payload has {n} keys")]
    ShapeSeatCount {
        /// The shape.
        shape: usize,
        /// n_k as written.
        written: u8,
        /// P_k's md1 n.
        n: u8,
    },

    /// Canonical rule 4: a `sortedmulti` / `sortedmulti_a` node of a shape
    /// k ≥ 1 whose keys' card seats are not strictly ascending.
    #[error("malformed: shape {shape}'s sortedmulti keys are not in ascending card-seat order")]
    SortedSeatsOrder {
        /// The shape.
        shape: usize,
    },

    /// Canonical rule 5: a card seat in 0 … m − 1 that no shape uses.
    #[error("malformed: card seat @{0} is used by no shape")]
    CardSeatUnused(u8),

    /// Canonical rule 5: a card seat ≥ m in a shape.
    #[error("malformed: shape {shape} uses card seat @{seat}, but the card has {} seats", grp(*m))]
    CardSeatOutOfRange {
        /// The shape.
        shape: usize,
        /// The card seat.
        seat: u8,
        /// m.
        m: usize,
    },

    /// Under the seat-letter flag on a card of several shapes, m (1 + the
    /// highest card seat any shape maps) above 16 (spec §3 *Shapes*).
    #[error(
        "the seat-letter flag is refused on a card whose shapes use {} seats: no letter exists for seat 16 or above (spec §3)",
        grp(*.0)
    )]
    SeatLetterFlagTooManyCardSeats(usize),

    /// Canonical rule 6: total_bits_k is not P_k's canonical length.
    #[error(
        "malformed: shape {shape}'s payload length is written as {} bits, but its canonical length is {}",
        grp(*written),
        grp(*canonical)
    )]
    ShapeLength {
        /// The shape.
        shape: usize,
        /// total_bits_k as written.
        written: usize,
        /// P_k's canonical length.
        canonical: usize,
    },

    /// Canonical rule 8: the hot seat in more than one shape.
    #[error(
        "malformed: the hot seat @{seat} is in shapes {a} and {b}; it may be in one shape only"
    )]
    HotSeatInShapes {
        /// The hot seat (card seat).
        seat: u8,
        /// The first shape that uses it.
        a: usize,
        /// Another.
        b: usize,
    },

    /// Canonical rule 9: a tap-tree branch of a shape k ≥ 1 out of card-seat
    /// order.
    #[error(
        "malformed: shape {shape} has a tap-tree branch whose first subtree does not hold the lower card seat"
    )]
    TapBranchOrder {
        /// The shape.
        shape: usize,
    },

    /// Canonical rule 10: two shapes with equal B_k.
    #[error("malformed: shapes {a} and {b} are equal")]
    EqualShapes {
        /// The first shape.
        a: usize,
        /// The second.
        b: usize,
    },

    /// Canonical rule 11, **text 30** (spec §3 *Shapes*): a card seat's TLV
    /// entry present in one shape that uses the seat and absent in another.
    #[error("malformed: seat @{seat}'s {kind} entry is in shape {j} but not in shape {k}")]
    TlvEntryShapes {
        /// The card seat.
        seat: u8,
        /// `Fingerprints` or `Pubkeys`.
        kind: &'static str,
        /// The shape with the entry.
        j: usize,
        /// The shape without it.
        k: usize,
    },

    /// Canonical rule 11, text 30's second form: the entries differ.
    #[error("malformed: seat @{seat}'s {kind} entry differs between shapes {j} and {k}")]
    TlvEntryDiffers {
        /// The card seat.
        seat: u8,
        /// `Fingerprints` or `Pubkeys`.
        kind: &'static str,
        /// One shape.
        j: usize,
        /// The other.
        k: usize,
    },

    /// **T3g** (spec §5c *Root mode*, *Walk 2b*): no index of the window
    /// `BASE(coin) … BASE(coin) + 4095` gives the letter.
    #[error("root {root}'s grown window passes index {last} without letter {letter}")]
    GrownWindowExhausted {
        /// The root's position (`create`'s command-line position; 1 for
        /// `mr root` and `mr child`).
        root: usize,
        /// The window's last index, `BASE(coin) + 4095`.
        last: u32,
        /// The letter not found.
        letter: char,
    },

    /// **G18** (spec §5c *Root mode*, *Walk 2b*; codec only: `Network`
    /// gives coin 0 or 1, so no verb meets it): walk 2b on a coin above 1.
    #[error(
        "coin {0} has no grown window: mr grows seeds for coin 0 (mainnet) and coin 1 (signet, testnet, regtest) only"
    )]
    GrownCoin(u32),

    /// A root's source input that is a test pattern (spec §5c *Root mode*,
    /// the sources): a tail whose 237 bits are all equal, dice rolls all one
    /// digit, or 22 equal draws.
    #[error("every source gives mixed bits: this input is a test pattern or a mistake")]
    RootDrawsNotMixed,

    /// A root made from a published test vector's draws (spec §5c *Root
    /// mode*: its tail or raw input is in
    /// [`crate::bip85::PUBLISHED_TEST_TAILS`]), whatever its mask.
    #[error(
        "root {0} is made from a published test vector's draws: its words are guessable from the spec; make a new root from new draws"
    )]
    RootPublished(usize),

    /// The **root-form refusal** (spec §5c *Root mode*, the root plate's
    /// form): a root given as neither 24 English words nor one `0x00` ms1
    /// string of 32 bytes.
    #[error(
        "root {0} is not a 24-word English root (words, or its ms1 string): `mr` takes English roots only"
    )]
    RootForm(usize),

    /// A root's ms1 string refused as `--seeds` refuses an ms1 plate
    /// (spec §5c: "read as `--seeds` reads an ms1 plate, codex32 checksum
    /// checked"), with [`Error::SeedMs1`]'s reason.
    #[error("root {root}: {reason}")]
    RootMs1 {
        /// The root's position.
        root: usize,
        /// Why, as for a seed's ms1 plate.
        reason: String,
    },

    /// `mr root --from coins` given another number of flips than 237 (spec
    /// §7 `mr root`).
    #[error("coins: give exactly 237 flips (H/T), you gave {}", grp(*.0))]
    RootCoinsCount(usize),

    /// `mr root --from coins`: a flip that is not H or T (or 1 or 0),
    /// named by its position only.
    #[error("coins: flip {} is not H or T (or 1 or 0)", grp(*.0))]
    RootCoinsCharacter(usize),

    /// `mr root --from dice` given fewer than 92 rolls (spec §7 `mr root`).
    #[error("dice: at least 92 rolls, you gave {}", grp(*.0))]
    RootDiceCount(usize),

    /// `mr root --from dice`: a roll that is not a digit 1 to 6 (spec §7:
    /// "another character refused"), named by its position only.
    #[error("dice: roll {} is not a digit 1 to 6", grp(*.0))]
    RootDiceCharacter(usize),

    /// `mr root --from pills` given another number of draws than 22 (spec
    /// §7 `mr root`).
    #[error("pills: give exactly 22 draws, you gave {}", grp(*.0))]
    RootPillsCount(usize),

    /// **T7** (spec §5c *Root mode*: the root's passphrase is asked twice,
    /// "**T7** on a mismatch, mints nothing"). The spec gives T7 no text;
    /// this one is the build's (FI-3), owed a spec wording.
    #[error("root {0}'s passphrase and its repeat differ")]
    RootPassphraseRepeat(usize),

    /// `mr root --from pills`: a draw not in the BIP-39 English list,
    /// refused by its position only, never echoing what was typed (spec §7
    /// `mr root`).
    #[error("pills: draw {} is not a word of the BIP-39 English list", grp(*.0))]
    RootPillsWord(usize),
}

impl Error {
    /// This refusal's exit-code class (the exit-code spec's §3 tests;
    /// errata E105): one of [`crate::app::exit_codes`]' `NO`, `INVALID`,
    /// `REFUSED` or `INTERNAL`. Every variant is named (spec R13), so a new
    /// one does not compile until it is classed.
    pub fn exit_class(&self) -> u8 {
        use crate::app::exit_codes as X;
        use Error as E;
        match self {
            E::InString { error, .. } => error.exit_class(),
            E::HotOnParentMismatch { .. }
            | E::StubMismatch { .. }
            | E::StubMismatchVerify { .. }
            | E::SeatingRule { .. }
            | E::SeatingRuleZeroFingerprint { .. }
            | E::SeatingRulePlate { .. }
            | E::BindingDiffers { .. }
            | E::BindingNotSatisfying { .. }
            | E::KeyedSeatOtherSeat { .. }
            | E::KeyedSeatMismatch { .. }
            | E::SeatNoFingerprintSeed { .. }
            | E::DeclaredFingerprintMistyped { .. }
            | E::SeedLanguageHint { .. }
            | E::FingerprintOverLetter { .. }
            | E::SeedPlateDisagree { .. }
            | E::RecordDisproves { .. }
            | E::SeedFillsNoSeat { .. }
            | E::SeedNotHotParent { .. }
            | E::NoSeedChecked
            | E::SeedLetterNotSeat { .. }
            | E::SeatLineWrongLetter { .. }
            | E::SeatLineFingerprint { .. }
            | E::SeatLineXpub { .. }
            | E::SeatedXpubMismatch { .. }
            | E::UpgradeWitnessMismatch { .. }
            | E::UpgradeWitnessFingerprint { .. } => X::NO,
            // Parts of one input that disagree are test 6, not a comparison
            // (the exit-code spec's ruling 4, errata E105): at `create` and
            // `upgrade` the template or md1 card, the keys, their bindings
            // and the seeds are the one wallet being minted.
            E::RuleSeatsDifferently { .. }
            | E::Word1Disagrees { .. }
            | E::SeatMapDisagreesSeed { .. }
            | E::FirstHotChildContradicted { .. }
            | E::SeedKeyOtherPath { .. }
            | E::SeedDisprovesMd1Fingerprint { .. }
            | E::UpgradeFingerprintOfXpub { .. }
            | E::UpgradeOneFingerprintTwoKeys { .. }
            | E::Upgrade00Mismatch(..) => X::INVALID,
            E::TlvHandoutNetworkNotGiven { .. }
            | E::SeedLanguageConsent { .. }
            | E::Seed12Word(..)
            | E::Seeds12Word { .. }
            | E::SameSeed { .. }
            | E::HotColdSeed { .. }
            | E::TooManySeatings { .. }
            | E::SeatsUnconfirmed { .. }
            | E::FirstHotChildBesideDisprovedCard { .. }
            | E::ExportSeatsUnconfirmed { .. }
            | E::SeatNoFingerprintKnown(..)
            | E::LetterTypedUnconfirmed { .. }
            | E::LettersTypedUnconfirmed { .. }
            | E::LettersTypedTwoSeats { .. }
            | E::SeatLineNetwork { .. }
            | E::HeirHotPath { .. }
            | E::Guardrail { .. }
            | E::NoReceivableEpoch
            | E::Md1ConventionOtherNetwork { .. } => X::REFUSED,
            E::CorpusStillProvisional(..)
            | E::Manifest(..)
            | E::RowCodecMissing
            | E::WrittenFormInvalid { .. }
            | E::WrittenFormInvalidSlot { .. }
            | E::CostSelfCheck { .. } => X::INTERNAL,
            E::UnknownNetwork(..)
            | E::SeedMs1Preimage(..)
            | E::SeedMs1Share(..)
            | E::SeedMs1SecretShare { .. }
            | E::SeedMs1MasterSeed(..)
            | E::SeedMs1 { .. }
            | E::SeedMs1Unread { .. }
            | E::SeedWordsInvalid(..)
            | E::SeedEmpty(..)
            | E::SeedWordsCommaJoined { .. }
            | E::SeedWordsShellSplit { .. }
            | E::SeedIsKey { .. }
            | E::SeedWordsAmbiguous { .. }
            | E::SeedWordsLetterAmbiguous { .. }
            | E::SeedMergeLetters { .. }
            | E::SeedWordsNotInLanguage { .. }
            | E::SeedLanguageOnMnemPlate { .. }
            | E::SeedLanguageUnknown(..)
            | E::SeedCount(..)
            | E::SeedFlagPosition { .. }
            | E::PassphraseLetter { .. }
            | E::PassphraseLetterFlag { .. }
            | E::PassphraseTwice(..)
            | E::Word1NotInList { .. }
            | E::SeedPlateNotEnglish { .. }
            | E::Bip85(..)
            | E::ReservedChildNoFreeLetter { .. }
            | E::Derivation(..)
            | E::HotSeatTest { .. }
            | E::BundleChildSeatNotHot { .. }
            | E::HotNeedsHotChild
            | E::HotPlaceholderUnknown(..)
            | E::SeatNoLetter(..)
            | E::HotChildNoFreeLetter(..)
            | E::HotChildExhaustedFloor { .. }
            | E::HotChildExhaustedAll { .. }
            | E::HotChildHistoryMissing(..)
            | E::HotChildHistoryDisproved { .. }
            | E::FirstHotChildOtherParent { .. }
            | E::RetireChildNeedsHotChild(..)
            | E::RetireChildSyntax(..)
            | E::CompromisedNeedsHotChild(..)
            | E::CompromisedCardNotGiven(..)
            | E::AcceptDisprovedNeedsFirstHotChild(..)
            | E::AcceptDisprovedCardNotGiven(..)
            | E::AcceptDisprovedCardNotDisproved { .. }
            | E::FlagGivenCardDigest { .. }
            | E::HotOnCardNotGiven(..)
            | E::HotOnNoHotSeat(..)
            | E::HotOnSeatFailsTest { .. }
            | E::HotOnCompromised(..)
            | E::HotOnLetterNotFree { .. }
            | E::HotOnNewerChild { .. }
            | E::HotOnSharesIndex { .. }
            | E::HotOnRetired { .. }
            | E::HotOnRetiredCompromised { .. }
            | E::HotOnSameChildNameToo(..)
            | E::HotOnLetterLengthMismatch { .. }
            | E::HotOnCannotConfirm(..)
            | E::HotOnCannotConfirmUnbound(..)
            | E::HotOnKeptUnconfirmed(..)
            | E::HotOnConflicting { .. }
            | E::HotChildOnSiblingSeat { .. }
            | E::HotChildOnSiblingSeats { .. }
            | E::HotChildSeatUndecided { .. }
            | E::HotChildOnMd1Seat { .. }
            | E::HotChildOnMd1Seats { .. }
            | E::UpgradedMd1SeatsUndecided { .. }
            | E::UpgradedMd1BareSeatsUndecided { .. }
            | E::SeedSiblingHotSeatUndecided { .. }
            | E::SeedIsSiblingHotChild { .. }
            | E::HotChildParentMissing { .. }
            | E::HotParentIsChild { .. }
            | E::HotParentSharedLetter(..)
            | E::ChildOnColdSeat { .. }
            | E::HotLetterOtherSeat { .. }
            | E::HotInternalKey(..)
            | E::KeyInput { .. }
            | E::KeyUnread { .. }
            | E::PlateChecksum { .. }
            | E::PlateCharacter { .. }
            | E::RecordNotAKey { .. }
            | E::RecordSeedFills { .. }
            | E::DuplicatePlateKey { .. }
            | E::BindingRefused { .. }
            | E::SeatZeroFingerprint { .. }
            | E::SeatMissing { .. }
            | E::SeatCandidates { .. }
            | E::SharedLetterNoFingerprints { .. }
            | E::SeatNoFingerprintKnownLetterShared(..)
            | E::LetterTwoSeeds { .. }
            | E::LetterNotComparedNoFingerprints { .. }
            | E::LetterFingerprintDisagree { .. }
            | E::UpgradeSharedLetterNoFingerprints { .. }
            | E::RoleGrammar { .. }
            | E::RoleDuplicate(..)
            | E::HeirCard { .. }
            | E::SeatLinesNone
            | E::SeatLineMalformed { .. }
            | E::SeatLineNoSeed { .. }
            | E::SeatLineNoHotSeed { .. }
            | E::RoleLettersMandatory { .. }
            | E::HelperLetters { .. }
            | E::RoleChildLetter { .. }
            | E::RoleChildLetterAddendum { .. }
            | E::RoleSharedLetterBare { .. }
            | E::ListedLetterUnused { .. }
            | E::ListedFingerprintNoSeat { .. }
            | E::SeatUnlisted(..)
            | E::HotParentUnlisted(..)
            | E::NoCreator
            | E::HeirEverySeat(..)
            | E::HeirSpendsToday { .. }
            | E::SeatCheckNoSeat { .. }
            | E::SeatCheckSharedPrefix { .. }
            | E::SeatCheckFormer { .. }
            | E::HotParentHeir { .. }
            | E::MixedCase
            | E::WrongPrefix
            | E::InvalidCharacter(..)
            | E::TooManySymbols(..)
            | E::TooFewSymbols(..)
            | E::TooManyDataSymbols(..)
            | E::SymbolOutOfRange(..)
            | E::ChecksumInvalid
            | E::Uncorrectable
            | E::NoStrings
            | E::RepeatedPlaceholder { .. }
            | E::HashFragment(..)
            | E::PlaceholderSyntax(..)
            | E::MarkerPosition
            | E::MissingKey(..)
            | E::TemplateShape(..)
            | E::TooManyUnits(..)
            | E::SlotCount(..)
            | E::RowWidth { .. }
            | E::RowSyntax(..)
            | E::OpRefused { .. }
            | E::NoSpendingPath { .. }
            | E::BareShBody { .. }
            | E::BareShTemplate { .. }
            | E::BareShRow { .. }
            | E::DeltaMissing(..)
            | E::NoEpochAxis(..)
            | E::EpochDoesNotExist(..)
            | E::EpochPastEnd { .. }
            | E::SlotOutOfRange { .. }
            | E::OlderBits(..)
            | E::Typing(..)
            | E::Md(..)
            | E::Export(..)
            | E::HotRecord(..)
            | E::HotRecordWordNotInList { .. }
            | E::MemberRender(..)
            | E::LianaMd1OnlyAtOrigin
            | E::NumsNotBip388
            | E::InvalidMember { .. }
            | E::UnspendableKeyPathOnly { .. }
            | E::LockOutOfRange { .. }
            | E::DeltaZero(..)
            | E::DuplicateKey { .. }
            | E::NotRegistrable { .. }
            | E::NotRegistrableFingerprint { .. }
            | E::UnknownVersion(..)
            | E::VersionDisagrees { .. }
            | E::ReservedFlag(..)
            | E::SuccessorAndAddendum
            | E::AddendumWithoutShapeTable
            | E::SuccessorWithoutConvention
            | E::AddendumWithoutConvention
            | E::AddendumWithBundle
            | E::SigmaBaseZero
            | E::AddendumSlotsBeyondTotal { .. }
            | E::AddendumNewSeats { .. }
            | E::AddendumPlateNoStub(..)
            | E::HeaderTruncated(..)
            | E::PurposeNumber(..)
            | E::NonMinimalVarint(..)
            | E::NonZeroPad
            | E::AnchorHeightRange(..)
            | E::AnchorTimeRange(..)
            | E::HorizonTooSmall(..)
            | E::UnitCountField(..)
            | E::UnknownPreset(..)
            | E::OwnWalletSingleSlot
            | E::OwnWalletNoMarks
            | E::WrittenIdentityMap
            | E::BundleKind(..)
            | E::BundleRepeat(..)
            | E::BundleChildLetterIsParent(..)
            | E::BundleSelfReference { .. }
            | E::BundleTwoChildEntries
            | E::BundleOrder(..)
            | E::RoundsWithoutConvention
            | E::RoundsUnsorted(..)
            | E::RoundZero(..)
            | E::RoundOverflow { .. }
            | E::HeaderEncode(..)
            | E::UnusedOpcode(..)
            | E::RowArgument { .. }
            | E::RowsFormSingleSlot
            | E::RowsEqualPreset(..)
            | E::PresetSlotMismatch { .. }
            | E::RowCount { .. }
            | E::AllKeepRow { .. }
            | E::ClassicNoLock
            | E::ClassicNoLockBareSh
            | E::CarriedPathUnderConvention
            | E::OriginOverrideUnderConvention
            | E::UseSiteOverrideTlv
            | E::UnknownTlv(..)
            | E::UseSiteNotStandard(..)
            | E::UnknownMd1Version(..)
            | E::MissingOrigin(..)
            | E::PayloadDecode(..)
            | E::PayloadNotCanonical
            | E::PayloadPadding { .. }
            | E::TotalBitsCap { .. }
            | E::ConventionWrittenOut
            | E::SeatLetterFlagTooManySeats(..)
            | E::SeatCountMismatch { .. }
            | E::UnitCountMismatch { .. }
            | E::RoundsSeatNotBelowN { .. }
            | E::BundleChildTwoSeats(..)
            | E::SameLetterPaths { .. }
            | E::HorizonNoEpochAxis
            | E::AnchorWithoutDelta(..)
            | E::AnchorBesideTemplateAfter(..)
            | E::DeltaWithoutAnchor(..)
            | E::TimelockMixing
            | E::Epoch0Invalid { .. }
            | E::ChunkSetTooSmall
            | E::ChunkTooShort(..)
            | E::ChunkFlagClear
            | E::ChunkIndexOutOfRange { .. }
            | E::ChunkPadding(..)
            | E::ChunkSetIdMismatch { .. }
            | E::ChunkCountMismatch { .. }
            | E::ChunkDuplicate(..)
            | E::ChunkDuplicateMissing { .. }
            | E::ChunkMissing { .. }
            | E::ChunkSizes { .. }
            | E::ChunkSetIdContent { .. }
            | E::ChunkedPadding { .. }
            | E::ChunkCountOverMax { .. }
            | E::ChunkCountUnusable { .. }
            | E::ChunkCountRange(..)
            | E::ChunkAsContent
            | E::LoneChunk { .. }
            | E::SeparateCards(..)
            | E::NotAChunk(..)
            | E::GroupsSplit
            | E::ChunkedFormNeedsBits
            | E::GuardRangeTooLarge { .. }
            | E::RowCheck { .. }
            | E::RowScriptSize { .. }
            | E::RowScriptSizeP2sh { .. }
            | E::RowCreatesMix { .. }
            | E::DuplicateRow { .. }
            | E::SlotEndsBeforeReceivable { .. }
            | E::TooManyPaths(..)
            | E::TipBelowAnchor { .. }
            | E::TipNotAHeight { .. }
            | E::TipBeforeGenesis { .. }
            | E::TipLeadOverflow { .. }
            | E::GuardArithmetic
            | E::CostPlan(..)
            | E::CostUnsignable { .. }
            | E::MintRefused(..)
            | E::CardOverCapacity { .. }
            | E::Md1OriginUnspecified(..)
            | E::Md1Unreadable(..)
            | E::Md1VersionDisagrees { .. }
            | E::Md1FingerprintsMixed { .. }
            | E::UpgradeNoWitness(..)
            | E::UpgradeWitnessUnreadable(..)
            | E::UpgradeWitnessChecksum
            | E::CallObjectTooLarge { .. }
            | E::CallNotShellSafe
            | E::HotSeatTwoShapes { .. }
            | E::ShapeIndex { .. }
            | E::ShapeTableNotCanonical
            | E::SlotTotalBelowShapes { .. }
            | E::ShapeTableWithoutConvention
            | E::ShapeCapacity { .. }
            | E::ShapeMappingRepeat { .. }
            | E::ShapeSeatCount { .. }
            | E::SortedSeatsOrder { .. }
            | E::CardSeatUnused(..)
            | E::CardSeatOutOfRange { .. }
            | E::SeatLetterFlagTooManyCardSeats(..)
            | E::ShapeLength { .. }
            | E::HotSeatInShapes { .. }
            | E::TapBranchOrder { .. }
            | E::EqualShapes { .. }
            | E::TlvEntryShapes { .. }
            | E::TlvEntryDiffers { .. }
            | E::GrownWindowExhausted { .. }
            | E::GrownCoin(..)
            | E::RootDrawsNotMixed
            | E::RootPublished(..)
            | E::RootForm(..)
            | E::RootMs1 { .. }
            | E::RootCoinsCount(..)
            | E::RootCoinsCharacter(..)
            | E::RootDiceCount(..)
            | E::RootDiceCharacter(..)
            | E::RootPillsCount(..)
            | E::RootPassphraseRepeat(..)
            | E::RootPillsWord(..) => X::INVALID,
        }
    }

    /// A root refusal renumbered to root `n` (`create`'s command-line
    /// position); any other error unchanged.
    pub fn for_root(self, n: usize) -> Error {
        match self {
            Error::GrownWindowExhausted { last, letter, .. } => Error::GrownWindowExhausted {
                root: n,
                last,
                letter,
            },
            Error::RootPublished(_) => Error::RootPublished(n),
            Error::RootForm(_) => Error::RootForm(n),
            Error::RootMs1 { reason, .. } => Error::RootMs1 { root: n, reason },
            Error::RootPassphraseRepeat(_) => Error::RootPassphraseRepeat(n),
            e => e,
        }
    }
}

/// How many times larger a delta must be so that `epochs` epochs fit
/// [`crate::guard::MAX_GUARD_EPOCHS`], to two decimals rounded up (errata
/// E54 nits; journeys J1 N-i, J5 N5): the epochs fall as the delta grows.
fn range_factor(epochs: u64) -> String {
    let cap = u128::from(crate::guard::MAX_GUARD_EPOCHS);
    let hundredths = (u128::from(epochs) * 100).div_ceil(cap);
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

/// A printed quantity with comma thousands separators ([`crate::tip::fmt_int`],
/// spec §6 *Thousands separators*); a value beyond `i128` (never a real count)
/// prints as is.
/// The valid slots of a table of `slots` slots, for the out-of-range
/// refusal (errata E52 R2-34).
fn slot_range(slots: usize) -> String {
    match slots {
        0 => "the table has no slot".to_owned(),
        1 => "its only slot is 0".to_owned(),
        n => format!("slots are 0 … {}", grp(n - 1)),
    }
}

fn grp<T: TryInto<i128> + ToString + Copy>(n: T) -> String {
    n.try_into()
        .map_or_else(|_| n.to_string(), crate::tip::fmt_int)
}

/// [`Error::PlateChecksum`]'s cause and next step (errata E52 R2-5, J7 N7):
/// a string within the code's reach is for `mk repair`; one beyond it was
/// mistyped or miscounted, as `mr`'s own [`Error::Uncorrectable`] says.
fn plate_checksum_tail(uncorrectable: bool) -> &'static str {
    if uncorrectable {
        " and cannot be corrected: more than 4 substitutions, or a character left out or added (which `mk repair` does not correct): count its characters and check each against the plate; `mk repair` corrects up to 4 substituted characters"
    } else {
        ": a character was typed or engraved wrong (`mk repair` corrects up to 4 substituted characters and names them); check what you typed against the plate, then type it again, or re-engrave the plate if the plate itself is wrong"
    }
}

/// [`Error::SeedKeyOtherPath`]'s cause and remedy: the key given for the
/// seat, or (`upgrade`, a seat the md1 keys) the md1's key, which `--keys`
/// cannot replace (errata E52, review r1 fold M-1).
fn seed_key_other_path_cause(md1_key: bool, path: &str, seat: u32, derives: Option<u32>) -> String {
    match (md1_key, derives) {
        (true, Some(k)) => format!(
            "it derives seat @{k}'s key, not seat @{seat}'s: the md1's fingerprint for seat @{seat} may be the wrong one; {SEAT_KEY_POINTER}"
        ),
        (true, None) => format!(
            "its key at {path} is not the md1's key for that seat: the md1 was made from a key at another path, or with another passphrase than the seed was given; `upgrade` keeps the md1's keys, so check the seed and its passphrase, and that this md1 is the wallet the seed belongs to"
        ),
        (false, _) => format!(
            "its key at {path} is not the one given for that seat: the key was exported at another path, or with another passphrase; export the key at {path} again and give it with `--keys @{seat}=`"
        ),
    }
}

/// [`Error::SeedFillsNoSeat`]'s cause and remedy: in `verify`, `member` and
/// `address` the seed may be another card's of the same letter (review JF r2
/// m1), and the verb takes no passphrase yet (errata E52 R2-7); in `create`
/// and `upgrade` it is a wrong seed or passphrase, or, beside a seat that
/// nothing gives a letter, that seat's seed without its passphrase (errata
/// E52 R2-6).
fn fills_no_seat_cause(
    seed: usize,
    letter: &char,
    sibling: &bool,
    given: bool,
    seat: Option<u32>,
) -> String {
    if *sibling {
        format!(
            ": a wrong seed, a wrong passphrase, or another card's seed of letter {letter}? drop it or fix it, and verify each card with the seeds of its own seats; {}",
            no_passphrase_note(given, "give its seat's mk1 plate with `--keys`")
        )
    } else if let Some(j) = seat {
        format!(
            ", and seat @{j} has no letter: if seed {seed} is seat @{j}'s seed, its passphrase is missing or wrong (give `--passphrase {seed}=-`); if not, give seat @{j}'s seed in `--seeds`, or `--word1 @{j}=WORD`"
        )
    } else {
        ": a wrong seed or a wrong passphrase? drop it or fix it".to_owned()
    }
}

/// The read verbs' clause on a seed that may carry a passphrase (spec §18
/// item 4), without its lead-in: what to check, and `tail`, what to give
/// instead. `given` is whether the seed was given a passphrase.
fn no_passphrase_note(given: bool, tail: &str) -> String {
    format!(
        "check the seed words and its passphrase ({}), or {tail}",
        if given {
            "a passphrase was given"
        } else {
            "no passphrase was given"
        }
    )
}

/// The stub refusals' words for plates that look like another card's
/// ([`Error::StubMismatch`], [`Error::StubMismatchVerify`]; errata E52
/// R2-17, "Minors M1: review r1 fold" N-1): one text for every verb.
fn foreign_plate_text(foreign: &str) -> String {
    format!("a plate of another card, or minted wrong: {foreign}")
}

/// [`Error::DeclaredFingerprintMistyped`]'s text, and in a recovery verb
/// (`recovery`) its warning (errata E53 R3-2).
pub fn fp_mistyped_text(
    seat: u8,
    who: &str,
    seed_fp: &str,
    declared: &str,
    plate: &str,
    recovery: bool,
) -> String {
    let head = format!(
        "seat @{seat}: {who} derives its key, but its master fingerprint is {seed_fp}, not the {declared} declared for it: the fingerprint was mistyped; signers match keys by master fingerprint, so they would refuse this policy or not sign"
    );
    let remedy = if plate.is_empty() {
        format!(
            "re-mint the card and plates with fingerprint {seed_fp} before any deposit (the seat's key record with [{seed_fp}/…], and `mk encode --origin-fingerprint {seed_fp}`)"
        )
    } else if plate.starts_with("record") {
        format!(
            "give {plate} with master fingerprint {seed_fp}, and mint the seat's mk1 plate with `mk encode --origin-fingerprint {seed_fp}`"
        )
    } else {
        format!("re-mint {plate} with `mk encode --origin-fingerprint {seed_fp}`")
    };
    if recovery {
        format!(
            "{head}: {seed_fp} (the seed's) is used in the descriptors, not {declared}, and the seat is fingerprint-disputed; {remedy}"
        )
    } else {
        format!("{head}: {remedy}")
    }
}

/// The sentence that a lost kit plate is held by the other kits (spec §1a:
/// "a kit holds the ms1 plates of the seeds its `--role` lists, the card,
/// and one mk1 plate for every other seat"; errata E53 batch N1, M-b,
/// M-j). A set made without kits keeps an extra mk1 plate for the seat
/// instead (errata E54 R4-13; journey J7 M-6).
pub fn kit_copy_text(seat: u8) -> String {
    format!(
        "kits that do not hold seat @{seat}'s seed hold its mk1 plate; a set made without kits has an extra mk1 plate for seat @{seat}, stored with another seed's ms1 plate (§1a): ask for a copy (an executor-mode heir's kit holds none: its executor's kit does)"
    )
}

/// What a card of a pre-release build reads as at the purpose number field
/// (errata E55 R5-3; journeys r5 J1 N-4, J2 N1, J4 M1, J7 M-1): the layout
/// had no such field, so the bits there read as another number (0, 1, a
/// non-minimal varint), and the card is not damaged by its engraving.
pub const PRE_RELEASE_REMINT: &str = "a card a pre-release build minted at the provisional purpose number 499' reads this way, so this card is one of those, or is damaged: re-mint it with this release: `mr create` mints a new wallet on this release's paths, so move any funds with the old build first; `mr upgrade` of its (0, 0) md1 keeps that one wallet's own paths and keys, so coins at its (0, 0) addresses stay; move any coins at the card's other members with the old build first";

/// The reason a header varint is refused as non-minimal: "no release writes
/// it" for every field but the purpose number, where a pre-release card
/// reads so (errata E55 R5-3).
fn non_minimal_why(field: &str) -> &'static str {
    if field == crate::header::PURPOSE_FIELD {
        PRE_RELEASE_REMINT
    } else {
        "no release writes it"
    }
}

/// A hot seat's "child \<len\>/\<i\> of seed \<L\>" as its parts.
fn hot_parts(hot: &str) -> Option<(&str, &str, &str)> {
    let (child, parent) = hot
        .strip_prefix("child ")
        .and_then(|r| r.split_once(" of seed "))?;
    let (len, i) = child.split_once('/')?;
    if len.parse::<u32>().is_err() || i.parse::<u32>().is_err() {
        return None;
    }
    Some((len, i, parent))
}

/// The parentage check a given hot parent that does not derive the card's
/// child is sent to (journeys r8 R8-10; review JF8-D r1 I-2, r2 M-1, M-2):
/// the closing checklist's check, which compares the card with the parent's
/// child and refuses a card minted from another child's record ("... mint
/// again and engrave again"). Its records are the hot child's, which a kit
/// holds as the hot device's or derives from the parent's signer, never the
/// mint's transcript alone. One text for `member` and for `verify` and
/// `address` ([`Error::SeedNotHotParent`]).
/// The line's flags are named in words (spec PR 69 (16), FOLLOWUPS
/// `mr-jf8-d-r3-nits` N-2): the quoted command, run as written, lacked
/// `--hot-parent-passphrase` and the history values.
fn hot_parent_check(hot: &str) -> String {
    let (len, i, parent) = hot_parts(hot).unwrap_or(("24", "0", "A"));
    format!(
        "run the parentage check of the creator's closing checklist (its `mr verify` line with `--hot-record {parent}/{len}/{i}`, run with every flag that line prints, `--hot-parent-passphrase` and the history values among them, and with the hot child's records (the hot device's, or child {len}/{i}'s from seed {parent}'s signer; the mint's transcript has them too, where it was kept)): it compares this card with child {len}/{i} of seed {parent}, and a card that fails it is minted again"
    )
}

/// "seat @1", or "seats @0 and @2": the seats a refusal names.
/// The seats a mixed md1 declares, for [`Error::Md1FingerprintsMixed`].
fn declared_list(seats: &[u8]) -> String {
    if seats.is_empty() {
        "it declares one for no seat".to_owned()
    } else {
        format!("it declares one for {}", seats_list(seats))
    }
}

fn seats_list(seats: &[u8]) -> String {
    let named: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
    format!(
        "{} {}",
        if named.len() == 1 { "seat" } else { "seats" },
        crate::seeds::and_list(&named)
    )
}

/// [`hot_parent_check`] for [`Error::SeedNotHotParent`]'s `letter` and
/// `child` (`<words>/<index>`).
fn seed_not_hot_parent_check(letter: char, child: &str) -> String {
    format!(
        "; for a card minted from another child's record, or when the child's words are refused too, {}",
        hot_parent_check(&format!("child {child} of seed {letter}"))
    )
}

/// What a given hot parent that does not derive the card's child is told
/// to do (journeys r8 R8-10; review JF8-D r1 I-2): the child's own words,
/// or the parentage check, for a card minted from the hot child's public
/// record.
fn hot_parent_way(hot: &str) -> String {
    let words = "give the hot child's own words with `--seeds`";
    match hot_parts(hot) {
        Some(_) => format!(
            "{words}; for a card minted from the hot child's public record, or when the child's words are refused too, {}",
            hot_parent_check(hot)
        ),
        None => words.to_owned(),
    }
}

/// The re-derive hint for the hot seat `hot` ("child 24/0 of seed A"):
/// " (a child derived without the parent's passphrase, or with a wrong one,
/// is another seed: re-derive child 24/0 from seed A with its passphrase,
/// if it has one, at m/83696968'/39'/0'/24'/0')", or empty when `hot` does
/// not read so (journeys r7 R7-20).
fn hot_rederive(hot: &str) -> String {
    let Some((len, i, parent)) = hot_parts(hot) else {
        return String::new();
    };
    format!(
        " (a child derived without the parent's passphrase, or with a wrong one, is another seed: re-derive child {len}/{i} from seed {parent} with its passphrase, if it has one, at m/83696968'/39'/0'/{len}'/{i}')"
    )
}

/// Whether `note` is a [`crate::seating::hot_parent_note_text`] note: a given
/// parent whose child is not the hot seat's (journeys r8 R8-10).
pub fn is_hot_parent_note(note: &str) -> bool {
    note.starts_with("seed ") && note.contains(") was given, but its child ")
}

/// Whether `note` is a [`crate::seating::seed_plate_notes`] note: a plate
/// of a seat a seed fills (journeys r7 R7-14).
pub fn is_seed_plate_note(note: &str) -> bool {
    note.starts_with("plate ") && note.contains("'s, which seed ") && note.contains(" fills too: ")
}

/// [`Error::RecordNotAKey`]'s tail: the ready `mk encode` command, or the
/// note on a record at no seat path (journeys r7 R7-12).
fn record_not_a_key_tail(mint: &str) -> String {
    if mint.is_empty() {
        " (`mk encode` mints it from the record)".to_owned()
    } else if mint.starts_with('`') {
        // A plate minted from a record is only filled, so the offer carries
        // `address`'s compare clause (journeys r8 R8-8).
        format!(
            " (`mk encode` mints it from the record, once its seat check matches the seat holder's: a plate minted from a record is only filled, and nothing on this card ties its key to this wallet): {mint}"
        )
    } else {
        format!(": {mint}")
    }
}

/// [`Error::HeaderTruncated`]'s tail: "; " and [`PRE_RELEASE_REMINT`] for
/// the purpose number field, where a pre-release card reads so, nothing for
/// any other field (spec §3 *Purpose number on the card*, journeys round 6
/// fix-list items, item 7).
fn truncated_tail(field: &str) -> String {
    if field == crate::header::PURPOSE_FIELD {
        format!("; {PRE_RELEASE_REMINT}")
    } else {
        String::new()
    }
}

/// The remedy of [`Error::LetterNotComparedNoFingerprints`]: the flag where
/// it decides the TLV (a first card, a room successor, `upgrade`); the seeds
/// or a room successor where the card follows one without the TLV (an
/// addendum, a carry-over; architect xr-nofp-one-letter s1 Q1).
fn no_tlv_letter_remedy(a: u8, b: u8, follows: bool) -> String {
    if follows {
        format!(
            "and an addendum or a carry-over of a card without them writes none: give the seed of seat @{a} and of seat @{b} with `--seeds`, or make a room successor (`--supersedes` with `--room`) without `--no-fingerprints`"
        )
    } else {
        "so drop `--no-fingerprints`".to_owned()
    }
}

/// The next step a seat-key line's seed refusal gives (spec section 18 item
/// 7 (f)): check the seed words and its passphrase, `given` saying whether
/// one was given (item 4's clause).
fn seat_line_check(given: bool) -> String {
    format!(
        "check the seed words and its passphrase ({})",
        if given {
            "a passphrase was given"
        } else {
            "no passphrase was given"
        }
    )
}

/// What [`Error::SeatLineMalformed`] adds to the spec's text: its cause.
fn seat_line_why(why: &str) -> String {
    if why.is_empty() {
        String::new()
    } else {
        format!(": {why}")
    }
}

/// [`Error::SeatLineXpub`]'s text: one line per seed.
fn seat_line_xpub_text(seat: u8, seeds: &[usize], given: &[bool]) -> String {
    seeds
        .iter()
        .zip(given)
        .map(|(n, g)| {
            let check = seat_line_check(*g);
            format!(
                "seat @{seat}: seed {n} derives another xpub: a wrong seed or passphrase ({check}), a line copied wrong, or the card's key at this seat is not seed {n}'s (the card is wrong: deposit nothing to it)"
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// [`Error::SeatMissing`]'s text.
#[allow(clippy::too_many_arguments)]
fn seat_missing_text(
    seat: u8,
    letter: char,
    record: Option<usize>,
    also: &[(u8, char)],
    notes: &[String],
    also_notes: &[String],
    mint: &str,
    hot: &str,
    round_lead: &str,
) -> String {
    // Notes that only name plates of seats a seed fills (journeys r7
    // R7-14) say no plate of this seat was given, not "of this set".
    // A given parent whose child is another seed's leads the refusal in its
    // own words: the seed was given (journeys r8 R8-10).
    let hot_parent = notes.iter().find(|n| is_hot_parent_note(n));
    let notes: Vec<String> = notes
        .iter()
        .filter(|n| !is_hot_parent_note(n))
        .cloned()
        .collect();
    let notes = &notes[..];
    let lead = if let Some(n) = hot_parent {
        n.clone()
    } else if notes.is_empty() {
        "no seed and no plate given".to_owned()
    } else if notes.iter().all(|n| is_seed_plate_note(n)) {
        format!("no seed and no plate of seat @{seat} given")
    } else {
        "no seed and no plate of this set given".to_owned()
    };
    let mut s = format!("{round_lead}seat @{seat}, letter {letter}: {lead}");
    if let Some(k) = record {
        s.push_str(&format!(
            " (record {k} at its path confirms a seat a seed fills, and never supplies its key here)"
        ));
    }
    for n in notes {
        s.push_str(&format!(" ({n})"));
    }
    // The hot seat has no mk1 plate in any kit (spec §5c, §1a): its child's
    // own words, or the parent seed (errata E54 R4-13; journey J3 M3).
    if hot.is_empty() {
        s.push_str(&format!(
            ": give seat @{seat}'s seed with `--seeds` or its mk1 plate with `--keys`; {}",
            kit_copy_text(seat)
        ));
    } else if hot_parent.is_some() {
        // The parent is given, and does not derive the card's child: its
        // own words, or, for a card minted from another child's record,
        // which the child's words fail too, the closing checklist's
        // parentage check, which decides whether the card is minted again
        // (journeys r8 R8-10; review JF8-D r1 I-2: the words alone looped
        // to a hot-seat plate). No "no kit holds an mk1 plate": §5c puts
        // the hot seat's plate in every kit that does not list the parent.
        s.push_str(&format!(
            ": the hot seat is {hot}, which the given parent does not derive: {}{}",
            hot_parent_way(hot),
            hot_rederive(hot)
        ));
    } else {
        // `member` and `address` take no passphrase, so the parent route
        // holds only for a parent without one; and a child derived without
        // the parent's passphrase is another seed (journeys r7 R7-20, the
        // R6-10 sentence `export --child` prints).
        // The plate (spec §4, spec PR 69 (17)): "no kit holds an mk1 plate
        // for it" contradicted §5c's kit rule, which puts the hot seat's
        // mk1 plate in every kit that lists neither its parent nor `hot`.
        let parent = hot_parts(hot).map_or("L", |(_, _, p)| p);
        s.push_str(&format!(
            ": the hot seat is {hot}: give the hot child's own words, or its parent seed (with `--passphrase-stdin N` if it has a passphrase), with `--seeds`, or the hot seat's mk1 plate with `--keys`, which a kit that lists neither seed {parent} nor `hot` holds{}",
            hot_rederive(hot)
        ));
    }
    // The record is unverified: a plate minted from it, with the card's
    // fingerprint, is only filled until its seat check matches the seat
    // holder's, so the comparison comes first (spec §4, journeys r7
    // R7-1(c); whole-round review r1 A M-1).
    if !mint.is_empty() {
        s.push_str(&format!(
            ", or, once its seat check matches the seat holder's (a plate minted from a record is only filled: nothing on this card ties its key to this wallet), mint it from the record: {mint}"
        ));
    }
    s.push_str(&missing_too_text(also, also_notes));
    s
}

/// [`Error::SeatMissing`]'s tail on the other missing seats, " (seats @1
/// (letter B) and @2 (letter C) are missing too; \<note\>; …)", or empty:
/// their earlier-set notes follow, not inside the first seat's sentence
/// (errata E56 "Nits batch B"; journey J1 N-1). Public for the CLI's
/// other-network rewrite of the refusal (review JF6 s55 r1 D M-2).
pub fn missing_too_text(also: &[(u8, char)], also_notes: &[String]) -> String {
    if also.is_empty() {
        return String::new();
    }
    let list: Vec<String> = also
        .iter()
        .map(|(i, l)| format!("@{i} (letter {l})"))
        .collect();
    let (noun, verb) = if also.len() == 1 {
        ("seat", "is")
    } else {
        ("seats", "are")
    };
    let mut s = format!(
        " ({noun} {} {verb} missing too",
        crate::seeds::and_list(&list)
    );
    for n in also_notes {
        s.push_str(&format!("; {n}"));
    }
    s.push(')');
    s
}

/// [`Error::SeedPlateDisagree`]'s text: a wrong plate or record, seed or
/// passphrase; when the seed's, the card's and the plate's master
/// fingerprints are one, the plate's key was exported at another path
/// (errata E53 batch N1, M-c).
#[allow(clippy::too_many_arguments)]
fn seed_plate_disagree_text(
    seat: u8,
    seed: usize,
    kind: &str,
    plate: usize,
    no_passphrase: bool,
    given: bool,
    same_fp: &Option<(String, String)>,
    fp_differs: &Option<Box<(String, String, String)>>,
) -> String {
    if let Some((fp, path)) = same_fp {
        let remedy = if kind == "record" {
            "give it with `--keys`".to_owned()
        } else {
            "mint the plate from it with `mk encode`".to_owned()
        };
        // For a record only, one closing sentence ends with fold H's
        // seat-key pointer (spec §7 `create` *Root mode: day-0 checks*,
        // errata E53 M-c amended).
        let by_hand = if kind == "record" {
            format!(
                ". If you wrote this record's fingerprint in by hand, its signer holds other words or another passphrase than this seed's: {SEAT_KEY_POINTER}"
            )
        } else {
            String::new()
        };
        return format!(
            "seat {seat}: seed {seed} and {kind} {plate} have the same master fingerprint {fp} but give different keys: the {kind}'s key is not the key at seat @{seat}'s path {path} (another path, or another account), and could never sign there: export the key at {path} again and {remedy}{by_hand}"
        );
    }
    let fp = match fp_differs.as_deref() {
        Some((seed_fp, card_fp, plate_fp)) => format!(
            " (seed {seed} has fingerprint {seed_fp}, not the card's {card_fp} for seat @{seat}{})",
            if plate_fp.is_empty() {
                String::new()
            } else {
                format!("; {kind} {plate} carries {plate_fp}")
            }
        ),
        None => String::new(),
    };
    format!(
        "seat {seat}: seed {seed} and {kind} {plate} give different keys: a wrong {kind}, a wrong seed or a wrong passphrase; drop one or fix it{fp}{}",
        if no_passphrase {
            format!(
                "; {}",
                no_passphrase_note(
                    given,
                    &format!("leave seed {seed} out: {kind} {plate} fills the seat")
                )
            )
        } else {
            String::new()
        }
    )
}

/// [`Error::SeatNoFingerprintSeed`]'s tail: the given seed of the seat's
/// letter, with both fingerprints (errata E52 R2-6, journeys J2 N3, J4 N4).
/// In a verb without a passphrase it says where the seat's plate is held
/// and how to mint it (errata E53 batch N1, M-j).
#[allow(clippy::too_many_arguments)]
fn seat_no_fp_seed_tail(
    seat: u8,
    seed: usize,
    seed_fp: &str,
    card_fp: &str,
    no_passphrase: bool,
    given: bool,
    mint: &str,
    language: &str,
) -> String {
    if seed == 0 || card_fp.is_empty() {
        return String::new();
    }
    // One or two hex digits apart is a typo's signature: the card's
    // declared fingerprint may be the wrong one (errata E54 R4-9 (a);
    // journey J4 M1).
    let apart = (seed_fp.len() == card_fp.len())
        .then(|| {
            seed_fp
                .chars()
                .zip(card_fp.chars())
                .filter(|(a, b)| a != b)
                .count()
        })
        .filter(|d| (1..=2).contains(d));
    let typo = match apart {
        Some(d) => format!(
            "; the two are {d} digit{} apart, so the card's fingerprint for seat @{seat} may be mistyped: give seat @{seat}'s mk1 plate beside this seed to tell",
            if d == 1 { "" } else { "s" }
        ),
        None => String::new(),
    };
    let lang = if language.is_empty() {
        String::new()
    } else {
        format!(", or the wrong `--seed-language {seed}=…` (the seed was read as {language})")
    };
    format!(
        "; seed {seed} has this letter but fp {seed_fp}, not the card's {card_fp}: a wrong seed or a wrong passphrase{lang}?{}{typo}",
        if no_passphrase {
            format!(
                " {}",
                no_passphrase_note(
                    given,
                    &format!(
                        "give seat @{seat}'s mk1 plate with `--keys` ({}){}",
                        kit_copy_text(seat),
                        if mint.is_empty() {
                            String::new()
                        } else {
                            // The mint comes from an unverified record: the comparison
                            // first (spec §4, R7-1(c); whole-round review r2 M-1,
                            // as r1 A M-1 for the missing-seat refusal).
                            format!(
                                ", or, once its seat check matches the seat holder's (a plate minted from a record is only filled: nothing on this card ties its key to this wallet), mint it: {mint}"
                            )
                        }
                    ),
                )
            )
        } else {
            String::new()
        }
    )
}

/// [`Error::ChunkSizes`]'s text: the M8 text when the count is the writer's,
/// and the count named when it is not (RA, spec §3 *Chunked form*). Content
/// of 0 or 1 bytes has no writer slicing (`want` is empty: every chunk
/// carries at least 1 byte, and there are at least 2); chunks of 8 data
/// symbols carry no byte, so decode reaches it (RB, n-4).
fn chunk_sizes_text(got: &[usize], want: &[usize], total: usize, count: u8) -> String {
    let total = grp(total);
    if want.is_empty() {
        format!(
            "the chunks carry {got:?} bytes, {total} in all, but every chunk of a set carries at least 1 byte and a set has at least 2 chunks, so no release writes it"
        )
    } else if want.len() == usize::from(count) {
        format!(
            "the chunks carry {got:?} bytes, but a card of {total} bytes in {count} chunks is written as {want:?}, so no release writes it"
        )
    } else {
        format!(
            "the chunks carry {got:?} bytes in {count} chunks, but a card of {total} bytes is written in {} chunks as {want:?}, so no release writes it",
            want.len()
        )
    }
}

/// The chunks a lone chunk lacks, as `repair` words them: "chunk 1 is
/// missing", "chunks 0, 2-3 are missing" (errata E52 R2-43). Runs of
/// consecutive indexes are written `a-b`.
fn lone_missing(index: u8, count: u8) -> String {
    let missing: Vec<u8> = (0..count).filter(|i| *i != index).collect();
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < missing.len() {
        let mut j = i;
        while j + 1 < missing.len() && missing[j + 1] == missing[j] + 1 {
            j += 1;
        }
        parts.push(if j == i {
            missing[i].to_string()
        } else {
            format!("{}-{}", missing[i], missing[j])
        });
        i = j + 1;
    }
    let (noun, verb) = if missing.len() == 1 {
        ("chunk", "is")
    } else {
        ("chunks", "are")
    };
    format!("{noun} {} {verb} missing", parts.join(", "))
}

/// The numbering note beside a string above 0: strings count from 0, as
/// `mr repair` numbers them, and every string refusal says so once (errata
/// E53 Minors review r1, M4). Nothing for string 0.
pub fn from_zero_note(index: usize) -> &'static str {
    if index >= 1 {
        " (strings count from 0, as in `mr repair`)"
    } else {
        ""
    }
}

/// A chunk set's name as the engraving shows it (errata E53 M-n): `mr1`, the
/// version's character, and the next five characters, which are the chunk
/// flag, the 20-bit set id and the top 4 bits of count - 1.
fn engraved_set_prefix(id: u32, count: u8) -> String {
    let alphabet = crate::codex32::ALPHABET.as_bytes();
    let value = (1 << 24) | (id << 4) | (u32::from(count.saturating_sub(1)) >> 2);
    let mut s = String::from("mr1");
    s.push(char::from(alphabet[usize::from(crate::layout::VERSION)]));
    for k in (0..5).rev() {
        s.push(char::from(alphabet[((value >> (5 * k)) & 31) as usize]));
    }
    s
}

/// "; or leave the value out: this verb runs without it" when `leave_out`
/// (spec §5c: `export` and `member --for-spend` run without a
/// `--seat-check` value).
pub fn leave_out_text(leave_out: &bool) -> &'static str {
    if *leave_out { LEAVE_OUT } else { "" }
}

/// Spec §5c: the recovery verbs' addition to a `--seat-check` refusal.
pub const LEAVE_OUT: &str = "; or leave the value out: this verb runs without it";

/// The version rule's refusal in `e` (`SPEC_versioning_v0_1.md`, T1 to T5),
/// whole, or `None`. These variants hold numbers and the rule's own text, no
/// part of the refused string, so a reader shows them in place of its own
/// text. The variant decides; no message is searched for words.
pub fn version_text(e: &Error) -> Option<String> {
    match e {
        Error::InString { error, .. } => version_text(error).map(|_| e.to_string()),
        Error::UnknownVersion(_)
        | Error::VersionDisagrees { .. }
        | Error::UnknownMd1Version(_)
        | Error::Md1VersionDisagrees { .. }
        | Error::UnknownTlv(_)
        | Error::KeyUnread { .. }
        | Error::SeedMs1Unread { .. } => Some(e.to_string()),
        _ => None,
    }
}

/// [`version_text`] of `e`, or `other`.
pub fn version_text_or(e: &Error, other: &str) -> String {
    version_text(e).unwrap_or_else(|| other.to_owned())
}

/// [`version_text`] for mk-codec's own error.
pub fn mk_version_text(e: &mk_codec::Error) -> Option<String> {
    use mk_codec::Error as M;
    match e {
        M::UnsupportedCardType(_)
        | M::UnsupportedVersion(_)
        | M::ReservedBitsSet
        | M::VersionDisagrees { .. } => Some(e.to_string()),
        _ => None,
    }
}
