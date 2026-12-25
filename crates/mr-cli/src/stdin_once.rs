//! stdin is read once (SPEC_constellation_cli_uniformity §6j J2) and an
//! `export --heir-file` is never one of its input files (§6j J8): the argv
//! checks of FIX stdio contract D4 and D8, made in `seeds_from_stdin` before
//! anything is read. Both read the command line only; they print flag names
//! and positions, never an argument's text.

use crate::Command;
use crate::common::Failure;

/// One flag that reads stdin, by its place text as `mr` names it.
pub(crate) struct Reader {
    /// The place, as printed (for example `` `--keys-file` ``).
    place: String,
    /// Whether it reads the whole text (to the end of input), not a line.
    whole: bool,
}

impl Reader {
    fn whole(place: impl Into<String>) -> Reader {
        Reader {
            place: place.into(),
            whole: true,
        }
    }

    fn line(place: impl Into<String>) -> Reader {
        Reader {
            place: place.into(),
            whole: false,
        }
    }
}

/// A `<n>` (or letter) as the holder gave it, for a place text.
fn key_text(v: &str) -> &str {
    v.split_once('=').map_or(v, |(k, _)| k).trim()
}

/// The stdin readers a command line names, in D4's list order: `--seeds`,
/// `--seeds-file` 1, 2, …, `--root`, `--root-record`, `--shapes`, `--slots`,
/// `--keys-file`, `--seat-lines`, `--passphrase <n>`, `--passphrase-stdin
/// <n>`, `--passphrase-file <n>`.
pub(crate) fn readers(c: &Command) -> Vec<Reader> {
    let dash = |p: &std::path::Path| p.as_os_str() == "-";
    let mut v = Vec::new();
    let (seeds, keys_file, passphrase): (&crate::seat::SeedArgs, _, &[String]) = match c {
        Command::Create(a) => (&a.seeds, &a.keys.keys_file, &a.passphrase),
        Command::Upgrade(a) => (&a.seeds, &a.keys.keys_file, &a.passphrase),
        Command::Verify(a) => (&a.seeds, &a.keys.keys_file, &[]),
        Command::Member(a) => (&a.seeds, &a.keys.keys_file, &[]),
        Command::Address(a) => (&a.seeds, &a.keys.keys_file, &[]),
        Command::Export(a) => (&a.seeds, &a.keys.keys_file, &[]),
        _ => return v,
    };
    if !seeds.seeds.is_empty() {
        v.push(Reader::line("`--seeds`"));
    }
    for (i, p) in seeds.seeds_file.iter().enumerate() {
        if dash(p) {
            v.push(Reader::whole(format!("`--seeds-file` {}", i + 1)));
        }
    }
    if let Command::Create(a) = c {
        for r in &a.root {
            if r == "-" {
                v.push(Reader::line("`--root`"));
            }
        }
        if a.root_record.as_deref().is_some_and(dash) {
            v.push(Reader::whole("`--root-record`"));
        }
        if a.shapes.as_deref().is_some_and(dash) {
            v.push(Reader::whole("`--shapes`"));
        }
    }
    let slots = match c {
        Command::Create(a) => a.slots.as_deref(),
        Command::Upgrade(a) => a.slots.as_deref(),
        _ => None,
    };
    if slots.is_some_and(dash) {
        v.push(Reader::whole("`--slots`"));
    }
    if keys_file.as_deref().is_some_and(dash) {
        v.push(Reader::whole("`--keys-file`"));
    }
    if let Command::Verify(a) = c {
        if a.seat_lines.as_deref() == Some("-") {
            v.push(Reader::whole("`--seat-lines`"));
        }
    }
    for p in passphrase {
        if p.split_once('=').is_some_and(|(_, rest)| rest == "-") {
            v.push(Reader::line(format!("`--passphrase {}`", key_text(p))));
        }
    }
    let (stdin, file): (&[String], &[String]) = match c {
        Command::Verify(a) => (&a.passphrase_stdin, &a.passphrase_file),
        Command::Member(a) => (&a.passphrase_stdin, &a.passphrase_file),
        Command::Address(a) => (&a.passphrase_stdin, &a.passphrase_file),
        Command::Export(a) => (&a.passphrase_stdin, &a.passphrase_file),
        _ => (&[], &[]),
    };
    for p in stdin {
        v.push(Reader::line(format!("`--passphrase-stdin {}`", p.trim())));
    }
    for p in file {
        if p.split_once('=').is_some_and(|(_, rest)| rest == "-") {
            v.push(Reader::line(format!("`--passphrase-file {}`", key_text(p))));
        }
    }
    v
}

/// D4: a command with at least one whole-text reader and at least two readers
/// in all is refused (exit 64). A is the first whole-text reader and B the
/// first other reader, printed in list order. B a line reader takes no file,
/// so the advice is then to give A a file in place of `-`; else §6j's.
pub(crate) fn refuse_two(readers: &[Reader]) -> Result<(), Failure> {
    let Some(a) = readers.iter().position(|r| r.whole) else {
        return Ok(());
    };
    let Some(b) = (0..readers.len()).find(|i| *i != a) else {
        return Ok(());
    };
    if readers.len() > 2 {
        let names = readers
            .iter()
            .map(|r| r.place.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let advice = if readers.iter().all(|r| r.whole) {
            "Give files to all but one of them.".to_owned()
        } else {
            let files = readers
                .iter()
                .filter(|r| r.whole)
                .map(|r| r.place.as_str())
                .collect::<Vec<_>>();
            format!(
                "Give {} a file each instead of `-`, leaving stdin for the questions.",
                mr_codec::seeds::and_list(&files)
            )
        };
        return Err(Failure::usage(format!(
            "{names} read stdin, and stdin can be read once. {advice}"
        )));
    }
    let (first, second) = (a.min(b), a.max(b));
    let advice = if readers[b].whole {
        "Give `-` to one of them and a file to the other.".to_owned()
    } else if readers[a].place.starts_with("`--seeds-file` ") {
        crate::common::SEED_LINES_REMEDY.to_owned()
    } else {
        format!("Give {} a file in place of `-`.", readers[a].place)
    };
    Err(Failure::usage(format!(
        "{} and {} both read stdin, and stdin can be read once. {advice}",
        readers[first].place, readers[second].place
    )))
}

/// D8's inputs of an `export`: its `--heir-file` path and each input file (a
/// `-` is stdin, never a file), each with its place text, in order:
/// `--keys-file`, each `--seeds-file`, each `--passphrase-file`.
pub(crate) fn heir_inputs(
    c: &Command,
) -> Option<(std::path::PathBuf, Vec<(String, std::path::PathBuf)>)> {
    let Command::Export(a) = c else {
        return None;
    };
    let heir = a.heir_file.clone()?;
    let mut v = Vec::new();
    if let Some(p) = a.keys.keys_file.as_deref().filter(|p| p.as_os_str() != "-") {
        v.push(("`--keys-file`".to_owned(), p.to_path_buf()));
    }
    for (i, p) in a.seeds.seeds_file.iter().enumerate() {
        if p.as_os_str() != "-" {
            v.push((format!("`--seeds-file` {}", i + 1), p.clone()));
        }
    }
    for p in &a.passphrase_file {
        if let Some((_, path)) = p.split_once('=').filter(|(_, path)| *path != "-") {
            v.push((
                format!("`--passphrase-file {}`", key_text(p)),
                std::path::PathBuf::from(path),
            ));
        }
    }
    Some((heir, v))
}

/// D8: the first input that is the `--heir-file` path's file is refused
/// (exit 8), before anything is read.
pub(crate) fn refuse_heir_is_input(
    heir: &std::path::Path,
    inputs: &[(String, std::path::PathBuf)],
) -> Result<(), Failure> {
    for (place, path) in inputs {
        if crate::export::heir_same_file(heir, path) {
            return Err(Failure::refused(format!(
                "the `--heir-file` path is the file {place} reads: give another path with `--heir-file`"
            )));
        }
    }
    Ok(())
}
