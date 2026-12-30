//! The RAM folder, the session lock and the wipe (spec §3.5); the wipe's
//! signal and panic paths are built at S10-S11.

use std::fs::File;
use std::path::{Path, PathBuf};

/// `statfs` `f_type` of tmpfs and ramfs.
const TMPFS_MAGIC: i64 = 0x0102_1994;
const RAMFS_MAGIC: i64 = 0x8584_58f6;

/// `$XDG_RUNTIME_DIR` when it is set, absolute, an existing directory on
/// tmpfs or ramfs that holds no folder of another user at
/// `refugium-sitting` (the RAM folder's parent, E-SIT-45); else `None`.
pub fn runtime_dir() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    // SAFETY: `geteuid` has no preconditions.
    runtime_dir_as(p, unsafe { libc::geteuid() })
}

/// [`runtime_dir`] for the path `p` and the user `euid` (a seam: a test
/// cannot make a folder of another user).
pub fn runtime_dir_as(p: PathBuf, euid: u32) -> Option<PathBuf> {
    if !p.is_absolute() || !p.is_dir() {
        return None;
    }
    if foreign_folder(&p, euid) {
        return None;
    }
    ram_dir(p)
}

/// `p` when it is absolute, an existing directory and on tmpfs or ramfs (base §3.5's test
/// without E-SIT-45's folder check: the kit commands' K9 test), else `None`.
pub fn ram_dir(p: PathBuf) -> Option<PathBuf> {
    if !p.is_absolute() || !p.is_dir() {
        return None;
    }
    let c = std::ffi::CString::new(p.to_str()?).ok()?;
    let mut st: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c` is a NUL-terminated path and `st` a valid out-buffer.
    if unsafe { libc::statfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    // `f_type`'s type differs by target.
    #[allow(clippy::unnecessary_cast)]
    let t = st.f_type as i64;
    (t == TMPFS_MAGIC || t == RAMFS_MAGIC).then_some(p)
}

/// Whether `runtime/refugium-sitting` is a folder whose owner is not `euid`
/// (E-SIT-45: such a folder is neither wiped nor used; ST-RAM-01).
pub fn foreign_folder(runtime: &Path, euid: u32) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(runtime.join(Ram::NAME)).is_ok_and(|m| m.is_dir() && m.uid() != euid)
}

/// ST-LINK-01's text: `what` is `a link to <target>` or `a file`.
pub fn st_link_01(path: &Path, what: &str) -> String {
    format!(
        "warning: {} was {what}, and mr-sitting never makes one there: another program or person made it, as an attacker does to make mr-sitting overwrite or delete other files; mr-sitting deleted it without following or opening it, so no other file was changed",
        path.display()
    )
}

/// ST-LINK-01's `what` for an entry that is a link.
fn link_what(path: &Path) -> String {
    let target = std::fs::read_link(path).unwrap_or_default();
    format!("a link to {}", target.display())
}

/// E-SIT-45, E-SIT-46: a link at `path` is unlinked (never followed);
/// `Ok(Some(ST-LINK-01))` when one was there, `Ok(None)` when none was.
pub fn remove_link(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => {
            let what = link_what(path);
            std::fs::remove_file(path)?;
            Ok(Some(st_link_01(path, &what)))
        }
        _ => Ok(None),
    }
}

/// The session lock: an exclusive `flock` on
/// `$XDG_RUNTIME_DIR/refugium-sitting.lock` (created 0600). The file is never
/// unlinked: dropping the lock only releases the `flock` (spec §3.5).
pub struct Lock {
    _file: File,
}

/// Why the lock was not taken.
#[derive(Debug)]
pub enum LockError {
    /// Held by another process (ST-START-02).
    Held,
    /// The file could not be opened or locked.
    Io(std::io::Error),
}

impl Lock {
    /// Takes the lock in `runtime`.
    pub fn take(runtime: &Path) -> Result<Lock, LockError> {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::OpenOptionsExt;
        let path = runtime.join("refugium-sitting.lock");
        // O_NOFOLLOW: a link here (E-SIT-45 removes one first) is refused,
        // never followed.
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&path)
            .map_err(LockError::Io)?;
        // SAFETY: a valid open descriptor.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let e = std::io::Error::last_os_error();
            return Err(if e.raw_os_error() == Some(libc::EWOULDBLOCK) {
                LockError::Held
            } else {
                LockError::Io(e)
            });
        }
        Ok(Lock { _file: file })
    }
}

/// The RAM folder `$XDG_RUNTIME_DIR/refugium-sitting/` (spec §3.5): made
/// mode 0700 when the session starts making keys, holds I3 as `plates`, and
/// is wiped (every file overwritten with zeros, `fsync`ed, unlinked, then
/// the folder removed) when the session ends.
pub struct Ram {
    dir: PathBuf,
}

impl Ram {
    /// The folder's name under the runtime folder.
    pub const NAME: &'static str = "refugium-sitting";

    /// Makes the folder (mode 0700) under `runtime`.
    pub fn create(runtime: &Path) -> std::io::Result<Ram> {
        use std::os::unix::fs::DirBuilderExt;
        let dir = runtime.join(Ram::NAME);
        std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
        register_dir(Some(dir.clone()));
        Ok(Ram { dir })
    }

    /// The path of `name` in the folder (ST-PL-01's `<path>`, E-SIT-54).
    pub fn file_path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Writes `bytes` as `name` atomically: `<name>.tmp` (0600), write,
    /// `fsync`, rename; `Some(ST-LINK-01)` as [`write_atomic`].
    pub fn put(&self, name: &str, bytes: &[u8]) -> std::io::Result<Option<String>> {
        write_atomic(&self.dir.join(name), bytes)
    }

    /// Wipes one file of the folder if it is there (zeros, `fsync`,
    /// unlink); a failure prints ST-HARD-02 through `say`. A link there is
    /// unlinked, never followed: `Some(ST-LINK-01)` (E-SIT-46).
    pub fn wipe_one(&self, name: &str, say: &mut dyn FnMut(&str)) -> Option<String> {
        match self.wipe_one_err(name) {
            Ok(link) => link,
            Err(e) => {
                say(&hard_02(&e, &self.dir.join(name)));
                None
            }
        }
    }

    /// [`Ram::wipe_one`] with the failure returned, not printed: the caller words it
    /// (mr#273 review r2 I1, the pre-print wipe of the seed sheet).
    pub fn wipe_one_err(&self, name: &str) -> std::io::Result<Option<String>> {
        let p = self.dir.join(name);
        let Ok(m) = std::fs::symlink_metadata(&p) else {
            return Ok(None);
        };
        if m.file_type().is_symlink() {
            return remove_link(&p);
        }
        zero(&p)?;
        std::fs::remove_file(&p)?;
        Ok(None)
    }

    /// The folder's path.
    #[cfg(test)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The wipe (§3.5): see [`wipe`]; `code` is the stop's exit code.
    pub fn wipe(self, code: u8, say: &mut dyn FnMut(&str)) -> u8 {
        // Held to the end: a signal that arrives meanwhile waits for it, so
        // the process never ends with this wipe half done.
        let _busy = WIPING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        register_dir(None);
        // Each text is also kept until the session has shown it: a signal
        // fallback that ends the process first prints it (E-SIT-62).
        let mut keep = |t: &str| {
            PENDING
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(t.to_owned());
            say(t);
        };
        let failed = wipe_failed(&self.dir, &remove_any, &mut keep);
        if failed {
            // The folder is now the session's, not the watcher's: a signal
            // that ends the process after this must still exit 32 (R10;
            // final review M7).
            RAM_WIPE_FAILED.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        wiped_code(code, failed)
    }
}

/// The session's own wipe's ST-HARD-02 texts not yet shown (sit-stop-warning-lost).
static PENDING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The session has shown the wipe's texts: the fallback no longer prints them.
pub fn wipe_texts_shown() {
    PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

/// Set once the session's own wipe of the RAM folder failed; the signal
/// fallback, which then has no folder to wipe, still exits 32 (R10).
static RAM_WIPE_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Removes a file or an empty folder.
pub fn remove_any(p: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(p)?.is_dir() {
        std::fs::remove_dir(p)
    } else {
        std::fs::remove_file(p)
    }
}

/// Overwrites the file with zeros of its length and `fsync`s it.
pub(crate) fn zero(p: &Path) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    // O_NOFOLLOW: a link swapped in for the file after the caller's check is
    // refused (ELOOP), never written through. O_NONBLOCK: a FIFO swapped in
    // fails the open (ENXIO) instead of blocking the wipe.
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(p)?;
    let m = f.metadata()?;
    if !m.is_file() {
        return Err(std::io::Error::from_raw_os_error(libc::EINVAL));
    }
    let len = m.len();
    let zeros = [0u8; 4096];
    let mut left = len;
    while left > 0 {
        let n = usize::try_from(left.min(4096)).unwrap_or(4096);
        f.write_all(&zeros[..n])?;
        left -= n as u64;
    }
    f.sync_all()
}

/// `<path>.tmp` (mode 0600), write, `fsync`, rename onto `path`; the
/// `.tmp` is zeroed and removed again if any step after its creation fails. Whatever
/// is at `<path>.tmp` first (E-SIT-46): a link is unlinked, never
/// followed, and its ST-LINK-01 is the `Some` of the result; any other
/// entry but a folder (an earlier write's leftover) is unlinked, never
/// opened; a folder fails as `<path>.tmp is a folder`. The `.tmp` is then
/// made with `O_EXCL`, so no existing file is ever written through.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<Option<String>> {
    write_atomic_seam(path, bytes, &|_| {})
}

/// [`write_atomic`] with a test seam: `created` runs with the `.tmp`'s path right after it is made.
fn write_atomic_seam(
    path: &Path,
    bytes: &[u8],
    created: &dyn Fn(&Path),
) -> std::io::Result<Option<String>> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut warning = None;
    match std::fs::symlink_metadata(&tmp) {
        Ok(m) if m.file_type().is_symlink() => warning = remove_link(&tmp)?,
        Ok(m) if m.is_dir() => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("{} is a folder", tmp.display()),
            ));
        }
        Ok(_) => std::fs::remove_file(&tmp)?,
        Err(_) => {}
    }
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)?;
    created(&tmp);
    let go = || -> std::io::Result<()> {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    };
    let r = go();
    if r.is_err() {
        // The .tmp may hold a partly or wholly written secret: zero it, then unlink (mr#272 S-2).
        let _ = zero(&tmp);
        let _ = std::fs::remove_file(&tmp);
    }
    r.map(|()| warning)
}

/// The seed series' printable sheet, in the RAM folder (mr#272 S-2).
pub const SHEET_FILE: &str = "seed-backups.html";

/// ST-HARD-02's text; the seed sheet (and its `.tmp`) is named as such, any other file is "the plates file".
pub(crate) fn hard_02(e: &std::io::Error, path: &Path) -> String {
    // mr#273 review r2 N1: the two names exactly, not a prefix.
    let sheet_names = [
        SHEET_FILE,
        "seed-backups.html.tmp",
        "creator-recovery.html",
        "creator-recovery.html.tmp",
        "seed-backup.html",
        "seed-backup.html.tmp",
    ];
    let what = if path.file_name().is_some_and(|n| {
        sheet_names
            .iter()
            .any(|s| n.as_encoded_bytes() == s.as_bytes())
    }) {
        "seed sheet"
    } else {
        "plates file"
    };
    format!(
        "warning: the {what} could not be wiped ({e}): delete {} now",
        path.display()
    )
}

/// The wipe of a folder with `remove` as the removal of each file and then
/// of the folder (spec §3.5): every regular file is overwritten with zeros,
/// `fsync`ed, then removed; each failure prints ST-HARD-02 through `say`
/// (one text per file) and the wipe goes on. The result is `code`, the stop's exit code,
/// unchanged, or [`wiped_code`]'s when a file or the folder stays.
pub fn wipe(
    dir: &Path,
    remove: &dyn Fn(&Path) -> std::io::Result<()>,
    code: u8,
    say: &mut dyn FnMut(&str),
) -> u8 {
    wiped_code(code, wipe_failed(dir, remove, say))
}

/// [`wipe`] without the code: whether a file or the folder stayed.
fn wipe_failed(
    dir: &Path,
    remove: &dyn Fn(&Path) -> std::io::Result<()>,
    say: &mut dyn FnMut(&str),
) -> bool {
    wipe_listing(dir, remove, say, |path| std::fs::read_dir(path))
}

fn wipe_listing<I: Iterator<Item = std::io::Result<std::fs::DirEntry>>>(
    dir: &Path,
    remove: &dyn Fn(&Path) -> std::io::Result<()>,
    say: &mut dyn FnMut(&str),
    list: impl FnOnce(&Path) -> std::io::Result<I>,
) -> bool {
    let mut failed = false;
    // An entry the wipe does not zero (not a regular file, or unreadable) keeps the
    // folder; the folder is then named even after a file was.
    let mut skipped = false;
    let mut note = |p: &Path, e: &std::io::Error, folder: bool| {
        // A path already gone (the other wipe, the signal's or the stop's,
        // got there first) is wiped, not a failure.
        if e.kind() == std::io::ErrorKind::NotFound {
            return;
        }
        // Every surviving file is named, one text per file; the folder is
        // named only when no file was, since a folder that fails because a
        // named file stays adds nothing to the holder's list.
        if folder && failed {
            return;
        }
        failed = true;
        say(&hard_02(e, p));
    };
    // The folder is opened once, O_DIRECTORY|O_NOFOLLOW, and every entry is
    // reached through that descriptor (`/proc/self/fd/<n>`), so a swap of
    // `dir` for a link after the caller's check changes nothing: the wipe
    // never lists, zeroes or removes anything in the link's target. Where
    // there is no /proc, the path is used as before.
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    let held = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(dir);
    let via = match &held {
        Ok(h) if Path::new("/proc/self/fd").is_dir() => {
            Some(PathBuf::from(format!("/proc/self/fd/{}", h.as_raw_fd())))
        }
        Ok(_) => Some(dir.to_path_buf()),
        Err(_) => None,
    };
    if let Some(Ok(rd)) = via.as_deref().map(list) {
        let via = via.as_deref().unwrap_or(dir);
        for e in rd {
            let Ok(e) = e else {
                skipped = true;
                continue;
            };
            let p = via.join(e.file_name());
            let shown = dir.join(e.file_name());
            match std::fs::symlink_metadata(&p) {
                Ok(m) if m.is_file() => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                _ => {
                    skipped = true;
                    continue;
                }
            }
            let r = zero(&p).and_then(|()| remove(&p));
            if let Err(err) = r {
                note(&shown, &err, false);
            }
        }
    }
    if let Err(err) = remove(dir) {
        note(dir, &err, !skipped);
    }
    failed
}

/// The exit code after a wipe that ended with `code`: a failed wipe adds
/// 32 (IO) to a check's code and replaces a stop's or a signal's (R10: the
/// operator must now act on the device).
pub fn wiped_code(code: u8, failed: bool) -> u8 {
    use mr_cli::exit_codes as X;
    match (failed, code) {
        (false, c) => c,
        (true, c) if c < X::USAGE => c | X::IO,
        (true, _) => X::IO,
    }
}

/// What the stale check found at the RAM folder's path (§3.5, E-SIT-45).
pub enum Stale {
    /// Nothing there.
    None,
    /// A folder of this user, now wiped: ST-START-01.
    Folder,
    /// Anything else (a link, a file), now unlinked, never followed or
    /// opened: ST-LINK-01's text.
    Removed(String),
}

/// The stale check at start (E-SIT-45), failure texts through `say`. The
/// caller has made sure no folder of another user is there
/// ([`runtime_dir`]).
pub fn wipe_stale(dir: &Path, say: &mut dyn FnMut(&str)) -> Stale {
    let Ok(m) = std::fs::symlink_metadata(dir) else {
        return Stale::None;
    };
    if m.is_dir() {
        // A wipe that left a file or the folder printed its ST-HARD-02 texts:
        // ST-START-01 (which says the folder is wiped) is then not shown.
        if wipe_failed(dir, &remove_any, say) {
            return Stale::None;
        }
        return Stale::Folder;
    }
    let what = if m.file_type().is_symlink() {
        link_what(dir)
    } else {
        "a file".to_owned()
    };
    match std::fs::remove_file(dir) {
        Ok(()) => Stale::Removed(st_link_01(dir, &what)),
        Err(e) => {
            say(&hard_02(&e, dir));
            Stale::None
        }
    }
}

/// Everything a signal or a stop must undo: the RAM folder
/// and (once written) the hand-back's path for ST-END-04.
struct Live {
    dir: Option<PathBuf>,
    hand_back: Option<PathBuf>,
    /// Every hand-back file this session renamed (§T7.4), in the order made.
    replaced: Vec<PathBuf>,
    /// What the closing-out path holds, for ST-END-04's `<check>`.
    check: Check,
    /// The SeedHammer may still hold this sitting's sealed payload (S3 K8:
    /// K7.2 step 4 to ST-SH-16, a device left holding it included).
    device: bool,
    /// The approval `-3` route's stage (spec 3.2); `None` off that route.
    r2: Option<Stage>,
}

/// What the closing-out path holds (§T15.1's ST-END-04 `<check>`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check {
    /// No I9 is there: the check was not run (or its result was renamed).
    NotRun,
    /// An I9 with `result fail` is there.
    Failed,
    /// An I9 with `result pass` is there.
    Passed,
}

/// Held by [`Ram::wipe`] for its whole run (see there).
static WIPING: std::sync::Mutex<()> = std::sync::Mutex::new(());

static LIVE: std::sync::Mutex<Live> = std::sync::Mutex::new(Live {
    dir: None,
    hand_back: None,
    replaced: Vec::new(),
    check: Check::NotRun,
    device: false,
    r2: None,
});

fn live() -> std::sync::MutexGuard<'static, Live> {
    LIVE.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Records the RAM folder the signal path wipes (`None`: it is gone).
pub fn register_dir(d: Option<PathBuf>) {
    if let Some(dir) = &d {
        emergency_dir(dir);
    } else {
        EM_DIR_FD.store(NO_EM_DIR, std::sync::atomic::Ordering::SeqCst);
    }
    live().dir = d;
    refresh_emergency();
}

/// Records that the hand-back is written, for ST-END-04.
pub fn register_hand_back(p: PathBuf) {
    live().hand_back = Some(p);
    refresh_emergency();
}

/// §T7.4: the hand-back at `from` was renamed to `to`; no hand-back is at its
/// path until the next one is written (ST-Q-01 and ST-END-03 then apply).
pub fn register_replaced(to: PathBuf) {
    let mut l = live();
    l.hand_back = None;
    l.replaced.push(to);
    drop(l);
    refresh_emergency();
}

/// The `<replaced>` fill of ST-Q-01 and ST-END-03 (§T8): empty unless a hand-back
/// was renamed and none is written since.
pub fn replaced_clause() -> String {
    clause_of(&live())
}

fn clause_of(l: &Live) -> String {
    if l.hand_back.is_some() || l.replaced.is_empty() {
        return String::new();
    }
    let files: Vec<String> = l.replaced.iter().map(|p| p.display().to_string()).collect();
    format!(
        ". Every file named {} is a hand-back of seeds that no longer exist: use none of them in mr-gui",
        files.join(", ")
    )
}

/// The worker's fallback text (A1 §3 item 3): ST-END-17 once the hand-back
/// is written, else ST-END-16 with its `<replaced>` fill; `code` the stop's.
pub fn worker_fallback_text(code: u8) -> String {
    let l = live();
    if let Some(stage) = l.r2 {
        return si_stop(stage, false, &device_text(l.device));
    }
    let plates = fallback_plates(code);
    match &l.hand_back {
        Some(p) => st_end_17(p, l.check, l.device, plates),
        None => format!("{}{}", st_end_16(plates), clause_of(&l)),
    }
}

/// ST-END-03 with its `<replaced>` fill.
/// Normal ordering writes the plates file only after the hand-back.
/// Keep the plates warning for defensive callers reporting a file.
pub fn st_end_03(plates: bool) -> String {
    let t = if plates {
        ST_END_03.replacen(
            ", and nothing",
            ", the plates file is deleted, and nothing",
            1,
        )
    } else {
        ST_END_03.to_owned()
    };
    format!("{t}{}", replaced_clause())
}

/// The hand-back's path once written, and what the closing-out path holds:
/// the state ST-Q-02 and ST-END-04 read.
pub fn written_state() -> Option<(PathBuf, Check)> {
    let l = live();
    l.hand_back.clone().map(|h| (h, l.check))
}

/// Records whether the SeedHammer may still hold the sealed payload (K8).
pub fn register_device(may_hold: bool) {
    live().device = may_hold;
    refresh_emergency();
}

/// Records the approval `-3` route's stage (spec 3.2; `None`: not that route), read by the quit
/// question and the fallback texts (architect-bw-mr2b-quit-custody-1211).
pub fn register_r2(stage: Option<Stage>) {
    live().r2 = stage;
    refresh_emergency();
}

/// The stop text of a stop before the session starts: SI-STOP-A once `sit` has read a `-3`
/// approval (spec 3.2: stage A starts there; ST-END-03 is replaced on that route), else ST-END-03.
pub fn pre_session_stop_text() -> String {
    match r2_stage() {
        Some(stage) => si_stop(stage, true, ""),
        None => ST_END_03.to_owned(),
    }
}

/// The stage [`register_r2`] recorded.
pub fn r2_stage() -> Option<Stage> {
    live().r2
}

/// The route-2 quit question of `stage`, with `<running>` (a check run in flight) and ST-Q-02's
/// `<device>`: SI-Q-B after SI-5, SI-Q-C from the save of the result file; `None` before SI-5
/// (ST-Q-01 applies).
pub fn si_quit(stage: Stage, running: bool) -> Option<String> {
    let base = match stage {
        Stage::A => return None,
        Stage::B => format!(
            "quit the sitting? The wallet it finalized is not delivered and is never used: mr-sitting wipes the seeds and passphrases from its memory{}. Destroy every plate and paper of the seeds made in this sitting. A plate or paper made here for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup.",
            if running {
                "; the check now running stops, and no result of it is written"
            } else {
                ""
            }
        ),
        Stage::C => "quit the sitting? The wallet was delivered: keep every backup made in this sitting; mr-sitting wipes the seeds and passphrases from its memory.".to_owned(),
    };
    Some(format!("{base}{}", device_q02()))
}

/// K8's `<custody>`: what a SeedHammer out of the holder's custody means for the
/// seeds (K19 STOP-4), the tail ST-Q-02, ST-END-04 and ST-SH-22 share.
pub const CUSTODY_TAIL: &str = "your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it";

/// ST-Q-02's `<device>` (K11): empty unless the device may hold the payload.
pub fn device_q02() -> String {
    if live().device {
        format!(
            " The SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed. If the SeedHammer leaves your custody before that, {CUSTODY_TAIL}."
        )
    } else {
        String::new()
    }
}

/// ST-END-04's `<device>` (K11): empty unless the device may hold the payload.
pub fn device_end04() -> String {
    device_text(live().device)
}

/// ST-END-04's and ST-END-17's `<device>` (K11) for `device` (the device may hold the
/// payload); the caller reads `device` itself, so a caller already holding [`live`]'s lock
/// reads it under that lock.
fn device_text(device: bool) -> String {
    if device {
        format!(
            "; the SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed. If the SeedHammer leaves your custody before that, {CUSTODY_TAIL}"
        )
    } else {
        String::new()
    }
}

/// Records what the closing-out path holds.
pub fn register_check(check: Check) {
    live().check = check;
    refresh_emergency();
}

/// ST-END-03 with no plates clause (E-SIT-70): what a stop before a session
/// exists prints (no plates file was written).
pub const ST_END_03: &str = "mr-sitting: the sitting stopped before the hand-back was written: the seeds and passphrases are wiped from mr-sitting's memory, and nothing is kept. The seeds it made are never used (a brought seed stays as it was): destroy any plate or paper copy made of them, then run the plan again (new draws make new seeds)";

/// SI-STOP-B (spec 3.2): the stop after the wallet was finalized and before every backup was
/// checked, on the approval `-3` route.
pub const SI_STOP_B: &str = "mr-sitting: the sitting stopped before every backup was checked: the wallet it finalized is not delivered and is never used. The seeds and passphrases are wiped from mr-sitting's memory. Destroy every plate and paper of the seeds made in this sitting. A plate or paper made here for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup. Destroy the recovery sheet if one was made, and delete every photo of it. Then run the sitting again from the same approval (new draws make new seeds)";

/// SI-STOP-A (spec 3.2): the stop before the wallet was finalized, on the approval `-3` route.
pub const SI_STOP_A: &str = "mr-sitting: the sitting stopped before the wallet was finalized: the seeds and passphrases are wiped from mr-sitting's memory, nothing is kept, and no backup was made yet. Run the sitting again from the same approval (new draws make new seeds)";

/// SI-STOP-C (spec 3.2): the stop after the wallet was delivered, on the approval `-3` route.
pub const SI_STOP_C: &str = "mr-sitting: the sitting stopped after the wallet was delivered: keep every backup made in it. The seeds and passphrases are wiped from mr-sitting's memory";

/// The stage a stop on the approval `-3` route came at (spec 3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Before SI-5.
    A,
    /// After SI-5, before SI-9 delivered.
    B,
    /// After SI-9 delivered.
    C,
}

/// The stop text of `stage`; `wiped` false when the stop beat the wipe (then the wipe sentence is
/// replaced, as ST-END-17's is); `device` is [`device_end04`]'s clause.
pub fn si_stop(stage: Stage, wiped: bool, device: &str) -> String {
    let (base, sentence) = match stage {
        Stage::A => (
            SI_STOP_A,
            "the seeds and passphrases are wiped from mr-sitting's memory",
        ),
        Stage::B => (
            SI_STOP_B,
            "The seeds and passphrases are wiped from mr-sitting's memory",
        ),
        Stage::C => (
            SI_STOP_C,
            "The seeds and passphrases are wiped from mr-sitting's memory",
        ),
    };
    let text = if wiped {
        base.to_owned()
    } else {
        base.replace(
            sentence,
            "mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else",
        )
    };
    format!("{text}{device}")
}

/// ST-END-04.
pub fn st_end_04(path: &Path, check: Check, plates: bool) -> String {
    let clause = match check {
        Check::NotRun => {
            "; the wallet check was not run: run it before any deposit, as mr-gui lists it"
        }
        Check::Failed => "; the wallet check failed: mr-gui will not take deposits to this wallet",
        Check::Passed => "",
    };
    format!(
        "mr-sitting: the sitting stopped after the hand-back was written: the hand-back {} is kept (take it to mr-gui to make the wallet card, its mr1 strings), {}the seeds and passphrases are wiped from mr-sitting's memory{}{clause}{}",
        path.display(),
        if plates { "" } else { "and " },
        if plates {
            ", and the plates file is deleted"
        } else {
            ""
        },
        device_end04()
    )
}

/// Set once the session printed its end text; the 5 s fallback then prints
/// [`ST_END_18`] only.
static END_PRINTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Records that the session printed its end text (ST-END-03 or ST-END-04).
pub fn mark_end_printed() {
    END_PRINTED.store(true, std::sync::atomic::Ordering::SeqCst);
    refresh_emergency();
}

/// Whether the end text was marked printed.
pub fn end_printed() -> bool {
    END_PRINTED.load(std::sync::atomic::Ordering::SeqCst)
}

/// Test accessor: clears the stop deadline (an in-process test starting a session).
#[cfg(test)]
pub fn reset_stop_deadline() {
    let mut g = GRACE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    g.0 += 1;
    g.1 = false;
    GRACE_OVER.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// Test seam: what signal `sig` leaves behind for a read that returned (the
/// signal recorded and the stop flag set).
#[cfg(test)]
pub fn signal_for_test(sig: i32) {
    SIGNAL.store(sig, std::sync::atomic::Ordering::SeqCst);
    STOP.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Test seam: a new run in the same process (no signal, no stop, no typed stop).
#[cfg(test)]
pub fn clear_stop_for_test() {
    SIGNAL.store(0, std::sync::atomic::Ordering::SeqCst);
    STOP.store(false, std::sync::atomic::Ordering::SeqCst);
    reset_typed_stop();
}

/// Test accessor: clears the mark. Use nextest process isolation for rows that reset
/// this process-global state. Concurrent tests in one process may race.
#[cfg(test)]
pub fn reset_end_printed() {
    END_PRINTED.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// ST-END-16: the fallback, no hand-back written yet (E-SIT-62).
pub const ST_END_16: &str = "mr-sitting: the session stopped before the hand-back was written: nothing is kept, but mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else. The roots and seeds it made are never used (a brought seed stays as it was): destroy any plate or paper copy made of them, then run the plan again (new draws make new seeds)";

/// ST-END-16 with its `<plates>` fill (A1-2).
pub fn st_end_16(plates: bool) -> String {
    if plates {
        ST_END_16.replacen("written: ", "written: the plates file is wiped and ", 1)
    } else {
        ST_END_16.to_owned()
    }
}

/// ST-END-19 (E-OS-1.8): after every post-cleanup report of `sit` and `practice`.
pub const ST_END_19: &str = "The terminal program that showed your words can keep text it displayed, outside mr-sitting's control (the mr-sitting-stick's terminal is designed with scrollback disabled): close this terminal window now.";

/// Set when the session wrote a plates file (A1-2).
static PLATES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The session wrote a plates file.
pub fn register_plates() {
    PLATES.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// ST-END-16/17's plates clause: a plates file was registered and no wipe failed.
pub fn fallback_plates(code: u8) -> bool {
    PLATES.load(std::sync::atomic::Ordering::SeqCst) && code != mr_cli::exit_codes::IO
}

/// ST-END-17: the fallback, hand-back written (E-SIT-62); the clause is the
/// phone wallet one when the check was not run, ST-END-04's failed clause when
/// it failed, none when it passed; then ST-END-04's `<device>` (K8, K11) for `device`.
pub fn st_end_17(path: &Path, check: Check, device: bool, plates: bool) -> String {
    let clause = match check {
        Check::NotRun => {
            "; the phone wallet check was not run: run it before any deposit, as mr-gui's list of checks for the card says"
        }
        Check::Failed => "; the wallet check failed: mr-gui will not take deposits to this wallet",
        Check::Passed => "",
    };
    format!(
        "mr-sitting: the session stopped after the hand-back was written: the hand-back {} is kept (take it to mr-gui to make the card){}, but mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else{clause}{}",
        path.display(),
        if plates {
            " and the plates file is wiped"
        } else {
            ""
        },
        device_text(device)
    )
}

/// ST-END-18: the fallback after an end text was printed (E-SIT-62).
pub const ST_END_18: &str = "mr-sitting: a check was still running after the stop, so mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else";

/// ST-END-20: a photo was still being read at an end that has no stop text to say it.
pub const ST_END_20: &str = "mr-sitting: a photo was still being read, so mr-sitting ended before it could wipe that photo from its memory: turn this computer off before you use it for anything else";

/// What the quit question adds while a photo is still being read.
pub const PHOTO_AT_QUIT: &str = "A photo is still being read in the background: if that has not ended 5 seconds after you quit, its copy stays in memory, and mr-sitting says so.";

/// The write end of the signal pipe.
static PIPE_W: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

extern "C" fn on_signal(sig: libc::c_int) {
    let b = u8::try_from(sig).unwrap_or(0);
    let fd = PIPE_W.load(std::sync::atomic::Ordering::Relaxed);
    // SAFETY: preserve this thread's interrupted errno across the async-signal-safe write.
    unsafe {
        let errno = libc::__errno_location();
        let saved = *errno;
        libc::write(fd, std::ptr::addr_of!(b).cast(), 1);
        *errno = saved;
    }
}

/// How long the watcher waits for the session to stop itself after the
/// first signal, before it falls back to wiping and exiting by itself.
pub const STOP_GRACE: std::time::Duration = std::time::Duration::from_secs(5);

/// Set by the watcher on the first signal: the session is to stop.
static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The stop pipe's ends: the read end is polled by the blocked reads, the
/// write end gets one byte on the first signal and is never read.
static STOP_R: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static STOP_W: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// Where the stop stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum End {
    /// No signal has ended the grace.
    Running,
    /// `main` reported the worker joined.
    Done,
    /// The grace ran out: the watcher wipes and exits itself.
    Fallback,
}

static END: std::sync::Mutex<End> = std::sync::Mutex::new(End::Running);
static END_CV: std::sync::Condvar = std::sync::Condvar::new();

/// The closing-check run threads and the threads that read a photo alive (see [`RunGuard`]).
static RUNS: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
static RUNS_CV: std::sync::Condvar = std::sync::Condvar::new();

/// The first signal's number, once the watcher has read it; 0 before.
static SIGNAL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

thread_local! {
    /// Set when the holder typed the stop (Ctrl-C or Ctrl-Q and `y` in the
    /// TUI, `quit`, anything but the network sentence). Per thread: the
    /// session reads its answers on its own thread, and in-process tests
    /// run several sessions at once.
    static TYPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Notes a typed stop (decision 9: 130); `None`, the stop of a read.
pub fn typed_stop<T>() -> Option<T> {
    TYPED.with(|t| t.set(true));
    None
}

/// B10 or B11 has shown a seed's QR: a device may hold that seed.
static QR_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// B-STOP's `?` and ST-Q-01 after B10 or B11 (SPEC 3.2).
pub const EXPOSED_SEED: &str = "A seed already scanned into a device is not part of any wallet. First make sure that every other seed on that device is written down elsewhere. Only then wipe it.";

pub fn set_qr_shown(on: bool) {
    QR_SHOWN.store(on, std::sync::atomic::Ordering::SeqCst);
}

pub fn qr_shown() -> bool {
    QR_SHOWN.load(std::sync::atomic::Ordering::SeqCst)
}

/// Clears this thread's noted typed stop (a session's start).
pub fn reset_typed_stop() {
    set_qr_shown(false);
    TYPED.with(|t| t.set(false));
    // One session per run: a plates file registered by an earlier session of
    // this process (an in-process test) is not this one's.
    PLATES.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// The exit code of a stop that a blocked read returned (`None`): 128+N
/// after signal N (R10; [`reraise`] then ends the process by the signal
/// itself), 130 after a typed stop, else 2, the end of input at a prompt
/// (decision 9).
pub fn stop_code() -> u8 {
    stop_code_of(
        stop_requested(),
        SIGNAL.load(std::sync::atomic::Ordering::SeqCst),
        TYPED.with(std::cell::Cell::get),
    )
}

/// [`stop_code`] from its three inputs: whether a stop was requested, the
/// signal recorded (0 for none) and whether this thread noted a typed stop.
fn stop_code_of(stop: bool, sig: i32, typed: bool) -> u8 {
    if stop && (1..=127).contains(&sig) {
        128 + u8::try_from(sig).unwrap_or(0)
    } else if typed {
        mr_cli::exit_codes::STOPPED
    } else {
        mr_cli::exit_codes::INVALID
    }
}

/// `main`'s last call: when `code` is 128+N for the signal N that stopped
/// the session, restores N's default action and raises it, so the shell
/// sees the signal (R10); returns otherwise (and if the raise did not end
/// the process).
pub fn reraise(code: u8) {
    let sig = SIGNAL.load(std::sync::atomic::Ordering::SeqCst);
    if sig <= 0 || i32::from(code) != 128 + sig {
        return;
    }
    raise_default(sig);
}

/// Restores `sig`'s default action, unblocks it and raises it.
pub(crate) fn raise_default(sig: libc::c_int) {
    // SAFETY: plain libc calls on a valid signal number and a zeroed,
    // emptied signal set.
    unsafe {
        libc::signal(sig, libc::SIG_DFL);
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, sig);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        libc::raise(sig);
    }
}

/// Whether a signal asked the session to stop.
pub fn stop_requested() -> bool {
    STOP.load(std::sync::atomic::Ordering::SeqCst)
}

/// The stop pipe's read end for `poll`; negative while no signals are
/// installed (`poll` ignores a negative fd).
pub fn stop_fd() -> i32 {
    STOP_R.load(std::sync::atomic::Ordering::Relaxed)
}

/// Asks the session to stop: sets the flag and makes the stop pipe readable.
/// Idempotent.
pub(crate) fn request_stop() {
    STOP.store(true, std::sync::atomic::Ordering::SeqCst);
    let fd = STOP_W.load(std::sync::atomic::Ordering::Relaxed);
    if fd >= 0 {
        let b = 1u8;
        // SAFETY: `fd` is the stop pipe's write end; one valid byte.
        unsafe {
            let errno = libc::__errno_location();
            let saved = *errno;
            libc::write(fd, std::ptr::addr_of!(b).cast(), 1);
            *errno = saved;
        }
    }
}

/// A closing-check run thread, or one that reads a photo, that is alive: [`finished`] waits for it.
pub struct RunGuard(());

impl RunGuard {
    /// Counts one live run thread; dropping the guard uncounts it.
    pub fn start() -> Self {
        *RUNS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) += 1;
        Self(())
    }
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        let mut n = RUNS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *n = n.saturating_sub(1);
        RUNS_CV.notify_all();
    }
}

/// The one stop grace of the run (A1 §3 item 3): a timer thread, started by the
/// first of the first signal's arrival and the stop's start, ends it
/// [`STOP_GRACE`] later. (A timer, not a clock value: `m9_tip_never_reads_clock`
/// forbids a clock read anywhere in the workspace.) `(epoch, started)`.
static GRACE: std::sync::Mutex<(u64, bool)> = std::sync::Mutex::new((0, false));

/// Set by the timer when the grace is over.
static GRACE_OVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the stop's one grace has ended.
fn grace_over() -> bool {
    GRACE_OVER.load(std::sync::atomic::Ordering::SeqCst)
}

/// Ends the grace and wakes every waiter (each waits under its own mutex).
fn end_grace() {
    GRACE_OVER.store(true, std::sync::atomic::Ordering::SeqCst);
    drop(
        RUNS.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    RUNS_CV.notify_all();
    drop(
        END.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    END_CV.notify_all();
}

/// Starts the stop's grace if it has not started (the first call decides; later
/// calls and the watcher share it).
pub fn stop_deadline() {
    let epoch = {
        let mut g = GRACE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if g.1 {
            return;
        }
        g.1 = true;
        g.0
    };
    if !start_grace_timer(epoch) {
        // No thread: the grace counts as over at once (the end texts then print).
        end_grace();
    }
}

/// The grace timer of `epoch`.
extern "C" fn grace_timer(epoch: *mut libc::c_void) -> *mut libc::c_void {
    std::thread::sleep(STOP_GRACE);
    let same = GRACE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .0
        == epoch as u64;
    if same {
        end_grace();
    }
    std::ptr::null_mut()
}

/// Starts [`grace_timer`] on a detached thread; whether it started. A raw pthread, not
/// `std::thread`: std maps each new thread's signal stack from inside that thread, outside the
/// valve, and a refusal panics there and aborts the process. A stop for lack of lockable memory
/// must not abort before the wipe.
fn start_grace_timer(epoch: u64) -> bool {
    // SAFETY: `attr` is initialised before use and destroyed after; `grace_timer` takes its
    // argument as a number and never dereferences it.
    unsafe {
        let mut attr: libc::pthread_attr_t = std::mem::zeroed();
        if libc::pthread_attr_init(&mut attr) != 0 {
            return false;
        }
        let mut thread: libc::pthread_t = std::mem::zeroed();
        let started = libc::pthread_attr_setstacksize(&mut attr, SIGNALS_STACK) == 0
            && libc::pthread_attr_setdetachstate(&mut attr, libc::PTHREAD_CREATE_DETACHED) == 0
            && libc::pthread_create(&mut thread, &attr, grace_timer, epoch as *mut libc::c_void)
                == 0;
        libc::pthread_attr_destroy(&mut attr);
        started
    }
}

/// Waits for the live threads of [`RunGuard`] until the grace ends; whether none is left.
fn runs_done() -> bool {
    let n = RUNS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let n = RUNS_CV
        .wait_while(n, |n| *n > 0 && !grace_over())
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *n == 0
}

/// The end of the grace for the worker and `main` (A1 §3 item 3): waits for
/// live runs until [`stop_deadline`], then decides who reports. Returns
/// whether every run ended (the worker then prints ST-END-02/03/04, else
/// ST-END-16/17). Never returns when the watcher's fallback owns the end: a
/// signal stop with runs still live, or the watcher already fell back.
pub fn settle() -> bool {
    stop_deadline();
    let clear = runs_done();
    let mut e = END
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match *e {
        End::Running if clear || !stop_requested() => {
            *e = End::Done;
            END_CV.notify_all();
            clear
        }
        End::Done => clear,
        _ => {
            drop(e);
            loop {
                std::thread::park();
            }
        }
    }
}

/// `main`'s call after the worker joined: waits up to [`STOP_GRACE`] for
/// live closing-check run threads and a photo's (they own seeds), then tells the watcher
/// the session is done. If the watcher already fell back, parks for ever:
/// the watcher's `_exit` ends the process.
pub fn finished() {
    let _ = settle();
}

/// Every signal of [`stop_signals`] (§3.5, E-SIT-70): a watcher thread asks the session to
/// stop (the blocked reads return `None`, the worker takes its own stop path:
/// the wipe, ST-END-03 or ST-END-04, then 128+N, R10). Only if the session has not
/// finished within [`STOP_GRACE`] does the watcher wipe the RAM folder,
/// unlink the lock, print the text and end by the signal itself (32 if
/// the wipe failed).
pub fn install_signals() {
    SESSION.store(true, std::sync::atomic::Ordering::SeqCst);
    refresh_emergency();
    install_signals_spawned();
}

/// The handlers of a run with no session (`verify`, `root`, `child`,
/// `restore-sheet`; E-SIT-70): the same set and the same stop, but the
/// watcher's fallback prints no text (no RAM folder, no hand-back, no ST-END) but ST-END-20
/// while a photo is still being read.
pub fn install_signals_bare() {
    NO_SESSION.store(true, std::sync::atomic::Ordering::SeqCst);
    install_signals_spawned();
}

/// Set by [`install_signals_bare`]: the fallback prints nothing but ST-END-20.
static NO_SESSION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn install_signals_spawned() {
    install_signals_with(&|f| {
        std::thread::Builder::new()
            .name("mr-sitting-signals".into())
            .stack_size(SIGNALS_STACK)
            .spawn(f)
            .map(drop)
    });
}

/// The catchable termination signals every run handles (E-OS-1.5, E-SIT-70):
/// SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGUSR1, SIGUSR2, SIGALRM, SIGVTALRM,
/// SIGPROF, SIGXCPU, SIGXFSZ, SIGIO, SIGPWR, SIGSTKFLT and every real-time
/// signal. SIGPIPE stays ignored; the fault signals, SIGABRT, SIGKILL and
/// SIGSTOP are not touched.
pub fn stop_signals() -> Vec<libc::c_int> {
    let mut v = vec![
        libc::SIGHUP,
        libc::SIGINT,
        libc::SIGQUIT,
        libc::SIGTERM,
        libc::SIGUSR1,
        libc::SIGUSR2,
        libc::SIGALRM,
        libc::SIGVTALRM,
        libc::SIGPROF,
        libc::SIGXCPU,
        libc::SIGXFSZ,
        libc::SIGIO,
        libc::SIGPWR,
        libc::SIGSTKFLT,
    ];
    v.extend(libc::SIGRTMIN()..=libc::SIGRTMAX());
    v
}

/// The watcher thread's stack: its deepest measured use is 44 kB (W1b).
pub const SIGNALS_STACK: usize = 64 << 10;

/// Spawns a thread running `f`.
pub type Spawn<'a> = &'a dyn Fn(Box<dyn FnOnce() + Send>) -> std::io::Result<()>;

/// `install_signals` with its spawn passed in: the handlers are installed
/// only once the watcher runs, so a failed spawn leaves each signal's
/// default action (the process ends; the next `sit`'s stale wipe takes the
/// plates file, §3.5) rather than a pipe nobody reads.
pub fn install_signals_with(spawn: Spawn<'_>) {
    use std::io::Read;
    use std::os::fd::FromRawFd;
    let warn = || {
        em_write(b"mr-sitting: warning: the signal watcher could not start. Closing the terminal can leave sensitive files in RAM. Quit from inside the program.\n")
    };
    // Both pipes are non-blocking: a flood of signals cannot block a handler.
    let flags = libc::O_CLOEXEC | libc::O_NONBLOCK;
    let mut fds = [0i32; 2];
    // SAFETY: a valid two-int out-buffer.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), flags) } != 0 {
        return warn();
    }
    let mut stop = [0i32; 2];
    // SAFETY: a valid two-int out-buffer.
    if unsafe { libc::pipe2(stop.as_mut_ptr(), flags) } != 0 {
        // SAFETY: both ends of the signal pipe are ours.
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
        return warn();
    }
    // SAFETY: `fds[0]` is the pipe's read end, owned by the thread.
    let rd = unsafe { std::fs::File::from_raw_fd(fds[0]) };
    let watcher = Box::new(move || {
        // The read end is non-blocking: wait for it with `poll`.
        let mut p = libc::pollfd {
            fd: std::os::fd::AsRawFd::as_raw_fd(&rd),
            events: libc::POLLIN,
            revents: 0,
        };
        loop {
            // SAFETY: one valid pollfd.
            let r = unsafe { libc::poll(&mut p, 1, -1) };
            if r > 0 {
                break;
            }
            if r < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return;
            }
        }
        let mut rd = &rd;
        let mut b = [0u8; 1];
        if rd.read_exact(&mut b).is_err() {
            return;
        }
        SIGNAL.store(i32::from(b[0]), std::sync::atomic::Ordering::SeqCst);
        stop_deadline();
        request_stop();
        let e = END
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut e = END_CV
            .wait_while(e, |e| *e == End::Running && !grace_over())
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match *e {
            End::Done => return,
            End::Fallback => loop {
                std::thread::park();
            },
            End::Running => {}
        }
        *e = End::Fallback;
        drop(e);
        stop_on_signal();
    });
    if spawn(watcher).is_err() {
        // SAFETY: the pipes' ends are ours; no handler writes to them.
        unsafe {
            libc::close(fds[1]);
            libc::close(stop[0]);
            libc::close(stop[1]);
        }
        return warn();
    }
    STOP_R.store(stop[0], std::sync::atomic::Ordering::Relaxed);
    STOP_W.store(stop[1], std::sync::atomic::Ordering::Relaxed);
    PIPE_W.store(fds[1], std::sync::atomic::Ordering::Relaxed);
    for sig in stop_signals() {
        // SAFETY: a zeroed `sigaction` with a handler set is valid.
        unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
    }
}

/// The signal fallback's code: `code` (128+N, or the watcher's own wiped
/// code), made 32 when the session's own wipe of the folder failed (R10).
fn fallback_code(code: u8, ram_failed: bool) -> u8 {
    // E-OS-1.3's 32 (a run marked stopping) ranks before a signal's 128+N, as a failed wipe's
    // does (E-SIT-71, architect a1-stop).
    if crate::valve::stopping() {
        return mr_cli::exit_codes::IO;
    }
    wiped_code(code, ram_failed)
}

#[cfg(test)]
pub(crate) fn pending_contains(text: &str) -> bool {
    PENDING.lock().unwrap().iter().any(|t| t == text)
}

/// Keeps `text` until the session has shown it, as the wipe's texts are: a signal fallback that
/// ends the process first prints it above its own (ST-HARD-07, E-SIT-71).
pub fn keep_text(text: &str) {
    PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(text.to_owned());
}

/// What the holder is told when `lp` took a page with a seed and reported no job number.
pub const UNTRACKED_PRINT: &str = "A page with a seed was printed and its print job's number was not reported, so mr-sitting cannot purge it. Before you leave this computer, in another terminal, run lpstat -W all -o, then cancel -x <job> (the first word of each line) for each of your jobs it lists. The deleted file's data can stay on the disk.";

/// Such a job was made: the signal fallback and the emergency stop say it too.
pub fn untracked_print() {
    keep_text(UNTRACKED_PRINT);
    EM_UNTRACKED_PRINT.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// [`untracked_print`] was called: the emergency stop says it.
static EM_UNTRACKED_PRINT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

// The emergency path cannot run a print client or acquire the session lock.
// Set before handing a page to lp, clear only after the last confirmed purge.
static PRINT_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn print_pending(pending: bool) {
    PRINT_PENDING.store(pending, std::sync::atomic::Ordering::SeqCst);
}

fn pending_warning() {
    if PRINT_PENDING.load(std::sync::atomic::Ordering::SeqCst) {
        em_write(b"A Refugium page may still be in the print queue. Before leaving, run lpstat -W all -o and cancel -x <job> (the first word of each line) for each of your jobs. The disk may retain deleted data.\n");
    }
}

pub fn print_warnings() {
    pending_warning();
    if EM_UNTRACKED_PRINT.load(std::sync::atomic::Ordering::SeqCst) {
        em_write(UNTRACKED_PRINT.as_bytes());
        em_write(b"\n");
    }
}

fn stop_on_signal() -> ! {
    use std::io::Write;
    crate::tui::restore_terminal();
    crate::net::restore_echo();
    let (dir, hb, due, device, replaced, r2) = {
        let mut l = live();
        let replaced = clause_of(&l);
        (
            l.dir.take(),
            l.hand_back.take(),
            l.check,
            l.device,
            replaced,
            l.r2,
        )
    };
    let mut say = |t: &str| {
        let _ = writeln!(std::io::stderr(), "{t}");
    };
    let sig = SIGNAL.load(std::sync::atomic::Ordering::SeqCst);
    let mut code = 128u8.saturating_add(u8::try_from(sig).unwrap_or(0));
    if let Some(d) = dir {
        code = wipe(&d, &remove_any, code, &mut say);
    }
    // A wipe the session began (the signal came during a stop) finishes first.
    let _busy = WIPING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Its ST-HARD-02 texts the session has not shown yet (E-SIT-62).
    let held = std::mem::take(
        &mut *PENDING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    for t in held {
        say(&t);
    }
    // The session's own wipe, finished now, may have failed (final review
    // M7): read only after `_busy`, so that wipe has ended.
    let code = fallback_code(
        code,
        RAM_WIPE_FAILED.load(std::sync::atomic::Ordering::SeqCst),
    );
    let plates = fallback_plates(code);
    if !NO_SESSION.load(std::sync::atomic::Ordering::SeqCst) {
        if END_PRINTED.load(std::sync::atomic::Ordering::SeqCst) {
            say(ST_END_18);
        } else if let Some(stage) = r2 {
            say(&si_stop(stage, false, &device_text(device)));
        } else {
            match hb {
                Some(p) => say(&st_end_17(&p, due, device, plates)),
                None => say(&format!("{}{replaced}", st_end_16(plates))),
            }
        }
        say(ST_END_19);
    } else if crate::sheet::reading() {
        say(ST_END_20);
    }
    pending_warning();
    // R10: a failed wipe exits 32; else the signal itself ends the process
    // (128+N to the shell), with `_exit(128+N)` as the fallback.
    if code != mr_cli::exit_codes::IO {
        raise_default(sig);
    }
    // SAFETY: ends the process at once; nothing is left to run.
    unsafe { libc::_exit(i32::from(code)) }
}

// ---- The emergency stop (scratch fix, architect-mr295-abort-band-1208 ruling 1) ----
// An allocation the valve cannot serve (default mode: the reserve is spent; best-effort: the
// retry after the unlock failed) never reaches `handle_alloc_error` while a session or a
// default-mode run is live: `emergency_stop` restores the terminal, writes the pre-rendered
// stop text, wipes the RAM folder through descriptors opened ahead, writes the pre-rendered
// report and `_exit(32)`s. It allocates nothing and takes no lock that could block.

/// Set by [`install_signals`]: the run is a session (`sit`, `practice`).
static SESSION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The pre-rendered stop line(s), each LF-ended (leaked; replaced, never freed).
static EM_HEAD: std::sync::atomic::AtomicPtr<Vec<u8>> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
/// The pre-rendered post-cleanup report and ST-END-19 (leaked; replaced, never freed).
static EM_REPORT: std::sync::atomic::AtomicPtr<Vec<u8>> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
/// The RAM folder's path bytes (for ST-HARD-02), leaked.
static EM_DIR_PATH: std::sync::atomic::AtomicPtr<Vec<u8>> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
const NO_EM_DIR: i32 = i32::MIN;
/// Nonnegative folder descriptor, negative open errno, or NO_EM_DIR if unregistered.
static EM_DIR_FD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(NO_EM_DIR);
/// Its parent (the runtime folder), `O_PATH|O_DIRECTORY`; -1: none.
static EM_PARENT_FD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
/// The first caller takes the emergency stop; any other parks.
pub(crate) fn emergency_in_progress() -> bool {
    EM_ONCE.load(std::sync::atomic::Ordering::SeqCst)
}

static EM_ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn leak_into(slot: &std::sync::atomic::AtomicPtr<Vec<u8>>, v: Vec<u8>) {
    slot.store(
        Box::into_raw(Box::new(v)),
        std::sync::atomic::Ordering::SeqCst,
    );
}

/// Opens the RAM folder and its parent for the emergency stop (allocates; never on that path).
fn emergency_dir(dir: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return;
    };
    let parent = dir.parent().unwrap_or(Path::new("/"));
    let Ok(pc) = std::ffi::CString::new(parent.as_os_str().as_bytes()) else {
        return;
    };
    // SAFETY: NUL-terminated path.
    let d = unsafe {
        libc::open(
            c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    // Capture the folder error before opening its parent can change errno.
    let d = if d < 0 { -em_errno() } else { d };
    // SAFETY: NUL-terminated path.
    let p = unsafe {
        libc::open(
            pc.as_ptr(),
            libc::O_PATH | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    leak_into(&EM_DIR_PATH, dir.as_os_str().as_bytes().to_vec());
    EM_PARENT_FD.store(p, std::sync::atomic::Ordering::SeqCst);
    EM_DIR_FD.store(d, std::sync::atomic::Ordering::SeqCst);
}

/// Re-renders what the emergency stop prints, from the state it depends on (allocates).
pub fn refresh_emergency() {
    let best = crate::valve::best_effort();
    let session = SESSION.load(std::sync::atomic::Ordering::SeqCst);
    let enomem = std::io::Error::from_raw_os_error(libc::ENOMEM);
    let (written, report) = if session {
        let l = live();
        let written = l.hand_back.is_some();
        let report = if END_PRINTED.load(std::sync::atomic::Ordering::SeqCst) {
            ST_END_18.to_owned()
        } else if let Some(stage) = l.r2 {
            si_stop(stage, false, &device_text(l.device))
        } else {
            match &l.hand_back {
                Some(p) => st_end_17(p, l.check, l.device, false),
                None => format!("{}{}", st_end_16(false), clause_of(&l)),
            }
        };
        (written, format!("{report}\n{ST_END_19}\n"))
    } else {
        (false, String::new())
    };
    let head = match (best, session) {
        (true, _) => String::new(),
        (false, true) => format!("{}\n", crate::valve::st_hard_07(written, &enomem)),
        (false, false) => format!("{}\n", crate::valve::st_hard_11(&enomem)),
    };
    leak_into(&EM_HEAD, head.into_bytes());
    leak_into(&EM_REPORT, report.into_bytes());
}

fn em_write(b: &[u8]) {
    let mut off = 0;
    while off < b.len() {
        // SAFETY: a valid slice.
        let n = unsafe { libc::write(2, b[off..].as_ptr().cast(), b.len() - off) };
        if n <= 0 {
            return;
        }
        off += n as usize;
    }
}

fn em_slot(slot: &std::sync::atomic::AtomicPtr<Vec<u8>>) -> &'static [u8] {
    let p = slot.load(std::sync::atomic::Ordering::SeqCst);
    if p.is_null() {
        return &[];
    }
    // SAFETY: every stored pointer is a leaked, never-freed `Box<Vec<u8>>`.
    unsafe { (*p).as_slice() }
}

/// `n` in decimal into `buf`; the digits' slice.
fn em_digits(mut n: u32, buf: &mut [u8; 12]) -> &[u8] {
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            return &buf[i..];
        }
    }
}

/// ST-HARD-02 for `name` in the RAM folder (or the folder, `name` empty), with errno `e`.
fn em_hard_02(name: &[u8], e: i32) {
    let sheet = [
        &b"seed-backups.html"[..],
        b"seed-backups.html.tmp",
        b"creator-recovery.html",
        b"creator-recovery.html.tmp",
        b"seed-backup.html",
        b"seed-backup.html.tmp",
    ]
    .contains(&name);
    em_write(if sheet {
        b"warning: the seed sheet could not be wiped ("
    } else {
        b"warning: the plates file could not be wiped ("
    });
    let mut msg = [0u8; 128];
    // SAFETY: a 128-byte buffer, as std's own `error_string` uses.
    unsafe { libc::strerror_r(e, msg.as_mut_ptr().cast(), msg.len()) };
    let len = msg.iter().position(|&b| b == 0).unwrap_or(0);
    em_write(&msg[..len]);
    em_write(b" (os error ");
    let mut d = [0u8; 12];
    em_write(em_digits(e.unsigned_abs(), &mut d));
    em_write(b")): delete ");
    em_write(em_slot(&EM_DIR_PATH));
    if !name.is_empty() {
        em_write(b"/");
        em_write(name);
    }
    em_write(b" now\n");
}

fn em_errno() -> i32 {
    // SAFETY: the thread's errno.
    unsafe { *libc::__errno_location() }
}

/// Zero, fsync, unlink every regular file of the RAM folder, then remove it; ST-HARD-02 for
/// each failure. Raw syscalls and stack buffers only.
fn em_wipe() {
    static ZEROS: [u8; 4096] = [0; 4096];
    let dir = EM_DIR_FD.load(std::sync::atomic::Ordering::SeqCst);
    if dir < 0 {
        if dir != NO_EM_DIR {
            em_hard_02(b"", -dir);
        }
        return;
    }
    let mut failed = false;
    let mut skipped = false;
    let mut buf = [0u8; 4096];
    for _pass in 0..2 {
        // SAFETY: our descriptor.
        unsafe { libc::lseek(dir, 0, libc::SEEK_SET) };
        let mut seen = false;
        loop {
            // SAFETY: a valid buffer of its length.
            let n =
                unsafe { libc::syscall(libc::SYS_getdents64, dir, buf.as_mut_ptr(), buf.len()) };
            if n <= 0 {
                break;
            }
            let n = n as usize;
            let mut off = 0;
            while off + 19 < n {
                let reclen = u16::from_ne_bytes([buf[off + 16], buf[off + 17]]) as usize;
                if reclen == 0 {
                    break;
                }
                let name_start = off + 19;
                let name_end = buf[name_start..off + reclen]
                    .iter()
                    .position(|&b| b == 0)
                    .map_or(off + reclen, |i| name_start + i);
                let mut cname = [0u8; 256];
                let name_len = name_end - name_start;
                off += reclen;
                if name_len == 0 || name_len > 255 {
                    continue;
                }
                cname[..name_len].copy_from_slice(&buf[name_start..name_end]);
                let name = &cname[..name_len];
                if name == b"." || name == b".." {
                    continue;
                }
                seen = true;
                // SAFETY: a NUL-terminated name relative to our descriptor.
                let fd = unsafe {
                    libc::openat(
                        dir,
                        cname.as_ptr().cast(),
                        libc::O_WRONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
                    )
                };
                if fd < 0 {
                    let e = em_errno();
                    if e == libc::ENOENT {
                        continue;
                    }
                    if e == libc::ELOOP || e == libc::EISDIR || e == libc::ENXIO {
                        skipped = true;
                        continue;
                    }
                    failed = true;
                    em_hard_02(name, e);
                    continue;
                }
                // SAFETY: a zeroed stat is a valid out-buffer.
                let mut st: libc::stat = unsafe { std::mem::zeroed() };
                // SAFETY: our descriptor and a valid out-buffer.
                if unsafe { libc::fstat(fd, &mut st) } != 0
                    || st.st_mode & libc::S_IFMT != libc::S_IFREG
                {
                    // SAFETY: our descriptor.
                    unsafe { libc::close(fd) };
                    skipped = true;
                    continue;
                }
                let mut left = st.st_size.max(0) as u64;
                let mut pos: i64 = 0;
                let mut err = 0;
                while left > 0 {
                    let k = left.min(4096) as usize;
                    // SAFETY: a static buffer of at least `k` bytes.
                    let w = unsafe { libc::pwrite(fd, ZEROS.as_ptr().cast(), k, pos) };
                    if w <= 0 {
                        err = em_errno();
                        break;
                    }
                    left -= w as u64;
                    pos += w as i64;
                }
                // SAFETY: our descriptor.
                if err == 0 && unsafe { libc::fsync(fd) } != 0 {
                    err = em_errno();
                }
                // SAFETY: our descriptor.
                unsafe { libc::close(fd) };
                // SAFETY: a NUL-terminated name relative to our descriptor.
                if err == 0 && unsafe { libc::unlinkat(dir, cname.as_ptr().cast(), 0) } != 0 {
                    err = em_errno();
                    if err == libc::ENOENT {
                        err = 0;
                    }
                }
                if err != 0 {
                    failed = true;
                    em_hard_02(name, err);
                }
            }
        }
        if !seen {
            break;
        }
    }
    let parent = EM_PARENT_FD.load(std::sync::atomic::Ordering::SeqCst);
    let name = b"refugium-sitting\0";
    // SAFETY: a NUL-terminated name relative to our descriptor.
    if parent >= 0
        && unsafe { libc::unlinkat(parent, name.as_ptr().cast(), libc::AT_REMOVEDIR) } != 0
    {
        let e = em_errno();
        if e != libc::ENOENT && (skipped || !failed) {
            em_hard_02(b"", e);
        }
    }
}

fn emergency_body(head: &[u8], report: &[u8]) {
    crate::tui::restore_terminal_raw();
    crate::net::restore_echo_raw();
    em_write(head);
    em_wipe();
    em_write(report);
    // This stop has no grace: a report has E-SIT-62's sentence, a run without one says ST-END-20.
    if report.is_empty() && crate::sheet::reading() {
        em_write(ST_END_20.as_bytes());
        em_write(b"\n");
    }
    print_warnings();
}

/// Ruling 1's build row: the emergency stop's body (all but `_exit`) allocates nothing and
/// wipes the folder.
#[cfg(test)]
mod emergency_tests {
    #[test]
    fn emergency_directory_open_failure_is_reported_once() {
        const NAME: &str =
            "wipe::emergency_tests::emergency_directory_open_failure_is_reported_once";
        if let Some(path) = std::env::var_os("MS_TEST_EM_DIR") {
            if !path.is_empty() {
                super::emergency_dir(std::path::Path::new(&path));
            }
            super::emergency_stop();
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        for registered in [false, true] {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", NAME, "--nocapture", "--test-threads", "1"])
                .env(
                    "MS_TEST_EM_DIR",
                    if registered {
                        missing.as_path()
                    } else {
                        std::path::Path::new("")
                    },
                )
                .output()
                .unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            if registered {
                assert_eq!(out.status.code(), Some(32), "{err}");
                assert_eq!(
                    err.matches("warning: the plates file could not be wiped")
                        .count(),
                    1
                );
                assert!(
                    err.contains(&format!(
                        "(os error {})): delete {} now",
                        libc::ENOENT,
                        missing.display()
                    )),
                    "{err}"
                );
            } else {
                assert!(out.status.success() && err.is_empty(), "{err}");
            }
        }
    }

    /// The emergency stop says a pending print job of a seed page, after its report.
    #[test]
    fn ms_eos_emergency_says_pending_print_job() {
        const NAME: &str = "wipe::emergency_tests::ms_eos_emergency_says_pending_print_job";
        if std::env::var_os("MS_EM_PRINT_CHILD").is_some() {
            super::SESSION.store(true, std::sync::atomic::Ordering::SeqCst);
            super::leak_into(&super::EM_HEAD, b"HEAD\n".to_vec());
            super::print_pending(true);
            crate::valve::arm_reserve().expect("the reserve");
            let v: Vec<u8> = Vec::with_capacity(std::hint::black_box(isize::MAX as usize / 2));
            std::hint::black_box(v);
            std::process::exit(0);
        }
        let out = std::process::Command::new(std::env::current_exe().expect("exe"))
            .args(["--exact", NAME, "--nocapture", "--test-threads", "1"])
            .env("MS_EM_PRINT_CHILD", "1")
            .output()
            .expect("the child");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("Refugium page"), "{:?}: {err}", out.status);
    }

    /// The emergency stop says an untracked print job of a seed page, after its report.
    #[test]
    fn ms_eos_emergency_says_untracked_print_job() {
        const NAME: &str = "wipe::emergency_tests::ms_eos_emergency_says_untracked_print_job";
        if std::env::var_os("MS_EM_PRINT_CHILD").is_some() {
            super::SESSION.store(true, std::sync::atomic::Ordering::SeqCst);
            super::leak_into(&super::EM_HEAD, b"HEAD\n".to_vec());
            super::untracked_print();
            crate::valve::arm_reserve().expect("the reserve");
            let v: Vec<u8> = Vec::with_capacity(std::hint::black_box(isize::MAX as usize / 2));
            std::hint::black_box(v);
            std::process::exit(0);
        }
        let out = std::process::Command::new(std::env::current_exe().expect("exe"))
            .args(["--exact", NAME, "--nocapture", "--test-threads", "1"])
            .env("MS_EM_PRINT_CHILD", "1")
            .output()
            .expect("the child");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(super::UNTRACKED_PRINT),
            "{:?}: {err}",
            out.status
        );
    }

    /// E-SIT-94: the emergency stop waits for nothing: a run with no report names the photo.
    #[test]
    fn ms_emergency_stop_names_a_photo_still_read() {
        const NAME: &str = "wipe::emergency_tests::ms_emergency_stop_names_a_photo_still_read";
        if let Some(case) = std::env::var_os("MS_EM_PHOTO_CHILD") {
            super::leak_into(&super::EM_HEAD, b"HEAD\n".to_vec());
            if case == "session" {
                super::leak_into(&super::EM_REPORT, b"REPORT\n".to_vec());
            }
            if case != "none" {
                crate::sheet::hold_a_read();
            }
            super::emergency_stop();
            return;
        }
        let photo = format!("HEAD\n{}\n", super::ST_END_20);
        for (case, want) in [
            ("photo", photo.as_str()),
            ("session", "HEAD\nREPORT\n"),
            ("none", "HEAD\n"),
        ] {
            let out = std::process::Command::new(std::env::current_exe().expect("exe"))
                .args(["--exact", NAME, "--nocapture", "--test-threads", "1"])
                .env("MS_EM_PHOTO_CHILD", case)
                .output()
                .expect("the child");
            let err = String::from_utf8_lossy(&out.stderr);
            assert_eq!((out.status.code(), &*err), (Some(32), want), "{case}");
        }
    }

    /// An allocation larger than the reserve (its retry after the reserve is freed fails too) takes
    /// the emergency stop, never the allocator's abort: exit 32, the RAM folder gone.
    #[test]
    fn ms_eos_reserve_retry_fails_takes_emergency() {
        const NAME: &str = "wipe::emergency_tests::ms_eos_reserve_retry_fails_takes_emergency";
        if let Some(rt) = std::env::var_os("MS_EM_RETRY_CHILD") {
            let dir = std::path::PathBuf::from(rt).join("refugium-sitting");
            super::SESSION.store(true, std::sync::atomic::Ordering::SeqCst);
            super::register_dir(Some(dir));
            crate::valve::arm_reserve().expect("the reserve");
            // Larger than the reserve: the first try fails, the reserve is freed, the retry fails.
            let v: Vec<u8> = Vec::with_capacity(std::hint::black_box(isize::MAX as usize / 2));
            std::hint::black_box(v);
            std::process::exit(0);
        }
        let rt = std::path::PathBuf::from(format!("/dev/shm/ms-emr-{}", std::process::id()));
        let dir = rt.join("refugium-sitting");
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("seed-backups.html"), b"ms10 secret sheet bytes").expect("write");
        let out = std::process::Command::new(std::env::current_exe().expect("exe"))
            .args(["--exact", NAME, "--nocapture", "--test-threads", "1"])
            .env("MS_EM_RETRY_CHILD", &rt)
            .output()
            .expect("the child");
        let left = dir.exists();
        let _ = std::fs::remove_dir_all(&rt);
        use std::os::unix::process::ExitStatusExt;
        assert!(
            !left,
            "the RAM folder (seed sheet) was left: {:?}",
            out.status
        );
        assert_eq!(
            (out.status.code(), out.status.signal()),
            (Some(32), None),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn emergency_helpers_have_no_direct_blocking_locks() {
        let source = include_str!("wipe.rs");
        for name in [
            "emergency_body",
            "em_write",
            "em_wipe",
            "em_slot",
            "em_digits",
            "em_hard_02",
            "em_errno",
        ] {
            let prefix = format!("\nfn {name}(");
            let body = source
                .split_once(&prefix)
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0;
            let compact: String = body.split_whitespace().collect();
            for call in [
                ".lock(",
                ".read(",
                ".write(",
                ".wait(",
                "Mutex::lock(",
                "RwLock::read(",
                "RwLock::write(",
            ] {
                assert!(!compact.contains(call), "{name} calls {call}");
            }
        }
    }

    #[test]
    fn ms_eos_emergency_allocates_nothing() {
        let rt = std::path::PathBuf::from(format!("/dev/shm/ms-em-{}", std::process::id()));
        let dir = rt.join("refugium-sitting");
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("seed-backups.html"), b"ms10 secret sheet bytes").expect("write");
        std::fs::write(dir.join("plates"), vec![7u8; 9000]).expect("write");
        super::SESSION.store(true, std::sync::atomic::Ordering::SeqCst);
        super::register_dir(Some(dir.clone()));
        let head = super::em_slot(&super::EM_HEAD);
        let report = super::em_slot(&super::EM_REPORT);
        assert!(!head.is_empty() && !report.is_empty());
        let before = crate::valve::ALLOCS.with(std::cell::Cell::get);
        super::emergency_body(head, report);
        let after = crate::valve::ALLOCS.with(std::cell::Cell::get);
        let gone = !dir.exists();
        let _ = std::fs::remove_dir_all(&rt);
        assert_eq!(after - before, 0, "the emergency stop allocated");
        assert!(gone, "the RAM folder was left");
    }

    /// The emergency head on the stick (B4, B6): refreshed when strict mode is chosen (a run with no
    /// session), and after a session starts; each takes the strict `<next>`.
    #[test]
    fn ms_eos_strict_emergency_head_takes_the_stick_next() {
        crate::hardening::select_memory_mode_for_test(true);
        let head = String::from_utf8_lossy(super::em_slot(&super::EM_HEAD)).into_owned();
        assert!(
            head.ends_with(
                " Report this: the mr-sitting-stick's limit is too small for this run.\n"
            ),
            "{head}"
        );
        super::SESSION.store(true, std::sync::atomic::Ordering::SeqCst);
        super::refresh_emergency();
        let head = String::from_utf8_lossy(super::em_slot(&super::EM_HEAD)).into_owned();
        assert!(
            head.ends_with(
                " Report this: the mr-sitting-stick's limit is too small for this plan.\n"
            ),
            "{head}"
        );
        assert!(!head.contains("To go on"), "{head}");
    }
}

/// The emergency stop (see above). Returns only when there is nothing to stop for (a
/// best-effort run with no session): the caller then fails the allocation as before.
pub fn emergency_stop() {
    let head = em_slot(&EM_HEAD);
    let report = em_slot(&EM_REPORT);
    if head.is_empty()
        && report.is_empty()
        && EM_DIR_FD.load(std::sync::atomic::Ordering::SeqCst) == NO_EM_DIR
    {
        return;
    }
    if EM_ONCE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        loop {
            // SAFETY: no arguments.
            unsafe { libc::pause() };
        }
    }
    emergency_body(head, report);
    // SAFETY: ends the process at once; nothing else runs.
    unsafe { libc::_exit(i32::from(mr_cli::exit_codes::IO)) }
}

#[cfg(test)]
mod tests {
    /// Errata E105, R10: a failed wipe adds 32 to a check's code and
    /// replaces a stop's (130) or a signal's (128+N); a clean wipe keeps it.
    /// Final review M7: after the session took the folder and its wipe
    /// failed, the signal fallback exits 32, not 128+N; a clean wipe, or
    /// none, keeps the signal's code.
    #[test]
    fn e105_sitting_fallback_after_failed_ram_wipe() {
        use super::fallback_code;
        assert_eq!(fallback_code(143, true), 32);
        assert_eq!(fallback_code(130, true), 32);
        assert_eq!(fallback_code(143, false), 143);
        assert_eq!(fallback_code(32, true), 32);
    }

    #[test]
    fn e105_sitting_wiped_code() {
        use super::wiped_code;
        assert_eq!(wiped_code(0, false), 0);
        assert_eq!(wiped_code(130, false), 130);
        assert_eq!(wiped_code(0, true), 32);
        assert_eq!(wiped_code(2, true), 34);
        assert_eq!(wiped_code(130, true), 32);
        assert_eq!(wiped_code(143, true), 32);
    }

    /// Errata E105, decision 9: a stop read as the end of input is 2; one
    /// the holder typed is 130 (per thread, cleared at a session's start);
    /// after signal N, 128+N (R10). The rule is checked on its inputs, since
    /// other tests here raise signals in this process (review M4: never
    /// vacuous); the typed note is checked on a thread of its own.
    #[test]
    fn e105_sitting_stop_code_typed() {
        use super::stop_code_of;
        assert_eq!(stop_code_of(false, 0, false), 2);
        assert_eq!(stop_code_of(false, 0, true), 130);
        assert_eq!(stop_code_of(true, libc::SIGTERM, false), 143);
        assert_eq!(stop_code_of(true, libc::SIGINT, true), 130);
        assert_eq!(stop_code_of(true, libc::SIGHUP, true), 129);
        // A stop with no signal recorded (a typed Ctrl-Q) is not a signal.
        assert_eq!(stop_code_of(true, 0, true), 130);
        assert_eq!(stop_code_of(true, 0, false), 2);
        // A signal recorded without a stop requested is not this read's.
        assert_eq!(stop_code_of(false, libc::SIGTERM, false), 2);
        let typed = std::thread::spawn(|| {
            let read = || super::TYPED.with(std::cell::Cell::get);
            let before = read();
            assert_eq!(super::typed_stop::<()>(), None);
            let after = read();
            super::reset_typed_stop();
            (before, after, read())
        })
        .join()
        .expect("the typed-stop thread");
        assert_eq!(typed, (false, true, false));
    }

    use super::wipe;
    use std::path::PathBuf;

    /// ST-HARD-02 (§3.5): a removal that fails prints the text naming the
    /// path, the file's bytes are zero, and the exit code is the stop's.
    #[test]
    fn ms_hard_wipe_failure_text() {
        let dir = PathBuf::from(format!(
            "/dev/shm/mr-sitting-unit-{}-wipe",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("make the folder");
        let file = dir.join("plates");
        std::fs::write(&file, b"secret bytes").expect("write");
        let mut said: Vec<String> = Vec::new();
        let code = wipe(
            &dir,
            &|_| Err(std::io::Error::from_raw_os_error(libc::EPERM)),
            1,
            &mut |t| said.push(t.to_owned()),
        );
        let bytes = std::fs::read(&file).expect("read back");
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir(&dir);
        let err = std::io::Error::from_raw_os_error(libc::EPERM);
        assert_eq!(
            said,
            [format!(
                "warning: the plates file could not be wiped ({err}): delete {} now",
                file.display()
            )]
        );
        assert_eq!(code, 33, "a failed wipe adds 32 (R10)");
        assert_eq!(bytes, vec![0u8; 12], "overwritten before the removal");
    }

    /// ST-HARD-02 (§3.5): a folder already gone (the signal's wipe got there
    /// first) is wiped: no text.
    #[test]
    fn ms_hard_wipe_gone_is_wiped() {
        let dir = shm("gone");
        std::fs::remove_dir(&dir).expect("remove the folder");
        let mut said: Vec<String> = Vec::new();
        let code = wipe(&dir, &super::remove_any, 1, &mut |t| {
            said.push(t.to_owned())
        });
        assert_eq!(said, Vec::<String>::new());
        assert_eq!(code, 1);
    }

    /// ST-HARD-02 (§3.5): every removal lost to the other wipe (the path is
    /// gone when this one tries) prints no text.
    #[test]
    fn ms_hard_wipe_lost_race_is_wiped() {
        let dir = shm("lost");
        std::fs::write(dir.join("plates"), b"secret bytes").expect("write");
        let mut said: Vec<String> = Vec::new();
        let code = wipe(
            &dir,
            &|p| {
                super::remove_any(p)?;
                Err(std::io::Error::from_raw_os_error(libc::ENOENT))
            },
            1,
            &mut |t| said.push(t.to_owned()),
        );
        let gone = std::fs::symlink_metadata(&dir).is_err();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(said, Vec::<String>::new());
        assert!(gone, "the folder is gone");
        assert_eq!(code, 1);
    }

    /// ST-HARD-02 (§3.5): a sibling gone mid-walk hides no real failure: the
    /// file that stays is named, with its error.
    #[test]
    fn ms_hard_wipe_gone_keeps_real_failure() {
        let dir = shm("keep");
        std::fs::write(dir.join("a"), b"secret bytes").expect("write");
        std::fs::write(dir.join("b"), b"secret bytes").expect("write");
        let mut said: Vec<String> = Vec::new();
        let code = wipe(
            &dir,
            &|p| match p.file_name().and_then(|n| n.to_str()) {
                Some("a") => {
                    super::remove_any(p)?;
                    Err(std::io::Error::from_raw_os_error(libc::ENOENT))
                }
                Some("b") => Err(std::io::Error::from_raw_os_error(libc::EPERM)),
                _ => super::remove_any(p),
            },
            1,
            &mut |t| said.push(t.to_owned()),
        );
        let b = dir.join("b");
        let bytes = std::fs::read(&b).expect("b stays");
        let _ = std::fs::remove_dir_all(&dir);
        let err = std::io::Error::from_raw_os_error(libc::EPERM);
        assert_eq!(
            said,
            [format!(
                "warning: the plates file could not be wiped ({err}): delete {} now",
                b.display()
            )]
        );
        assert_eq!(bytes, vec![0u8; 12], "b overwritten before the removal");
        assert_eq!(code, 33, "a failed wipe adds 32 (R10)");
    }

    /// ST-HARD-02 (§3.5; secret defect w1-wipe-names-only-first-undeletable): after a
    /// failed wipe every surviving file is named, one text per file, and each stays zeroed.
    #[test]
    fn ms_hard_wipe_names_every_failed_file() {
        let dir = shm("every");
        for n in ["a", "b"] {
            std::fs::write(dir.join(n), b"secret bytes").expect("write");
        }
        let mut said: Vec<String> = Vec::new();
        let code = wipe(
            &dir,
            &|_| Err(std::io::Error::from_raw_os_error(libc::EPERM)),
            1,
            &mut |t| said.push(t.to_owned()),
        );
        let bytes: Vec<Vec<u8>> = ["a", "b"]
            .iter()
            .map(|n| std::fs::read(dir.join(n)).expect("stays"))
            .collect();
        let _ = std::fs::remove_dir_all(&dir);
        let err = std::io::Error::from_raw_os_error(libc::EPERM);
        let mut want: Vec<String> = ["a", "b"]
            .iter()
            .map(|n| {
                format!(
                    "warning: the plates file could not be wiped ({err}): delete {} now",
                    dir.join(n).display()
                )
            })
            .collect();
        want.sort();
        said.sort();
        assert_eq!(
            said, want,
            "one text per surviving file, the folder not named"
        );
        assert_eq!(bytes, vec![vec![0u8; 12]; 2], "both overwritten");
        assert_eq!(code, 33, "a failed wipe adds 32 (R10)");
    }

    /// ST-HARD-02 (§3.5): a file gone first does not use up the one text: a
    /// folder that then fails to go is named.
    #[test]
    fn ms_hard_wipe_gone_then_folder_fails() {
        let dir = shm("then");
        std::fs::write(dir.join("plates"), b"secret bytes").expect("write");
        let mut said: Vec<String> = Vec::new();
        let code = wipe(
            &dir,
            &|p| {
                if std::fs::symlink_metadata(p)?.is_dir() {
                    return Err(std::io::Error::from_raw_os_error(libc::EBUSY));
                }
                super::remove_any(p)?;
                Err(std::io::Error::from_raw_os_error(libc::ENOENT))
            },
            1,
            &mut |t| said.push(t.to_owned()),
        );
        let _ = std::fs::remove_dir_all(&dir);
        let err = std::io::Error::from_raw_os_error(libc::EBUSY);
        assert_eq!(
            said,
            [format!(
                "warning: the plates file could not be wiped ({err}): delete {} now",
                dir.display()
            )]
        );
        assert_eq!(code, 33, "a failed wipe adds 32 (R10)");
    }

    #[test]
    fn ms_hard_wipe_entry_error_names_folder_even_after_file_failure() {
        let dir = PathBuf::from(format!("wipe-entry-error-{}", std::process::id()));
        std::fs::create_dir(&dir).expect("private test directory");
        let file = dir.join("plate");
        std::fs::write(&file, b"fixture").expect("test file");
        let mut said = Vec::new();
        let failed = super::wipe_listing(
            &dir,
            &|_| Err(std::io::Error::from_raw_os_error(libc::EPERM)),
            &mut |t| said.push(t.to_owned()),
            |p| {
                Ok(std::fs::read_dir(p)?.chain(std::iter::once(Err(
                    std::io::Error::from_raw_os_error(libc::EIO),
                ))))
            },
        );
        std::fs::remove_file(&file).expect("clean fixture");
        std::fs::remove_dir(&dir).expect("clean folder");
        assert!(failed);
        assert_eq!(said.len(), 2);
        assert!(said[0].contains(file.to_str().expect("utf8")));
        assert!(said[1].contains(dir.to_str().expect("utf8")));
        assert!(!said[1].contains(file.to_str().expect("utf8")));
    }

    /// w1-wipe-unreported-nonfile-survivor (architect-secmn-stops-mr-1206): an entry that
    /// is not a regular file (here a FIFO) is never zeroed or removed; once a file was
    /// named, the folder that stays because of it is still named (ST-HARD-02, §3.5).
    #[test]
    fn ms_hard_wipe_names_folder_with_nonfile_survivor() {
        let dir = shm("nonfile");
        std::fs::write(dir.join("plates"), b"secret bytes").expect("write");
        let c = std::ffi::CString::new(dir.join("pipe").to_str().expect("utf8")).expect("nul");
        // SAFETY: a NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let mut said: Vec<String> = Vec::new();
        let code = wipe(
            &dir,
            &|p| {
                if std::fs::symlink_metadata(p)?.is_dir() {
                    return super::remove_any(p);
                }
                Err(std::io::Error::from_raw_os_error(libc::EPERM))
            },
            1,
            &mut |t| said.push(t.to_owned()),
        );
        let _ = std::fs::remove_dir_all(&dir);
        let eperm = std::io::Error::from_raw_os_error(libc::EPERM);
        let notempty = std::io::Error::from_raw_os_error(libc::ENOTEMPTY);
        assert_eq!(
            said,
            [
                format!(
                    "warning: the plates file could not be wiped ({eperm}): delete {} now",
                    dir.join("plates").display()
                ),
                format!(
                    "warning: the plates file could not be wiped ({notempty}): delete {} now",
                    dir.display()
                ),
            ],
            "the file, then the folder a non-file keeps"
        );
        assert_eq!(code, 33, "a failed wipe adds 32 (R10)");
    }

    /// A fresh folder under /dev/shm for one unit test.
    fn shm(tag: &str) -> PathBuf {
        let d = PathBuf::from(format!(
            "/dev/shm/mr-sitting-unit-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("make the folder");
        d
    }

    /// FOLLOWUPS w1-fold-m4-wipe-fifo-hang: `zero` on a FIFO (no reader)
    /// returns an error at once; it never blocks the wipe.
    #[test]
    fn ms_hard_zero_fifo_no_hang() {
        let dir = shm("fifo");
        let fifo = dir.join("plates");
        let c = std::ffi::CString::new(fifo.to_str().expect("utf8")).expect("nul");
        // SAFETY: a NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let (tx, rx) = std::sync::mpsc::channel();
        let p = fifo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(super::zero(&p).is_err());
        });
        let r = rx.recv_timeout(std::time::Duration::from_secs(5));
        let _ = std::fs::remove_file(&fifo);
        let _ = std::fs::remove_dir(&dir);
        assert_eq!(r, Ok(true), "zero on a FIFO fails at once, never blocks");
    }

    /// FOLLOWUPS w1-fold-m3-wipe-nofollow-unpinned: `zero` on a link is
    /// refused and the link's target keeps its bytes.
    #[test]
    fn ms_hard_zero_link_refused() {
        let dir = shm("zlink");
        let target = dir.join("precious");
        std::fs::write(&target, b"keep me").expect("write");
        let link = dir.join("plates");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        let r = super::zero(&link);
        let kept = std::fs::read(&target).expect("read back");
        let _ = std::fs::remove_file(&link);
        let _ = std::fs::remove_file(&target);
        let _ = std::fs::remove_dir(&dir);
        assert!(r.is_err(), "a link is refused, never written through");
        assert_eq!(kept, b"keep me");
    }

    /// FOLLOWUPS w1-s2-m3-lock-take-nofollow-row: `Lock::take` with a link at
    /// the lock path is `Err(LockError::Io)` and the link's target is not made.
    #[test]
    fn ms_hard_lock_take_link_refused() {
        let dir = shm("tlink");
        let target = dir.join("made-through-the-link");
        std::os::unix::fs::symlink(&target, dir.join("refugium-sitting.lock")).expect("symlink");
        let r = super::Lock::take(&dir);
        let made = std::fs::symlink_metadata(&target).is_ok();
        let _ = std::fs::remove_file(dir.join("refugium-sitting.lock"));
        let _ = std::fs::remove_dir(&dir);
        assert!(matches!(r, Err(super::LockError::Io(_))), "refused");
        assert!(!made, "nothing is made through the link");
    }

    /// §3.5 (secmn R12, architect 2026-11-24): dropping the lock releases the
    /// `flock` and never unlinks the lock file, so a later take works on the
    /// same file.
    #[test]
    fn ms_hard_lock_file_kept() {
        let dir = shm("keep");
        let path = dir.join("refugium-sitting.lock");
        let l = super::Lock::take(&dir).expect("take");
        drop(l);
        let kept = path.is_file();
        let again = super::Lock::take(&dir).is_ok();
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
        assert!(kept, "the lock file stays after the drop");
        assert!(again, "the flock was released");
    }

    /// E-SIT-46: a link at `plates.tmp` in the RAM folder is unlinked, never
    /// written through; the result names it (ST-LINK-01).
    #[test]
    fn ms_ram_put_tmp_link() {
        let rt = shm("put");
        let victim = rt.join("victim");
        std::fs::write(&victim, b"keep me").expect("write");
        let ram = super::Ram::create(&rt).expect("the RAM folder");
        std::os::unix::fs::symlink(&victim, ram.dir().join("plates.tmp")).expect("symlink");
        let r = ram.put("plates", b"payload");
        let kept = std::fs::read(&victim).expect("read");
        let said = format!("{r:?}");
        let _ = ram.wipe(0, &mut |_| {});
        let _ = std::fs::remove_dir_all(&rt);
        assert_eq!(kept, b"keep me", "the linked file is untouched");
        assert!(said.contains("plates.tmp was a link to "), "{said}");
    }

    /// E-SIT-46: a link at `plates` is unlinked by the one-file wipe, never
    /// followed: its target is not zeroed.
    #[test]
    fn ms_ram_wipe_one_link() {
        let rt = shm("one");
        let victim = rt.join("victim");
        std::fs::write(&victim, b"keep me").expect("write");
        let ram = super::Ram::create(&rt).expect("the RAM folder");
        let plates = ram.dir().join("plates");
        std::os::unix::fs::symlink(&victim, &plates).expect("symlink");
        let mut said: Vec<String> = Vec::new();
        let r = ram.wipe_one("plates", &mut |t| said.push(t.to_owned()));
        let kept = std::fs::read(&victim).expect("read");
        let gone = std::fs::symlink_metadata(&plates).is_err();
        let named = format!("{r:?}");
        let _ = ram.wipe(0, &mut |_| {});
        let _ = std::fs::remove_dir_all(&rt);
        assert_eq!(kept, b"keep me", "the linked file is not zeroed");
        assert!(gone, "the link is gone");
        assert!(said.is_empty(), "{said:?}");
        assert!(named.contains("plates was a link to "), "{named}");
    }

    /// mr#272 S-2 (`mr272-s2-sheet-wipe-names-plates`): a failed wipe of the seed series' sheet
    /// names the sheet, not "the plates file"; the plates file's text is as before.
    #[test]
    fn ms_hard_wipe_failure_names_the_seed_sheet() {
        use std::os::unix::fs::PermissionsExt;
        let rt = shm("sheet-name");
        let ram = super::Ram::create(&rt).expect("the RAM folder");
        let mut said: Vec<String> = Vec::new();
        for name in ["seed-backups.html", "plates"] {
            ram.put(name, b"secret bytes").expect("put");
            let p = ram.dir().join(name);
            // A read-only file: the zeroing cannot open it for writing.
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o400)).expect("chmod");
            let left = ram.wipe_one(name, &mut |t| said.push(t.to_owned()));
            assert!(left.is_none());
            assert!(
                p.is_file(),
                "{name}: the wipe removed a read-only file (running as root?)"
            );
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).expect("chmod");
        }
        let _ = ram.wipe(0, &mut |_| {});
        let _ = std::fs::remove_dir_all(&rt);
        assert_eq!(said.len(), 2, "{said:?}");
        let sheet = rt.join("refugium-sitting/seed-backups.html");
        assert!(
            said[0].starts_with("warning: the seed sheet could not be wiped (")
                && said[0].ends_with(&format!("): delete {} now", sheet.display())),
            "{}",
            said[0]
        );
        assert!(
            said[1].starts_with("warning: the plates file could not be wiped ("),
            "{}",
            said[1]
        );
    }

    /// mr#273 review s1 N1 (`mr273-sheet-tmp-not-in-series-wipe`): a failed wipe of the sheet's
    /// `.tmp` names the seed sheet too, not "the plates file".
    #[test]
    fn ms_hard_wipe_failure_names_the_sheet_tmp() {
        use std::os::unix::fs::PermissionsExt;
        let rt = shm("sheet-tmp-name");
        let ram = super::Ram::create(&rt).expect("the RAM folder");
        let name = "seed-backups.html.tmp";
        let p = ram.dir().join(name);
        std::fs::write(&p, b"secret bytes").expect("write");
        // A read-only file: the zeroing cannot open it for writing.
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o400)).expect("chmod");
        let mut said: Vec<String> = Vec::new();
        let left = ram.wipe_one(name, &mut |t| said.push(t.to_owned()));
        let kept = p.is_file();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).expect("chmod");
        let _ = ram.wipe(0, &mut |_| {});
        let _ = std::fs::remove_dir_all(&rt);
        assert!(left.is_none());
        assert!(kept, "the wipe removed a read-only file (running as root?)");
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("warning: the seed sheet could not be wiped ("),
            "{}",
            said[0]
        );
    }

    /// mr#273 review r2 N1 (`mr273r-n1-hard02-prefix-match`): only the seed sheet and its `.tmp`
    /// are named as the seed sheet; a name that merely starts with the sheet's name is the plates file.
    #[test]
    fn ms_hard_wipe_names_only_the_sheet_names() {
        use std::os::unix::fs::PermissionsExt;
        let rt = shm("sheet-prefix-name");
        let ram = super::Ram::create(&rt).expect("the RAM folder");
        let name = "seed-backups.html.bak";
        let p = ram.dir().join(name);
        std::fs::write(&p, b"secret bytes").expect("write");
        // A read-only file: the zeroing cannot open it for writing.
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o400)).expect("chmod");
        let mut said: Vec<String> = Vec::new();
        let left = ram.wipe_one(name, &mut |t| said.push(t.to_owned()));
        let kept = p.is_file();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).expect("chmod");
        let _ = ram.wipe(0, &mut |_| {});
        let _ = std::fs::remove_dir_all(&rt);
        assert!(left.is_none());
        assert!(kept, "the wipe removed a read-only file (running as root?)");
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("warning: the plates file could not be wiped ("),
            "{}",
            said[0]
        );
    }

    /// mr#272 S-2 (`mr272-s2-atomic-tmp-unzeroed`): when a write fails after its `.tmp` was
    /// made, the `.tmp` is zeroed before it is unlinked. The plant: a hard link to the `.tmp`
    /// made through the seam right after its creation keeps the file's bytes alive after the
    /// unlink; they must read as zeros. The failure is the rename (a folder at the target),
    /// which comes after the whole payload was written.
    #[test]
    fn ms_hard_atomic_tmp_zeroed_on_error() {
        let dir = shm("atomic-zero");
        let target = dir.join("sheet");
        std::fs::create_dir(&target).expect("a folder at the target");
        std::fs::write(target.join("keep"), b"x").expect("a file in it, so the rename fails");
        let plant = dir.join("plant");
        let r = super::write_atomic_seam(&target, b"plaintext sheet", &|tmp| {
            std::fs::hard_link(tmp, &plant).expect("plant a hard link");
        });
        let kept = std::fs::read(&plant).expect("the planted link");
        let tmp_left = std::fs::symlink_metadata(dir.join("sheet.tmp")).is_ok();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(r.is_err(), "the rename onto a folder fails");
        assert!(!tmp_left, "the .tmp is removed");
        assert_eq!(
            kept,
            vec![0u8; b"plaintext sheet".len()],
            "the .tmp bytes were not zeroed"
        );
    }

    /// E-SIT-45: a folder of another user at `refugium-sitting` makes the
    /// runtime folder unusable (ST-RAM-01); one of this user's does not.
    #[test]
    fn ms_runtime_foreign_folder() {
        let rt = shm("foreign");
        std::fs::create_dir(rt.join("refugium-sitting")).expect("mkdir");
        // SAFETY: `geteuid` has no preconditions.
        let me = unsafe { libc::geteuid() };
        let other = super::foreign_folder(&rt, me.wrapping_add(1));
        let own = super::foreign_folder(&rt, me);
        let _ = std::fs::remove_dir_all(&rt);
        assert!(other, "another user's folder");
        assert!(!own, "this user's folder");
    }

    /// E-SIT-45: the wipe of a path that has become a link (swapped in after
    /// the check) neither lists, zeroes nor removes anything in the target.
    #[test]
    fn ms_wipe_dir_swapped_for_link() {
        let rt = shm("swap");
        let decoy = rt.join("decoy");
        std::fs::create_dir(&decoy).expect("mkdir");
        std::fs::write(decoy.join("precious"), b"keep me").expect("write");
        let dir = rt.join("refugium-sitting");
        std::os::unix::fs::symlink(&decoy, &dir).expect("symlink");
        let mut said: Vec<String> = Vec::new();
        wipe(&dir, &super::remove_any, 0, &mut |t| {
            said.push(t.to_owned())
        });
        let kept = std::fs::read(decoy.join("precious"));
        let gone = std::fs::symlink_metadata(&dir).is_err();
        let _ = std::fs::remove_dir_all(&rt);
        assert_eq!(
            kept.ok().as_deref(),
            Some(&b"keep me"[..]),
            "target untouched"
        );
        assert!(gone, "the link is removed");
        assert!(said.is_empty(), "{said:?}");
    }

    /// E-SIT-45: `runtime_dir_as` refuses a runtime folder that holds a folder
    /// of another user at `refugium-sitting`, and takes it when the folder is
    /// this user's.
    #[test]
    fn ms_runtime_dir_foreign_folder_refused() {
        let rt = shm("rtdir");
        std::fs::create_dir(rt.join("refugium-sitting")).expect("mkdir");
        // SAFETY: `geteuid` has no preconditions.
        let me = unsafe { libc::geteuid() };
        let other = super::runtime_dir_as(rt.clone(), me.wrapping_add(1));
        let own = super::runtime_dir_as(rt.clone(), me);
        let _ = std::fs::remove_dir_all(&rt);
        assert_eq!(other, None, "another user's folder: no runtime folder");
        assert_eq!(own, Some(rt), "this user's folder: the runtime folder");
    }

    /// mr#310 review s1 M1: a failed wipe of the seed backup page (walk-qr3 W5) and of its `.tmp`
    /// names the seed sheet, not "the plates file".
    #[test]
    fn ms_hard_wipe_names_the_seed_backup_page_and_its_tmp() {
        use std::os::unix::fs::PermissionsExt;
        for name in ["seed-backup.html", "seed-backup.html.tmp"] {
            let rt = shm(&format!("seed-page-name-{}", name.len()));
            let ram = super::Ram::create(&rt).expect("the RAM folder");
            let p = ram.dir().join(name);
            std::fs::write(&p, b"secret bytes").expect("write");
            // A read-only file: the zeroing cannot open it for writing.
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o400)).expect("chmod");
            let mut said: Vec<String> = Vec::new();
            let left = ram.wipe_one(name, &mut |t| said.push(t.to_owned()));
            let kept = p.is_file();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).expect("chmod");
            let _ = ram.wipe(0, &mut |_| {});
            let _ = std::fs::remove_dir_all(&rt);
            assert!(left.is_none());
            assert!(kept, "the wipe removed a read-only file (running as root?)");
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(
                said[0].starts_with("warning: the seed sheet could not be wiped ("),
                "{name}: {}",
                said[0]
            );
        }
    }
}

#[cfg(test)]
mod w1b_signals_tests {
    #[test]
    fn signal_notification_preserves_errno() {
        assert_eq!(super::PIPE_W.load(std::sync::atomic::Ordering::Relaxed), -1);
        // SAFETY: the test writes only this thread's errno. The closed pipe sets EBADF.
        unsafe { *libc::__errno_location() = libc::EINTR };
        super::on_signal(libc::SIGTERM);
        assert_eq!(super::em_errno(), libc::EINTR);
    }

    #[test]
    fn failed_signal_watcher_warns_the_holder() {
        if std::env::var_os("MS_TEST_WATCHER_FAILURE").is_some() {
            super::install_signals_with(&|_| Err(std::io::Error::other("no thread")));
            return;
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "wipe::w1b_signals_tests::failed_signal_watcher_warns_the_holder",
                "--nocapture",
            ])
            .env("MS_TEST_WATCHER_FAILURE", "1")
            .output()
            .unwrap();
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("signal watcher"));
    }

    /// The handler `sig` has now.
    fn handler(sig: libc::c_int) -> usize {
        // SAFETY: a query only (null new action).
        unsafe {
            let mut old: libc::sigaction = std::mem::zeroed();
            libc::sigaction(sig, std::ptr::null(), &mut old);
            old.sa_sigaction
        }
    }

    #[test]
    fn ms_w1b_signals_spawn_fails() {
        // A watcher that cannot start: SIGINT, SIGTERM and SIGHUP keep
        // their default action (nextest runs each test in its own process).
        super::install_signals_with(&|_| Err(std::io::Error::other("no thread")));
        for sig in super::stop_signals() {
            assert_eq!(handler(sig), libc::SIG_DFL, "signal {sig}");
        }
        // A watcher that starts: the handlers are set.
        super::install_signals_with(&|f| {
            std::thread::Builder::new()
                .stack_size(super::SIGNALS_STACK)
                .spawn(f)
                .map(drop)
        });
        for sig in super::stop_signals() {
            assert_ne!(handler(sig), libc::SIG_DFL, "signal {sig}");
        }
    }
}

#[cfg(test)]
mod signal_stop_tests {
    use super::ST_END_19;
    use std::time::Duration;

    /// `ms_sig_stop_under_lock_limit_no_abort`: a stop begun with no lockable memory to spare
    /// does not abort. One forked child per limit: future mappings locked, the limit set, the
    /// stop's grace started. Then, with memory to spare, the grace runs its time and ends.
    #[test]
    fn ms_sig_stop_under_lock_limit_no_abort() {
        let mut aborted = Vec::new();
        for kib in (4..=256u64).step_by(4) {
            // SAFETY: the child only locks, lowers its limit, starts the grace and `_exit`s.
            let pid = unsafe { libc::fork() };
            assert!(pid >= 0, "fork");
            if pid == 0 {
                let limit = libc::rlimit {
                    rlim_cur: kib << 10,
                    rlim_max: kib << 10,
                };
                // SAFETY: plain calls on this child's own memory and limits.
                unsafe {
                    if libc::mlockall(libc::MCL_FUTURE) != 0
                        || libc::setrlimit(libc::RLIMIT_MEMLOCK, &limit) != 0
                    {
                        libc::_exit(3);
                    }
                }
                super::stop_deadline();
                std::thread::sleep(Duration::from_millis(50));
                // SAFETY: as above.
                unsafe { libc::_exit(0) };
            }
            let mut status = 0;
            // SAFETY: a child of this process and a valid out-int.
            assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
            if libc::WIFSIGNALED(status) {
                aborted.push((kib, libc::WTERMSIG(status)));
            } else {
                assert_eq!(libc::WEXITSTATUS(status), 0, "the child could not set up");
            }
        }
        assert!(aborted.is_empty(), "(KiB, signal): {aborted:?}");
        super::stop_deadline();
        std::thread::sleep(super::STOP_GRACE - Duration::from_secs(1));
        assert!(!super::grace_over(), "no grace was given");
        std::thread::sleep(Duration::from_secs(2));
        assert!(super::grace_over(), "the grace never ended");
    }

    /// SPEC_mr_sitting.md:195-196, SPEC_w1t:496: a SIGTERM wakes a blocked
    /// line read with `None` (the session's own stop), and a second SIGTERM
    /// changes nothing. It does not call `finished()`.
    #[test]
    fn ms_sig_term_ends_line_read() {
        let mut fds = [0i32; 2];
        // SAFETY: a valid two-int out-buffer.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let r = fds[0];
        super::install_signals();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::net::read_line_z(r).is_none());
        });
        std::thread::sleep(Duration::from_millis(100));
        // SAFETY: signals to this process, whose handlers are installed.
        unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
        std::thread::sleep(Duration::from_millis(50));
        // SAFETY: as above.
        unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)),
            Ok(true),
            "read still blocked 2 s after SIGTERM"
        );
        // SAFETY: the write end is ours and unused.
        unsafe { libc::close(fds[1]) };
    }

    /// The worker that never returns: the inner test raises SIGTERM and
    /// sleeps; the watcher falls back after the grace.
    #[test]
    #[ignore = "run by ms_sig_term_stuck_worker_falls_back"]
    fn ms_sig_term_stuck_worker_inner() {
        match std::env::var("MR_FB_CASE").as_deref() {
            Ok("hb_notrun") => {
                super::register_hand_back(std::path::PathBuf::from("/x/hand-back.txt"));
                super::register_check(super::Check::NotRun);
            }
            Ok("hb_failed") => {
                super::register_hand_back(std::path::PathBuf::from("/x/hand-back.txt"));
                super::register_check(super::Check::Failed);
            }
            Ok("hb_passed") => {
                super::register_hand_back(std::path::PathBuf::from("/x/hand-back.txt"));
                super::register_check(super::Check::Passed);
            }
            Ok("hb_device") => {
                super::register_hand_back(std::path::PathBuf::from("/x/hand-back.txt"));
                super::register_check(super::Check::Passed);
                super::register_device(true);
            }
            Ok("hb_notrun_device") => {
                super::register_hand_back(std::path::PathBuf::from("/x/hand-back.txt"));
                super::register_check(super::Check::NotRun);
                super::register_device(true);
            }
            Ok("hb_failed_device") => {
                super::register_hand_back(std::path::PathBuf::from("/x/hand-back.txt"));
                super::register_check(super::Check::Failed);
                super::register_device(true);
            }
            Ok("r2_c") => super::register_r2(Some(super::Stage::C)),
            Ok("printed") => super::mark_end_printed(),
            Ok("bare") => {
                super::register_hand_back(std::path::PathBuf::from("/x/hand-back.txt"));
                super::register_check(super::Check::NotRun);
            }
            Ok("hb_notrun_plates") => {
                super::register_hand_back(std::path::PathBuf::from("/x/hand-back.txt"));
                super::register_check(super::Check::NotRun);
                super::register_plates();
            }
            Ok("settle_live") => {
                // A closing-check run that never ends, and a worker that takes
                // its stop: `settle` must leave the end to the watcher.
                std::mem::forget(super::RunGuard::start());
                std::thread::spawn(|| {
                    while !super::stop_requested() {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    let clear = super::settle();
                    eprintln!("WORKER RETURNED clear={clear}");
                    super::finished();
                    eprintln!("MAIN FINISHED");
                });
            }
            Ok("stopping_live") => {
                // A run marked stopping (E-OS-1.3) with ST-HARD-07 kept, a live run, then SIGTERM.
                crate::valve::mark_stopping_for_test(libc::ENOMEM);
                super::keep_text("ST-HARD-07 TEXT");
                std::mem::forget(super::RunGuard::start());
            }
            Ok("ram_failed") | Ok("ram_failed_plates") => {
                if std::env::var("MR_FB_CASE").as_deref() == Ok("ram_failed_plates") {
                    super::register_plates();
                }
                // The session's own wipe failed; its texts wait for the finals (not shown).
                let rt = std::path::PathBuf::from(format!(
                    "/dev/shm/mr-sitting-unit-{}-fbram",
                    std::process::id()
                ));
                std::fs::create_dir_all(&rt).expect("the runtime folder");
                let ram = super::Ram::create(&rt).expect("the RAM folder");
                std::fs::create_dir(ram.dir().join("stuck")).expect("a subfolder");
                let mut held: Vec<String> = Vec::new();
                let _ = ram.wipe(2, &mut |t| held.push(t.to_owned()));
                std::mem::forget(held);
            }
            _ => {}
        }
        if std::env::var("MR_FB_CASE").as_deref() == Ok("bare") {
            super::install_signals_bare();
        } else {
            super::install_signals();
        }
        // SAFETY: a signal to this process, whose handlers are installed.
        unsafe { libc::kill(libc::getpid(), libc::SIGTERM) };
        std::thread::sleep(Duration::from_secs(60));
    }

    /// The last two stderr lines of [`fallback_lines`]: the end text, then
    /// ST-END-19 (architect-mr-memlock-a1-build-stop-1208 Q1).
    fn fallback_tail(case: &str) -> Vec<String> {
        let lines = fallback_lines(case);
        lines[lines.len().saturating_sub(2)..].to_vec()
    }

    /// SPEC_mr_sitting.md:195-196: a worker that does not finish within the
    /// grace is ended by the watcher's fallback; every stderr line of the
    /// re-executed inner test for `case`, after the 5 s grace.
    fn fallback_lines(case: &str) -> Vec<String> {
        let exe = std::env::current_exe().expect("exe");
        let child = std::process::Command::new(exe)
            .env("MR_FB_CASE", case)
            .args([
                "--exact",
                "wipe::signal_stop_tests::ms_sig_term_stuck_worker_inner",
                "--ignored",
                "--nocapture",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("run the inner test");
        // No clock read: a thread waits for the child and `recv_timeout`
        // bounds both sides, so a slow host cannot shorten the lower bound.
        let pid = child.id();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        let early = rx.recv_timeout(Duration::from_millis(3500));
        assert!(early.is_err(), "fallback before the grace (under 3.5 s)");
        let Ok(out) = rx.recv_timeout(Duration::from_secs(12)) else {
            // SAFETY: SIGKILL to the child this test started.
            unsafe { libc::kill(i32::try_from(pid).expect("pid"), libc::SIGKILL) };
            panic!("fallback too late: still running after 15 s");
        };
        let out = out.expect("collect the inner test");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        // R10: the fallback ends by the signal itself (SIGTERM), not exit 1.
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(out.status.signal(), Some(libc::SIGTERM), "{err}");
        err.lines().map(str::to_owned).collect()
    }

    /// sit-stop-warning-lost (architect-secmn-stops-mr-1206): the session's own wipe
    /// failed and its ST-HARD-02 is not yet shown (the worker is stuck); the fallback
    /// prints it before the end text and exits 32 (E-SIT-62 keeps ST-HARD-02).
    #[test]
    fn ms_sig_term_stuck_worker_keeps_wipe_warning() {
        let exe = std::env::current_exe().expect("exe");
        let child = std::process::Command::new(exe)
            .env("MR_FB_CASE", "ram_failed")
            .args([
                "--exact",
                "wipe::signal_stop_tests::ms_sig_term_stuck_worker_inner",
                "--ignored",
                "--nocapture",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("run the inner test");
        let pid = child.id();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        let Ok(out) = rx.recv_timeout(Duration::from_secs(15)) else {
            // SAFETY: SIGKILL to the child this test started.
            unsafe { libc::kill(i32::try_from(pid).expect("pid"), libc::SIGKILL) };
            panic!("fallback too late: still running after 15 s");
        };
        let out = out.expect("collect the inner test");
        let rt = std::path::PathBuf::from(format!("/dev/shm/mr-sitting-unit-{pid}-fbram"));
        let ram = rt.join(super::Ram::NAME);
        let _ = std::fs::remove_dir_all(&rt);
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        let notempty = std::io::Error::from_raw_os_error(libc::ENOTEMPTY);
        let want = format!(
            "warning: the plates file could not be wiped ({notempty}): delete {} now",
            ram.display()
        );
        assert!(err.lines().any(|l| l == want), "ST-HARD-02 kept: {err}");
        assert_eq!(out.status.code(), Some(32), "{err}");
        // Q1: ST-END-19 follows the fallback's end text, last.
        assert_eq!(err.lines().last(), Some(ST_END_19), "{err}");
    }

    const FB_TAIL: &str = "turn this computer off before you use it for anything else";

    /// E-SIT-62, ST-END-16: the fallback with no hand-back written.
    #[test]
    fn ms_sig_term_stuck_worker_falls_back() {
        let want = "mr-sitting: the session stopped before the hand-back was written: nothing is kept, but mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else. The roots and seeds it made are never used (a brought seed stays as it was): destroy any plate or paper copy made of them, then run the plan again (new draws make new seeds)";
        assert_eq!(fallback_tail("none"), [want, ST_END_19]);
    }

    /// architect-bw-mr2b-quit-custody-1211 Q2: on the approval route the fallback is its stage's
    /// SI-STOP text with the stop-beat-the-wipe sentence (spec 3.2), never ST-END-16: from the
    /// save of the result file (stage C) it keeps every backup.
    #[test]
    fn ms_r2_fallback_after_delivery_keeps_backups() {
        let want = "mr-sitting: the sitting stopped after the wallet was delivered: keep every backup made in it. mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else";
        assert_eq!(fallback_tail("r2_c"), [want, ST_END_19]);
    }

    /// E-SIT-62, ST-END-17: the fallback with the hand-back written and the
    /// wallet check not run.
    #[test]
    fn ms_sig_term_stuck_worker_falls_back_handback() {
        let want = format!(
            "mr-sitting: the session stopped after the hand-back was written: the hand-back /x/hand-back.txt is kept (take it to mr-gui to make the card), but mr-sitting ended before it could wipe the seeds in its memory: {FB_TAIL}; the phone wallet check was not run: run it before any deposit, as mr-gui's list of checks for the card says"
        );
        assert_eq!(fallback_tail("hb_notrun"), [want.as_str(), ST_END_19]);
    }

    /// E-SIT-62, ST-END-17: with an I9 at the closing-out path the phone
    /// wallet clause is left out; a failed check ends with ST-END-04's
    /// `the wallet check failed` clause, a passed one at `anything else`.
    #[test]
    fn ms_sig_term_stuck_worker_falls_back_handback_checked() {
        let head = format!(
            "mr-sitting: the session stopped after the hand-back was written: the hand-back /x/hand-back.txt is kept (take it to mr-gui to make the card), but mr-sitting ended before it could wipe the seeds in its memory: {FB_TAIL}"
        );
        assert_eq!(
            fallback_tail("hb_failed"),
            [
                format!(
                    "{head}; the wallet check failed: mr-gui will not take deposits to this wallet"
                ),
                ST_END_19.to_owned()
            ]
        );
        assert_eq!(fallback_tail("hb_passed"), [head.as_str(), ST_END_19]);
    }

    /// K8, ST-END-17's `<device>` (K11): the fallback after the hand-back while
    /// the SeedHammer may hold the sealed payload names erase-sealed, as ST-END-04 does;
    /// with the wallet check not run or failed, its clause comes before `<device>`.
    #[test]
    fn ms_sig_term_stuck_worker_falls_back_device() {
        let head = format!(
            "mr-sitting: the session stopped after the hand-back was written: the hand-back /x/hand-back.txt is kept (take it to mr-gui to make the card), but mr-sitting ended before it could wipe the seeds in its memory: {FB_TAIL}"
        );
        let device = "; the SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed. If the SeedHammer leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it";
        assert_eq!(
            fallback_tail("hb_notrun_device"),
            [
                format!(
                    "{head}; the phone wallet check was not run: run it before any deposit, as mr-gui's list of checks for the card says{device}"
                ),
                ST_END_19.to_owned()
            ]
        );
        assert_eq!(
            fallback_tail("hb_failed_device"),
            [
                format!(
                    "{head}; the wallet check failed: mr-gui will not take deposits to this wallet{device}"
                ),
                ST_END_19.to_owned()
            ]
        );
        let want = format!(
            "mr-sitting: the session stopped after the hand-back was written: the hand-back /x/hand-back.txt is kept (take it to mr-gui to make the card), but mr-sitting ended before it could wipe the seeds in its memory: {FB_TAIL}; the SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed. If the SeedHammer leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it"
        );
        assert_eq!(fallback_tail("hb_device"), [want.as_str(), ST_END_19]);
    }

    /// E-SIT-62, ST-END-18: the fallback after the session's end text was
    /// printed: its own text only, no second ST-END-03 or ST-END-04.
    #[test]
    fn ms_sig_term_stuck_worker_falls_back_after_end_text() {
        let want = format!(
            "mr-sitting: a check was still running after the stop, so mr-sitting ended before it could wipe the seeds in its memory: {FB_TAIL}"
        );
        assert_eq!(fallback_tail("printed"), [want.as_str(), ST_END_19]);
    }

    /// A1-2 guard: a registered plates file and no failed wipe keep ST-END-17's clause.
    #[test]
    fn ms_sig_term_stuck_worker_falls_back_plates() {
        let want = format!(
            "mr-sitting: the session stopped after the hand-back was written: the hand-back /x/hand-back.txt is kept (take it to mr-gui to make the card) and the plates file is wiped, but mr-sitting ended before it could wipe the seeds in its memory: {FB_TAIL}; the phone wallet check was not run: run it before any deposit, as mr-gui's list of checks for the card says"
        );
        assert_eq!(
            fallback_tail("hb_notrun_plates"),
            [want.as_str(), ST_END_19]
        );
    }

    /// A1-2 guard: a registered plates file whose wipe failed: ST-HARD-02, then
    /// ST-END-16 without the clause, then ST-END-19, exit 32.
    #[test]
    fn ms_sig_term_stuck_worker_falls_back_plates_wipe_failed() {
        let exe = std::env::current_exe().expect("exe");
        let child = std::process::Command::new(exe)
            .env("MR_FB_CASE", "ram_failed_plates")
            .args([
                "--exact",
                "wipe::signal_stop_tests::ms_sig_term_stuck_worker_inner",
                "--ignored",
                "--nocapture",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("run the inner test");
        let pid = child.id();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        let Ok(out) = rx.recv_timeout(Duration::from_secs(15)) else {
            // SAFETY: SIGKILL to the child this test started.
            unsafe { libc::kill(i32::try_from(pid).expect("pid"), libc::SIGKILL) };
            panic!("fallback too late: still running after 15 s");
        };
        let out = out.expect("collect the inner test");
        let rt = std::path::PathBuf::from(format!("/dev/shm/mr-sitting-unit-{pid}-fbram"));
        let _ = std::fs::remove_dir_all(&rt);
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(32), "{err}");
        assert!(
            err.contains("warning: the plates file could not be wiped"),
            "{err}"
        );
        let lines: Vec<&str> = err.lines().collect();
        assert_eq!(
            lines[lines.len().saturating_sub(2)..],
            [
                "mr-sitting: the session stopped before the hand-back was written: nothing is kept, but mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else. The roots and seeds it made are never used (a brought seed stays as it was): destroy any plate or paper copy made of them, then run the plan again (new draws make new seeds)",
                ST_END_19
            ],
            "{err}"
        );
    }

    /// A1 §3 item 3 (Q3): a signal stop whose closing-check run is still live at
    /// the deadline: `settle` never returns to the worker or `main`; the watcher
    /// alone prints ST-END-16, then ST-END-19, and the run ends by the signal.
    #[test]
    fn ms_eos_signal_stop_run_outlives_grace() {
        let lines = fallback_lines("settle_live");
        assert!(
            !lines
                .iter()
                .any(|l| l.starts_with("WORKER") || l.starts_with("MAIN")),
            "{lines:?}"
        );
        assert_eq!(
            lines,
            [
                "mr-sitting: the session stopped before the hand-back was written: nothing is kept, but mr-sitting ended before it could wipe the seeds in its memory: turn this computer off before you use it for anything else. The roots and seeds it made are never used (a brought seed stays as it was): destroy any plate or paper copy made of them, then run the plan again (new draws make new seeds)",
                ST_END_19
            ]
        );
    }

    /// R5 (FIX A2 section 6.2, architect a1-stop A2 items): a run marked stopping with a live
    /// `RunGuard` and a SIGTERM: ST-HARD-07, ST-END-16, ST-END-19 in that order, exit 32 (the
    /// stopping mark ranks before the signal's 128+N).
    #[test]
    fn ms_eos_stopping_signal_keeps_32() {
        let exe = std::env::current_exe().expect("exe");
        let child = std::process::Command::new(exe)
            .env("MR_FB_CASE", "stopping_live")
            .args([
                "--exact",
                "wipe::signal_stop_tests::ms_sig_term_stuck_worker_inner",
                "--ignored",
                "--nocapture",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("run the inner test");
        let pid = child.id();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        let Ok(out) = rx.recv_timeout(Duration::from_secs(15)) else {
            // SAFETY: SIGKILL to the child this test started.
            unsafe { libc::kill(i32::try_from(pid).expect("pid"), libc::SIGKILL) };
            panic!("fallback too late: still running after 15 s");
        };
        let out = out.expect("collect the inner test");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(32), "{err}");
        let lines: Vec<&str> = err
            .lines()
            .filter(|l| {
                *l == "ST-HARD-07 TEXT"
                    || l.starts_with("mr-sitting: the session stopped before")
                    || *l == ST_END_19
            })
            .collect();
        assert_eq!(lines.len(), 3, "{err}");
        assert_eq!(lines[0], "ST-HARD-07 TEXT", "{err}");
        assert!(
            lines[1].starts_with("mr-sitting: the session stopped before"),
            "{err}"
        );
        assert_eq!(lines[2], ST_END_19, "{err}");
    }

    /// E-SIT-70: a run with no session (`verify`, `root`, `child`, `restore-sheet`)
    /// whose main never returns is ended by the signal after the grace with no
    /// ST-END text (there is no RAM folder or hand-back to speak of).
    #[test]
    fn ms_eos_bare_run_fallback_prints_no_text() {
        assert_eq!(fallback_lines("bare"), Vec::<String>::new());
    }

    /// A1 Â§3 item 3 (Q3), without the watcher so no race: at a signal stop whose
    /// grace is over with a closing-check run still live, `settle` never returns
    /// (the watcher owns the end); it must not set Done and return `false`.
    #[test]
    fn ms_eos_settle_parks_at_signal_stop_with_live_run() {
        std::mem::forget(super::RunGuard::start());
        super::request_stop();
        super::end_grace();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(super::settle());
        });
        assert!(
            rx.recv_timeout(Duration::from_millis(1500)).is_err(),
            "settle returned at a signal stop with a live run"
        );
    }

    /// `finished()` waits for a live closing-check run (its `RunGuard`)
    /// before it reports the session done.
    #[test]
    fn ms_finished_waits_for_live_run() {
        let dropped = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let g = super::RunGuard::start();
        let d = dropped.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            d.store(true, std::sync::atomic::Ordering::SeqCst);
            drop(g);
        });
        super::finished();
        assert!(
            dropped.load(std::sync::atomic::Ordering::SeqCst),
            "finished() returned while a run was live"
        );
    }
}

#[test]
fn no_new_frame_after_emergency() {
    use std::sync::atomic::Ordering;
    EM_ONCE.store(true, Ordering::SeqCst);
    let accepted =
        crate::tui::Fd2Writer.write_frame(&zeroize::Zeroizing::new("test frame".to_string()));
    EM_ONCE.store(false, Ordering::SeqCst);
    assert!(!accepted);
}
