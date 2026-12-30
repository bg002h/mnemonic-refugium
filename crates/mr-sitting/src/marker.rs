//! The sitting marker (DS-21; spec `SPEC_backup_workflow_v0_1.md` 4.6 and SI-0): a public file of
//! lines `started`, `delivering` and `delivered`, each a single word, appended and synced. The
//! marker holds no time: mr-sitting never reads the machine's clock (mr spec section 7; the mr-codec
//! `m9_tip_never_reads_clock` scan covers every crate), so the k-th `started` line opens sitting k.
//! It only tells a later sitting of the same approval what the earlier one reached. Nothing secret.
use std::io::Write;
use std::path::{Path, PathBuf};

/// The marker's path for the approval `id`: `<state>/refugium/sittings/<id>.marker`, `<state>` the
/// absolute `xdg` (`$XDG_STATE_HOME`), else `<home>/.local/state` (as `Offline::begin_workspace`).
pub(crate) fn path_in(
    xdg: Option<&std::ffi::OsStr>,
    home: Option<&Path>,
    id: &str,
) -> Option<PathBuf> {
    let base = state_dir(xdg, home)?;
    Some(base.join("refugium/sittings").join(format!("{id}.marker")))
}

/// `<state>`: the absolute `xdg`, else `<home>/.local/state`.
pub(crate) fn state_dir(xdg: Option<&std::ffi::OsStr>, home: Option<&Path>) -> Option<PathBuf> {
    xdg.map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.map(|h| h.join(".local/state")))
}

/// [`path_in`] from this process's environment.
#[allow(deprecated)] // Linux-only; matches `Offline::begin_workspace`.
pub(crate) fn path(id: &str) -> Option<PathBuf> {
    path_in(
        std::env::var_os("XDG_STATE_HOME").as_deref(),
        std::env::home_dir().as_deref(),
        id,
    )
}

/// Appends the line `<kind>` to the marker at `path` and syncs it; the folder is made first.
/// The file is opened anew every time (append, create): no handle is kept between lines.
pub(crate) fn append(path: &Path, kind: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(format!("{kind}\n").as_bytes())
        .and_then(|()| f.sync_all())
        .map_err(|e| e.to_string())
}

/// One marker line: `started`, `delivering` or `delivered`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub kind: String,
}

/// The lines of the marker at `path` (none when it is missing or unreadable). A line's first
/// whitespace-separated word is its kind; the rest of the line is ignored and a line whose first
/// word is none of the three kinds is skipped.
pub(crate) fn read(path: &Path) -> Vec<Entry> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| {
            let kind = l.split_whitespace().next()?;
            matches!(kind, "started" | "delivering" | "delivered")
                .then(|| Entry { kind: kind.into() })
        })
        .collect()
}

/// Which SI-0 screen a marker earns. `n` is the number of `started` lines (the last run is
/// sitting n); `k` is the latest earlier run that delivered, `may` each earlier run that reached
/// `delivering` and not `delivered`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Notice {
    /// SI-0a: the last run neither reached `delivering` nor `delivered`.
    A {
        n: usize,
        k: Option<usize>,
        may: Vec<usize>,
    },
    /// SI-0b: the last run reached `delivering` and not `delivered`.
    B {
        n: usize,
        k: Option<usize>,
        may: Vec<usize>,
    },
    /// SI-0c: the last run delivered.
    C { n: usize, may: Vec<usize> },
}

/// The screen for `entries`, chosen from the lines after the last `started` line.
pub(crate) fn notice(entries: &[Entry]) -> Option<Notice> {
    let last = entries.iter().rposition(|e| e.kind == "started")?;
    let n = entries.iter().filter(|e| e.kind == "started").count();
    let after = &entries[last + 1..];
    // Run j (1-based) opens at the j-th `started` line; the latest earlier run with a `delivered`
    // line after its `started` is `k`; one with `delivering` alone may have delivered.
    let mut k = None;
    let mut may: Vec<usize> = Vec::new();
    let mut run = 0usize;
    for e in &entries[..last] {
        match e.kind.as_str() {
            "started" => run += 1,
            "delivering" if run > 0 && !may.contains(&run) => may.push(run),
            "delivered" if run > 0 => {
                k = Some(run);
                may.retain(|j| *j != run);
            }
            _ => {}
        }
    }
    if after.iter().any(|e| e.kind == "delivered") {
        return Some(Notice::C { n, may });
    }
    Some(if after.iter().any(|e| e.kind == "delivering") {
        Notice::B { n, k, may }
    } else {
        Notice::A { n, k, may }
    })
}

/// The keep line that ends SI-0a and SI-0b when an earlier run delivered.
fn keep_line(k: usize, n: usize) -> String {
    format!(
        "Sitting {k} of this approval on this computer delivered: keep its plates and paper. This notice is only about the later sitting {n}."
    )
}

/// One sentence, with its leading space, for each earlier run that may have delivered.
fn may_lines(may: &[usize]) -> String {
    let mut t = String::new();
    for j in may {
        t.push_str(&format!(
            " Sitting {j} of this approval may have finished: look for its result first, and destroy nothing of it until you know."
        ));
    }
    t
}

/// SI-0a, title and text.
pub(crate) fn si0a(n: usize, k: Option<usize>, may: &[usize]) -> (String, String) {
    let mut t = format!(
        "An earlier sitting of this approval did not finish (sitting {n} of this approval on this computer). Its wallet is never used. Destroy every plate and paper of the seeds made in it, if any were made. A plate or paper made there for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup. Destroy the recovery sheet if one was made, and delete every photo of it. If a SeedHammer was connected, run mr-sitting erase-sealed before it leaves your custody. This sitting makes new seeds."
    );
    if let Some(k) = k {
        t.push(' ');
        t.push_str(&keep_line(k, n));
    }
    t.push_str(&may_lines(may));
    t.push_str(" Press Enter to go on.");
    ("Earlier sitting not finished".into(), t)
}

/// SI-0b, title and text.
pub(crate) fn si0b(n: usize, k: Option<usize>, may: &[usize]) -> (String, String) {
    let mut t = format!(
        "An earlier sitting of this approval reached delivery (sitting {n} of this approval on this computer). Keep every plate and paper made in it. Open Refugium Wallet first: if it shows this Refugium, or if you still have that sitting's result file, do not run this sitting again; take that result to Refugium Wallet. Only if neither exists, destroy that sitting's plates and paper of the seeds made in it, destroy that sitting's recovery sheet if one was made and delete every photo of it, and press Enter to make new seeds; otherwise type stop:"
    );
    if let Some(k) = k {
        t.push(' ');
        t.push_str(&keep_line(k, n));
    }
    t.push_str(&may_lines(may));
    ("Earlier sitting may have delivered".into(), t)
}

/// SI-0c, title and text.
pub(crate) fn si0c(n: usize, may: &[usize]) -> (String, String) {
    (
        "Already delivered".into(),
        format!(
            "This approval was already delivered (sitting {n} of this approval on this computer). Running it again makes a new wallet with new seeds; Refugium Wallet keeps the first one it took.{} Type again to go on, or press Enter to stop:",
            may_lines(may)
        ),
    )
}

/// What the holder answered at an SI-0 screen.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Go on to the sitting.
    GoOn,
    /// `stop` (SI-0b) or Enter (SI-0c): exit 130.
    Stop,
    /// End of input: the stop of 3.5, exit 2.
    EndOfInput,
}

/// Shows `notice` with `say` and reads answers with `ask` (SI-LOOP: trimmed, any case; input that is
/// none of the listed answers repeats the prompt, which is the screen's last text).
pub(crate) fn run_notice(
    notice: &Notice,
    say: &mut dyn FnMut(&str),
    ask: &mut dyn FnMut() -> Option<String>,
) -> Answer {
    let (title, text) = match notice {
        Notice::A { n, k, may } => si0a(*n, *k, may),
        Notice::B { n, k, may } => si0b(*n, *k, may),
        Notice::C { n, may } => si0c(*n, may),
    };
    say(&title);
    say(&text);
    loop {
        let Some(line) = ask() else {
            return Answer::EndOfInput;
        };
        let typed = line.trim().to_ascii_lowercase();
        match (notice, typed.as_str()) {
            (Notice::A { .. }, "") | (Notice::B { .. }, "") | (Notice::C { .. }, "again") => {
                return Answer::GoOn;
            }
            (Notice::B { .. }, "stop") | (Notice::C { .. }, "") => return Answer::Stop,
            _ => say(&text),
        }
    }
}

#[cfg(test)]
mod dr_tests {
    use super::*;

    /// The notice for a marker of `kinds`, as `run_notice` says it.
    fn said(kinds: &[&str]) -> String {
        let e: Vec<Entry> = kinds.iter().map(|k| Entry { kind: (*k).into() }).collect();
        let mut text = String::new();
        run_notice(
            &notice(&e).expect("a notice"),
            &mut |t| text.push_str(t),
            &mut || None,
        );
        text
    }

    /// A run that reached delivery is not forgotten when a later run ends, however that one ended.
    #[test]
    fn dr_a_run_that_may_have_delivered_is_still_named() {
        let may = |j: usize| {
            format!(
                "Sitting {j} of this approval may have finished: look for its result first, and destroy nothing of it until you know."
            )
        };
        const FIRST: [&str; 3] = ["started", "delivering", "started"];
        for last in [&[][..], &["delivering"], &["delivering", "delivered"]] {
            let t = said(&[&FIRST[..], last].concat());
            assert!(t.contains(&may(1)), "sitting 1 is not named: {t}");
            assert!(!t.contains(&may(2)), "{t}");
        }
        // Two such runs, and one that delivered between them.
        let t = said(&[
            "started",
            "delivering",
            "started",
            "delivering",
            "delivered",
            "started",
            "delivering",
            "started",
        ]);
        assert!(t.contains(&may(1)) && t.contains(&may(3)), "{t}");
        assert!(!t.contains(&may(2)), "{t}");
        assert!(
            t.contains("Sitting 2 of this approval on this computer delivered"),
            "{t}"
        );
        // A run that delivered, or one that never began to, is not in doubt.
        for kinds in [
            &["started", "delivering", "delivered", "started"][..],
            &["started", "started"],
            &["started", "delivering"],
        ] {
            assert!(!said(kinds).contains("may have finished"), "{kinds:?}");
        }
    }
}
