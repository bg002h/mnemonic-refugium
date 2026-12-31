//! Quoting for the values that a printed command carries: one helper for
//! every value the holder gave, so a pasted line reads it back whole.

/// `s` single-quoted as one shell word, each `'` written `'\''`.
pub fn single_quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// A flag's value as one shell word: as it is when it holds only letters,
/// digits and `_./,:@+-=` and does not begin with `=` (which `zsh` reads as
/// a command to look up), else [`single_quoted`]. A path has its own rule
/// (§6h) on top of the same quoting.
pub fn word(value: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "_./,:@+-=".contains(c);
    if !value.is_empty() && !value.starts_with('=') && value.chars().all(plain) {
        value.to_owned()
    } else {
        single_quoted(value)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{single_quoted, word};

    /// `sh`, `bash` and, where it is installed, `zsh` with `extendedglob`
    /// read each pasted word back as the one value it was.
    #[test]
    fn a_shell_word_is_read_back_whole() {
        let values = [
            "O'Brien",
            "a b",
            "$HOME",
            "a;id",
            "`id`",
            "#x",
            "",
            "alice=creator:A#73c5da0a",
            "@1=1",
            "=x",
            "a\nb",
        ];
        let zsh = std::process::Command::new("zsh")
            .args(["-f", "-c", ":"])
            .status()
            .is_ok();
        let mut shells: Vec<(&str, &[&str])> = vec![("sh", &["-c"]), ("bash", &["-c"])];
        if zsh {
            shells.push(("zsh", &["-f", "-o", "extendedglob", "-c"]));
        }
        for value in values {
            for printed in [word(value), single_quoted(value)] {
                for &(shell, args) in &shells {
                    let back = std::process::Command::new(shell)
                        .args(args)
                        .arg(format!("printf '%s|' {printed}"))
                        .output()
                        .unwrap();
                    assert_eq!(
                        String::from_utf8_lossy(&back.stdout),
                        format!("{value}|"),
                        "{shell}: {printed}"
                    );
                }
            }
        }
    }
}
