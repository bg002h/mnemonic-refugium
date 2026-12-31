//! M1 scaffold rows: the md-codec dependency pin and the md-codec API mr uses.
//!
//! TRACE rows `m1_scaffold_md_codec_pin` (spec §8 "New repo
//! `mnemonic-refugium`, depending on md-codec") and
//! `m1_scaffold_md_codec_public_api` (spec §9 Q36).

use std::path::PathBuf;

/// descriptor-mnemonic bf2a27a (md-codec 0.55.0: md1 field 0x06, each key with
/// its parent fingerprint; one rule for two keys that give one public key; the
/// wallet tie; md1 version 1; the `authoring` module, the 0.48.6
/// placeholder-order fix, bug hunt X7, and plan P0 `chunk::split_unadmitted`
/// from 0.48.4).
const MD_CODEC_REV: &str = "bf2a27a24feb7029cf01bf31a7acc233f498b292";
/// descriptor-mnemonic's `[patch.crates-io] miniscript` rev.
const MINISCRIPT_REV: &str = "ff4732e5f75aa555682343cb180fa72ee3e8e9d5";

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The `[[package]]` block of `Cargo.lock` whose `name` is `name`.
fn lock_blocks(lock: &str, name: &str) -> Vec<String> {
    lock.split("[[package]]")
        .filter(|b| b.contains(&format!("name = \"{name}\"\n")))
        .map(str::to_owned)
        .collect()
}

#[test]
fn m1_scaffold_md_codec_pin() {
    let root = workspace_root();
    // Line endings are normalised, so a checkout that converts to CRLF (a
    // Windows runner without `.gitattributes` in force) still matches.
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap().replace("\r\n", "\n");
    let manifest = read(root.join("Cargo.toml"));
    let lock = read(root.join("Cargo.lock"));

    // The manifest names md-codec by git + full rev, and repeats md's
    // miniscript patch (md-codec's own [patch] does not reach this workspace).
    let md_line = manifest
        .lines()
        .find(|l| l.starts_with("md-codec"))
        .expect("workspace Cargo.toml declares md-codec");
    assert!(
        md_line.contains("git = \"https://github.com/bg002h/descriptor-mnemonic\"")
            && md_line.contains(&format!("rev = \"{MD_CODEC_REV}\"")),
        "md-codec must be a git dependency at the full P0 rev: {md_line}"
    );
    let patch = manifest
        .split("[patch.crates-io]")
        .nth(1)
        .expect("workspace Cargo.toml has [patch.crates-io]");
    assert!(
        patch.contains(&format!(
            "miniscript = {{ git = \"https://github.com/rust-bitcoin/rust-miniscript\", rev = \"{MINISCRIPT_REV}\" }}"
        )),
        "miniscript patch must match descriptor-mnemonic's rev"
    );

    // The lock resolves exactly one md-codec, 0.55.0 at that rev, and exactly
    // one miniscript, the patched git rev (no registry miniscript sneaks in).
    let md = lock_blocks(&lock, "md-codec");
    assert_eq!(md.len(), 1, "exactly one md-codec in Cargo.lock");
    assert!(md[0].contains("version = \"0.55.0\""), "{}", md[0]);
    assert!(
        md[0].contains(&format!(
            "source = \"git+https://github.com/bg002h/descriptor-mnemonic?rev={MD_CODEC_REV}#{MD_CODEC_REV}\""
        )),
        "{}",
        md[0]
    );
    let ms = lock_blocks(&lock, "miniscript");
    assert_eq!(ms.len(), 1, "exactly one miniscript in Cargo.lock");
    assert!(
        ms[0].contains(&format!(
            "source = \"git+https://github.com/rust-bitcoin/rust-miniscript?rev={MINISCRIPT_REV}#{MINISCRIPT_REV}\""
        )),
        "{}",
        ms[0]
    );

    // The committed vendor/ tree carries that md-codec.
    assert!(
        root.join("vendor/md-codec/Cargo.toml").exists(),
        "vendor/md-codec is committed"
    );
    let vendored = read(root.join("vendor/md-codec/Cargo.toml"));
    assert!(vendored.contains("version = \"0.55.0\""));
    assert!(root.join("vendor/md-codec/src/chunk.rs").exists());
    let chunk = read(root.join("vendor/md-codec/src/chunk.rs"));
    assert!(chunk.contains("pub fn split_unadmitted("));
}

/// Compile-time check that every md-codec item mr relies on stays public with
/// the signature mr uses (spec §9 Q36; plan §1). A removed or re-typed item
/// breaks the build of this test, not a later phase.
#[test]
#[allow(clippy::type_complexity)]
fn m1_scaffold_md_codec_public_api() {
    use bitcoin::Network;
    use bitcoin::bip32::Xpub;
    use md_codec::bitstream::{BitReader, BitWriter};
    use md_codec::varint::{read_varint, write_varint};
    use md_codec::{Descriptor, Error, Header, OriginPath, PathComponent, PathDecl, PathDeclPaths};

    // §9 Q36: the path-rebuilding API.
    fn _types(_: Header, _: PathDecl, _: PathDeclPaths, _: OriginPath, _: PathComponent) {}
    let _: fn(&mut BitWriter, u32) -> Result<(), Error> = write_varint;
    let _: for<'a, 'b> fn(&'a mut BitReader<'b>) -> Result<u32, Error> = read_varint;
    let _: fn(&Header, &mut BitWriter) = Header::write;
    let _: for<'a, 'b> fn(&'a mut BitReader<'b>) -> Result<Header, Error> = Header::read;
    let _: for<'a, 'b> fn(&'a mut BitReader<'b>, bool) -> Result<PathDecl, Error> = PathDecl::read;
    let _: fn(&PathDecl, &mut BitWriter) -> Result<(), Error> = PathDecl::write;

    // Plan §1 / D3: the BCH plumbing mr's string layer wraps.
    let _: fn(&[u8]) -> u128 = md_codec::bch::polymod_run;
    let _: fn(&str) -> Vec<u8> = md_codec::bch::hrp_expand;
    let _: [u128; 5] = md_codec::bch::GEN_REGULAR;
    let _: fn(u128, usize) -> Option<(Vec<usize>, Vec<u8>)> =
        md_codec::bch_decode::decode_regular_errors;

    // Plan §1: the unadmitted payload routes (spec Q17) and decode.
    let _: fn(&Descriptor) -> Result<(Vec<u8>, usize), Error> = md_codec::encode_payload_unadmitted;
    let _: fn(&[u8], usize) -> Result<String, Error> = md_codec::codex32::wrap_payload;
    let _: fn(&[u8], usize) -> Result<Descriptor, Error> = md_codec::decode_payload;
    let _: fn(&Descriptor) -> Result<Vec<String>, Error> = md_codec::split_unadmitted;
    let _: fn(&Descriptor) -> Result<Vec<String>, Error> = md_codec::chunk::split_unadmitted;

    // Plan D4 / D11: template text and the Liana unspendable key.
    let _: fn(&str) -> Result<Descriptor, md_codec::descriptor_route::RouteError> =
        md_codec::descriptor_route::descriptor_from_text;
    let _: fn(&[[u8; 33]], Network) -> Xpub = md_codec::nums::liana_unspendable_xpub;
    let _ = Descriptor::derive_address;

    // And one behavioural smoke check: the varint pair round-trips.
    let mut w = BitWriter::new();
    write_varint(&mut w, 1_260_000).unwrap();
    let bits = w.bit_len();
    let bytes = w.into_bytes();
    let mut r = BitReader::with_bit_limit(&bytes, bits);
    assert_eq!(read_varint(&mut r).unwrap(), 1_260_000);
}
