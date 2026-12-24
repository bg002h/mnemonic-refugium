//! The `mr verify … "HEIR_RECORD"` command that `verify`, `member` and
//! `address` print for a sealed heir's seat runs as printed: it names the
//! card's network off mainnet.

use crate::fj1_common::{fill, span_args};
use crate::m11_common::*;
use crate::m12_common::MULTI;
use mr_codec::Network;
use std::process::Output;

/// Runs the heir's command `o` printed for `fx`, seat @0 this kit's seed,
/// seat @1 its plate and seat @2 the heir's.
fn run_printed(fx: &Fx, o: &Output) -> Output {
    let text = all(o);
    let line = text
        .lines()
        .find(|l| l.contains("HEIR_RECORD"))
        .unwrap_or_else(|| panic!("no heir command in:\n{text}"));
    let at = line.find("HEIR_RECORD\"`").expect("the command's end");
    let from = line[..at].rfind("`mr verify ").expect("the command");
    // `verify`'s gloss goes on after KIT_SEEDS: "KIT_SEEDS; HEIR_RECORD the …".
    let words: Vec<String> = span_args(&line[from..], "mr verify ")
        .into_iter()
        .map(|w| match w.split_once(';') {
            Some(("KIT_SEEDS", _)) => "KIT_SEEDS".to_owned(),
            _ => w,
        })
        .collect();
    mr(&fill(
        &words,
        &[
            ("MR1_CARD", fx.strings()),
            ("KIT_SEEDS", vec![seeds_arg(&[&fx.owners[0]])]),
            ("KIT_PLATES", vec![fx.plate(1)]),
            ("HEIR_RECORD", vec![fx.record(2)]),
        ],
    ))
}

#[test]
fn heir_command_runs_as_printed() {
    for network in [Network::Signet, Network::Testnet, Network::Main] {
        let fx = Fx::new(MULTI).network(network);
        let plates: Vec<String> = (0..3).map(|i| fx.plate(i)).collect();
        let net = network.to_string();
        let keys: [&str; 6] = [
            "--network",
            &net,
            "--keys",
            &plates[0],
            &plates[1],
            &plates[2],
        ];
        let o = mr(&args("verify", &fx.strings(), &keys));
        code(&o, 0);
        code(&run_printed(&fx, &o), 0);
        for verb in ["address", "member"] {
            let mut v = keys.to_vec();
            v.extend(["--height", "900000", "--time", "1749571767"]);
            v.extend(["--epoch", "0", "--slot", "0"]);
            if verb == "address" {
                v.extend(["--index", "0"]);
            }
            let o = mr(&args(verb, &fx.strings(), &v));
            code(&o, 2);
            code(&run_printed(&fx, &o), 0);
        }
    }
}
