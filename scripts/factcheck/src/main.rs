//! Throwaway fact-check for design/SPEC_refugium_mr1.md (stress-test step 1).
//! Every line printed is a measurement; `CHECK` lines say PASS or FAIL
//! against the claim as the spec states it. Run: `cargo run`.

use std::str::FromStr;

use md_codec::bitstream::{BitReader, BitWriter};
use md_codec::tree::{Body, InternalKey};
use md_codec::use_site_path::{Alternative, UseSitePath};
use md_codec::{Descriptor, decode_md1_string, descriptor_to_template, encode_md1_string};
use miniscript::{Miniscript, Segwitv0, Tap};

static mut FAILS: u32 = 0;

fn check(name: &str, ok: bool, detail: impl std::fmt::Display) {
    println!("CHECK {} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
    if !ok {
        unsafe { FAILS += 1 };
    }
}

// Templates as `md encode --path bip48` (tr: m/48h/0h/0h/3h) emits them:
// template-only cards with an explicit shared origin, no fingerprints.
const CARDS: &[(&str, &str)] = &[
    ("A wsh or_d older(65535)", "md1pq2tvyyy4qqxpxpgnxjacqqqllls8smsd239tu8mw"),
    ("B wsh or_i after(1000000) height", "md1pqjtvyyy4qqxpx2v62rvqq7sjqrqskne622kjugtdu6"),
    ("C wsh or_d after(1800000000) time", "md1pqjtvyyy4qqxpxqcyy2v62nd45n5sqmmvmhvt63fmrc"),
    ("D tr NUMS older(10)/older(time 5)", "md1pqjtvyyyhqqxq3z5e55hqqqqqq5nxj5uqpqqqpgpyyflxu4zc4mm"),
    (
        "E wsh andor 3 locks",
        "md1ppjtvyyy4qqxp9gcygznsqqpn2sv5e5kmvqqmwaqfngcy2tnsqqqr7qnrj5xzypdlv5q",
    ),
    (
        "F wsh andor 14 keys 4 locks",
        "md1pr2tvyyy4qqxp9gcgsqjx3cqqqe4gx2v6xpz2emvqqmwaqv5e5vz9zd8qqqq8uqnx3sg4u6uqqqplqqgvu0pugne8hew",
    ),
];

fn with_chain(d: &Descriptor, c: u32) -> Descriptor {
    let mut m = d.clone();
    m.use_site_path = UseSitePath {
        multipath: Some(vec![
            Alternative { hardened: false, value: c },
            Alternative { hardened: false, value: c + 1 },
        ]),
        wildcard_hardened: false,
    };
    m
}

fn ladder(v: u32, s: u32) -> u32 {
    // Halve in the lock's own units: the low 16 bits, keeping the BIP 68 type flag.
    let flag = v & (1 << 22);
    flag | std::cmp::max(1, (v & 0xFFFF) >> s)
}

fn data_part(md1: &str) -> &str {
    &md1[3..md1.len() - 13]
}

fn symbols_of(bytes: &[u8], bits: usize) -> String {
    const A: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let mut r = BitReader::with_bit_limit(bytes, bits);
    let mut out = String::new();
    while r.remaining_bits() > 0 {
        let take = r.remaining_bits().min(5);
        let v = (r.read_bits(take).unwrap() as u8) << (5 - take);
        out.push(A[v as usize] as char);
    }
    out
}

fn main() {
    println!("# 1. Halving ladder (spec §5)");
    let mut all = true;
    for n in 0..=15u32 {
        all &= (65535u32 >> n) == (1u32 << (16 - n)) - 1;
    }
    check("floor(65535/2^n) == 2^(16-n)-1 for n=0..15", all, "16/16");
    let l: Vec<u32> = (0..=14).map(|s| ladder(65535, s)).collect();
    println!("ladder older(65535) slots 0..14: {l:?}");
    check(
        "ladder slots 0..14 reach 1 block (spec: '65535, 32767, … , 1')",
        l[14] == 1,
        format!("slot 14 = {} blocks; 1 is reached only at n=16 or via slot 15 (all open)", l[14]),
    );
    println!("older(12960) (BIP 388 example) slots 0..14: {:?}", (0..=14).map(|s| ladder(12960, s)).collect::<Vec<_>>());
    // Monotone f(v) = max(1, v>>s) => order never inverts. Exhaustive over v, s.
    let mut mono = true;
    for s in 0..=14 {
        for v in 1..65535u32 {
            if ladder(v + 1, s) < ladder(v, s) {
                mono = false;
            }
        }
    }
    check("max(1,floor(v/2^s)) monotone in v for all v<=65535, s<=14", mono, "exhaustive");
    let raw = 4194305u32 >> 1;
    check(
        "halving must act on the 16-bit value, not the raw u32",
        raw & (1 << 22) == 0 && ladder(4194305, 1) == (1 << 22) | 1,
        format!("raw 4194305>>1 = {raw} (type flag lost); in-units = {}", ladder(4194305, 1)),
    );
    println!("65535 blocks x 600 s = {:.1} days; 65535 x 512 s = {:.1} days", 65535.0 * 600.0 / 86400.0, 65535.0 * 512.0 / 86400.0);

    println!("\n# 2. Maximum epoch (spec §5)");
    let cap = (1u32 << 29) - 1;
    // c = 2*(32e+s), need c+1 <= cap.
    let max_e = ((cap - 1) / 2 - 31) / 32;
    check("max epoch = 8,388,607", max_e == 8_388_607, format!("computed {max_e}"));
    let c_max = 2 * (32 * max_e + 31);
    println!("member ({max_e},31): chains <{c_max};{}>", c_max + 1);

    println!("\n# 3. md-codec: members as ordinary md1 cards");
    let decoded: Vec<(&str, Descriptor)> =
        CARDS.iter().map(|(n, s)| (*n, decode_md1_string(s).expect(n))).collect();
    for (name, d) in &decoded {
        let base = encode_md1_string(d).unwrap();
        println!("{name}: {} data symbols (single-string cap 80); template {}", data_part(&base).len(), descriptor_to_template(d).unwrap());
        for c in [2u32, 64, c_max] {
            let m = with_chain(d, c);
            match encode_md1_string(&m) {
                Ok(s) => {
                    let back = decode_md1_string(&s).unwrap();
                    println!(
                        "  <{c};{}> encodes ({} data symbols), round-trip {}",
                        c + 1,
                        data_part(&s).len(),
                        back == m
                    );
                }
                Err(e) => println!("  <{c};{}> REFUSED: {e:?}", c + 1),
            }
        }
    }
    let d0 = &decoded[0].1;
    check(
        "md1 accepts <c;c+1> at the maximum member chain",
        encode_md1_string(&with_chain(d0, c_max)).is_ok(),
        format!("<{c_max};{}>", c_max + 1),
    );
    check(
        "md1 refuses chain 2^29 (varint cap)",
        encode_md1_string(&with_chain(d0, cap)).is_err(),
        format!("<{};{}>", cap, cap + 1),
    );
    // Liana-unspendable taproot (wire version 8) with a non-<0;1> use site.
    // `md encode --path m/48h/0h/0h/3h 'tr(UNSPENDABLE(liana),{multi_a(2,@0,@1),and_v(v:pk(@2),older(26280))})'`
    let liana = decode_md1_string("md1pqjtvyyyhqqxq79yqs3fnf2wqqqrx4q2jzksw89jdh7y").unwrap();
    assert!(matches!(liana.tree.body, Body::Tr { internal_key: InternalKey::LianaUnspendable, .. }));
    let l01 = encode_md1_string(&liana);
    let l23 = encode_md1_string(&with_chain(&liana, 2));
    check(
        "spec §5 'every member can be exported as an md1 card' holds for Liana-unspendable tr",
        l23.is_ok(),
        format!("<0;1>: {:?}; <2;3>: {:?}", l01.as_ref().map(|_| "ok"), l23.map(|_| "ok")),
    );
    // Rendering to a miniscript descriptor (rust-miniscript side) at a member chain.
    match md_codec::to_miniscript_descriptor_multipath(&with_chain(d0, 64)) {
        Ok(ms) => println!("rust-miniscript multipath render at <64;65> (no keys: expect key error): ok {ms}"),
        Err(e) => println!("rust-miniscript multipath render at <64;65>: {e:?} (template card has no xpubs)"),
    }

    println!("\n# 4. mr1 embedding (spec §3)");
    for (name, d) in &decoded {
        let md1 = encode_md1_string(d).unwrap();
        let (bytes, bits) = md_codec::encode_payload(d).unwrap();
        for (label, hdr_bits) in [("4-bit version only", 4usize), ("version+2 flags+delta_blocks 52560", 0)] {
            let mut w = BitWriter::new();
            if hdr_bits == 4 {
                w.write_bits(0b0001, 4);
            } else {
                w.write_bits(0b0001, 4);
                w.write_bits(0b10, 2);
                md_codec::varint::write_varint(&mut w, 52_560).unwrap();
            }
            let h = w.bit_len();
            let pad = (5 - h % 5) % 5;
            w.write_bits(0, pad);
            md_codec::bitstream::re_emit_bits(&mut w, &bytes, bits).unwrap();
            let total = w.bit_len();
            let mr = symbols_of(&w.into_bytes(), total);
            let dp = data_part(&md1);
            println!(
                "  {name} [{label}]: header {h}+{pad} pad bits = {} symbols; mr data {} symbols; md1 data verbatim at offset {}: {}",
                (h + pad) / 5,
                mr.len(),
                (h + pad) / 5,
                mr[(h + pad) / 5..].starts_with(dp)
            );
        }
    }
    // Chunked md1: a card over 80 data symbols has per-chunk headers, so its
    // characters are not one contiguous run.
    match md_codec::split(&decoded[5].1) {
        Ok(v) => println!("split() of card F yields {} string(s)", v.len()),
        Err(e) => println!("split() of card F: {e:?}"),
    }

    println!("\n# 5. Miniscript (BIP 379, rust-miniscript @ff4732e)");
    let seg = |s: &str| Miniscript::<String, Segwitv0>::from_str(s).map(|_| ()).map_err(|e| e.to_string());
    let tap = |s: &str| Miniscript::<String, Tap>::from_str(s).map(|_| ()).map_err(|e| e.to_string());
    for (frag, want_ok) in [
        ("and_v(v:pk(A),older(0))", false),
        ("and_v(v:pk(A),after(0))", false),
        ("and_v(v:pk(A),after(1))", true),
        ("and_v(v:pk(A),after(500000000))", true),
        ("and_v(v:pk(A),older(1))", true),
        ("and_v(v:pk(A),older(4194305))", true),
        ("and_v(v:pk(A),after(2147483647))", true),
        ("and_v(v:pk(A),after(2147483648))", false),
        ("and_v(v:pk(A),after(4294967295))", false),
    ] {
        let r = seg(frag);
        check(&format!("segwitv0 {frag} accepted={want_ok}"), r.is_ok() == want_ok, format!("{r:?}"));
    }
    let mix = "and_v(v:and_v(v:pk(A),after(100)),after(500000001))";
    let r = seg(mix);
    check("height+time after() in one path rejected (sane parse)", r.is_err(), format!("{r:?}"));
    let r = Miniscript::<String, Segwitv0>::from_str_insane(mix).map(|_| ());
    println!("  same, from_str_insane: {:?}", r.map_err(|e| e.to_string()));
    let r = seg("or_i(and_v(v:pk(A),after(100)),and_v(v:pk(B),after(500000001)))");
    check("height and time on DIFFERENT paths accepted", r.is_ok(), format!("{r:?}"));
    let r = seg("and_v(v:pk(A),older(65536))");
    println!("  older(65536) (bit 16 set, ignored by BIP 68 mask): miniscript {r:?}; md mint refuses via validate_relative_timelocks");
    let r = tap("and_v(v:pk(A),after(1))");
    check("tap after(1) accepted", r.is_ok(), format!("{r:?}"));

    println!("\n# 6. BIP 65 / 68 constants (rust-bitcoin 0.32)");
    check(
        "BIP 65 LOCK_TIME_THRESHOLD = 500,000,000",
        bitcoin::absolute::LOCK_TIME_THRESHOLD == 500_000_000,
        bitcoin::absolute::LOCK_TIME_THRESHOLD,
    );
    let t = bitcoin::Sequence::from_consensus((1 << 22) | 1).to_relative_lock_time();
    check("BIP 68 (1<<22)|1 = one 512-s unit", matches!(t, Some(bitcoin::relative::LockTime::Time(x)) if x.value() == 1), format!("{t:?}"));
    let t = bitcoin::Sequence::from_consensus(0x1_0000 | 5).to_relative_lock_time();
    println!("  sequence 0x10005 (bit 16 set) reads as {t:?} (mask 0xFFFF)");

    println!("\n# 7. Time-based after() headroom under the miniscript bound");
    let t0 = 1_800_000_000u64;
    let year = 31_557_600u64;
    let bound = (1u64 << 31) - 1;
    println!(
        "  after({t0}) + e*1y stays < 2^31 for e <= {}; spec's 2^32-1 bound would allow e <= {}",
        (bound - t0) / year,
        ((1u64 << 32) - 1 - t0) / year
    );
    let h0 = 900_000u64;
    println!("  after({h0}) + e*52560 stays < 500,000,000 for e <= {}", (499_999_999 - h0) / 52_560);

    println!("\nFAILS: {}", unsafe { FAILS });
}
