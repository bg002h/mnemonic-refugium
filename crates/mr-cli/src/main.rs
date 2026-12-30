//! `mr`: the Refugium `mr1` card tool (spec §7). The verbs are in the
//! library target `mr_cli`; this file only starts them.

use clap::CommandFactory;
use mr_cli::common::{self, Report};
use mr_cli::{Cli, exit_codes, out};
use std::process::ExitCode;
use zeroize::Zeroizing;

/// [`out::probe_std_fds`], run from the initializer list, before std's
/// runtime init plugs a closed standard fd itself.
#[cfg(any(
    target_os = "linux",
    target_os = "android",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
    target_os = "dragonfly",
    target_os = "macos"
))]
#[used]
#[cfg_attr(not(target_os = "macos"), unsafe(link_section = ".init_array"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
static PROBE: extern "C" fn() = out::probe_std_fds;

fn main() -> ExitCode {
    mr_cli::process::close();
    mr_cli::install_panic_hook();
    // argv is copied only here, and zeroized on drop (review M11 r3
    // N3-n-1): a usage error names a value by its position in it.
    let args: Zeroizing<Vec<String>> = Zeroizing::new(
        std::env::args_os()
            .map(|a| a.to_string_lossy().into_owned())
            .collect(),
    );
    run_main(&args)
}

fn run_main(args: &[String]) -> ExitCode {
    let _ = mr_codec::app::common::COMMIT.set(mr_cli::GIT_COMMIT);
    let cli = match mr_cli::parse_cli(args) {
        Ok(cli) => cli,
        Err(e) if !e.use_stderr() => {
            // --help, --version: stdout, under the same write-error rule
            // as the verbs (review M11 r2 N-I-2).
            out::help(&e);
            return if out::write_failed() {
                ExitCode::from(exit_codes::IO)
            } else {
                ExitCode::SUCCESS
            };
        }
        Err(e) => {
            // clap's error, built from its kind and names, never the value
            // typed (review M13a r5 r5-i-1; errata E47). A bare `mr` prints
            // the help, which is static.
            let text =
                if e.kind() == clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand {
                    e.render().to_string()
                } else {
                    common::clap_message(&e, args, &common::grammar_names(&Cli::command()))
                };
            out::Sink::stderr().text(format_args!("{text}"));
            // Errata E105: 64 for the command line alone, 2 for a
            // malformed input value, 8 for a secret on a card argument.
            return ExitCode::from(mr_cli::clap_exit_code(&e));
        }
    };
    // Every verb runs on a thread with the library's stack (the same as each
    // sweep worker's): the main thread's stack is the platform's (1 MiB on
    // Windows, 8 MiB on Linux).
    let worker = std::thread::Builder::new()
        .name("mr".into())
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || {
            let mut report = Report::default();
            let result = mr_cli::run(cli, &mut report);
            mr_cli::finish(result, report)
        });
    worker_status(worker)
}

fn worker_status(result: std::io::Result<std::thread::JoinHandle<u8>>) -> ExitCode {
    let worker = match result {
        Ok(worker) => worker,
        Err(error) => {
            out::Sink::stderr().line(format_args!("mr: cannot start the worker thread: {error}. Check available memory and process limits."));
            return ExitCode::from(exit_codes::IO);
        }
    };
    // A panic in the worker is a bug: exit 101, as a panicking main does.
    ExitCode::from(worker.join().unwrap_or(exit_codes::INTERNAL))
}

#[test]
fn worker_resource_failure_is_io() {
    let error = std::io::Error::from(std::io::ErrorKind::OutOfMemory);
    assert_eq!(worker_status(Err(error)), ExitCode::from(exit_codes::IO));
}
