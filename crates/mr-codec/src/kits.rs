//! Kits by role (spec §1a "What a Refugium bundle restores", §5c "Kits by
//! role", "Extra plates", the hot-child parent rules and the
//! no-cold-owner-key warning; §7 `create`; plan M10a).
//!
//! - One `--role <name>=<role>[:<letters>]` per participant ([`parse_role`]).
//! - **One rule makes every kit**: a kit holds the ms1 plates of the seeds
//!   its role lists, the card, and one mk1 plate for every other seat. The
//!   hot seat counts as held by a kit that lists its parent or `hot`.
//! - When the creator lists every seed, one **extra mk1 plate** per seat
//!   the Pubkeys TLV does not key, outside the kits, each stored with the
//!   ms1 plate of the next seat's different seed ([`ExtraPlate`]).
//! - [`build_kits`] refuses what §5c refuses, and returns every kit with its
//!   notes, the extra plates, the prints and the warnings. The `mk encode`
//!   commands and the CLI flags are M11–M13's.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};

use crate::Error;
use crate::Network;
use crate::chain_text::{ChainKeyName, KeySource};
use crate::eval::Evaluator;
use crate::guard::{self, Ctx, Verb};
use crate::header::{AccountSeed, BundleEntry, ChildLength, OwnMark, letter_char};
use crate::paths::{LockKind, PathLock, Rate, within_threshold};
use crate::seeds::{self, Seed, SeedLanguage, SeedSet};

/// The advice `create` prints with the total (spec §5c L3229).
pub const NEVER_STORE: &str = "never store an mk1 plate with its own seed's ms1 plate: they burn together, and together they give an offline test of that seed's passphrase";

/// [`NEVER_STORE`] in a set with a root.
pub const NEVER_STORE_ROOT: &str = "never store an mk1 plate with the root plate that made its seed, or with its own seed's ms1 plate: they burn together, and together they give an offline test of that plate's passphrase";
/// [`EXTRA_PLATES_NOTE`] in a set with a root.
pub const EXTRA_PLATES_NOTE_ROOT: &str = "if a root plate or its passphrase is lost, or an ms1 plate, give the extra plate of every seat whose seed it held to `--keys`";

/// The kit note of every kit that holds a seed, on a card with fingerprints
/// (spec §1a L1171).
pub const PASSPHRASE_TEST_NOTE: &str = "this kit's card lets a thief of this kit test passphrase guesses offline: use a strong passphrase, never store it with the kit, or keep this kit's card apart from its ms1 plates";

/// The kit note of a kit that holds a seed, whose notes carry `--seat-check`
/// values, which holds the keys of the seats it holds no seed for and has
/// no card note (spec §1a, journeys r7 R7-2, review r233 M-5).
pub const SEAT_CHECK_PASSPHRASE_NOTE: &str = "this kit's `--seat-check` values, with the keys this kit holds, let a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit";

/// The ms1 restore note (spec §7 `create`, *The ms1 restore note*, §9 Q45,
/// *default* wording; facts checked in
/// `design/agent-reports/FACTCHECK-mr1-codex32-kitnote.md`), printed once
/// in the notes of every kit that holds an ms1 plate.
pub const MS1_RESTORE_NOTE: &str = "to put a seed on a signer, enter its words, never its ms1 string: decode the plate to its words offline (on the offline computer, in a shell started with history off, `ms decode -`, then type the plate's string and end with Ctrl-D on a line of its own (end of input); never the string on the command line, which ms-cli has refused since 0.17.0 after the shell has saved it; or by hand, below) and, on a new or empty signer and on no other unless its own seed is backed up, use the signer's import by words (a Coldcard takes 12, 18 or 24 English words; a 15- or 21-word seed, or one in another list, needs another signer). Never use a Coldcard's Import Codex32, or any codex32 import, on an ms1 plate: it reads an ms string as a raw master secret, not as words; Coldcard refuses these plates' lengths, and a string it took would restore another wallet. By hand: ignore spaces and hyphens, read upper and lower case alike, drop the first 9 characters (`ms10entrs`) and the last 13 (the checksum); read each other character as 5 bits by its place in `qpzry9x8gf2tvdw0s3jn54khce6mua7l` (q = 0, l = 31); join them, read bytes of 8 bits and drop the 0 to 4 bits left over (all 0s). A first byte of 00: the rest is the seed's entropy, read in the BIP-39 English list unless this kit's notes give a language for this plate's letter (then decode with `ms decode --language LANGUAGE -`, type the plate's string and end with Ctrl-D, LANGUAGE the language those notes give). A first byte of 02: the second byte names the list (0 English, 1 Japanese, 2 Korean, 3 Spanish, 4 Chinese simplified, 5 Chinese traditional, 6 French, 7 Italian, 8 Czech, 9 Portuguese) and the entropy starts at the third byte. Never write the words in another list. The entropy is 16, 20, 24, 28 or 32 bytes for 12, 15, 18, 21 or 24 words; read its bits 11 at a time, each a word's place in the list, counting from 0. The last word is short: its remaining 7, 6, 5, 4 or 3 bits are the start of its place, and the rest of its place is a checksum that needs a computer (the first 4 to 8 bits of the entropy's SHA-256); without one, use the signer's last-word tool where it has one: from a Coldcard's list of valid last words take the one word whose place starts with those bits, or, for 12 or 24 words, give a SeedSigner's Calc final word those bits. Checking the plate's own checksum also needs a computer. Where a plate carries a Standard SeedQR, a signer that scans one (SeedSigner, Coldcard Q) reads each English word as its place in the list, counting from 0, written as 4 digits ('12' as 0012).";

/// The kit note of a sealed heir's kit that holds a seed and whose card
/// counts (spec §1a, heir card modes; r112 I-1, r113 M-4).
pub const SEALED_PASSPHRASE_NOTE: &str = "this kit's card (in the bag) and seat-key lines let a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit";

/// The kit note of an executor-mode heir's kit that holds a seed, or of a
/// sealed heir's kit whose card does not count (spec §1a: "the same with
/// "seat-key lines" alone").
pub const SEAT_KEY_PASSPHRASE_NOTE: &str = "this kit's seat-key lines let a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit";

/// The note of each co-signer's and heir's kit that holds a seed, on a
/// `--no-fingerprints` card (spec §6, journeys r6 J4 §5): `mr` seats the
/// seed by its letter alone, `verify`'s texts quoted.
pub const NOFP_LETTER_NOTE: &str = "this card carries no fingerprints, so `mr` seats your seed by the letter the card gives your seat alone: if `mr verify` with your seed says of your seat \"no seed and no plate given\", of your seed \"fills no seat of this card\", \"derives no seat's key\" or \"give different keys\", or \"no given seed fills a seat of this card\", the card may give your seat a wrong letter: tell the creator, who mints this set's cards again in order from its first card, with the right letter in `--seat-map` and in its holder's `--role`, each later card from its own inputs with the cards minted before it in place of the old ones, and replaces every card in every kit with its new digest line (the set id, plates and seat checks stay the same); until then, recover with your seat's mk1 plate from another kit that holds one";

/// The privacy line of a sealed heir's kit (spec §7 `create`, owner
/// 2026-10-04, §5c *Heir card modes*), in place of [`PRIVACY_NOTE`].
pub const SEALED_PRIVACY_NOTE: &str = "whoever opens this kit's bag can see every address and balance of this set, now and in future, as with the heir file: open it only to recover";

/// What a fully keyed card prints instead of extra plates (spec §5c L3177).
pub const EVERY_XPUB: &str = "this card carries every xpub: no extra plate";

/// The warning when no row with the hot path on has an owner-cold path
/// (spec §5c L4324).
pub const NO_COLD_OWNER_KEY: &str = "this set has no cold owner key";

/// The creator kit note that opens the extra plates' places (spec §5c
/// L3144).
pub const EXTRA_PLATES_NOTE: &str =
    "if an ms1 plate is lost, give the extra plate of every seat its seed fills to `--keys`";

/// The kit note of every kit (spec §7 `create` L6471, stress-2 FUNDS M5).
pub const PRIVACY_NOTE: &str = "whoever holds this kit can see every address and balance of this set, now and in future, as with the heir file";

/// The kit note of every kit (spec §7 `create` L6475, stress-2 RECOVERY
/// M6).
pub const READ_BY_MR_NOTE: &str = "this card is read by `mr`, a computer program (https://github.com/bg002h/mnemonic-refugium); its format is the `mr1` specification, kept there too: that address can be gone when this kit is needed, so keep a copy of both with the kits";

/// What `create` prints for a set whose only kit is the creator's (spec §7
/// `create`, r18 M5).
pub const ONLY_CREATOR_KIT: &str = "your kit gains no mk1 plate: engrave this card and put it in every kit before the first deposit";

mod refuges;
pub(crate) use refuges::refuge_views;
pub use refuges::{CreatorRefuge, creator_refuges, order_lines, refuge_tables, refuges_block};

/// A participant's role (spec §5c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// `creator`: letters mandatory, normally every seed.
    Creator,
    /// `heir`: letters mandatory, their own seed; never every seat, never a
    /// path that spends today.
    Heir,
    /// `cosigner` (also written `co-signer`): letters mandatory.
    Cosigner,
    /// `helper`: no letters, so the card and an mk1 plate for every seat.
    Helper,
    /// `executor` (W-14 stage 2): letters optional; with letters a
    /// co-signer's kit, without a helper's, and none of the heir's checks.
    Executor,
}

impl Role {
    /// The grammar's token.
    pub fn token(self) -> &'static str {
        match self {
            Role::Creator => "creator",
            Role::Heir => "heir",
            Role::Cosigner => "cosigner",
            Role::Helper => "helper",
            Role::Executor => "executor",
        }
    }

    /// The role in running text (`co-signer`).
    pub fn text(self) -> &'static str {
        match self {
            Role::Cosigner => "co-signer",
            r => r.token(),
        }
    }

    /// Whether the role's kit is an heir's.
    pub fn is_heir_kind(self) -> bool {
        matches!(self, Role::Heir)
    }

    /// What a text that names the kit's holder calls them.
    pub fn holder_word(self) -> &'static str {
        self.text()
    }
}

/// One seed as a role names it: its letter, and for a shared letter its
/// master fingerprint (`C#<fingerprint>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SeedRef {
    /// The letter (0 … 15).
    pub letter: u8,
    /// The master fingerprint, for a shared letter.
    pub fingerprint: Option<Fingerprint>,
}

impl SeedRef {
    /// A seed by its letter alone.
    pub fn letter(letter: u8) -> SeedRef {
        SeedRef {
            letter,
            fingerprint: None,
        }
    }
}

impl fmt::Display for SeedRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", letter_char(self.letter))?;
        if let Some(fp) = self.fingerprint {
            write!(f, "#{fp}")?;
        }
        Ok(())
    }
}

/// One item of a role's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listed {
    /// A seed: its ms1 plate goes into the kit.
    Seed(SeedRef),
    /// `hot`: the hot child's own ms1 plate (spec §5c, r21 I3).
    Hot,
}

/// One `--role <name>=<role>[:<letters>]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleDecl {
    /// The participant's name.
    pub name: String,
    /// The role.
    pub role: Role,
    /// The letters, in the order given.
    pub listed: Vec<Listed>,
}

impl RoleDecl {
    /// Whether the role lists `r` (a bare letter matches every seed of that
    /// letter; `L#fp` only the seed with that fingerprint). A seat whose seed
    /// carries no fingerprint (an unshared letter) is listed by `L` and by
    /// any `L#fp`; a wrong `L#fp` is refused earlier by the `used` check
    /// (`ListedLetterUnused`).
    fn lists(&self, r: &SeedRef) -> bool {
        self.seeds().any(|s| {
            s.letter == r.letter
                && (s.fingerprint.is_none()
                    || r.fingerprint.is_none()
                    || s.fingerprint == r.fingerprint)
        })
    }

    /// Whether the role lists letter `l`.
    pub fn lists_letter(&self, l: u8) -> bool {
        self.seeds().any(|s| s.letter == l)
    }

    /// Whether the role lists `hot`.
    pub fn lists_hot(&self) -> bool {
        self.listed.contains(&Listed::Hot)
    }

    /// The public role retains executor-with-letters separately from helper.
    pub(crate) fn typed_role(&self) -> crate::api::typed::RoleKind {
        use crate::api::typed::RoleKind;
        match self.role {
            Role::Creator => RoleKind::Creator,
            Role::Heir => RoleKind::Heir,
            Role::Cosigner => RoleKind::Cosigner,
            Role::Executor => RoleKind::Executor {
                letters: !self.listed.is_empty(),
            },
            Role::Helper => RoleKind::Helper,
        }
    }

    /// Whether this is a creator role with no letters: a creator who holds no
    /// seed of the card (W-14 stage 2). Every printed command of its kit that
    /// takes the creator's seeds reads it as a kit that holds no seed.
    pub fn is_seedless_creator(&self) -> bool {
        self.role == Role::Creator && self.listed.is_empty()
    }

    /// The name a text that names this role's kit by its holder uses (spec
    /// §5c *One person, several roles*): a name that holds two or more roles
    /// is written "\<name\> (\<role\>)", the kit's own role; one that holds one
    /// role is written as before.
    pub fn label(&self, roles: &[RoleDecl]) -> String {
        if roles.iter().filter(|x| x.name == self.name).count() > 1 {
            format!("{} ({})", self.name, self.role.text())
        } else {
            self.name.clone()
        }
    }

    /// The kind a text keyed on a kit's kind reads this role as (spec §5c,
    /// W-14 stage 2 open point (j)): an executor with letters is a
    /// co-signer, one without letters a helper; every other role is itself.
    pub fn kind(&self) -> Role {
        match self.role {
            Role::Executor if self.listed.is_empty() => Role::Helper,
            Role::Executor => Role::Cosigner,
            r => r,
        }
    }

    fn seeds(&self) -> impl Iterator<Item = &SeedRef> {
        self.listed.iter().filter_map(|l| match l {
            Listed::Seed(r) => Some(r),
            Listed::Hot => None,
        })
    }

    /// The role as the grammar writes it (`bob=heir:H,hot`).
    pub fn text(&self) -> String {
        let mut s = format!("{}={}", self.name, self.role.token());
        if !self.listed.is_empty() {
            s.push(':');
            s.push_str(&self.listed_text());
        }
        s
    }

    fn listed_text(&self) -> String {
        self.listed
            .iter()
            .map(|l| match l {
                Listed::Seed(r) => r.to_string(),
                Listed::Hot => "hot".into(),
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// Why `name` cannot be typed for a new kit or card (Brian's rulings
/// 2026-12-31): it begins with an ASCII letter or digit, holds only ASCII
/// letters, digits, spaces, hyphens, underscores and periods, has no space
/// last and no two in a row. A first hyphen would make `mr` read a value such
/// as `--role -bob=helper` as an option. The text names the first character
/// outside that set, by its code point when it is not printable ASCII, so
/// nothing is printed raw. A kit or card already made is read whatever its
/// names are.
pub fn name_why(name: &str) -> Option<String> {
    let outside = |c: &char| !c.is_ascii_alphanumeric() && !matches!(c, ' ' | '-' | '_' | '.');
    let why = if let Some(c) = name.chars().find(outside) {
        if c.is_ascii_graphic() {
            format!("the name holds `{c}`")
        } else {
            format!("the name holds U+{:04X}", u32::from(c))
        }
    } else if let Some(c) = name.chars().next().filter(|c| !c.is_ascii_alphanumeric()) {
        let first = match c {
            ' ' => "a space",
            '-' => "a hyphen",
            '_' => "an underscore",
            _ => "a period",
        };
        format!("the name starts with {first}")
    } else if name.ends_with(' ') {
        "the name ends with a space".to_owned()
    } else if name.contains("  ") {
        "the name holds two spaces in a row".to_owned()
    } else {
        return None;
    };
    Some(format!(
        "{why}; a name begins with a letter or a digit and holds only the letters A to Z and a to z, the digits 0 to 9, spaces, hyphens, underscores and periods, with no space last and no two in a row (a card holds no names: for a card made with another name, type the name in this form, and the card stays the same)"
    ))
}

/// Parses one `--role <name>=<role>[:<letters>]` (spec §5c L3055). The
/// letters are comma-separated: a letter `A` … `P`, `L#<8 hex>` for a
/// shared letter, or `hot`. A creator, heir, co-signer role needs
/// letters; a helper takes none; an executor takes them or not.
pub fn parse_role(s: &str) -> Result<RoleDecl, Error> {
    let bad = |why: String| Error::RoleGrammar {
        token: s.to_owned(),
        why,
    };
    let (name, rest) = s
        .split_once('=')
        .ok_or_else(|| bad("no `=` after the name".into()))?;
    if name.is_empty() {
        return Err(bad("the name is empty".into()));
    }
    if let Some(why) = name_why(name) {
        return Err(bad(why));
    }
    let (role, letters) = match rest.split_once(':') {
        Some((r, l)) => (r, Some(l)),
        None => (rest, None),
    };
    let role = match role {
        "creator" => Role::Creator,
        "heir" => Role::Heir,
        "cosigner" | "co-signer" => Role::Cosigner,
        "executor" => Role::Executor,
        "helper" => Role::Helper,
        other => {
            return Err(bad(format!(
                "unknown role `{other}` (creator, heir, cosigner, executor or helper)"
            )));
        }
    };
    if role == Role::Helper && letters == Some("") {
        return Err(bad(format!(
            "a trailing `:` with no letters (a helper lists none: write `{}`)",
            crate::shell::word(&format!("{name}=helper"))
        )));
    }
    if role == Role::Executor && letters == Some("") {
        return Err(bad(format!(
            "a trailing `:` with no letters (an executor without letters lists none: write `{}`)",
            crate::shell::word(&format!("{name}=executor"))
        )));
    }
    // A creator who holds no seed of the card (W-14 stage 2, spec §5c *A
    // refuge the creator holds no seat of*): `<name>=creator` with no `:`;
    // the trailing colon stays refused, in its own words.
    if role == Role::Creator && letters == Some("") {
        return Err(Error::RoleDuplicate(format!(
            "role {name}=creator: a trailing `:` with no letters: write `{}` for the seeds {name}'s kit holds, or, when `--root` or `--root-letters` lets {name} regrow a spending path of every refuge, `{}`",
            crate::shell::word(&format!("{name}=creator:LETTERS")),
            crate::shell::word(&format!("{name}=creator"))
        )));
    }
    let letters = letters.unwrap_or("");
    if (role == Role::Executor || role == Role::Creator) && letters.is_empty() {
        return Ok(RoleDecl {
            name: name.to_owned(),
            role,
            listed: Vec::new(),
        });
    }
    if role == Role::Helper {
        if !letters.is_empty() {
            return Err(Error::HelperLetters {
                name: name.to_owned(),
            });
        }
        return Ok(RoleDecl {
            name: name.to_owned(),
            role,
            listed: Vec::new(),
        });
    }
    if letters.is_empty() {
        return Err(Error::RoleLettersMandatory {
            name: name.to_owned(),
            role: role.token(),
        });
    }
    let mut listed = Vec::new();
    for item in letters.split(',') {
        let l = parse_item(item).map_err(bad)?;
        if listed.contains(&l) {
            return Err(bad(format!("`{item}` is listed twice")));
        }
        listed.push(l);
    }
    Ok(RoleDecl {
        name: name.to_owned(),
        role,
        listed,
    })
}

fn parse_item(item: &str) -> Result<Listed, String> {
    if item == "hot" {
        return Ok(Listed::Hot);
    }
    let (l, fp) = match item.split_once('#') {
        Some((l, f)) => (l, Some(f)),
        None => (item, None),
    };
    let mut cs = l.chars();
    let letter = match (cs.next(), cs.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() => {
            let c = c.to_ascii_uppercase();
            if c > 'P' {
                return Err(format!("`{item}` is not a letter A … P"));
            }
            c as u8 - b'A'
        }
        _ => {
            return Err(format!(
                "`{item}` is not a letter A … P, `LETTER#FINGERPRINT` or `hot`"
            ));
        }
    };
    let fingerprint = match fp {
        None => None,
        Some(f) if f.len() == 8 && f.chars().all(|c| c.is_ascii_hexdigit()) => Some(
            f.to_ascii_lowercase()
                .parse::<Fingerprint>()
                .map_err(|_| format!("`{item}`: `{f}` is not an 8-hex fingerprint"))?,
        ),
        Some(f) => return Err(format!("`{item}`: `{f}` is not an 8-hex fingerprint")),
    };
    Ok(Listed::Seed(SeedRef {
        letter,
        fingerprint,
    }))
}

/// An heir role's card mode (spec §5c *Heir card modes*, owner
/// 2026-10-04): where that heir's card and mk1 plates are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardMode {
    /// The default: the card, the kit's mk1 plates and a sheet of its
    /// re-mint lines in a tamper-evident bag inside the kit.
    Sealed,
    /// `executor:<helper>`: the heir's kit holds the heir's ms1 plates and
    /// no card and no mk1 plate; the helper's kit holds the card.
    Executor(String),
    /// `open`: the kit by the one rule, card and plates loose.
    Open,
}

impl CardMode {
    /// Whether the heir does not read the card at their kit (sealed or
    /// with an executor): their kit carries seat-key lines.
    pub fn closed(&self) -> bool {
        !matches!(self, CardMode::Open)
    }

    /// The executor's name, in executor mode.
    pub fn executor(&self) -> Option<&str> {
        match self {
            CardMode::Executor(h) => Some(h),
            _ => None,
        }
    }
}

/// The role names a `--heir-card` refusal lists (errata E55 nits; journey J1
/// N-3; W-14 stage 2, errata E62 item 3): "heir roles: bob, carol",
/// or that the run declares none ("the run declares no heir role").
/// The names are `--role` labels, printed on every kit already.
fn role_names(what: &str, names: &[&str]) -> String {
    if names.is_empty() {
        format!("the run declares no {what} role")
    } else {
        format!("{what} roles: {}", names.join(", "))
    }
}

/// The names an executor refusal lists: "helper roles and executor roles
/// without letters: frank", or that the run declares neither.
fn target_names(names: &[&str]) -> String {
    if names.is_empty() {
        "the run declares no helper role and no executor role without letters".to_owned()
    } else {
        format!(
            "helper roles and executor roles without letters: {}",
            names.join(", ")
        )
    }
}

/// The names of the roles of `roles` that satisfy `keep`, each once, in
/// `--role` order.
fn names_where(roles: &[RoleDecl], keep: impl Fn(&RoleDecl) -> bool) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for r in roles.iter().filter(|r| keep(r)) {
        if !out.contains(&r.name.as_str()) {
            out.push(r.name.as_str());
        }
    }
    out
}

/// `--heir-card <name>=sealed|executor:<helper>|open`, checked against the
/// roles (spec §5c *Heir card modes*: "checked with `--role`'s, before any
/// question on stdin", *default*). Refused, check by check over every
/// value, in the spec's order: a value not of the form `<name>=<mode>`, an
/// unknown mode, a value naming no heir role, an executor naming no
/// helper role and no executor role without letters, and two values for one
/// name. Each refusal names the value by its position, never its text
/// (errata E47); a name, a label `--role` has taken, is public. Every heir
/// role no value names is `sealed`.
pub fn heir_card_modes(
    values: &[String],
    roles: &[RoleDecl],
) -> Result<BTreeMap<String, CardMode>, Error> {
    let refuse = |n: usize, why: String| Error::HeirCard { n: n + 1, why };
    let mut parsed: Vec<(&str, &str)> = Vec::new();
    for (n, v) in values.iter().enumerate() {
        match v.split_once('=') {
            Some((name, mode)) if !name.is_empty() && !mode.is_empty() => {
                parsed.push((name, mode));
            }
            _ => return Err(refuse(n, "not <name>=<mode>".into())),
        }
    }
    let mut modes: Vec<(&str, CardMode)> = Vec::new();
    for (n, (name, mode)) in parsed.iter().enumerate() {
        let m = match *mode {
            "sealed" => CardMode::Sealed,
            "open" => CardMode::Open,
            m => match m.strip_prefix("executor:") {
                Some(h) => CardMode::Executor(h.to_owned()),
                None => {
                    return Err(refuse(
                        n,
                        "unknown mode (sealed, executor:<helper> or open)".into(),
                    ));
                }
            },
        };
        modes.push((name, m));
    }
    for (n, (name, _)) in modes.iter().enumerate() {
        if !roles
            .iter()
            .any(|r| r.role.is_heir_kind() && r.name == *name)
        {
            let heirs = names_where(roles, |r| r.role.is_heir_kind());
            return Err(refuse(
                n,
                format!("names no heir role ({})", role_names("heir", &heirs)),
            ));
        }
    }
    // The executor is a helper role or an executor role without letters (a
    // helper's kit, spec §5c *Kits by role*).
    let is_target = |r: &RoleDecl| r.kind() == Role::Helper;
    for (n, (_, m)) in modes.iter().enumerate() {
        if let Some(h) = m.executor() {
            if !roles.iter().any(|r| is_target(r) && r.name == h) {
                let helpers = names_where(roles, is_target);
                return Err(refuse(
                    n,
                    format!(
                        "the executor names no helper role and no executor role without letters ({})",
                        target_names(&helpers)
                    ),
                ));
            }
        }
    }
    let mut out = BTreeMap::new();
    for (n, (name, m)) in modes.into_iter().enumerate() {
        if out.contains_key(name) {
            return Err(refuse(n, format!("{name} already has a card mode")));
        }
        out.insert(name.to_owned(), m);
    }
    Ok(out)
}

/// Whether the seed `seed` (a bare letter matches every seed of that
/// letter) is held only by heir kits whose card is sealed or with an
/// executor (spec §5c *Heir card modes*): some role lists it, and every
/// role that lists it, the creator's left out when `but_creator`, is such
/// an heir (an heir `modes` does not name is `sealed`).
pub fn held_only_by_closed_heirs(
    roles: &[RoleDecl],
    modes: &BTreeMap<String, CardMode>,
    seed: SeedRef,
    but_creator: bool,
) -> bool {
    let holders: Vec<&RoleDecl> = roles
        .iter()
        .filter(|r| !(but_creator && r.role == Role::Creator))
        .filter(|r| {
            r.seeds().any(|s| {
                s.letter == seed.letter
                    && (s.fingerprint.is_none()
                        || seed.fingerprint.is_none()
                        || s.fingerprint == seed.fingerprint)
            })
        })
        .collect();
    !holders.is_empty()
        && holders
            .iter()
            .all(|r| r.role.is_heir_kind() && modes.get(&r.name).is_none_or(CardMode::closed))
}

/// The holders of the seed `seed`, per spec §6's per-holder passphrase
/// clause (whole-diff review M-2): `(closed, loose)`, whether some holder
/// is an heir whose card is sealed or with an executor, and whether some
/// holder (the creator included) has a loose card.
pub fn seed_holder_kinds(
    roles: &[RoleDecl],
    modes: &BTreeMap<String, CardMode>,
    seed: SeedRef,
) -> (bool, bool) {
    let (mut closed, mut loose) = (false, false);
    for r in roles.iter().filter(|r| {
        r.seeds().any(|s| {
            s.letter == seed.letter
                && (s.fingerprint.is_none()
                    || seed.fingerprint.is_none()
                    || s.fingerprint == seed.fingerprint)
        })
    }) {
        if r.role.is_heir_kind() && modes.get(&r.name).is_none_or(CardMode::closed) {
            closed = true;
        } else {
            loose = true;
        }
    }
    (closed, loose)
}

/// One seat as the kits see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KitSeat {
    /// The seat's letter (the hot seat's is the child's).
    pub letter: u8,
    /// The seat's master fingerprint (Fingerprints TLV, record or plate).
    pub fingerprint: Option<Fingerprint>,
    /// The fingerprint the card itself declares for the seat, where that is
    /// not the seed's: an `upgrade` keeps its md1's declared fingerprint,
    /// `00000000` included (spec §2 J7). `None`: the card's is
    /// [`Self::fingerprint`]. Read by the passphrase notes' "the card
    /// counts" test (spec §1a) and the bag step's `upgrade` clause, whose FP on a card with
    /// fingerprints is this, else [`Self::fingerprint`] (spec PR 65,
    /// 72a9a83a).
    pub card_fingerprint: Option<Fingerprint>,
    /// Whether the card's Pubkeys TLV keys the seat.
    pub keyed: bool,
    /// The seat's key round r (its path `m/Pr'/coin'/(32·r + i)'`).
    pub round: u32,
    /// The seat's xpub, for the seat-key lines of a sealed or
    /// executor-mode heir's kit (spec §5c *Heir card modes*); `None`: no
    /// line is printed for the seat.
    pub xpub: Option<Xpub>,
}

/// The hot child (`--hot-child <L>:<len>`, with `--hot @h` or without it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KitHot {
    /// The hot seat (`None`: the child is a cheap hot wallet only).
    pub seat: Option<u8>,
    /// The parent's letter.
    pub parent: u8,
    /// The child's length.
    pub length: ChildLength,
    /// The BIP-85 index i.
    pub index: u32,
    /// The child's own letter.
    pub child_letter: u8,
    /// The parent's master fingerprint with its passphrase, when the parent
    /// fills no seat and has a passphrase (spec §5c L4224): printed into the
    /// creator's kit notes.
    pub parent_fingerprint: Option<Fingerprint>,
    /// Whether the run was given a passphrase for the parent seed (spec §5c,
    /// §7 `create`, journeys r4 R4-17): when not, the hot child's label and
    /// the cheap hot wallet's kit note read "(with no passphrase, as it was
    /// given when this card was made)" for "with its passphrase".
    pub parent_passphrase: bool,
}

impl KitHot {
    /// `<len>/<i>`.
    pub fn child_text(&self) -> String {
        format!("{}/{}", self.length.words(), self.index)
    }

    /// The cheap hot wallet's entry text (`A/24/i:86:0`).
    pub fn entry_text(&self) -> String {
        format!("{}/{}:86:0", letter_char(self.parent), self.child_text())
    }
}

/// The letters-distinct rule (spec §5c: "`create` cannot see other cards'
/// seeds, so it prints this rule"; errata E47 wording). In the creator's
/// kit notes, after the hand-out consents (spec §7 `create`, r50 M-3).
pub const LETTERS_DISTINCT: &str = "letters should be distinct across every seed an heir will hold together, not just this card's: the heir gives `export` the seeds of several cards at once, and `create` cannot see other cards' seeds";

/// The chosen-material cap (spec §5c "Making a lettered seed"; errata E47
/// wording), after [`LETTERS_DISTINCT`].
pub const CHOSEN_CAP: &str = "a seed made with a chosen letter: choose at most 128 bits of a 24-word seed (at most 11 whole words, 121 bits), 96 of 21 words, 64 of 18 and 32 of 15, so that at least 128 bits stay random; `mr` cannot see which bits were chosen";

/// The secrets on no plate (spec §1a), after [`CHOSEN_CAP`].
pub const SECRETS_ON_NO_PLATE: &str = "secrets on no plate: the BIP-39 passphrase of each seed that has one, and every device PIN; the heir needs them from you";

/// The plates stored apart (spec §1a; errata E47 wording), after
/// [`SECRETS_ON_NO_PLATE`].
pub const STORAGE_APART: &str = "never store the ms1 plate of a passphrase-protected seed with that seed's mk1 plate or with a card that carries its fingerprint: each gives an offline test of passphrase guesses";

/// One root of a `--root` run, as the kit notes need it (fold I, FI-7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitRoot {
    /// Its position on `create`'s command line, from 1.
    pub n: usize,
    /// The letters its plate names (B … P), ascending (W-14 stage 3).
    pub named: Vec<u8>,
    /// The letters it grew on this card (B … P) in order, each with the
    /// BIP-85 index of the child on the run's network.
    pub letters: Vec<(u8, u32)>,
    /// The run's `--time` as a UTC date, `YYYY-MM-DD`: the date of a letter
    /// the plate does not name.
    pub date: String,
}

/// A shape k ≥ 1 of a card of several shapes, as the kit tests need it
/// (spec §6 *Per shape*: every guardrail runs per shape, against that
/// shape's own slot 0; fold I final review, WA-C1).
#[derive(Debug, Clone)]
pub struct KitShape<'a> {
    /// The shape's number, from 1 for the kit list. In chain_shapes each card numbers from 0.
    pub k: usize,
    /// The shape's evaluator, in the shape's own `@j`.
    pub ev: &'a Evaluator,
    /// The card seat of each own `@j`.
    pub mapping: Vec<u8>,
    /// The shape's rows' own-wallet marks (rows 1 …), as
    /// [`KitCard::own_wallet`] is shape 0's; `None`: every row unmarked.
    pub own_wallet: Option<Vec<OwnMark>>,
}

/// One shape of a live card of the chain, as the heir tests run over it on a
/// chain card (spec §5c, errata E96): the shape, with the seat letters and the
/// hot seat of the card it belongs to.
#[derive(Debug, Clone)]
pub(crate) struct ChainShape<'a> {
    pub digest: String,
    /// The shape, in its own card's seats.
    pub shape: KitShape<'a>,
    /// Its card's seat letters (`Card::seat_letters`).
    pub letters: Vec<u8>,
    /// Its card's hot seat and that hot child's parent (`None`: no hot seat).
    pub hot: Option<(u8, u8)>,
}

/// One shape of the card, as the kit tests run over it: its evaluator, the
/// card seat of each own `@j` (`None`: shape 0, whose seats are the card's)
/// and its rows' own-wallet marks.
#[derive(Clone, Copy)]
struct View<'c> {
    k: usize,
    ev: &'c Evaluator,
    map: Option<&'c [u8]>,
    own_wallet: Option<&'c [OwnMark]>,
}

impl View<'_> {
    /// Card seats `held` as this shape's own `@j` (the seats it does not use
    /// drop out).
    fn local(&self, held: &BTreeSet<u8>) -> BTreeSet<u8> {
        match self.map {
            None => held.clone(),
            Some(m) => m
                .iter()
                .enumerate()
                .filter(|(_, c)| held.contains(c))
                .map(|(j, _)| j as u8)
                .collect(),
        }
    }

    /// This shape's own `@j` as card seats.
    fn card(&self, local: &BTreeSet<u8>) -> BTreeSet<u8> {
        local
            .iter()
            .map(|&j| {
                self.map
                    .map_or(j, |m| m.get(usize::from(j)).copied().unwrap_or(j))
            })
            .collect()
    }

    /// The card seats the shape's template uses.
    fn seats(&self) -> BTreeSet<u8> {
        let mut own = Vec::new();
        self.ev.walk().root.key_order(&mut own);
        self.card(&own.into_iter().collect())
    }
}

/// What the kits need from a card and a run.
#[derive(Debug, Clone)]
pub struct KitCard<'a> {
    /// The card's evaluator (for the spend-today, hot-path and consent
    /// tests).
    pub ev: &'a Evaluator,
    /// The run's tip, lead and verb.
    pub ctx: Ctx,
    /// Every seat, in seat order.
    pub seats: Vec<KitSeat>,
    /// The hot child.
    pub hot: Option<KitHot>,
    /// The bundle list.
    pub bundle: Vec<BundleEntry>,
    /// The set id (hex).
    pub set_id: String,
    /// The card digest (hex).
    pub digest: String,
    /// Whether the card carries the Fingerprints TLV.
    pub fingerprints: bool,
    /// The given seeds.
    pub seeds: Option<&'a SeedSet>,
    /// The positions of `0x00` plates kept with `--seed-language`.
    pub seed_language_kept: BTreeSet<usize>,
    /// The network (the coin type of each seat's origin path in the kit
    /// notes).
    pub network: Network,
    /// `--heir-holds-hot-path`: admits every heir role listing `hot` that the
    /// slot-0 rerun with the hot seat held refuses (spec §5c).
    pub heir_holds_hot_path: bool,
    /// The hot child's history lines for the creator's kit notes
    /// ([`crate::history::HotChildPlan::creator_notes`]: the device line,
    /// the first-child or newest-child line, the `--hot-on` and compromised
    /// lines); empty when the run has no hot child or its caller adds none.
    pub history_notes: Vec<String>,
    /// The `--sibling` letter-collision lines (spec §7 `create`), placed in
    /// the creator's kit notes after the parent-plate line and before the
    /// block table (r50 M-3, r51 M-2); empty when the caller adds none.
    pub sibling_notes: Vec<String>,
    /// Each stored seat's resolved origin path, for a card that writes its
    /// paths out (no path-convention flag: an `upgrade` of an md1 whose
    /// paths are not the convention, review M13b I-2); `None`: the
    /// convention's path from each seat's round.
    pub explicit_paths: Option<Vec<DerivationPath>>,
    /// Whether the creator's kit carries the ordered run of spec §7 `create`
    /// (r50 M-3, r51 M-2): [`LETTERS_DISTINCT`], [`CHOSEN_CAP`],
    /// [`SECRETS_ON_NO_PLATE`] and [`STORAGE_APART`] after the hand-out
    /// consents. `create` sets it; `false` by default, so the M10a kit
    /// vectors, which predate the rule, are unchanged (errata E47).
    pub creator_lines: bool,
    /// Each row's own-wallet mark (rows 1 …; the header's own-wallet
    /// field), for the hand-out consents: an unmarked row the open test
    /// finds open needs `--open-slot` at hand-out (errata E51 "fix-list
    /// Minors and Nits", journey J1). `None`: every row unmarked.
    pub own_wallet: Option<Vec<OwnMark>>,
    /// Whether every kit ends with the network line and member (E, 0)'s
    /// openings (errata E51 "fix-list Minors and Nits", journey J3 F10).
    /// `create` and `upgrade` set it; `false` by default, so the M10a kit
    /// vectors are unchanged.
    pub run_lines: bool,
    /// Each heir role's card mode (spec §5c *Heir card modes*, owner
    /// 2026-10-04; [`heir_card_modes`]), an heir no entry names `sealed`.
    /// `create` and `upgrade` set it; `None` by default: every heir kit
    /// open, as before the ruling, so the M10a kit vectors are unchanged.
    pub heir_modes: Option<BTreeMap<String, CardMode>>,
    /// Whether the kits that hold an ms1 plate carry [`MS1_RESTORE_NOTE`]
    /// (spec §7 `create`, spec PR 38). `create` and `upgrade` set it;
    /// `false` by default, so the M10a kit vectors are unchanged.
    pub ms1_restore_note: bool,
    /// The run's inputs the re-mint note names that the card does not hold
    /// (spec §7 kit notes, journeys r4 R4-2). `create` and `upgrade` fill
    /// it; empty by default.
    pub remint: RemintInputs,
    /// The `--seat-map` value and the seats whose letters it gave (no given
    /// seed or `--word1` gave them), for the heir-spends-today refusal's
    /// clause (spec §5c, journeys r6 R6-8). `None`: no `--seat-map`, or
    /// one that gave no letter.
    pub seat_map_letters: Option<(String, BTreeSet<u8>)>,
    /// The seats of the card a plate or record alone would leave untied
    /// ([`crate::seating::untied_possible_seats`]): each kit's notes give
    /// the `--seat-check` value of those it holds no seed for (spec §5c,
    /// journeys r6 R6-1). Empty by default.
    pub untied_possible: BTreeSet<u8>,
    /// Each seat's `mk encode` command as `create` prints it (in
    /// backticks), for the creator's line on a seat whose only mk1 plate an
    /// executor's kit holds (spec §5c *Heir card modes*, journeys r6 J7
    /// §4). Empty by default: no line.
    pub mk_encode: Vec<String>,
    /// The run's card length, the words after "card length: " that
    /// `create` and `upgrade` print ([`card_length_words`]): every kit's
    /// digest line ends with them (spec §3 *Card length*, journeys round 6
    /// fix-list items, item 3). `None` by default: a kit with no length, as
    /// a kit written before the rule.
    pub card_length: Option<String>,
    /// The letters a root made, in a `--root` run (spec §5c *Root mode*;
    /// empty otherwise): a plate of a root-made seed is printed by `create`
    /// itself, as an ms1 string, and the creator's kit holds none (the root
    /// plate stands in for them); a creator's own letter-A plate is labelled
    /// so (fold I FI-6).
    pub root_made: BTreeSet<u8>,
    /// The roots of a `--root` run (empty otherwise), with their letters and
    /// indexes: the creator's kit notes (fold I FI-7).
    pub roots: Vec<KitRoot>,
    /// `--root-label-set-id` was given: every root plate's label is the plain
    /// label, and the offline-guessing note adds its clause.
    pub root_label_set_id: bool,
    /// A `--root-record` run (W1 phase 0, spec §14): each root's `verified`
    /// flag by position. The kit texts that name a root child's passphrase
    /// take the forms of ST-RR-07, ST-RR-09, ST-RR-10, ST-RR-13 and
    /// ST-RR-15 … ST-RR-18; `None` in every other run.
    pub root_record: Option<Vec<bool>>,
    /// Each card seat's ties, one per distinct tie of the shapes that use
    /// it ([`crate::ties::CardTies::for_seat`]), as the kit-plate lines
    /// carry them: the bag step's commands carry the same. Empty by default,
    /// and for a seat of a shape whose keys the run does not have: the
    /// command says `--untied`.
    pub seat_ties: Vec<Vec<[u8; 4]>>,
    /// The card's shapes k ≥ 1 (empty on a one-shape card): every heir and
    /// hot-path test, hand-out consent and first-receivable line runs over
    /// each of them as over [`KitCard::ev`] (spec §6 *Per shape*).
    pub more_shapes: Vec<KitShape<'a>>,
    /// On an addendum (fold J, slice J1): the live base card's hot entry, its
    /// seat that card's hot seat (`None` when that card's hot child fills no
    /// seat). On a successor whose card lists a hot child that fills no seat:
    /// that entry, with no seat (errata E97). `kits::check_roles` reads it in
    /// four tests (the heir-lists-parent refusal among them, errata E94, E97)
    /// and `KitCard::seat_seed` maps its seat to its parent; `None` on every
    /// other card.
    pub chain_hot: Option<KitHot>,
    /// On a chain card: every shape of each live card given (the
    /// `--addendum-to` or `--supersedes` card, then each live `--card`
    /// addendum, in the order given), then of each retired `--card` card, in
    /// the order given (second copies left out), with its card's seat letters
    /// and hot seat: the heir tests run over them after the card's own shapes
    /// (spec §5c, errata E96, E100). Empty on a first card.
    pub(crate) chain_shapes: Vec<ChainShape<'a>>,
    /// On an addendum (fold J, slice J1): its new seats (`ChainRun.changed`,
    /// `LaterKits.main_seats` on an addendum), the only seats that get extra
    /// plates (spec §5d; owner ruling 2026-10-15), and the mark
    /// `kits::check_roles` reads an addendum by (J1 build addendum STOP 2);
    /// `None` on every other card.
    pub addendum_seats: Option<BTreeSet<u8>>,
    /// On an addendum: shape 0's card seats (its written mapping), which
    /// `KitCard::views` reads shape 0 by; `None` on every other card.
    pub shape0_map: Option<Vec<u8>>,
    /// On an addendum: the seats no shape of it uses (spec §5d *Its unused
    /// parent seats*): [`KitCard::seat_checks`] leaves them out of every
    /// wallet half; empty on every other card.
    pub unused: BTreeSet<u8>,
    /// On a later card (an addendum or a successor): what its kit sheets
    /// add ([`LaterKits`]); `None` on a first card.
    pub later: Option<LaterKits>,
    /// AT1 or AT2 (spec §5d *The room signal*), its own kit-note line on a
    /// card `create` or `upgrade` makes with room above 0 and on an
    /// addendum or a successor whose chain's room is above 0 (`create`
    /// sets it from `mr_codec::chain::room_line`); `None` by default: no
    /// line.
    pub room_line: Option<String>,
    /// Whether the kit notes carry AT53 and AT54 (spec §5d *Kit notes and
    /// pages*): a card `create` or `upgrade` makes with room above 0, and
    /// every addendum and successor. `false` by default, so the M10a kit
    /// vectors are unchanged.
    pub newer_card_notes: bool,
    /// Whether the card is an addendum: the §5c check line names the
    /// parent and the set's other cards too (spec §5d, Build impact (35)).
    /// `false` by default.
    pub addendum: bool,
    /// AT5's lines of an addendum or a successor, `(seat, line)` in the
    /// order `create` prints them (spec §5d, AT5): each co-signer's kit
    /// notes repeat the lines of the seats its seeds fill. Empty by
    /// default.
    pub at5_lines: Vec<(u8, String)>,
    /// The successor's root rehearsal line's roots, each with \<root n's
    /// letters\> (spec §5e *The successor's root rehearsal line*; fold J
    /// slice J2; W-14 stage 1: one command per root): when not empty, the
    /// line is the last of the notes of each kit whose role is `creator`.
    /// `create` fills it on a `--supersedes` run without `--root -` given
    /// `--root-letters` whose card keeps a root-made seat other than `@<h>`;
    /// empty by default: no line.
    pub successor_rehearsal: Vec<crate::chain_text::RootCardLetters>,
    /// The later-card line's roots on a later card (spec §5e *The
    /// later-card line on every card*; W-14 stage 1): in an
    /// `--addendum-to` or `--supersedes` run without `--root -` given
    /// `--root-letters`, each root of its values with its letters (the bare
    /// list, or a lone `1:` value, one root); the line then prints in each
    /// creator kit's notes right after the block table. Empty by default: no
    /// such line (a `--root` run prints its own, [`KitCard::roots`]).
    pub later_card_roots: Vec<crate::chain_text::RootCardLetters>,
    /// Each shape's display id, 8 hex digits, shape 0 first (the refuges
    /// block's "id …", spec §5c *The refuges in the kit notes*); empty by
    /// default: no id is printed.
    pub shape_ids: Vec<String>,
    /// Each shape's refuge name, shape 0 first (`--shapes` `name`, W-14
    /// stage 2, spec §7 `create` *Refuge names*); empty by default
    /// and for a run with no `--shapes` file: no refuge then has a name. A
    /// name is on no card and in no hash.
    pub refuge_names: Vec<Option<String>>,
    /// Letters of seeds of older cards given that this card, a successor,
    /// does not use any more.
    pub gone_letters: BTreeSet<u8>,
    /// Whether this run prints the hot child's words (§9 Q43, `--hot-on`).
    pub hot_words_printed: bool,
}

/// What a later card's kit sheets add to a first card's (spec §5d *Kit sheets
/// of a later card*, Build impact (19)).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LaterKits {
    /// The new or changed seats: a sheet's main mk1 list holds these seats'
    /// plates only.
    pub main_seats: BTreeSet<u8>,
    /// The seats each shape of the new card uses.
    pub shapes: Vec<BTreeSet<u8>>,
    /// Each shape of the later cards given: its keys (seat and path), each
    /// with whether that card brought it.
    pub old_shapes: Vec<Vec<(u8, DerivationPath, bool)>>,
    /// The letters of those seats' new seeds: the main ms1 list keeps only
    /// the seeds of these letters.
    pub main_letters: BTreeSet<u8>,
    /// The digest and set id of each chain card given to the run, in the
    /// run's order.
    pub copies: Vec<(String, String)>,
    /// Whether one of those cards was replaced, by the new card or by another
    /// of them (errata E165).
    pub replaced: bool,
    /// Whether some seat that a shape of the new card uses has no declared
    /// fingerprint (the opposite of [`crate::ties::Judged::declared`]).
    pub undeclared: bool,
    /// The chain's keys a kit new to the set needs.
    pub chain_keys: Vec<ChainKey>,
    /// The new card's hot entry (parent, length, index).
    pub hot_child: Option<(u8, ChildLength, u32)>,
}

/// One key of the chain a kit new to the set may need (spec §5d *Kit sheets
/// of a later card*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainKey {
    /// Its seat, round and letter on the first card that has it.
    pub name: ChainKeyName,
    /// Its origin path.
    pub path: DerivationPath,
    /// The fingerprint a card given declares there.
    pub fingerprint: Option<Fingerprint>,
    /// The key, when the run holds it at this path.
    pub xpub: Option<Xpub>,
    /// The ties of the shapes that use it, in order, each once; empty when
    /// the run lacks a key of one of them.
    pub ties: Vec<[u8; 4]>,
    /// The digest of the first chain card given whose shape uses it.
    pub first_card: String,
    /// Where its record comes from.
    pub source: KeySource,
    /// This key is a card's hot seat: that card's hot entry.
    pub hot_of: Option<(u8, ChildLength, u32)>,
}

/// The part of a later card's kit sheet "if this kit is new to this set"
/// (spec §5d): the mk1 plates and ms1 plates of earlier cards the kit needs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewKitPart {
    /// The chain keys whose mk1 plate the kit needs, ascending by seat then
    /// round.
    pub mk1: Vec<ChainKeyName>,
    /// The ms1 plates the main list does not give, each as the main list
    /// labels it.
    pub ms1: Vec<String>,
}

/// The rows of a `--shapes` block whose leaves the card turned, for the
/// re-mint sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnedRows {
    /// The block's number.
    pub block: usize,
    /// The file its `slots` line names on the sheet.
    pub file: String,
    /// Its rows as the card stores them.
    pub rows: Vec<String>,
}

impl TurnedRows {
    /// The file as the sheet's inputs name it.
    fn text(&self) -> RowsText {
        RowsText {
            name: self.file.clone(),
            rows: self.rows.clone(),
        }
    }
}

/// The run's inputs the re-mint note names that the card does not hold
/// (spec §7 kit notes, journeys r4 R4-2 and its review r121 M6: "the roles,
/// seat map, preset name, consent flags and sibling flag"). Each list is
/// as the caller formats it from the run's flags; `create` and `upgrade`
/// fill it, and the M10a kit vectors, which print no re-mint note, leave it
/// empty. The note's variant (`create` or `upgrade`) is the run's verb,
/// [`Ctx::verb`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemintInputs {
    /// On a `create` run, whether the template was typed out of order (its
    /// typed numbering is not the stored one; journeys r7 R7-18).
    pub typed_numbering: bool,
    /// On a `create` run, each stored seat's typed number (the sheet's
    /// records bind by it, spec §7 kit notes); empty: the stored numbers.
    pub typed_numbers: BTreeMap<u8, u32>,
    /// The slot table's preset name when the run took its rows from a
    /// preset of rows (`--preset classic`): printed by that name, in place
    /// of the rows.
    pub slot_preset: Option<String>,
    /// Every `--role` value of the run, as given (public: names, roles and
    /// letters).
    pub roles: Vec<String>,
    /// The seat map as `--seat-map` takes it, one letter per stored seat
    /// (`A,B`).
    pub seat_map: Option<String>,
    /// On a `create` run, each seat whose round is not 0 as `--round`
    /// takes it, in the typed numbering (`@1=2`).
    pub rounds: Vec<String>,
    /// The consent flags the run was given, of spec §7's closed list
    /// ([`REMINT_CONSENT_FLAGS`]), in its order, each with its value
    /// (`--accept-typed-letter @0`).
    pub consents: Vec<String>,
    /// On a card without fingerprints, the number (as the run binds it:
    /// typed for `create`, stored for `upgrade`) of each seat whose letter
    /// the run confirmed by a given seed or `--word1` and that no
    /// `--accept-typed-letter` value names: a re-mint from the note, which
    /// gives no seed, takes the letter as typed, so the note names the
    /// consent for it (spec §7 kit notes, journeys r7 J1 N-5, errata E57
    /// "Nits"); on a card with the Fingerprints TLV, each such seat it
    /// declares `00000000` for and does not key (spec PR 67 (10)'s kept
    /// changes).
    pub checked_letters: Vec<u32>,
    /// The stored seats whose letter a given seed checked, and the seats that
    /// an `--accept-typed-letter` value of the run names, in its numbering:
    /// for the consents that a re-mint by `upgrade` without the seeds needs
    /// where two or more letters are typed (errata E139).
    pub seed_letters: BTreeSet<u8>,
    /// See [`Self::seed_letters`].
    pub named_letters: BTreeSet<u32>,
    /// `--check-all-epochs` was given (not a consent, but it changes the
    /// kit notes' checked-to lines).
    pub check_all_epochs: bool,
    /// On a `create` run, the template preset's name when the run took one
    /// (`--scheme NAME`; journeys r5 R5-8(a)).
    pub template_preset: Option<String>,
    /// On a `create` run without a preset, the template as it was given
    /// (public: a template holds `@j` placeholders, no key), listed up to
    /// [`TEMPLATE_LISTED_MAX`] characters.
    pub template: Option<String>,
    /// Every `--heir-card` value of the run, as given (journeys r5
    /// R5-8(a): they change no card byte but change every heir's kit).
    pub heir_cards: Vec<String>,
    /// Whether the run has an heir role: the note then names the heir card
    /// modes, `--heir-card` given or not.
    pub heirs: bool,
    /// The run's `--horizon` (journeys r6 R6-5(a)); `None`: the default.
    pub horizon: Option<u32>,
    /// The history input that fixed the hot child's index, each piece as
    /// the note prints it (`--first-hot-child A` in backticks, or the cards
    /// given as `--sibling` or `--bundle-card`; journeys r6 R6-5(b)).
    pub hot_history: Vec<String>,
    /// The run's tip, height and time (journeys r6 R6-5(c)).
    pub tip: Option<(i64, i64)>,
    /// The release of `mr` that ran (journeys r6 R6-5(c)).
    pub release: String,
    /// The `--shapes` file as it was given, every block verbatim (spec §7
    /// re-mint lines, fold I); `None`: the run was given a template.
    pub shapes_file: Option<String>,
    /// Whether [`Self::shapes_file`] holds a template as the card stores it
    /// and not as the run was given it.
    pub stored_shapes: bool,
    /// Each block whose leaves the card turned and whose table is a rows
    /// file.
    pub turned_rows: Vec<TurnedRows>,
    /// The slot rows files that the `slots` lines of [`Self::shapes_file`]
    /// name as given, each once, as this run read them; a turned block's are
    /// in [`Self::turned_rows`].
    pub rows_files: Vec<RowsText>,
    /// `--epochs`, given beside a template (a `--shapes` file says it in its
    /// blocks).
    pub epochs: bool,
    /// `--room`, when it is not the default (spec §7 re-mint lines).
    pub room: Option<u16>,
    /// A later card's chain inputs (J1 plan Q4); `None` on a first card and
    /// on `upgrade`.
    pub chain: Option<RemintChain>,
}

/// A slot rows file, for the re-mint lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowsText {
    /// Its name as the `slots` line gives it.
    pub name: String,
    /// Its rows, one line each, blank and `#` lines left out.
    pub rows: Vec<String>,
}

/// The most characters of slot rows files one re-mint sheet prints (about
/// two pages); longer ones are named with what is missing.
pub const ROWS_FILES_LISTED_MAX: usize = 4_000;

/// Whether the sheet prints the rows files the shapes file names.
fn rows_files_fit(files: &[RowsText]) -> bool {
    let chars: usize = files
        .iter()
        .flat_map(|f| f.rows.iter())
        .map(|l| l.chars().count() + 1)
        .sum();
    chars <= ROWS_FILES_LISTED_MAX
}

/// "`rows.txt` (12 rows) and `more.txt` (1 row)".
fn rows_files_named(files: &[RowsText]) -> String {
    let v: Vec<String> = files
        .iter()
        .map(|f| format!("`{}` ({})", f.name, n_of(f.rows.len(), "row")))
        .collect();
    crate::seeds::and_list(&v)
}

/// A later card's chain inputs for its re-mint note (J1 plan Q4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemintChain {
    /// `--addendum-to` or `--supersedes`.
    pub flag: &'static str,
    /// That card's digest (16 hex digits).
    pub base: String,
    /// Each `--card`'s digest, in the order given.
    pub cards: Vec<String>,
    /// `--no-other-addenda` was given.
    pub no_other_addenda: bool,
    /// `--no-other-retired-cards` was given.
    pub no_other_retired_cards: bool,
    /// `--room` as given: `Some` exactly on a room successor.
    pub room: Option<u16>,
    /// The `--replace` seats, ascending.
    pub replace: Vec<u8>,
    /// The `--accept-kept-seed` seats the run needed (errata E163),
    /// ascending.
    pub kept_seed: Vec<u8>,
    /// The seats whose letter the run read (`ChainRun::kept_letters[i]` is
    /// `None`), the hot seat left out, ascending.
    pub letter_seats: Vec<u8>,
    /// An addendum's unused parent seats (`kept_letters[i]` is `Some` and no
    /// shape uses `i`), ascending; empty on a successor.
    pub unused: Vec<u8>,
    /// A carry-over successor that keeps the hot seat (step H's
    /// `SuccessorHot::Kept`): that seat; `None` otherwise (plan review r2
    /// s9-10 I-1).
    pub hot_kept: Option<u8>,
}

/// The longest template the re-mint note lists, in characters (spec §7 kit
/// notes, journeys r5 R5-8(a)); a longer one is named as "the template as
/// it was given to `create`: keep it with this kit".
pub const TEMPLATE_LISTED_MAX: usize = 300;

/// Spec §7 kit notes: the consent flags a re-mint note may name, in the
/// spec's order (journeys r4 R4-2).
pub const REMINT_CONSENT_FLAGS: [&str; 18] = [
    "--open-slot",
    "--accept-deadline",
    "--small-delta",
    "--accept-tip",
    "--same-seed",
    "--lockup-slot",
    "--lockup-no-window",
    "--reorder-slot",
    "--far-slot",
    "--accept-set-end",
    "--accept-anchor",
    "--accept-typed-letter",
    "--accept-12-word",
    "--accept-seed-language",
    "--accept-tie-mismatch",
    "--hot-cold-seed",
    "--heir-holds-hot-path",
    "--accept-late-unlock",
];

/// The re-mint note's horizon item (spec §7 kit notes, journeys r6
/// R6-5(a)): "(`--horizon N`)", or "(no `--horizon`: 10 years, the
/// default)".
fn remint_horizon(horizon: Option<u32>) -> String {
    match horizon {
        Some(n) => format!("(`--horizon {n}`)"),
        None => format!(
            "(no `--horizon`: {} years, the default)",
            crate::guard::DEFAULT_HORIZON_YEARS
        ),
    }
}

/// The sheet clause of a sealed heir's re-mint sheet whose kit's seeds fill
/// a cold seat (spec §7 kit notes, journeys r6 R6-6, review r197 I-4; the
/// records filled in, spec PR 63 (3), journeys r7 J7 N-3): `records` are
/// the kit's cold seats' records, `"@<j>=[<fp>/<path>]XPUB"` each
/// (`sheet_records`); empty, no clause.
pub fn remint_sheet_keys(records: &[String]) -> String {
    if records.is_empty() {
        return String::new();
    }
    let listed: Vec<String> = records.iter().map(|r| format!("`\"{r}\"`")).collect();
    format!(
        "; this kit's own seats' keys are its seat-key lines, given in `--keys` as these records: {}, each XPUB the xpub on this kit's seat-key line for that seat, outside this bag{}",
        listed.join(", "),
        if records.iter().any(|r| r.contains("=[00000000/")) {
            " (`00000000` stands for the fingerprint this card does not carry)"
        } else {
            ""
        }
    )
}

/// The re-mint note's keys clause on a `create` run (spec §7 kit notes,
/// journeys r4 R4-2, r6 R6-5(a), R6-6): after "set id S".
pub fn remint_create_keys(horizon: Option<u32>, sheet: &[String], typed: bool) -> String {
    format!(
        "the card does not record its inputs, so keep with this kit the horizon in years {}, the key of every cold seat (`--keys`: its mk1 plate where one was minted, else its key record; a seed never supplies a cold seat's key, and the hot seat's comes from the hot child; a seat whose declared fingerprint came from its seed, by its mk1 plate minted with that fingerprint, else by its record with that seed given in `--seeds` from the kit that holds it, never stored with this one{}{}) and these: ",
        remint_horizon(horizon),
        remint_sheet_keys(sheet),
        if typed { REMINT_TYPED_KEYS } else { "" }
    )
}

/// The re-mint note's clause on a template typed out of order (journeys r7
/// R7-18: `mr`'s own plates, bound by the stored seat their kit line leads
/// with, were refused): each plate is given by its seat's typed number.
pub const REMINT_TYPED_KEYS: &str = "; on this template the typed numbering is not the stored one: give each mk1 plate or seat-key record `@j=` by its seat's typed number, the `(typed @j)` of its kit line, not the number the line leads with (a line without `(typed @j)` has the same number in both)";

/// The re-mint note's keys clause on an `upgrade` run of set `set_id` (spec
/// §7 kit notes, journeys r4 R4-2, *default*: `create` cannot rebuild a card
/// with the md1's explicit paths; the printed md1 and its marking, `<id>`
/// filled in, journeys r5 R5-8(c), reviews r163 I-1, M-3, r164 M-2, r165
/// N-4; the horizon and the sheet clause, journeys r6 R6-5(a), R6-6).
/// JF8 B advice review M-3's clause for the seats the printed md1 keys
/// with no fingerprint is gone (spec PR 67 (8)): such a seat arises only
/// from a mixed md1, which `upgrade` refuses (PR 67 (10)), since an md1
/// without the TLV is printed with the one `upgrade` adds.
pub fn remint_upgrade_keys(set_id: &str, horizon: Option<u32>, sheet: &[String]) -> String {
    format!(
        "the card does not record its inputs, so keep with this kit, marked {}, the (0, 0) md1 card printed with it (or an engraving that differs from it only in its bits, never an old md1 that lacks the fingerprints the printed one declares), the horizon in years {}, the key of every cold seat that md1 does not key (`--keys`: its mk1 plate where one was minted, else its key record; a seat whose declared fingerprint came from its seed, by its mk1 plate minted with that fingerprint, else by its record with that seed given in `--seeds` from the kit that holds it, never stored with this one{}), a witness of the wallet when the md1 leaves any seat unkeyed (`--witness-md1`, `--witness-descriptor` or `--funded-address`) and these: ",
        crate::guard::upgrade_md1_marking(set_id),
        remint_horizon(horizon),
        remint_sheet_keys(sheet)
    )
}

/// The re-mint note's last item (spec §7 kit notes, R4-2).
pub const REMINT_SIBLING: &str = "`--sibling` with the cards on these paths (with `--sibling-keys` for a keyless md1), or `--no-other-cards-on-these-paths`";

impl<'a> KitCard<'a> {
    /// A card of `network` with these seat letters, no fingerprints known,
    /// no key in the Pubkeys TLV, no hot child and no bundle entry.
    pub fn new(ev: &'a Evaluator, ctx: Ctx, letters: &[u8], network: Network) -> KitCard<'a> {
        KitCard {
            ev,
            ctx,
            seats: letters
                .iter()
                .map(|&letter| KitSeat {
                    letter,
                    fingerprint: None,
                    card_fingerprint: None,
                    keyed: false,
                    round: 0,
                    xpub: None,
                })
                .collect(),
            hot: None,
            bundle: Vec::new(),
            set_id: String::new(),
            digest: String::new(),
            fingerprints: true,
            seeds: None,
            seed_language_kept: BTreeSet::new(),
            network,
            heir_holds_hot_path: false,
            history_notes: Vec::new(),
            sibling_notes: Vec::new(),
            explicit_paths: None,
            creator_lines: false,
            own_wallet: None,
            run_lines: false,
            heir_modes: None,
            ms1_restore_note: false,
            remint: RemintInputs::default(),
            seat_map_letters: None,
            untied_possible: BTreeSet::new(),
            mk_encode: Vec::new(),
            card_length: None,
            root_made: BTreeSet::new(),
            roots: Vec::new(),
            root_label_set_id: false,
            root_record: None,
            seat_ties: Vec::new(),
            more_shapes: Vec::new(),
            chain_hot: None,
            chain_shapes: Vec::new(),
            addendum_seats: None,
            shape0_map: None,
            unused: BTreeSet::new(),
            later: None,
            room_line: None,
            newer_card_notes: false,
            addendum: false,
            at5_lines: Vec::new(),
            successor_rehearsal: Vec::new(),
            hot_words_printed: true,
            later_card_roots: Vec::new(),
            shape_ids: Vec::new(),
            refuge_names: Vec::new(),
            gone_letters: BTreeSet::new(),
        }
    }

    /// Whether a root made seeds of this set, in this run or on an earlier card.
    fn rooted(&self) -> bool {
        !self.roots.is_empty() || !self.later_card_roots.is_empty()
    }

    /// Every shape of the card, shape 0 first.
    fn views(&self) -> Vec<View<'_>> {
        let mut v = vec![View {
            k: 0,
            ev: self.ev,
            map: self.shape0_map.as_deref(),
            own_wallet: self.own_wallet.as_deref(),
        }];
        v.extend(self.more_shapes.iter().map(|x| View {
            k: x.k,
            ev: x.ev,
            map: Some(&x.mapping),
            own_wallet: x.own_wallet.as_deref(),
        }));
        v
    }

    /// One view per entry of `chain_shapes`, built as `views` builds one of
    /// `more_shapes` (spec §5c, errata E96).
    fn chain_views(&self) -> Vec<View<'_>> {
        self.chain_shapes
            .iter()
            .map(|x| View {
                k: x.shape.k,
                ev: x.shape.ev,
                map: Some(&x.shape.mapping),
                own_wallet: x.shape.own_wallet.as_deref(),
            })
            .collect()
    }

    /// The seats of `chain_shapes[e]`'s card that role `r` holds, read through
    /// that card's own seat letters: its hot seat when `r` lists the hot
    /// child's parent, or (when `hot_token`) lists `hot` and this card's hot
    /// child has that same parent (as `covered`); any other seat when `r`
    /// lists the seat's letter.
    fn chain_held(&self, e: usize, r: &RoleDecl, hot_token: bool) -> BTreeSet<u8> {
        let c = &self.chain_shapes[e];
        (0..c.letters.len())
            .filter_map(|i| u8::try_from(i).ok())
            .filter(|&i| match c.hot {
                Some((h, p)) if h == i => {
                    r.lists_letter(p)
                        || (hot_token && r.lists_hot() && self.hot.is_some_and(|x| x.parent == p))
                }
                _ => r.lists_letter(c.letters[usize::from(i)]),
            })
            .collect()
    }

    /// `text` as a line about shape `k` of the card: on a card of several
    /// shapes it begins `shape <k>: ` (plan D9 (b)), else it is bare.
    fn tagged(&self, k: usize, text: String) -> String {
        if self.more_shapes.is_empty() {
            text
        } else {
            format!("shape {k}: {text}")
        }
    }

    /// Role `r`'s card mode: `None` for a role that is not an heir, or with
    /// no card modes ([`KitCard::heir_modes`]); `sealed` for an heir no
    /// value names.
    pub fn card_mode(&self, r: &RoleDecl) -> Option<CardMode> {
        if !r.role.is_heir_kind() {
            return None;
        }
        let modes = self.heir_modes.as_ref()?;
        Some(modes.get(&r.name).cloned().unwrap_or(CardMode::Sealed))
    }

    fn hot_seat(&self) -> Option<u8> {
        self.hot.and_then(|h| h.seat)
    }

    /// The letters that two seats (the hot seat aside) carry with different
    /// master fingerprints.
    pub fn shared_letters(&self) -> BTreeSet<u8> {
        let mut out = BTreeSet::new();
        for (i, a) in self.seats.iter().enumerate() {
            for (j, b) in self.seats.iter().enumerate().skip(i + 1) {
                if Some(i as u8) == self.hot_seat() || Some(j as u8) == self.hot_seat() {
                    continue;
                }
                if a.letter == b.letter
                    && a.fingerprint.is_some()
                    && b.fingerprint.is_some()
                    && a.fingerprint != b.fingerprint
                {
                    out.insert(a.letter);
                }
            }
        }
        out
    }

    /// The seed that fills seat `i`: the hot seat's is its parent's (on an
    /// addendum, the live base card's hot seat's, through `chain_hot`); a
    /// shared letter's carries its fingerprint.
    pub fn seat_seed(&self, i: u8) -> SeedRef {
        if let Some(h) = self.hot.or(self.chain_hot).filter(|h| h.seat == Some(i)) {
            return SeedRef::letter(h.parent);
        }
        let s = self.seats[usize::from(i)];
        if self.shared_letters().contains(&s.letter) {
            SeedRef {
                letter: s.letter,
                fingerprint: s.fingerprint,
            }
        } else {
            SeedRef::letter(s.letter)
        }
    }

    /// The card's only seed, when every seat of the card takes the same one
    /// ([`Self::seat_seed`]: the hot seat's is its parent's); `None` when
    /// the card has two or more seeds or no seat. W-14 stage 2, spec §5c
    /// *Extra plates* ("a card whose only seed is L"), Build impact (15): the
    /// reading is by seats, never by which seeds have extra plates (an
    /// addendum's extra plates cover only its new seats).
    pub fn only_seed(&self) -> Option<SeedRef> {
        if self.seats.is_empty() {
            return None;
        }
        let first = self.seat_seed(0);
        (1..self.n())
            .all(|i| self.seat_seed(i) == first)
            .then_some(first)
    }

    fn n(&self) -> u8 {
        self.seats.len() as u8
    }

    /// Each seat's seat check over every seat's key the run was given
    /// (spec §7 `member`, journeys r7 R7-2), when every seat has one.
    pub fn seat_checks(&self) -> Option<Vec<String>> {
        let id = crate::identity::hex_to_bytes8(&self.set_id)?;
        let keys: Vec<Option<Xpub>> = self.seats.iter().map(|s| s.xpub).collect();
        crate::render::seat_checks_used(&id, &keys, &self.unused)
    }

    /// Whether `held` holds every seat of the card or every seat of any one
    /// shape (spec §5c: an heir whose kit would hold every seat is refused;
    /// owner ruling 2026-10-08, "Per shape": the rule runs on each shape, as
    /// a one-shape card of that shape would). A one-shape card's answer is
    /// the card-wide one, as before.
    fn holds_every_seat(&self, held: &BTreeSet<u8>) -> bool {
        held.len() == usize::from(self.n())
            || self.views().iter().any(|v| v.seats().is_subset(held))
    }

    /// The seats a role's seeds cover (the hot seat through its parent or
    /// `hot`).
    fn covered(&self, r: &RoleDecl) -> BTreeSet<u8> {
        (0..self.n())
            .filter(|&i| {
                if self.hot_seat() == Some(i) {
                    r.lists_hot() || self.hot.is_some_and(|h| r.lists_letter(h.parent))
                } else {
                    r.lists(&self.seat_seed(i))
                }
            })
            .collect()
    }

    /// Seat `i`'s origin path as the kit notes print it: the card's own
    /// when it writes its paths out, else the convention's.
    /// Seat `i`'s origin path ([`KitCard::seat_path`]'s, as a path).
    fn seat_derivation_path(&self, i: u8) -> Result<DerivationPath, Error> {
        Ok(
            match self
                .explicit_paths
                .as_ref()
                .and_then(|p| p.get(usize::from(i)))
            {
                Some(p) => p.clone(),
                None => crate::hot::derivation_path(&crate::card::convention_path(
                    i,
                    self.seats[usize::from(i)].round,
                    self.network,
                )?),
            },
        )
    }

    fn seat_path(&self, i: u8) -> Result<String, Error> {
        Ok(
            match self
                .explicit_paths
                .as_ref()
                .and_then(|p| p.get(usize::from(i)))
            {
                Some(p) => crate::plates::show_path(p),
                None => crate::card::path_text(&crate::card::convention_path(
                    i,
                    self.seats[usize::from(i)].round,
                    self.network,
                )?),
            },
        )
    }

    /// The seats a role's seeds fill: [`KitCard::covered`] without the hot
    /// seat when only the role token `hot` covers it (the child's own
    /// words have no passphrase of their own).
    fn seed_filled(&self, r: &RoleDecl) -> BTreeSet<u8> {
        let mut held = self.covered(r);
        if let Some(h) = self.hot {
            if let Some(hs) = h.seat {
                if !r.lists_letter(h.parent) {
                    held.remove(&hs);
                }
            }
        }
        held
    }

    /// The given seed a `SeedRef` names, when the seeds were given.
    fn seed(&self, r: &SeedRef) -> Option<&'a Seed> {
        self.seeds?.seeds.iter().find(|s| {
            s.child_of().is_none()
                && s.letter() == r.letter
                && r.fingerprint.is_none_or(|f| f == s.master_fingerprint())
        })
    }
}

/// One ms1 plate of a kit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ms1Plate {
    /// A seed's plate.
    Seed(SeedRef),
    /// The hot child's own plate (`hot`).
    HotChild {
        /// The parent's letter.
        parent: u8,
        /// The child's length.
        length: ChildLength,
        /// The BIP-85 index.
        index: u32,
        /// The child's own letter.
        child_letter: u8,
        /// Whether the run was given a passphrase for the parent
        /// ([`KitHot::parent_passphrase`]).
        parent_passphrase: bool,
    },
}

/// What "with its passphrase" reads for a hot child's parent (spec §5c, §7
/// `create`; *default*, journeys r4 R4-17, review r121 M8): "(with no
/// passphrase, as it was given when this card was made)" when the run was
/// given none for the parent, since a forgotten passphrase gives another
/// child.
pub fn parent_passphrase_text(given: bool) -> &'static str {
    if given {
        "with its passphrase"
    } else {
        "(with no passphrase, as it was given when this card was made)"
    }
}

impl Ms1Plate {
    /// The letter engraved beside the plate (the child's own for `hot`).
    pub fn letter(&self) -> u8 {
        match self {
            Ms1Plate::Seed(r) => r.letter,
            Ms1Plate::HotChild { child_letter, .. } => *child_letter,
        }
    }

    /// The plate's name in prints.
    pub fn name(&self) -> String {
        match self {
            Ms1Plate::Seed(r) => format!("seed {r}"),
            Ms1Plate::HotChild {
                parent,
                length,
                index,
                ..
            } => format!(
                "hot child {}/{index} of seed {}",
                length.words(),
                letter_char(*parent)
            ),
        }
    }

    /// The hot child plate's label (spec §5c L3066, stress-2 I6).
    pub fn label(&self) -> Option<String> {
        match self {
            Ms1Plate::Seed(_) => None,
            Ms1Plate::HotChild {
                parent,
                parent_passphrase,
                ..
            } => {
                let p = letter_char(*parent);
                Some(format!(
                    "{}: also restorable from seed {p} {} at that index; the child has no passphrase of its own",
                    self.name(),
                    parent_passphrase_text(*parent_passphrase)
                ))
            }
        }
    }
}

/// One participant's kit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kit {
    /// The participant.
    pub name: String,
    /// What a text that names this kit by its holder calls it: the name, or
    /// "\<name\> (\<role\>)" for a name that holds two or more roles (spec §5c
    /// *One person, several roles*).
    pub label: String,
    /// The role.
    pub role: Role,
    /// The ms1 plates, in the role's order.
    pub ms1: Vec<Ms1Plate>,
    /// The seats the kit's seeds fill (the hot seat through its parent or
    /// `hot`).
    pub held: BTreeSet<u8>,
    /// The seats whose mk1 plate the kit holds: every other seat.
    pub mk1: Vec<u8>,
    /// On a later card: the new seats the kit's own seeds fill whose mk1
    /// plate it gets too, as no other plate it has names the card's wallet.
    pub own_mk1: Vec<u8>,
    /// The kit notes.
    pub notes: Vec<String>,
    /// An heir kit's card mode (spec §5c *Heir card modes*); `None` for
    /// another role, or with no card modes ([`KitCard::heir_modes`]).
    pub mode: Option<CardMode>,
    /// A sealed heir kit's tamper-evident bag, which holds the card, the
    /// kit's mk1 plates ([`Kit::mk1`]) and the re-mint sheet.
    pub bag: Option<Bag>,
    /// The roots whose plate the kit holds (the creator's, in a `--root`
    /// run), by number; the root plate stands in for the ms1 plates of the
    /// letters a root made.
    pub root_plates: Vec<usize>,
    /// On a later card: the part of the sheet "if this kit is new to this
    /// set" (spec §5d); `None` on a first card and in an executor-mode
    /// heir's kit.
    pub new_kit: Option<NewKitPart>,
}

/// A sealed heir kit's bag (spec §5c *Heir card modes*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bag {
    /// The label written on the bag.
    pub label: String,
    /// The sheet inside it: the kit's re-mint lines (spec §7 `create`: "the
    /// re-mint lines only: printed, in this order, on a sheet inside the
    /// bag of a sealed heir kit").
    pub sheet: Vec<String>,
}

impl Kit {
    /// Whether the kit holds a seed's ms1 plate (the hot child's own aside).
    pub fn holds_seed(&self) -> bool {
        self.ms1.iter().any(|p| matches!(p, Ms1Plate::Seed(_)))
    }

    /// The seats whose mk1 plate the kit gets from this card, ascending: a
    /// seat no seed of it fills, and a later card's new seat its own seed
    /// fills where no other plate it has names that card's wallet.
    pub fn plates(&self) -> Vec<u8> {
        let all: BTreeSet<u8> = self.mk1.iter().chain(&self.own_mk1).copied().collect();
        all.into_iter().collect()
    }

    /// Whether the kit has every seat's xpub (spec §1a L980).
    pub fn restores_every_member(&self, seats: usize) -> bool {
        (0..seats as u8).all(|i| self.held.contains(&i) || self.mk1.contains(&i))
    }

    /// Whether the kit can sign at all (a helper's cannot).
    pub fn spends(&self) -> bool {
        !self.held.is_empty()
    }
}

/// Where an extra plate is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// With the creator's copy of this seed's ms1 plate.
    WithSeed(SeedRef),
    /// At a place of its own (a card with one seed).
    OwnPlace,
    /// The extras' place of a `--root` run (spec §7 `create` *Root mode:
    /// kits*): apart from every root plate and every ms1 plate of the
    /// creator's.
    ExtrasPlace,
}

/// An extra mk1 plate (spec §5c "Extra plates", stress-2 C1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtraPlate {
    /// The seat.
    pub seat: u8,
    /// The seat's seed (the hot seat's parent).
    pub seed: SeedRef,
    /// Where it is stored.
    pub place: Place,
}

impl ExtraPlate {
    /// The plate's label (spec §5c *Extra plates*): "extra plate, set \<set
    /// id\>, seat @j, seed \<L\>, sc:\<x\>: keep away from seed \<L\>", `sc` the
    /// seat's seat check as the kit notes print it, `sc:` and the 32 hex
    /// digits in groups of four ([`KitCard::seat_checks`]; owner, 2026-10-06
    /// 16:17 UTC, decision card "On the label", journeys r8 R8-6, J7 F1: a
    /// creator-only set that lost a seed had no value for that seat's extra
    /// plate anywhere). `None`: some seat has no key, so no value.
    pub fn label(&self, set_id: &str, sc: Option<&str>) -> String {
        let sc = sc.map(|x| format!(", {x}")).unwrap_or_default();
        format!(
            "extra plate, set {set_id}, seat @{}, seed {L}{sc}: keep away from seed {L}",
            self.seat,
            L = self.seed
        )
    }

    /// The label in a `--root` run (spec §7 `create` *Root mode: kits*):
    /// "extra plate, set \<id\>, seat @j, seed \<L\> (root \<n\>'s child),
    /// sc:\<x\>: keep away from root \<n\>'s plate", `root` the root that
    /// made the seed, or ", seed \<L\>" alone for a seed of the creator's
    /// that no root made (kept away from that seed, as in any other run).
    pub fn label_in_root_run(&self, set_id: &str, sc: Option<&str>, root: Option<usize>) -> String {
        let Some(n) = root else {
            return self.label(set_id, sc);
        };
        let sc = sc.map(|x| format!(", {x}")).unwrap_or_default();
        format!(
            "extra plate, set {set_id}, seat @{}, seed {} (root {n}'s child){sc}: keep away from root {n}'s plate",
            self.seat, self.seed
        )
    }

    /// Where to store it (spec §5c *Extra plates*), `offline_test` ending
    /// the line with §1a's warning when the seats seed \<M\> fills and those
    /// of the extra plates stored with it are every seat ([`Kits::extras`],
    /// [`KitCard::seat_seed`]; journeys r8 R8-6, review r245 M-7, r251 M-2):
    /// the label's value, kept with seed \<M\>'s ms1 plate, gives the offline
    /// test of §1a's kit exception at that place on any card. A one-seed
    /// card has no seed \<M\> and no ending.
    pub fn placement(&self, offline_test: bool) -> String {
        let (j, l) = (self.seat, self.seed);
        match self.place {
            Place::WithSeed(m) => format!(
                "extra mk1 plate for seat @{j} (seed {l}): store it with the creator's copy of seed {m}'s ms1 plate, never with seed {l}'s; if seed {l}'s ms1 plate or its passphrase is lost, the other seeds find every address only with this plate{}",
                if offline_test {
                    format!(
                        "; this plate's seat check, with seed {m}, tests seed {m}'s passphrase offline: use a strong passphrase"
                    )
                } else {
                    String::new()
                }
            ),
            Place::OwnPlace => format!(
                "extra mk1 plate for seat @{j} (seed {l}): store it at a place of its own, away from seed {l}'s ms1 plate"
            ),
            Place::ExtrasPlace => format!(
                "extra mk1 plate for seat @{j} (seed {l}): {}",
                crate::error::EXTRAS_STORAGE
            ),
        }
    }
}

/// Every kit of a run, with the extra plates, the prints and the warnings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kits {
    /// The kits, in `--role` order.
    pub kits: Vec<Kit>,
    /// The extra plates, in seat order.
    pub extras: Vec<ExtraPlate>,
    /// What `create` prints about the kits.
    pub prints: Vec<String>,
    /// The warnings.
    pub warnings: Vec<String>,
    /// `--heir-holds-hot-path`'s report (spec §5c, r39 M-4): `None` without
    /// the flag; with it, the heir roles it admitted, in `--role` order
    /// (empty: "admitted none", so the flag is not needed here).
    pub admitted: Option<Vec<String>>,
}

impl Kits {
    /// The kit of `name`.
    pub fn kit(&self, name: &str) -> Option<&Kit> {
        self.kits.iter().find(|k| k.name == name)
    }

    /// The mk1 plates over every kit.
    pub fn kit_mk1_count(&self) -> usize {
        self.kits.iter().map(|k| k.plates().len()).sum()
    }

    /// `<n> kit mk1 plates + <m> extra plates` (spec §5c L3143).
    pub fn total_line(&self) -> String {
        format!(
            "{} + {}",
            n_of(self.kit_mk1_count(), "kit mk1 plate"),
            n_of(self.extras.len(), "extra plate")
        )
    }

    /// Spec §5c L3312: losing kit `kit`'s copy of seed `lost` is survivable
    /// exactly when some signer path of any row, at the first receivable
    /// epochs, is satisfied by the other seeds' seats (v of those seats
    /// finite, by §6's counting reading; E29 with r44 M-2), and every seat
    /// of that seed keeps its xpub outside it: another kit's mk1 plate or
    /// copy of the seed, the seat's extra plate, or a Pubkeys TLV that keys
    /// the seat.
    pub fn survivable(&self, card: &KitCard, kit: &str, lost: SeedRef) -> Result<bool, Error> {
        let seats: BTreeSet<u8> = (0..card.n())
            .filter(|&i| {
                let s = card.seat_seed(i);
                s.letter == lost.letter
                    && (lost.fingerprint.is_none() || s.fingerprint == lost.fingerprint)
            })
            .collect();
        let others: BTreeSet<u8> = (0..card.n()).filter(|i| !seats.contains(i)).collect();
        // Every shape is a complete wallet set (spec §3 *Shapes*): the loss
        // is survivable only when each of them keeps a path.
        let mut path = true;
        for v in card.views() {
            let others = v.local(&others);
            let mut found = false;
            'rows: for s in 0..v.ev.slot_count() {
                if v.ev.slot_refusal(s).is_some() {
                    continue;
                }
                for e in guard::first_epochs(v.ev, &card.ctx)? {
                    let count = v.ev.member_count(e, s, Rate::Slow, card.ctx.tip)?;
                    if count.value(&others).is_some() {
                        found = true;
                        break 'rows;
                    }
                }
            }
            path &= found;
        }
        let xpubs = seats.iter().all(|&j| {
            card.seats[usize::from(j)].keyed
                || self.extras.iter().any(|x| x.seat == j)
                || self
                    .kits
                    .iter()
                    .filter(|k| k.name != kit)
                    .any(|k| k.mk1.contains(&j) || k.held.contains(&j))
        });
        Ok(path && xpubs)
    }
}

/// A bundle entry as text: `A:84:0`, `held:86:0`, `A/24/1:86:0`; a card
/// entry by its set id prefix, an md1 by its policy id prefix.
pub fn entry_text(e: &BundleEntry) -> String {
    match e {
        BundleEntry::Card { set_id_prefix } => format!("card {set_id_prefix:08x}"),
        BundleEntry::Md1 { policy_id_prefix } => format!("md1 {policy_id_prefix:08x}"),
        BundleEntry::Account {
            seed,
            purpose,
            account,
        } => {
            let who = match seed {
                AccountSeed::Held => "held".to_owned(),
                AccountSeed::Letter {
                    letter,
                    child: None,
                } => letter_char(*letter).to_string(),
                AccountSeed::Letter {
                    letter,
                    child: Some(c),
                } => format!("{}/{}/{}", letter_char(*letter), c.length.words(), c.index),
            };
            format!("{who}:{}:{account}", purpose.number())
        }
    }
}

fn seats_text(v: &[u8]) -> String {
    v.iter()
        .map(|i| format!("@{i}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Slots with their noun: "slot 3", "slots 1, 2" (errata E51 "fix-list
/// Minors and Nits": no "at slots 0").
fn slots_text(v: &[usize]) -> String {
    let list = v
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    if v.len() == 1 {
        format!("slot {list}")
    } else {
        format!("slots {list}")
    }
}

/// `n` with its noun: "1 kit mk1 plate", "2 kit mk1 plates".
fn n_of(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// The slots at which the seats `held` satisfy a signer path that is open
/// for a deposit at the tip at the epochs `epochs` (spec §5c: §6's open
/// test, "spends now, or opens within the short-delay threshold"): v of the
/// seats, by §6's counting reading at 660 s, within the threshold ("within"
/// closed; r43 I-2, r44 M-4).
fn spend_slots(
    card: &KitCard,
    v: &View,
    held: &BTreeSet<u8>,
    slots: impl Iterator<Item = usize>,
    epochs: &[u64],
) -> Result<Vec<usize>, Error> {
    let mut out = Vec::new();
    for s in slots {
        if v.ev.slot_refusal(s).is_some() {
            continue;
        }
        let mut hit = false;
        for &e in epochs {
            if spends_today(card, v, held, e, s)? {
                hit = true;
            }
        }
        if hit {
            out.push(s);
        }
    }
    Ok(out)
}

/// Whether the seats `held` spend member (e, s) today: v of the seats, by
/// §6's counting reading at 660 s for a deposit at the tip, within the
/// short-delay threshold.
fn spends_today(
    card: &KitCard,
    v: &View,
    held: &BTreeSet<u8>,
    e: u64,
    s: usize,
) -> Result<bool, Error> {
    let count = v.ev.member_count(e, s, Rate::Slow, card.ctx.tip)?;
    Ok(within_threshold(count.value(&v.local(held)), Rate::Slow))
}

/// A minimal key set of `held` that still spends member (e, s) today (the
/// refusal's "(@1 + @2)", errata E39): the seats of the tree `held` holds,
/// each dropped in turn, in ascending seat order, when the rest still
/// spends. The set is minimal (no seat can be dropped), not necessarily the
/// smallest; where `held` holds several disjoint minimal sets the order
/// decides which is named: lower seats are dropped first, so the set of
/// higher seats survives (`m10a_refuse_heir_spends_today_minimal_set`:
/// {@0} and {@1} each spend, "@1" is named).
fn spending_keys(
    card: &KitCard,
    v: &View,
    held: &BTreeSet<u8>,
    e: u64,
    s: usize,
) -> Result<String, Error> {
    Ok(spending_seats(card, v, held, e, s)?
        .iter()
        .map(|k| format!("@{k}"))
        .collect::<Vec<_>>()
        .join(" + "))
}

/// The minimal set of `held` seats that still fires the spend-today test
/// (spec §5c, E39): each seat dropped in turn, in ascending seat order,
/// when the rest still fire it.
fn spending_seats(
    card: &KitCard,
    v: &View,
    held: &BTreeSet<u8>,
    e: u64,
    s: usize,
) -> Result<BTreeSet<u8>, Error> {
    let count = v.ev.member_count(e, s, Rate::Slow, card.ctx.tip)?;
    let mut keys: BTreeSet<u8> = v.card(&count.seats()).intersection(held).copied().collect();
    for k in keys.clone() {
        let mut fewer = keys.clone();
        fewer.remove(&k);
        if within_threshold(count.value(&v.local(&fewer)), Rate::Slow) {
            keys = fewer;
        }
    }
    Ok(keys)
}

/// The heir-spends-today refusal's seat-map clause (spec §5c, journeys r6
/// R6-8): the seats of `keys` whose letters `--seat-map` gave, or "".
fn seat_map_clause(card: &KitCard, name: &str, keys: &BTreeSet<u8>) -> String {
    let Some((map, by_map)) = &card.seat_map_letters else {
        return String::new();
    };
    let seats: Vec<u8> = keys
        .iter()
        .copied()
        .filter(|k| by_map.contains(k))
        .collect();
    if seats.is_empty() {
        return String::new();
    }
    let at = seats
        .iter()
        .map(|k| format!("@{k}"))
        .collect::<Vec<_>>()
        .join(", ");
    let letters = seats
        .iter()
        .map(|&k| {
            card.seats
                .get(usize::from(k))
                .map_or('?', |x| crate::header::letter_char(x.letter))
                .to_string()
        })
        .collect::<Vec<_>>()
        .join(", ");
    let (seat, has) = if seats.len() == 1 {
        ("seat", "has letter")
    } else {
        ("seats", "have letters")
    };
    format!(
        " ({seat} {at} {has} {letters}, {} {name}'s, by `--seat-map {map}`: if the letters are in the wrong order, fix `--seat-map`; if not, give the heir no path that spends today)",
        "heir"
    )
}

/// The first receivable epoch alone (the test's epoch at `create`).
fn first_epoch(card: &KitCard, v: &View) -> Result<u64, Error> {
    v.ev.try_first_receivable_epoch(card.ctx.tip, card.ctx.lead)?
        .ok_or(Error::NoReceivableEpoch)
}

/// The slots at which the hot key alone spends now or within the
/// short-delay threshold.
fn hot_slots(card: &KitCard) -> Result<Vec<usize>, Error> {
    let Some(h) = card.hot_seat() else {
        return Ok(Vec::new());
    };
    let v = hot_view(card, h);
    let e = first_epoch(card, &v)?;
    spend_slots(card, &v, &BTreeSet::from([h]), 0..v.ev.slot_count(), &[e])
}

/// The shape that holds the hot seat `h` (a hot seat sits in one shape only,
/// spec §3 *Shapes*; shape 0 when none does).
fn hot_view<'c>(card: &'c KitCard, h: u8) -> View<'c> {
    let views = card.views();
    views
        .iter()
        .find(|v| v.seats().contains(&h))
        .copied()
        .unwrap_or(views[0])
}

/// Builds every kit (spec §5c "Kits by role"), refusing, in this order: two
/// roles of one name or two creators; no creator; a role listing the hot
/// child's own letter, a bare shared letter, or a seed no seat uses and no
/// bundle entry names (without a `held` entry); an heir listing the hot
/// child's parent; a seat whose seed no role lists; a hot-child parent no
/// role lists; an heir holding every seat; an heir that spends at slot 0
/// today (at `upgrade`'s epoch 0 only a warning).
pub fn build_kits(card: &KitCard, roles: &[RoleDecl]) -> Result<Kits, Error> {
    check_roles(card, roles)?;
    let heir_notes = heir_tests(card, roles)?;
    let mut warnings = heir_notes.warnings;
    // The refuges the creator holds no seat of: the last role check (spec §5c
    // *Role grammar and refusal order*), after every other.
    let creator_refuges = creator_refuges(card, roles)?;
    let hot_slots = hot_slots(card)?;
    let n = card.n();

    // The extra plates (spec §5c L3114).
    let creator = roles
        .iter()
        .find(|r| r.role == Role::Creator)
        .ok_or(Error::NoCreator)?;
    // Every seat's seed, the hot seat's parent included through
    // `seat_seed`; a hot-child parent that fills no seat is not needed
    // (errata E29 §4, the M10a fold of CD m-4).
    let every = (0..n).all(|i| creator.lists(&card.seat_seed(i)));
    let mut extras = Vec::new();
    let mut prints = Vec::new();
    if every {
        // On an addendum, extra plates go to its new seats only (spec §5d:
        // "extra plates for new seats follow §5c C1's placement"; owner
        // ruling 2026-10-15); on every other card, to every seat.
        let plated: Vec<u8> = (0..n)
            .filter(|i| card.addendum_seats.as_ref().is_none_or(|s| s.contains(i)))
            .collect();
        let keyed: Vec<u8> = plated
            .iter()
            .copied()
            .filter(|&i| card.seats[usize::from(i)].keyed)
            .collect();
        for j in plated.iter().copied().filter(|i| !keyed.contains(i)) {
            let seed = card.seat_seed(j);
            // In a `--root` run every extra plate goes to the extras' place
            // (spec §7 `create` *Root mode: kits*).
            let place = if !card.rooted() {
                (1..n)
                    .map(|d| card.seat_seed((j + d) % n))
                    .find(|s| *s != seed)
                    .map_or(Place::OwnPlace, Place::WithSeed)
            } else {
                Place::ExtrasPlace
            };
            extras.push(ExtraPlate {
                seat: j,
                seed,
                place,
            });
        }
        if !keyed.is_empty() && keyed.len() == plated.len() {
            prints.push(EVERY_XPUB.to_owned());
        } else if !keyed.is_empty() {
            let unkeyed: Vec<u8> = plated
                .iter()
                .copied()
                .filter(|i| !keyed.contains(i))
                .collect();
            let noun = |v: &[u8]| if v.len() == 1 { "seat" } else { "seats" };
            prints.push(format!(
                "this card carries the xpubs of {} {}: extra plates for {} {} only",
                noun(&keyed),
                seats_text(&keyed),
                noun(&unkeyed),
                seats_text(&unkeyed)
            ));
        }
    }

    // The kits (spec §5c: the one rule).
    let mut kits = Vec::new();
    for r in roles {
        let held = card.covered(r);
        let mode = card.card_mode(r);
        // An executor-mode heir's kit holds no card and no mk1 plate (spec
        // §5c *Heir card modes*): its executor's kit holds them.
        let mk1 = mk1_seats(card, r);
        let own_mk1 = own_new_seats(card, r);
        let mut ms1: Vec<Ms1Plate> = Vec::new();
        for l in &r.listed {
            match l {
                // The root plate stands in for the ms1 plates of every
                // letter the creator lists that a root made (spec §7
                // `create` *Root mode: kits*).
                Listed::Seed(s)
                    if r.role == Role::Creator && card.root_made.contains(&s.letter) => {}
                // A later card's main list holds the plates of the new seeds
                // only (spec §5d *Kit sheets of a later card*).
                Listed::Seed(s)
                    if card
                        .later
                        .as_ref()
                        .is_some_and(|l| !l.main_letters.contains(&s.letter)) => {}
                Listed::Seed(s) => ms1.push(Ms1Plate::Seed(*s)),
                // A later card's main list holds a new or changed hot seat's
                // child only; a kept one is on the "if this kit is new to
                // this set" line (spec §5d *Kit sheets of a later card*;
                // b6-04).
                Listed::Hot if hot_kept(card) => {}
                Listed::Hot => {
                    if let Some(h) = card.hot {
                        ms1.push(Ms1Plate::HotChild {
                            parent: h.parent,
                            length: h.length,
                            index: h.index,
                            child_letter: h.child_letter,
                            parent_passphrase: h.parent_passphrase,
                        });
                    }
                }
            }
        }
        let notes = kit_notes(
            card,
            r,
            roles,
            &ms1,
            &extras,
            &heir_notes.other_rows,
            &hot_slots,
            !heir_notes.admitted.is_empty(),
        )?;
        let new_kit = new_kit_part(card, r, &mk1, &ms1);
        let bag = match mode {
            Some(CardMode::Sealed) => {
                // Spec §7 kit notes (journeys r6 R6-6): the sheet names the
                // seat-key lines when the kit's seeds fill a cold seat.
                let records = sheet_records(card, r)?;
                let mut sheet = remint_lines(
                    card,
                    Some(r),
                    true,
                    &records,
                    !heir_notes.admitted.is_empty(),
                )?;
                sheet.extend(seat_check_values(card, r));
                Some(Bag {
                    label: bag_label(
                        card,
                        &format!("{} {}", r.role.holder_word(), r.label(roles)),
                        mk1.len() + own_mk1.len(),
                        &export_unconfirmed(card, r, r),
                        new_kit.as_ref(),
                    ),
                    sheet,
                })
            }
            _ => None,
        };
        kits.push(Kit {
            name: r.name.clone(),
            label: r.label(roles),
            role: r.role,
            ms1,
            held,
            mk1,
            own_mk1,
            notes,
            mode,
            bag,
            new_kit,
            root_plates: if r.role == Role::Creator {
                card.roots.iter().map(|x| x.n).collect()
            } else {
                Vec::new()
            },
        });
    }

    // Prints (spec §5c, §7 `create`).
    for k in &kits {
        for p in &k.ms1 {
            // A root-made seed's plate (spec §5c *Root mode*): the creator's
            // kit holds none (the root plate stands in), and an heir's or
            // the hot child's is printed by `create` as an ms1 string
            // (`create/rootrun.rs`), in place of the `ms encode` mint line.
            let (root_seed, root_hot) = match p {
                Ms1Plate::Seed(r) => (card.root_made.contains(&r.letter), false),
                Ms1Plate::HotChild { parent, .. } => (false, card.root_made.contains(parent)),
            };
            if root_seed && k.role == Role::Creator {
                continue;
            }
            prints.push(format!(
                "kit {}, ms1 plate of {}: engrave letter {} as a plain label next to this ms1 plate",
                k.label,
                p.name(),
                letter_char(p.letter())
            ));
            if root_seed || root_hot {
                if let Some(l) = p.label() {
                    prints.push(format!("kit {}: label the plate \"{l}\"", k.label));
                }
                // An heir's child's own plate carries no passphrase mark
                // (spec §7 `create` *Root mode: kits*).
                if root_seed && k.role.is_heir_kind() {
                    if card.root_record.is_some() {
                        prints.push(crate::error::rr_kit_letter_line(
                            &k.label,
                            letter_char(p.letter()),
                        ));
                    } else {
                        prints.push(format!(
                            "for {}'s kit: letter {}, no passphrase",
                            k.label,
                            letter_char(p.letter())
                        ));
                    }
                }
                // The creator's kit holds the root plate (letter A) apart
                // from the notes; a hot child of letter A is a second one.
                if root_hot && p.letter() == 0 && k.role == Role::Creator {
                    prints.push(format!(
                        "kit {}: {}",
                        k.label,
                        crate::error::TWO_LETTER_A_PLATES
                    ));
                }
                continue;
            }
            // A hot child's plate is minted from the child's own words, which
            // `create` prints on stderr with the hot-child line; its letter is
            // the child's, not a seed of the user's (errata E54 "Minors review
            // fold r1" M5).
            prints.push(match p {
                Ms1Plate::Seed(s) => {
                    // The list of a seed given in this run; one that was not given has
                    // no known list, and its line stays as it is.
                    let language = card
                        .seed(s)
                        .map(Seed::language)
                        .filter(|l| *l != SeedLanguage::English)
                        .map_or_else(String::new, |l| format!(" --language {}", l.token()));
                    format!(
                        "kit {}, ms1 plate of {}: to mint it, run `ms encode --phrase -{language}`, type seed {}'s words on its standard input and end with Ctrl-D on a line of its own (end of input, not an empty line; they are not printed here)",
                        k.label,
                        p.name(),
                        letter_char(p.letter())
                    )
                }
                Ms1Plate::HotChild { parent, length, index, .. } => format!(
                    "kit {}, ms1 plate of {}: to mint it, run `ms encode --phrase -`, type the hot child's words (child {}/{index} of seed {}, letter {}) on its standard input and end with Ctrl-D on a line of its own (end of input, not an empty line; {})",
                    k.label,
                    p.name(),
                    length.words(),
                    letter_char(*parent),
                    letter_char(p.letter()),
                    if card.hot_words_printed {
                        "they are printed on stderr with the hot-child line, not here"
                    } else {
                        "this run does not print them: take them from the hot device, or from another ms1 plate of this child"
                    }
                ),
            });
            if let Some(l) = p.label() {
                prints.push(format!("kit {}: label the plate \"{l}\"", k.label));
            }
            // A creator's own letter-A seed in a `--root` run (spec §5c
            // *Root mode*): its plate is labelled so, apart from the root.
            if !card.root_made.is_empty()
                && k.role == Role::Creator
                && matches!(p, Ms1Plate::Seed(r) if r.letter == 0)
            {
                prints.push(format!(
                    "kit {}: label the plate \"{}\"",
                    k.label,
                    crate::error::OWN_A_LABEL
                ));
            }
        }
    }
    prints.extend(hot_plate_lines(card, &kits));
    // Each root plate's label (spec §5c *Root mode*, "Label"): the default
    // label, or the plain label under `--root-label-set-id`.
    for k in kits.iter().filter(|k| k.role == Role::Creator) {
        for x in &card.roots {
            let id = card.root_label_set_id.then_some(card.set_id.as_str());
            prints.push(format!(
                "kit {}: label root {}'s plate \"{}\"",
                k.label,
                x.n,
                crate::error::root_plate_label(x.n, id)
            ));
        }
    }
    // Spec §5c: two lists name the same seed when they give the same letter,
    // or, for a shared letter, the same `letter#fingerprint`.
    let shared = card.shared_letters();
    let same_seed = |x: &SeedRef, y: &SeedRef| names_same_seed(&shared, x, y);
    let mut seen: Vec<SeedRef> = Vec::new();
    for (a, ra) in roles.iter().enumerate() {
        for s in ra.seeds() {
            if seen.iter().any(|t| same_seed(t, s)) {
                continue;
            }
            if roles
                .iter()
                .skip(a + 1)
                .any(|rb| rb.seeds().any(|t| same_seed(t, s)))
            {
                prints.push(format!(
                    "seed {s} is in two kits: each copy is a theft target"
                ));
                seen.push(*s);
            }
        }
    }
    // The hot child's own ms1 plate in two kits is a theft target as well
    // (architect 227-M-1, 2026-11-22): a warning, nothing refused.
    if let Some(h) = card.hot {
        if roles.iter().filter(|r| r.lists_hot()).count() >= 2 {
            prints.push(format!(
                "hot child {} is in two kits: each copy is a theft target",
                h.child_text()
            ));
        }
    }
    for (label, line) in &heir_notes.other_rows {
        prints.push(format!("kit {label}: {line}"));
    }
    let checks = card.seat_checks();
    for x in &extras {
        let sc = checks
            .as_ref()
            .and_then(|c| c.get(usize::from(x.seat)))
            .map(String::as_str);
        let root = card
            .roots
            .iter()
            .find(|r| r.letters.iter().any(|(l, _)| *l == x.seed.letter))
            .map(|r| r.n)
            .or_else(|| {
                card.later_card_roots
                    .iter()
                    .find(|(_, ls)| ls.contains(&x.seed.letter))
                    .map(|(n, _)| *n)
            });
        prints.push(x.label_in_root_run(&card.set_id, sc, root));
        prints.push(x.placement(card.stored_with_covers_every_seat(&extras, x)));
    }
    prints.push(format!(
        "{} + {}",
        n_of(
            kits.iter().map(|k| k.plates().len()).sum::<usize>(),
            "kit mk1 plate"
        ),
        n_of(extras.len(), "extra plate")
    ));
    prints.push(
        if card.rooted() {
            NEVER_STORE_ROOT
        } else {
            NEVER_STORE
        }
        .to_owned(),
    );
    if kits.len() == 1 {
        prints.push(ONLY_CREATOR_KIT.to_owned());
    }
    let mut by_seed: Vec<SeedRef> = Vec::new();
    for x in &extras {
        if !by_seed.contains(&x.seed) {
            by_seed.push(x.seed);
        }
    }
    for l in &by_seed {
        let others: Vec<String> = creator
            .seeds()
            .filter(|s| !same_seed(s, l))
            .map(|s| format!("SEED_{s}"))
            .collect();
        // On a card whose only seed is L there is no other seed to give, and
        // `mr verify` refuses `--seeds ""`: the command leaves `--seeds` and
        // its value out (Build impact (15)).
        let seeds = if card.only_seed().is_some() {
            String::new()
        } else {
            " --seeds -".to_owned()
        };
        let at_prompt = if card.only_seed().is_some() {
            String::new()
        } else {
            format!(" (at its seeds prompt, {})", others.join(","))
        };
        prints.push(format!(
            "for seed {l}: run `mr verify {} --network {}{seeds} --keys {}`{at_prompt} before storing them ({}), and check each seat it prints against the plate's label",
            crate::guard::CARD_PLACEHOLDER,
            card.network,
            crate::guard::EXTRA_PLATE_VALUES,
            crate::guard::EXTRA_PLATE_NOTE
        ));
    }

    // Warnings.
    warnings.extend(hot_parent_warnings(card, roles)?);
    // The hot child's own plate sits outside the bag (spec §5c *Heir card
    // modes*, r109 I-3), and an heir holding it can spend the cheap hot
    // wallet today in every card mode, open included (journeys r5 J6).
    if let Some(h) = card.hot {
        for r in roles.iter().filter(|r| r.lists_hot()) {
            // Only a sealed heir has a bag (spec §5c, *default*: the PR 31
            // build's review N-2). An heir of a card with no modes set (a
            // library caller's) is open, as it behaves (PR 43 review r1
            // M-2); a role that is no heir is not warned of.
            let mode = card.card_mode(r).or_else(|| {
                (r.role == Role::Heir && card.heir_modes.is_none()).then_some(CardMode::Open)
            });
            if let Some(m) = mode {
                warnings.push(format!(
                    "heir {}'s kit holds hot child {}: it can watch and spend the cheap hot wallet{}",
                    r.name,
                    h.child_text(),
                    if m == CardMode::Sealed {
                        " without opening the bag"
                    } else {
                        ""
                    }
                ));
            }
        }
    }
    warnings.extend(no_cold_owner_key(card, roles)?);
    if let Some(set) = card.seeds {
        for s in &set.seeds {
            if s.child_of().is_some() {
                continue;
            }
            let r = SeedRef {
                letter: s.letter(),
                fingerprint: Some(s.master_fingerprint()),
            };
            if !roles.iter().any(|ro| ro.lists(&r)) {
                warnings.push(format!("seed {} is in no kit", letter_char(s.letter())));
            }
        }
    }
    warnings.extend(creator_refuges.iter().map(|x| x.text.clone()));
    Ok(Kits {
        kits,
        extras,
        prints,
        warnings,
        admitted: card.heir_holds_hot_path.then_some(heir_notes.admitted),
    })
}

/// The refusal of a role that lists `hot` on a card with no hot child (spec
/// §5c; on an addendum, J1 build addendum STOP 2 and review r1 I-1, I-2; r2
/// I-1: a creator's role that lists only `hot` has its own tail).
fn hot_role_error(card: &KitCard, r: &RoleDecl) -> Error {
    let why = if card.addendum_seats.is_some() {
        if r.role == Role::Creator {
            format!(
                "`{}`: `hot` names no hot child on an addendum, which cannot change the hot seat: leave `hot` out of this role; when `hot` is all the creator lists, make creator a participant who holds a seed of this card (that participant's one `--role`) and leave `{}` out",
                r.name, r.name
            )
        } else {
            format!(
                "`{}`: `hot` names no hot child on an addendum, which cannot change the hot seat: leave `hot` out of this role, or the role out when `hot` is all it lists",
                r.name
            )
        }
    } else {
        "`hot` names no hot child: this run has no `--hot-child`".to_owned()
    };
    Error::RoleGrammar {
        token: r.text(),
        why,
    }
}

/// Whether two `SeedRef`s name one seed (spec §5c): the same letter and,
/// when the letter is shared, the same fingerprint.
fn names_same_seed(shared: &BTreeSet<u8>, x: &SeedRef, y: &SeedRef) -> bool {
    x.letter == y.letter && (!shared.contains(&x.letter) || x.fingerprint == y.fingerprint)
}

fn check_roles(card: &KitCard, roles: &[RoleDecl]) -> Result<(), Error> {
    // On an addendum a role that lists `hot` is refused first, whatever else
    // the roles hold (J1 build addendum STOP 2; FOLLOWUPS
    // `mr-fold-j1-addendum-r2-creator-hot-only`: its leg gives two creators,
    // one of them listing only `hot`, and expects this line).
    if card.addendum_seats.is_some() && card.hot.is_none() {
        if let Some(r) = roles.iter().find(|r| r.lists_hot()) {
            return Err(hot_role_error(card, r));
        }
    }
    // The refusals run in this order (spec §5c *Role grammar and refusal
    // order*): a duplicate or missing creator, a creator's name with another
    // token, then one name and token given twice.
    let creators: Vec<&RoleDecl> = roles.iter().filter(|r| r.role == Role::Creator).collect();
    match creators.len() {
        0 => return Err(Error::NoCreator),
        1 => {}
        _ => {
            return Err(Error::RoleDuplicate(format!(
                "two creators, {} and {}: one role is the creator",
                creators[0].name, creators[1].name
            )));
        }
    }
    // The creator is one person, who holds no other role (spec §5c *One
    // person, several roles*, W-14 stage 2 open point (i)): a name with a
    // `creator` value and a value of another token is refused, <role> the
    // first other token that name takes in `--role` order.
    let a = creators[0];
    if let Some(other) = roles
        .iter()
        .find(|b| b.name == a.name && b.role != Role::Creator)
    {
        let n = &a.name;
        return Err(Error::RoleDuplicate(format!(
            "role {n}={}: {n} is the creator, and the creator holds no other role: give {n} one `--role` value, `{}` with every seed {n}'s kit holds, or, when `--root` or `--root-letters` lets {n} regrow a spending path of every refuge, `{}`",
            other.role.token(),
            crate::shell::word(&format!("{n}=creator:LETTERS")),
            crate::shell::word(&format!("{n}=creator"))
        )));
    }
    // Two values for one name and one token are refused (spec §5c): a name
    // may take one value per token, each with its own letters.
    for (i, a) in roles.iter().enumerate() {
        if roles[..i]
            .iter()
            .any(|b| b.name == a.name && b.role == a.role)
        {
            return Err(Error::RoleDuplicate(format!(
                "two `--role` values for {} as {}: list every letter in one value",
                a.name,
                a.role.token()
            )));
        }
    }
    let shared = card.shared_letters();
    let held_entry = card.bundle.iter().any(|e| {
        matches!(
            e,
            BundleEntry::Account {
                seed: AccountSeed::Held,
                ..
            }
        )
    });
    for (role_index, r) in roles.iter().enumerate() {
        for l in &r.listed {
            let s = match l {
                Listed::Hot => {
                    if card.hot.is_none() {
                        return Err(hot_role_error(card, r));
                    }
                    continue;
                }
                Listed::Seed(s) => s,
            };
            if let Some(h) = card.hot.or(card.chain_hot) {
                if h.seat.is_some() && s.letter == h.child_letter {
                    let (name, letter, child, parent) = (
                        r.name.clone(),
                        letter_char(s.letter),
                        h.child_text(),
                        letter_char(h.parent),
                    );
                    return Err(if card.hot.is_none() {
                        Error::RoleChildLetterAddendum {
                            name,
                            letter,
                            child,
                            parent,
                        }
                    } else {
                        Error::RoleChildLetter {
                            name,
                            letter,
                            child,
                            parent,
                        }
                    });
                }
            }
            if s.fingerprint.is_none() && shared.contains(&s.letter) {
                let seats: Vec<u8> = (0..card.n())
                    .filter(|&i| {
                        card.hot_seat() != Some(i) && card.seats[usize::from(i)].letter == s.letter
                    })
                    .collect();
                return Err(Error::RoleSharedLetterBare {
                    name: r.name.clone(),
                    letter: letter_char(s.letter),
                    seats: seats_text(&seats),
                });
            }
            // A letter that fills a cold seat, written `L#fp`, is used only
            // when a seat of that letter has that fingerprint (spec §5c, the
            // role grammar): the hot parent, a bundle entry or a `held`
            // entry never admits a fingerprint no seat of the letter has.
            let seated = (0..card.n()).any(|i| {
                card.hot_seat() != Some(i)
                    && card.chain_hot.and_then(|h| h.seat) != Some(i)
                    && card.seats[usize::from(i)].letter == s.letter
            });
            // The hot child's parent (on an addendum too) and a bundle
            // entry's letter are named by the card though they may fill no
            // cold seat.
            let named = card.hot.is_some_and(|h| h.parent == s.letter)
                || card.chain_hot.is_some_and(|h| h.parent == s.letter)
                || card.bundle.iter().any(|e| {
                    matches!(e, BundleEntry::Account { seed: AccountSeed::Letter { letter, .. }, .. } if *letter == s.letter)
                });
            // A letter that fills no cold seat but that the card names (the
            // hot child's parent, on an addendum too, a bundle entry's
            // letter, a seed a `held` entry covers) is written bare: no
            // seat's fingerprint confirms `L#<8 hex>` on it (spec §5c, the
            // role grammar). A letter nothing on the card names falls through
            // to the unused-letter refusal below, which lists the letters the
            // seats use.
            if !seated && s.fingerprint.is_some() && (named || held_entry) {
                return Err(Error::ListedFingerprintNoSeat {
                    name: r.name.clone(),
                    seed: s.to_string(),
                    letter: letter_char(s.letter),
                });
            }
            let used = (0..card.n()).any(|i| {
                card.hot_seat() != Some(i) && {
                    let t = card.seat_seed(i);
                    t.letter == s.letter
                        && (s.fingerprint.is_none()
                            || card.seats[usize::from(i)].fingerprint == s.fingerprint)
                }
            }) || (!seated && named);
            if !used && (seated || !held_entry) {
                // The letters the seats use, each once, in seat order
                // (errata E52 R2-39).
                let mut used: Vec<char> = Vec::new();
                for i in (0..card.n()).filter(|&i| card.hot_seat() != Some(i)) {
                    let c = letter_char(card.seat_seed(i).letter);
                    if !used.contains(&c) {
                        used.push(c);
                    }
                }
                return Err(Error::ListedLetterUnused {
                    name: r.name.clone(),
                    seed: s.to_string(),
                    used: used
                        .iter()
                        .map(char::to_string)
                        .collect::<Vec<_>>()
                        .join(", "),
                });
            }
        }
        // One seed listed twice in one role is refused, at the later item,
        // after this role's per-item refusals.
        for (j, item) in r.listed.iter().enumerate() {
            let Listed::Seed(seed) = item else { continue };
            if let Some(i) = r.listed[..j].iter().position(
                |prev| matches!(prev, Listed::Seed(first) if names_same_seed(&shared, first, seed)),
            ) {
                return Err(Error::RoleDuplicate(format!(
                    "`--role` value {}: item {} of the letters names the same seed as item {}; write `--role NAME=ROLE[:LETTERS]`",
                    role_index + 1,
                    j + 1,
                    i + 1
                )));
            }
        }
    }
    if let Some(h) = card.hot.or(card.chain_hot) {
        if let Some(r) = roles
            .iter()
            .find(|r| r.role.is_heir_kind() && r.lists_letter(h.parent))
        {
            return Err(hot_parent_heir(r, h.parent, h.seat.is_some()));
        }
    }
    for i in 0..card.n() {
        if card.hot_seat() == Some(i) || card.chain_hot.is_some_and(|h| h.seat == Some(i)) {
            continue;
        }
        let s = card.seat_seed(i);
        if !roles.iter().any(|r| r.lists(&s)) {
            return Err(Error::SeatUnlisted(s.to_string()));
        }
    }
    if let Some(h) = card.hot {
        if !roles.iter().any(|r| r.lists_letter(h.parent)) {
            return Err(Error::HotParentUnlisted(letter_char(h.parent)));
        }
    }
    Ok(())
}

/// The refusal of an heir role that lists the hot child's parent (spec §5c,
/// r22 I2).
fn hot_parent_heir(r: &RoleDecl, parent: u8, hot_seat: bool) -> Error {
    let p = letter_char(parent);
    Error::HotParentHeir {
        name: r.name.clone(),
        parent: p,
        reason: if hot_seat {
            "that heir would hold the hot path through the parent".into()
        } else {
            format!(
                "seed {p} would be a BIP-85 root in an heir's kit, which holds the cheap hot wallet today (§1a)"
            )
        },
    }
}

/// The hot-child parent's role rules (spec §5c, r22 I2, r23 M8, N6), as
/// `create` runs them before the history check (FOLLOWUPS
/// `mr-m13a-history-wiring`: the parent checks come first): refused when an
/// heir role lists the parent ([`Error::HotParentHeir`], its reason by
/// whether the child fills a hot seat), then when no role lists it
/// ([`Error::HotParentUnlisted`]). The kit builder runs the same rules.
pub fn check_hot_parent_roles(roles: &[RoleDecl], parent: u8, hot_seat: bool) -> Result<(), Error> {
    if let Some(r) = roles
        .iter()
        .find(|r| r.role.is_heir_kind() && r.lists_letter(parent))
    {
        return Err(hot_parent_heir(r, parent, hot_seat));
    }
    if !roles.iter().any(|r| r.lists_letter(parent)) {
        return Err(Error::HotParentUnlisted(letter_char(parent)));
    }
    Ok(())
}

struct HeirNotes {
    /// Per heir, the rows s ≥ 1 note.
    other_rows: Vec<(String, String)>,
    warnings: Vec<String>,
    /// The heirs `--heir-holds-hot-path` admitted.
    admitted: Vec<String>,
}

/// Whether the slot-0 spend-today test, rerun with the hot seat `h` held
/// beside `held` (spec §5c "Listing `hot`"), fires where the test without
/// `hot` passes: a path of slot 0 whose keys the seats hold and that is open
/// for a deposit at the tip (660 s, "within" closed), at the first
/// receivable epoch, and at `upgrade`'s epoch 0 too ("`upgrade` runs the
/// same rerun and needs the same flag, epoch 0 included, where the test
/// without `hot` passes", r39 I-1).
fn rerun_fires(card: &KitCard, held: &BTreeSet<u8>, h: u8) -> Result<bool, Error> {
    let mut with = held.clone();
    with.insert(h);
    // Per shape, against that shape's own slot 0 (spec §6 *Per shape*).
    for v in card.views() {
        for e in guard::first_epochs(v.ev, &card.ctx)? {
            if !spends_today(card, &v, held, e, 0)? && spends_today(card, &v, &with, e, 0)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether an heir role that does not list `hot` would get no `hot`
/// suggestion (spec §7 `create` L6286, owner ruling 2026-09-29): its role
/// with `hot` would hold every seat (r21 N4), or its rerun fires where the
/// test without `hot` passes (r40 M-1).
fn heir_no_hot_suggestion(card: &KitCard, r: &RoleDecl) -> Result<bool, Error> {
    let Some(h) = card.hot_seat() else {
        return Ok(false);
    };
    if r.role != Role::Heir {
        return Ok(false);
    }
    let mut held = card.covered(r);
    held.remove(&h);
    let mut with = held.clone();
    with.insert(h);
    if card.holds_every_seat(&with) {
        return Ok(true);
    }
    rerun_fires(card, &held, h)
}

/// The heir tests (spec §5c), run **per check** across every heir role
/// (errata E37, RB R0 r1 m-6): the every-seat rule over every heir, then the
/// spend-today test without `hot` over every heir, then every `hot` rerun,
/// so a refusal the flag cannot override is never hidden behind one it
/// can, and the refusal reported depends on role order only among heirs
/// that fail the same check.
fn heir_tests(card: &KitCard, roles: &[RoleDecl]) -> Result<HeirNotes, Error> {
    let mut out = HeirNotes {
        other_rows: Vec::new(),
        warnings: Vec::new(),
        admitted: Vec::new(),
    };
    let heirs: Vec<&RoleDecl> = roles.iter().filter(|r| r.role.is_heir_kind()).collect();
    for r in &heirs {
        if card.holds_every_seat(&card.covered(r)) {
            return Err(Error::HeirEverySeat(r.name.clone()));
        }
        for (e, v) in card.chain_views().iter().enumerate() {
            if v.seats().is_subset(&card.chain_held(e, r, true)) {
                return Err(Error::HeirEverySeat(r.name.clone()));
            }
        }
    }
    // Only the role token `hot` is set aside (r22 I2).
    let held_of = |r: &RoleDecl| {
        let mut held = card.covered(r);
        if let Some(h) = card.hot_seat() {
            if !card.hot.is_some_and(|x| r.lists_letter(x.parent)) {
                held.remove(&h);
            }
        }
        held
    };
    for r in &heirs {
        let held = held_of(r);
        let views = card.views();
        if !held.is_empty() {
            // Per shape, against that shape's own slot 0 (spec §6 *Per shape*;
            // §5c: "the heir never holds a path that spends today"); a shape's
            // path names card seats.
            for v in &views {
                let first = first_epoch(card, v)?;
                if spends_today(card, v, &held, first, 0)? {
                    let keys = spending_seats(card, v, &held, first, 0)?;
                    return Err(Error::HeirSpendsToday {
                        name: r.name.clone(),
                        epoch: first,
                        path: spending_keys(card, v, &held, first, 0)?,
                        seat_map: seat_map_clause(card, &r.name, &keys),
                    });
                }
            }
        }
        // The cards given, live then retired (spec §5c, errata E96, E100): each
        // shape read through its own card's seats, at its own first receivable
        // epoch; an heir who holds no seat on the new card is read too.
        for (e, v) in card.chain_views().iter().enumerate() {
            let held = card.chain_held(e, r, false);
            if held.is_empty() {
                continue;
            }
            // No receivable epoch at the tip (sw1122c, closed unreachable 2026-12-07): epochs run
            // out only when an after() lock leaves its range (a time lock past 2038-01-19,
            // MAX_ABSOLUTE_LOCKTIME; a height lock past block 499,999,999), so no card built
            // today reaches this skip.
            let Some(first) =
                v.ev.try_first_receivable_epoch(card.ctx.tip, card.ctx.lead)?
            else {
                continue;
            };
            if spends_today(card, v, &held, first, 0)? {
                return Err(Error::HeirSpendsToday {
                    name: r.name.clone(),
                    epoch: first,
                    path: spending_keys(card, v, &held, first, 0)?,
                    seat_map: format!(" (card {})", card.chain_shapes[e].digest),
                });
            }
        }
        if held.is_empty() {
            continue;
        }
        for v in &views {
            let first = first_epoch(card, v)?;
            if card.ctx.verb == Verb::Upgrade
                && first > 0
                && !spend_slots(card, v, &held, 0..1, &[0])?.is_empty()
            {
                out.warnings.push(format!(
                    "heir {}: the heir's kit spends the funds at (0, 0) today: sweep them",
                    r.name
                ));
            }
            let rows = spend_slots(card, v, &held, 1..v.ev.slot_count(), &[first])?;
            if !rows.is_empty() {
                out.other_rows.push((
                    r.label(roles),
                    card.tagged(
                        v.k,
                        format!(
                            "as of tip {}, this kit spends deposits at {} today",
                            crate::tip::fmt_int(i128::from(card.ctx.tip.height)),
                            slots_text(&rows)
                        ),
                    ),
                ));
            }
        }
    }
    // Listing `hot` (owner ruling 2026-09-29, "Require a flag"): the slot-0
    // test rerun with the hot seat held, deciding only where the test above
    // passed (at `upgrade`'s epoch 0 as well as the first receivable epoch).
    if let Some(h) = card.hot_seat() {
        for r in heirs
            .iter()
            .filter(|r| r.role == Role::Heir && r.lists_hot())
        {
            let held = held_of(r);
            if !held.contains(&h) && rerun_fires(card, &held, h)? {
                if !card.heir_holds_hot_path {
                    return Err(Error::HeirHotPath {
                        name: r.name.clone(),
                    });
                }
                out.admitted.push(r.name.clone());
            }
        }
    }
    Ok(out)
}

/// What the hot path's notes say at the first receivable epoch (spec §5c
/// "Listing `hot`", r41 M-1, r42 M-1): `None` on a card with no `--hot`;
/// else the `upgrade` lead (open at (0, 0)) and the body: `"at slots <s…>,
/// every deposit there"`, or, when that list is empty, `"at slot 0 <after N
/// days | from <date>> for a deposit at tip <height>"` with its
/// parenthetical.
struct HotPhrase {
    lead: bool,
    body: String,
}

fn hot_phrase(card: &KitCard, hot_slots: &[usize]) -> Result<Option<HotPhrase>, Error> {
    let Some(h) = card.hot_seat() else {
        return Ok(None);
    };
    // The hot seat's own shape (it sits in one shape only): on a card of
    // several shapes the body names it.
    let v = hot_view(card, h);
    let lead = card.ctx.verb == Verb::Upgrade
        && !spend_slots(card, &v, &BTreeSet::from([h]), 0..1, &[0])?.is_empty();
    let body = if hot_slots.is_empty() {
        // A hot key in no key-only branch (a template the hot-seat test
        // refuses at `create`) has no hot path of its own to name.
        match slot0_opening(card, &v, h)? {
            Some(b) => b,
            None => return Ok(None),
        }
    } else {
        format!("at {}, every deposit there", slots_text(hot_slots))
    };
    let body = if card.more_shapes.is_empty() {
        body
    } else {
        format!("in shape {}, {body}", v.k)
    };
    Ok(Some(HotPhrase { lead, body }))
}

/// `"at slot 0 <after N days | from <date>> for a deposit at tip <height>"`,
/// with its parenthetical (spec §5c L3784-3806): the hot branch's opening
/// at slot 0 of the first receivable epoch for a deposit at the tip, the
/// latest of its locks (a relative lock counted from the deposit, an
/// absolute one at its height or time). The path is the one the hot seat
/// alone signs that opens earliest at 660 s; its own opening is printed at 9
/// minutes a block (E35, r50 M-2). `"from <date>"` when an absolute lock is
/// later than the tip and at least as late as the tip plus the relative
/// lock, if any (E35); else `"after N days"`, N the relative lock. N, M and a
/// height's date at 9 minutes a block, rounded down; a time lock at its own
/// date; a time `older` from its seconds.
fn slot0_opening(card: &KitCard, v: &View, h: u8) -> Result<Option<String>, Error> {
    let tip = card.ctx.tip;
    let first = first_epoch(card, v)?;
    let hot_only = v.local(&BTreeSet::from([h]));
    let path =
        v.ev.member_leaf_paths(first, 0)?
            .into_iter()
            .filter(|p| p.keys == hot_only)
            .min_by_key(|p| {
                let axis = crate::paths::axis_of(&p.locks);
                let t = crate::paths::tip_on(axis, tip);
                crate::paths::opening(&p.locks, axis, crate::paths::Rate::Slow, tip).at(t) - t
            });
    let tip_text = format!(
        "for a deposit at tip {}",
        crate::tip::fmt_int(i128::from(tip.height))
    );
    let Some(p) = path else {
        return Ok(None);
    };
    // The relative lock that sets the wait: its seconds and, when it is a
    // block `older()`, its block count (spec §17 row 11); a block lock wins
    // a tie with a time lock.
    let mut rel: Option<(i128, Option<i128>)> = None;
    let larger = |a: Option<(i128, Option<i128>)>, b: (i128, Option<i128>)| match a {
        Some(a) if (a.0, a.1.is_some()) >= (b.0, b.1.is_some()) => a,
        _ => b,
    };
    // The latest absolute lock: its unix time and, for a height lock, the
    // height (printed as a date band, W-14 stage 2).
    let mut abs: Option<(i128, Option<i128>)> = None;
    for l in &p.locks {
        let v = i128::from(l.value);
        match l.kind {
            LockKind::Blocks => {
                let s = v * crate::paths::Rate::Fast.seconds();
                rel = Some(larger(rel, (s, Some(v))));
            }
            LockKind::Seconds => {
                let s = 512 * v;
                rel = Some(larger(rel, (s, None)));
            }
            LockKind::Height => {
                let a = crate::tip::height_time_i128(v, tip);
                if abs.is_none_or(|(x, _)| a > x) {
                    abs = Some((a, Some(v)));
                }
            }
            LockKind::Time => {
                if abs.is_none_or(|(x, _)| v > x) {
                    abs = Some((v, None));
                }
            }
        }
    }
    let t = i128::from(tip.time);
    Ok(Some(match (abs, rel) {
        (Some((a, height)), r) if a >= t + r.map_or(0, |x| x.0) && a > t => {
            let paren = match r {
                Some(m) => format!(
                    " (from then, every deposit to this epoch's slot 0 {} after it)",
                    rel_wait_text(m)
                ),
                None => " (every deposit to this epoch's slot 0 from then)".to_owned(),
            };
            let from = match height {
                Some(h) => format!(
                    "block {} ({})",
                    crate::tip::fmt_int(h),
                    crate::tip::band_text(h, tip)
                ),
                None => crate::tip::format_date_i128(a),
            };
            format!("at slot 0 from {from} {tip_text}{paren}")
        }
        (_, Some(m)) if m.0 > 0 => {
            format!("at slot 0 after {} {tip_text}", rel_wait_text(m))
        }
        _ => format!("at slot 0 now {tip_text}"),
    }))
}

/// A relative wait of the hot child's kit note: a block `older()` prints
/// its block count and range (spec §17 row 11), a time `older()` its days.
fn rel_wait_text((seconds, blocks): (i128, Option<i128>)) -> String {
    match blocks {
        Some(b) => crate::hot::blocks_wait_text(b),
        None => crate::hot::days_text(seconds),
    }
}

/// A sealed or executor-mode heir's own-seat check on a card without
/// fingerprints (whole-round review r1 B I1): the cardless `--seat-lines`
/// run, which needs neither the card nor the mk1 plates (spec §7 `verify`,
/// §5c *Heir card modes*); `executor` names the executor in executor mode.
fn closed_own_seat_note(network: Network, executor: Option<&str>) -> String {
    let without = match executor {
        Some(x) => format!("without the card and the mk1 plates, which are with executor {x}"),
        None => "without opening the bag".to_owned(),
    };
    format!(
        "your own seat is checked {without}, by this kit's seat-key lines below: `mr verify --network {network} --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED), THEIR_OWN_SEED your seed's words or its ms1 plate and THEIR_KIT_SEAT_LINES a file holding this kit's \"seat key:\" lines; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds"
    )
}

#[allow(clippy::too_many_arguments)]
fn kit_notes(
    card: &KitCard,
    r: &RoleDecl,
    roles: &[RoleDecl],
    ms1: &[Ms1Plate],
    extras: &[ExtraPlate],
    other_rows: &[(String, String)],
    hot_slots: &[usize],
    hot_path_needed: bool,
) -> Result<Vec<String>, Error> {
    let mode = card.card_mode(r);
    let mut notes = vec![
        format!("set id {}", card.set_id),
        digest_line(card, mode.as_ref().and_then(CardMode::executor)),
    ];
    // The first card's kit notes of a `--root` run (spec §7 `create` *Root
    // mode: kits*) stand in the creator's kit.
    let root_creator = r.role == Role::Creator && !card.roots.is_empty();
    if root_creator {
        // "in the notes before the first `mr child` line" (spec §5c *Root
        // mode*): the notes' first line after the set id and the digest.
        notes.push(crate::error::HISTORY_OFF_LINE.to_owned());
    }
    let closed = mode.as_ref().is_some_and(CardMode::closed);
    if card.run_lines {
        // A sealed heir's re-mint lines are on the sheet in its bag, an
        // executor-mode heir's in its executor's kit (spec §7 `create`).
        notes.extend(run_lines(card, r, !closed, hot_path_needed)?);
    }
    // Spec §5c (journeys r6 R6-1): the `--seat-check` values of the
    // untied-possible seats this kit holds no seed for; a sealed heir's
    // are on its bag sheet, and an executor-mode heir's kit, with no card,
    // has none.
    let values = if closed {
        Vec::new()
    } else {
        seat_check_values(card, r)
    };
    let has_values = !values.is_empty();
    notes.extend(values);
    let holds_seed = ms1.iter().any(|p| matches!(p, Ms1Plate::Seed(_)));
    // Spec §1a (r113 M-4): the card counts only when it carries a
    // fingerprint, or a Pubkeys TLV xpub, of a seat the kit's seeds fill
    // (the hot seat through the parent; the child's own words have no
    // passphrase of their own).
    let filled = card.seed_filled(r);
    // Per the kit's own seats (whole-diff review M-1): a seat whose
    // fingerprint is 00000000 carries none.
    let zero = Fingerprint::from([0u8; 4]);
    let card_counts = filled.iter().any(|&i| {
        let s = &card.seats[usize::from(i)];
        s.keyed || (card.fingerprints && s.card_fingerprint.or(s.fingerprint) != Some(zero))
    });
    let mut card_note = false;
    if holds_seed {
        match &mode {
            Some(CardMode::Sealed) if card_counts => {
                notes.push(SEALED_PASSPHRASE_NOTE.to_owned());
            }
            Some(CardMode::Sealed | CardMode::Executor(_)) if !filled.is_empty() => {
                notes.push(SEAT_KEY_PASSPHRASE_NOTE.to_owned());
            }
            Some(CardMode::Sealed | CardMode::Executor(_)) => {}
            Some(CardMode::Open) | None => {
                if card_counts {
                    notes.push(PASSPHRASE_TEST_NOTE.to_owned());
                    card_note = true;
                }
            }
        }
        // Spec §1a (journeys r7 R7-2, review r233 M-5): each value's wallet
        // half hashes this kit's own seeds' keys too, so with the plates of
        // the seats it holds no seed for (every open kit holds them) the
        // values test the passphrase; a card note above names the test
        // already.
        if has_values && !card_note {
            notes.push(SEAT_CHECK_PASSPHRASE_NOTE.to_owned());
        }
    }
    // Spec §6 (journeys r6 J4 §5): without fingerprints rule (e) cannot
    // apply, so a wrong minted letter leaves a co-signer's or heir's seed
    // no seat.
    // Spec §5c ("each co-signer and open heir whose seed fills a seat"),
    // §5d *Kit sheets of a later card*: a later card's main ms1 list leaves
    // out a kept seed's plate, but the role still holds that seed.
    let seeded = holds_seed || (card.later.is_some() && !closed && !filled.is_empty());
    if !card.fingerprints && seeded && (r.kind() == Role::Cosigner || r.role.is_heir_kind()) {
        notes.push(NOFP_LETTER_NOTE.to_owned());
        // Nor does a seed confirm its seat there: the holder's device
        // record does (journeys r7 R7-16: a co-signer's own check failed,
        // and his kit never said what it needs). That check reads the card
        // and the kit's mk1 plates, so it is for a holder who has them
        // loose: a co-signer and an open heir. A sealed heir's are in the
        // bag, and an executor-mode heir's with the executor: their kits
        // name the cardless `--seat-lines` run instead, which checks the
        // seed against the seat-key line `create` printed (spec §7 `verify`,
        // §5c *Heir card modes*, §6; whole-round review r1 B I1).
        let own: Vec<u8> = card
            .covered(r)
            .into_iter()
            .filter(|&i| card.hot_seat() != Some(i))
            .collect();
        if let (false, Some(m)) = (own.is_empty(), mode.as_ref().filter(|m| m.closed())) {
            notes.push(closed_own_seat_note(card.network, m.executor()));
        } else {
            // A new seat whose plate the kit gets is confirmed by that plate,
            // and one key is never given twice.
            let plated = own_new_seats(card, r);
            for &i in own
                .iter()
                .filter(|i| !card.unused.contains(i) && !plated.contains(i))
            {
                notes.push(format!(
                    "your own seat is confirmed only by your device record: export it from your signer at {} (the `[fingerprint/path]xpub` record your signer gives) and give it to `mr verify` with `--keys`, beside this kit's mk1 plates{}",
                    card.seat_path(i)?,
                    if card.later.is_some() {
                        // An earlier later card's sheet can have given it.
                        "; where the kit has that seat's own mk1 plate, give the plate and no record"
                    } else {
                        ""
                    }
                ));
            }
        }
        // The check line, as the creator's block gives it (re-check r1 M-5;
        // FIXLIST R7-16), ending in THEIR_KIT_SEAT_CHECKS, the record
        // printed only where the kit's notes give no value, as §6's closing
        // checklist gives that holder's command (spec §5c, spec PR 67 (10)'s
        // kept changes, review r258 M-6, r260 M-7: a kit value confirms the
        // holder's seat as the device record does, journeys r8 R8-5).
        if !own.is_empty() && !closed && (card.addendum || card.later.is_some()) {
            // Spec §5d *Kit notes and pages* (Build impact (35)): on a
            // later card the line names the parent and every other card of
            // this set in the kit; the record where today's rule prints it.
            notes.push(crate::chain_text::addendum_check_line(
                card.network,
                !kit_gives_values(card, r) && !own_seats_plated(card, r),
            ));
        } else if !own.is_empty() && !closed {
            let record = !kit_gives_values(card, r);
            notes.push(format!(
                "your check: `mr verify {} --network {} --seeds - --keys THEIR_KIT_MK1_PLATES {}THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED), {} being this card's strings, THEIR_OWN_SEED your seed's words or its ms1 plate, THEIR_KIT_MK1_PLATES this kit's mk1 plates (one quoted value each){} and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds",
                crate::guard::CARD_PLACEHOLDER,
                card.network,
                if record { "\"THEIR_DEVICE_RECORD\" " } else { "" },
                crate::guard::CARD_PLACEHOLDER,
                if record {
                    ", THEIR_DEVICE_RECORD your signer's record"
                } else {
                    ""
                },
            ));
        }
    }
    for s in r.seeds() {
        if let Some(seed) = card.seed(s) {
            if seed.language() != SeedLanguage::English {
                notes.extend(seeds::letter_lines(seed));
                notes.push(seeds::consent_warning(seed.position(), seed.language()));
                if card.seed_language_kept.contains(&seed.position()) {
                    notes.push(seeds::seed_language_kit_note(
                        seed.letter(),
                        seed.language(),
                    ));
                }
            }
        }
    }
    // The creator's root lines (spec §7 `create` *Root mode: kits*): the
    // root-plate notes, then the ms1 restore note only when the kit holds an
    // ms1 plate other than a root plate (the creator's `ms1` lists none of
    // her root-made letters), then the lines that follow them.
    if root_creator {
        notes.extend(root_head_notes(card, r));
    }
    // Spec §7 `create` *The ms1 restore note* (spec PR 38, §9 Q45): once
    // in every kit that holds an ms1 plate, the hot child's own included.
    // A kept hot child's plate, which a later card lists on the "if this
    // kit is new to this set" line only (b6-04), is still an ms1 plate the
    // kit holds. So is a kept seed's plate, listed on the same line alone.
    let kept_hot = r.lists_hot() && card.hot.is_some() && hot_kept(card);
    let kept_seed = new_kit_part(card, r, &[], ms1).is_some_and(|p| !p.ms1.is_empty());
    if card.ms1_restore_note && (!ms1.is_empty() || kept_hot || kept_seed) {
        notes.push(MS1_RESTORE_NOTE.to_owned());
        // The seed rehearsal line (spec §7 `create` *Root mode: kits*), in
        // every kit that holds an ms1 plate of a seed other than a root
        // plate, on every card; its reference is the kit's card mode's.
        notes.push(crate::error::seed_rehearsal_line(
            !card.roots.is_empty(),
            &rehearsal_reference(card, closed),
        ));
    }
    if root_creator {
        notes.extend(root_tail_notes(card, r, roles, extras)?);
    }
    if r.role == Role::Creator {
        if let Some(h) = card.hot {
            if let Some(fp) = h.parent_fingerprint {
                notes.push(format!(
                    "seed {}, with its passphrase, has master fingerprint {fp}",
                    letter_char(h.parent)
                ));
            }
        }
        notes.extend(card.history_notes.iter().cloned());
    }
    if r.lists_hot() && card.hot.is_some() {
        match hot_phrase(card, hot_slots)? {
            // No `--hot`: this form takes precedence (r41 M-1).
            None => notes.push("this kit's hot child spends the cheap hot wallet today".to_owned()),
            Some(ph) => {
                if ph.lead {
                    notes.push(
                        "this kit's hot child spends the hot path at (0, 0) today".to_owned(),
                    );
                }
                notes.push(format!(
                    "this kit's hot child spends the hot path {}, and the cheap hot wallet today",
                    ph.body
                ));
            }
        }
    }
    for (label, line) in other_rows {
        if *label == r.label(roles) {
            notes.push(line.clone());
        }
    }
    notes.extend(cannot_restore(card, r, roles, hot_slots)?);
    // Spec §5c *Heir card modes*: the executor's note in the heir's kit,
    // and one line per such heir in the executor's kit.
    // The recovery commands, `verify --digest` and then `export` (*default*,
    // journeys r5 R5-12(b), reviews r163 M-5, r164 M-4).
    let net = card.network;
    let verify = format!(
        "`mr verify {} --network {net} --digest {}`",
        crate::guard::CARD_PLACEHOLDER,
        card.digest
    );
    let (exec_cards, exec_gloss) = set_cards(card, SetCardsAt::Executor);
    let export_for = |seeds_of: &RoleDecl, values_of: &RoleDecl| {
        let (flag, gloss) = export_flag_gloss(&export_unconfirmed(card, seeds_of, values_of));
        format!(
            "`mr export {}{exec_cards} --network {net} --seeds - --keys {EXECUTOR_KIT_PLATES} {EXECUTOR_KIT_SEAT_CHECKS}{flag} --height HEIGHT --time TIME` ({gloss}){exec_gloss}",
            crate::guard::CARD_PLACEHOLDER
        )
    };
    if let Some(h) = mode.as_ref().and_then(CardMode::executor) {
        // The values are the executor's kit's (EXECUTOR_KIT_SEAT_CHECKS).
        let export = export_for(r, roles.iter().find(|x| x.name == h).unwrap_or(r));
        notes.push(format!(
            "the card and the plates that find this set's funds are with executor {h}: your seeds find and spend this set's funds only with that kit, or with the card of another kit and, unless the card carries every seat's xpub, its plates; with that kit, recovery is {verify}, then {export}, {card_ph} and {EXECUTOR_KIT_PLATES} the card and mk1 plates executor {h}'s kit holds for you, {EXECUTOR_KIT_SEAT_CHECKS} the `--seat-check` arguments executor {h}'s kit notes give for set {id}, each with its flag, and HEIGHT and TIME the chain tip's height and time when you run it (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)",
            card_ph = crate::guard::CARD_PLACEHOLDER,
            id = card.set_id
        ));
    }
    // An open heir's kit names its recovery too (spec §5c *Heir card
    // modes*, journeys r6 R6-15).
    if r.role.is_heir_kind() && mode == Some(CardMode::Open) {
        let card_ph = crate::guard::CARD_PLACEHOLDER;
        let keys = " --keys THEIR_KIT_MK1_PLATES";
        let glossed = format!("{card_ph} and THEIR_KIT_MK1_PLATES this kit's card and mk1 plates");
        let (flag, gloss) = export_flag_gloss(&export_unconfirmed(card, r, r));
        let (chain, chain_gloss) = set_cards(card, SetCardsAt::Kit);
        notes.push(format!(
            "to find this set's funds, run {verify} first, then `mr export {card_ph}{chain} --network {net} --seeds -{keys} THEIR_KIT_SEAT_CHECKS{flag} --height HEIGHT --time TIME` ({gloss}), {glossed}{chain_gloss}, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag, and HEIGHT and TIME the chain tip's height and time when you run it {}",
            passphrase_clause()
        ));
    }
    if r.kind() == Role::Helper {
        for heir in roles {
            if card
                .card_mode(heir)
                .is_some_and(|m| m.executor() == Some(r.name.as_str()))
            {
                let export = export_for(heir, r);
                notes.push(format!(
                    "executor for {} {}, whose kit holds seeds and no card: their recovery starts with this kit: {verify}, then {export}, {card_ph} and {EXECUTOR_KIT_PLATES} this kit's card and mk1 plates, {EXECUTOR_KIT_SEAT_CHECKS} the `--seat-check` arguments this kit's notes give for set {id}, each with its flag, THEIR_OWN_SEED the heir's seeds (one with a passphrase left out: these plates fill its seats; no `--seeds` when every seed has one, the plates still finding the funds) and HEIGHT and TIME the chain tip's height and time when it is run",
                    heir.role.holder_word(),
                    heir.label(roles),
                    card_ph = crate::guard::CARD_PLACEHOLDER,
                    id = card.set_id
                ));
            }
        }
    }
    if r.role == Role::Creator && !extras.is_empty() {
        notes.push(
            if card.rooted() {
                EXTRA_PLATES_NOTE_ROOT
            } else {
                EXTRA_PLATES_NOTE
            }
            .to_owned(),
        );
        let mut order: Vec<SeedRef> = Vec::new();
        for x in extras {
            if !order.contains(&x.seed) {
                order.push(x.seed);
            }
        }
        for l in order {
            let places: Vec<String> = extras
                .iter()
                .filter(|x| x.seed == l)
                .map(|x| match x.place {
                    Place::WithSeed(m) => format!("@{}'s with {m}", x.seat),
                    Place::OwnPlace => format!("@{}'s at a place of its own", x.seat),
                    Place::ExtrasPlace => format!("@{}'s at the extras' place", x.seat),
                })
                .collect();
            notes.push(format!("seed {l}: {}", places.join(", ")));
        }
    }
    if r.role == Role::Creator {
        // Spec §5c *Heir card modes*: one bag-serial line per sealed heir.
        for heir in roles {
            if card.card_mode(heir) == Some(CardMode::Sealed) {
                notes.push(bag_step(card, r, heir, roles)?);
            }
        }
        // Spec §5c *Heir card modes* (journeys r6 J7 §4): a seat whose only
        // plate an executor's kit holds, and §1a's note when the card's
        // own note is not already here.
        let (lines, seats) = executor_only_plates(card, roles, extras);
        notes.extend(lines);
        if !seats.is_empty() && holds_seed && !card_note {
            notes.push(executor_plates_note(&seats));
        }
        notes.extend(handout_consents(card)?);
        // Spec §7 `create` (r50 M-3, r51 M-2): the creator's ordered run.
        if card.creator_lines {
            notes.extend(
                [
                    LETTERS_DISTINCT,
                    CHOSEN_CAP,
                    SECRETS_ON_NO_PLATE,
                    STORAGE_APART,
                ]
                .map(str::to_owned),
            );
        }
    }
    // In every kit (spec §7 `create` L6471-6482), the privacy line by the
    // heir's card mode (§5c *Heir card modes*).
    notes.push(match &mode {
        Some(CardMode::Sealed) => SEALED_PRIVACY_NOTE.to_owned(),
        Some(CardMode::Executor(h)) => {
            format!("this kit alone cannot find this set's funds: the card is with executor {h}")
        }
        Some(CardMode::Open) | None => PRIVACY_NOTE.to_owned(),
    });
    for i in 0..card.n() {
        notes.push(format!(
            "seat @{i} (letter {}): origin path {}",
            letter_char(card.seats[usize::from(i)].letter),
            card.seat_path(i)?
        ));
    }
    notes.push(READ_BY_MR_NOTE.to_owned());
    if closed {
        notes.extend(seat_key_lines(card, r)?);
    }
    if let (Some(h), Some(_)) = (card.hot, card.hot_seat()) {
        if r.lists_letter(h.parent) {
            // Build readings of fold I, item (9): a kit that holds no ms1
            // plate of the parent because a root made it names the root's
            // plate.
            let holds_plate = ms1
                .iter()
                .any(|m| matches!(m, Ms1Plate::Seed(s) if s.letter == h.parent));
            let root = (!holds_plate && card.root_made.contains(&h.parent))
                .then(|| {
                    card.roots
                        .iter()
                        .find(|x| x.letters.iter().any(|(l, _)| *l == h.parent))
                })
                .flatten();
            let plate = match root {
                Some(x) => format!(
                    "root {}'s plate (seed {} is its child)",
                    x.n,
                    letter_char(h.parent)
                ),
                None => format!("seed {}'s plate", letter_char(h.parent)),
            };
            notes.push(format!(
                "{plate} alone spends the hot path (child {}): store it at least as safely as the hot device, and treat every member whose hot path is open, at once or once its lock expires, as open to a thief of that plate",
                h.child_text()
            ));
        }
    }
    for i in own_new_seats(card, r) {
        notes.push(crate::chain_text::own_new_seat_note(i));
    }
    // Spec §5d *Kit notes and pages* (fold J, slice J1, Build impact (13)):
    // before the creator's sibling lines and the block table, which end the
    // notes: AT1 or AT2; then AT53, in every kit but a sealed or
    // executor-mode heir's (a helper's without `--seeds "THEIR_SEEDS"`),
    // and AT54; then, in a co-signer's kit, AT5's lines for the seats its
    // seeds fill.
    notes.extend(card.room_line.iter().cloned());
    if card.newer_card_notes {
        if !closed {
            notes.push(crate::chain_text::at53(
                card.network,
                r.kind() == Role::Helper || r.is_seedless_creator(),
            ));
        }
        notes.push(crate::chain_text::AT54.to_owned());
    }
    if r.kind() == Role::Cosigner {
        notes.extend(
            card.at5_lines
                .iter()
                .filter(|(i, _)| filled.contains(i))
                .map(|(_, l)| l.clone()),
        );
    }
    if r.role == Role::Creator {
        notes.extend(card.sibling_notes.iter().cloned());
    }
    notes.extend(seeds::block_table());
    // Spec §5e *The later-card line on every card* (W-14 stage 1): on a
    // later card given `--root-letters` without `--root -`, right after the
    // block table, before the successor's root rehearsal line.
    if r.role == Role::Creator && !card.later_card_roots.is_empty() {
        // W-14 stage 3, section 3.4: one index line per `--root-letters`
        // value, ascending by root, right before the later-card line.
        let mut rs: Vec<&crate::chain_text::RootCardLetters> =
            card.later_card_roots.iter().collect();
        rs.sort_by_key(|(n, _)| *n);
        notes.extend(by_hand_lines(card)?);
        for (n, ls) in rs {
            notes.push(crate::error::root_index_line_later(*n, ls));
        }
        notes.push(crate::error::later_card_line(&card.later_card_roots));
    }
    // Spec §5e *The successor's root rehearsal line* (fold J slice J2): the
    // last line of each creator kit's notes.
    if r.role == Role::Creator && !card.successor_rehearsal.is_empty() {
        notes.push(crate::chain_text::successor_rehearsal_line(
            card.network,
            &card.successor_rehearsal,
        ));
    }
    // Spec §5f *Kit notes* (fold J, slice J3, Build impact (9)): after every
    // line above, in this order, each when its condition holds: AT72 in a
    // creator's kit on a card whose notes print AT53, AT52 in a co-signer's
    // kit, AT73 in every kit; <creator> the first `creator` role's name in
    // `--role` order (`check_roles` refuses a second).
    // Spec §5c *The refuges in the kit notes* (W-14 stage 2): every kit's
    // refuges block, right before the first of AT72, AT52 and AT73 that the
    // kit prints (AT73 prints in every kit whose run has a creator, so the
    // block is always here).
    notes.extend(refuges_block(card, roles, r.role == Role::Creator)?);
    if let Some(c) = roles.iter().find(|x| x.role == Role::Creator) {
        if r.role == Role::Creator && card.newer_card_notes {
            notes.push(crate::lost_text::AT72.to_owned());
        }
        if r.role == Role::Creator && refuges::others_open_later(card, roles)? {
            notes.push(crate::lost_text::yearly_move(
                card.network,
                card.views().len(),
            ));
        }
        if r.kind() == Role::Cosigner {
            let heirs: Vec<&str> = roles
                .iter()
                .filter(|x| x.role == Role::Heir)
                .map(|x| x.name.as_str())
                .collect();
            notes.push(crate::lost_text::at52(&c.name, &heirs));
        }
        notes.push(crate::lost_text::at73(&c.name));
    }
    // "in the notes before the first `mr child` line" (spec §5c *Root
    // mode*): a later card's W-REGROW text holds one (b5-03); a `--root`
    // run's creator has it already.
    if r.role == Role::Creator && !root_creator && notes.iter().any(|l| l.contains("`mr child ")) {
        notes.insert(2, crate::error::HISTORY_OFF_LINE.to_owned());
    }
    Ok(notes)
}

/// The creator's root lines that come first in the first card's kit notes
/// of a `--root` run (spec §7 `create` *Root mode: kits*): the one-root
/// print, the index line, the T8 line and the root rehearsal line of each
/// root, "export each root child's key with no passphrase", and the
/// root-plate note of each root.
fn root_head_notes(card: &KitCard, r: &RoleDecl) -> Vec<String> {
    use crate::error;
    let net = card.network.to_string();
    let mut out = Vec::new();
    // The one-root print, with one root every one of whose letters the
    // creator lists (the report's condition).
    for x in card.roots.iter().filter(|_| card.roots.len() == 1) {
        if (0..16u8)
            .filter(|l| r.lists_letter(*l))
            .all(|l| x.letters.iter().any(|(m, _)| *m == l))
        {
            out.push(error::one_root_line(x.n));
        }
    }
    for x in &card.roots {
        out.push(error::root_index_line(x.n, &x.named, &x.letters, &x.date));
    }
    // Each root's T8 line and rehearsal line name its mask letters (spec §7
    // `create` *Root mode: day-0 checks*, *Root mode: kits*; W-14 stage 1).
    let letters = |x: &KitRoot| {
        crate::chain_text::letters_csv(&x.letters.iter().map(|(l, _)| *l).collect::<Vec<u8>>())
    };
    for x in &card.roots {
        match &card.root_record {
            // `verified yes`: not printed; `verified no`: ST-RR-07.
            Some(v) => {
                if !v.get(x.n - 1).copied().unwrap_or(false) {
                    out.push(error::rr_not_verified(x.n));
                }
            }
            None => out.push(error::t8_line(x.n, &net, &letters(x))),
        }
    }
    for x in &card.roots {
        out.push(if card.root_record.is_some() {
            error::rr_root_rehearsal_line(x.n, &net, &letters(x))
        } else {
            error::root_rehearsal_line(x.n, &net, &letters(x))
        });
    }
    out.push(if card.root_record.is_some() {
        error::EXPORT_PASSPHRASE_AS_MADE.to_owned()
    } else {
        error::EXPORT_NO_PASSPHRASE.to_owned()
    });
    for x in &card.roots {
        out.push(error::root_plate_note(x.n));
    }
    out
}

/// The seed rehearsal line's `<REFERENCE>` for a kit by its card mode (spec
/// §7 `create` *Root mode: kits*): a kit that holds its card loose (the
/// creator, a co-signer, an open heir) is checked against the card, a sealed
/// or executor-mode heir's (`closed`) against its own seat-key lines; on a
/// card without fingerprints the loose kit exports the seat's record.
fn rehearsal_reference(card: &KitCard, closed: bool) -> String {
    use crate::error;
    match (closed, card.fingerprints) {
        (false, true) => error::rehearsal_ref_loose(card.network),
        (true, true) => error::REHEARSAL_REF_CLOSED.to_owned(),
        (true, false) => error::REHEARSAL_REF_CLOSED_NO_FP.to_owned(),
        (false, false) => error::rehearsal_ref_loose_no_fp(&card.network.to_string()),
    }
}

/// The creator's root lines that follow the root-plate notes and the ms1
/// restore note (spec §7 `create` *Root mode: kits*): the layout note and
/// the offline-guessing note of each root, the wipe line and the destroy
/// line, the J11 line, the later-card line, AT31 and the second card copy's line
/// (where the run mints extras). The no-`mr` sheet comes first of them (the
/// root-plate note, the restore note and the seed rehearsal line precede it).
fn root_tail_notes(
    card: &KitCard,
    r: &RoleDecl,
    roles: &[RoleDecl],
    extras: &[ExtraPlate],
) -> Result<Vec<String>, Error> {
    use crate::error;
    let net = card.network.to_string();
    // The no-`mr` sheet follows the root-plate note (spec §5c *Root mode*):
    // section 9 word for word, one note per line, from the constant
    // `mr --help` prints it from.
    let mut out = error::no_mr_sheet();
    out.extend(by_hand_lines(card)?);
    for x in &card.roots {
        out.push(error::layout_note(x.n));
    }
    for x in &card.roots {
        out.push(error::offline_guessing_note(x.n, card.root_label_set_id));
    }
    out.push(error::WIPE_LINE.to_owned());
    out.push(if card.root_record.is_some() {
        error::rr_destroy_line()
    } else {
        error::destroy_line()
    });
    // The J11 line (spec §7 `create` *Root mode: kits*; W-14 stage 1, errata
    // E59 item 8): per root, the creator's own letters only, her role's
    // root-made letters less every heir's; a root that makes none of them is
    // not named, and with none named no line prints.
    let own: Vec<crate::chain_text::RootCardLetters> = card
        .roots
        .iter()
        .map(|x| {
            let ls: Vec<u8> = x
                .letters
                .iter()
                .map(|(l, _)| *l)
                .filter(|&l| {
                    r.lists_letter(l)
                        && !roles
                            .iter()
                            .any(|h| h.role.is_heir_kind() && h.lists_letter(l))
                })
                .collect();
            (x.n, ls)
        })
        .filter(|(_, ls)| !ls.is_empty())
        .collect();
    if !own.is_empty() {
        out.push(if card.root_record.is_some() {
            error::rr_j11_line(&net, &own, card.roots.len() == 1)
        } else {
            error::j11_line(&net, &own, card.roots.len() == 1)
        });
    }
    // The later-card line (spec §5e *The later-card line on every card*,
    // W-14 stage 1): each root given, with its mask letters; then AT31
    // (spec §5e *T12*).
    let roots: Vec<(usize, Vec<u8>)> = card
        .roots
        .iter()
        .map(|x| (x.n, x.letters.iter().map(|(l, _)| *l).collect()))
        .collect();
    out.push(error::later_card_line(&roots));
    out.push(error::AT31.to_owned());
    if !extras.is_empty() {
        out.push(error::SECOND_CARD_COPY.to_owned());
    }
    Ok(out)
}

/// Per shape and distinct script, the wallets of its epochs and slots (spec
/// §7 `create` *Root mode: kits*): the data of the no-`mr` sheet.
fn by_hand_lines(card: &KitCard) -> Result<Vec<String>, Error> {
    use crate::tree::AbsKind;
    let mut out = Vec::new();
    for v in card.views() {
        let in_seats = |t: &str| match v.map {
            Some(seats) => crate::card::in_card_seats(t, seats),
            None => t.to_owned(),
        };
        let (total, base) = v.ev.chain_layout();
        let (dh, dt) = (v.ev.delta(AbsKind::Height), v.ev.delta(AbsKind::Time));
        let epochs = dh.is_some() || dt.is_some();
        // (the script at epoch 0, whether a lock is `open`, whether `mr` alone
        // can give it, the slots)
        let mut groups: Vec<(String, bool, bool, Vec<usize>)> = Vec::new();
        for s in 0..v.ev.slot_count() {
            // A slot with no wallets has no line.
            if v.ev.slot_refusal(s).is_some() {
                continue;
            }
            let m = v.ev.member(0, s)?;
            if !m.valid {
                continue;
            }
            let open = m.locks.iter().any(|l| l.open);
            // A clamped lock stands still in its first epochs; beside an
            // `open` lock, one that is at its kind's minimum by its own
            // number reads the same as the `open` one.
            let hard = epochs
                && m.locks
                    .iter()
                    .any(|l| l.clamped || (open && !l.open && l.value == l.kind.minimum()));
            let text = in_seats(&m.script);
            match groups
                .iter_mut()
                .find(|g| g.0 == text && g.1 == open && g.2 == hard)
            {
                Some(g) => g.3.push(s),
                None => groups.push((text, open, hard, vec![s])),
            }
        }
        for (text, open, hard, slots) in groups {
            let nums: Vec<String> = slots.iter().map(usize::to_string).collect();
            let head = format!(
                "without `mr`, shape {}, slot{} {}: ",
                v.k,
                if nums.len() == 1 { "" } else { "s" },
                nums.join(", ")
            );
            if hard {
                out.push(format!(
                    "{head}only `mr` gives these wallets: a lock of theirs does not move by the same step in every epoch"
                ));
                continue;
            }
            // C = 2·(S_total·E + base_k + S), the known terms added up.
            let one = if let [s] = slots[..] { Some(s) } else { None };
            let (mut c, mut named) = (Vec::new(), Vec::new());
            if epochs {
                c.push(format!("{} × E", 2 * usize::from(total)));
                named.push("E the epoch: 0, 1, 2 and so on");
            }
            if one.is_none() {
                c.push("2 × S".to_owned());
                named.push("S the slot");
            }
            let known = 2 * (usize::from(base) + one.unwrap_or(0));
            if known > 0 || c.is_empty() {
                c.push(known.to_string());
            }
            let mut t = format!(
                "{head}`{text}`, each @i the key of seat @i (by the seat's own number, not the typed one; these notes give its origin path) with `/<C;C+1>/*` after it, C = {}",
                c.join(" + ")
            );
            if !named.is_empty() {
                t.push_str(&format!(" ({})", named.join("; ")));
            }
            for (d, what) in [
                (dh, "height in an `after()`"),
                (dt, "time in an `after()` (a number of 500000000 or more)"),
            ] {
                if let Some(d) = d {
                    t.push_str(&format!("; add {d} × E to every {what}"));
                }
            }
            if open && epochs {
                t.push_str("; but leave `after(1)` and `after(500000000)` as they are");
            }
            let marker = md_codec::nums::LIANA_UNSPENDABLE_MARKER;
            if text.contains(marker) {
                // The chain code is over the leaf keys of the template as
                // written, also where a slot leaves some of them out.
                let whole = in_seats(&crate::describe::template_text(v.ev.walk()));
                let leaves: Vec<String> = whole
                    .split('@')
                    .skip(1)
                    .map(|x| {
                        let n: String = x.chars().take_while(char::is_ascii_digit).collect();
                        format!("@{n}")
                    })
                    .collect();
                t.push_str(&format!(
                    "; the key `{marker}` is an xpub of depth 0, with the same `/<C;C+1>/*` after it: its public key is 0250929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0, its chain code the SHA-256 of the public keys (33 bytes each) in the xpubs of these seats, one after another in this order: {}",
                    leaves.join(", ")
                ));
            }
            out.push(t);
        }
    }
    Ok(out)
}

/// What the kit notes' own `mk encode` commands say of the wallet for seat
/// `i`: `--tie` for every shape that uses it, or `--untied`
/// ([`KitCard::seat_ties`]).
fn seat_tie_flags(card: &KitCard, i: u8) -> String {
    crate::ties::mk_flags(card.seat_ties.get(usize::from(i)).map_or(&[], |t| t))
}

/// The creator's bag-serial line for sealed heir `heir`, with the step
/// for a broken or lost bag (spec §5c *Heir card modes*, journeys r6 J7
/// §4): the `upgrade` clauses on an `upgrade` set, and the sheet's
/// `--seat-check` values clause when the heir's kit notes give any
/// ([`seat_check_values`]). The route's FP is filled in for each seat
/// `creator`'s seeds fill (spec PR 67 (15)), and every command carries its
/// seat's ties ([`KitCard::seat_ties`]).
fn bag_step(
    card: &KitCard,
    creator: &RoleDecl,
    heir: &RoleDecl,
    roles: &[RoleDecl],
) -> Result<String, Error> {
    let upgrade = card.ctx.verb == Verb::Upgrade;
    let held = card.covered(heir);
    let values = card.untied_possible.iter().any(|i| {
        !held.contains(i)
            && card
                .seats
                .get(usize::from(*i))
                .is_some_and(|s| s.xpub.is_some())
    });
    // `mk encode` needs the seat's xpub: only a seat the (0, 0) md1 keys
    // has one to mint from there (journeys r7 R7-21: on a keyless md1 the
    // clause was a dead end). Spec PR 64 (9) (journeys r8 R8-13, J5 M1):
    // the command is filled in for each such seat, the seat's ties
    // in place of `--from-md1 MD1` (mk-cli reads no md1 chunk set, and every
    // keyed md1 is one; `md decode` prints no xpub), PATH quoted for its
    // apostrophes. FP is the fingerprint the card carries for the seat, the
    // kit plates' own, and `--privacy-preserving` is printed only on a card
    // without fingerprints, whatever the md1 declares (spec PR 65,
    // 72a9a83a; JF8 B advice review M-1: the md1's declaration minted a plate
    // `mr verify` refuses on a mixed md1).
    let keyed: Vec<u8> = card
        .seats
        .iter()
        .enumerate()
        .filter(|(_, s)| s.keyed)
        .map(|(i, _)| i as u8)
        .collect();
    // A seat with no xpub, or on a card with fingerprints none for the seat
    // (`create` and `upgrade` give every seat both), gets no command.
    let mut named = Vec::new();
    let mut commands = Vec::new();
    for &i in &keyed {
        let s = card.seats[usize::from(i)];
        let Some(xpub) = s.xpub else {
            continue;
        };
        let origin = if card.fingerprints {
            match s.card_fingerprint.or(s.fingerprint) {
                Some(f) => format!("--origin-fingerprint {f}"),
                None => continue,
            }
        } else {
            "--privacy-preserving".to_owned()
        };
        named.push(format!("@{i}"));
        let path = card.seat_path(i)?;
        commands.push(format!(
            "`mk encode --xpub {xpub} {origin} --origin-path \"{path}\" {}{}` for seat @{i}",
            seat_tie_flags(card, i),
            path.parse()
                .map_or("", |p| crate::network::coin_flag([&p], xpub.network))
        ));
    }
    let from_md1 = if upgrade && !commands.is_empty() {
        format!(
            ", or, on an `upgrade` set, the plate of {} {}, which that set's (0, 0) md1 keys, with {}, filled in from that md1",
            if named.len() == 1 { "seat" } else { "seats" },
            crate::seeds::and_list(&named),
            crate::seeds::and_list(&commands)
        )
    } else {
        String::new()
    };
    // The route for the creator's own seats (spec §5c, spec PR 63 (4)(a)):
    // the signer's record, as `mk encode` takes it, in the card's form, the
    // seats' ties filled in (the run knows them,
    // else `--untied`), and FP filled in for each seat the creator's seeds
    // fill, the hot seat included, the fingerprint the card carries for it,
    // as the kit-plate lines print it (spec PR 67 (15), FOLLOWUPS
    // `mr-bag-own-seed-zero-fingerprint`: a seat whose card keeps a declared
    // `00000000` is filled only by a plate that carries it, §4 step (1)).
    // Every command carries the tie of each shape that uses its seat, and the
    // coin flag of its seat's path: one command for all the creator's seats
    // when they share both, else one command per seat.
    let creator_seats: Vec<u8> = card.covered(creator).into_iter().collect();
    let kind = bitcoin::NetworkKind::from(card.network.to_bitcoin());
    let mut flags = Vec::with_capacity(creator_seats.len());
    for &i in &creator_seats {
        let coin = card
            .seat_path(i)?
            .parse::<bitcoin::bip32::DerivationPath>()
            .map_or("", |p| crate::network::coin_flag([&p], kind));
        flags.push(format!("{}{coin}", seat_tie_flags(card, i)));
    }
    let origin_form = if card.fingerprints {
        "--origin-fingerprint FP"
    } else {
        "--privacy-preserving"
    };
    let cmds = if flags.windows(2).all(|w| w[0] == w[1]) {
        format!(
            "`mk encode --xpub XPUB {origin_form} --origin-path \"PATH\" {}`",
            flags
                .first()
                .cloned()
                .unwrap_or_else(|| crate::ties::mk_flags(&[]))
        )
    } else {
        creator_seats
            .iter()
            .zip(&flags)
            .map(|(i, f)| {
                format!(
                    "`mk encode --xpub XPUB {origin_form} --origin-path \"PATH\" {f}` for seat @{i}"
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let route = if card.fingerprints {
        let fps: Vec<String> = card
            .covered(creator)
            .into_iter()
            .filter_map(|i| {
                let s = card.seats[usize::from(i)];
                s.card_fingerprint
                    .or(s.fingerprint)
                    .map(|f| format!("{f} for seat @{i}"))
            })
            .collect();
        let fp = if fps.is_empty() {
            String::new()
        } else {
            format!(", FP {}", crate::seeds::and_list(&fps))
        };
        format!(
            "{cmds}, XPUB and PATH from the `[fingerprint/path]xpub` record each seed's signer exports at its seat's path (the hot seat's from the hot child's record at that path, as `--hot-key` takes it){fp}"
        )
    } else {
        format!(
            "{cmds}, XPUB and PATH from the `[fingerprint/path]xpub` record each seed's signer exports at its seat's path (the hot seat's from the hot child's record at that path, as `--hot-key` takes it)"
        )
    };
    // In a `--root` run the key source of each of her seeds is its plate, or
    // the plate of the root that made it (the key-source gloss, spec §7
    // `create` *Root mode: kits*).
    let gloss = if card.roots.is_empty() {
        String::new()
    } else {
        let mut letters: Vec<u8> = Vec::new();
        for &i in creator_seats
            .iter()
            .filter(|&&i| card.hot_seat() != Some(i))
        {
            let l = card.seats[usize::from(i)].letter;
            if !letters.contains(&l) {
                letters.push(l);
            }
        }
        let parts: Vec<String> = letters
            .iter()
            .map(|&l| {
                let c = letter_char(l);
                if card.root_made.contains(&l) {
                    format!("{c}: {}", crate::error::key_source_gloss(c))
                } else {
                    format!("{c}: the ms1 plate of {c}")
                }
            })
            .collect();
        format!(" ({})", parts.join("; "))
    };
    let id = &card.set_id;
    let sheet = if values {
        format!(
            "a new re-mint sheet, with the values the kit notes give that heir's kit (each untied-possible seat it holds no seed for, as `--seat-check {id}:@I=sc:X`), X as `mr verify --keys` prints it for the new plates, compared with the seat holder's"
        )
    } else {
        "a new re-mint sheet".to_owned()
    };
    let md1 = if upgrade {
        "; and on an `upgrade` set the (0, 0) md1"
    } else {
        ""
    };
    Ok(format!(
        "{} {}'s bag: seal it after your `mr verify` runs, write its serial here (________), and check the seal whenever you see that kit; if the seal is broken or the bag is lost, whoever opened or holds it can see every address and balance of this set, though it spends nothing: make a new bag (the card from your kit; the mk1 plates of the seats your seeds fill minted again from your seeds{gloss} at an offline sitting with {route}; or the plates copied from a helper's or co-signer's kit or an extra plate, never from another heir's sealed bag; a co-signer's seat's plate from that co-signer's own sitting{from_md1}; {sheet}{md1}), run `mr verify` on them, seal it, write its serial here, and if later deposits must stay hidden, move the funds to a new set",
        heir.role.holder_word(),
        heir.label(roles)
    ))
}

/// The seats role `r`'s kit holds an mk1 plate of (spec §5c: the one
/// rule): every seat it holds no seed for, and none in an executor-mode
/// heir's kit, whose executor's kit holds them.
fn mk1_seats(card: &KitCard, r: &RoleDecl) -> Vec<u8> {
    if card.card_mode(r).is_some_and(|m| m.executor().is_some()) {
        return Vec::new();
    }
    let held = card.covered(r);
    (0..card.n())
        .filter(|i| !held.contains(i))
        // A later card's sheet lists only the new or changed seats' plates.
        .filter(|i| card.later.as_ref().is_none_or(|l| l.main_seats.contains(i)))
        .collect()
}

/// Whether the kit gets the plate of every seat its own seeds fill
/// ([`own_new_seats`]): its holder's check then needs no device record.
fn own_seats_plated(card: &KitCard, r: &RoleDecl) -> bool {
    let plated = own_new_seats(card, r);
    let mut own = card.covered(r).into_iter();
    !plated.is_empty() && own.all(|i| plated.contains(&i) || card.unused.contains(&i))
}

/// Whether role `r` holds the key `k` of the chain.
fn holds_key(later: &LaterKits, r: &RoleDecl, k: &ChainKey) -> bool {
    r.lists_letter(k.name.letter)
        || k.hot_of.is_some_and(|(p, ..)| r.lists_letter(p))
        || (r.lists_hot() && k.hot_of.is_some() && k.hot_of == later.hot_child)
}

/// The new or changed seats the kit's own seeds fill whose mk1 plate it
/// gets all the same. A plate names the wallets it was made for, so the
/// plates a kit already has name the older cards alone; where a shape of
/// the new card has no new seat but the kit's own, only that seat's plate
/// names the shape, on this card's check and on a later card's that uses
/// its keys. One such seat per shape: its lowest. None on a first card, in
/// an executor-mode heir's kit, and in a kit whose seeds fill every seat of
/// the set: it has no plate at all.
fn own_new_seats(card: &KitCard, r: &RoleDecl) -> Vec<u8> {
    let Some(later) = card.later.as_ref() else {
        return Vec::new();
    };
    if card.card_mode(r).is_some_and(|m| m.executor().is_some()) {
        return Vec::new();
    }
    if later.chain_keys.iter().all(|k| holds_key(later, r, k)) {
        return Vec::new();
    }
    let held = card.covered(r);
    let own: BTreeSet<u8> = later
        .shapes
        .iter()
        .filter_map(|seats| {
            let new: BTreeSet<u8> = seats.intersection(&later.main_seats).copied().collect();
            new.is_subset(&held).then(|| new.first().copied())?
        })
        .collect();
    own.into_iter().collect()
}

/// A later card whose hot seat is neither new nor changed: its hot child is
/// kept from the chain (spec §5d *Kit sheets of a later card*).
fn hot_kept(card: &KitCard) -> bool {
    match (card.later.as_ref(), card.hot_seat()) {
        (Some(l), Some(h)) => card.hot.is_some() && !l.main_seats.contains(&h),
        _ => false,
    }
}

/// The part of a later card's kit sheet "if this kit is new to this set"
/// (spec §5d *Kit sheets of a later card*): every chain key, ascending by
/// seat then round, that the kit needs (some shape of a card that has it
/// uses the seat, true of every chain key by construction; the main list
/// does not give it; the role does not hold it) and each seed the role
/// lists whose ms1 plate the main list does not give. `None` on a first
/// card and for an executor-mode heir's kit.
fn new_kit_part(card: &KitCard, r: &RoleDecl, mk1: &[u8], ms1: &[Ms1Plate]) -> Option<NewKitPart> {
    let later = card.later.as_ref()?;
    if card.card_mode(r).is_some_and(|m| m.executor().is_some()) {
        return None;
    }
    let holds = |k: &ChainKey| holds_key(later, r, k);
    let all_held = later.chain_keys.iter().all(holds);
    // An earlier later card's new seat the kit's own seed fills
    // ([`own_new_seats`]'s rule, on that card).
    let own: Vec<&ChainKey> = later
        .old_shapes
        .iter()
        .filter_map(|shape| {
            let keys: Vec<(&ChainKey, bool)> = shape
                .iter()
                .filter_map(|(i, p, new)| {
                    let k = later
                        .chain_keys
                        .iter()
                        .find(|k| k.name.seat == *i && k.path == *p)?;
                    Some((k, *new))
                })
                .collect();
            let mut new = keys.iter().filter(|(_, new)| *new).map(|(k, _)| *k);
            (!all_held && new.clone().all(holds))
                .then(|| new.next())
                .flatten()
        })
        .collect();
    let mut keys: Vec<&ChainKey> = later
        .chain_keys
        .iter()
        .filter(|k| {
            let on_main = mk1.contains(&k.name.seat)
                && card.seat_derivation_path(k.name.seat).ok().as_ref() == Some(&k.path);
            !on_main && (!holds(k) || own.contains(k))
        })
        .collect();
    keys.sort_by_key(|k| (k.name.seat, k.name.round));
    let main: Vec<String> = ms1.iter().map(Ms1Plate::name).collect();
    let part_ms1: Vec<String> = r
        .listed
        .iter()
        .filter_map(|l| match l {
            Listed::Seed(s) => Some(Ms1Plate::Seed(*s).name()),
            // A kept hot child, labelled as the main list labels it (spec
            // §5d; b6-04).
            Listed::Hot if hot_kept(card) => card.hot.map(|h| {
                Ms1Plate::HotChild {
                    parent: h.parent,
                    length: h.length,
                    index: h.index,
                    child_letter: h.child_letter,
                    parent_passphrase: h.parent_passphrase,
                }
                .name()
            }),
            Listed::Hot => None,
        })
        .filter(|name| !main.contains(name))
        .collect();
    Some(NewKitPart {
        mk1: keys.iter().map(|k| k.name).collect(),
        ms1: part_ms1,
    })
}

/// §1a's note on the executor-only plates' `mk encode` lines in the
/// creator's kit (spec §1a, §5c *Heir card modes*; build readings of PR
/// 50, item 3): one seat "seat @0's key (its `mk encode` line) beside its
/// seed"; several "the keys of seats @0, @1 and @2 (their `mk encode`
/// lines) beside the seeds that fill them", in seat order.
fn executor_plates_note(seats: &[u8]) -> String {
    let what = match seats {
        [i] => format!("seat @{i}'s key (its `mk encode` line) beside its seed"),
        [rest @ .., last] => {
            let head: Vec<String> = rest.iter().map(|i| format!("@{i}")).collect();
            format!(
                "the keys of seats {} and @{last} (their `mk encode` lines) beside the seeds that fill them",
                head.join(", ")
            )
        }
        [] => String::new(),
    };
    format!(
        "this kit's notes carry {what}, which lets a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit"
    )
}

/// The creator's lines on the seats whose only mk1 plate an executor's
/// kit holds (spec §5c *Heir card modes*, journeys r6 J7 §4): no other
/// kit holds one and no extra plate was minted. Each names the seat's
/// `mk encode` command ([`KitCard::mk_encode`]); with the seats, for
/// §1a's note.
fn executor_only_plates(
    card: &KitCard,
    roles: &[RoleDecl],
    extras: &[ExtraPlate],
) -> (Vec<String>, Vec<u8>) {
    let mut lines = Vec::new();
    let mut seats = Vec::new();
    for i in 0..card.n() {
        let Some(cmd) = card.mk_encode.get(usize::from(i)) else {
            continue;
        };
        if extras.iter().any(|x| x.seat == i) {
            continue;
        }
        let holders: Vec<&RoleDecl> = roles
            .iter()
            .filter(|r| mk1_seats(card, r).contains(&i))
            .collect();
        let [h] = holders[..] else { continue };
        let executor = h.kind() == Role::Helper
            && roles.iter().any(|heir| {
                card.card_mode(heir)
                    .is_some_and(|m| m.executor() == Some(h.name.as_str()))
            });
        if executor {
            lines.push(format!(
                "executor {}'s kit holds the only mk1 plate of seat @{i}: if that kit is lost, mint another with {cmd} and give it to executor {}",
                h.name, h.name
            ));
            seats.push(i);
        }
    }
    (lines, seats)
}

/// The seats a kit's `mr export` line needs `--accept-unconfirmed-seeds` for
/// (spec §18 item 6): the seats the seeds of `seeds_of` fill that the card
/// neither keys nor declares a fingerprint other than `00000000` for, and
/// only when the notes of `values_of` give no `--seat-check` value. Empty:
/// the line has no flag.
fn export_unconfirmed(card: &KitCard, seeds_of: &RoleDecl, values_of: &RoleDecl) -> Vec<u8> {
    if !seat_check_values(card, values_of).is_empty() {
        return Vec::new();
    }
    card.covered(seeds_of)
        .into_iter()
        .filter(|&i| !card.seats[usize::from(i)].keyed && !card.declares_fingerprint(i))
        .collect()
}

/// The `mr export` line's "(at its seeds prompt, THEIR_OWN_SEED...)" and the
/// flag before it, for the seats [`export_unconfirmed`] found (spec §18
/// item 6): ("", the plain gloss) when there are none.
fn export_flag_gloss(unconfirmed: &[u8]) -> (&'static str, String) {
    if unconfirmed.is_empty() {
        return ("", "at its seeds prompt, THEIR_OWN_SEED".to_owned());
    }
    (
        " --accept-unconfirmed-seeds",
        format!(
            "at its seeds prompt, THEIR_OWN_SEED; `--accept-unconfirmed-seeds` because nothing on this card checks your seed at {} {}: check it first, with its passphrase, by the `mr verify` line your kit notes give for it",
            if unconfirmed.len() == 1 {
                "seat"
            } else {
                "seats"
            },
            seats_text(unconfirmed)
        ),
    )
}

/// The `--seat-check` values a kit's notes give (spec §5c, journeys r6
/// R6-1, r7 R7-1, R7-2, review r198 I-3, r199 N-4, r200 I-1): one line per
/// untied-possible seat ([`KitCard::untied_possible`]) the role holds no
/// seed for, a hot seat counting as held when the role lists its parent or
/// its child, each naming the card's full set id; the seat check is that
/// seat's over every seat's key the run was given (none when some seat has
/// none).
fn seat_check_values(card: &KitCard, r: &RoleDecl) -> Vec<String> {
    let held = card.covered(r);
    let id = &card.set_id;
    let Some(checks) = card.seat_checks() else {
        return Vec::new();
    };
    card.untied_possible
        .iter()
        .filter(|i| !held.contains(i))
        .filter_map(|&i| {
            let x = checks.get(usize::from(i))?;
            Some(format!(
                "set {id}, seat @{i}'s seat check: `--seat-check {id}:@{i}={x}` (give it to every `mr member`, `mr address`, `mr verify` and `mr export`; compare it with the seat holder's before the first deposit)"
            ))
        })
        .collect()
}

/// The `--keys` of seat `i`'s "seat map unverified" check (spec §5c,
/// [`crate::seating::unverified_check`]), from the kits whose seeds fill
/// seat `i` (`kits` in `roles`' order): `--keys` only for a kit that holds
/// an mk1 plate or needs its device record, the record only where the kit
/// notes give no value on a card without fingerprints ([`kit_gives_values`],
/// as §6's closing checklist; review JF8-C r1 I-1, M-1). A closed-mode
/// heir's kit is no holder here (r2 M-1). The clause is printed after the
/// command: where those kits differ, or none is known, ", leaving `--keys`
/// out when their kit holds no plate and no value,", so that one shared
/// line prints `--keys` and says when to leave it out. At a seat the card
/// declares `00000000` for and does not key, `--keys` is printed with the
/// record in the form the card declares, whatever the kit's values, and
/// the clause glosses its XPUB ([`crate::seating::zero_record_keys`]; spec
/// PR 69 (2)).
pub fn unverified_keys(
    card: &KitCard,
    roles: &[RoleDecl],
    kits: &[Kit],
    i: u8,
) -> Result<(Option<String>, String), Error> {
    if card.declares_zero_unkeyed(i) {
        let (keys, gloss) = crate::seating::zero_record_keys(&card.seat_derivation_path(i)?);
        return Ok((Some(keys), gloss));
    }
    const CLAUSE: &str = ", leaving `--keys` out when their kit holds no plate and no value,";
    let holders: Vec<(bool, bool)> = roles
        .iter()
        .zip(kits)
        .filter(|(_, k)| k.held.contains(&i))
        // A sealed or executor-mode heir runs no such line: her kit has no
        // card to run it on (review JF8-C r2 M-1).
        .filter(|(r, _)| !card.card_mode(r).is_some_and(|m| m.closed()))
        .map(|(r, k)| {
            let record = !card.fingerprints && !kit_gives_values(card, r);
            (!k.mk1.is_empty() || record, record)
        })
        .collect();
    let record = if holders.is_empty() {
        !card.fingerprints
    } else {
        holders.iter().any(|h| h.1)
    };
    let keys = crate::seating::unverified_keys(card.fingerprints, record).to_owned();
    if holders.is_empty() {
        // Nobody's kit holds the seed: the form for a kit not known.
        let clause = if record { "" } else { CLAUSE };
        return Ok((Some(keys), clause.to_owned()));
    }
    Ok(
        match (holders.iter().all(|h| h.0), holders.iter().any(|h| h.0)) {
            (true, _) => (Some(keys), String::new()),
            (false, false) => (None, String::new()),
            (false, true) => (Some(keys), CLAUSE.to_owned()),
        },
    )
}

/// The heirs whose card is sealed or with an executor (`CardMode::closed`)
/// and whose kit holds seat `i`'s seed, by role name in `--role` order,
/// when an open holder's kit (the creator's, a co-signer's or an open
/// heir's) holds that seed too; none otherwise (spec §5c "seat map
/// unverified", mr-batch-2 item (2): such an heir checks the seat with the
/// seat-key lines her kit notes give, and a seat held only by closed heirs
/// keeps its seat-line command).
pub fn closed_heirs_holding(
    card: &KitCard,
    roles: &[RoleDecl],
    kits: &[Kit],
    i: u8,
) -> Vec<String> {
    let closed = |r: &RoleDecl| card.card_mode(r).is_some_and(|m| m.closed());
    let holders: Vec<&RoleDecl> = roles
        .iter()
        .zip(kits)
        .filter(|(_, k)| k.held.contains(&i))
        .map(|(r, _)| r)
        .collect();
    if !holders.iter().any(|r| !closed(r)) {
        return Vec::new();
    }
    holders
        .into_iter()
        .filter(|r| closed(r))
        .map(|r| r.name.clone())
        .collect()
}

/// Whether a kit's notes give a `--seat-check` value (one line per seat the
/// kit holds no seed for, as [`KitCard::seat_checks`] computes each):
/// the kit of a role that is not a sealed or executor-mode heir's (whose
/// values are on its bag sheet, or in its executor's kit) and that holds no
/// seed for some untied-possible seat of a card whose every seat has a key.
pub fn kit_gives_values(card: &KitCard, r: &RoleDecl) -> bool {
    !card.card_mode(r).is_some_and(|m| m.closed()) && !seat_check_values(card, r).is_empty()
}

impl KitCard<'_> {
    /// Whether the seats seed \<M\> fills and the seats of the extra plates
    /// stored with seed \<M\>'s ms1 plate (`x`'s place) are every seat of the
    /// card: the label's value, kept there, then gives §1a's offline test of
    /// seed \<M\>'s passphrase (journeys r8 R8-6). `false` for a plate at a
    /// place of its own.
    fn stored_with_covers_every_seat(&self, extras: &[ExtraPlate], x: &ExtraPlate) -> bool {
        let Place::WithSeed(m) = x.place else {
            return false;
        };
        (0..self.n()).all(|i| {
            self.seat_seed(i) == m
                || extras
                    .iter()
                    .any(|y| y.seat == i && y.place == Place::WithSeed(m))
        })
    }

    /// Whether the card, with its Fingerprints TLV, declares `00000000` for
    /// seat `i` and does not key it (spec §5c, spec PR 67 (10), PR 69 (2)):
    /// no seed and no `--seat-check` value fills such a seat (§4 step (1)),
    /// so its holder's check names the record in the form the card declares.
    pub fn declares_zero_unkeyed(&self, i: u8) -> bool {
        let s = self.seats[usize::from(i)];
        self.fingerprints
            && !s.keyed
            && s.card_fingerprint.or(s.fingerprint) == Some(Fingerprint::from([0u8; 4]))
    }

    /// Whether the card declares a fingerprint other than `00000000` for
    /// seat `i` (the card's Fingerprints TLV: none on a `--no-fingerprints`
    /// card, whose seats declare none; an `upgrade` keeps its md1's
    /// declaration, `00000000` included: [`KitSeat::card_fingerprint`]).
    fn declares_fingerprint(&self, i: u8) -> bool {
        let s = self.seats[usize::from(i)];
        self.fingerprints
            && s.card_fingerprint
                .or(s.fingerprint)
                .is_some_and(|f| f != Fingerprint::from([0u8; 4]))
    }
}

/// Whether §6's closing checklist line for co-signers and open heirs prints
/// `"THEIR_DEVICE_RECORD"` (spec §6 *Unengraved sets*, journeys r8 J4 §5,
/// review r245 N-6): only where the card declares no fingerprint other than
/// `00000000` for a seat a co-signer's or an open heir's seed fills and that
/// holder's kit notes give no `--seat-check` value; with either, the
/// holder's run is confirmed without a record.
pub fn closing_record_needed(card: &KitCard, roles: &[RoleDecl]) -> bool {
    roles
        .iter()
        .any(|r| closing_loose(card, r) && closing_needs_record(card, r))
}

/// Whether `r` is a co-signer or an open heir: a role §6's closing checklist
/// line for co-signers and open heirs is run by.
fn closing_loose(card: &KitCard, r: &RoleDecl) -> bool {
    match r.kind() {
        Role::Cosigner => true,
        k if k.is_heir_kind() => !card.card_mode(r).is_some_and(|m| m.closed()),
        _ => false,
    }
}

/// Whether `r`'s kit gives its holder no `--seat-check` value and `r` covers
/// a seat whose fingerprint the card does not declare: the holder's run is
/// confirmed only by a device record ([`closing_record_needed`]).
fn closing_needs_record(card: &KitCard, r: &RoleDecl) -> bool {
    !kit_gives_values(card, r)
        && !own_seats_plated(card, r)
        && card
            .covered(r)
            .iter()
            .any(|&i| !card.declares_fingerprint(i))
}

/// Whether §6's closing checklist line for co-signers and open heirs gets
/// `--keys` with no value at some kit (journeys r8 JF8 run-what-you-print
/// backfill; the class of review JF8-C r1 I-1): a co-signer's or an open
/// heir's kit that holds no mk1 plate (a co-signer whose kit holds every
/// seed) and needs no device record, so the line's `--keys
/// THEIR_KIT_MK1_PLATES` is `--keys` alone, a usage error. The line then
/// says to leave `--keys` out ([`crate::guard::Unengraved::keys_may_be_empty`]).
pub fn closing_keys_may_be_empty(card: &KitCard, roles: &[RoleDecl], kits: &[Kit]) -> bool {
    roles
        .iter()
        .zip(kits)
        .any(|(r, k)| closing_loose(card, r) && k.mk1.is_empty() && !closing_needs_record(card, r))
}

/// The seats the card declares `00000000` for and does not key that a
/// co-signer's or an open heir's seed fills, each with its origin path as a
/// record writes it: §6's closing checklist gives each a line of its own
/// (spec §6, spec PR 69 (2), review r263 I-3), the shared line's record
/// switch ([`closing_record_needed`]) unchanged.
pub fn closing_zero_seats(card: &KitCard, roles: &[RoleDecl]) -> Result<Vec<(u8, String)>, Error> {
    let mut out = Vec::new();
    for i in 0..card.n() {
        if card.declares_zero_unkeyed(i)
            && roles
                .iter()
                .any(|r| closing_loose(card, r) && card.covered(r).contains(&i))
        {
            out.push((i, card.seat_derivation_path(i)?.to_string()));
        }
    }
    Ok(out)
}

/// The seats among `seats` the card declares `00000000` for and does not
/// key, each with its origin path as a record writes it (the passphrase
/// step's record form, spec §6, spec PR 69 (2)).
pub fn zero_seats_of(card: &KitCard, seats: &[u8]) -> Result<Vec<(u8, String)>, Error> {
    seats
        .iter()
        .filter(|&&i| card.declares_zero_unkeyed(i))
        .map(|&i| Ok((i, card.seat_derivation_path(i)?.to_string())))
        .collect()
}

/// A kit's digest line (spec §3): "card digest \<d\>: this kit must hold the
/// engraving with this digest", or, in an executor-mode heir's kit, which
/// holds no card, the line that sends the heir to check the executor's card
/// (*default*, spec PR 37: the PR 31 build's review M-4, review r135 I-1).
///
/// Either form ends "; card length: " and the run's words when the run gave
/// them ([`KitCard::card_length`]; spec §3 *Card length*).
fn digest_line(card: &KitCard, executor: Option<&str>) -> String {
    let line = match executor {
        Some(h) => format!(
            "card digest {}: the card with this digest is with executor {h}; when you have it, run `mr verify {} --network {} --digest {}` on it first",
            card.digest,
            crate::guard::CARD_PLACEHOLDER,
            card.network,
            card.digest
        ),
        None => format!(
            "card digest {}: this kit must hold the engraving with this digest",
            card.digest
        ),
    };
    match &card.card_length {
        Some(words) => format!("{line}; card length: {words}"),
        None => line,
    }
}

/// A card's length as `create` and `upgrade` print it after "card length: "
/// (spec §3 *Card length*, journeys round 6 fix-list items, item 3): "\<n\>
/// characters, `mr1` included, in 1 string", or "\<n\> characters, `mr1`
/// included, in \<k\> chunks: \<runs\>", \<n\> every string's characters counted
/// whole, digits grouped, and \<runs\> each chunk's length in chunk-index
/// order as runs of equal lengths that follow one another, "\<c\> of \<len\>",
/// joined as a list.
pub fn card_length_words<S: AsRef<str>>(strings: &[S]) -> String {
    let lens: Vec<usize> = strings.iter().map(|s| s.as_ref().chars().count()).collect();
    card_length_words_of(&lens)
}

/// [`card_length_words`] from each string's length in characters, `mr1`
/// included, in chunk-index order: the kit vectors give the lengths as
/// inputs, the card in them being a placeholder (spec §3 *Card length*,
/// test vectors).
pub fn card_length_words_of(lens: &[usize]) -> String {
    let total = crate::tip::fmt_int(lens.iter().sum::<usize>() as i128);
    if lens.len() == 1 {
        return format!("{total} characters, `mr1` included, in 1 string");
    }
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &len in lens {
        match runs.last_mut() {
            Some((count, l)) if *l == len => *count += 1,
            _ => runs.push((1, len)),
        }
    }
    let runs: Vec<String> = runs.iter().map(|(c, l)| format!("{c} of {l}")).collect();
    format!(
        "{total} characters, `mr1` included, in {} chunks: {}",
        lens.len(),
        crate::seeds::and_list(&runs)
    )
}

/// The executor's kit's mk1 plates in §5c's executor-mode texts, bare as
/// the other kit-plate placeholders (spec §7 "Input and output", journeys
/// r5 review r163 M-5).
pub const EXECUTOR_KIT_PLATES: &str = "EXECUTOR_KIT_PLATES";

/// The seat-check placeholder of an executor-mode heir's and an
/// executor's recovery lines: the `--seat-check` arguments of the
/// executor's kit notes, each with its flag, bare as `EXECUTOR_KIT_PLATES`
/// (spec §5c *Heir card modes*, §7 "Input and output", journeys r8 R8-2).
pub const EXECUTOR_KIT_SEAT_CHECKS: &str = "EXECUTOR_KIT_SEAT_CHECKS";

/// A sealed heir bag's label (spec §5c *Heir card modes*, *default*): the
/// placeholder DIGEST of the quoted `mr verify` is filled in with the
/// card digest, as the closing checklist's is; then `mr export`, the
/// heir's next step, with the tip gloss and the passphrase clause
/// (journeys r5 R5-12(b), reviews r163 M-5, N-5, r164 I-1, M-4); on an `upgrade` run the bag holds the
/// (0, 0) md1 card too (R5-8(c)).
///
/// `new_kit`: on a later card, what the bag of a kit new to the set holds
/// besides.
fn bag_label(
    card: &KitCard,
    who: &str,
    plates: usize,
    unconfirmed: &[u8],
    new_kit: Option<&NewKitPart>,
) -> String {
    let new = new_kit
        .and_then(|part| new_kit_held(card, part))
        .unwrap_or_default();
    let (chain, chain_gloss) = set_cards(card, SetCardsAt::Bag);
    let (flag, gloss) = export_flag_gloss(unconfirmed);
    let net = card.network;
    let ph = crate::guard::CARD_PLACEHOLDER;
    let md1 = if card.ctx.verb == Verb::Upgrade {
        " and the (0, 0) md1 card"
    } else {
        ""
    };
    let held = format!(" and {}{md1}{new}", n_of(plates, "mk1 plate"));
    let keys = " --keys THEIR_KIT_MK1_PLATES";
    format!(
        "sealed: the mr1 card of set {} (digest {}){held}, for {who}: open it only to recover this set's funds; first check that the seal is unbroken, and if it is broken tell the creator; once open, run `mr verify {ph} --network {net} --digest {}` first, then `mr export {ph}{chain} --network {net} --seeds -{keys} THEIR_KIT_SEAT_CHECKS{flag} --height HEIGHT --time TIME` ({gloss}) to find this set's funds{chain_gloss}, HEIGHT and TIME the chain tip's height and time when you run it, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments on the sheet in this bag, each with its flag, as the sheet prints it {}",
        card.set_id,
        card.digest,
        card.digest,
        passphrase_clause()
    )
}

/// " (if this kit is new to this set, also a copy of card D and 2 more mk1
/// plates)": what [`NewKitPart`] adds to a later card's bag; `None`: nothing.
fn new_kit_held(card: &KitCard, part: &NewKitPart) -> Option<String> {
    let copies = &card.later.as_ref()?.copies;
    let mut also: Vec<String> = copies
        .iter()
        .map(|(digest, _)| format!("a copy of card {digest}"))
        .collect();
    if !part.mk1.is_empty() {
        also.push(n_of(part.mk1.len(), "more mk1 plate"));
    }
    (!also.is_empty()).then(|| {
        format!(
            " (if this kit is new to this set, also {})",
            crate::seeds::and_list(&also)
        )
    })
}

/// Where the reader of a later card's `mr export` line finds the set's other
/// cards ([`set_cards`]).
#[derive(Clone, Copy)]
enum SetCardsAt {
    /// A sealed heir: in her bags.
    Bag,
    /// An open heir: in this kit.
    Kit,
    /// An executor's kit, named in full.
    Executor,
}

/// A later card's `mr export` line takes the set's other cards: on an
/// addendum, a seat plate minted for an earlier card names none of the
/// addendum's wallets, and is refused without that card; on a successor, the
/// cards it replaced can still hold funds (errata E165). The
/// ` --card "CHAIN_CARD"` flags and their gloss; both empty on a first card.
fn set_cards(card: &KitCard, at: SetCardsAt) -> (String, String) {
    let Some(later) = card.later.as_ref().filter(|l| !l.copies.is_empty()) else {
        return (String::new(), String::new());
    };
    let copies = &later.copies;
    let flags = " --card \"CHAIN_CARD\"".repeat(copies.len());
    let named: Vec<String> = copies
        .iter()
        .map(|(digest, set)| format!("card {digest} (set {set})"))
        .collect();
    let (each, them) = if copies.len() == 1 {
        ("", "that card and its mk1 plates are")
    } else {
        ("each in turn ", "those cards and their mk1 plates are")
    };
    let place = match at {
        SetCardsAt::Bag => {
            "in the bags that came with them, or in this bag if this kit is new to this set, and THEIR_KIT_MK1_PLATES and THEIR_KIT_SEAT_CHECKS take in what those bags hold"
        }
        SetCardsAt::Kit => {
            "in this kit, from the day they were made or added with this card, and THEIR_KIT_MK1_PLATES takes in those plates"
        }
        SetCardsAt::Executor => {
            "in the executor's kit too, and EXECUTOR_KIT_PLATES takes in those plates"
        }
    };
    let emptied = if later.replaced {
        " (leave out the `--card` of any replaced card no longer kept because it was emptied, and of any for which the run, given every plate kept, stops with \"nothing to export for card\": the run without it finds the rest)"
    } else {
        ""
    };
    (
        flags,
        format!(
            ", CHAIN_CARD {each}the strings of {} in one quoted value: {them} {place}{emptied}",
            crate::seeds::and_list(&named)
        ),
    )
}

/// A bag label's and an open heir's kit notes' passphrase clause (spec
/// section 18 item 10 (e)); the bracketed tail naming the seats the holder
/// has no mk1 plate of is no longer printed.
fn passphrase_clause() -> String {
    format!("({PASSPHRASE_CLAUSE})")
}

/// Spec section 18 item 10's "the clause", as the kit notes and labels print it.
pub(crate) const PASSPHRASE_CLAUSE: &str = "a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds";

/// A sealed or executor-mode heir's seat-key lines (spec §5c *Heir card
/// modes*): one per seat the kit's seeds fill, counted as in the one rule
/// (the hot seat when the role lists `hot`), in seat order, with the
/// seat's fingerprint when it is known and the card carries fingerprints
/// (r112 M-1: a `--no-fingerprints` card's lines print none).
fn seat_key_lines(card: &KitCard, r: &RoleDecl) -> Result<Vec<String>, Error> {
    let zero = Fingerprint::from([0u8; 4]);
    let mut out = Vec::new();
    for i in card.covered(r) {
        let seat = card.seats[usize::from(i)];
        let Some(xpub) = seat.xpub else {
            continue;
        };
        let who = match card.hot.filter(|h| h.seat == Some(i)) {
            Some(h) => format!(
                "hot child {} of seed {}, letter {}",
                h.child_text(),
                letter_char(h.parent),
                letter_char(h.child_letter)
            ),
            None => format!("letter {}", letter_char(seat.letter)),
        };
        let fp = seat.fingerprint.filter(|f| card.fingerprints && *f != zero);
        out.push(crate::seatkey::line_text(
            i,
            &who,
            &card.seat_path(i)?,
            &xpub,
            fp,
        ));
    }
    Ok(out)
}

/// The records a sealed heir's re-mint sheet gives (spec §7 kit notes,
/// spec PR 63 (3); journeys r7 J7 N-3): one per cold seat the kit's seeds
/// fill, in stored seat order, as `seatkey.rs` spells the kit's own
/// seat-key line ([`crate::seatkey::as_record`]), `<j>` the seat's typed
/// number on a `create` run and its stored one on an `upgrade`, `<fp>` the
/// line's fingerprint or `00000000` where it gives none, and the xpub left
/// as the placeholder XPUB: the bag holds no xpub of the heir's own seats.
fn sheet_records(card: &KitCard, r: &RoleDecl) -> Result<Vec<String>, Error> {
    let zero = Fingerprint::from([0u8; 4]);
    let none: Vec<Option<crate::seatkey::CutFp>> =
        vec![Some(crate::seatkey::CutFp::Printed(zero)); card.seats.len()];
    let mut out = Vec::new();
    // The hot seat's key is given only for a card with no hot child.
    let plain = matches!(remint_road(card, Some(r)), RemintRoad::SameWallet(_));
    for i in card.covered(r) {
        if card.hot_seat() == Some(i) && !plain {
            continue;
        }
        let seat = card.seats[usize::from(i)];
        let Some(xpub) = seat.xpub else {
            continue;
        };
        let fp = seat.fingerprint.filter(|f| card.fingerprints && *f != zero);
        let line = crate::seatkey::line_text(
            i,
            &format!("letter {}", letter_char(seat.letter)),
            &card.seat_path(i)?,
            &xpub,
            fp,
        );
        let j = u8::try_from(typed_seat(card, i)).unwrap_or(i);
        let rec = crate::seatkey::as_record(&line, Some(j), false, Some(&none))
            .map_err(|why| Error::SeatLineMalformed { line: 1, why })?;
        let x = xpub.to_string();
        // The record ends in the xpub as `Xpub` displays it; a record that
        // did not would put the xpub in the bag, so it is an error (JF8 B
        // review r1 N-4).
        let head = rec
            .strip_suffix(x.as_str())
            .ok_or(Error::SeatLineMalformed {
                line: 1,
                why: "the record does not end in its xpub",
            })?;
        out.push(format!("{head}XPUB"));
    }
    Ok(out)
}

/// The kit note that lists what re-minting a lost card needs (errata E53
/// M-t; journey J7 M-6): `create` is deterministic, so the same inputs give
/// the same card and set id, but the card does not record the inputs that
/// shaped it. This lists those `kits.rs` can know (the epoch axis, the rows,
/// the own-wallet marks, the seats' letters and rounds, the fingerprints
/// choice, the bundle, the hot child) and says which it cannot (the
/// horizon, the keys), so the holder writes them down. On a `create` run it
/// lists the template or its preset, and with heirs the heir card modes
/// (journeys r5 R5-8(a), from [`RemintInputs`]). Prose, not a command.
///
/// `plain`: the kit cannot make this card, whose hot child's parent seed it
/// does not hold ([`remint_road`]); the inputs then make a card of the same
/// wallet with no hot child ([`same_wallet_note`]).
fn remint_note(
    card: &KitCard,
    sheet: &[String],
    hot_path_needed: bool,
    plain: Option<&KitHot>,
) -> String {
    /// The longest rows listing the note prints, in characters.
    const ROWS_LISTED_MAX: usize = 300;
    // `create` reads `upgrade` in the quoted texts on an `upgrade` run
    // (r126 N-1).
    let upgrade = card.ctx.verb == Verb::Upgrade;
    let verb = if upgrade { "upgrade" } else { "create" };
    let inputs = &card.remint;
    // A run given a `--shapes` file re-mints from that file, printed below in
    // full (spec §7 re-mint lines, fold I): its blocks hold the template,
    // the epoch axis, the slot table and the own-wallet marks.
    let shapes = inputs.shapes_file.is_some();
    let mut have: Vec<String> = Vec::new();
    // A later card (J1 plan Q4): the chain inputs by digest first, then the
    // items of today's note its kind does not refuse.
    let later = inputs.chain.as_ref();
    if let Some(ch) = later {
        have.push(format!(
            "`{}` with card {}, whose strings this kit keeps",
            ch.flag, ch.base
        ));
        for d in &ch.cards {
            have.push(format!("`--card` with card {d}"));
        }
        if ch.no_other_addenda {
            have.push("`--no-other-addenda`".to_owned());
        }
        if ch.no_other_retired_cards {
            have.push("`--no-other-retired-cards`".to_owned());
        }
        if let Some(r) = ch.room {
            have.push(format!("`--room {r}`"));
        }
        if !ch.replace.is_empty() {
            let flags: Vec<String> = ch
                .replace
                .iter()
                .map(|i| format!("--replace @{i}"))
                .collect();
            have.push(format!("`{}`", flags.join(" ")));
        }
        if !ch.kept_seed.is_empty() {
            let flags: Vec<String> = ch
                .kept_seed
                .iter()
                .map(|i| format!("--accept-kept-seed @{i}"))
                .collect();
            have.push(format!("`{}`", flags.join(" ")));
        }
        if !ch.letter_seats.is_empty() {
            have.push(crate::chain_text::remint_letter_seats(&ch.letter_seats));
        }
        if ch.room.is_some() {
            have.push(match inputs.horizon {
                Some(n) => format!("`--horizon {n}`"),
                None => format!("no `--horizon` (the horizon of card {})", ch.base),
            });
        }
    }
    if shapes {
        let files = &inputs.rows_files;
        // A turned block's rows are printed at any length: no file the maker
        // has holds them in the card's order.
        let turned: Vec<RowsText> = inputs.turned_rows.iter().map(TurnedRows::text).collect();
        let fit = rows_files_fit(files);
        let printed: Vec<RowsText> = turned
            .into_iter()
            .chain(files.iter().filter(|_| fit).cloned())
            .collect();
        let noun = |v: &[RowsText]| if v.len() == 1 { "file" } else { "files" };
        let mut item = match (printed.is_empty(), fit) {
            (true, true) => "the shapes file (`--shapes FILE`, printed below in full)".to_owned(),
            (true, false) => "the shapes file (`--shapes FILE`, printed below)".to_owned(),
            (false, _) => format!(
                "the shapes file (`--shapes FILE`) and the slot rows {} it names, {}, all printed below in full",
                noun(&printed),
                rows_files_named(&printed)
            ),
        };
        if !fit {
            item += &format!(
                "{} the slot rows {} it{} names, {}, too long for this sheet: keep a copy with this kit",
                if printed.is_empty() { " and" } else { "; and" },
                noun(files),
                if printed.is_empty() { "" } else { " also" },
                rows_files_named(files)
            );
        }
        have.push(item);
    }
    if let (Some(room), None) = (inputs.room, later) {
        have.push(format!("`--room {room}`"));
    }
    // On a `create` run, the template or its preset (journeys r5 R5-8(a)).
    if !upgrade && !shapes && later.is_none() {
        if let Some(name) = &inputs.template_preset {
            have.push(format!("`--scheme {name}`"));
        } else if let Some(t) = &inputs.template {
            have.push(if t.chars().count() <= TEMPLATE_LISTED_MAX {
                format!("the template (`{t}`)")
            } else {
                "the template as it was given to `create`: keep it with this kit".to_owned()
            });
        }
    }
    let ax = card.ev.axis();
    for (flag, v) in [
        ("--delta-blocks", ax.delta_height),
        ("--delta-seconds", ax.delta_time),
        ("--anchor-height", ax.anchor_height),
        ("--anchor-time", ax.anchor_time),
    ] {
        if let (Some(v), false, None) = (v, shapes, later) {
            have.push(format!("`{flag} {v}`"));
        }
    }
    if inputs.epochs && !shapes && later.is_none() {
        have.push("`--epochs`".to_owned());
    }
    if !shapes && later.is_none() && card.ev.slot_count() > 1 {
        if let Some(name) = &inputs.slot_preset {
            // A preset of rows, by that name (R4-2).
            have.push(format!("`--preset {name}`"));
        } else {
            let rows: Vec<String> = (1..card.ev.slot_count())
                .map(|s| format!("row {s}: {}", card.ev.row(s)))
                .collect();
            // Short tables are listed; a long one is the file the reader
            // already has (the note would run to pages in every kit).
            let listed = rows.join("; ");
            have.push(if listed.len() <= ROWS_LISTED_MAX {
                format!("the `--slots` rows ({listed})")
            } else {
                format!(
                    "the `--slots` file of its {} rows, as it was given to `{verb}`",
                    rows.len()
                )
            });
        }
    }
    if !shapes && later.is_none() && card.ev.slot_count() == 1 {
        // `create` has no default slot table (spec §5b): a one-slot card is
        // re-minted with `--preset none` (errata E53 Minors review r1, nit 6).
        have.push(format!(
            "a card of slot 0 alone (`{verb}` takes `--preset none`; it has no default slot table)"
        ));
    }
    let (roles, heir_cards) = match plain {
        Some(h) => plain_roles(card, h),
        None => (inputs.roles.clone(), inputs.heir_cards.clone()),
    };
    if !roles.is_empty() {
        let roles: Vec<String> = roles
            .iter()
            .map(|r| format!("`--role {}`", crate::shell::word(r)))
            .collect();
        have.push(format!("the roles ({})", roles.join(", ")));
    }
    // The heir card modes (journeys r5 R5-8(a)): without them a re-mint
    // reprints every heir's kit as sealed.
    if inputs.heirs {
        have.push(if heir_cards.is_empty() {
            "the heir card modes (no `--heir-card`: an heir role not named is sealed)".to_owned()
        } else {
            let modes: Vec<String> = heir_cards
                .iter()
                .map(|m| format!("`--heir-card {}`", crate::shell::word(m)))
                .collect();
            format!(
                "the heir card modes ({}; an heir role not named is sealed)",
                modes.join(", ")
            )
        });
    }
    if let (Some(m), None) = (&inputs.seat_map, later) {
        // The hot seat by its child's letter: `hot` needs the hot flags.
        let m = match plain {
            Some(h) => m
                .split(',')
                .map(str::trim)
                .map(|x| {
                    if x == "hot" {
                        letter_char(h.child_letter).to_string()
                    } else {
                        x.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join(","),
            None => m.clone(),
        };
        have.push(format!(
            "the seat map (`--seat-map {}`)",
            crate::shell::word(&m)
        ));
    }
    if let (Some(marks), false, None) = (&card.own_wallet, shapes, later) {
        let own: Vec<String> = marks
            .iter()
            .enumerate()
            .filter(|(_, m)| matches!(m, OwnMark::Marked { .. }))
            .map(|(i, _)| (i + 1).to_string())
            .collect();
        if !own.is_empty() {
            have.push(format!("`--own-wallet {}`", own.join(",")));
        }
    }
    if !upgrade && later.is_none() && !inputs.rounds.is_empty() {
        let rounds: Vec<String> = inputs
            .rounds
            .iter()
            .map(|r| format!("`--round {}`", crate::shell::word(r)))
            .collect();
        have.push(format!("the seats' rounds ({})", rounds.join(", ")));
    }
    if !card.fingerprints {
        have.push("`--no-fingerprints`".to_owned());
    }
    // The bundle by the flags of its entries, the hot child's own entry
    // left to the hot child's item (journeys r6 R6-5(d)).
    let hot_entry = card.hot.map(|h| h.entry_text());
    let entries: Vec<&BundleEntry> = card
        .bundle
        .iter()
        .filter(|e| Some(entry_text(e)) != hot_entry)
        .collect();
    if !entries.is_empty() && later.is_none() {
        // Each account by its value; a card by its flag and what it is, its
        // strings being the holder's (spec §7 re-mint lines).
        let flags: Vec<String> = entries
            .iter()
            .map(|e| match e {
                BundleEntry::Account { .. } => {
                    format!("`--bundle-account {}`", entry_text(e))
                }
                BundleEntry::Card { .. } | BundleEntry::Md1 { .. } => {
                    format!("`--bundle-card` with {}", entry_text(e))
                }
            })
            .collect();
        have.push(format!(
            "the bundle ({} entr{}: {})",
            entries.len(),
            if entries.len() == 1 { "y" } else { "ies" },
            flags.join(", ")
        ));
    }
    if let Some(h) = later.and_then(|ch| ch.hot_kept) {
        // AT84 refuses `--hot-child` on this run (plan review r2 s9-10 I-1).
        have.push(format!(
            "no `--hot-child` (seat @{h} keeps its hot child: give its key in `--keys` as `@{h}=` the `[fingerprint/path]xpub` record the hot device exports at seat @{h}'s origin path, or the seat's mk1 plate in a kit that holds one, as any kept seat's)"
        ));
    } else if let (Some(h), None) = (card.hot, plain) {
        let history = if inputs.hot_history.is_empty() {
            String::new()
        } else {
            format!(
                ", hot child {} of seed {}: re-mint with {}",
                h.child_text(),
                letter_char(h.parent),
                inputs.hot_history.join(", ")
            )
        };
        have.push(format!(
            "`--hot-child {}:{}`{}{history}",
            letter_char(h.parent),
            h.length.words(),
            h.seat
                .filter(|_| later.is_none())
                .map_or(String::new(), |i| format!(
                    " with `--hot @{}`",
                    typed_seat(card, i)
                ))
        ));
    }
    // The tip and the release (journeys r6 R6-5(c)): the open test and the
    // guardrails read the tip, and a later release may refuse it.
    if let Some((height, time)) = inputs.tip {
        have.push(format!(
            "`--height {height} --time {time}`, this run's tip, with `mr` {}: re-mint at that tip with that release, kept with this kit; a later release may refuse that tip, a mainnet tip below its anchor with no override",
            inputs.release
        ));
    }
    // `--heir-holds-hot-path` only where the kits' hot-path decision
    // needed it (journeys r6 R6-5(d)).
    let mut consents: Vec<String> = inputs
        .consents
        .iter()
        .filter(|f| hot_path_needed || f.as_str() != "--heir-holds-hot-path")
        // Consents of a hot child's run.
        .filter(|f| plain.is_none() || !matches!(f.as_str(), "--heir-holds-hot-path"))
        .map(|f| format!("`{f}`"))
        .collect();
    // An addendum's kept seats have the plates of the cards it follows, which
    // name those cards' wallets. `create` takes them by the fingerprints that
    // these cards declare; without one it asks for the flag.
    if later.is_some_and(|ch| ch.flag == "--addendum-to")
        && card.later.as_ref().is_some_and(|l| l.undeclared)
        && !consents.iter().any(|f| f == "`--accept-tie-mismatch`")
    {
        consents.push(
            "`--accept-tie-mismatch` (only if the run refuses the mk1 plates minted for a card before this one)"
                .to_owned(),
        );
    }
    // On a card without fingerprints, a seat whose letter a seed or
    // `--word1` confirmed (spec §7 kit notes, journeys r7 J1 N-5); on one
    // with them, a seat it declares `00000000` for and does not key whose
    // letter a seed confirmed (spec PR 67 (10)'s kept changes): the caller
    // lists only those.
    for j in &inputs.checked_letters {
        consents.push(format!(
            "`--accept-typed-letter @{j}` (this run checked seat @{j}'s letter against its seed; a re-mint without that seed takes it as typed, and the digest the re-mint must give checks it again)"
        ));
    }
    // The former hot seat's letter, which no given seed confirms.
    if let Some(j) = plain
        .and_then(|h| h.seat)
        .filter(|_| !card.fingerprints)
        .map(|i| typed_seat(card, i))
        .filter(|j| !inputs.checked_letters.contains(j))
    {
        consents.push(format!("`--accept-typed-letter @{j}`"));
    }
    // `upgrade`, on a card with fingerprints: each seat of two or more, which
    // this run's seeds spared the consent and a re-mint without them does not
    // (errata E139).
    for (i, shares) in remint_typed_seats(card, plain) {
        let j = u32::from(i);
        if inputs.named_letters.contains(&j) || inputs.checked_letters.contains(&j) {
            continue;
        }
        if plain.is_none() && inputs.seed_letters.contains(&i) {
            consents.push(format!(
                "`--accept-typed-letter @{j}` (this run checked seat @{j}'s letter against its seed; a re-mint without that seed takes it as typed, and the digest the re-mint must give checks it again)"
            ));
            continue;
        }
        let why = if shares {
            format!(
                "seat @{j} shares its origin path with another seat: a re-mint without the seeds this run was given takes their letters as typed"
            )
        } else {
            format!(
                "a re-mint without the seeds this run was given takes seat @{j}'s letter and another's as typed"
            )
        };
        // The card without the hot child has another digest.
        let check = if plain.is_some() {
            ""
        } else {
            ", and the digest the re-mint must give checks them"
        };
        consents.push(format!("`--accept-typed-letter @{j}` ({why}{check})"));
    }
    if !consents.is_empty() {
        have.push(format!("the consent flags ({})", consents.join(", ")));
    }
    if inputs.check_all_epochs {
        have.push("`--check-all-epochs`".to_owned());
    }
    // `create` and `upgrade` take a run without it as mainnet.
    if card.network != Network::Main {
        have.push(format!("`--network {}`", card.network));
    }
    have.push(format!("and {REMINT_SIBLING}"));
    if let Some(h) = plain {
        return same_wallet_note(card, h, sheet, &have.join(", "));
    }
    // The digest check, the kit's own digest filled in (spec PR 64 item (1),
    // §7 kit notes; review r249 M-2, r250 M-1: in a re-mint it is the only
    // check of a seating the bindings, the map and `--word1` all got wrong,
    // and a user who copied the digest the re-mint prints would always
    // pass). On a moved kit this run's card is the current set's.
    format!(
        "to re-mint this card if it is lost (`mr {verb}` is deterministic: the same inputs give the same card, set id {}; check the re-minted card with `mr verify {} --network {} --digest {d}` before you use it: {d} is this kit's digest, never the one the re-mint itself prints): {}{}",
        card.set_id,
        crate::guard::CARD_PLACEHOLDER,
        card.network,
        if upgrade {
            remint_upgrade_keys(&card.set_id, inputs.horizon, sheet)
        } else if later.is_some() {
            crate::chain_text::remint_later_keys(&remint_sheet_keys(sheet))
        } else {
            remint_create_keys(inputs.horizon, sheet, inputs.typed_numbering)
        },
        have.join(", "),
        d = card.digest,
    )
}

/// The seats whose typed letters an `upgrade` re-mint of `card` from its note,
/// which gives no seed of a cold seat, asks `--accept-typed-letter` for on a
/// card with fingerprints: every one where they are two or more (spec §5c,
/// errata E139), each with whether it shares its origin path with another
/// of them (never on the path convention, whose paths all differ). The hot
/// seat is among them only in a re-mint with no hot child (`plain`); else its
/// letter is its child's.
fn remint_typed_seats(card: &KitCard, plain: Option<&KitHot>) -> Vec<(u8, bool)> {
    if card.ctx.verb != Verb::Upgrade || !card.fingerprints {
        return Vec::new();
    }
    let hot = card
        .hot
        .as_ref()
        .and_then(|h| h.seat)
        .filter(|_| plain.is_none());
    let typed: Vec<u8> = (0..card.n()).filter(|i| hot != Some(*i)).collect();
    if typed.len() < 2 {
        return Vec::new();
    }
    let shares = |i: u8| {
        card.explicit_paths.as_ref().is_some_and(|p| {
            typed
                .iter()
                .any(|&k| k != i && p.get(usize::from(k)) == p.get(usize::from(i)))
        })
    };
    typed.iter().map(|&i| (i, shares(i))).collect()
}

/// Stored seat `i` as the run's own command reads it: its typed number on
/// `create`, its stored one on `upgrade`.
fn typed_seat(card: &KitCard, i: u8) -> u32 {
    match card.remint.typed_numbers.get(&i) {
        Some(&j) if card.ctx.verb != Verb::Upgrade => j,
        _ => u32::from(i),
    }
}

/// Which re-mint lines a kit's contents can follow. A card with a hot child
/// is made from the parent seed of that child (`--hot-child` derives the
/// child from it), so only a kit that holds that seed can make it again.
enum RemintRoad<'a> {
    /// The run's own inputs.
    Same,
    /// A card of the same wallet, with no hot child: a first card's kit.
    SameWallet(&'a KitHot),
    /// No card: a later card's kit (its hot child is bound to the cards it
    /// follows).
    None(&'a KitHot),
}

fn remint_road<'a>(card: &'a KitCard, r: Option<&RoleDecl>) -> RemintRoad<'a> {
    match (&card.hot, r) {
        (Some(h), Some(r)) if !r.lists_letter(h.parent) => match &card.remint.chain {
            None => RemintRoad::SameWallet(h),
            // A kept hot child is not derived again.
            Some(ch) if ch.hot_kept.is_some() => RemintRoad::Same,
            Some(_) => RemintRoad::None(h),
        },
        _ => RemintRoad::Same,
    }
}

/// The run's `--role` and `--heir-card` values for a card with no hot child.
/// The child's own letter, where it fills a seat, stands for `hot` in a
/// co-signer's or the creator's role; where only an heir lists `hot`, or no
/// role does, it goes to the roles that hold the parent, since an heir's kit
/// that spends today is refused. The parent's letter stays only where another
/// seat or a bundle entry uses it. A role left with no letter is the
/// creator's, or is left out.
fn plain_roles(card: &KitCard, h: &KitHot) -> (Vec<String>, Vec<String>) {
    let seat_uses =
        (0..card.n()).any(|i| h.seat != Some(i) && card.seats[usize::from(i)].letter == h.parent);
    let bundle_uses = card.bundle.iter().any(|e| {
        entry_text(e) != h.entry_text()
            && matches!(e, BundleEntry::Account { seed: AccountSeed::Letter { letter, .. }, .. }
                if *letter == h.parent)
    });
    let roles: Vec<RoleDecl> = card
        .remint
        .roles
        .iter()
        .filter_map(|t| parse_role(t).ok())
        .collect();
    let holds_hot = |r: &RoleDecl| r.lists_hot() && !r.role.is_heir_kind();
    let any_holds_hot = roles.iter().any(holds_hot);
    let mut out = Vec::new();
    let mut left_out = Vec::new();
    for mut r in roles {
        let takes_child = if any_holds_hot {
            holds_hot(&r)
        } else {
            r.lists_letter(h.parent)
        };
        r.listed.retain(|l| match l {
            Listed::Hot => false,
            Listed::Seed(s) => seat_uses || bundle_uses || s.letter != h.parent,
        });
        if h.seat.is_some() && takes_child {
            r.listed.push(Listed::Seed(SeedRef::letter(h.child_letter)));
        }
        if r.listed.is_empty() && matches!(r.role, Role::Heir | Role::Cosigner) {
            left_out.push(r.name);
        } else {
            out.push(r.text());
        }
    }
    let modes = card
        .remint
        .heir_cards
        .iter()
        .filter(|m| {
            !m.split_once('=')
                .is_some_and(|(name, _)| left_out.iter().any(|x| x == name.trim()))
        })
        .cloned()
        .collect();
    (out, modes)
}

/// The first words of the lines that stand in for the re-mint lines in a kit
/// that cannot make its card again ([`remint_road`]).
fn no_remint_head(card: &KitCard, h: &KitHot) -> String {
    let p = letter_char(h.parent);
    format!(
        "if this card is lost: every other copy of it is the same card (check one with `mr verify {} --network {} --digest {}`). With no copy left, only a person who holds seed {p} can make this card again: its hot child {} is derived from that seed, which this kit does not hold",
        crate::guard::CARD_PLACEHOLDER,
        card.network,
        card.digest,
        h.child_text(),
    )
}

/// The re-mint note of a kit that lacks the hot child's parent seed: what it
/// can make alone, and with which inputs (`have`).
fn same_wallet_note(card: &KitCard, h: &KitHot, sheet: &[String], have: &str) -> String {
    let inputs = &card.remint;
    let keys = if card.ctx.verb == Verb::Upgrade {
        remint_upgrade_keys(&card.set_id, inputs.horizon, sheet)
    } else {
        remint_create_keys(inputs.horizon, sheet, inputs.typed_numbering)
    };
    // The hot seat is a seat like the others here.
    let keys = keys
        .replace("the key of every cold seat", "the key of every seat")
        .replace(
            "a seed never supplies a cold seat's key, and the hot seat's comes from the hot child",
            "a seed never supplies a seat's key",
        );
    format!(
        "{}. This kit alone can make a card of the same wallet, with set id {} and so the same addresses, that `mr export` and `mr member` read with this kit's seeds and plates; it has another digest and does not name the hot child {}. Run `mr {}` with the inputs below, and use the card it prints only if its set id is {} and `mr verify` prints `horizon: {} years` (the set id leaves the horizon out): {keys}{have}",
        no_remint_head(card, h),
        card.set_id,
        h.child_text(),
        if card.ctx.verb == Verb::Upgrade {
            "upgrade"
        } else {
            "create"
        },
        card.set_id,
        inputs
            .horizon
            .unwrap_or(crate::guard::DEFAULT_HORIZON_YEARS),
    )
}

/// Whether the card's re-mint lines take fold I's form (spec §7 *Re-mint
/// lines on a shapes or root-mode card*): the run was given a `--shapes` file
/// or a `--root`.
fn fold_i_sheet(card: &KitCard) -> bool {
    card.remint.shapes_file.is_some() || !card.roots.is_empty()
}

/// The re-mint lines of kit role `r` (a library caller's `None`): on a card
/// of fold I's form the sheet's first line, the note, the shapes file in full,
/// each seat's letter and key source, and, in the creator's kit of a `--root`
/// card, the mismatch line and the note that `--root` is never given to a
/// re-mint; any other card's one note ([`remint_note`]). `bag`: the lines of
/// a sealed heir's bag sheet. `sheet` as [`remint_note`]'s.
fn remint_lines(
    card: &KitCard,
    r: Option<&RoleDecl>,
    bag: bool,
    sheet: &[String],
    hot_path_needed: bool,
) -> Result<Vec<String>, Error> {
    use crate::error;
    let plain = match remint_road(card, r) {
        RemintRoad::Same => None,
        RemintRoad::SameWallet(h) => Some(h),
        RemintRoad::None(h) => {
            return Ok(vec![format!(
                "{}, and this kit makes no card alone. Its seeds and plates still spend with any copy of the card",
                no_remint_head(card, h)
            )]);
        }
    };
    let note = remint_note(card, sheet, hot_path_needed, plain);
    let Some(r) = r.filter(|_| fold_i_sheet(card)) else {
        return Ok(vec![note]);
    };
    let root_creator = r.role == Role::Creator && !card.roots.is_empty();
    let mut out = vec![
        if root_creator {
            error::REMINT_FIRST_ROOT
        } else if plain.is_some() {
            error::REMINT_FIRST_SAME_WALLET
        } else {
            error::REMINT_FIRST_OTHER
        }
        .to_owned(),
        note,
    ];
    if let Some(file) = &card.remint.shapes_file {
        let rows = &card.remint.rows_files;
        let fit = rows_files_fit(rows);
        let blocks = if card.remint.stored_shapes {
            "each template as the card stores it"
        } else {
            "every block verbatim"
        };
        out.push(if fit {
            format!("the shapes file, in full, {blocks} (give it to `create` as `--shapes FILE`):")
        } else {
            format!(
                "the shapes file, {blocks} (give it to `create` as `--shapes FILE`); missing here, too long for this sheet: the slot rows of {}. Keep a copy of {} with this kit: without it this card cannot be made again:",
                rows_files_named(rows),
                if rows.len() == 1 { "that file" } else { "those files" }
            )
        });
        out.extend(file.lines().map(|l| {
            if l.trim().is_empty() {
                String::new()
            } else {
                format!("  {l}")
            }
        }));
        for t in &card.remint.turned_rows {
            out.push(format!(
                "the rows file `{}` of block {}, every row, in the order of its template as printed above (write these rows, not the ones the run was given, as a file of that name in the folder where you run `mr`, or put the place you gave it in the `slots` line):",
                t.file, t.block
            ));
            out.extend(t.rows.iter().map(|r| format!("  {r}")));
        }
        for f in rows.iter().filter(|_| fit) {
            out.push(format!(
                "the slot rows file `{}` that a `slots` line above names, every row (write it as a file of that name in the folder where you run `mr`, or put the place you gave it in the `slots` line):",
                f.name
            ));
            out.extend(f.rows.iter().map(|l| format!("  {l}")));
        }
    }
    out.extend(seat_sources(card, r, bag, plain.is_some())?);
    if root_creator {
        let net = card.network.to_string();
        let base = crate::root::base(crate::root::coin(card.network));
        out.push(if card.root_record.is_some() {
            error::rr_remint_mismatch_line(&net, base)
        } else {
            error::remint_mismatch_line(&net, base)
        });
        out.push(error::REMINT_NO_ROOT.to_owned());
    }
    Ok(out)
}

/// One line per seat of a fold I re-mint sheet (spec §7 re-mint lines): the
/// seat's letter and its key's source. In the creator's kit a root child's
/// seat is "child of root \<n\>: …", else "ms1 plate \<L\>" or "mk1 plate";
/// in every other kit (a sealed heir's bag included) a root-child seat's mk1
/// plate is "mk1 plate of seat @j, in this bag" (or "kit"), never `mr child`
/// or the root.
/// `plain`: the lines of a card with no hot child ([`same_wallet_note`]).
fn seat_sources(
    card: &KitCard,
    r: &RoleDecl,
    bag: bool,
    plain: bool,
) -> Result<Vec<String>, Error> {
    let net = card.network.to_string();
    let held = card.covered(r);
    let mut out = Vec::new();
    for i in 0..card.n() {
        // An addendum's unused parent seat takes no key (J1 plan Q5).
        if card
            .remint
            .chain
            .as_ref()
            .is_some_and(|ch| ch.unused.contains(&i))
        {
            continue;
        }
        let letter = card.seats[usize::from(i)].letter;
        let root = card
            .roots
            .iter()
            .find(|x| x.letters.iter().any(|(l, _)| *l == letter));
        let child_seat = root.is_some() && card.hot_seat() != Some(i);
        let source = if card.hot_seat() == Some(i) && plain {
            if held.contains(&i) {
                format!("ms1 plate {}", letter_char(letter))
            } else {
                "mk1 plate".to_owned()
            }
        } else if card.hot_seat() == Some(i) {
            "the hot child's own key".to_owned()
        } else if let (Role::Creator, Some(x), true) = (r.role, root, child_seat) {
            let path = card.seat_path(i)?;
            if card.root_record.is_some() {
                crate::error::rr_remint_child_source(x.n, &net, letter_char(letter), &path)
            } else {
                crate::error::remint_child_source(x.n, &net, letter_char(letter), &path)
            }
        } else if held.contains(&i) {
            format!("ms1 plate {}", letter_char(letter))
        } else if child_seat {
            format!(
                "mk1 plate of seat @{i}, in this {}",
                if bag { "bag" } else { "kit" }
            )
        } else {
            "mk1 plate".to_owned()
        };
        out.push(format!(
            "seat @{i} (letter {}): {source}",
            letter_char(letter)
        ));
    }
    Ok(out)
}

/// The lines every kit ends with when [`KitCard::run_lines`] is set (errata
/// E51 "fix-list Minors and Nits", journey J3 F10): the card's network, as
/// every `mr` command for it takes it, and when each path of member (E, 0)
/// opens, E the first receivable epoch at the run's tip. After the set-id
/// and digest lines, before any line §7 `create` orders, so between no
/// two of them.
fn run_lines(
    card: &KitCard,
    r: &RoleDecl,
    remint: bool,
    hot_path_needed: bool,
) -> Result<Vec<String>, Error> {
    let net = card.network;
    let mut out = vec![format!(
        "network: {net}; every `mr` command for this card takes `--network {net}`"
    )];
    if remint {
        out.extend(remint_lines(card, Some(r), false, &[], hot_path_needed)?);
    }
    // One line per shape, each in card seats and with the shape's own
    // first receivable epoch (spec §3 *Shapes*; fold I final review, WA-I1).
    for sh in card.views() {
        let Some(e) = sh
            .ev
            .try_first_receivable_epoch(card.ctx.tip, card.ctx.lead)?
        else {
            continue;
        };
        let tip = card.ctx.tip;
        // In card seats, as `export::member_unlocks`: "2 of @0, @1, @2", never
        // the keys alone, which reads as all of them.
        let mut sets = sh.ev.member_key_sets(e, 0)?;
        if let Some(m) = sh.map {
            sets = crate::paths::CardSeatMap::new(m.to_vec()).key_sets_to_card(&sets);
        }
        let paths: Vec<String> = sets
            .iter()
            .map(|(p, q)| {
                // Each kind's latest lock: the path opens when all have.
                let most = |k: LockKind| {
                    p.locks
                        .iter()
                        .filter(|l| l.kind == k)
                        .map(|l| l.value)
                        .max()
                };
                let mut when = Vec::new();
                if let Some(h) = most(LockKind::Height) {
                    let date = if h > tip.height {
                        crate::tip::band_text(i128::from(h), tip)
                    } else {
                        format!("≈ {}", crate::tip::height_date(h, tip))
                    };
                    when.push(format!(
                        "from height {} ({date})",
                        crate::tip::fmt_int(i128::from(h)),
                    ));
                }
                if let Some(s) = most(LockKind::Time) {
                    when.push(format!("from {}", crate::tip::format_date(s)));
                }
                let rel = guard::relative_wait(&p.locks);
                if !rel.is_empty() {
                    when.push(rel);
                }
                if when.is_empty() {
                    when.push("any time".to_owned());
                }
                format!("{} {}", q.path_text(p), when.join(" and "))
            })
            .collect();
        out.push(card.tagged(
            sh.k,
            format!(
                "member ({e}, 0), the first receivable at this run's tip: {}",
                paths.join("; ")
            ),
        ));
    }
    Ok(out)
}

/// Each row's hand-out needs, with the creator's kit-note line built from
/// them by the branches that built it before (API M0R spec §6.1; mr1 §7
/// `create`: per row, the hand-out consents it needs, which the card does
/// not record). A row with a slot refusal has no entry, as it has no line.
/// It runs the row sweeps (`guard::lockup_window_verdict` is not memoised).
pub fn row_needs(card: &KitCard) -> Result<Vec<crate::api::typed::RowNeeds>, Error> {
    let mut out = Vec::new();
    // Every shape's rows (spec §6 *Per shape*); on a card of several shapes
    // each line begins `shape <k>: `.
    for v in card.views() {
        for s in 0..v.ev.slot_count() {
            if v.ev.slot_refusal(s).is_some() {
                continue;
            }
            let mut needs: Vec<&'static str> = Vec::new();
            let window = guard::lockup_window_verdict(v.ev, s, &card.ctx)?;
            let window_needed = window.refuses();
            for v in [guard::lockup_verdict(v.ev, s, &card.ctx)?, window] {
                if v.refuses() {
                    if let Some(f) = v.flag() {
                        needs.push(f);
                    }
                }
            }
            // A reorder: the hand-out refuses (and needs `--reorder-slot`) when
            // the order inverts at the first receivable epoch for a deposit at
            // the tip or later (spec §6, owner 2026-10-04 "Refuse at hand-out");
            // a row whose order changes only at later epochs names them apart
            // (errata E53 Minors review r1, M5; journey J4 N9; spec PR 32, r116
            // M-5).
            let mut reorder_later: Option<Vec<u64>> = None;
            if s > 0 {
                let reorder_row = guard::reorder_verdict(v.ev, s, &card.ctx, false)?;
                if reorder_row.refuses() {
                    let mut now = false;
                    for e in guard::window_first_epochs(v.ev, s, &card.ctx)? {
                        now |=
                            guard::reorder_handout(v.ev, e, s, card.ctx.tip, card.ctx.lead, false)?
                                .refuses();
                    }
                    if now {
                        if let Some(f) = reorder_row.flag() {
                            needs.push(f);
                        }
                    } else {
                        reorder_later = Some(guard::reorder_epochs(v.ev, s, &card.ctx)?);
                    }
                }
            }
            // An unmarked row the open test finds open at the first receivable
            // epoch (the open verdict's epochs, `guard::window_first_epochs`:
            // for `upgrade` not epoch 0 on a row of slot 1 and up unless it is
            // the first receivable one, spec §5, spec PR 24): `member` and
            // `address` refuse it without `--open-slot` (spec §6; errata E51
            // "fix-list Minors and Nits", journey J1). A marked row reaches
            // the card open only with its open-consent bit.
            let marked = s > 0
                && v.own_wallet
                    .and_then(|m| m.get(s - 1))
                    .is_some_and(|m| matches!(m, OwnMark::Marked { .. }));
            if s > 0 && !marked {
                let mut open = false;
                for e in guard::window_first_epochs(v.ev, s, &card.ctx)? {
                    open |= !guard::open_at_tip(v.ev, e, s, card.ctx.tip)?.is_empty();
                }
                if open {
                    needs.push("--open-slot");
                }
            }
            // A reorder that comes only later is no consent now: the line never
            // reads "needs no consent; ... and then needs `--reorder-slot`"
            // (errata E53 Minors review fold r2, N3).
            let flags: Vec<String> = needs.iter().map(|f| format!("`{f}`")).collect();
            let mut line = if flags.is_empty() && reorder_later.is_some() {
                format!("slot {s}: a hand-out needs no consent at present")
            } else if flags.is_empty() {
                format!("slot {s}: a hand-out needs no consent")
            } else {
                format!(
                    "slot {s}: a hand-out needs {}, which the card does not record",
                    flags.join(", ")
                )
            };
            if let Some(epochs) = &reorder_later {
                line.push_str(&format!(
                "; at {} the order of paths changes, and a hand-out there needs `--reorder-slot`",
                guard::epochs_label(epochs)
            ));
            }
            // The cap of spec §6 "How far `create` checks" stopped this row
            // early (*default*, spec PR 32): a lock-up row whose window `create`
            // passed, `--lockup-no-window` given or not (spec PR 37, r135 M-4),
            // adds the window's remedy (§7a step (2)); a row whose window
            // `create` refused needs the flag already.
            let checked_to = guard::capped_row(v.ev, s, &card.ctx)?;
            let mut window_may_refuse_later = false;
            if let Some(c) = checked_to {
                // `--reorder-slot` already named as needed: the tail does not
                // name it again (errata E55 nits; journeys J2 N6, J4 N3, J5 N5).
                let again = if needs.contains(&"--reorder-slot") {
                    ""
                } else {
                    ", which may then need `--reorder-slot`"
                };
                line.push_str(&format!(
                    ", checked to epoch {c}; a later epoch is checked at hand-out{again}"
                ));
                if guard::is_lockup(v.ev, s)? && !window_needed {
                    window_may_refuse_later = true;
                    // With `--reorder-slot` already named the tail takes its own
                    // verb (journeys r6 J5 N1).
                    line.push_str(if again.is_empty() {
                    ", which may then refuse for a short lock-up window; the `mr1` specification's §7a step (2) says what to do"
                } else {
                    ", or refuse for a short lock-up window; the `mr1` specification's §7a step (2) says what to do"
                });
                }
            }
            out.push(crate::api::typed::RowNeeds {
                shape: v.k,
                shape_tagged: !card.more_shapes.is_empty(),
                slot: s,
                needs,
                reorder_later,
                checked_to,
                window_may_refuse_later,
                line: card.tagged(v.k, line),
            });
        }
    }
    Ok(out)
}

/// Spec §7 `create` L10422-10428: per row, the hand-out consents it needs, which
/// the card does not record: the lines of [`row_needs`].
fn handout_consents(card: &KitCard) -> Result<Vec<String>, Error> {
    Ok(row_needs(card)?.into_iter().map(|r| r.line).collect())
}

/// Spec §5c L3233, §7 `create` L5119-5130: the bundle entries a kit cannot
/// restore. Never suggests a seed that fills a cold seat.
fn cannot_restore(
    card: &KitCard,
    r: &RoleDecl,
    roles: &[RoleDecl],
    hot_slots: &[usize],
) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    let seat_letter = |l: u8| {
        (0..card.n()).any(|i| card.hot_seat() != Some(i) && card.seats[usize::from(i)].letter == l)
    };
    for e in &card.bundle {
        let BundleEntry::Account { seed, .. } = e else {
            continue;
        };
        let text = entry_text(e);
        // Spec §5c: a seed that this successor does not use any more. No
        // advice to put its plate into a kit. A hot wallet's own device
        // spends it too.
        if let AccountSeed::Letter { letter, child } = seed {
            if card.gone_letters.contains(letter) && !r.lists_letter(*letter) {
                let l = letter_char(*letter);
                let (spends, may_have) = match child {
                    None => (
                        format!("seed {l} alone spends this account"),
                        format!("seed {l}"),
                    ),
                    Some(_) => (
                        format!("seed {l} alone, or the hot device alone, spends this account"),
                        "either".to_owned(),
                    ),
                };
                out.push(format!(
                    "{text}: not restorable from this kit: this card does not use seed {l} any more, and {spends}: if someone else may have {may_have}, its coins must be moved; if not, keep a plate that gives seed {l} back for it"
                ));
                continue;
            }
        }
        match seed {
            AccountSeed::Held => {
                if r.seeds().next().is_none() {
                    out.push(format!(
                        "{text}: not restorable from this kit: this account has no heir path"
                    ));
                }
            }
            AccountSeed::Letter {
                letter,
                child: Some(c),
            } => {
                if r.lists_letter(*letter) || r.lists_hot() {
                    continue;
                }
                let child = format!("{}/{}", c.length.words(), c.index);
                let p = letter_char(*letter);
                // When an heir's role lists `hot` (`--heir-holds-hot-path`)
                // this entry is the hot child, which that heir's kit holds
                // and restores: the wallet has an heir path through that
                // kit, so the note names it, with no "has no heir path" and
                // no "or list the hot child …" clause (spec §7 `create`
                // kit notes, journeys r8 J6 §4).
                let hot_heirs: Vec<String> = roles
                    .iter()
                    .filter(|h| h.role == Role::Heir && h.lists_hot())
                    .map(|h| h.name.clone())
                    .collect();
                let is_hot_child = card.hot.is_some_and(|h| {
                    h.parent == *letter && h.length == c.length && h.index == u32::from(c.index)
                });
                if is_hot_child && !hot_heirs.is_empty() {
                    out.push(format!(
                        "the cheap hot wallet {text} is not restorable from this kit ({}): keep in it only what you accept losing; the creator restores it from seed {p} {} at child {child}",
                        if let [one] = hot_heirs.as_slice() {
                            format!("heir {one}'s kit holds child {child}'s ms1 plate and restores it")
                        } else {
                            format!(
                                "heirs {}'s kits hold child {child}'s ms1 plate and restore it",
                                crate::seeds::and_list(&hot_heirs)
                            )
                        },
                        parent_passphrase_text(
                            card.hot
                                .filter(|h| h.parent == *letter)
                                .is_none_or(|h| h.parent_passphrase)
                        )
                    ));
                    continue;
                }
                let spends = match hot_phrase(card, hot_slots)? {
                    // No `--hot`: no hot path to name (r41 M-1).
                    None => "spends this wallet today".to_owned(),
                    Some(ph) => format!(
                        "spends the hot path {}{}, and this wallet today",
                        if ph.lead { "at (0, 0) today, " } else { "" },
                        ph.body
                    ),
                };
                let list = if r.kind() == Role::Helper || heir_no_hot_suggestion(card, r)? {
                    // The heir whose rerun fires, or whose role with `hot`
                    // would hold every seat: no suggestion, no flag named.
                    String::new()
                } else {
                    let mut with = r.clone();
                    with.listed.push(Listed::Hot);
                    format!(
                        ", or list the hot child in this kit's role (`{}`), which puts child {child}'s own ms1 plate here and {spends}",
                        with.text()
                    )
                };
                out.push(format!(
                    "the cheap hot wallet {text} has no heir path and is not restorable from this kit: keep in it only what you accept losing{list}; the creator restores it from seed {p} {} at child {child}",
                    // The run's hot child of this parent: whether the run
                    // gave the parent a passphrase (R4-17); with no hot
                    // child known, the spec's base text.
                    parent_passphrase_text(
                        card.hot
                            .filter(|h| h.parent == *letter)
                            .is_none_or(|h| h.parent_passphrase)
                    )
                ));
            }
            AccountSeed::Letter {
                letter,
                child: None,
            } => {
                if r.lists_letter(*letter) {
                    continue;
                }
                let parent = card.hot.is_some_and(|h| h.parent == *letter);
                if seat_letter(*letter) || parent {
                    out.push(format!(
                        "{text}: not restorable from this kit: this account has no heir path"
                    ));
                } else {
                    out.push(format!(
                        "{text}: not restorable from this kit: add seed {}'s ms1 plate to this kit's role if it should be",
                        letter_char(*letter)
                    ));
                }
            }
        }
    }
    Ok(out)
}

/// Spec §7 `create` L5250: the plates the hot seat adds, by the kit rule.
fn hot_plate_lines(card: &KitCard, kits: &[Kit]) -> Vec<String> {
    let (Some(h), Some(seat)) = (card.hot, card.hot_seat()) else {
        return Vec::new();
    };
    let p = letter_char(h.parent);
    kits.iter()
        .filter_map(|k| {
            let listed_parent = k
                .ms1
                .iter()
                .any(|m| matches!(m, Ms1Plate::Seed(r) if r.letter == h.parent));
            let listed_hot = k.ms1.iter().any(|m| matches!(m, Ms1Plate::HotChild { .. }));
            // The creator's kit lists no ms1 plate of a root-made parent: the
            // root plate restores it.
            let root = (k.role == Role::Creator && k.held.contains(&seat))
                .then(|| {
                    card.roots
                        .iter()
                        .find(|x| x.letters.iter().any(|(l, _)| *l == h.parent))
                })
                .flatten();
            if let (Some(x), false) = (root, listed_hot) {
                Some(format!(
                    "kit {}: no ms1 plate for hot seat @{seat}: root {}'s plate restores it (seed {p} is its child)",
                    k.label, x.n
                ))
            } else if listed_parent {
                Some(format!(
                    "kit {}: no ms1 plate for hot seat @{seat}: seed {p}'s plate restores it",
                    k.label
                ))
            } else if listed_hot {
                Some(format!(
                    "kit {}: child {}'s own ms1 plate for hot seat @{seat}",
                    k.label,
                    h.child_text()
                ))
            } else if k.mk1.contains(&seat) {
                Some(format!("kit {}: the mk1 plate of hot seat @{seat}", k.label))
            } else {
                // An executor-mode heir's kit holds no mk1 plate (spec §7
                // `create`: "none in an executor-mode heir's kit", §5c).
                None
            }
        })
        .collect()
}

/// Spec §5c L4255-L4266, §1a L1238: the hot-child parent warnings.
fn hot_parent_warnings(card: &KitCard, roles: &[RoleDecl]) -> Result<Vec<String>, Error> {
    // An addendum has no hot child of its own: its co-signers are warned for
    // the chain's hot parent (`chain_hot`), as the base card's are.
    let Some(h) = card.hot.or(card.chain_hot) else {
        return Ok(Vec::new());
    };
    let p = letter_char(h.parent);
    let mut out = Vec::new();
    for r in roles
        .iter()
        .filter(|r| r.kind() == Role::Cosigner && r.lists_letter(h.parent))
    {
        out.push(format!(
            "co-signer {} holds seed {p}, the hot child's parent, and so the hot path and the cheap hot wallet",
            r.name
        ));
    }
    // The single-sig cold-key line belongs to a card with a hot child.
    if card.hot.is_none() {
        return Ok(out);
    }
    let parent_seats: BTreeSet<u8> = (0..card.n())
        .filter(|&i| card.hot_seat() != Some(i) && card.seat_seed(i).letter == h.parent)
        .collect();
    let mut single = false;
    if !parent_seats.is_empty() {
        'shapes: for v in card.views() {
            let first = first_epoch(card, &v)?;
            for s in 0..v.ev.slot_count() {
                if v.ev.slot_refusal(s).is_some() {
                    continue;
                }
                // v({σ}) finite for a seat σ of the parent's seed, by §6's
                // counting reading (a `multi(1,…)` satisfied by one key; E29
                // with r43 M-8, r44 M-4); in any shape.
                let count = v.ev.member_count(first, s, Rate::Slow, card.ctx.tip)?;
                if v.local(&parent_seats)
                    .iter()
                    .any(|&x| count.value(&BTreeSet::from([x])).is_some())
                {
                    single = true;
                    break 'shapes;
                }
            }
        }
    }
    if single {
        out.push(format!(
            "seed {p} is a single-sig cold key and a BIP-85 root: the `mr1` specification (§1a) advises against it"
        ));
    }
    Ok(out)
}

/// Spec §5c L4310 (r27 M-1, r28 M-3): per row with the hot path on, the
/// owner-cold paths, and the warnings when none is open at once.
fn no_cold_owner_key(card: &KitCard, roles: &[RoleDecl]) -> Result<Vec<String>, Error> {
    let (Some(h), Some(hs)) = (card.hot, card.hot_seat()) else {
        return Ok(Vec::new());
    };
    let Some(creator) = roles.iter().find(|r| r.role == Role::Creator) else {
        return Ok(Vec::new());
    };
    let owner_cold: BTreeSet<u8> = (0..card.n())
        .filter(|&i| {
            let s = card.seat_seed(i);
            i != hs
                && creator.lists(&s)
                && !roles.iter().any(|r| r.role.is_heir_kind() && r.lists(&s))
        })
        .collect();
    let tip = card.ctx.tip;
    let mut out = Vec::new();
    let mut hot_rows = 0;
    let mut none_rows = 0;
    let mut hot_shape = 0;
    // Every shape's rows with the hot path on (the hot seat is in one shape
    // only); a line on a card of several shapes names its shape.
    for v in card.views() {
        let first = first_epoch(card, &v)?;
        for s in 0..v.ev.slot_count() {
            if v.ev.slot_refusal(s).is_some() {
                continue;
            }
            let count = v.ev.member_count(first, s, Rate::Nominal, tip)?;
            if !v.card(&count.seats()).contains(&hs) {
                continue;
            }
            hot_rows += 1;
            hot_shape = v.k;
            // The owner-cold seats' reading at 600 s (r44 M-4): finite, a
            // cold path; 0, one open at once; else its binding lock (r43 M-10).
            let cold = count.reading(&v.local(&owner_cold));
            match cold.wait {
                None => {
                    none_rows += 1;
                    out.push(card.tagged(v.k, format!(
                        "at slot {s} no cold owner key can spend: if the hot device is lost, your only recovery for deposits there is racing the thief with the hot key re-derived from seed {} to a plain cold single-sig wallet of yours",
                        letter_char(h.parent)
                    )));
                }
                Some(0) => {}
                Some(_) => out.push(card.tagged(v.k, format!(
                    "at slot {s} your cold path opens {}: if the hot device is lost, deposits there younger than that can only be raced for",
                    opens_text(cold.lock, card)
                ))),
            }
        }
    }
    if hot_rows > 0 && none_rows == hot_rows {
        out.push(if card.views().len() > 1 {
            format!("shape {hot_shape} has no cold owner key")
        } else {
            NO_COLD_OWNER_KEY.to_owned()
        });
    }
    Ok(out)
}

/// `<N blocks after each deposit | <duration> after each deposit | at
/// <date>>` for the binding lock of a locked owner-cold reading (spec §5c,
/// r43 M-10, M-2): a block wait as its block count and range (spec §17 row
/// 13), a time wait as a duration,
/// an absolute lock at its date.
fn opens_text(lock: Option<PathLock>, card: &KitCard) -> String {
    match lock {
        Some(l) => match l.kind {
            LockKind::Blocks => format!(
                "{} after each deposit",
                crate::hot::blocks_wait_text(i128::from(l.value))
            ),
            LockKind::Seconds => format!(
                "{} after each deposit",
                guard::fmt_duration(u64::try_from(l.value).unwrap_or(0) * 512)
            ),
            LockKind::Height if l.value > card.ctx.tip.height => format!(
                "at block {} ({})",
                crate::tip::fmt_int(i128::from(l.value)),
                crate::tip::band_text(i128::from(l.value), card.ctx.tip)
            ),
            LockKind::Height => format!("at {}", crate::tip::height_date(l.value, card.ctx.tip)),
            LockKind::Time => format!("at {}", crate::tip::format_date(l.value)),
        },
        None => "at once".into(),
    }
}

/// The closing line of a bundle checklist (spec §3 "Bundle list", r18 M4).
pub const BUNDLE_NEWER_CARDS: &str =
    "cards made after this one cannot appear in this list: look for newer cards too";

/// One bundle entry as a checklist item (spec §3: "`export` and `decode`
/// print the list as a checklist ("also scan: `mr1` set 3f2a…; BIP 84
/// account 0 of every seed you hold (at most 16); BIP 86 account 0 (and BIP
/// 44, 49, 84) of child 24/0 of seed A (letter K), at
/// `m/83696968'/39'/0'/24'/0'` of seed A (with seed A's passphrase, if any;
/// the child has none of its own)"), journeys r4 R4-17). Prefixes print as
/// the hex the card holds.
pub fn checklist_item(e: &BundleEntry) -> String {
    match e {
        BundleEntry::Card { set_id_prefix } => format!("`mr1` set {set_id_prefix:08x}…"),
        BundleEntry::Md1 { policy_id_prefix } => {
            format!("the md1 wallet whose policy id starts {policy_id_prefix:08x}")
        }
        BundleEntry::Account {
            seed,
            purpose,
            account,
        } => {
            let p = purpose.number();
            match seed {
                AccountSeed::Held => {
                    format!("BIP {p} account {account} of every seed you hold (at most 16)")
                }
                AccountSeed::Letter {
                    letter,
                    child: None,
                } => format!("BIP {p} account {account} of seed {}", letter_char(*letter)),
                AccountSeed::Letter {
                    letter,
                    child: Some(c),
                } => {
                    let others: Vec<String> = [44, 49, 84, 86]
                        .into_iter()
                        .filter(|n| *n != p)
                        .map(|n| n.to_string())
                        .collect();
                    let parent = letter_char(*letter);
                    format!(
                        "BIP {p} account {account} (and BIP {}) of child {}/{} of seed {parent} \
                         (letter {}), at `m/{}'/{}'/{}'/{}'/{}'` of seed {parent} (with seed \
                         {parent}'s passphrase, if any; the child has none of its own)",
                        others.join(", "),
                        c.length.words(),
                        c.index,
                        letter_char(c.child_letter),
                        crate::bip85::BIP85_PURPOSE,
                        crate::bip85::APP_BIP39,
                        crate::bip85::LANGUAGE_ENGLISH,
                        c.length.words(),
                        c.index,
                    )
                }
            }
        }
    }
}

/// A bundle list as the checklist `decode` and `export` print (spec §3,
/// "also scan: `mr1` set 3f2a…; BIP 84 account 0 of every seed you hold (at
/// most 16); …"): one "also scan: " line of the entries, in the card's
/// order, joined by "; ", then [`BUNDLE_NEWER_CARDS`]. Empty for an empty
/// list.
pub fn bundle_checklist(entries: &[BundleEntry]) -> Vec<String> {
    if entries.is_empty() {
        return Vec::new();
    }
    let items: Vec<String> = entries.iter().map(checklist_item).collect();
    vec![
        format!("also scan: {}", items.join("; ")),
        BUNDLE_NEWER_CARDS.to_owned(),
    ]
}

/// The epoch e' that ends item 4's line (spec §16 item 4) and its own
/// boundary, when it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaterEpoch {
    /// The epoch e'.
    pub epoch: u64,
    /// B' of e', a block height, when e' has a boundary.
    pub boundary: Option<i64>,
}

/// The ending of the reminder line (spec §16 item 4, forms (a) to (c)):
/// empty when there is no later epoch.
pub fn boundary_ending(later: Option<LaterEpoch>) -> String {
    match later {
        None => String::new(),
        Some(LaterEpoch {
            epoch,
            boundary: None,
        }) => {
            format!(", so for a coin deposited from then on pass `--epoch {epoch}` to `mr address`")
        }
        Some(LaterEpoch {
            epoch,
            boundary: Some(b),
        }) => {
            let b = crate::tip::fmt_int(i128::from(b));
            format!(
                ", so for a coin deposited from then on pass `--epoch {epoch}` to `mr address` before block {b}, and from block {b} on follow `mr current`"
            )
        }
    }
}

#[cfg(test)]
mod w14s2s2_tests {
    use super::*;

    #[test]
    fn w14s2s2_plan_ending_c_no_later_epoch() {
        assert_eq!(boundary_ending(None), "");
    }
}
