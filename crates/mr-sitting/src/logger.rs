//! Logging terminals (spec §3.6): `tmux`, `screen` or a `script` ancestor.

use std::path::Path;

/// The first logging terminal found, in order: `TMUX` set and non-empty;
/// `STY` set and non-empty; a process named `script` among the ancestors
/// (`proc` is the `/proc` folder, `parent` the pid to start from, the
/// parent of this process).
pub fn detect(
    env: &dyn Fn(&str) -> Option<String>,
    proc: &Path,
    parent: u32,
) -> Option<&'static str> {
    let set = |k: &str| env(k).is_some_and(|v| !v.is_empty());
    if set("TMUX") {
        return Some("tmux");
    }
    if set("STY") {
        return Some("screen");
    }
    let mut pid = parent;
    // Pid 1 and anything that does not read end the walk.
    while pid > 1 {
        let dir = proc.join(pid.to_string());
        let comm = std::fs::read_to_string(dir.join("comm")).unwrap_or_default();
        if comm.trim_end_matches('\n') == "script" {
            return Some("script");
        }
        let stat = std::fs::read_to_string(dir.join("stat")).ok()?;
        // `pid (comm) state ppid ...`: comm may hold spaces and brackets.
        let after = stat.get(stat.rfind(')')? + 1..)?;
        pid = after.split_whitespace().nth(1)?.parse().ok()?;
    }
    None
}

/// ST-LOG-01.
pub fn warning(what: &str) -> String {
    format!(
        "warning: mr-sitting is running inside {what}, which can record everything shown here, seeds included: end it and start mr-sitting in a terminal of its own; mr-sitting goes on"
    )
}
