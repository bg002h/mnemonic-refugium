//! Bug hunt 2026-11-25 refugium#2: a root-mode ms1 plate string, and the
//! entropy it is made from, leave no copy in freed heap memory when
//! [`mr_codec::root::entropy_plate_string`],
//! [`mr_codec::error::root_made_plate_line`] and
//! [`mr_codec::error::root_plate_line`] build them (`mr` has no
//! zero-on-free allocator; `mr-sitting`'s `Valve` is its own).
//!
//! Its own test binary (not `tests/all.rs`): it installs a global
//! allocator that, while armed, looks in every block it frees, and every
//! block a resize leaves, for the planted secret. One test, so no other
//! test's frees are seen. The entropy is public test data.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const MAX: usize = 128;

/// Looks in freed blocks for the needles while armed.
struct Scan;

static ARMED: AtomicBool = AtomicBool::new(false);
static HITS: AtomicUsize = AtomicUsize::new(0);
static mut NEEDLES: [[u8; MAX]; 2] = [[0; MAX]; 2];
static LENS: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

/// Whether `block` holds needle `i`.
unsafe fn holds(block: &[u8], i: usize) -> bool {
    let n = LENS[i].load(Ordering::SeqCst);
    if n == 0 || block.len() < n {
        return false;
    }
    // SAFETY: NEEDLES is written only while disarmed, before `arm`.
    let needle = unsafe { &(*std::ptr::addr_of!(NEEDLES))[i][..n] };
    block.windows(n).any(|w| w == needle)
}

unsafe fn look(ptr: *mut u8, size: usize) {
    if ARMED.load(Ordering::SeqCst) {
        // SAFETY: `ptr` is a live block of `size` bytes about to be freed.
        let block = unsafe { std::slice::from_raw_parts(ptr, size) };
        if unsafe { holds(block, 0) || holds(block, 1) } {
            HITS.fetch_add(1, Ordering::SeqCst);
        }
    }
}

unsafe impl GlobalAlloc for Scan {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe {
            look(p, l.size());
            System.dealloc(p, l);
        }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        // Never in place, so the old block is looked in and freed here.
        unsafe {
            let nl = Layout::from_size_align_unchecked(new, l.align());
            let q = System.alloc(nl);
            if !q.is_null() {
                std::ptr::copy_nonoverlapping(p, q, l.size().min(new));
                look(p, l.size());
                System.dealloc(p, l);
            }
            q
        }
    }
}

#[global_allocator]
static A: Scan = Scan;

fn set(i: usize, needle: &[u8]) {
    assert!(needle.len() <= MAX);
    // SAFETY: disarmed, one test thread writes.
    unsafe { (*std::ptr::addr_of_mut!(NEEDLES))[i][..needle.len()].copy_from_slice(needle) };
    LENS[i].store(needle.len(), Ordering::SeqCst);
}

/// Runs `f` armed with needle `i` alone; the number of freed blocks that
/// held it.
fn armed(i: usize, f: impl Fn()) -> usize {
    let other = LENS[1 - i].swap(0, Ordering::SeqCst);
    HITS.store(0, Ordering::SeqCst);
    ARMED.store(true, Ordering::SeqCst);
    for _ in 0..3 {
        f();
    }
    ARMED.store(false, Ordering::SeqCst);
    LENS[1 - i].store(other, Ordering::SeqCst);
    HITS.load(Ordering::SeqCst)
}

#[test]
fn scrub_residue_root_plate_string_and_line() {
    use zeroize::Zeroizing;
    let entropy: [u8; 32] = std::array::from_fn(|k| 0xA0 ^ (k as u8).wrapping_mul(37));
    let ms1 = Zeroizing::new(mr_codec::root::entropy_plate_string(&entropy).unwrap());
    set(0, &entropy);
    // The string's data part (after "ms10entrs").
    set(1, &ms1.as_bytes()[9..9 + 40]);
    // The entropy copy handed to ms-codec is scrubbed. (ms-codec's own
    // copies of the string are its own: FOLLOWUPS, not looked for here.)
    let hits = armed(0, || {
        let s = Zeroizing::new(mr_codec::root::entropy_plate_string(&entropy).unwrap());
        assert!(s.starts_with("ms10entrs"));
    });
    assert_eq!(hits, 0, "a freed block held the entropy");
    // Guard: the printed lines are built without leaving a copy of the
    // string (the string is `format!`'s last piece, so no resize holds it).
    let hits = armed(1, || {
        let line = Zeroizing::new(mr_codec::error::root_made_plate_line("Heir", 'B', &ms1));
        assert!(line.ends_with(ms1.as_str()));
        let line = Zeroizing::new(mr_codec::error::root_plate_line(1, &ms1));
        assert!(line.ends_with(ms1.as_str()));
    });
    assert_eq!(hits, 0, "a freed block held the ms1 string");
}
