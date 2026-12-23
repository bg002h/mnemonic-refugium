//! TRIAGE mra1205 cli (4): printing a secret word line copies it into an unscrubbed heap String.
//! A counting allocator scans every block released (dealloc or realloc-moved) while ARMED for the canary.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static ARMED: AtomicBool = AtomicBool::new(false);
static STALE: AtomicUsize = AtomicUsize::new(0);
const CANARY: &[u8] = b"CANARYWORD-TRIAGE4";

struct Scan;

fn scan(p: *mut u8, n: usize) {
    if ARMED.load(Ordering::Relaxed) && n >= CANARY.len() {
        // SAFETY: the block is live and `n` bytes long, right before its release.
        let s = unsafe { std::slice::from_raw_parts(p, n) };
        if s.windows(CANARY.len()).any(|w| w == CANARY) {
            STALE.fetch_add(1, Ordering::SeqCst);
        }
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

#[test]
fn triage_secret_line_leaves_no_unscrubbed_copy() {
    let line = zeroize::Zeroizing::new(
        std::iter::repeat_n("CANARYWORD-TRIAGE4", 12)
            .collect::<Vec<_>>()
            .join(" "),
    );
    // Control: the scanner sees a plain copy released while armed.
    ARMED.store(true, Ordering::SeqCst);
    drop(std::hint::black_box(format!("{}\n", &*line)));
    ARMED.store(false, Ordering::SeqCst);
    assert!(
        STALE.swap(0, Ordering::SeqCst) >= 1,
        "control: scanner works"
    );
    ARMED.store(true, Ordering::SeqCst);
    mr_cli::out::Sink::stderr().secret_line(&line);
    ARMED.store(false, Ordering::SeqCst);
    let n = STALE.load(Ordering::SeqCst);
    assert_eq!(
        n, 0,
        "{n} heap block(s) holding the secret line were released without being scrubbed"
    );
}
