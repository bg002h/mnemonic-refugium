//! The published specification must be enough to read a plate: every text its
//! card sections lean on is in the tree or is named with the place and the
//! revision where a reader finds it (pre-release review 2026-12-25, I1).

fn design(name: &str) -> std::path::PathBuf {
    std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../design")).join(name)
}

/// Sections 3 to 5 (the card, decoding, epochs, rows, seats and the chain).
fn card_sections() -> String {
    let spec = std::fs::read_to_string(design("SPEC_refugium_mr1.md"))
        .expect("the mr1 spec")
        .replace("\r\n", "\n");
    let from = spec.find("\n## 3. ").expect("section 3");
    let to = spec.find("\n## 6. ").expect("section 6");
    spec[from..to].to_owned()
}

/// A specification named where the card is defined is one a reader has.
#[test]
fn spec_alone_named_specifications_are_published() {
    let text = card_sections();
    let mut missing = std::collections::BTreeSet::new();
    let mut seen = 0;
    for (at, _) in text.match_indices("SPEC_") {
        let end = text[at..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
            .map_or(text.len(), |n| at + n);
        let name = text[at..end].trim_end_matches('.');
        if name.ends_with(".md") {
            seen += 1;
            if !design(name).is_file() {
                missing.insert(name.to_owned());
            }
        }
    }
    assert!(seen > 0, "the scan found no name: it checks nothing");
    assert!(missing.is_empty(), "named, not published: {missing:?}");
}

/// The payload, its tags and its varint are md1's: section 3 says which text
/// defines them, where it is, and at the revision this workspace builds with.
#[test]
fn spec_alone_md1_text_is_named_at_the_pinned_revision() {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml"))
            .expect("the workspace manifest");
    let line = manifest
        .lines()
        .find(|l| l.starts_with("md-codec = "))
        .expect("the md-codec pin");
    let quoted = |key: &str| {
        let at = line.find(key).expect(key) + key.len();
        let len = line[at..].find('"').expect("the closing quote");
        &line[at..at + len]
    };
    let (git, rev) = (quoted("git = \""), quoted("rev = \""));
    let text = card_sections();
    for want in [git, rev, "bip/bip-mnemonic-descriptor.mediawiki"] {
        assert!(text.contains(want), "section 3 does not name {want}");
    }
}

/// What a reader says to a card of another version stands where the version is
/// defined, word for word as this release prints it.
#[test]
fn spec_alone_version_refusals_are_quoted() {
    use mr_codec::error::Error;
    let text = card_sections()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let unread = Error::UnknownVersion(2)
        .to_string()
        .replacen("version 2", "version <N>", 1);
    let disagree = Error::VersionDisagrees { outer: 1, inner: 2 }
        .to_string()
        .replacen("version 1", "version <A>", 1)
        .replacen("version 2", "version <B>", 1);
    for want in [unread, disagree] {
        assert!(text.contains(&want), "not in the text: {want}");
    }
}
