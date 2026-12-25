//! The closing check (spec §7, §8.7): I8's words as a command.

use mr_codec::sitting::closing::ClosingIn;
use std::path::Path;

/// Why an I8's command is refused.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// ST-CI-02 (`network`): its `--network` is not the plan's.
    Network,
    /// ST-CI-05: the words do not read; clap's first line.
    Parse(String),
}

/// Parses `["mr", "verify", <arg>…]` with `mr_cli::parse_cli`; its
/// `--network` must be the plan's.
pub fn argv(i8: &ClosingIn, plan_network: &str) -> Result<mr_cli::Cli, Refusal> {
    let mut words = vec!["mr".to_owned(), "verify".to_owned()];
    words.extend(i8.args.iter().cloned());
    let cli = mr_cli::parse_cli(&words)
        .map_err(|e| Refusal::Parse(e.to_string().lines().next().unwrap_or_default().to_owned()))?;
    let plan: mr_codec::Network = plan_network.parse().map_err(|_| Refusal::Network)?;
    if cli.network != plan {
        return Err(Refusal::Network);
    }
    Ok(cli)
}

/// Why an I8 cannot be used when it is read (§T10.4), in the order they are
/// checked; the text is the ST-CI-xx row.
#[derive(Debug, PartialEq, Eq)]
pub enum I8Error {
    /// ST-CI-01: `<ST-FILE reason>`.
    Unusable(String),
    /// ST-CI-02: the first differing of `plan-id`, `plan-sha256`, `network`.
    Differs(&'static str),
    /// ST-CI-06: its `handback-sha256` is not the hand-back written last.
    OtherHandBack,
    /// ST-CI-09: the least `record @<j>` for a seat the hand-back fills, and
    /// the ST-NAME of the key it gives that seat.
    FillsSeat(u32, String),
    /// ST-CI-07: `arg` lines, and the hand-back has no `hot` block.
    ArgNoHot,
    /// ST-CI-08: no `arg` line, and the hand-back has a `hot` block.
    HotNoArg,
    /// ST-CI-03.
    Passphrase,
    /// ST-CI-04.
    NoSeeds,
    /// ST-CI-05, or ST-CI-02 (`network`) for the command's `--network`.
    Command(Refusal),
}

/// What the closing file is read against: the hand-back this session wrote
/// last (§T10.4).
pub struct Written<'a> {
    /// SHA-256 of its bytes, 64 lowercase hex.
    pub sha256: &'a str,
    /// It has a `hot` block.
    pub has_hot: bool,
    /// Each seat it fills (a key's `record @<j>`, or `hot-seat @<j>`), with
    /// the ST-NAME of the key that fills it, ascending `<j>`.
    pub filled: &'a [(u32, String)],
}

impl I8Error {
    pub(crate) fn offline_text(&self, path: &Path, letter: char, hb: &Path) -> String {
        let why = match self {
            Self::OtherHandBack => {
                "was made from another hand-back than the one this sitting wrote last".to_owned()
            }
            Self::ArgNoHot => "includes a phone wallet check for a sitting without one".to_owned(),
            Self::HotNoArg => "omits the phone wallet check".to_owned(),
            Self::FillsSeat(j, name) => format!("fills seat @{j} already assigned to {name}"),
            _ => return self.text(path, letter, hb, false),
        };
        format!("The finalizer's closing file {} {why}.", path.display())
    }

    /// The row's text for the closing file at `path` and seed `letter`;
    /// `hb` is the hand-back's path, `tui` whether the TUI is drawing it
    /// (ST-CI-06's last clause is the TUI's).
    pub fn text(&self, path: &Path, letter: char, hb: &Path, tui: bool) -> String {
        let again = format!(
            "in mr-gui, read the hand-back {} again and make the wallet card (its mr1 strings) again",
            hb.display()
        );
        match self {
            I8Error::Unusable(why) => {
                format!("the closing file {} cannot be used: {why}", path.display())
            }
            I8Error::Differs(what) => format!(
                "the closing file {} is not this plan's: its {what} differs",
                path.display()
            ),
            I8Error::OtherHandBack => format!(
                "the closing file {} was made from another hand-back than the one this sitting wrote last ({}): {again}; mr-gui then writes the closing file again{}",
                path.display(),
                hb.display(),
                if tui {
                    ", and this screen goes on by itself"
                } else {
                    ""
                }
            ),
            I8Error::ArgNoHot => format!(
                "the closing file {} holds a phone wallet check, but this sitting's hand-back has no phone wallet: {again}",
                path.display()
            ),
            I8Error::HotNoArg => format!(
                "the closing file {} holds no phone wallet check, but this sitting's hand-back has a phone wallet: {again}",
                path.display()
            ),
            I8Error::FillsSeat(j, name) => format!(
                "the closing file {} fills seat @{j} from a key record typed in mr-gui, but this sitting's hand-back gives that seat to {name}: {again}",
                path.display()
            ),
            I8Error::Passphrase => format!(
                "the closing file gives --passphrase: mr-sitting gives seed {letter}'s passphrase itself; mr-gui leaves it out"
            ),
            I8Error::NoSeeds => "the closing file has no --seeds -".to_owned(),
            I8Error::Command(Refusal::Network) => format!(
                "the closing file {} is not this plan's: its network differs",
                path.display()
            ),
            I8Error::Command(Refusal::Parse(line)) => {
                format!("the closing file's command does not read: {line}")
            }
        }
    }
}

/// The placeholder an older mr-codec's printed command leaves after
/// `--seeds`, still taken in I8 in the place of `-` (E-SIT-61).
pub const SEEDS_YOU_HOLD: &str = "SEEDS_YOU_HOLD";

/// An accepted I8: its fields, and the parentage form's command when it has
/// `arg` lines.
pub struct Loaded {
    /// The I8 as read.
    pub i8: ClosingIn,
    /// The parsed parentage form (`arg` lines).
    pub cli: Option<mr_cli::Cli>,
    /// SHA-256 of the I8 bytes read, lowercase hex (I9's `closing-in-sha256`).
    pub sha256: String,
}

/// Reads I8 at `path` for the plan `(plan_id, plan_sha256, network)` and the
/// hand-back `w` (§T10.4); the checks in its order.
pub fn load(
    path: &Path,
    plan_id: &str,
    plan_sha256: &str,
    network: &str,
    w: &Written<'_>,
) -> Result<Loaded, I8Error> {
    let bytes =
        std::fs::read(path).map_err(|e| I8Error::Unusable(format!("cannot read the file: {e}")))?;
    let i8 = mr_codec::sitting::closing::parse_i8(&bytes)
        .map_err(|e| I8Error::Unusable(format!("line {}: {e}", e.line)))?;
    let sha256 = crate::session::sha256_hex(&bytes);
    if i8.plan_id != plan_id {
        return Err(I8Error::Differs("plan-id"));
    }
    if i8.plan_sha256 != plan_sha256 {
        return Err(I8Error::Differs("plan-sha256"));
    }
    if i8.network != network {
        return Err(I8Error::Differs("network"));
    }
    if i8.handback_sha256 != w.sha256 {
        return Err(I8Error::OtherHandBack);
    }
    let mut named: Vec<u32> = i8
        .records
        .iter()
        .filter_map(|r| {
            r.strip_prefix('@')
                .and_then(|r| r.split('=').next())
                .and_then(|j| j.parse().ok())
        })
        .collect();
    named.sort_unstable();
    for j in named {
        if let Some((_, name)) = w.filled.iter().find(|(s, _)| *s == j) {
            return Err(I8Error::FillsSeat(j, name.clone()));
        }
    }
    if !i8.args.is_empty() && !w.has_hot {
        return Err(I8Error::ArgNoHot);
    }
    if i8.args.is_empty() && w.has_hot {
        return Err(I8Error::HotNoArg);
    }
    if i8.args.is_empty() {
        return Ok(Loaded {
            i8,
            cli: None,
            sha256,
        });
    }
    if i8
        .args
        .iter()
        .any(|a| a == "--passphrase" || a.starts_with("--passphrase="))
    {
        return Err(I8Error::Passphrase);
    }
    if !i8
        .args
        .windows(2)
        .any(|w| w[0] == "--seeds" && (w[1] == "-" || w[1] == SEEDS_YOU_HOLD))
    {
        return Err(I8Error::NoSeeds);
    }
    let cli = argv(&i8, network).map_err(I8Error::Command)?;
    Ok(Loaded {
        i8,
        cli: Some(cli),
        sha256,
    })
}

/// Whether `line` is a `seed <n> read as <language>: <words>` line: the
/// card form's echo of a typed seed's words (mr-codec's seed reader). The
/// sitting never forwards, prints, shows or keeps one (secret defect
/// w1t-s5): its words are the seed.
fn carries_seed_words(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("seed ") else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && rest[digits..].starts_with(" read as ")
}

/// The `Io` of the parentage form: seed L's passphrase from RAM at every
/// secret question, nothing printed for a question, the end of input at any
/// other; the lines printed at once are kept (in a `Zeroizing` buffer: a
/// line may name a seed's fingerprint or path), except one that carries seed
/// words, which is dropped at receipt.
pub struct FormIo {
    pass: zeroize::Zeroizing<String>,
    /// The lines the run printed at once on stderr.
    pub lines: zeroize::Zeroizing<Vec<String>>,
}

impl FormIo {
    /// An `Io` answering with `pass`.
    pub fn new(pass: &str) -> FormIo {
        FormIo {
            pass: zeroize::Zeroizing::new(pass.to_owned()),
            lines: zeroize::Zeroizing::new(Vec::new()),
        }
    }
}

type IoResult = Result<Option<zeroize::Zeroizing<String>>, mr_codec::app::common::Failure>;

impl mr_codec::app::io::Io for FormIo {
    fn ask(&mut self, _question: &str) -> IoResult {
        Ok(None)
    }
    fn ask_until_empty(&mut self, _question: &str) -> IoResult {
        Ok(None)
    }
    fn ask_secret(&mut self, _question: &str) -> IoResult {
        Ok(Some(self.pass.clone()))
    }
    fn stderr_line(&mut self, line: &str) {
        if carries_seed_words(line) {
            return;
        }
        self.lines.push(line.to_owned());
    }
    fn stdout_is_terminal(&self) -> bool {
        false
    }
    fn heir_file_check(&mut self, _path: &Path) -> Result<(), mr_codec::app::common::Failure> {
        Err(mr_codec::app::common::Failure::invalid(
            "`--heir-file` is not part of the parentage form",
        ))
    }
    fn heir_file_write(
        &mut self,
        _path: &Path,
        _bytes: &[u8],
    ) -> Result<bool, mr_codec::app::common::Failure> {
        Err(mr_codec::app::common::Failure::invalid(
            "`--heir-file` is not part of the parentage form",
        ))
    }
}

/// The lines a check shows, in order, in a buffer that is wiped on drop.
pub type Lines = zeroize::Zeroizing<Vec<String>>;

/// Runs `req` with `network` under [`FormIo`] answering `pass` at a secret
/// question: the lines it shows (in order, on stderr) and its exit code. A
/// line that carries a seed's words (`seed <n> read as <language>: <words>`)
/// is never copied out of the api's report: it is dropped at receipt.
fn run_request(
    req: mr_codec::app::request::VerifyRequest,
    network: mr_codec::Network,
    pass: &str,
) -> (Lines, u8) {
    let mut io = FormIo::new(pass);
    let out = mr_codec::api::verify(req, network, &mut io);
    let mut lines = std::mem::take(&mut io.lines);
    // Every line `mr verify` would print, whatever its stream (E-SIT-37).
    for p in out.report.printed() {
        if p.seed_print && carries_seed_words(&p.text) {
            continue;
        }
        lines.push(p.text.into_owned());
    }
    if let Err(f) = &out.result {
        lines.push(format!("mr: {}", f.message));
    }
    let code = out.code();
    (lines, code)
}

/// Runs the parsed parentage form with `seeds` after `--seeds` and `pass`
/// for seed L's prompt: the lines it shows (in order, on stderr) and its
/// exit code.
pub fn run_form(cli: mr_cli::Cli, seeds: &str, pass: &str) -> (Lines, u8) {
    let network = cli.network;
    let mr_cli::Command::Verify(mut a) = cli.command else {
        unreachable!("I8's command is `mr verify`");
    };
    for s in &mut a.seeds.seeds {
        if s == "-" || s == SEEDS_YOU_HOLD {
            seeds.clone_into(s);
        }
    }
    run_request(a.take_request(), network, pass)
}

/// §T10.2 step 1: the card form, built field by field. `seeds` are the
/// words of each seed that fills a seat; `passphrases` are the
/// `<n>=<passphrase>` values (`n` from 1); `records` are I8's `record`
/// values.
pub fn run_card(
    cards: &[String],
    seeds: Vec<zeroize::Zeroizing<String>>,
    passphrases: Vec<zeroize::Zeroizing<String>>,
    records: &[String],
    network: mr_codec::Network,
) -> (Lines, u8) {
    let mut req = mr_codec::app::request::VerifyRequest::default();
    req.card = cards.to_vec();
    // The request wipes its own copies on drop; the inputs wipe theirs.
    req.seeds.seeds = seeds.iter().map(|s| s.to_string()).collect();
    req.passphrase = passphrases;
    req.keys.keys = records.to_vec();
    run_request(req, network, "")
}

/// A seat the hand-back fills, as §T10.2 step 3 (i) states it.
#[derive(Clone)]
pub struct Expect {
    /// `<j>`.
    pub seat: u32,
    /// The key's letter, A to P.
    pub letter: char,
    /// Its master fingerprint, 8 lowercase hex.
    pub fingerprint: String,
    /// Its path without `m/`.
    pub path: String,
    /// The ST-NAME of the key that fills it (ST-W-08's `<name>`).
    pub name: String,
}

/// §T10.2 step 3: the seat map. The ST-W-08 lines, ascending `<j>`, one per
/// seat; none when the card does not decode.
pub fn seat_map(
    cards: &[String],
    network: mr_codec::Network,
    expect: &[Expect],
    i8_seats: &[u32],
) -> Vec<String> {
    let Ok(card) = mr_codec::chunked::decode_strings(cards, network) else {
        return Vec::new();
    };
    let seating = mr_codec::seating::SeatingCard::of(&card, network);
    let paths = seating.paths().unwrap_or_default();
    let count = u32::try_from(seating.letters.len()).unwrap_or(u32::MAX);
    let mut seats: Vec<u32> = expect.iter().map(|e| e.seat).collect();
    seats.extend(0..count);
    seats.sort_unstable();
    seats.dedup();
    let mut out = Vec::new();
    for j in seats {
        if let Some(e) = expect.iter().find(|e| e.seat == j) {
            let ok = j < count && {
                let at = usize::try_from(j).unwrap_or(usize::MAX);
                let norm = |p: &str| p.trim_start_matches("m/").replace('h', "'");
                seating.letters.get(at).map(|l| char::from(b'A' + *l)) == Some(e.letter)
                    && u8::try_from(j)
                        .ok()
                        .and_then(|b| seating.fingerprint(b))
                        .map(|f| f.to_string())
                        .as_deref()
                        == Some(e.fingerprint.as_str())
                    && paths.get(at).map(|p| norm(&p.to_string())) == Some(norm(&e.path))
            };
            if !ok {
                out.push(format!("ERROR! Seat @{j} does not hold {}'s key!", e.name));
            }
        } else if j < count && i8_seats.iter().filter(|s| **s == j).count() != 1 {
            out.push(format!(
                "ERROR! Seat @{j} is filled by no seed of this sitting and by no key record typed in mr-gui!"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Refusal, argv};
    use mr_codec::sitting::closing::ClosingIn;

    const CARD: &str = "mr1pq2qzz3cjppatmxgqpqsgqpsfxh9q62f2p0nr6z9ddu2t08vknx6jst3uqj3t3dtvvke9h";

    /// K14's parentage line with mr-gui's values (quotes removed).
    fn i8(network: &str) -> ClosingIn {
        let words = [
            CARD,
            "--network",
            network,
            "--seeds",
            "-",
            "--keys",
            "KEY_1",
        ];
        ClosingIn {
            network: network.into(),
            plan_id: "0000000c".into(),
            plan_sha256: "ab".repeat(32),
            handback_sha256: String::new(),
            cards: Vec::new(),
            records: Vec::new(),
            args: words.iter().map(|w| (*w).to_owned()).collect(),
        }
    }

    #[test]
    fn ms_closing_i8_parse() {
        assert!(argv(&i8("signet"), "signet").is_ok());
        assert_eq!(argv(&i8("main"), "signet").err(), Some(Refusal::Network));
    }
}

#[test]
fn offline_refusal_guidance() {
    let path = Path::new("closing");
    let hb = Path::new("handback");
    for err in [
        I8Error::OtherHandBack,
        I8Error::ArgNoHot,
        I8Error::HotNoArg,
        I8Error::FillsSeat(4, "Bob".into()),
    ] {
        let text = err.offline_text(path, 'B', hb);
        assert!(
            text.contains("finalizer") && !text.contains("read the hand-back"),
            "{text}"
        );
        assert!(err.text(path, 'B', hb, true).contains("read the hand-back"));
    }
}

#[cfg(test)]
mod seat_map_tests {
    use super::{Expect, seat_map};

    const CARD: &str = "mr1pq2qzz3cjppatmxgqpqsgqpsfxh9q62f2p0nr6z9ddu2t08vknx6jst3uqj3t3dtvvke9h";

    /// The network CARD decodes on, and an Expect per seat built from the card itself.
    fn truth() -> (mr_codec::Network, Vec<Expect>) {
        for net in [
            mr_codec::Network::Signet,
            mr_codec::Network::Testnet,
            mr_codec::Network::Regtest,
            mr_codec::Network::Main,
        ] {
            let Ok(card) = mr_codec::chunked::decode_strings(&[CARD.to_owned()], net) else {
                continue;
            };
            let s = mr_codec::seating::SeatingCard::of(&card, net);
            let paths = s.paths().unwrap_or_default();
            let out = (0..s.letters.len())
                .map(|j| Expect {
                    seat: j as u32,
                    letter: char::from(b'A' + s.letters[j]),
                    fingerprint: s
                        .fingerprint(j as u8)
                        .map(|f| f.to_string())
                        .unwrap_or_default(),
                    path: paths.get(j).map(|p| p.to_string()).unwrap_or_default(),
                    name: format!("key {j}"),
                })
                .collect();
            return (net, out);
        }
        panic!("CARD decodes on no network");
    }

    /// REPLACE the w1t_line wide_check seat names (ST-W-08 on route 2, closing.rs:363): the
    /// card's own seats give no line; a wrong letter, fingerprint or path, two seats swapped and a
    /// seat past the card's end each give (a); a seat no seed or record fills gives (b); a card that
    /// does not decode gives no line.
    #[test]
    fn ms_seat_map_forms() {
        let (net, e) = truth();
        let cards = vec![CARD.to_owned()];
        assert!(
            seat_map(&cards, net, &e, &[]).is_empty(),
            "the card's own seats"
        );
        let a = |j: u32, n: &str| format!("ERROR! Seat @{j} does not hold {n}'s key!");
        let mut w = e.clone();
        w[0].letter = if w[0].letter == 'P' { 'O' } else { 'P' };
        assert_eq!(seat_map(&cards, net, &w, &[]), [a(0, "key 0")], "letter");
        let mut w = e.clone();
        w[0].fingerprint = "00000000".into();
        assert_eq!(
            seat_map(&cards, net, &w, &[]),
            [a(0, "key 0")],
            "fingerprint"
        );
        let mut w = e.clone();
        w[0].path = "1h/2h".into();
        assert_eq!(seat_map(&cards, net, &w, &[]), [a(0, "key 0")], "path");
        assert!(e.len() >= 2, "fixture needs two seats");
        assert_ne!(e[0].fingerprint, e[1].fingerprint);
        {
            let mut w = e.clone();
            w[0].seat = 1;
            w[1].seat = 0;
            assert_eq!(
                seat_map(&cards, net, &w, &[]),
                [a(0, "key 1"), a(1, "key 0")],
                "swapped"
            );
        }
        let mut w = e.clone();
        let past = e.len() as u32;
        w.push(Expect {
            seat: past,
            name: "key x".into(),
            ..e[0].clone()
        });
        assert_eq!(
            seat_map(&cards, net, &w, &[]),
            [a(past, "key x")],
            "past the end"
        );
        let w: Vec<Expect> = e[1..].to_vec();
        let b = "ERROR! Seat @0 is filled by no seed of this sitting and by no key record typed in mr-gui!";
        assert_eq!(seat_map(&cards, net, &w, &[]), [b], "(b) no record");
        assert_eq!(seat_map(&cards, net, &w, &[0, 0]), [b], "(b) two records");
        assert!(
            seat_map(&cards, net, &w, &[0]).is_empty(),
            "one record fills it"
        );
        assert!(
            seat_map(&["mr1qqqq".to_owned()], net, &e, &[]).is_empty(),
            "no decode"
        );
    }
}
