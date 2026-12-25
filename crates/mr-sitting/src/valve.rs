//! The W1b valve (spec §3.3 step 4): once memory is locked, an allocation
//! that fails (the lock limit) unlocks everything (`munlockall`) once and is
//! tried again, so the limit never ends a session in an abort that leaves
//! the RAM folder behind. The unlock is reported as ST-HARD-01 `lock its
//! memory in RAM`, once, before the next text.
//!
//! It also zeroes every block before it frees it, and resizes a block by
//! allocating the new one, copying, then zeroing and freeing the old one (no
//! resize in place), so a freed copy of a secret leaves no bytes in freed
//! memory on any kernel (FOLLOWUPS w1t-valve-zero-on-free).

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering};

/// The run's memory mode (E-OS-1.2, E-SIT-71): `false` is the default mode (a held lock is
/// never given up: a failed allocation takes the reserve and stops the run, E-OS-1.3); `true` is
/// best-effort (`--best-effort-memory`, `continue` at ST-HARD-05, the phrase at ST-HARD-12 after a
/// failed lock), where the valve unlocks as it always did. Set once at §3.3 step 4.
static BEST_EFFORT: AtomicBool = AtomicBool::new(false);

/// 0: the run is not stopping; else the errno of the allocation that failed under the lock in
/// default mode (the reserve was freed and the run stops at its next text or read).
static STOPPING: AtomicI32 = AtomicI32::new(0);

/// The locked reserve (default mode), touched at allocation so the lock holds its pages; null when
/// none was made or it is spent.
static RESERVE: AtomicPtr<u8> = AtomicPtr::new(std::ptr::null_mut());

/// The reserve's size: the measured headroom the stop path needs (R4 `ms_eos_reserve_measure`),
/// a multiple of the page size: the largest of the stop paths' measured minimums (sit 81 pages, verify 256 pages).
pub const RESERVE_BYTES: usize = 256 * 4096;

fn reserve_layout() -> Layout {
    Layout::from_size_align(RESERVE_BYTES, 4096).expect("the reserve's layout")
}

/// Sets best-effort mode (E-OS-1.2): the valve may unlock.
pub fn set_best_effort() {
    BEST_EFFORT.store(true, Ordering::SeqCst);
    crate::wipe::refresh_emergency();
}

/// Whether the run is in best-effort mode.
pub fn best_effort() -> bool {
    !crate::hardening::strict() && BEST_EFFORT.load(Ordering::SeqCst)
}

/// Right after the lock succeeds, default mode (E-OS-1.3): allocates and touches the locked
/// reserve. A no-op in best-effort mode and when one is held already.
pub fn arm_reserve() -> Result<(), i32> {
    if best_effort() || !RESERVE.load(Ordering::SeqCst).is_null() {
        return Ok(());
    }
    // SAFETY: a non-zero size and a power-of-two alignment; the block is touched inside its size.
    unsafe {
        let p = System.alloc(reserve_layout());
        if p.is_null() {
            return Err(libc::ENOMEM);
        }
        let mut off = 0;
        while off < RESERVE_BYTES {
            p.add(off).write_volatile(1);
            off += 4096;
        }
        RESERVE.store(p, Ordering::SeqCst);
    }
    crate::wipe::refresh_emergency();
    Ok(())
}

/// Whether the run is marked stopping (default mode: an allocation failed under the lock).
pub fn stopping() -> bool {
    STOPPING.load(Ordering::SeqCst) != 0
}

/// The OS error of the allocation that marked the run stopping, as ST-HARD-01 shows it.
pub fn stop_error() -> std::io::Error {
    std::io::Error::from_raw_os_error(STOPPING.load(Ordering::SeqCst).max(1))
}

/// The OS error of the refused photo probe (default mode), as ST-HARD-01 shows it.
pub fn probe_error() -> std::io::Error {
    std::io::Error::from_raw_os_error(PROBE_ERRNO.load(Ordering::SeqCst).max(1))
}

/// The errno of the last probe the kernel refused in default mode.
static PROBE_ERRNO: AtomicI32 = AtomicI32::new(0);

/// A pre-consent probe was refused: [`fired`] reports it, so the consent gate
/// asks, but nothing is unlocked until [`commit`] after the consent.
static PENDING: AtomicBool = AtomicBool::new(false);

/// 0: never unlocked; else the errno of the allocation that failed.
static UNLOCKED: AtomicI32 = AtomicI32::new(0);

/// `System`, with the valve.
pub struct Valve;

#[cfg(test)]
thread_local! {
    /// This thread's allocations through the valve (a test counter; const, no destructor).
    pub static ALLOCS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn again<F: Fn() -> *mut u8>(f: F) -> *mut u8 {
    let p = f();
    if !p.is_null() {
        return p;
    }
    // System can use posix_memalign, which leaves errno unchanged. A null
    // allocation for a valid layout means memory was unavailable.
    let e = libc::ENOMEM;
    if !best_effort() {
        // Default mode (E-OS-1.3): nothing is unlocked. The first failure under the lock frees the
        // locked reserve, marks the run stopping and retries; a second failure, or one with no
        // reserve held, takes the emergency stop (FIX §3 item 5a).
        let r = RESERVE.swap(std::ptr::null_mut(), Ordering::SeqCst);
        if r.is_null() {
            crate::wipe::emergency_stop();
            return p;
        }
        let _ = STOPPING.compare_exchange(0, e, Ordering::SeqCst, Ordering::SeqCst);
        // SAFETY: `r` is the reserve `arm_reserve` allocated with this layout.
        unsafe { System.dealloc(r, reserve_layout()) };
        let q = f();
        if q.is_null() {
            crate::wipe::emergency_stop();
        }
        return q;
    }
    if UNLOCKED
        .compare_exchange(0, e, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        // SAFETY: no arguments.
        unsafe { libc::munlockall() };
        let q = f();
        if q.is_null() {
            crate::wipe::emergency_stop();
        }
        return q;
    }
    crate::wipe::emergency_stop();
    p
}

// SAFETY: every method defers to `System`, retrying a failed allocation once;
// `realloc` is `alloc`, a copy of the kept bytes and `dealloc`, and `dealloc`
// only writes zeros into the block it is given before freeing it.
unsafe impl GlobalAlloc for Valve {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        #[cfg(test)]
        ALLOCS.with(|c| c.set(c.get() + 1));
        again(|| unsafe { System.alloc(l) })
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        #[cfg(test)]
        ALLOCS.with(|c| c.set(c.get() + 1));
        again(|| unsafe { System.alloc_zeroed(l) })
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        // SAFETY: the caller guarantees `n` is non-zero and, rounded up to
        // `l.align()`, fits an isize; `l.align()` is a valid alignment.
        let nl = unsafe { Layout::from_size_align_unchecked(n, l.align()) };
        // SAFETY: `nl` has a non-zero size.
        let q = unsafe { self.alloc(nl) };
        if !q.is_null() {
            // SAFETY: `p` holds `l.size()` bytes and `q` holds `n`; both are
            // live, so they do not overlap.
            unsafe { std::ptr::copy_nonoverlapping(p, q, l.size().min(n)) };
            // SAFETY: `p` is a live block of this allocator with layout `l`.
            unsafe { self.dealloc(p, l) };
        }
        // A null `q` leaves `p` live and unchanged, as `GlobalAlloc` requires.
        q
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: `p` holds `l.size()` writable bytes until it is freed below.
        unsafe { libc::explicit_bzero(p.cast(), l.size()) };
        // SAFETY: `p` was allocated by `System` (through `alloc`) with `l`.
        unsafe { System.dealloc(p, l) }
    }
}

/// ST-HARD-01 `lock its memory in RAM` (with the failed allocation's OS
/// error) if the valve has fired and it has not been reported; `None` after
/// the first time. The caller shows it as a line of the current screen.
pub fn take_report() -> Option<String> {
    static DONE: AtomicBool = AtomicBool::new(false);
    // A refused probe awaiting consent counts as fired: the gate asks ST-HARD-13
    // ("warned of above"), so ST-HARD-01 shows above it, as at the allocator reserve.
    let e = match UNLOCKED.load(Ordering::SeqCst) {
        0 if PENDING.load(Ordering::SeqCst) => libc::ENOMEM,
        e => e,
    };
    if e == 0 || DONE.swap(true, Ordering::SeqCst) {
        return None;
    }
    let ok = || Ok(());
    let fail = || Err(std::io::Error::from_raw_os_error(e));
    if !crate::hardening::is_mainnet() {
        // A test network: ST-HARD-06 in place of the mid-session ST-HARD-01 (E-SIT-71).
        return Some(st_hard_06(&std::io::Error::from_raw_os_error(e)));
    }
    let mut out = Vec::new();
    crate::hardening::harden_with(
        &crate::hardening::Steps {
            core: &ok,
            dumpable: &ok,
            mlock: &fail,
        },
        &mut out,
    );
    Some(String::from_utf8_lossy(&out).trim_end().to_owned())
}

/// Render before an emergency or during an orderly stop.
pub fn st_hard_07(written: bool, e: &std::io::Error) -> String {
    let next = sitting_next(written);
    format!(
        "mr-sitting: stopped: this sitting needs more memory than can be locked in RAM ({}), and mr-sitting does not go on unlocked. It now wipes your secrets with its memory still locked; the lines below say what was wiped.{next}",
        e
    )
}

/// ST-HARD-07 in both the normal and emergency paths.
pub fn sitting_next(written: bool) -> &'static str {
    if crate::hardening::strict() {
        " Report this: the mr-sitting-stick's limit is too small for this plan."
    } else if written {
        ""
    } else {
        " To go on, run the plan again with a higher memory lock limit (ulimit -l), or with --best-effort-memory."
    }
}

/// ST-HARD-11 (E-OS-1.8): `verify`, `root`, `child` and `restore-sheet` stopped
/// because the run needs more memory than can be locked (`e` is the OS error as ST-HARD-01 shows).
pub fn st_hard_11(e: &std::io::Error) -> String {
    let next = if crate::hardening::strict() {
        " Report this: the mr-sitting-stick's limit is too small for this run."
    } else {
        " To go on, run it again with a higher memory lock limit (ulimit -l), or with --best-effort-memory."
    };
    format!(
        "mr-sitting: stopped: this run needs more memory than can be locked in RAM ({e}), and mr-sitting does not go on unlocked.{next}"
    )
}

/// ST-HARD-11 for the run marked stopping, or for the refused probe when `probe`.
pub fn st_hard_11_now(probe: bool) -> String {
    st_hard_11(&if probe { probe_error() } else { stop_error() })
}

/// ST-HARD-06 (E-OS-1.8): the valve unlocked in best-effort mode on a test network.
pub fn st_hard_06(e: &std::io::Error) -> String {
    format!(
        "warning: mr-sitting's memory is no longer locked in RAM ({e}): from now on this computer can write the seeds in mr-sitting's memory to its disk (swap). You chose best-effort, so mr-sitting goes on"
    )
}

/// The valve made to fire as if an allocation failed with `errno` (§T9.3's
/// third leg of `ms_w1t_wait_text_lock`; a test seam).
#[cfg(test)]
pub fn fire_for_test(errno: i32) {
    // The valve fires only in best-effort mode (E-SIT-71).
    set_best_effort();
    UNLOCKED.store(errno.max(1), Ordering::SeqCst);
}

// Probe refusals belong to the thread driving the test UI.
#[cfg(test)]
std::thread_local! { static FORCE_REFUSE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) }; }

/// A test seam: the next probes are refused with `errno`.
#[cfg(test)]
pub fn refuse_probe_for_test(errno: i32) {
    FORCE_REFUSE.with(|v| v.set(errno));
}

/// The run marked stopping as an allocation under the lock had failed with `errno` (a test seam).
#[cfg(test)]
pub fn mark_stopping_for_test(errno: i32) {
    STOPPING.store(errno.max(1), Ordering::SeqCst);
}

/// A new run in the same process is not marked stopping (a test seam).
#[cfg(test)]
pub fn clear_stopping_for_test() {
    STOPPING.store(0, Ordering::SeqCst);
}

/// Ask the kernel whether `n` more bytes could be mapped now: an anonymous
/// mapping, made and unmapped at once, never touched and never through the
/// allocator, so a refusal does NOT run the valve's `munlockall` before the
/// holder has consented. A refusal is remembered as pending ([`fired`] says
/// so, [`commit`] carries the unlock out after consent, [`cancel`] drops it).
/// This is the lock limit's own test: with `MCL_FUTURE` set the kernel checks
/// a mapping against RLIMIT_MEMLOCK when it is made.
///
/// In best-effort mode a refusal is pending as above and the answer is `Ok`. In default mode a
/// refusal is neither pending nor the stop path (E-SIT-71): nothing was allocated, the reserve is
/// untouched, nothing is unlocked; the answer is `Err(errno)` and the read is refused alone.
pub fn probe(n: usize) -> Result<(), i32> {
    #[cfg(test)]
    {
        let e = FORCE_REFUSE.with(|v| v.get());
        if e != 0 {
            return refused(e);
        }
    }
    // SAFETY: an anonymous private mapping of no access, unmapped at once.
    unsafe {
        let p = libc::mmap(
            std::ptr::null_mut(),
            n,
            libc::PROT_NONE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE,
            -1,
            0,
        );
        if p == libc::MAP_FAILED {
            let e = std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or(libc::ENOMEM)
                .max(1);
            return refused(e);
        }
        libc::munmap(p, n);
    }
    Ok(())
}

/// A refused probe: pending (best-effort) or the read's own refusal (default mode).
fn refused(e: i32) -> Result<(), i32> {
    if best_effort() {
        PENDING.store(true, Ordering::SeqCst);
        return Ok(());
    }
    PROBE_ERRNO.store(e, Ordering::SeqCst);
    Err(e)
}

/// After the holder's consent: carry out the unlock a refused [`probe`] stands
/// for, as the valve does for a failed allocation (once; ST-HARD-01 reports it).
pub fn commit() {
    if best_effort()
        && PENDING.swap(false, Ordering::SeqCst)
        && UNLOCKED
            .compare_exchange(0, libc::ENOMEM, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    {
        // SAFETY: no arguments.
        unsafe { libc::munlockall() };
    }
}

/// The holder did not consent (or the read was given up): forget a pending
/// probe refusal. Nothing was unlocked, so nothing is reported.
pub fn cancel() {
    PENDING.store(false, Ordering::SeqCst);
}

/// Whether the valve has unlocked memory, or a probe was refused and awaits
/// the holder's consent (§T9.3's lock test).
pub fn fired() -> bool {
    UNLOCKED.load(Ordering::SeqCst) != 0 || PENDING.load(Ordering::SeqCst)
}

/// The valve's zero-on-free rows (FOLLOWUPS w1t-valve-zero-on-free). The
/// unit-test binary's global allocator is this valve (main.rs), so plain
/// `Vec`s exercise it. Each freed block is read back through
/// `/proc/self/mem` (a file read, not a Rust read of freed memory) with a
/// live guard block after it, so it stays in the heap; bytes `[32, N)` are
/// checked, clear of the allocator's own bookkeeping words.
#[cfg(test)]
mod tests {
    use std::alloc::Layout;
    use std::fs::File;
    use std::hint::black_box;
    use std::os::unix::fs::FileExt;

    const N: usize = 4096;
    const MARK: u8 = 0xA5;

    /// Marker bytes left in `[32, N)` of the block that was at `addr`,
    /// read through /proc/self/mem (a file read, not a Rust read of freed memory).
    fn residue(mem: &File, addr: usize) -> usize {
        let mut buf = [0u8; N];
        mem.read_exact_at(&mut buf, addr as u64).unwrap();
        buf[32..].iter().filter(|&&b| b == MARK).count()
    }

    /// A freed block holds no byte of what it held.
    #[test]
    fn ms_valve_free_zeroes() {
        let mem = File::open("/proc/self/mem").unwrap();
        let block = black_box(vec![MARK; N]);
        let guard = black_box(vec![1u8; 64]);
        let addr = block.as_ptr() as usize;
        drop(block);
        let left = residue(&mem, addr);
        drop(guard);
        assert_eq!(left, 0, "freed block keeps {left} marker bytes");
    }

    #[test]
    fn aligned_free_zeroes_marker_bytes() {
        let mem = File::open("/proc/self/mem").unwrap();
        let block = black_box(vec![u64::from_ne_bytes([MARK; 8]); N / 8]);
        let guard = black_box(vec![1u8; 64]);
        let addr = block.as_ptr() as usize;
        assert!(std::mem::align_of_val(&block[..]) > 1);
        drop(block);
        let left = residue(&mem, addr);
        drop(guard);
        assert_eq!(left, 0);
    }

    /// A grown block moves, keeps its bytes, and its old block reads zero.
    #[test]
    fn ms_valve_realloc_grow_zeroes_old() {
        let mem = File::open("/proc/self/mem").unwrap();
        let mut v = black_box(vec![MARK; N]);
        let guard = black_box(vec![1u8; 64]);
        let addr = v.as_ptr() as usize;
        v.reserve_exact(16 * N);
        let v = black_box(v);
        let moved = v.as_ptr() as usize != addr;
        let left = residue(&mem, addr);
        drop(guard);
        assert!(moved, "the grown block did not move");
        assert!(v.iter().all(|&b| b == MARK), "contents not copied");
        assert_eq!(left, 0, "old block keeps {left} marker bytes");
    }

    /// A shrunk block keeps its head, and the old block's tail reads zero.
    #[test]
    fn ms_valve_realloc_shrink_zeroes_old() {
        let mem = File::open("/proc/self/mem").unwrap();
        let mut v = black_box(vec![MARK; N]);
        let guard = black_box(vec![1u8; 64]);
        let addr = v.as_ptr() as usize;
        v.truncate(100);
        v.shrink_to_fit();
        let v = black_box(v);
        let left = residue(&mem, addr);
        drop(guard);
        assert!(
            v.len() == 100 && v.iter().all(|&b| b == MARK),
            "contents not copied"
        );
        assert_eq!(left, 0, "old block keeps {left} marker bytes");
    }

    /// A realloc that cannot be met returns null, fires the valve, and leaves
    /// the old block live and unchanged (a guard row: GREEN before the fix).
    /// Run it under nextest (one process per test): `fired()` is process-wide.
    #[test]
    fn ms_valve_realloc_fail_keeps_block() {
        super::set_best_effort();
        let l = Layout::from_size_align(N, 1).unwrap();
        // SAFETY: non-zero size; the block is freed below.
        let p = unsafe { std::alloc::alloc(l) };
        assert!(!p.is_null());
        // SAFETY: p is a live block of N bytes.
        unsafe { p.write_bytes(MARK, N) };
        // SAFETY: p was allocated with l; the size does not overflow isize when rounded to align 1.
        let q = unsafe { std::alloc::realloc(p, l, isize::MAX as usize - N) };
        assert!(q.is_null(), "an impossible realloc succeeded");
        // SAFETY: a failed realloc leaves p live and unchanged.
        let kept = unsafe { std::slice::from_raw_parts(p, N) }
            .iter()
            .all(|&b| b == MARK);
        assert!(super::fired(), "the valve did not fire");
        // SAFETY: p is live, allocated with l.
        unsafe { std::alloc::dealloc(p, l) };
        assert!(kept, "the block changed when realloc failed");
    }

    /// A refused pre-consent probe counts as the valve fired for ST-HARD-01 as
    /// well as for the gate: the report is there to show above ST-HARD-13
    /// (spec section 3.3 step 4; review mr#274 round 2 s1 I1). Run it under
    /// nextest (one process per test): the valve's state is process-wide.
    #[test]
    fn ms_hard_valve_gate_pending_probe_reports_first() {
        super::set_best_effort();
        let _ = super::probe(usize::MAX / 4);
        assert!(super::fired(), "probe refusal not pending");
        assert!(
            super::take_report().is_some(),
            "fired() is true (the gate asks ST-HARD-13) but no ST-HARD-01 is shown above it"
        );
    }

    /// A2 section 7 guard: in default mode a failed allocation under the lock never
    /// fires the valve (nothing is unlocked); it marks the run stopping.
    #[test]
    fn ms_eos_valve_default_never_fires() {
        // Four locked pages (the test process holds no other lock): a default-mode failure must
        // leave them locked, which `munlockall()` anywhere on that path would not.
        let held = vec![1u8; 4 * 4096 + 4096];
        // SAFETY: the range lies inside `held`.
        let locked = unsafe { libc::mlock(held.as_ptr().cast(), held.len()) };
        assert_eq!(locked, 0, "this test needs 20 KiB of lockable memory");
        let vmlck = || {
            std::fs::read_to_string("/proc/self/status")
                .unwrap()
                .lines()
                .find_map(|l| l.strip_prefix("VmLck:"))
                .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
                .unwrap()
        };
        let before = vmlck();
        assert!(before >= 16, "VmLck {before} kB");
        super::arm_reserve().expect("the reserve");
        let l = Layout::from_size_align(N, 1).unwrap();
        // SAFETY: non-zero size; the block is freed below.
        let p = unsafe { std::alloc::alloc(l) };
        assert!(!p.is_null());
        // The first try fails, as under the lock limit; the retry on the freed reserve is served
        // (a retry that fails too takes the emergency stop, `ms_eos_reserve_retry_fails_takes_emergency`).
        let tries = std::cell::Cell::new(0);
        let q = super::again(|| {
            tries.set(tries.get() + 1);
            if tries.get() == 1 {
                let _ = std::fs::metadata(""); // unrelated ENOENT before a null allocation
                std::ptr::null_mut()
            } else {
                // SAFETY: non-zero size; the block is freed below.
                unsafe { std::alloc::GlobalAlloc::alloc(&std::alloc::System, l) }
            }
        });
        assert!(!q.is_null() && tries.get() == 2, "the retry was not served");
        // SAFETY: q was allocated by System with l.
        unsafe { std::alloc::GlobalAlloc::dealloc(&std::alloc::System, q, l) };
        assert!(!super::fired(), "default mode fired the valve");
        assert!(super::stopping(), "the run is not marked stopping");
        assert_eq!(super::stop_error().raw_os_error(), Some(libc::ENOMEM));
        assert!(
            vmlck() >= 16,
            "default mode unlocked memory: VmLck {} kB",
            vmlck()
        );
        drop(held);
        // SAFETY: p is live, allocated with l.
        unsafe { std::alloc::dealloc(p, l) };
    }
}

#[test]
fn forced_probe_errors_are_local_to_the_test_thread() {
    refuse_probe_for_test(libc::EPERM);
    let observed = std::thread::spawn(|| FORCE_REFUSE.with(|v| v.get()))
        .join()
        .unwrap();
    refuse_probe_for_test(0);
    assert_eq!(observed, 0);
}
