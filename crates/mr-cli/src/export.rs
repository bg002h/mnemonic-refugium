//! `mr export <mr1> [--card <mr1> …] (--keys … | --seeds …) [--height H
//! --time T [--horizon D] | --epochs a..b | --exhaustive] […]` (spec §7
//! `export`, "Recovery"): watch-only descriptors for a wallet or an heir,
//! as `scantxoutset` calls in windows of 1000 indexes.
//!
//! The scan plan's pieces (windows, objects, batches, the `--next` grammar,
//! accounts and texts) are library code, [`mr_codec::export`]; this module
//! assembles one run from them.
//! `mr`'s part of this module; the rest is `mr_codec::app::export`.

#[allow(unused_imports)]
pub use mr_codec::app::export::*;

use clap::Args;
use mr_codec::Network;
use mr_codec::export::{self as ex, EntryRef, EntrySeed, Next};

use crate::common::{CardString, Failure, Report};
use crate::request::ExportRequest;
use crate::seat::{KeyArgs, SeedArgs};
use std::mem::take;

/// `export`'s arguments.
#[derive(Args)]
pub struct ExportArgs {
    /// The card's strings (one, or each chunk of a chunked card).
    #[arg(required = true, num_args = 1.., value_name = "mr1", value_parser = CardString { mr1_only: true, md1: false })]
    pub card: Vec<String>,
    /// Another card of the bundle or of this set's chain, scanned with the
    /// same keys or seeds (a chunked card's strings in one value, separated
    /// by spaces); repeat for each card.
    #[arg(long = "card", value_name = "mr1", value_parser = CardString { mr1_only: true, md1: false })]
    pub more: Vec<String>,
    #[command(flatten)]
    pub keys: KeyArgs,
    #[command(flatten)]
    pub seeds: SeedArgs,
    /// A seed's BIP-39 passphrase, one line read from stdin after the seeds (echo off on a terminal): give `<n>` (its input position) or `<letter>` (a letter one given seed has), never the passphrase itself
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub passphrase_stdin: Vec<String>,
    /// A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long, value_name = "n>=<path", allow_hyphen_values = true)]
    pub passphrase_file: Vec<String>,
    /// Take every passphrase of this command exactly as given, a space or tab at its start or end included (without this, those characters are removed, with a note)
    #[arg(long)]
    pub passphrase_exact: bool,
    /// The `<n>=<passphrase>` entries `mr` read from those flags (never a flag).
    #[arg(skip)]
    pub passphrase: Vec<zeroize::Zeroizing<String>>,
    /// The flag that gave each `passphrase` entry (never a flag).
    #[arg(skip)]
    pub passphrase_flag: Vec<&'static str>,
    /// The tip's block height (with --time; `blocks` in your node's
    /// `bitcoin-cli getblockchaininfo`): the default scan, epochs 0 … e_hi.
    #[arg(long, value_name = "H", value_parser = crate::common::parse_height, requires = "time", conflicts_with_all = ["epochs", "exhaustive"])]
    pub height: Option<u32>,
    /// The tip's median time past, unix seconds (with --height; `mediantime`
    /// in your node's `bitcoin-cli getblockchaininfo`).
    #[arg(long, value_name = "T", value_parser = crate::common::parse_time, requires = "height", conflicts_with_all = ["epochs", "exhaustive"])]
    pub time: Option<u32>,
    /// The horizon in years (default: the card's horizon field, else 10).
    #[arg(long, value_name = "D", requires = "height")]
    pub horizon: Option<u32>,
    /// Scan epochs a … b (inclusive) instead of the default range.
    #[arg(long, value_name = "a..b", value_parser = parse_epochs, conflicts_with = "exhaustive")]
    pub epochs: Option<(u64, u64)>,
    /// Scan every valid epoch.
    #[arg(long)]
    pub exhaustive: bool,
    /// Emit window k of the run (k ≥ 1, or 0 with a target; at most
    /// 2,147,482), optionally narrowed to targets, repeated with one k:
    /// `[<digest prefix>:]<e>/<s>`, or a bundle entry (`held:84:0`,
    /// `C:84:0`, `A/24/0:86:0`). SAME_ARGUMENTS, in a command `export`
    /// prints, is this run's arguments less its --next, --heir-file and
    /// --history values.
    #[arg(long, value_name = "k[:target]", value_parser = parse_next)]
    pub next: Vec<Next>,
    /// Check history, spent or not: the gap-20 address-index output and the
    /// Core rescan, instead of the quick scan.
    #[arg(long)]
    pub history: bool,
    /// Declare given seed n to be the child `<letter>/<len>/<i>` a bundle
    /// entry names (e.g. `2=A/24/0`), as a `hot` kit's child plate reads.
    #[arg(long, value_name = "n>=<letter>/<12|24>/<i", value_parser = parse_child)]
    pub child: Vec<ChildArg>,
    /// Export every seating of the undecided seats, up to K! of them
    /// (default K = 4, i.e. 24).
    #[arg(long, value_name = "K", num_args = 0..=1, default_missing_value = "4")]
    pub try_seatings: Option<u32>,
    /// Also write window 0's calls, headed by the set id, card digest, tip,
    /// horizon and epoch range, to this file: a pre-exported fallback whose
    /// scan calls need no `mr` and whose spend lines run `mr member` (it
    /// holds every descriptor, so every address).
    /// Here - names a file called - and does not send private wallet data to stdout.
    #[arg(long, value_name = "file")]
    pub heir_file: Option<std::path::PathBuf>,
    /// Leave out the child discovery scan (account 0 of each given seed's
    /// BIP-85 children 0 … 15, both lengths, four purposes).
    #[arg(long)]
    pub no_child_discovery: bool,
    /// Use seeds nothing on the card confirms.
    #[arg(long)]
    pub accept_unconfirmed_seeds: bool,
    #[command(flatten)]
    pub seat_checks: crate::seat::SeatCheckArgs,
}

impl crate::export::ExportArgs {
    /// B1-2: moves every field into a `ExportRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> ExportRequest {
        let crate::export::ExportArgs {
            card,
            more,
            keys,
            seeds,
            passphrase_stdin: _,
            passphrase_file: _,
            passphrase_exact: _,
            passphrase,
            passphrase_flag,
            height,
            time,
            horizon,
            epochs,
            exhaustive,
            next,
            history,
            child,
            try_seatings,
            heir_file,
            no_child_discovery,
            accept_unconfirmed_seeds,
            seat_checks,
        } = self;
        ExportRequest {
            card: take(card),
            more: take(more),
            keys: keys.take_request(),
            seeds: seeds.take_request(),
            passphrase: take(passphrase),
            passphrase_flag: take(passphrase_flag),
            height: take(height),
            time: take(time),
            horizon: take(horizon),
            epochs: take(epochs),
            exhaustive: take(exhaustive),
            next: take(next),
            history: take(history),
            child: take(child),
            try_seatings: take(try_seatings),
            heir_file: take(heir_file),
            no_child_discovery: take(no_child_discovery),
            accept_unconfirmed_seeds: take(accept_unconfirmed_seeds),
            seat_checks: seat_checks.take_request(),
        }
    }
}

/// Runs `mr export` on its parsed flags (design/SPEC_mr_codec_api.md section 4.3).
pub fn run_args(a: &mut ExportArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    let o = mr_codec::api::export(
        a.take_request(),
        network,
        &mut crate::terminal::TerminalIo::default(),
    );
    *r = o.report;
    o.result.map(|(code, _)| code)
}

fn parse_child(s: &str) -> Result<ChildArg, String> {
    let bad = || "expected N=LETTER/12/I or N=LETTER/24/I, e.g. 2=A/24/0".to_owned();
    let (n, c) = s.split_once('=').ok_or_else(bad)?;
    let n: usize = n.parse().map_err(|_| bad())?;
    if n == 0 {
        return Err(bad());
    }
    match ex::parse_entry(&format!("{c}:86:0")) {
        Some(EntryRef {
            seed: EntrySeed::Child(parent, length, index),
            ..
        }) => Ok(ChildArg {
            n,
            parent,
            length,
            index,
        }),
        _ => Err(bad()),
    }
}

/// What a `--heir-file` path names, read before the run prints anything
/// (review r1-I-1). A symbolic link is followed, as a shell's `>` follows
/// it, and its target is classified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeirKind {
    /// Nothing there: the file is created.
    Missing,
    /// A symbolic link whose target does not exist.
    DanglingLink,
    /// A folder.
    Folder,
    /// A regular file, with its owner's user id (0 off unix).
    Regular { owner: u32 },
    /// A FIFO with a filesystem name, with its owner's user id.
    Fifo { owner: u32 },
    /// An anonymous pipe reached through this process's descriptor `fd`
    /// (`/dev/stdout`, `/dev/stderr`, `/dev/fd/N`, `/proc/self/fd/N`, the
    /// descriptor's link reading `pipe:[…]`; review r1 M-2), whoever owns it.
    AnonPipe { fd: i32 },
    /// A device (or any other node `open(2)` writes through), whoever owns
    /// it.
    Device,
    /// A Unix socket, which `open(2)` cannot write (review r2-M-1).
    Socket,
}

/// How the heir file is written (review r1-I-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeirPlan {
    /// A new file, created mode 0600 (unix) in the same call.
    Create,
    /// The user's own regular file: replaced through a new 0600 file in its
    /// folder, never truncated (errata E111).
    Replace,
    /// The user's own FIFO, or a device: written to as it is, never chmod'ed
    /// or truncated.
    WriteThrough,
    /// An anonymous pipe: written to through a duplicate of this process's
    /// descriptor `fd`, never reopened by path (reopening another uid's pipe
    /// through `/proc` is refused, EACCES; review r1 M-2).
    Pipe { fd: i32 },
}

/// The heir file's plan for `kind`, for a run as user `me` (review r1-I-1):
/// only a regular file the user owns is replaced by a private one. A
/// regular file of another user is refused, root included: `mr` would
/// take it over to make it private. A FIFO of another user is refused
/// with the same text, root included, since a FIFO another user planted
/// at the path would receive every descriptor of the set (spec PR 25,
/// r89b M-8, r90 M-3); the user's own FIFO and any device are written
/// through. An anonymous pipe is written through whoever owns it (review
/// r1 M-2, the spec thread's ruling (a), *default*): no other user can
/// plant one at a path, so the planted-FIFO threat does not apply. A
/// folder and a link to nothing are refused, and so is a socket, which
/// `open(2)` cannot write (review r2-M-1). Each refusal names the flag.
fn heir_plan(kind: HeirKind, me: u32) -> Result<HeirPlan, String> {
    match kind {
        HeirKind::Missing => Ok(HeirPlan::Create),
        HeirKind::Device => Ok(HeirPlan::WriteThrough),
        HeirKind::AnonPipe { fd } => Ok(HeirPlan::Pipe { fd }),
        HeirKind::Fifo { owner } if owner == me => Ok(HeirPlan::WriteThrough),
        HeirKind::Regular { owner } if owner == me => Ok(HeirPlan::Replace),
        HeirKind::Regular { .. } | HeirKind::Fifo { .. } => Err(
            "the `--heir-file` path is a file of another user: the heir file is private to whoever runs `mr`, and `mr` does not take another user's file over; give a path of your own with `--heir-file`".to_owned(),
        ),
        HeirKind::Folder => Err(
            "the `--heir-file` path is a folder: give a file's path with `--heir-file`".to_owned(),
        ),
        HeirKind::Socket => Err(
            "the `--heir-file` path is a socket, which no file write reaches: give a file's path with `--heir-file`".to_owned(),
        ),
        HeirKind::DanglingLink => Err(
            "the `--heir-file` path is a symbolic link to nothing: give the file's own path with `--heir-file`".to_owned(),
        ),
    }
}

/// The kind of a file's metadata, with its owner on unix.
fn heir_kind_of(m: &std::fs::Metadata) -> HeirKind {
    let t = m.file_type();
    if t.is_dir() {
        HeirKind::Folder
    } else if t.is_file() {
        HeirKind::Regular { owner: owner(m) }
    } else if is_socket(&t) {
        HeirKind::Socket
    } else if is_fifo(&t) {
        HeirKind::Fifo { owner: owner(m) }
    } else {
        HeirKind::Device
    }
}

#[cfg(unix)]
fn is_socket(t: &std::fs::FileType) -> bool {
    use posix::fs::FileTypeExt as _;
    use std::os::unix as posix;
    t.is_socket()
}

#[cfg(not(unix))]
fn is_socket(_t: &std::fs::FileType) -> bool {
    false
}

/// This process's descriptor folder and its descriptors' status folder
/// (review r1 M-2). They are the only `/proc` paths `mr` names: the
/// single-writer source scan bans `/proc/` and anchors these two lines
/// (`m13a_fold_r5_single_writer_source_scan`), so a new use must go
/// through them, in this file.
#[cfg(target_os = "linux")]
const PROC_SELF_FD: &str = "/proc/self/fd";
#[cfg(target_os = "linux")]
const PROC_SELF_FDINFO: &str = "/proc/self/fdinfo";

/// The access-mode bits (`flags & 0o3`: 0 read, 1 write, 2 both) of this
/// process's descriptor `fd`, from its `fdinfo` (review r1 M-2). Linux
/// only.
#[cfg(target_os = "linux")]
fn fd_access_mode(fd: i32) -> Option<u32> {
    std::fs::read_to_string(format!("{PROC_SELF_FDINFO}/{fd}"))
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("flags:"))
        .and_then(|f| u32::from_str_radix(f.trim(), 8).ok())
        .map(|f| f & 0o3)
}

/// The descriptor of this process that `path` reaches when it names an
/// anonymous pipe (review r1 M-2): the path's symbolic links are followed
/// one at a time, and the walk stops at a link in this process's own
/// `/proc/<pid>/fd` folder whose kernel-made target reads `pipe:[…]` and
/// which resolves to a FIFO. The decision is the kernel's link, never the
/// path's spelling: `/dev/fd/3` on a named FIFO reads that FIFO's path,
/// and a symbolic link a user made to the text `pipe:[1]` is not in that
/// folder. Linux only: off Linux (no `/proc`) nothing is an anonymous pipe,
/// so a pipe of another user stays refused as another user's FIFO.
#[cfg(target_os = "linux")]
fn anon_pipe_fd(path: &std::path::Path) -> Option<i32> {
    use posix::ffi::OsStrExt as _;
    use std::os::unix as posix;
    let own = std::fs::canonicalize(PROC_SELF_FD).ok()?;
    let mut p = path.to_path_buf();
    for _ in 0..40 {
        if !std::fs::symlink_metadata(&p).ok()?.file_type().is_symlink() {
            return None;
        }
        let t = std::fs::read_link(&p).ok()?;
        if t.as_os_str().as_bytes().starts_with(b"pipe:") {
            if std::fs::canonicalize(p.parent()?).ok()? != own {
                return None;
            }
            let fd: i32 = p.file_name()?.to_str()?.parse().ok()?;
            let m = std::fs::metadata(&p).ok()?;
            return is_fifo(&m.file_type()).then_some(fd);
        }
        p = if t.is_absolute() {
            t
        } else {
            p.parent()?.join(t)
        };
    }
    None
}

#[cfg(not(target_os = "linux"))]
fn anon_pipe_fd(_path: &std::path::Path) -> Option<i32> {
    None
}

/// The inode of the anonymous pipe this process's descriptor `fd` is
/// open on: its link in `/proc/self/fd` reads `pipe:[<inode>]` (review r1
/// M-2). Linux only.
#[cfg(target_os = "linux")]
fn anon_pipe_inode(fd: i32) -> Option<u64> {
    let t = std::fs::read_link(format!("{PROC_SELF_FD}/{fd}")).ok()?;
    t.to_str()?
        .strip_prefix("pipe:[")?
        .strip_suffix(']')?
        .parse()
        .ok()
}

/// A duplicate of this process's descriptor `fd`, as a file, checked to
/// be open for writing (review r1 M-2). The access mode is read from
/// `/proc/self/fdinfo`, and the duplicate is made by the standard
/// library (`try_clone_to_owned`, `F_DUPFD_CLOEXEC`) from a borrowed raw
/// descriptor: a raw descriptor call, which the single-writer source scan
/// allows here only, as one anchored text. The bytes go through the
/// returned `File`, to the heir file alone. Linux only: off Linux no path
/// is an anonymous pipe, so no [`HeirPlan::Pipe`] is ever made.
#[cfg(target_os = "linux")]
fn dup_fd(fd: i32) -> std::io::Result<std::fs::File> {
    let mode = fd_access_mode(fd)
        .ok_or_else(|| std::io::Error::other("the descriptor's flags are unreadable"))?;
    // O_WRONLY is 1 and O_RDWR 2 in the access-mode bits on Linux.
    if !matches!(mode, 1 | 2) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "the descriptor is not open for writing",
        ));
    }
    // SAFETY: `fd` is open in this process (its fdinfo was just read) and
    // is only borrowed for the duplicate; the returned file owns the new
    // descriptor alone.
    let b = unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) };
    Ok(std::fs::File::from(b.try_clone_to_owned()?))
}

#[cfg(not(target_os = "linux"))]
fn dup_fd(_fd: i32) -> std::io::Result<std::fs::File> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

/// The kind of `f`, the duplicate of this process's descriptor `fd` made
/// for [`HeirPlan::Pipe`] (review r1 M-2): [`heir_kind_of`] its metadata,
/// except that a FIFO whose inode is the anonymous pipe `fd` is open on is
/// [`HeirKind::AnonPipe`]. Off Linux nothing is an anonymous pipe, so the
/// refusal of another user's FIFO stands.
fn heir_kind_of_dup(f: &std::fs::File, fd: i32) -> std::io::Result<HeirKind> {
    let m = f.metadata()?;
    let k = heir_kind_of(&m);
    #[cfg(target_os = "linux")]
    if matches!(k, HeirKind::Fifo { .. }) {
        use posix::fs::MetadataExt as _;
        use std::os::unix as posix;
        if anon_pipe_inode(fd) == Some(m.ino()) {
            return Ok(HeirKind::AnonPipe { fd });
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = fd;
    Ok(k)
}

#[cfg(unix)]
fn is_fifo(t: &std::fs::FileType) -> bool {
    use posix::fs::FileTypeExt as _;
    use std::os::unix as posix;
    t.is_fifo()
}

#[cfg(not(unix))]
fn is_fifo(_t: &std::fs::FileType) -> bool {
    false
}

/// The path whose write access `heir_check` tests for `plan`, and whether
/// it is a folder (review r2-M-1): a new file's folder (which needs write
/// and search access; "." for a bare name), or the file, FIFO or device
/// the write opens.
fn heir_access(plan: HeirPlan, path: &std::path::Path) -> (std::path::PathBuf, bool) {
    match plan {
        HeirPlan::Create => (
            match path.parent() {
                Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
                _ => std::path::PathBuf::from("."),
            },
            true,
        ),
        HeirPlan::Replace | HeirPlan::WriteThrough | HeirPlan::Pipe { .. } => {
            (path.to_path_buf(), false)
        }
    }
}

/// Whether the user `mr` runs as may write `path` (a folder: create in
/// it), asked of the kernel without opening it (review r2-M-1): opening a
/// FIFO would wait for, or end, a reader's input. The effective user is
/// asked (`AT_EACCESS`), as `open(2)` checks it.
#[cfg(unix)]
fn may_write(path: &std::path::Path, dir: bool) -> std::io::Result<()> {
    use posix::ffi::OsStrExt as _;
    use std::os::unix as posix;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(std::io::Error::other)?;
    // SAFETY: `c` is a NUL-terminated string that outlives the call;
    // faccessat reads it and writes no memory of ours.
    let r = unsafe {
        libc::faccessat(
            libc::AT_FDCWD,
            c.as_ptr(),
            if dir {
                libc::W_OK | libc::X_OK
            } else {
                libc::W_OK
            },
            libc::AT_EACCESS,
        )
    };
    if r == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Off unix: a file is opened for writing without truncating it; a
/// folder is not checked (its write fails in full at the end).
#[cfg(not(unix))]
fn may_write(path: &std::path::Path, dir: bool) -> std::io::Result<()> {
    if dir {
        return Ok(());
    }
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .map(|_| ())
}

/// Why the heir file was not written (review r2-N-2): the plan's own
/// refusal, said as it is, or the system's error.
#[derive(Debug)]
pub(crate) enum HeirWriteError {
    Refused(String),
    Io(std::io::Error),
}

impl From<std::io::Error> for HeirWriteError {
    fn from(e: std::io::Error) -> Self {
        HeirWriteError::Io(e)
    }
}

#[cfg(unix)]
fn owner(m: &std::fs::Metadata) -> u32 {
    // Through an alias: the single-writer source scan bans the bare
    // `nix::` spelling, which `unix::` contains.
    use posix::fs::MetadataExt as _;
    use std::os::unix as posix;
    m.uid()
}

#[cfg(not(unix))]
fn owner(_m: &std::fs::Metadata) -> u32 {
    0
}

/// The effective user id `mr` runs as (0 off unix, where every file is
/// taken as the user's own).
#[cfg(unix)]
pub(crate) fn effective_user() -> u32 {
    // SAFETY: geteuid takes no argument, cannot fail and touches no
    // memory of ours.
    unsafe { libc::geteuid() }
}

#[cfg(not(unix))]
pub(crate) fn effective_user() -> u32 {
    0
}

/// The plan for `--heir-file`'s path, checked before the run prints
/// anything (review r1-I-1): a refusal, or a path the user cannot write,
/// fails here and not after the whole export has printed. A new file's
/// folder, the user's own file and a FIFO's or device's node are each
/// checked for write access without opening them (review r2-M-1).
pub(crate) fn heir_check(path: &std::path::Path) -> Result<HeirPlan, Failure> {
    let cannot = |e: std::io::Error| {
        Failure::io(format!(
            "cannot write the heir file (`--heir-file`): {e}; give a path you can write with `--heir-file`"
        ))
    };
    // An anonymous pipe is written through its descriptor, which must be
    // open for writing; no path access is asked (review r1 M-2).
    if let Some(fd) = anon_pipe_fd(path) {
        let plan =
            heir_plan(HeirKind::AnonPipe { fd }, effective_user()).map_err(Failure::refused)?;
        dup_fd(fd).map_err(cannot)?;
        return Ok(plan);
    }
    let kind = match std::fs::metadata(path) {
        Ok(m) => heir_kind_of(&m),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if std::fs::symlink_metadata(path).is_ok() {
                HeirKind::DanglingLink
            } else {
                HeirKind::Missing
            }
        }
        Err(e) => return Err(cannot(e)),
    };
    let plan = heir_plan(kind, effective_user()).map_err(Failure::refused)?;
    // The file this run's own stdout or stderr is redirected to is no heir
    // file's path (errata E111): refused before any access check.
    #[cfg(unix)]
    if plan == HeirPlan::Replace && std::fs::metadata(path).is_ok_and(|m| is_run_stream(&m)) {
        return Err(Failure::refused(HEIR_IS_STREAM));
    }
    let (target, dir) = heir_access(plan, path);
    if dir && !std::fs::metadata(&target).is_ok_and(|m| m.is_dir()) {
        return Err(Failure::io(
            "cannot write the heir file (`--heir-file`): its path is in no folder that exists; give a path in an existing folder with `--heir-file`",
        ));
    }
    may_write(&target, dir).map_err(cannot)?;
    // A replacement is written to a new file in the folder of the resolved
    // path (errata E111): that folder must be writable too. Off unix no
    // folder is checked, as a new file's is not.
    #[cfg(unix)]
    if plan == HeirPlan::Replace {
        let real = std::fs::canonicalize(path).map_err(cannot)?;
        let folder = match real.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => std::path::PathBuf::from("."),
        };
        may_write(&folder, true).map_err(cannot)?;
    }
    Ok(plan)
}

/// Writes `bytes` to `path` by `plan` (review r1-I-1; errata E51): a new
/// file is created mode 0600 on unix in the same call; the user's own
/// regular file, opened and classified again, is replaced through a new
/// 0600 file (`replace_checked`, errata E111), never chmod'ed or
/// truncated; anything else (a FIFO, a device) is written to as it is,
/// never chmod'ed or truncated. Returns whether a
/// regular file was replaced. A path that changed since `heir_check` is
/// refused by the plan's own text, and a `Replace` plan is opened
/// non-blocking, so a FIFO swapped in does not wait for a reader (review
/// r2-N-2).
pub(crate) fn write_heir(
    path: &std::path::Path,
    plan: HeirPlan,
    bytes: &[u8],
) -> Result<bool, HeirWriteError> {
    use std::io::Write as _;
    let mut o = std::fs::OpenOptions::new();
    o.write(true);
    #[cfg(unix)]
    {
        use posix::fs::OpenOptionsExt as _;
        use std::os::unix as posix;
        match plan {
            HeirPlan::Create => {
                o.create_new(true).mode(0o600);
            }
            HeirPlan::Replace => {
                o.custom_flags(libc::O_NONBLOCK);
            }
            HeirPlan::WriteThrough | HeirPlan::Pipe { .. } => {}
        }
    }
    #[cfg(not(unix))]
    {
        if plan == HeirPlan::Create {
            o.create_new(true);
        }
    }
    // An anonymous pipe is written through a duplicate of its descriptor;
    // anything else is opened by path. Either way the opened file is
    // classified again before any byte is written. Only the duplicated
    // descriptor may count as an anonymous pipe: a file opened by path is
    // classified by its metadata alone, so whatever was swapped in after
    // `heir_check` (a named FIFO of another user, or a link into another
    // process's `/proc/<pid>/fd` reaching that user's pipe) is still
    // refused as another user's FIFO.
    let (mut f, kind) = match plan {
        HeirPlan::Pipe { fd } => {
            let f = dup_fd(fd)?;
            // Only an anonymous pipe passes: whatever else the duplicate
            // is now (a regular file of the user's own, a FIFO, a device)
            // is refused here and never re-planned, so a `Pipe` plan can
            // not reach `Replace`'s chmod and truncate (review r2 M-1).
            if !matches!(heir_kind_of_dup(&f, fd)?, HeirKind::AnonPipe { .. }) {
                return Err(HeirWriteError::Refused(
                    "the `--heir-file` descriptor is no longer an anonymous pipe: nothing was written; give a path with `--heir-file`".to_owned(),
                ));
            }
            (f, HeirKind::AnonPipe { fd })
        }
        _ => {
            let f = o.open(path)?;
            let k = heir_kind_of(&f.metadata()?);
            (f, k)
        }
    };
    let replaced = plan != HeirPlan::Create
        && match heir_plan(kind, effective_user()) {
            Ok(HeirPlan::WriteThrough | HeirPlan::Pipe { .. }) => false,
            Ok(_) => true,
            Err(e) => return Err(HeirWriteError::Refused(e)),
        };
    if plan == HeirPlan::Replace {
        blocking(&f)?;
    }
    if replaced {
        // The old file is never chmod'ed or truncated (errata E111).
        #[cfg(unix)]
        replace_checked(path, &f, bytes)?;
        #[cfg(not(unix))]
        replace_checked(path, f, bytes)?;
        return Ok(true);
    }
    f.write_all(bytes)?;
    Ok(replaced)
}

/// `f`'s descriptor number, borrowed for the calls of this file.
#[cfg(unix)]
fn fd_of(f: &std::fs::File) -> i32 {
    use posix::io::AsRawFd as _;
    use std::os::unix as posix;
    f.as_raw_fd()
}

/// Clears `O_NONBLOCK` on a file opened with it, once it is classified
/// (review r2-N-2).
#[cfg(unix)]
fn blocking(f: &std::fs::File) -> std::io::Result<()> {
    let fd = fd_of(f);
    // SAFETY: `fd` is `f`'s open descriptor; F_GETFL reads its status
    // flags and touches no memory of ours.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags == -1 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: as above; F_SETFL sets the descriptor's status flags.
    let r = unsafe { libc::fcntl(fd, libc::F_SETFL, flags & !libc::O_NONBLOCK) };
    if r == -1 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(unix))]
fn blocking(_f: &std::fs::File) -> std::io::Result<()> {
    Ok(())
}

/// The refusal when the checked entry is no longer at the path.
pub(crate) const HEIR_PATH_CHANGED: &str = "the `--heir-file` path changed while the heir file was written: the file there was not replaced; give the path with `--heir-file` again";

/// The refusal when the path is the file this run's stdout or stderr goes to.
#[cfg(unix)]
const HEIR_IS_STREAM: &str = "the `--heir-file` path is the file this run's stdout or stderr goes to: give another path with `--heir-file`";

/// How many new-file names (`.mr.<pid>.<n>.tmp`, `n` below this) are tried.
const HEIR_TEMP_TRIES: u32 = 100;

/// The device and inode of descriptor `fd`, if it is open. (The casts are
/// the identity on Linux and widen on platforms whose `st_dev` is narrower.)
#[cfg(unix)]
#[allow(clippy::unnecessary_cast)]
fn fd_identity(fd: i32) -> Option<(u64, u64)> {
    // SAFETY: a zeroed `stat` is a valid out-buffer; fstat writes it and
    // touches no other memory of ours.
    let (r, dev, ino) = unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        let r = libc::fstat(fd, &mut st);
        (r, st.st_dev, st.st_ino)
    };
    (r == 0).then_some((dev as u64, ino as u64))
}

/// Whether `m` is the file descriptor 1 or 2 is open on (a closed
/// descriptor matches nothing).
#[cfg(unix)]
fn is_run_stream(m: &std::fs::Metadata) -> bool {
    use posix::fs::MetadataExt as _;
    use std::os::unix as posix;
    [1, 2]
        .into_iter()
        .any(|fd| fd_identity(fd) == Some((m.dev(), m.ino())))
}

/// Takes ownership of descriptor `fd`, just opened here.
#[cfg(unix)]
fn own_fd(fd: i32) -> std::fs::File {
    use posix::io::FromRawFd as _;
    use std::os::unix as posix;
    // SAFETY: the caller opened `fd` a moment ago and uses it no more.
    unsafe { std::fs::File::from_raw_fd(fd) }
}

/// The folder `dir`, opened (never a FIFO's open, which could wait).
#[cfg(unix)]
fn open_folder(dir: &std::path::Path) -> std::io::Result<std::fs::File> {
    use posix::ffi::OsStrExt as _;
    use std::os::unix as posix;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).map_err(std::io::Error::other)?;
    // SAFETY: `c` is a NUL-terminated string that outlives the call; a
    // failed open returns -1 and touches no memory of ours.
    let fd = unsafe {
        libc::open(
            c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(own_fd(fd))
    }
}

/// Whether the entry `name` of folder `dfd` (not followed) is the file with
/// this device and inode. (The casts are as in `fd_identity`.)
#[cfg(unix)]
#[allow(clippy::unnecessary_cast)]
fn entry_is(dfd: i32, name: &std::ffi::CStr, dev: u64, ino: u64) -> bool {
    // SAFETY: a zeroed `stat` is a valid out-buffer; `name` is a
    // NUL-terminated string that outlives the call; fstatat writes only
    // the buffer.
    let (r, d, i) = unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        let r = libc::fstatat(dfd, name.as_ptr(), &mut st, libc::AT_SYMLINK_NOFOLLOW);
        (r, st.st_dev, st.st_ino)
    };
    r == 0 && d as u64 == dev && i as u64 == ino
}

/// Creates the new file `name` in folder `dfd`, mode 0600, never through an
/// existing name (O_EXCL, O_NOFOLLOW).
#[cfg(unix)]
fn create_in(dfd: i32, name: &std::ffi::CStr) -> std::io::Result<std::fs::File> {
    // SAFETY: `name` is a NUL-terminated string that outlives the call; a
    // failed openat returns -1 and touches no memory of ours.
    let fd = unsafe {
        libc::openat(
            dfd,
            name.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o600 as libc::c_uint,
        )
    };
    if fd < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(own_fd(fd))
    }
}

/// The error when every new-file name is taken.
fn heir_names_taken() -> std::io::Error {
    #[cfg(unix)]
    {
        std::io::Error::from_raw_os_error(libc::EEXIST)
    }
    #[cfg(not(unix))]
    {
        std::io::Error::from(std::io::ErrorKind::AlreadyExists)
    }
}

/// Replaces the user's own regular file `checked` (opened by `path` and
/// classified) through a new 0600 file in the same folder, bound to that
/// folder by one descriptor: the path is resolved once (a link followed,
/// as `>` follows it), the folder opened, the new file
/// `.mr.<pid>.<n>.tmp` created there (the first free `n` below 100;
/// O_EXCL, O_NOFOLLOW), written and synced; then, through the folder's
/// descriptor, the entry must still be `checked` (same device and inode,
/// not followed) and the new file is renamed over it, and the folder
/// synced. Any failure before the rename removes the new file and leaves
/// the old one as it was; a failed sync of the folder after the rename is
/// a write error, the new file then being at the path. The old inode is
/// never chmod'ed or truncated.
#[cfg(unix)]
fn replace_checked(
    path: &std::path::Path,
    checked: &std::fs::File,
    bytes: &[u8],
) -> Result<(), HeirWriteError> {
    replace_checked_then(path, checked, bytes, || {})
}

/// [`replace_checked`], calling `synced` once the new file is written and
/// synced, just before the entry is checked again (a test swaps the entry
/// there).
#[cfg(unix)]
fn replace_checked_then(
    path: &std::path::Path,
    checked: &std::fs::File,
    bytes: &[u8],
    synced: impl FnOnce(),
) -> Result<(), HeirWriteError> {
    use posix::ffi::OsStrExt as _;
    use posix::fs::MetadataExt as _;
    use std::io::Write as _;
    use std::os::unix as posix;
    let cstr = |b: &[u8]| std::ffi::CString::new(b).map_err(std::io::Error::other);
    let want = checked.metadata()?;
    let real = std::fs::canonicalize(path)?;
    let name = real
        .file_name()
        .ok_or_else(|| std::io::Error::other("no file name"))?;
    let dir = match real.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => std::path::PathBuf::from("."),
    };
    let folder = open_folder(&dir)?;
    let dfd = fd_of(&folder);
    let cname = cstr(name.as_bytes())?;
    let same = || entry_is(dfd, &cname, want.dev(), want.ino());
    if !same() {
        return Err(HeirWriteError::Refused(HEIR_PATH_CHANGED.to_owned()));
    }
    let mut made = None;
    for n in 0..HEIR_TEMP_TRIES {
        let ctmp = cstr(format!(".mr.{}.{n}.tmp", std::process::id()).as_bytes())?;
        match create_in(dfd, &ctmp) {
            Ok(t) => {
                made = Some((t, ctmp));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    let Some((mut t, ctmp)) = made else {
        return Err(heir_names_taken().into());
    };
    let r = t
        .write_all(bytes)
        .and_then(|()| t.sync_all())
        .map_err(HeirWriteError::from)
        .and_then(|()| {
            synced();
            if same() {
                Ok(())
            } else {
                Err(HeirWriteError::Refused(HEIR_PATH_CHANGED.to_owned()))
            }
        })
        .and_then(|()| rename_in(dfd, &ctmp, &cname).map_err(HeirWriteError::from));
    drop(t);
    if let Err(e) = r {
        unlink_in(dfd, &ctmp);
        return Err(e);
    }
    folder.sync_all()?;
    Ok(())
}

/// Renames `from` over `to`, both entries of folder `dfd`.
#[cfg(unix)]
fn rename_in(dfd: i32, from: &std::ffi::CStr, to: &std::ffi::CStr) -> std::io::Result<()> {
    // SAFETY: both names are NUL-terminated strings that outlive the call;
    // renameat touches no memory of ours.
    let r = unsafe { libc::renameat(dfd, from.as_ptr(), dfd, to.as_ptr()) };
    if r == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Removes the entry `name` of folder `dfd` (the new file, after a failure).
#[cfg(unix)]
fn unlink_in(dfd: i32, name: &std::ffi::CStr) {
    // SAFETY: `name` is a NUL-terminated string that outlives the call;
    // unlinkat touches no memory of ours. A failure leaves the file, and
    // the write's own error is the one said.
    let _ = unsafe { libc::unlinkat(dfd, name.as_ptr(), 0) };
}

/// Off unix: a file's volume serial number and file index.
#[cfg(not(unix))]
fn file_id(f: &std::fs::File) -> std::io::Result<(u32, u64)> {
    use std::os::windows::io::AsRawHandle as _;
    // SAFETY: a zeroed information record is a valid out-buffer; the handle
    // is `f`'s own open one; the call writes only the record.
    let (ok, serial, index) = unsafe {
        let mut i: windows_sys::Win32::Storage::FileSystem::BY_HANDLE_FILE_INFORMATION =
            std::mem::zeroed();
        let ok = windows_sys::Win32::Storage::FileSystem::GetFileInformationByHandle(
            f.as_raw_handle(),
            &mut i,
        );
        (
            ok,
            i.dwVolumeSerialNumber,
            (u64::from(i.nFileIndexHigh) << 32) | u64::from(i.nFileIndexLow),
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok((serial, index))
    }
}

/// Off unix: moves `from` over `to`, replacing it, through to the disk.
#[cfg(not(unix))]
fn move_over(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt as _;
    let wide = |p: &std::path::Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let (a, b) = (wide(from), wide(to));
    // SAFETY: both are NUL-terminated wide strings that outlive the call;
    // MoveFileExW touches no memory of ours.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::MoveFileExW(
            a.as_ptr(),
            b.as_ptr(),
            windows_sys::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING
                | windows_sys::Win32::Storage::FileSystem::MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Off unix: the same sequence by path. The file `mr` opened is read for
/// its volume serial number and file index and closed, so its handle
/// cannot refuse the replacement; the new file is created with
/// `create_new` in the resolved folder, written and synced; the entry is
/// opened without following a reparse point and must have that identity;
/// then it is replaced by `move_over`. Any failure deletes the new file.
/// No folder-relative rename exists there, so a window between the check
/// and the move remains (errata E111).
#[cfg(not(unix))]
fn replace_checked(
    path: &std::path::Path,
    checked: std::fs::File,
    bytes: &[u8],
) -> Result<(), HeirWriteError> {
    use std::io::Write as _;
    use std::os::windows::fs::OpenOptionsExt as _;
    // FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT.
    const OPEN_ENTRY: u32 = 0x0200_0000 | 0x0020_0000;
    let want = file_id(&checked)?;
    let acl = crate::winacl::OldDacl::of(&checked)?;
    drop(checked);
    let real = std::fs::canonicalize(path)?;
    let dir = match real.parent() {
        Some(d) => d.to_path_buf(),
        None => return Err(std::io::Error::other("no folder").into()),
    };
    let mut made = None;
    for n in 0..HEIR_TEMP_TRIES {
        let tmp = dir.join(format!(".mr.{}.{n}.tmp", std::process::id()));
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        if acl.is_some() {
            crate::winacl::OldDacl::for_new_file(&mut o);
        }
        match o.open(&tmp) {
            Ok(t) => {
                made = Some((t, tmp));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    let Some((mut t, tmp)) = made else {
        return Err(heir_names_taken().into());
    };
    let r = acl
        .as_ref()
        .map_or(Ok(()), |a| a.give(&t))
        .and_then(|()| t.write_all(bytes))
        .and_then(|()| t.sync_all())
        .map_err(HeirWriteError::from)
        .and_then(|()| {
            let now = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(OPEN_ENTRY)
                .open(&real)
                .and_then(|e| file_id(&e));
            if now.is_ok_and(|id| id == want) {
                Ok(())
            } else {
                Err(HeirWriteError::Refused(HEIR_PATH_CHANGED.to_owned()))
            }
        });
    drop(t);
    let r = r.and_then(|()| move_over(&tmp, &real).map_err(HeirWriteError::from));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

fn parse_epochs(s: &str) -> Result<(u64, u64), String> {
    let (a, b) = s
        .split_once("..")
        .ok_or_else(|| "expected a..b".to_owned())?;
    let n = |x: &str| {
        x.parse::<u64>()
            .map_err(|_| "expected a..b, two epoch numbers".to_owned())
    };
    let (a, b) = (n(a)?, n(b)?);
    if a > b {
        return Err("the first epoch must not exceed the second".to_owned());
    }
    Ok((a, b))
}

/// `--next`: the library's reason, without the value (errata E47).
fn parse_next(s: &str) -> Result<Next, String> {
    ex::parse_next(s).map_err(next_reason)
}

/// ``"export: `--next <value>`: <why>"`` → `"<why>"`.
pub(crate) fn next_reason(e: mr_codec::Error) -> String {
    let t = e.to_string();
    match t.split_once("`: ") {
        Some((_, why)) => why.to_owned(),
        None => "not a window number with an optional target".to_owned(),
    }
}

/// The descriptor namespaces D8 reads an input path through (FIX stdio
/// contract; `/dev/stdin` is descriptor 0). Only a descriptor's number is
/// taken from them; nothing is opened.
#[cfg(unix)]
const DEV_FD: &str = "/dev/fd/";
#[cfg(unix)]
const DEV_STDIN: &str = "/dev/stdin";

/// The descriptor an input path names (`/dev/fd/N`, `/proc/self/fd/N`,
/// `/dev/stdin`), if it names one.
#[cfg(unix)]
fn input_descriptor(input: &std::path::Path) -> Option<i32> {
    let s = input.to_str()?;
    if s == DEV_STDIN {
        return Some(0);
    }
    let n = s.strip_prefix(DEV_FD);
    #[cfg(target_os = "linux")]
    let own = format!("{PROC_SELF_FD}/");
    #[cfg(target_os = "linux")]
    let n = n.or_else(|| s.strip_prefix(own.as_str()));
    n?.parse::<i32>().ok().filter(|fd| *fd >= 0)
}

/// D8 (FIX stdio contract, §6j J8): whether the `--heir-file` path `heir` and
/// the input file `input` are the same file. Unix: the device and inode of
/// each (links followed) are equal, or `input` names a descriptor
/// (`/dev/fd/N`, `/proc/self/fd/N`, `/dev/stdin`) whose fstat is the heir
/// path's device and inode (macOS's `stat` of `/dev/fd/N` does not reach the
/// file behind it; fstat of the descriptor does). A path that does not exist
/// matches nothing.
#[cfg(unix)]
pub(crate) fn heir_same_file(heir: &std::path::Path, input: &std::path::Path) -> bool {
    use posix::fs::MetadataExt as _;
    use std::os::unix as posix;
    let Ok(h) = std::fs::metadata(heir) else {
        return false;
    };
    let id = (h.dev(), h.ino());
    if std::fs::metadata(input).is_ok_and(|m| (m.dev(), m.ino()) == id) {
        return true;
    }
    input_descriptor(input).and_then(fd_identity) == Some(id)
}

/// D8 off unix: both paths canonicalize and are equal (the same path or a
/// symbolic link; a hard link is not detected there).
#[cfg(not(unix))]
pub(crate) fn heir_same_file(heir: &std::path::Path, input: &std::path::Path) -> bool {
    match (std::fs::canonicalize(heir), std::fs::canonicalize(input)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jfm_heir_plan_other_owner_refused() {
        // Review r1-I-1: only a regular file the user owns is truncated and
        // made 0600; another user's is refused before any output (root
        // too: `mr` does not take another user's file over); a FIFO or
        // device is written through untouched; a folder or a link to
        // nothing is refused; a new path is created 0600.
        assert_eq!(heir_plan(HeirKind::Missing, 1000), Ok(HeirPlan::Create));
        assert_eq!(
            heir_plan(HeirKind::Regular { owner: 1000 }, 1000),
            Ok(HeirPlan::Replace)
        );
        assert_eq!(
            heir_plan(HeirKind::Fifo { owner: 1000 }, 1000),
            Ok(HeirPlan::WriteThrough)
        );
        assert_eq!(
            heir_plan(HeirKind::Device, 1000),
            Ok(HeirPlan::WriteThrough)
        );
        for (kind, me) in [
            (HeirKind::Regular { owner: 0 }, 1000),
            (HeirKind::Regular { owner: 1000 }, 0),
        ] {
            let e = heir_plan(kind, me).expect_err("another user's file");
            assert!(e.contains("a file of another user"), "{e}");
            assert!(e.contains("`--heir-file`"), "{e}");
        }
        let e = heir_plan(HeirKind::Folder, 1000).expect_err("a folder");
        assert!(e.contains("is a folder"), "{e}");
        let e = heir_plan(HeirKind::DanglingLink, 1000).expect_err("a dangling link");
        assert!(e.contains("symbolic link to nothing"), "{e}");
    }

    #[test]
    fn jfm_heir_plan_socket_refused() {
        // Review r2-M-1: a Unix socket can never be written by `open(2)`, so
        // it is refused before any output, naming the flag; a FIFO or a
        // device is still written through.
        let e = heir_plan(HeirKind::Socket, 1000).expect_err("a socket");
        assert!(e.contains("the `--heir-file` path is a socket"), "{e}");
        assert!(e.contains("give a file's path with `--heir-file`"), "{e}");
        assert_eq!(
            heir_plan(HeirKind::Fifo { owner: 1000 }, 1000),
            Ok(HeirPlan::WriteThrough)
        );
        assert_eq!(
            heir_plan(HeirKind::Device, 1000),
            Ok(HeirPlan::WriteThrough)
        );
    }

    #[test]
    fn m12_heir_plan_other_fifo_refused() {
        // Spec PR 25, Build impact (10) (r89b M-8, r90 M-3): a FIFO of
        // another user is refused with the regular-file text, root
        // included; the user's own FIFO and a device, whoever owns it, are
        // written through.
        for (kind, me) in [
            (HeirKind::Fifo { owner: 0 }, 1000),
            (HeirKind::Fifo { owner: 1000 }, 0),
            (HeirKind::Fifo { owner: 4242 }, 1000),
        ] {
            let e = heir_plan(kind, me).expect_err("another user's FIFO");
            assert_eq!(
                e,
                heir_plan(HeirKind::Regular { owner: 4242 }, 1000).unwrap_err()
            );
            assert!(
                e.starts_with("the `--heir-file` path is a file of another user: "),
                "{e}"
            );
        }
        for me in [0, 1000] {
            assert_eq!(
                heir_plan(HeirKind::Fifo { owner: me }, me),
                Ok(HeirPlan::WriteThrough)
            );
            assert_eq!(heir_plan(HeirKind::Device, me), Ok(HeirPlan::WriteThrough));
        }
    }

    #[test]
    fn jfm_heir_access_by_plan() {
        // Review r2-M-1: `heir_check` tests write access before any output
        // on what the write will open: a new file's folder (write and
        // search), the user's own file, and a FIFO's or a device's node
        // (the device case: no real device is opened by any test).
        use std::path::{Path, PathBuf};
        let p = Path::new("some/folder/heir.txt");
        assert_eq!(
            heir_access(HeirPlan::Create, p),
            (PathBuf::from("some/folder"), true)
        );
        assert_eq!(
            heir_access(HeirPlan::Create, Path::new("heir.txt")),
            (PathBuf::from("."), true)
        );
        assert_eq!(heir_access(HeirPlan::Replace, p), (p.to_path_buf(), false));
        assert_eq!(
            heir_access(HeirPlan::WriteThrough, p),
            (p.to_path_buf(), false)
        );
    }

    /// A fresh folder of this test's own, under the workspace's target
    /// folder (never a system path).
    #[cfg(unix)]
    fn unit_dir(name: &str) -> std::path::PathBuf {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/mr-cli-unit")
            .join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A named FIFO at `path`. The one `mkfifo` spawn of the unit tests,
    /// anchored in the single-writer source scan.
    #[cfg(unix)]
    fn mkfifo(path: &std::path::Path) {
        assert!(
            std::process::Command::new("mkfifo")
                .arg(path)
                .status()
                .expect("mkfifo")
                .success()
        );
    }

    #[cfg(unix)]
    #[test]
    fn m12_heir_kind_of_own_fifo() {
        // Review r1 M-1 of the spec PR 25 to 28 build: the real
        // classification path, `heir_kind_of` on a FIFO's metadata, makes
        // the user's own FIFO `Fifo { owner: <effective user> }`. It needs
        // no root (the root-gated integration row skips on a CI runner),
        // so a `is_fifo` that says no, which would make every FIFO a
        // device and write another user's FIFO through, fails here.
        let dir = unit_dir("own-fifo");
        let fifo = dir.join("fifo");
        mkfifo(&fifo);
        let kind = heir_kind_of(&std::fs::metadata(&fifo).unwrap());
        assert_eq!(
            kind,
            HeirKind::Fifo {
                owner: effective_user()
            }
        );
        assert_eq!(
            heir_plan(kind, effective_user()),
            Ok(HeirPlan::WriteThrough)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn jfm_write_heir_lost_race_unwrapped() {
        // Review r2-N-2: a path that changed after `heir_check` is refused
        // by the plan's own text, not wrapped in "cannot write the heir
        // file", and a FIFO swapped in for a planned regular file does not
        // wait for a reader.
        use std::os::unix as posix;
        let dir = unit_dir("lost-race");
        // Another user's file where the user's own was planned (only root
        // can make one here).
        let other = dir.join("other.txt");
        std::fs::write(&other, "theirs\n").unwrap();
        if posix::fs::chown(&other, Some(4242), Some(4242)).is_ok() {
            let r = write_heir(&other, HeirPlan::Replace, b"x\n");
            let want = heir_plan(HeirKind::Regular { owner: 4242 }, effective_user())
                .expect_err("another user's file");
            match r {
                Err(HeirWriteError::Refused(m)) => assert_eq!(m, want),
                r => panic!("{r:?}"),
            }
            assert_eq!(std::fs::read_to_string(&other).unwrap(), "theirs\n");
        }
        let fifo = dir.join("fifo");
        mkfifo(&fifo);
        let (tx, rx) = std::sync::mpsc::channel();
        let p = fifo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(write_heir(&p, HeirPlan::Replace, b"x\n"));
        });
        match rx.recv_timeout(std::time::Duration::from_secs(10)) {
            Ok(r) => assert!(matches!(r, Err(HeirWriteError::Io(_))), "{r:?}"),
            Err(_) => {
                // Free the waiting writer before failing.
                let _ = std::fs::read(&fifo);
                panic!("a Replace plan's open waited for a FIFO's reader");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// This process's descriptor whose `/proc/self/fd` link reads
    /// `target`, open for writing or not as `write` says.
    #[cfg(target_os = "linux")]
    fn own_fd(target: &std::path::Path, write: bool) -> i32 {
        std::fs::read_dir(PROC_SELF_FD)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().to_str()?.parse::<i32>().ok())
            .find(|&fd| {
                std::fs::read_link(format!("{PROC_SELF_FD}/{fd}")).is_ok_and(|t| t == target)
                    && fd_access_mode(fd).is_some_and(|m| (m != 0) == write)
            })
            .unwrap_or_else(|| panic!("no descriptor on {}", target.display()))
    }

    #[cfg(unix)]
    #[test]
    fn input_descriptor_names_each_namespace() {
        let p = |s: &str| input_descriptor(std::path::Path::new(s));
        assert_eq!(p(DEV_STDIN), Some(0));
        assert_eq!(p(&format!("{DEV_FD}7")), Some(7));
        assert_eq!(p(&format!("{DEV_FD}-1")), None);
        assert_eq!(p(&format!("{DEV_FD}x")), None);
        assert_eq!(p("s.txt"), None);
        #[cfg(target_os = "linux")]
        assert_eq!(p(&format!("{PROC_SELF_FD}/7")), Some(7));
    }

    /// D8's descriptor form (FIX_stdio_contract): a file held open as
    /// descriptor N, given as the input `<DEV_FD>N` or `<PROC_SELF_FD>/N`, is
    /// the same file as the heir path (fstat of the descriptor, which is the
    /// only way on macOS, where `stat` of `/dev/fd/N` does not reach the
    /// file); another file is not; a path that does not exist matches nothing.
    /// Linux stat already follows the descriptor. Only the macOS run pins the fstat fallback.
    #[cfg(unix)]
    #[test]
    fn heir_same_file_follows_descriptor_path() {
        let dir = unit_dir("heir-same-file");
        let heir = dir.join("h.txt");
        let other = dir.join("o.txt");
        std::fs::write(&heir, b"x").unwrap();
        std::fs::write(&other, b"y").unwrap();
        let held = std::fs::File::open(&heir).unwrap();
        let fd = std::os::unix::io::AsRawFd::as_raw_fd(&held);
        assert!(heir_same_file(
            &heir,
            &std::path::PathBuf::from(format!("{DEV_FD}{fd}"))
        ));
        assert!(!heir_same_file(
            &other,
            &std::path::PathBuf::from(format!("{DEV_FD}{fd}"))
        ));
        assert!(heir_same_file(&heir, &heir));
        assert!(!heir_same_file(&heir, &other));
        assert!(!heir_same_file(
            &dir.join("none.txt"),
            &dir.join("none.txt")
        ));
        drop(held);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A child's pipe end as a file. The one test-only conversion of an
    /// owned descriptor, anchored in the single-writer source scan.
    #[cfg(target_os = "linux")]
    fn owned(f: impl Into<std::os::fd::OwnedFd>) -> std::fs::File {
        std::fs::File::from(f.into())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn m12_write_heir_pipe_plan_refuses_non_pipe() {
        // Review r2 M-1 of the spec PR 25 to 28 build: on a `Pipe` plan the
        // post-open recheck accepts an anonymous pipe only. A duplicate
        // that is now a regular file of the user's own (which a re-plan
        // would make `Replace`: chmod 0600, truncate) or a named FIFO of
        // the user's own (`WriteThrough`) is refused, and nothing is
        // written, changed or truncated.
        use posix::fs::PermissionsExt as _;
        use std::os::unix as posix;
        let dir = unit_dir("pipe-plan-recheck");
        let reg = dir.join("regular.txt");
        std::fs::write(&reg, "keep\n").unwrap();
        std::fs::set_permissions(&reg, std::fs::Permissions::from_mode(0o644)).unwrap();
        let held = std::fs::OpenOptions::new().append(true).open(&reg).unwrap();
        let fd = own_fd(&std::fs::canonicalize(&reg).unwrap(), true);
        let r = write_heir(&reg, HeirPlan::Pipe { fd }, b"x\n");
        assert!(matches!(r, Err(HeirWriteError::Refused(_))), "{r:?}");
        assert_eq!(std::fs::read_to_string(&reg).unwrap(), "keep\n");
        let mode = std::fs::metadata(&reg).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o644, "a refused plan must not chmod");
        drop(held);
        let fifo = dir.join("fifo");
        mkfifo(&fifo);
        let named = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&fifo)
            .unwrap();
        let n = own_fd(&std::fs::canonicalize(&fifo).unwrap(), true);
        let r = write_heir(&fifo, HeirPlan::Pipe { fd: n }, b"x\n");
        assert!(matches!(r, Err(HeirWriteError::Refused(_))), "{r:?}");
        drop(named);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn m12_heir_anon_pipe_fd_detected() {
        // Review r1 M-2, ruling (a): an anonymous pipe is found from the
        // kernel's descriptor link, never from the path's spelling, and is
        // written through a duplicate of the descriptor whoever owns it.
        use posix::fs::MetadataExt as _;
        use std::io::Read as _;
        use std::os::unix as posix;
        // A pipe of this process's own: `cat`'s stdin (write end) and
        // stdout (read end).
        let mut cat = std::process::Command::new("cat")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("cat");
        let stdin = owned(cat.stdin.take().unwrap());
        let ino = stdin.metadata().unwrap().ino();
        let target = std::path::PathBuf::from(format!("pipe:[{ino}]"));
        let w = own_fd(&target, true);
        let dir = unit_dir("anon-pipe");
        // A path that reaches the descriptor through a link, as `/dev/fd`
        // and `/dev/stdout` do.
        let via = dir.join("via");
        posix::fs::symlink(format!("{PROC_SELF_FD}/{w}"), &via).unwrap();
        for p in [
            std::path::PathBuf::from(format!("{PROC_SELF_FD}/{w}")),
            via.clone(),
        ] {
            assert_eq!(anon_pipe_fd(&p), Some(w), "{}", p.display());
        }
        for me in [0, 1000] {
            assert_eq!(
                heir_plan(HeirKind::AnonPipe { fd: w }, me),
                Ok(HeirPlan::Pipe { fd: w })
            );
        }
        // The duplicate is classified as the pipe; the same pipe opened by
        // path is classified by its metadata alone (a FIFO), so a recheck
        // of a path-opened file never yields an anonymous pipe.
        let d = dup_fd(w).expect("dup the write end");
        assert_eq!(
            heir_kind_of_dup(&d, w).unwrap(),
            HeirKind::AnonPipe { fd: w }
        );
        drop(d);
        let by_path = std::fs::OpenOptions::new()
            .write(true)
            .open(format!("{PROC_SELF_FD}/{w}"))
            .expect("open own pipe by path");
        assert!(matches!(
            heir_kind_of(&by_path.metadata().unwrap()),
            HeirKind::Fifo { .. }
        ));
        drop(by_path);
        let wrote = write_heir(&via, HeirPlan::Pipe { fd: w }, b"x\n");
        assert!(matches!(wrote, Ok(false)), "{wrote:?}");
        drop(stdin);
        let mut stdout = owned(cat.stdout.take().unwrap());
        // The read end is a pipe too, but not one to write to.
        let read_ino = stdout.metadata().unwrap().ino();
        let r = own_fd(std::path::Path::new(&format!("pipe:[{read_ino}]")), false);
        assert!(anon_pipe_fd(std::path::Path::new(&format!("{PROC_SELF_FD}/{r}"))).is_some());
        assert!(dup_fd(r).is_err());
        let mut got = String::new();
        stdout.read_to_string(&mut got).unwrap();
        assert_eq!(got, "x\n");
        assert!(cat.wait().unwrap().success());
        // A named FIFO reached through a descriptor reads its path, and a
        // link a user made to the text `pipe:[1]` is not in `/proc/self/fd`.
        let fifo = dir.join("fifo");
        mkfifo(&fifo);
        let named = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&fifo)
            .unwrap();
        let n = own_fd(&std::fs::canonicalize(&fifo).unwrap(), true);
        assert_eq!(
            anon_pipe_fd(std::path::Path::new(&format!("{PROC_SELF_FD}/{n}"))),
            None
        );
        assert!(matches!(
            heir_kind_of_dup(&named, n).unwrap(),
            HeirKind::Fifo { .. }
        ));
        let forged = dir.join("forged");
        posix::fs::symlink("pipe:[1]", &forged).unwrap();
        assert_eq!(anon_pipe_fd(&forged), None);
        drop(named);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(all(test, unix))]
mod grade_cli2_bound {
    use super::{HEIR_PATH_CHANGED, HeirWriteError, replace_checked, replace_checked_then};

    /// A fresh folder under the system temp folder, named by the row.
    fn folder(row: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("{row}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    /// The entry swapped after the check: refused, the swapped-in file kept,
    /// no temp left.
    #[test]
    fn grade_cli2_swapped_entry_is_not_replaced() {
        let dir = folder("grade-cli2");
        let p = dir.join("h.txt");
        std::fs::write(&p, b"OLD").unwrap();
        let checked = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
        let other = dir.join("other.txt");
        std::fs::write(&other, b"SWAPPED").unwrap();
        std::fs::rename(&other, &p).unwrap();
        let r = replace_checked(&p, &checked, b"NEW");
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        let now = std::fs::read(&p).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        match r {
            Err(HeirWriteError::Refused(m)) => assert_eq!(m, HEIR_PATH_CHANGED),
            other => panic!("not refused: {other:?}"),
        }
        assert_eq!(now, b"SWAPPED");
        assert_eq!(names.len(), 1, "{names:?}");
    }

    /// The entry swapped while the new file was written and synced (after
    /// the first check passed): refused at the check before the rename, the
    /// swapped-in file kept, no new file left.
    #[test]
    fn grade_cli2_entry_swapped_during_write_is_not_replaced() {
        let dir = folder("grade-cli2-late");
        let p = dir.join("h.txt");
        std::fs::write(&p, b"OLD").unwrap();
        let checked = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
        let other = dir.join("other.txt");
        std::fs::write(&other, b"SWAPPED").unwrap();
        let r = replace_checked_then(&p, &checked, b"NEW", || {
            std::fs::rename(&other, &p).unwrap();
        });
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        let now = std::fs::read(&p).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        match r {
            Err(HeirWriteError::Refused(m)) => assert_eq!(m, HEIR_PATH_CHANGED),
            other => panic!("not refused: {other:?}"),
        }
        assert_eq!(now, b"SWAPPED");
        assert_eq!(names.len(), 1, "{names:?}");
    }

    /// Every new-file name of the folder taken: a write error, nothing
    /// replaced, the old file and the 100 others left alone.
    #[test]
    fn grade_heir_file_replace_temp_names_exhausted() {
        let dir = folder("grade-names");
        let p = dir.join("h.txt");
        std::fs::write(&p, b"OLD").unwrap();
        for n in 0..100 {
            std::fs::write(
                dir.join(format!(".mr.{}.{n}.tmp", std::process::id())),
                b"X",
            )
            .unwrap();
        }
        let checked = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
        let r = replace_checked(&p, &checked, b"NEW");
        let now = std::fs::read(&p).unwrap();
        let count = std::fs::read_dir(&dir).unwrap().count();
        let others_kept = (0..100).all(|n| {
            std::fs::read(dir.join(format!(".mr.{}.{n}.tmp", std::process::id()))).ok()
                == Some(b"X".to_vec())
        });
        let _ = std::fs::remove_dir_all(&dir);
        match r {
            Err(HeirWriteError::Io(e)) => {
                assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
                assert_eq!(e.to_string(), "File exists (os error 17)");
            }
            other => panic!("not a write error: {other:?}"),
        }
        assert_eq!(now, b"OLD");
        assert_eq!(count, 101);
        assert!(others_kept);
    }

    /// The first name taken only (a stale file of a killed run with this
    /// pid): the next free name is used, the stale file is left alone.
    #[test]
    fn grade_heir_file_replace_first_temp_name_taken() {
        let dir = folder("grade-first");
        let p = dir.join("h.txt");
        std::fs::write(&p, b"OLD").unwrap();
        let stale = dir.join(format!(".mr.{}.0.tmp", std::process::id()));
        std::fs::write(&stale, b"X").unwrap();
        let checked = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
        let r = replace_checked(&p, &checked, b"NEW");
        let now = std::fs::read(&p).unwrap();
        let kept = std::fs::read(&stale).unwrap();
        let count = std::fs::read_dir(&dir).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(now, b"NEW");
        assert_eq!(kept, b"X");
        assert_eq!(count, 2);
    }

    /// Names 0 to 98 taken, the hundredth (99) free: the replacement
    /// succeeds (the bound is 100 names, not 99).
    #[test]
    fn grade_heir_file_replace_last_temp_name_free() {
        let dir = folder("grade-last");
        let p = dir.join("h.txt");
        std::fs::write(&p, b"OLD").unwrap();
        for n in 0..99 {
            std::fs::write(
                dir.join(format!(".mr.{}.{n}.tmp", std::process::id())),
                b"X",
            )
            .unwrap();
        }
        let checked = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
        let r = replace_checked(&p, &checked, b"NEW");
        let now = std::fs::read(&p).unwrap();
        let count = std::fs::read_dir(&dir).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(now, b"NEW");
        assert_eq!(count, 100);
    }

    /// A create error that is not EEXIST (the folder refuses a new file) is
    /// the write error at once, not retried through the names.
    #[test]
    fn grade_heir_file_replace_create_error_is_not_retried() {
        use posix::fs::PermissionsExt as _;
        use std::os::unix as posix;
        if super::effective_user() == 0 {
            return;
        }
        let dir = folder("grade-eacces");
        let p = dir.join("h.txt");
        std::fs::write(&p, b"OLD").unwrap();
        let checked = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        let r = replace_checked(&p, &checked, b"NEW");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let now = std::fs::read(&p).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        match r {
            Err(HeirWriteError::Io(e)) => {
                assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied, "{e}")
            }
            other => panic!("not the create error: {other:?}"),
        }
        assert_eq!(now, b"OLD");
    }
}
