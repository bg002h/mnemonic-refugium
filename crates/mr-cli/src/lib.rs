#![allow(missing_docs)]
//! `mr`: the Refugium `mr1` card tool (spec §7), as a library so `mr-sitting`
//! runs the same `root` and `child` bodies.
//!
//! The read-side verbs (plan M11), `export` (M12), `create` (M13a) and
//! `upgrade` (M13b) are implemented; the hidden developer verb `vectors`
//! writes the test-vector corpus (plan D12).

pub mod address;
pub mod child;
pub mod common;
pub mod create;
pub mod current;
pub mod decode;
pub mod exit_codes;
pub mod export;
pub mod gui_schema;
pub mod handout;
pub mod io;
pub mod keys;
pub mod lost_or_stolen;
pub mod member;
pub mod noecho;
pub mod out;
pub mod passphrase;
pub mod procedure;
pub mod repair;
pub mod request;
pub mod root;
pub mod seat;
mod stdin_once;
pub mod terminal;
pub mod units;
pub mod upgrade;
pub mod verify;
pub mod vocab;
#[cfg(not(unix))]
mod winacl;

use common::{CardString, Failure, Report, ReportWrite};

use clap::{Args, CommandFactory, Parser, Subcommand};
use mr_codec::Network;
use mr_codec::corpus::{MANIFEST_FILE, Manifest};
use std::path::PathBuf;
use zeroize::Zeroizing;

/// The stamp `mr --version` prints: the commit it was built from (build.rs).
pub const GIT_COMMIT: &str = env!("MR_GIT_COMMIT");

/// The root help's closing text: the procedures, then the exit-status
/// legend (errata E105; the exit-code spec's R11), last.
pub fn help_after() -> String {
    format!(
        "{}\n\n{}",
        mr_codec::error::help_procedures(),
        exit_codes::LEGEND
    )
}

/// Whether a card argument's value parser refused a secret (a seed phrase,
/// a seed-like word run) on the command line: set by [`common::CardString`]
/// and its siblings, read by [`clap_exit_code`].
pub static SECRET_ON_ARGV: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The flags whose values are input to the verb, not settings (the
/// exit-code spec's decision 2): a malformed one is an invalid input, 2,
/// even when clap's value parser refuses it. Every other value clap
/// refuses is a bad setting, 64.
pub const INPUT_FLAGS: &[&str] = &[
    "--time",
    "--height",
    "--epoch",
    "--slot",
    "--index",
    "--digest",
    "--set-id",
    "--seat-check",
    "--hot-record",
    "--hot-key",
    "--hot-parent-fp",
    "--hot-parent-passphrase",
    "--sibling",
    "--bundle-card",
    "--card",
    "--addendum-to",
    "--supersedes",
    "--grown",
    "--root-letters",
    "--child",
    "--seed-language",
    "--kits-updated",
    "--witness-descriptor",
    "--witness-md1",
    "--funded-address",
];

/// The exit code of a clap error (errata E105; the exit-code spec's
/// decision 2): 64 for the command line alone (an unknown flag or verb, a
/// missing argument, a conflict, a bad setting); 2 for a malformed input
/// value, a card argument included; 8 for a secret refused on a card
/// argument ([`SECRET_ON_ARGV`], which this call clears). Help and version
/// are not errors (0).
pub fn clap_exit_code(e: &clap::Error) -> u8 {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    if !e.use_stderr() {
        return exit_codes::OK;
    }
    // Read once and cleared, so an in-process caller's next error is judged
    // on its own (review N1); 8 only when the error clap reports is the card
    // parser's own refusal (a raw value-validation error naming no argument),
    // so a later unknown flag stays a usage error (final review M1).
    let secret = SECRET_ON_ARGV.swap(false, std::sync::atomic::Ordering::SeqCst);
    if secret && e.kind() == ErrorKind::ValueValidation && e.get(ContextKind::InvalidArg).is_none()
    {
        return exit_codes::REFUSED;
    }
    if !matches!(
        e.kind(),
        ErrorKind::InvalidValue | ErrorKind::ValueValidation
    ) {
        return exit_codes::USAGE;
    }
    // A flag given with no value is a missing argument.
    if e.kind() == ErrorKind::InvalidValue
        && matches!(e.get(ContextKind::InvalidValue), Some(ContextValue::String(v)) if v.is_empty())
    {
        return exit_codes::USAGE;
    }
    let arg = match e.get(ContextKind::InvalidArg) {
        Some(ContextValue::String(s)) => s.as_str(),
        // A raw error from a card argument's own parser names no argument.
        _ => return exit_codes::INVALID,
    };
    let flag = arg.split([' ', '=']).next().unwrap_or(arg);
    if !flag.starts_with('-') || INPUT_FLAGS.contains(&flag) {
        exit_codes::INVALID
    } else {
        exit_codes::USAGE
    }
}

/// Refugium `mr1` cards: create, verify, and derive the members of an
/// epoch-based wallet set.
#[derive(Parser)]
// `mr --version` names the commit it was built from (build.rs).
#[command(
    name = "mr",
    bin_name = "mr",
    version = concat!(env!("CARGO_PKG_VERSION"), " (", env!("MR_GIT_COMMIT"), ")"),
    about,
    // Spec §5c *If a seat's key is in doubt* and the thirteen procedure
    // sections: the procedures every seat, key and root refusal points to,
    // printed after the list of verbs.
    after_help = help_after()
)]
pub struct Cli {
    /// Network: main (default; `mainnet` is accepted too), signet, testnet or
    /// regtest. A Pubkeys TLV does not identify the network. Check it against your
    /// wallet before using the printed key origin paths.
    #[arg(long, global = true, default_value = "main", value_parser = parse_network)]
    pub network: Network,

    #[command(subcommand)]
    pub command: Command,
}

fn parse_network(s: &str) -> Result<Network, String> {
    s.parse::<Network>()
        .map_err(|_| "use main, signet, testnet or regtest".to_owned())
}

/// `decode`'s arguments: a card (one `mr1` string, or every string of a
/// chunk set) and the other cards of its chain (spec §5d).
#[derive(Args)]
pub struct DecodeArgs {
    /// The card's strings (one, or each chunk of a chunked card).
    #[arg(required = true, num_args = 1.., value_name = "mr1", value_parser = CardString { mr1_only: false, md1: false })]
    card: Vec<String>,
    #[command(flatten)]
    chain: common::ChainArgs,
}

/// `repair`'s strings.
#[derive(Args)]
pub struct RepairArgs {
    /// The strings to correct (one card: one string, or its chunk set).
    #[arg(required = true, num_args = 1.., value_name = "mr1 strings", value_parser = common::RepairString)]
    strings: Vec<String>,
}

/// `units`' input.
#[derive(Args)]
pub struct UnitsArgs {
    /// A template (one argument), a card (one `mr1` string or its chunk
    /// set), or an md1 card (its units in the order `upgrade --slots`
    /// takes).
    #[arg(num_args = 1.., value_name = "template|mr1", value_parser = CardString { mr1_only: false, md1: true }, required_unless_present = "template_preset", conflicts_with = "template_preset")]
    input: Vec<String>,
    /// A named wallet scheme instead of a template (as in `create`):
    /// owner-heir, 2of3-heir, 3of5-2heirs, or any of them with `-tr`.
    // `--template-preset` stays a hidden alias (errata E108).
    #[arg(long = "scheme", alias = "template-preset", value_name = "name")]
    template_preset: Option<String>,
    /// The shape k of a card with two or more shapes (0 … K − 1; default
    /// 0).
    #[arg(long, value_name = "k")]
    shape: Option<usize>,
}

/// Spec §7a: the advisory `address --help` carries (no code checks it).
const PRESIGNED_MOVES: &str = "Presigned moves (§10) stay broadcastable until their inputs are \
spent and do not protect coins past the epoch deadline: migrate to a fresh epoch before leaving, \
and on return treat the transaction as live until its coins are moved. Their fee is fixed at \
signing, so they need a fee ladder or a P2A anchor (§10).";

#[derive(Subcommand)]
pub enum Command {
    /// Issue a new mr1 card from a template or preset.
    #[command(after_help = "Exit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O")]
    Create(Box<create::CreateArgs>),
    /// Issue an mr1 card that extends an existing md1 card.
    #[command(after_help = "Exit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O")]
    Upgrade(Box<upgrade::UpgradeArgs>),
    /// Re-read an engraved card and check it against ids, keys or seeds.
    #[command(after_help = "Exit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O")]
    Verify(Box<verify::VerifyArgs>),
    /// Print everything an mr1 card holds.
    #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
    Decode(DecodeArgs),
    /// Correct up to 4 substituted characters per mr1 string.
    #[command(after_help = "Exit bits: 2 invalid, 4 unverified, 8 refused, 16 corrected, 32 I/O")]
    Repair(RepairArgs),
    /// Print one member of the set as a descriptor, md1 card or policy.
    #[command(after_help = "Exit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O")]
    Member(member::MemberArgs),
    /// Derive one address of a member, for checking.
    #[command(after_help = format!("{PRESIGNED_MOVES}\n\nExit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O"))]
    Address(address::AddressArgs),
    /// Find the nearest epoch whose locks are at least a lead away.
    #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
    Current(current::CurrentArgs),
    /// List the units of a template or card.
    #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
    Units(UnitsArgs),
    /// Export watch-only descriptors for a wallet or an heir.
    #[command(after_help = "Exit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O")]
    Export(export::ExportArgs),
    /// Make a root from coin flips, dice rolls or pill draws, on the
    /// offline computer.
    #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
    Root(root::RootArgs),
    /// Re-find a root's children, on the offline computer.
    #[command(after_help = "Exit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O")]
    Child(child::ChildArgs),
    /// Say what to do when a plate, signer, card or root plate is lost,
    /// stolen or destroyed, from the cards alone.
    #[command(after_help = "Exit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O")]
    LostOrStolen(lost_or_stolen::LostOrStolenArgs),
    /// Print one procedure page by its name, or the list of pages.
    #[command(after_help = "Exit bits: 32 I/O")]
    Procedure(procedure::ProcedureArgs),
    /// Print the verbs and flags as one line of JSON for mnemonic-gui (developer verb).
    #[command(hide = true, name = "gui-schema")]
    #[command(after_help = "Exit bits: 32 I/O")]
    GuiSchema,
    /// Write the test-vector corpus (developer verb).
    #[command(hide = true)]
    #[command(after_help = "Exit bits: 2 invalid, 32 I/O")]
    Vectors {
        /// Directory to write the corpus into.
        #[arg(long)]
        out: PathBuf,
    },
}

/// The name of the verb a command line runs, as the holder types it (the
/// verb D5's refusal of a question after a whole-text stdin reader names).
fn verb_name(c: &Command) -> &'static str {
    match c {
        Command::Create(_) => "create",
        Command::Upgrade(_) => "upgrade",
        Command::Verify(_) => "verify",
        Command::Decode(_) => "decode",
        Command::Repair(_) => "repair",
        Command::Member(_) => "member",
        Command::Address(_) => "address",
        Command::Current(_) => "current",
        Command::Units(_) => "units",
        Command::Export(_) => "export",
        Command::Root(_) => "root",
        Command::Child(_) => "child",
        Command::LostOrStolen(_) => "lost-or-stolen",
        Command::Procedure(_) => "procedure",
        Command::GuiSchema => "gui-schema",
        Command::Vectors { .. } => "vectors",
    }
}

/// Runs the verb the command line names.
pub fn run(mut cli: Cli, r: &mut Report) -> Result<u8, Failure> {
    common::set_verb(verb_name(&cli.command));
    seeds_from_stdin(&mut cli.command)?;
    match cli.command {
        Command::Create(mut a) => create::run_args(&mut a, cli.network, r),
        Command::Upgrade(mut a) => upgrade::run(&mut a, cli.network, r),
        Command::Vectors { out } => write_vectors(&out),
        Command::GuiSchema => {
            // Spec §19 item 1: a pure function of the command tree; reads
            // nothing, and `--network` is ignored.
            r.line(gui_schema::build_schema(&Cli::command()).to_string());
            Ok(exit_codes::SUCCESS)
        }
        Command::Repair(a) => repair::run(&a.strings, cli.network, r),
        Command::Decode(a) => decode::run(&a.card, &a.chain.card, cli.network, r),
        Command::Units(a) => units::run(
            &a.input,
            a.template_preset.as_deref(),
            a.shape,
            cli.network,
            r,
        ),
        Command::Verify(mut a) => verify::run_args(&mut a, cli.network, r),
        Command::Member(mut a) => member::run_args(&mut a, cli.network, r),
        Command::Address(mut a) => address::run_args(&mut a, cli.network, r),
        Command::Current(a) => current::run(&a, cli.network, r),
        Command::Export(mut a) => export::run_args(&mut a, cli.network, r),
        Command::Root(a) => root::run(&a, cli.network, r),
        Command::Child(a) => child::run(&a, cli.network, r),
        Command::LostOrStolen(a) => lost_or_stolen::run(&a, cli.network, r),
        Command::Procedure(a) => procedure::run(&a, r),
    }
}

/// Plan D12 / §4: generate the corpus ([`mr_codec::corpus::generate`]; each
/// phase adds its families there).
fn write_vectors(out: &std::path::Path) -> Result<u8, Failure> {
    let io = |e: std::io::Error| Failure::io(format!("vectors: cannot write under `--out`: {e}"));
    let (manifest, files) = mr_codec::corpus::generate()?;
    manifest.validate()?;
    std::fs::create_dir_all(out).map_err(io)?;
    for f in &files {
        std::fs::write(out.join(&f.name), &f.contents).map_err(io)?;
    }
    std::fs::write(out.join(MANIFEST_FILE), manifest.to_json()).map_err(io)?;
    // The whole gate, over what was written.
    Manifest::validate_dir(out)?;
    Ok(exit_codes::SUCCESS)
}

/// Parses the command line, as `Cli::try_parse` does, and records for
/// `create` the order of its `--sibling`, `--bundle-card` and
/// `--sibling-keys` values, which the derived fields lose (each
/// `--sibling-keys` binds to the card flag before it; errata E47).
pub fn parse_cli(args: &[String]) -> Result<Cli, clap::Error> {
    use clap::FromArgMatches;
    use clap::parser::ValueSource;
    // The `--seat-check` values' positions as typed (spec §7), before the
    // card strings move.
    let _ = common::SEAT_CHECK_POSITIONS.set(common::seat_check_positions(args));
    let args = card_out_of_variadics(args);
    let m = Cli::command().try_get_matches_from(args.iter())?;
    // Whether `--network` was typed, before or after the verb (errata E51
    // item 10).
    let typed = |m: &clap::ArgMatches| m.value_source("network") == Some(ValueSource::CommandLine);
    let given = typed(&m) || m.subcommand().is_some_and(|(_, sm)| typed(sm));
    let _ = common::NETWORK_GIVEN.set(given);
    // Whether the verb names the tip in the reruns it prints (spec §7
    // `--network` *The tip in a rerun*, mr-batch-3 item (7), B3-MD1 (c)): the
    // verbs that take a tip do, and `export` when its run is given
    // `--height` (its tip is optional, and a run with `--epochs` refuses
    // it); `verify`, `lost-or-stolen`, `decode`, an `export` run without
    // `--height` and every other verb print the bare forms.
    let _ = common::RERUN_NAMES_TIP.set(m.subcommand().is_some_and(|(name, sm)| {
        matches!(
            name,
            "create" | "upgrade" | "address" | "member" | "current"
        ) || (name == "export"
            && sm.ids().any(|i| i.as_str() == "height")
            && sm.value_source("height") == Some(ValueSource::CommandLine))
    }));
    // Whether `--min-lead` was typed (spec PR 63 (6)): its default is a
    // value, so the derived field cannot tell.
    let _ = common::MIN_LEAD_GIVEN.set(m.subcommand().is_some_and(|(_, sm)| {
        sm.ids().any(|i| i.as_str() == "min_lead")
            && sm.value_source("min_lead") == Some(ValueSource::CommandLine)
    }));
    if let Some((_, sm)) = m.subcommand() {
        passphrase::note_order(sm);
    }
    let mut cli = Cli::from_arg_matches(&m)?;
    if let (Command::Create(a), Some(sm)) = (&mut cli.command, m.subcommand_matches("create")) {
        a.record_order(sm);
    }
    if let (Command::Upgrade(a), Some(sm)) = (&mut cli.command, m.subcommand_matches("upgrade")) {
        a.record_order(sm);
    }
    if let (Command::Verify(a), Some(sm)) = (&mut cli.command, m.subcommand_matches("verify")) {
        a.record_order(sm);
    }
    Ok(cli)
}

/// The prefixes of a verb's positional card strings, for the verbs with one
/// and a `--keys` or `--seeds` (errata E51 item 9). `upgrade` takes an md1
/// card; an `mr1` string typed after its `--keys` is hoisted too, so the
/// positional's refusal names it ("an md1 card argument is an mr1 string")
/// rather than clap's "required `<md1 card>` not provided" (errata E52
/// R2-52).
fn card_prefix(verb: &str) -> &'static [&'static str] {
    match verb {
        "verify" | "member" | "address" | "export" | "current" | "decode" => &["mr1"],
        "upgrade" => &["md1", "mr1"],
        _ => &[],
    }
}

/// The flags that take a variable number of values, so that clap gives
/// them a card typed after them: `--keys`, `--seeds`, `upgrade`'s
/// `--sibling-keys` (one or more each) and `export`'s `--try-seatings`
/// (an optional K) (errata E51 item 9; review r1-I-1, r1-N-6).
const VARIADIC: [&str; 5] = [
    "--keys",
    "--seeds",
    "--sibling-keys",
    "--try-seatings",
    "--hot-key",
];

/// The command line with each card string typed among the values of a run
/// of `VARIADIC` flags moved before the run's first flag, so it is the
/// verb's card
/// (errata E51 item 9; journeys J3 F6, J6 F10, J7 F1). Both flags take one
/// or more values, so clap gives them everything up to the next flag,
/// including a card typed after them as the manual's synopsis (`mr verify
/// [OPTIONS] <mr1>...`) shows; no key (an mk1 plate or a record) and no
/// seed (an ms1 plate or words) starts `mr1` or `md1`, so such a value is
/// always the card. The strings keep their order, so a chunk set split
/// around the flag reads as typed. Only values move; a usage error still
/// names each by its position as typed (`clap_message` is given the
/// original line).
pub fn card_out_of_variadics(args: &[String]) -> Zeroizing<Vec<String>> {
    let mut out: Zeroizing<Vec<String>> = Zeroizing::new(Vec::with_capacity(args.len()));
    let mut i = 0;
    let mut prefix: &[&str] = &[];
    while i < args.len() {
        let a = &args[i];
        out.push(a.clone());
        i += 1;
        if out.len() == 1 {
            continue;
        }
        if a == "--network" {
            if let Some(v) = args.get(i) {
                out.push(v.clone());
                i += 1;
            }
            continue;
        }
        if !a.starts_with('-') {
            prefix = card_prefix(a);
            break;
        }
    }
    if prefix.is_empty() {
        out.extend(args[i..].iter().cloned());
        return out;
    }
    let is_card = |s: &str| {
        prefix.iter().any(|prefix| {
            s.trim_start()
                .get(..prefix.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
        })
    };
    // Where the first flag of the current run of variadic flags sits in
    // `out`, while their values are read: a card goes before the run's
    // first flag, so it falls among no flag's values (review r1-I-1:
    // `--seeds S --keys K <mr1>`, J7 F1's order).
    let mut flag_at: Option<usize> = None;
    // Whether the current variadic flag has a value yet, and whether it
    // needs one (`--try-seatings` takes an optional K): a card that would
    // be the flag's first value stays in place (the rule of spec PR 42), so the flag's own refusal
    // names it, not clap's "a value is required" (errata E54 R4-8 (a);
    // journey J7 M-3).
    let mut has_value = false;
    let mut needs_value = false;
    while i < args.len() {
        let a = &args[i];
        i += 1;
        if a == "--" {
            out.push(a.clone());
            out.extend(args[i..].iter().cloned());
            break;
        }
        if a.len() > 1 && a.starts_with('-') {
            let variadic = VARIADIC
                .iter()
                .any(|f| a == f || a.strip_prefix(f).is_some_and(|r| r.starts_with('=')));
            flag_at = if variadic {
                flag_at.or(Some(out.len()))
            } else {
                None
            };
            has_value = a.contains('=');
            needs_value = variadic && !a.starts_with("--try-seatings");
            out.push(a.clone());
        } else if let (Some(at), true, true) = (flag_at, is_card(a), has_value || !needs_value) {
            out.insert(at, a.clone());
            flag_at = Some(at + 1);
        } else {
            has_value = true;
            out.push(a.clone());
        }
    }
    out
}

/// Installs the panic hook: a panic prints a fixed text through the writer,
/// never its payload (review M13a r5 r5-n-1).
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(out::panic));
}

/// What follows a subcommand's return: the report is written, a usage
/// error drops the usage-quiet trailer, a failure prints `mr: <message>`,
/// and a stdout write error other than a closed pipe fails the run. The
/// exit code.
pub fn finish(result: Result<u8, Failure>, mut report: Report) -> u8 {
    // A usage error prints no usage-quiet trailer line (`member`'s
    // Coldcard line; review PR24 r4 M-r4-1).
    if matches!(&result, Err(f) if f.code == exit_codes::USAGE) {
        report.drop_usage_quiet();
    }
    report.write();
    let code = match result {
        Ok(code) => code,
        Err(f) => {
            debug_assert!(
                f.keep
                    .as_ref()
                    .is_none_or(|k| f.message.contains(k.as_str())),
                "a kept text is part of its message"
            );
            out::Sink::stderr().line(format_args!("mr: {}", f.message));
            f.code
        }
    };
    // A stdout write error other than a closed pipe adds IO to the run's
    // other bits (review M11 r2 N-I-2; errata E105, the exit-code spec's
    // R8); a usage or internal code is kept.
    match out::WRITE_ERROR.get() {
        Some(e) => {
            out::Sink::stderr().line(format_args!(
                "{}: cannot write the output: {e}",
                out::program()
            ));
            exit_codes::add(code, exit_codes::IO)
        }
        None => code,
    }
}

/// The words of `phrase` that `text` carries as whole tokens.
#[cfg(test)]
fn leaked(text: &str, phrase: &str) -> Vec<String> {
    let tokens: std::collections::BTreeSet<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    phrase
        .split_whitespace()
        .filter(|w| tokens.contains(w))
        .map(str::to_owned)
        .collect()
}

/// Review M11 I-2: `{:?}` of the seed arguments holds no word.
#[cfg(test)]
#[test]
fn m11_fold_seed_args_debug_redacted() {
    let words = mr_codec::corpus_m10a::test_words(0, "m11");
    let a = seat::SeedArgs {
        seeds: vec![words.clone(), mr_codec::corpus_m10a::test_words(1, "m11")],
        seeds_file: Vec::new(),
        seed_language: Vec::new(),
        accept_seed_language: Vec::new(),
    };
    let d = format!("{a:?}");
    assert!(leaked(&d, &words).is_empty(), "{d}");
    assert!(d.contains("2 seeds"), "{d}");
}

/// Review M11 I-2: `{:?}` of a report holds no word after a words seed is
/// read, though the report prints the spec's "seed n read as" line.
#[cfg(test)]
#[test]
fn m11_fold_report_debug_redacted() {
    let words = mr_codec::corpus_m10a::test_words(0, "m11");
    let a = seat::SeedArgs {
        seeds: vec![words.clone()],
        seeds_file: Vec::new(),
        seed_language: Vec::new(),
        accept_seed_language: Vec::new(),
    };
    let mut r = Report::default();
    let set = a.read(&mut r).expect("read").expect("a seed");
    assert_eq!(set.seeds.len(), 1);
    let d = format!("{r:?}");
    assert!(leaked(&d, &words).is_empty(), "{d}");
    let d = format!("{a:?}");
    assert!(leaked(&d, &words).is_empty(), "{d}");
}

/// Review M12 r3 n-r3-1: a marked row's refusal names its slot once.
#[cfg(test)]
#[test]
fn m12_current_wallet_label_names_slot_once() {
    // n-r3-1: the slot is named once, wherever the text names it.
    assert_eq!(
        current::wallet_label("slot 2: no spending path", 2),
        "wallet at slot 2: no spending path"
    );
    assert_eq!(
        current::wallet_label("the card has no slot 2 (it has 2)", 2),
        "wallet: the card has no slot 2 (it has 2)"
    );
    assert_eq!(
        current::wallet_label("slot 12 is past the table", 1),
        "wallet at slot 1: slot 12 is past the table"
    );
    assert_eq!(
        current::wallet_label("member (0, 1) is invalid", 1),
        "wallet at slot 1: member (0, 1) is invalid"
    );
}

/// Review M13a r5 r5-n-1: a panic prints a fixed text and its location,
/// never its payload.
#[cfg(test)]
#[test]
fn m13a_fold_r5_panic_line_fixed() {
    assert_eq!(
        out::panic_line("crates/mr-cli/src/x.rs", 7),
        "mr: internal error (a bug) at crates/mr-cli/src/x.rs:7; please report it"
    );
}

/// Spec §5a L6501-6505 (spec PR 40 (3)): `member` and `address` exit 1
/// with "mr: internal error (a bug): the written form of the member at
/// epoch <e>, slot <s> fails its type or sanity check; please report it"
/// (`main` prints a failure as `mr: <message>`); the reason rust-miniscript
/// gives is not printed.
#[cfg(test)]
#[test]
fn pr40_written_form_error_cli_text() {
    let f = Failure::from(mr_codec::Error::WrittenFormInvalid {
        epoch: 7,
        slot: 3,
        reason: "a reason".into(),
    });
    assert_eq!(f.code, exit_codes::INTERNAL);
    assert_eq!(
        format!("mr: {}", f.message),
        "mr: internal error (a bug): the written form of the member at epoch 7, slot 3 fails its type or sanity check; please report it"
    );
}

/// Review M13a r2 r2-m-4: the warning printed before the passphrase
/// question when the terminal's echo cannot be turned off (mintty on
/// Windows; a terminal that refuses termios on unix).
#[cfg(test)]
#[test]
fn m13a_fold_r2_echo_shown_warning() {
    assert_eq!(
        noecho::Echo::Shown.warning().as_deref(),
        Some(
            "warning: the terminal's echo cannot be turned off here: the passphrase will be shown as it is typed"
        )
    );
    assert_eq!(noecho::Echo::NotTerminal.warning(), None);
}

/// Review M13a r6 r6-n-5: `role_why` restates `mr_codec::kits::parse_role`'s
/// grammar without the value; every `RoleGrammar` the library gives, over
/// a grid of names, roles and letter lists, gets a reason of the same kind
/// from `role_why`, never its fall-through "not a role". At the crate
/// root, so its test name is the TRACE row's (review M13a r7 r7-m-3).
#[cfg(test)]
#[test]
fn m13a_fold_r6_role_why_matches_library() {
    fn kind(why: &str) -> &'static str {
        [
            ("no `=`", "no ="),
            ("is empty", "empty name"),
            ("the name holds", "name holds"),
            ("unknown role", "unknown role"),
            ("trailing `:`", "trailing :"),
            ("listed twice", "twice"),
            ("is not a letter", "not a letter"),
            ("fingerprint", "fingerprint"),
        ]
        .iter()
        .find(|(k, _)| why.contains(k))
        .map_or("other", |(_, v)| v)
    }
    let names = ["alice", "", "a b", "a,b", "a#b", "a\tb"];
    let roles = [
        "creator",
        "heir",
        "cosigner",
        "co-signer",
        "helper",
        "owner",
        "",
        "Creator",
    ];
    let letters = [
        None,
        Some(""),
        Some("A"),
        Some("A,B"),
        Some("P"),
        Some("Q"),
        Some("Z"),
        Some("a"),
        Some("AB"),
        Some(","),
        Some("A,"),
        Some("A,A"),
        Some("A,a"),
        Some("hot"),
        Some("hot,hot"),
        Some("A#0123abcd"),
        Some("A#0123ABCD"),
        Some("A#0123abcd,a#0123ABCD"),
        Some("A#0123abcd,A"),
        Some("A#0123abc"),
        Some("A#xyzxyzxy"),
        Some("A#"),
        Some("#0123abcd"),
        Some("A,B#0123abcd,Q"),
        Some("é"),
    ];
    let mut values: Vec<String> = vec!["alice".into(), "=creator:A".into(), "alice=".into()];
    for n in names {
        for r in roles {
            for l in letters {
                values.push(match l {
                    None => format!("{n}={r}"),
                    Some(l) => format!("{n}={r}:{l}"),
                });
            }
        }
    }
    let mut checked = 0;
    for v in &values {
        if let Err(mr_codec::Error::RoleGrammar { why, .. }) = mr_codec::kits::parse_role(v) {
            let ours = create::role_why(v);
            assert_ne!(ours, "not a role", "{v:?}: the library says {why:?}");
            assert_eq!(kind(&ours), kind(&why), "{v:?}: {ours:?} against {why:?}");
            assert_ne!(kind(&why), "other", "{v:?}: {why:?}");
            checked += 1;
        }
    }
    assert!(checked > 500, "{checked}");
}

// ---- spec PR 41 (1) and review m-2/m-3/n-2/n-3 of the PR 40 build ----------
//
// The recovery wiring of the written-form assertion, run in-process on a
// card read through `common::TEST_LOWERING` (a `cfg(test)` hook: each card
// read in the thread is rebuilt with a faulty lowering, the stand-in for an
// implementation error; the shipped binary has no such hook). The card is
// `wsh(and_v(or_c(pk(@0),v:pk(@1)),pk(@2)))` with rows `add-wait:144 keep`
// and `keep off` (public test seeds `m13a`), so slot 1's written form fails
// and slots 0 and 2 derive.

/// The card (public: a template, its rows and fingerprints of test seeds).
#[cfg(test)]
const PR41_CARD: &str = "mr1pq2qzz3cjppatmxgqpqsgqpsfxh9q62f2p0nr6z9ddu2t08vknx6jst3uqj3t3dtvvke9h";

/// The faulty lowering of `mr-codec`'s `pr40_build`: an `or_c` X site's
/// `v:` dropped, which does not type.
#[cfg(test)]
fn pr41_faulty(
    checked: &mr_codec::tree::ENode,
    limit: u32,
    _ids: &mut mr_codec::tree::Ids,
) -> mr_codec::tree::ENode {
    use md_codec::tag::Tag;
    use mr_codec::tree::{EBody, ENode};
    fn go(n: &mut ENode, limit: u32) {
        if n.tag == Tag::AndOr {
            let kids = n.children_mut();
            if kids[1].tag == Tag::Verify
                && matches!(kids[1].children()[0].body, EBody::Lock(_))
                && kids[1].children()[0].id >= limit
            {
                kids[1] = kids[1].children()[0].clone();
            }
        }
        for c in n.children_mut() {
            go(c, limit);
        }
    }
    let mut t = checked.clone();
    go(&mut t, limit);
    t
}

/// Seat j's mk1 plate (the test seed `m13a` of letter j, with its
/// fingerprint and the card's (0, 0) stub).
#[cfg(test)]
fn pr41_plate(j: u8) -> String {
    use std::str::FromStr;
    let seed = mr_codec::corpus_m10a::SeedSpec::tag(j, "m13a")
        .seed()
        .expect("seed");
    let path =
        bitcoin::bip32::DerivationPath::from_str(&format!("m/270028'/1'/{j}'")).expect("path");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let kc = mk_codec::KeyCard::new(
        vec![[0x3f, 0x24, 0xd9, 0xcc]],
        Some(seed.master_fingerprint()),
        path,
        xpub,
    );
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// Runs `args` in-process with the faulty lowering, on a thread with the
/// library's stack, as `main` does: the verb's result and its report.
#[cfg(test)]
fn pr41_run(args: &[&str]) -> (Result<u8, Failure>, Report) {
    let args: Vec<String> = std::iter::once("mr")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect();
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            common::TEST_LOWERING.with(|l| l.set(Some(pr41_faulty)));
            let cli = parse_cli(&args).expect("parse");
            let mut r = Report::default();
            let res = run(cli, &mut r);
            (res, r)
        })
        .expect("spawn")
        .join()
        .expect("join")
}

#[cfg(test)]
fn pr41_slot_line(s: usize) -> String {
    format!(
        "internal error (a bug): the written form of every valid member of slot {s} fails its type or sanity check; please report it"
    )
}

#[cfg(test)]
fn pr41_member_line(e: u64, s: usize) -> String {
    format!(
        "internal error (a bug): the written form of the member at epoch {e}, slot {s} fails its type or sanity check; please report it"
    )
}

/// The plates of every seat, as `--keys` values.
#[cfg(test)]
fn pr41_keys() -> Vec<String> {
    (0..3).map(pr41_plate).collect()
}

/// §5a (spec PR 41 (1)): "`create` and `upgrade` print it and exit 1 with
/// nothing issued (a failure with no override and no row to change, not a
/// P refusal …)": the slot line is a failure, exit 1, printed after "mr: ".
#[cfg(test)]
#[test]
fn pr41_writer_slot_line_cli_text() {
    let f = Failure::from(mr_codec::Error::WrittenFormInvalidSlot {
        slot: 3,
        reason: "a reason".into(),
    });
    assert_eq!(f.code, exit_codes::INTERNAL);
    assert_eq!(
        format!("mr: {}", f.message),
        format!("mr: {}", pr41_slot_line(3))
    );
}

/// §5a (spec PR 41 (1); review m-2): `decode` notes the slot, "note: "
/// in place of "mr: ", once, and still exits 0.
#[cfg(test)]
#[test]
fn pr41_decode_notes_slot() {
    let (res, r) = pr41_run(&["decode", PR41_CARD, "--network", "testnet"]);
    assert_eq!(res.ok(), Some(exit_codes::SUCCESS));
    assert_eq!(r.notes, vec![format!("note: {}", pr41_slot_line(1))]);
    assert!(
        r.warnings.iter().all(|w| !w.contains("internal error")),
        "{:?}",
        r.warnings
    );
}

/// §5a (spec PR 41 (1); review m-2): `verify` prints the slot line with
/// "note: " in place of "mr: ", "`verify` then exiting 1 as its check
/// failed": no "verify: passed".
#[cfg(test)]
#[test]
fn pr41_verify_notes_slot_exit_1() {
    let (res, r) = pr41_run(&["verify", PR41_CARD, "--network", "testnet"]);
    assert_eq!(res.ok(), Some(exit_codes::NO));
    assert_eq!(r.notes, vec![format!("note: {}", pr41_slot_line(1))]);
    assert!(
        !r.out.iter().any(|l| l.starts_with("verify: passed")),
        "{:?}",
        r.out
    );
}

/// §5a (spec PR 41 (1); review m-2, n-3): `export` notes the slot once,
/// names it among the skipped ones on stdout by its slot ("skipped: slot
/// 1: no members (…every valid member of slot 1…)"), skips every member of
/// it, and derives the other slots.
#[cfg(test)]
#[test]
fn pr41_export_skips_slot_derives_others() {
    let keys = pr41_keys();
    let mut a = vec!["export", PR41_CARD, "--network", "testnet", "--keys"];
    a.extend(keys.iter().map(String::as_str));
    let (res, r) = pr41_run(&a);
    assert_eq!(res.ok(), Some(exit_codes::SUCCESS), "{:?}", r.out);
    assert_eq!(r.notes, vec![format!("note: {}", pr41_slot_line(1))]);
    let skip = format!("skipped: slot 1: no members ({})", pr41_slot_line(1));
    assert_eq!(
        r.out.iter().filter(|l| **l == skip).count(),
        1,
        "{:?}",
        r.out
    );
    let text = r.out.join("\n");
    assert!(text.contains("member (0, 0) "), "{text}");
    assert!(text.contains("member (0, 2) "), "{text}");
    assert!(!text.contains("member (0, 1) "), "{text}");
}

/// §5a (spec PR 41 (1)): `--try-seatings` notes and skips the slot the
/// same way.
#[cfg(test)]
#[test]
fn pr41_try_seatings_notes_slot() {
    let keys = pr41_keys();
    let mut a = vec![
        "export",
        PR41_CARD,
        "--network",
        "testnet",
        "--try-seatings",
        "--keys",
    ];
    a.extend(keys.iter().map(String::as_str));
    let (res, r) = pr41_run(&a);
    assert_eq!(res.ok(), Some(exit_codes::SUCCESS), "{:?}", r.out);
    assert_eq!(r.notes, vec![format!("note: {}", pr41_slot_line(1))]);
    let skip = format!("skipped: slot 1: no members ({})", pr41_slot_line(1));
    assert!(r.out.contains(&skip), "{:?}", r.out);
    assert!(!r.out.join("\n").contains("member (0, 1) "), "{:?}", r.out);
}

/// §5a (spec PR 41 (1); review n-2): "`member` (with or without
/// `--for-spend`) and `address` print the per-member line above for the
/// epoch they were asked for": exit 1 with it, once, no note.
#[cfg(test)]
#[test]
fn pr41_member_address_name_epoch_once() {
    let keys = pr41_keys();
    let tip = ["--height", "1000000", "--time", "1900000000"];
    for verb in [
        &["member"][..],
        &["member", "--for-spend"][..],
        &["address", "--index", "0"][..],
    ] {
        let mut a: Vec<&str> = verb.to_vec();
        a.extend([
            PR41_CARD,
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "1",
        ]);
        a.extend(tip);
        a.push("--keys");
        a.extend(keys.iter().map(String::as_str));
        let (res, r) = pr41_run(&a);
        let f = res.expect_err("fails");
        assert_eq!(f.code, exit_codes::INTERNAL, "{verb:?}");
        assert_eq!(f.message, pr41_member_line(0, 1), "{verb:?}");
        assert!(r.notes.is_empty(), "{verb:?}: {:?}", r.notes);
    }
}

/// Review m-1 of the spec PR 41/42 build (§5a: `export` "skips that member
/// … and derives the others"): `export`'s derivation loop skips a member named by a
/// member-level written-form finding and derives the rest of its slot and
/// the other slots. No real lowering fails at one member only, so the
/// finding is injected through `export::TEST_MEMBER_SKIPS`; the lowering is
/// the shipped one. The mutation `skipped_member(..)` -> `false` in the loop
/// fails this test (the skip line then contradicts a derived member).
#[cfg(test)]
#[test]
fn pr41m_export_loop_skips_member_level_finding() {
    let keys = pr41_keys();
    let mut a = vec!["export", PR41_CARD, "--network", "testnet", "--keys"];
    a.extend(keys.iter().map(String::as_str));
    let args: Vec<String> = std::iter::once("mr")
        .chain(a.iter().copied())
        .map(str::to_owned)
        .collect();
    let (res, r) = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            export::TEST_MEMBER_SKIPS.with(|t| {
                t.borrow_mut()
                    .push((0, 2, format!("note: {}", pr41_member_line(0, 2))));
            });
            let cli = parse_cli(&args).expect("parse");
            let mut r = Report::default();
            let res = run(cli, &mut r);
            (res, r)
        })
        .expect("spawn")
        .join()
        .expect("join");
    assert_eq!(res.ok(), Some(exit_codes::SUCCESS), "{:?}", r.out);
    let text = r.out.join("\n");
    assert!(
        text.contains(&format!(
            "skipped: member (0, 2): {}",
            pr41_member_line(0, 2)
        )),
        "{text}"
    );
    assert!(!text.contains("member (0, 2) "), "{text}");
    assert!(text.contains("member (0, 0) "), "{text}");
    assert!(text.contains("member (0, 1) "), "{text}");
}

/// Review m-3 of the PR 40 build (§5a: `export` "skips that member … and
/// derives the others, and the recovery verbs name it"): a written-form
/// finding of one member skips that member
/// only, named by its epoch ("skipped: member (e, s): …"), while a slot-wide
/// one skips the slot; `count_members` counts the members left.
#[cfg(test)]
#[test]
fn pr41m_export_member_level_skips_member_only() {
    let card = common::read_card(&[PR41_CARD.to_owned()], Network::Testnet)
        .expect("card")
        .with_lowering(pr41_faulty)
        .expect("lowered");
    let ev = card.evaluator();
    let member = vec![(0u64, 2usize, format!("note: {}", pr41_member_line(0, 2)))];
    let lines = export::skipped_lines(ev, &[0], &[0, 1, 2], &member);
    assert_eq!(
        lines,
        vec![
            format!("skipped: slot 1: no members ({})", pr41_slot_line(1)),
            format!("skipped: member (0, 2): {}", pr41_member_line(0, 2)),
        ]
    );
    assert_eq!(export::count_members(ev, &[0], &[0, 1, 2], &member), 1);
    assert_eq!(export::count_members(ev, &[0], &[0, 1, 2], &[]), 2);
}

// ---- spec PR 48 (10), (11): written-form skips in `export` ------------------
//
// The written-form rows of spec PR 48, in-process on `PR41_CARD` read
// through the faulty lowering (slot 1's written form fails), with the
// member-level findings `export::TEST_MEMBER_SKIPS` injects.

/// Runs `args` in-process as [`pr41_run`] does, with `skips` injected as
/// member-level written-form findings.
#[cfg(test)]
fn pr48_run(args: &[&str], skips: Vec<(u64, usize, String)>) -> (Result<u8, Failure>, Report) {
    let args: Vec<String> = std::iter::once("mr")
        .chain(args.iter().copied())
        .map(str::to_owned)
        .collect();
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            common::TEST_LOWERING.with(|l| l.set(Some(pr41_faulty)));
            export::TEST_MEMBER_SKIPS.with(|t| t.borrow_mut().extend(skips));
            let cli = parse_cli(&args).expect("parse");
            let mut r = Report::default();
            let res = run(cli, &mut r);
            (res, r)
        })
        .expect("spawn")
        .join()
        .expect("join")
}

/// The Q10 head with no seat missing (spec §7 `export`, PR 48 (10)).
#[cfg(test)]
const PR48_Q10_HEAD: &str =
    "nothing to export: no member of the given cards is scanned (each card's cause is named above)";

/// `export` of `PR41_CARD` with every plate and `rest`.
#[cfg(test)]
fn pr48_export_args<'a>(keys: &'a [String], rest: &[&'a str]) -> Vec<&'a str> {
    let mut a = vec!["export", PR41_CARD, "--network", "testnet"];
    a.extend_from_slice(rest);
    a.push("--keys");
    a.extend(keys.iter().map(String::as_str));
    a
}

/// §7 `export` (spec PR 48 (10), review r187 M-3, I-1, M-5): a range whose
/// valid members are all skipped by a written-form failure (slot 1's, and
/// member findings at (0, 0) and (0, 2)) names the card with the Q10 line,
/// keeping "keep this card" (a release may write such a member and its
/// owner fund it), and refuses with the Q10 head, exit 1.
#[cfg(test)]
#[test]
fn pr48_export_q10_range_written_form_keeps_card() {
    let keys = pr41_keys();
    let skips = vec![
        (0, 0, format!("note: {}", pr41_member_line(0, 0))),
        (0, 2, format!("note: {}", pr41_member_line(0, 2))),
    ];
    let (res, r) = pr48_run(&pr48_export_args(&keys, &[]), skips);
    let f = res.expect_err("refused");
    assert_eq!(f.code, exit_codes::INVALID);
    assert_eq!(f.message, PR48_Q10_HEAD);
    let line = "card 1: no member in epochs 0 … 0 is scanned: each valid one is skipped (`mr decode` on the card names each slot's cause); keep this card: its skipped members may hold funds";
    assert!(r.out.iter().any(|l| l == line), "{:?}", r.out);
    assert!(
        !r.out.iter().any(|l| l.contains("no member is valid")),
        "{:?}",
        r.out
    );
}

/// §7 `export` (spec PR 48 (10), review r188 M-6): a `--next`-only run of
/// written-form targets names each by "its written form fails (an
/// internal error; keep this card)" and refuses with the Q10 head, exit 1.
#[cfg(test)]
#[test]
fn pr48_export_q10_next_written_form_cause() {
    let keys = pr41_keys();
    let skips = vec![(0, 2, format!("note: {}", pr41_member_line(0, 2)))];
    let (res, r) = pr48_run(
        &pr48_export_args(&keys, &["--next", "0:0/1", "--next", "0:0/2"]),
        skips,
    );
    let f = res.expect_err("refused");
    assert_eq!(f.code, exit_codes::INVALID);
    assert_eq!(f.message, PR48_Q10_HEAD);
    let line = "card 1: no member the `--next` targets name is emitted: (0, 1) its written form fails (an internal error; keep this card); (0, 2) its written form fails (an internal error; keep this card)";
    assert!(r.out.iter().any(|l| l == line), "{:?}", r.out);
}

/// §7 *Recovery* (spec PR 48 (10), review r188 I-2): a whole-range run of
/// a card with a slot whose written form fails closes with the "finds
/// nothing" footer's keep clause, as a row-check card does.
#[cfg(test)]
#[test]
fn pr48_export_footer_written_form_clause() {
    let keys = pr41_keys();
    let (res, r) = pr48_run(&pr48_export_args(&keys, &[]), Vec::new());
    assert_eq!(res.ok(), Some(exit_codes::SUCCESS), "{:?}", r.out);
    let clause = "  a row the row check refuses (§4's 'owner policy' warning above; a 'skipped: …' line where the run reaches its slot), or a slot whose written form fails (its 'note: … internal error' line above), is not scanned: do not take this run as empty, and keep this card";
    assert_eq!(
        r.out.iter().filter(|l| *l == clause).count(),
        1,
        "{:?}",
        r.out
    );
}

/// §5a, §4 (spec PR 48 (11), review r190 M-3, r191 M-1): in an `export` of
/// two cards of one template whose slot 1's written form fails, §5a's
/// note prints once per card, each "note: card <c> [<d8>]: …", never
/// untagged.
#[cfg(test)]
#[test]
fn pr48_export_written_form_note_tagged_per_card() {
    use mr_codec::header::OwnMark;
    let card = common::read_card(&[PR41_CARD.to_owned()], Network::Testnet).expect("card");
    let mut h = card.header.clone();
    h.own_wallet = Some(vec![
        OwnMark::Unmarked,
        OwnMark::Marked {
            open_consent: false,
        },
    ]);
    let other = mr_codec::chunked::encode_card_strings(&h, card.descriptor(), Network::Testnet)
        .expect("encodes")
        .join(" ");
    let second = common::read_card(&[other.clone()], Network::Testnet).expect("second card");
    let d8 = |c: &mr_codec::card::Card| c.digest().to_hex()[..8].to_owned();
    assert_ne!(d8(&card), d8(&second));
    let keys = pr41_keys();
    let (_, r) = pr48_run(&pr48_export_args(&keys, &["--card", &other]), Vec::new());
    for (n, c) in [(1, &card), (2, &second)] {
        let want = format!("note: card {n} [{}]: {}", d8(c), pr41_slot_line(1));
        assert_eq!(
            r.notes.iter().filter(|l| **l == want).count(),
            1,
            "{:?}",
            r.notes
        );
    }
    let bare = format!("note: {}", pr41_slot_line(1));
    assert!(!r.notes.contains(&bare), "{:?}", r.notes);
}

/// Errata E92: every argv refusal of `--seeds` and `--passphrase` first,
/// then the seeds of `--seeds -` on stdin, before every other question;
/// errata E106: at the same turn, the seeds of `--seeds-file` from their
/// files instead.
fn seeds_from_stdin(c: &mut Command) -> Result<(), Failure> {
    // Count standard input before any read, including the conventional Unix
    // aliases. Use the same reader for the actual input and the D4/D5 checks.
    #[cfg(unix)]
    {
        let keys = match c {
            Command::Create(a) => Some(&mut a.keys),
            Command::Upgrade(a) => Some(&mut a.keys),
            Command::Verify(a) => Some(&mut a.keys),
            Command::Member(a) => Some(&mut a.keys),
            Command::Address(a) => Some(&mut a.keys),
            Command::Export(a) => Some(&mut a.keys),
            _ => None,
        };
        if let Some(path) = keys.and_then(|k| k.keys_file.as_mut()) {
            if path.as_os_str() == "/dev/stdin" || path.as_os_str() == "/proc/self/fd/0" {
                *path = "-".into();
            }
        }
    }
    // The read verbs' passphrase flags (spec §18 item 2): their syntax and
    // the missing `--seeds` are refused before any question.
    let mut plan = passphrase::Plan::default();
    // The stdin readers and, for `export`, the heir file and its input files,
    // read off the command line now (they refuse nothing here) and judged
    // below, after every argv refusal (D4, D8).
    let readers = stdin_once::readers(c);
    let heir_inputs = stdin_once::heir_inputs(c);
    // A run whose own argv refusal follows (`create --root` other than `-`,
    // a `root…` passphrase) asks nothing.
    let (seeds, left) = match c {
        Command::Create(a) => {
            common::seeds_check(&a.seeds.seeds)?;
            let keys = common::passphrase_keys(&a.passphrase, true)?;
            let left = keys.iter().any(Option::is_none) || a.root.iter().any(|v| v != "-");
            (&mut a.seeds, left)
        }
        Command::Upgrade(a) => {
            common::seeds_check(&a.seeds.seeds)?;
            common::passphrase_keys(&a.passphrase, false)?;
            (&mut a.seeds, false)
        }
        Command::Verify(a) => {
            common::seeds_check(&a.seeds.seeds)?;
            // `verify --passphrase` is refused (exit 8, errata E105).
            if !a.passphrase.is_empty() {
                // `--passphrase` requires `--hot-record` (clap), whose value
                // parsed already: its letter names the seed's flags.
                let l = a
                    .hot_record
                    .as_deref()
                    .and_then(|r| mr_codec::hotrecord::split_value(r, false).ok())
                    .map_or('A', |(c, _)| char::from(b'A' + c.parent));
                return Err(verify::passphrase_refused(l));
            }
            plan = passphrase::Plan::check(
                &a.passphrase_stdin,
                &a.passphrase_file,
                !a.seeds.seeds.is_empty() || !a.seeds.seeds_file.is_empty(),
            )?;
            (&mut a.seeds, false)
        }
        Command::Member(a) => {
            common::seeds_check(&a.seeds.seeds)?;
            plan = passphrase::Plan::check(
                &a.passphrase_stdin,
                &a.passphrase_file,
                !a.seeds.seeds.is_empty() || !a.seeds.seeds_file.is_empty(),
            )?;
            (&mut a.seeds, false)
        }
        Command::Address(a) => {
            common::seeds_check(&a.seeds.seeds)?;
            plan = passphrase::Plan::check(
                &a.passphrase_stdin,
                &a.passphrase_file,
                !a.seeds.seeds.is_empty() || !a.seeds.seeds_file.is_empty(),
            )?;
            (&mut a.seeds, false)
        }
        Command::Export(a) => {
            common::seeds_check(&a.seeds.seeds)?;
            plan = passphrase::Plan::check(
                &a.passphrase_stdin,
                &a.passphrase_file,
                !a.seeds.seeds.is_empty() || !a.seeds.seeds_file.is_empty(),
            )?;
            (&mut a.seeds, false)
        }
        _ => return Ok(()),
    };
    common::seeds_check(&seeds.seeds)?;
    if left {
        // The files are not read: the run meets its refusal as a
        // `--seeds -` run does, its seeds value the unread `-`.
        if !std::mem::take(&mut seeds.seeds_file).is_empty() {
            seeds.seeds = vec!["-".to_owned()];
        }
        return Ok(());
    }
    // D4: stdin is read once; D8: the heir file is no input file. Both before
    // anything is read.
    stdin_once::refuse_two(&readers)?;
    if let Some((heir, inputs)) = &heir_inputs {
        stdin_once::refuse_heir_is_input(heir, inputs)?;
    }
    if !seeds.seeds_file.is_empty() {
        let files = std::mem::take(&mut seeds.seeds_file);
        common::read_seeds_files(&files, &mut seeds.seeds)?;
    } else {
        common::ask_seeds(&mut seeds.seeds)?;
    }
    match c {
        Command::Verify(a) => plan.read(&mut a.passphrase, &mut a.passphrase_flag),
        Command::Member(a) => plan.read(&mut a.passphrase, &mut a.passphrase_flag),
        Command::Address(a) => plan.read(&mut a.passphrase, &mut a.passphrase_flag),
        Command::Export(a) => plan.read(&mut a.passphrase, &mut a.passphrase_flag),
        _ => Ok(()),
    }
}
