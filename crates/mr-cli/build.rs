//! Stamps the git commit into `mr --version` (process audit 2026-10-06,
//! Part 2 item A): `MR_GIT_COMMIT` is HEAD's 8-digit short hash, with
//! `-dirty` when a tracked file differs from HEAD, or `unknown` when this
//! crate is not built from its own git checkout (a crate tarball, a
//! vendored copy inside another repository, or no `git` on the PATH).
//! No dependency: it runs `git` and falls back quietly.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let stamp = stamp(&manifest).unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=MR_GIT_COMMIT={stamp}");
    println!("cargo:rerun-if-changed=build.rs");
}

/// `git -C <root> <args>`, its trimmed stdout when it succeeds.
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let o = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}

fn stamp(manifest: &Path) -> Option<String> {
    // Only this workspace's own checkout, with this crate at
    // `crates/mr-cli` in it: a copy of the crate inside some other repository
    // (`<repo>/vendor/<crate>`, a tarball unpacked in a checkout) must not
    // take that repository's commit.
    // Compared canonical; joined as git prints it (a canonical Windows
    // path is `\\?\` verbatim, where `/` does not separate).
    let top = PathBuf::from(git(manifest, &["rev-parse", "--show-toplevel"])?);
    if top.canonicalize().ok()?.join("crates").join("mr-cli") != manifest.canonicalize().ok()? {
        return None;
    }
    let root = top.as_path();
    // Re-run when HEAD moves (a commit, a checkout, a reset: HEAD's reflog
    // and the branch refs record each), and when the sources the binary is
    // built from change, so `-dirty` follows an edit to them. A path that
    // does not exist would re-run this script on every build, so only
    // existing ones are watched. In a linked worktree HEAD and its reflog
    // are its own, the refs live in the common directory.
    let git_dir = PathBuf::from(git(root, &["rev-parse", "--absolute-git-dir"])?);
    let common = git(root, &["rev-parse", "--git-common-dir"]).map_or_else(
        || git_dir.clone(),
        |c| {
            let c = PathBuf::from(c);
            if c.is_absolute() { c } else { root.join(c) }
        },
    );
    // Not the index: `git status` rewrites it, and a re-run recompiles
    // every target of this crate.
    let mut watch = vec![
        git_dir.join("HEAD"),
        git_dir.join("logs/HEAD"),
        common.join("packed-refs"),
        common.join("refs/heads"),
    ];
    if let Some(r) = git(root, &["symbolic-ref", "-q", "HEAD"]) {
        watch.push(common.join(r));
    }
    watch.extend(
        [
            "Cargo.toml",
            "Cargo.lock",
            "crates/mr-cli/Cargo.toml",
            "crates/mr-cli/src",
            "crates/mr-codec/Cargo.toml",
            "crates/mr-codec/src",
            "crates/mr-sitting/Cargo.toml",
            "crates/mr-sitting/src",
        ]
        .map(|p| root.join(p)),
    );
    for p in watch.iter().filter(|p| p.exists()) {
        println!("cargo:rerun-if-changed={}", p.display());
    }

    // The first 8 digits of the full hash: `--short=8` may give more in a
    // large repository.
    let full = git(root, &["rev-parse", "HEAD"])?;
    let hash = full.get(..8)?.to_owned();
    if !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    // Tracked files only: an untracked file (cargo's own `.cargo-ok` in a
    // `cargo install --git` checkout) does not make the build dirty. No
    // optional locks, so a build never rewrites the index.
    let status = git(
        root,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=no",
        ],
    )?;
    Some(if status.is_empty() {
        hash
    } else {
        format!("{hash}-dirty")
    })
}
