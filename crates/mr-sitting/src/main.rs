//! `mr-sitting` (spec `design/SPEC_mr_sitting.md`): the program that makes
//! the seeds of an I1 plan on the offline computer, checks plates, and runs
//! `mr root` and `mr child`'s bodies. Linux only (M13).

/// Any other target: one line and exit 32 (errata E105: a feature this
/// build lacks), reading no argument and no file (ST-START-10).
#[cfg(not(target_os = "linux"))]
fn main() -> std::process::ExitCode {
    eprintln!("mr-sitting: this program runs on Linux only (it is made for the mr-sitting-stick)");
    std::process::ExitCode::from(32)
}

#[cfg(target_os = "linux")]
mod brought;
#[cfg(target_os = "linux")]
mod closing;
#[cfg(target_os = "linux")]
mod creator_verify;
#[cfg(target_os = "linux")]
mod draws;
#[cfg(target_os = "linux")]
mod emulator;
#[cfg(all(test, target_os = "linux"))]
#[path = "../tests/common/finalize.rs"]
mod finalize;
#[cfg(target_os = "linux")]
mod glossary;
#[cfg(target_os = "linux")]
mod hardening;
#[cfg(target_os = "linux")]
mod holder_restore;
#[cfg(target_os = "linux")]
mod hot;
#[cfg(target_os = "linux")]
mod kit;
#[cfg(target_os = "linux")]
mod kit_seed;
#[cfg(target_os = "linux")]
mod kit_texts;
#[cfg(target_os = "linux")]
mod logger;
#[cfg(target_os = "linux")]
mod marker;
#[cfg(target_os = "linux")]
mod moh_page;
#[cfg(target_os = "linux")]
mod native_restore;
#[cfg(target_os = "linux")]
mod net;
#[cfg(target_os = "linux")]
mod offline;
#[cfg(target_os = "linux")]
mod page;
#[cfg(target_os = "linux")]
mod picotool;
#[cfg(target_os = "linux")]
mod practice;
#[cfg(all(test, target_os = "linux"))]
mod practice_gen;
#[cfg(target_os = "linux")]
mod practice_ui;
#[cfg(target_os = "linux")]
mod receipt;
#[cfg(target_os = "linux")]
mod restore_sheet;
#[cfg(target_os = "linux")]
mod rootchild;
#[cfg(target_os = "linux")]
mod route2;
#[cfg(target_os = "linux")]
mod sealed_io;
#[cfg(target_os = "linux")]
mod session;
#[cfg(target_os = "linux")]
mod sheet;
#[cfg(target_os = "linux")]
mod sit;
#[cfg(target_os = "linux")]
mod start;
#[cfg(target_os = "linux")]
mod steps;
#[cfg(target_os = "linux")]
mod tipcheck;
#[cfg(target_os = "linux")]
mod titles;
#[cfg(target_os = "linux")]
mod tui;
#[cfg(target_os = "linux")]
mod valve;
#[cfg(target_os = "linux")]
mod verify;
#[cfg(target_os = "linux")]
mod version;
#[cfg(all(test, target_os = "linux"))]
mod versioning_tests;
#[cfg(all(test, target_os = "linux"))]
mod w1t_tests;
#[cfg(target_os = "linux")]
mod wipe;

#[cfg(target_os = "linux")]
mod cli {
    use clap::builder::TypedValueParser as _;
    use clap::{Args, Parser, Subcommand};
    use mr_codec::Network;
    use std::path::PathBuf;

    /// B to P, or `none`.
    const MASK_LETTERS: [&str; 16] = [
        "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "none",
    ];

    /// The seed letters, A to P.
    const LETTERS: [&str; 16] = [
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P",
    ];

    fn parse_network(s: &str) -> Result<Network, String> {
        s.parse::<Network>()
            .map_err(|_| "use main, signet, testnet or regtest".to_owned())
    }

    /// `mr-sitting`: the plan-driven sitting, `verify`, `root`, `child`, `practice`, `glossary`, `kit-write`, `kit-wipe`, `erase-sealed`, `kit-seed`.
    #[derive(Parser)]
    #[command(name = "mr-sitting", bin_name = "mr-sitting", after_help = mr_cli::exit_codes::LEGEND)]
    pub struct Cli {
        #[command(subcommand)]
        pub command: Command,
    }

    /// The subcommands (§3.1, spec S3 K9).
    #[derive(Subcommand)]
    pub enum Command {
        /// The plan-driven session.
        #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
        Sit(SitArgs),
        /// Check a plate against the plan and its hand-back.
        #[command(after_help = "Exit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O")]
        Verify(VerifyArgs),
        /// Read and verify a creator or holder recovery sheet on the offline computer.
        #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
        RestoreSheet {
            /// JPEG or PNG of native wallet plates or a recovery sheet.
            #[arg(
                long,
                value_name = "FILE",
                required_unless_present = "scan",
                conflicts_with = "scan"
            )]
            photo: Option<PathBuf>,
            /// Scan the sheet’s text QR codes into a private multiline terminal input.
            #[arg(long)]
            scan: bool,
            /// Read an individual holder kit with partial wallet records.
            #[arg(long)]
            holder: bool,
            /// Wallet network: main, signet, testnet or regtest. Use the wallet's original network.
            #[arg(long, required = true, value_parser = parse_network)]
            network: mr_codec::Network,
            /// Create a public kit for the desktop wallet after all checks pass.
            #[arg(long, value_name = "NEW_FILE")]
            public_out: Option<PathBuf>,
            /// Display recovered seed records locally, after verification.
            #[arg(long)]
            show_seeds: bool,
            /// Take every passphrase of this command exactly as given, a space or tab at its start or end included (without this, those characters are removed, with a note)
            #[arg(long)]
            passphrase_exact: bool,
            /// Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap).
            #[arg(long)]
            best_effort_memory: bool,
        },
        /// Make a root (`mr root`'s job).
        #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
        Root(RootCmd),
        /// Print or check a root's children (`mr child`'s job).
        #[command(after_help = "Exit bits: 1 mismatch, 2 invalid, 8 refused, 32 I/O")]
        Child(ChildCmd),
        /// Run a practice sitting on signet from a built-in case (with no case, list them).
        #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
        Practice(PracticeArgs),
        /// What each term the sitting uses means (every entry, or the one named).
        #[command(after_help = "Exit bits: 32 I/O")]
        Glossary(GlossaryArgs),
        /// Write a kit payload plan from mr-gui to the SeedHammer (in BOOTSEL).
        #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
        KitWrite(KitWriteArgs),
        /// View paper backup QR codes and decoded cards from a saved public kit or kit payload plan.
        #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
        KitView {
            #[arg(long, value_name = "FILE")]
            kit: PathBuf,
            /// The network the wallet was made for: main, signet, testnet or regtest. Not needed where the kit's key plates are for mainnet.
            #[arg(long, value_parser = parse_network)]
            network: Option<mr_codec::Network>,
        },
        /// Overwrite the SeedHammer's kit payload with random bytes (in BOOTSEL).
        #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
        KitWipe,
        /// Erase a sitting's sealed payload from the SeedHammer (in BOOTSEL).
        #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
        EraseSealed,
        /// Make a second seed plate of one person's seed for a kit, check it, and write a check file
        #[command(after_help = "Exit bits: 2 invalid, 8 refused, 32 I/O")]
        KitSeed {
            /// The kit request file Refugium Wallet saved
            #[arg(long, value_name = "FILE")]
            request: PathBuf,
            /// The check file to write; it must not exist
            #[arg(long, value_name = "NEW_FILE")]
            check: PathBuf,
            /// Take every passphrase of this command exactly as given, a space or tab at its start or end included (without this, those characters are removed, with a note)
            #[arg(long)]
            passphrase_exact: bool,
            /// Go on even if mr-sitting's memory cannot be locked in RAM
            #[arg(long)]
            best_effort_memory: bool,
        },
    }

    /// `kit-write`'s argument (K9.1).
    #[derive(Args)]
    pub struct KitWriteArgs {
        /// The kit payload plan file mr-gui saved.
        #[arg(long, value_name = "FILE")]
        pub kit: PathBuf,
    }

    /// `practice`'s arguments (§T12.1).
    #[derive(Args)]
    pub struct PracticeArgs {
        /// The case to run, as mr-sitting practice lists it.
        #[arg(value_name = "CASE")]
        pub case: Option<String>,
        /// The folder for the practice files: it must exist and hold none of them (default: a new folder practice-<case> here).
        #[allow(rustdoc::invalid_html_tags)]
        #[arg(long, value_name = "DIR", requires = "case")]
        pub dir: Option<PathBuf>,
        /// Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap).
        #[arg(long)]
        pub best_effort_memory: bool,
    }

    /// `glossary`'s argument (§T13.1).
    #[derive(Args)]
    pub struct GlossaryArgs {
        /// The term, in any case; a space reads as -.
        #[arg(value_name = "TERM")]
        pub term: Vec<String>,
    }

    /// `sit`'s arguments.
    #[derive(Args)]
    pub struct SitArgs {
        /// The plan file.
        #[arg(long)]
        pub plan: PathBuf,
        /// The hand-back to write; it must not exist.
        #[arg(long)]
        pub hand_back: PathBuf,
        /// The closing check input; needs `--closing-out`.
        #[arg(long, requires = "closing_out")]
        pub closing_in: Option<PathBuf>,
        /// The closing check result to write; needs `--closing-in`.
        #[arg(long, requires = "closing_in")]
        pub closing_out: Option<PathBuf>,
        /// Take every passphrase of this sitting exactly as typed, a space at its start or end included (without this, such a passphrase is asked for again).
        #[arg(long)]
        pub passphrase_exact: bool,
        /// Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap).
        #[arg(long)]
        pub best_effort_memory: bool,
    }

    /// `verify`'s arguments.
    #[derive(Args)]
    pub struct VerifyArgs {
        /// The plan file.
        #[arg(long)]
        pub plan: PathBuf,
        /// The hand-back.
        #[arg(long)]
        pub hand_back: PathBuf,
        /// Check seed `<L>`.
        #[arg(long, group = "selector", value_name = "L",
              value_parser = clap::builder::PossibleValuesParser::new(LETTERS).map(|s| s.to_ascii_uppercase()),
              ignore_case = true)]
        pub key: Option<String>,
        /// Check root `<n>`.
        #[arg(long, group = "selector", value_name = "n")]
        pub root: Option<u32>,
        /// Check the phone wallet seed.
        #[arg(long, group = "selector")]
        pub hot: bool,
        /// Take every passphrase of this command exactly as given, a space or tab at its start or end included (without this, those characters are removed, with a note)
        #[arg(long)]
        pub passphrase_exact: bool,
        /// Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap).
        #[arg(long)]
        pub best_effort_memory: bool,
    }

    /// `root`'s arguments.
    #[derive(Args)]
    pub struct RootCmd {
        /// Network: main, signet, testnet or regtest.
        #[arg(long, required = true, value_parser = parse_network)]
        pub network: Network,
        /// The letters this root's plate names, B to P, or `none`.
        #[arg(long, required = true, value_delimiter = ',', num_args = 1, value_name = "L,…",
              value_parser = clap::builder::PossibleValuesParser::new(MASK_LETTERS).map(|s| if s.eq_ignore_ascii_case("none") { "none".to_string() } else { s.to_ascii_uppercase() }),
              ignore_case = true)]
        pub letters: Vec<String>,
        /// Where the draws come from; they are read from stdin.
        #[arg(long, required = true, value_enum)]
        pub from: crate::rootchild::From,
        /// Take the passphrase exactly as typed, a space at its start or end included (without this, such a passphrase is refused).
        #[arg(long)]
        pub passphrase_exact: bool,
        /// Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap).
        #[arg(long)]
        pub best_effort_memory: bool,
    }

    /// `child`'s arguments: `mr child`'s, and the network.
    #[derive(Args)]
    pub struct ChildCmd {
        /// Network: main, signet, testnet or regtest.
        #[arg(long, required = true, value_parser = parse_network)]
        pub network: Network,
        #[command(flatten)]
        pub args: mr_cli::child::ChildArgs,
        /// Go on even if mr-sitting's memory cannot be locked in RAM: this computer can then write the seeds in its memory to its disk (swap).
        #[arg(long)]
        pub best_effort_memory: bool,
    }
}

/// The worker's stack (spec §2.1): mr-sitting's own 1 MiB, not
/// `par::STACK_BYTES`; measured use is 104 kB (W1b). A sweep's 64 MiB spawn
/// fails under the lock and its chunk runs on this thread (`par.rs`).
#[cfg(target_os = "linux")]
const WORKER_STACK: usize = 1 << 20;

#[cfg(target_os = "linux")]
#[global_allocator]
static VALVE: valve::Valve = valve::Valve;

/// `mr`'s closed-fd probe ([`mr_cli::out::probe_std_fds`]), run from the
/// initializer list, before std's runtime init plugs a closed standard fd.
#[cfg(target_os = "linux")]
#[used]
#[unsafe(link_section = ".init_array")]
static PROBE: extern "C" fn() = mr_cli::out::probe_std_fds;

/// No signal stacks. std maps one for every thread it starts and aborts the process when the
/// mapping is refused (at the memory-lock limit, in mid-sitting: no wipe, no stop text). It makes
/// none when `SIGSEGV` and `SIGBUS` already have a handler at program start. This handler puts the
/// default back, so a fault or a stack overflow still ends the process, with no message.
#[cfg(target_os = "linux")]
#[used]
#[unsafe(link_section = ".init_array")]
static NO_SIGNAL_STACKS: extern "C" fn() = {
    extern "C" fn fault(sig: libc::c_int) {
        // SAFETY: async-signal-safe; the fault repeats and ends the process.
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
        }
    }
    extern "C" fn set() {
        let f = fault as extern "C" fn(libc::c_int);
        // SAFETY: a valid handler for two valid signals, before any thread exists.
        unsafe {
            libc::signal(libc::SIGSEGV, f as libc::sighandler_t);
            libc::signal(libc::SIGBUS, f as libc::sighandler_t);
        }
    }
    set
};

/// No signal stacks: a thread's stack overflow still ends the process, and says nothing.
#[cfg(all(test, target_os = "linux"))]
mod signal_stack_tests {
    /// Recurses past the stack's end.
    #[allow(unconditional_recursion)]
    fn deeper(n: u64) -> u64 {
        let pad = std::hint::black_box([n; 512]);
        deeper(n + 1) + pad[7]
    }

    #[test]
    fn ms_eos_stack_overflow_still_ends_the_process() {
        use std::os::unix::process::ExitStatusExt;
        if std::env::var_os("MS_OVERFLOW_CHILD").is_some() {
            let none = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            // SAFETY: a valid limit; no core file of the child.
            unsafe { libc::setrlimit(libc::RLIMIT_CORE, &raw const none) };
            let t = std::thread::Builder::new()
                .stack_size(1 << 17)
                .spawn(|| deeper(0))
                .expect("spawn");
            let _ = t.join();
            return;
        }
        let out = std::process::Command::new(std::env::current_exe().expect("own path"))
            .args([
                "--exact",
                "signal_stack_tests::ms_eos_stack_overflow_still_ends_the_process",
                "--nocapture",
            ])
            .env("MS_OVERFLOW_CHILD", "1")
            .output()
            .expect("run the child");
        assert_eq!(out.status.signal(), Some(libc::SIGSEGV), "{out:?}");
    }
}

/// Writes `text` on stdout through `mr`'s writer: a write error (a closed
/// or read-only stdout, a full disk; not a closed pipe) prints `mr`'s
/// "cannot write the output" line and adds 32 to `code` (errata E105, as
/// `mr_cli::finish` does).
#[cfg(target_os = "linux")]
fn stdout_text(text: &str, code: u8) -> u8 {
    mr_cli::out::Sink::stdout().text(format_args!("{text}"));
    if mr_cli::out::write_failed() {
        mr_cli::exit_codes::add(code, mr_cli::exit_codes::IO)
    } else {
        code
    }
}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    // J7 (§6j, FIX stdio contract D3): the write-error line names this
    // program, not `mr`.
    mr_cli::out::set_program("mr-sitting");
    // W1b: one malloc arena, so no thread reserves its own 64 MiB arena (the
    // reservation counts against RLIMIT_MEMLOCK under the lock).
    // SAFETY: mallopt takes two integers; no other thread exists yet.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 1);
    }
    mr_cli::install_panic_hook();
    // Hardening runs on the worker, after the spawn (§2.1), at §3.3 step 4
    // (`start::host_checks`, E-SIT-48).
    let worker = std::thread::Builder::new()
        .name("mr-sitting".into())
        .stack_size(WORKER_STACK)
        .spawn(run_main)
        .expect("spawn the mr-sitting thread");
    // A panic in the worker is a bug: exit 101, as a panicking main does.
    let code = worker.join().unwrap_or_else(|_| {
        wipe::print_warnings();
        mr_cli::exit_codes::INTERNAL
    });
    // Waits for live closing-check runs and a photo's; ends the watcher's grace.
    wipe::finished();
    // (A session has said it already.)
    if sheet::reading() && !wipe::end_printed() {
        eprintln!("{}", wipe::ST_END_20);
    }
    // A session a signal stopped re-raises it once wiped (errata E105, the
    // exit-code spec's R10).
    wipe::reraise(code);
    std::process::ExitCode::from(code)
}

/// `mr-sitting --version`'s text: `<CARGO_PKG_VERSION> (<mr_cli::GIT_COMMIT>)`.
#[cfg(target_os = "linux")]
fn version() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| format!("{} ({})", env!("CARGO_PKG_VERSION"), mr_cli::GIT_COMMIT))
}

/// A subcommand's body, run after the start checks.
#[cfg(target_os = "linux")]
type Body = Box<dyn FnOnce(&mut mr_cli::common::Report) -> Result<u8, mr_cli::common::Failure>>;

#[cfg(target_os = "linux")]
fn requests_best_effort(command: &cli::Command) -> bool {
    match command {
        cli::Command::Sit(a) => a.best_effort_memory,
        cli::Command::Verify(a) => a.best_effort_memory,
        cli::Command::Root(a) => a.best_effort_memory,
        cli::Command::Child(a) => a.best_effort_memory,
        cli::Command::Practice(a) => a.best_effort_memory,
        cli::Command::RestoreSheet {
            best_effort_memory, ..
        }
        | cli::Command::KitSeed {
            best_effort_memory, ..
        } => *best_effort_memory,
        cli::Command::Glossary(_)
        | cli::Command::KitWrite(_)
        | cli::Command::KitView { .. }
        | cli::Command::KitWipe
        | cli::Command::EraseSealed => false,
    }
}

#[cfg(target_os = "linux")]
#[test]
fn kit_seed_memory_mode_is_explicit() {
    use clap::Parser;
    let mut args = vec![
        "mr-sitting",
        "kit-seed",
        "--request",
        "req",
        "--check",
        "out",
    ];
    assert!(!requests_best_effort(
        &cli::Cli::try_parse_from(&args).unwrap().command
    ));
    args.push("--best-effort-memory");
    assert!(requests_best_effort(
        &cli::Cli::try_parse_from(args).unwrap().command
    ));
}

#[cfg(target_os = "linux")]
fn run_main() -> u8 {
    use clap::{CommandFactory, FromArgMatches};
    use mr_cli::common::Report;
    use std::io::Write;
    use zeroize::Zeroizing;

    let _ = mr_codec::app::common::COMMIT.set(mr_cli::GIT_COMMIT);
    let args: Zeroizing<Vec<String>> = Zeroizing::new(
        std::env::args_os()
            .map(|a| a.to_string_lossy().into_owned())
            .collect(),
    );
    // Public, non-interactive pairing query. No file paths or other
    // arguments are accepted. Preserve standard errors for malformed calls.
    if args.len() == 2 && args[1] == "--sitting-format" {
        return stdout_text("refugium-offline-sitting-3\n", 0);
    }
    let parsed = cli::Cli::command()
        .version(version())
        .try_get_matches_from(args.iter())
        .and_then(|m| cli::Cli::from_arg_matches(&m));
    let cli = match parsed {
        Ok(c) => c,
        Err(e) => {
            // `--help` and `--version` go to stdout, exit 0; a usage error
            // to stderr, exit 64, a malformed input value 2 (errata E105,
            // as `mr`'s). A usage error is `mr`'s allowlisted text, which
            // names a typed value by its position, never quoting it
            // (w1-clap-errors-echo-typed-value; errata E47).
            let text = if e.use_stderr()
                && e.kind() != clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            {
                mr_cli::common::clap_message_for(
                    &e,
                    &args,
                    &mr_cli::common::grammar_names(&cli::Cli::command()),
                    &cli::Cli::command(),
                )
            } else {
                e.render().to_string()
            };
            let code = mr_cli::clap_exit_code(&e);
            if e.use_stderr() {
                let _ = write!(std::io::stderr(), "{text}");
            } else {
                return stdout_text(&text, code);
            }
            return code;
        }
    };
    // A sitting already needs stdin for questions. Reject a conflicting input
    // before opening any plan or starting host checks.
    let dash = std::path::Path::new("-");
    let conflict = match &cli.command {
        cli::Command::Sit(a) if a.plan == dash => Some(("sit", "--plan")),
        cli::Command::Sit(a) if a.closing_in.as_deref() == Some(dash) => {
            Some(("sit", "--closing-in"))
        }
        cli::Command::Verify(a) if a.plan == dash => Some(("verify", "--plan")),
        cli::Command::Verify(a) if a.hand_back == dash => Some(("verify", "--hand-back")),
        _ => None,
    };
    if let Some((verb, flag)) = conflict {
        let _ = writeln!(
            std::io::stderr(),
            "mr-sitting: `{flag}` and `{verb}`'s questions both read stdin, and stdin can be read once. Give `{flag}` a file in place of `-`."
        );
        return mr_cli::exit_codes::USAGE;
    }
    // §3.3 step 4 (E-SIT-71): the run's memory mode, set before anything reads a secret.
    let best_effort = requests_best_effort(&cli.command);
    if best_effort {
        hardening::request_best_effort();
    }
    let (network, run): (mr_codec::Network, Body) = match cli.command {
        cli::Command::Root(a) => (
            a.network,
            Box::new(move |r: &mut Report| {
                session::PASSPHRASE_EXACT
                    .store(a.passphrase_exact, std::sync::atomic::Ordering::Relaxed);
                rootchild::root(&a.letters, a.from, a.network, r)
            }),
        ),
        cli::Command::Child(a) => (
            a.network,
            Box::new(move |r: &mut Report| rootchild::child(&a.args, a.network, r)),
        ),
        cli::Command::Sit(a) => return sit::sit(&a),
        cli::Command::Verify(a) => return sit::verify(&a),
        cli::Command::RestoreSheet {
            photo,
            scan: _,
            holder,
            network,
            public_out,
            show_seeds,
            passphrase_exact,
            best_effort_memory: _,
        } => {
            return restore_sheet::run(
                photo.as_deref(),
                network,
                public_out.as_deref(),
                show_seeds,
                holder,
                passphrase_exact,
            );
        }
        cli::Command::Practice(a) => return sit::practice(&a),
        cli::Command::Glossary(a) => return glossary_verb(&a.term),
        cli::Command::KitView { kit, network } => return kit::kit_view(&kit, network),
        cli::Command::KitWrite(a) => return kit::kit_write(&a.kit),
        cli::Command::KitWipe => return kit::kit_wipe(),
        cli::Command::EraseSealed => return kit::erase_sealed(),
        cli::Command::KitSeed {
            request,
            check,
            passphrase_exact,
            best_effort_memory: _,
        } => return kit_seed::command(&request, &check, passphrase_exact),
    };
    // §3.3 steps 5 and 6: the network test, then the logging terminal. The
    // signal set is installed first and a signal is the stop (E-SIT-70): the
    // reads return as an end of input, then nothing more prints and the run
    // ends by the signal.
    wipe::install_signals_bare();
    let mut ui = net::LineUi;
    if let Err(code) = start::host_checks_code(&network.to_string(), &mut ui) {
        // A signal at ST-HARD-05 prints ST-HARD-09 and ends the run by the signal (E-SIT-71).
        if wipe::stop_requested() && !hardening::q7_stopped() {
            return wipe::stop_code();
        }
        let _ = writeln!(std::io::stderr(), "{}", start::refused_text());
        return code;
    }
    let mut report = Report::default();
    let result = run(&mut report);
    // The run is marked stopping (E-OS-1.3): no result, ST-HARD-11, exit 32 (before a signal's 128+N).
    if valve::stopping() {
        drop(result);
        drop(report);
        let _ = writeln!(std::io::stderr(), "{}", valve::st_hard_11_now(false));
        return mr_cli::exit_codes::IO;
    }
    if wipe::stop_requested() {
        return wipe::stop_code();
    }
    mr_cli::finish(result, report)
}

/// `mr-sitting glossary [<term>]` (§T13.1): no hardening, lock or file.
#[cfg(target_os = "linux")]
fn glossary_verb(term: &[String]) -> u8 {
    use std::io::Write;
    let mut out = String::new();
    if term.is_empty() {
        out.push_str(glossary::ST_G_01);
        out.push('\n');
        for e in glossary::ENTRIES {
            out.push_str(e);
            out.push('\n');
        }
    } else if let Some(e) = glossary::lookup(term) {
        out.push_str(e);
        out.push('\n');
    } else {
        let _ = writeln!(std::io::stderr(), "{}", glossary::st_g_02(&term.join(" ")));
        return mr_cli::exit_codes::USAGE;
    }
    stdout_text(&out, 0)
}

#[cfg(target_os = "linux")]
#[test]
fn verb_help_bits() {
    use clap::CommandFactory;
    for verb in cli::Cli::command().get_subcommands_mut() {
        let help = verb.render_long_help().to_string();
        assert!(
            help.trim_end()
                .lines()
                .last()
                .unwrap()
                .starts_with("Exit bits:"),
            "{}",
            verb.get_name()
        );
    }
}
