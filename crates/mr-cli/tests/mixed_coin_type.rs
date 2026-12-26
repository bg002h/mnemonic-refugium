//! The coin-type warning on a set whose origin paths carry both coin types
//! (errata E118): it was given only when every path carried the same one.
//! Synthetic test seeds only; the mainnet run moves no coins. Each test is
//! one TRACE row (its name is the row's).

use std::process::Output;

use mr_codec::Network;

use crate::m13b_common::{self, Paths, Up};

/// An owner with an heir on a height lock.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

const SEAT_1: &str = "warning: seat @1's origin path carries coin type 1' (signet, testnet and regtest), but --network is main: the card keeps the path as written and gives main keys and addresses";

fn at(paths: &[&str], network: Network) -> Up {
    let mut up = Up::new(OH);
    up.network = network;
    up.tip = (900_000, 1_760_000_000);
    up.paths = Paths::Divergent(paths.iter().map(|p| p.parse().expect("path")).collect());
    up
}

/// The stderr lines about a coin type.
fn coin_lines(o: &Output) -> Vec<String> {
    let e = String::from_utf8(o.stderr.clone()).expect("utf-8");
    assert_eq!(o.status.code(), Some(0), "{e}");
    e.lines()
        .filter(|l| l.contains("coin type"))
        .map(str::to_owned)
        .collect()
}

fn decode(card: &[String], network: &[&str]) -> Output {
    let mut a = vec!["decode".to_owned()];
    a.extend(card.iter().cloned());
    a.extend(network.iter().map(|s| (*s).to_owned()));
    crate::m11_common::mr(&a)
}

/// TRACE `mixed_coin_type_names_the_seat`: `upgrade` and the verbs that read
/// its card warn once, naming the seat, and refuse nothing, with and without
/// `--network main`; on a test network the other seat is the odd one.
#[test]
fn mixed_coin_type_names_the_seat() {
    let up = at(&["m/48'/0'/0'/2'", "m/48'/1'/0'/2'"], Network::Main);
    let o = up.run();
    assert_eq!(coin_lines(&o), [SEAT_1]);
    let card = m13b_common::card_of(&o);
    assert_eq!(coin_lines(&decode(&card, &["--network", "main"])), [SEAT_1]);
    assert_eq!(coin_lines(&decode(&card, &[])), [SEAT_1]);
    assert_eq!(
        coin_lines(&decode(&card, &["--network", "signet"])),
        [
            "warning: seat @0's origin path carries coin type 0' (mainnet), but --network is signet: the card keeps the path as written and gives signet keys and addresses"
        ]
    );
}

/// TRACE `mixed_coin_type_several_seats`: one line for each odd seat, in
/// seat order, from `upgrade` and from `decode`.
#[test]
fn mixed_coin_type_several_seats() {
    let mut up = Up::new("wsh(multi(2,@0,@1,@2))");
    up.network = Network::Main;
    up.tip = (900_000, 1_760_000_000);
    up.paths = Paths::Divergent(
        ["m/48'/1'/0'/2'", "m/48'/0'/0'/2'", "m/48'/1'/1'/2'"]
            .iter()
            .map(|p| p.parse().expect("path"))
            .collect(),
    );
    let want = [SEAT_1.replace("@1", "@0"), SEAT_1.replace("@1", "@2")];
    let o = up.run();
    assert_eq!(coin_lines(&o), want);
    let card = m13b_common::card_of(&o);
    assert_eq!(coin_lines(&decode(&card, &[])), want);
}

/// TRACE `mixed_coin_type_controls`: a set at one coin type keeps its line;
/// a path whose purpose has no coin type is never named; the run's own coin
/// type beside such a path warns of nothing.
#[test]
fn mixed_coin_type_controls() {
    let uniform = coin_lines(&at(&["m/48'/1'/0'/2'", "m/48'/1'/1'/2'"], Network::Main).run());
    assert_eq!(uniform.len(), 1, "{uniform:?}");
    assert!(
        uniform[0].starts_with(
            "warning: the md1 card's origin paths carry coin type 1' (signet, testnet and regtest), but --network is main:"
        ),
        "{uniform:?}"
    );
    let none = coin_lines(&at(&["m/48'/0'/0'/2'", "m/45'/1'/0'/2'"], Network::Main).run());
    assert!(none.is_empty(), "{none:?}");
}

/// TRACE `mixed_coin_type_printed_lines_run`: a printed `mk encode` or `md
/// descriptor` line whose path has the other network's coin type ends with
/// the flag that `mk` and `md` ask for, and runs as printed; every other line
/// is without it, and runs too.
#[test]
fn mixed_coin_type_printed_lines_run() {
    use crate::jf8_b_advice::{commands, follow};
    use crate::jf8_pr64::{md_line, run_md};
    const FLAG: &str = " --accept-coin-type-mismatch";
    for (paths, network, odd) in [
        (
            ["m/48'/0'/0'/2'", "m/48'/1'/0'/2'"],
            Network::Main,
            [false, true],
        ),
        (
            ["m/48'/0'/0'/2'", "m/48'/0'/1'/2'"],
            Network::Main,
            [false, false],
        ),
        (
            ["m/48'/1'/0'/2'", "m/45'/0'/0'/2'"],
            Network::Signet,
            [false, false],
        ),
        (
            ["m/84'/0'/0'", "m/270028'/0'/1'"],
            Network::Signet,
            [true, true],
        ),
    ] {
        // Seat 1 keyed or not: the kit names each plate, and an heir's bag
        // names the one that the md1 keys.
        for keyed in [vec![], vec![1]] {
            // Two people: each kit gives the other seat's check value.
            let mut up = at(&paths, network).roles(&["alice=creator:A", "bob=cosigner:B"]);
            up.keyed = keyed.clone();
            let o = up.run();
            crate::m13a_common::ok(&o);
            let text = String::from_utf8(o.stdout.clone()).expect("utf-8");
            let (mut plates, mut seen) = (vec![None, None], 0);
            for c in commands(&text).into_iter().filter(|c| c.contains("--xpub")) {
                let Some(i) =
                    (0..2).find(|i| c.contains(&format!("--origin-path \"{}\"", paths[*i])))
                else {
                    assert!(c.contains("\"PATH\"") && !c.contains(FLAG), "{c}");
                    continue;
                };
                seen += 1;
                assert_eq!(c.ends_with(FLAG), odd[i], "{c}");
                plates[i] = Some(follow(&c));
            }
            assert!(seen > 0, "no `mk encode` line: {text}");
            if !keyed.is_empty() {
                continue;
            }
            // The member's own line, for the plates just made.
            let mut a = vec!["member".to_owned()];
            a.extend(m13b_common::card_of(&o));
            a.extend(
                ["--network", network.as_str(), "--epoch", "0", "--slot", "0"].map(str::to_owned),
            );
            a.extend(["--height", "900000", "--time", "1760000000"].map(str::to_owned));
            // The kit's values tie each plate to the wallet.
            for x in text
                .split('`')
                .filter(|x| x.starts_with("--seat-check ") && x.contains("=sc:"))
            {
                a.extend(x.split(' ').map(str::to_owned));
            }
            a.extend(["--as", "md1", "--keys"].map(str::to_owned));
            for p in plates {
                a.extend(p.expect("a plate").split(' ').map(str::to_owned));
            }
            let m = crate::m11_common::mr(&a);
            let line = md_line(&m).unwrap_or_else(|| {
                panic!(
                    "no `md descriptor` line: {}",
                    String::from_utf8_lossy(&m.stderr)
                )
            });
            assert_eq!(line.ends_with(FLAG), odd[0] || odd[1], "{line}");
            let (rc, desc) = run_md(&line);
            assert_eq!(rc, 0, "{line}: {desc}");
        }
    }
    // A card that holds every key prints the short line.
    let mut up = at(&["m/48'/0'/0'/2'", "m/48'/1'/0'/2'"], Network::Main);
    up.keyed = vec![0, 1];
    let o = up.run();
    crate::m13a_common::ok(&o);
    let mut a = vec!["member".to_owned()];
    a.extend(m13b_common::card_of(&o));
    a.extend(
        [
            "--network",
            "main",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--height",
            "900000",
            "--time",
            "1760000000",
            "--as",
            "md1",
        ]
        .map(str::to_owned),
    );
    let line = md_line(&crate::m11_common::mr(&a)).expect("the line");
    assert!(line.ends_with(FLAG), "{line}");
    assert_eq!(run_md(&line).0, 0, "{line}");
    // A later card's line for a key whose record the run lacks: the flag
    // stands after `--untied`, inside the command.
    use mr_codec::chain_text::{ChainKeyName, KeySource, chain_key_copy_or_mint};
    let path: bitcoin::bip32::DerivationPath = "m/48'/1'/0'/2'".parse().expect("path");
    let coin = mr_codec::network::coin_flag([&path], bitcoin::NetworkKind::Main);
    let name = ChainKeyName {
        seat: 1,
        letter: 1,
        round: 0,
    };
    let text = chain_key_copy_or_mint(
        &name,
        "0011223344556677",
        "--privacy-preserving",
        "m/48'/1'/0'/2'",
        coin,
        KeySource::Seed(1),
        &["alice".to_owned()],
    );
    let c = commands(&text).pop().expect("the command");
    assert!(c.ends_with(&format!(" --untied{FLAG}")), "{c}");
    follow(&c.replace("XPUB", &up.xpub(1).to_string()));
}
