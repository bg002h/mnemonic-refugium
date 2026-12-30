//! Logging terminals (spec §3.6): `tmux`, `screen`, `zellij`, `asciinema`, or one of the programs
//! `script`, `zellij` and `asciinema` among the ancestors.

use std::path::Path;

/// The first logging terminal found, in order: `TMUX`, `STY`, `ZELLIJ`,
/// `ASCIINEMA_SESSION` or `ASCIINEMA_REC` set and non-empty; a process
/// named `script`, `zellij` or `asciinema` among the ancestors (`proc` is
/// the `/proc` folder, `parent` the pid to start from, the parent of this
/// process).
pub fn detect(
    env: &dyn Fn(&str) -> Option<String>,
    proc: &Path,
    parent: u32,
) -> Option<&'static str> {
    for (var, what) in [
        ("TMUX", "tmux"),
        ("STY", "screen"),
        ("ZELLIJ", "zellij"),
        ("ASCIINEMA_SESSION", "asciinema"),
        ("ASCIINEMA_REC", "asciinema"),
    ] {
        if env(var).is_some_and(|v| !v.is_empty()) {
            return Some(what);
        }
    }
    let mut pid = parent;
    // Pid 1 and anything that does not read end the walk.
    while pid > 1 {
        let dir = proc.join(pid.to_string());
        let comm = std::fs::read_to_string(dir.join("comm")).unwrap_or_default();
        let comm = comm.trim_end_matches('\n');
        if let Some(what) = ["script", "zellij", "asciinema"]
            .into_iter()
            .find(|w| *w == comm)
        {
            return Some(what);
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

#[cfg(test)]
mod tests {
    /// E-SIT-96: the program among the ancestors, whatever its depth; no other name.
    #[test]
    fn ms_logger_ancestors() {
        let proc = tempfile::tempdir().unwrap();
        let put = |pid: u32, comm: &str, parent: u32| {
            let dir = proc.path().join(pid.to_string());
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("comm"), format!("{comm}\n")).unwrap();
            std::fs::write(
                dir.join("stat"),
                format!("{pid} ({comm}) S {parent} 1 1 0\n"),
            )
            .unwrap();
        };
        put(9, "bash", 7);
        for (comm, want) in [
            ("script", Some("script")),
            ("zellij", Some("zellij")),
            ("asciinema", Some("asciinema")),
            ("a script) x", None),
            ("scripted", None),
        ] {
            put(7, comm, 1);
            assert_eq!(super::detect(&|_| None, proc.path(), 9), want, "{comm}");
        }
        // The environment comes first, and an empty value counts for nothing.
        put(7, "script", 1);
        let env = |k: &str| (k == "ZELLIJ").then(|| "0".to_owned());
        assert_eq!(super::detect(&env, proc.path(), 9), Some("zellij"));
        let env = |k: &str| (k == "ZELLIJ").then(String::new);
        assert_eq!(super::detect(&env, proc.path(), 9), Some("script"));
    }
}
