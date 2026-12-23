//! Secret M/N batch B1 (secmn-mr-1): `w1-build-payload-debug-ms1`.

use mr_codec::sitting::payload::{Payload, Plate};
use zeroize::Zeroizing;

#[test]
fn w1_build_payload_debug_ms1() {
    let ms1 = "ms10leetsllhdmn9m42vcsamx24zrxgs3qrl7ahwvhw4fnzrhve25gvezzyqqtum9pgv99ycma";
    let p = Payload {
        network: "signet".to_owned(),
        plate: Plate::Root(1),
        title: "TEST".to_owned(),
        ms1: Zeroizing::new(ms1.to_owned()),
    };
    let shown = format!("{p:?} {:#?}", Some(&p));
    assert!(!shown.contains(ms1), "Debug prints the ms1: {shown}");
    assert!(!shown.contains("ms10leet"), "Debug prints part of the ms1");
    assert!(shown.contains("<redacted>"), "Debug marks the ms1: {shown}");
    assert!(shown.contains("signet"), "Debug keeps the other fields");
}
