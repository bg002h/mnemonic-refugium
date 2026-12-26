//! Secret M/N batch B1 (secmn-mr-1, 2026-11-25): rows that no public output
//! shows, only freed heap memory. A counting global allocator scans every
//! block this thread frees (or abandons by a realloc) while its flag is on, for
//! a marker of secret text, and counts the blocks that still hold it. A
//! separate test binary (Cargo.toml `[[test]]`), because the allocator is
//! global; each test runs its call on its own thread.
//!
//! Rows: `w1t_seed_prints_error_path_wiped`, `w1t_normalise_lowercase_wiped`.

use mr_codec::seeds::{SeedOptions, read_seeds};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static MARKER: Cell<Option<&'static [u8]>> = const { Cell::new(None) };
    static HITS: Cell<usize> = const { Cell::new(0) };
}

struct Scan;

fn scan(ptr: *const u8, len: usize) {
    let Ok(Some(m)) = MARKER.try_with(Cell::get) else {
        return;
    };
    if len < m.len() {
        return;
    }
    // SAFETY: the block is live and `len` bytes long (the caller's layout).
    let block = unsafe { std::slice::from_raw_parts(ptr, len) };
    if block.windows(m.len()).any(|w| w == m) {
        let _ = HITS.try_with(|h| h.set(h.get() + 1));
    }
}

unsafe impl GlobalAlloc for Scan {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        scan(p, l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        scan(p, l.size());
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static A: Scan = Scan;

/// Runs `f` with the scan on for `marker`; the count of freed blocks that held it.
fn freed_blocks_holding(marker: &'static str, f: impl FnOnce() + Send) -> usize {
    std::thread::scope(|s| {
        s.spawn(|| {
            MARKER.with(|m| m.set(Some(marker.as_bytes())));
            f();
            MARKER.with(|m| m.set(None));
            HITS.with(Cell::get)
        })
        .join()
        .unwrap()
    })
}

#[test]
fn w1t_seed_prints_error_path_wiped() {
    // Input 1 prints its "seed 1 read as ..." line; input 2 is no seed, so
    // the read returns an error and drops the lines it had printed.
    let n = freed_blocks_holding("seed 1 read as English: abandon abandon abandon", || {
        let words = "aban aban aban aban aban aban aban aban aban aban aban abou";
        let r = read_seeds(&[words, "zzzz"], &SeedOptions::default());
        assert!(r.is_err());
    });
    assert_eq!(n, 0, "freed blocks still holding the read-as line");
}

#[test]
fn dr1225_sentence_growth_wiped() {
    let words = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    let n = freed_blocks_holding("legal winner thank year wave sausage", || {
        assert!(read_seeds(&[words], &SeedOptions::default()).is_ok());
    });
    assert_eq!(n, 0, "freed blocks still holding six words of a seed");
}

#[test]
fn dr1225_dice_growth_wiped() {
    // Built here: a whole run of rolls in the source would be an unlisted root.
    let rolls = "12345612345632165432".repeat(6);
    let n = freed_blocks_holding("12345612345632165432", || {
        assert!(
            mr_codec::root::root_from_draws(mr_codec::root::Source::Dice, &rolls, 0x4000).is_ok()
        );
    });
    assert_eq!(n, 0, "freed blocks still holding twenty dice rolls");
}

#[test]
fn w1t_normalise_lowercase_wiped() {
    // A capital I with a dot lower-cases to three bytes from two, so a
    // lower-casing that builds a plain String grows it and frees the old
    // block holding lower-cased text.
    let n = freed_blocks_holding("i\u{307}i\u{307}i\u{307}i\u{307}", || {
        let _ = mr_codec::sitting::sealed::check_positions(
            "\u{130}\u{130}\u{130}\u{130}\u{130}\u{130}\u{130}\u{130}\u{130}\u{130} \u{130}",
        );
    });
    assert_eq!(n, 0, "freed blocks still holding the lower-cased word");
}
