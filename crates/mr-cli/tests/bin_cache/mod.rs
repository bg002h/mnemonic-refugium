//! Products of the `mr` under test that are kept in `CARGO_TARGET_TMPDIR`.
//!
//! That folder outlives the build: a self-hosted runner keeps it from one
//! commit to the next. A kept product is therefore taken again only by the
//! very program that made it: the folder's name holds a digest of the `mr`
//! binary's bytes. A version number would not do, as a build with a fault
//! must not be hidden by a good build's product either.
//!
//! Folders of earlier builds are left where they are.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use bitcoin::hashes::{Hash, sha256};

/// The first 16 hex digits of the SHA-256 of the `mr` binary under test,
/// read once per test process.
fn mr_digest() -> &'static str {
    static DIGEST: OnceLock<String> = OnceLock::new();
    DIGEST.get_or_init(|| {
        let bytes = std::fs::read(env!("CARGO_BIN_EXE_mr")).expect("read the mr binary");
        sha256::Hash::hash(&bytes).to_string()[..16].to_owned()
    })
}

/// The text kept as `<kind>-<digest of mr>/<name>` if it is `usable`; else
/// `make`'s, which is then kept there.
pub fn kept(
    kind: &str,
    name: &str,
    usable: impl Fn(&str) -> bool,
    make: impl FnOnce() -> String,
) -> String {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{kind}-{}", mr_digest()));
    std::fs::create_dir_all(&dir).expect("make the cache folder");
    let path = dir.join(name);
    if let Ok(c) = std::fs::read_to_string(&path) {
        if usable(&c) {
            return c;
        }
    }
    let c = make();
    // A name of this process and call, then a rename: another test never
    // reads a half-written file.
    let tmp = dir.join(format!(
        "{name}.{}.{}.tmp",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&tmp, &c).expect("write a cache file");
    std::fs::rename(&tmp, &path).expect("rename a cache file into place");
    c
}
