//! Quoting for the values that a printed command carries: one helper for
//! every value the holder gave, so a pasted line reads it back whole.

/// `s` single-quoted as one shell word, each `'` written `'\''`.
pub fn single_quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// A flag's value as one shell word: as it is when it holds only letters,
/// digits and `_./,:@+-=#`, else [`single_quoted`]. A path has its own rule
/// (§6h) on top of the same quoting.
pub fn word(value: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "_./,:@+-=#".contains(c);
    if !value.is_empty() && !value.starts_with('#') && value.chars().all(plain) {
        value.to_owned()
    } else {
        single_quoted(value)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{single_quoted, word};

    /// `sh` and `bash` read each pasted word back as the one value it was.
    #[test]
    fn a_shell_word_is_read_back_whole() {
        let values = ["O'Brien", "a b", "$HOME", "a;id", "`id`", "#x", ""];
        for value in values {
            for printed in [word(value), single_quoted(value)] {
                for shell in ["sh", "bash"] {
                    let back = std::process::Command::new(shell)
                        .args(["-c", &format!("printf '%s|' {printed}")])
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
