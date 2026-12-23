//! A session dropped by a panic wipes its RAM folder and still prints
//! ST-HARD-02 (spec §3.5; FOLLOWUPS mr-sitting-panic-wipe-drops-st-hard-02).
//! Each test is its own process under nextest, so stderr is redirected here.
//! The session is a practice of the approval route (the only route a sitting runs).
use super::Driver;
use std::os::fd::AsRawFd;
use std::path::PathBuf;

fn runtime() -> PathBuf {
    PathBuf::from(format!("/dev/shm/mr-w1t-driver-{}", std::process::id()))
}

/// The seam of the session's random source: plants a folder in the RAM folder, so the wipe
/// cannot remove it, then panics.
fn seam_panics(_buf: &mut [u8]) -> std::io::Result<()> {
    let ram = runtime().join("refugium-sitting");
    std::fs::create_dir(ram.join("blocker")).expect("plant a folder");
    panic!("a panic after the RAM folder was made");
}

#[test]
fn ms_hard_panic_drop_prints_st_hard_02() {
    let log = std::env::temp_dir().join(format!("mr-dropwipe-{}", std::process::id()));
    let f = std::fs::File::create(&log).expect("stderr capture file");
    // SAFETY: fd 2 becomes the capture file; this test is its own process.
    assert!(unsafe { libc::dup2(f.as_raw_fd(), 2) } >= 0);
    let mut d = Driver::practice("one-seed");
    d.rng(seam_panics);
    // The session panics on its first draw from the random source (the thread ends).
    for _ in 0..40 {
        if d.finals().1.is_some() {
            break;
        }
        d.keys(b"\r");
    }
    let ram = runtime().join("refugium-sitting");
    let planted = ram.join("blocker").exists();
    let _ = std::fs::remove_dir(ram.join("blocker"));
    let _ = std::fs::remove_dir(&ram);
    let _ = std::fs::remove_dir_all(runtime());
    let err = std::fs::read_to_string(&log).unwrap_or_default();
    let _ = std::fs::remove_file(&log);
    assert!(planted, "the seam panicked after the RAM folder was made");
    assert!(
        err.contains("the plates file could not be wiped") && err.contains("refugium-sitting"),
        "ST-HARD-02 on stderr: {err:?}"
    );
}
