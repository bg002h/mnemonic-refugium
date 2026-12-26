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

/// A reader that hands its text over in short pieces, with no buffer of its own.
struct Pieces(&'static [u8]);

impl std::io::Read for Pieces {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = out.len().min(self.0.len()).min(100);
        out[..n].copy_from_slice(&self.0[..n]);
        self.0 = &self.0[n..];
        Ok(n)
    }
}

impl std::io::BufRead for Pieces {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        Ok(&self.0[..self.0.len().min(100)])
    }
    fn consume(&mut self, n: usize) {
        self.0 = &self.0[n..];
    }
}

/// The stale blocks that `f` leaves.
fn stale(f: impl FnOnce()) -> usize {
    STALE.store(0, Ordering::SeqCst);
    ARMED.store(true, Ordering::SeqCst);
    f();
    ARMED.store(false, Ordering::SeqCst);
    STALE.swap(0, Ordering::SeqCst)
}

/// A typed line, a passphrase file and the lines joined, each longer than the
/// first buffer, leave no copy behind.
#[test]
fn typed_line_and_passphrase_file_leave_no_unscrubbed_copy() {
    use mr_cli::common::{WipedFile, push_wiped, read_wiped};
    use std::io::BufRead as _;
    let text: &'static [u8] = Box::leak(
        "CANARYWORD-TRIAGE4 "
            .repeat(900)
            .into_bytes()
            .into_boxed_slice(),
    );
    // Control: the library's own reader leaves its earlier buffers.
    let plain = stale(|| {
        let mut v = zeroize::Zeroizing::new(Vec::new());
        Pieces(text).read_until(b'\n', &mut v).expect("read");
        assert!(v.as_slice() == text);
    });
    assert!(plain >= 1, "control: a growing buffer is seen");
    for stop in [None, Some(b'\n')] {
        let n = stale(|| {
            let v = read_wiped(&mut Pieces(text), stop).expect("read");
            assert!(v.as_slice() == text);
        });
        assert_eq!(n, 0, "a typed line");
    }
    let path = std::env::temp_dir().join(format!("mr-wiped-{}", std::process::id()));
    std::fs::write(&path, text).expect("a file");
    let name = path.to_str().expect("a path").to_owned();
    let n = stale(|| {
        let v = read_wiped(&mut WipedFile::open(&name).expect("open"), None).expect("read");
        assert!(v.as_slice() == text);
    });
    let _ = std::fs::remove_file(&path);
    assert_eq!(n, 0, "a passphrase file");
    let piece = "CANARYWORD-TRIAGE4 ";
    let n = stale(|| {
        let mut all = zeroize::Zeroizing::new(String::new());
        for _ in 0..900 {
            push_wiped(&mut all, piece);
        }
        assert!(all.as_bytes() == text);
    });
    assert_eq!(n, 0, "the lines joined");
}

/// The reader stops after the first line and leaves the next to be read.
#[test]
fn typed_line_ends_at_its_line_end() {
    use mr_cli::common::read_wiped;
    let mut r = Pieces(b"one\ntwo");
    for want in [&b"one\n"[..], b"two", b""] {
        let got = read_wiped(&mut r, Some(b'\n')).expect("read");
        assert_eq!(got.as_slice(), want);
    }
}
