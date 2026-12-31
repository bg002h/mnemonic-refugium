//! Key plates (`mk1`) whose path is written in the short form.
//!
//! The plates below are of the two public test keys that `api_parity` uses
//! (signet, seats 0 and 1 of `owner-heir`), cut with that wallet's tie,
//! `55269b14`: long as `mk encode` 0.24.0 prints them, short as mk-codec
//! writes the same cards with the path in one byte (`0x60` and `0x61`).

use crate::m11_common::{args, code, err, mr, out};

const LONG_0: &str = "mk1pppf4dpqpcq42f5mzjdx5fvqlcpue0vssqygrqyqsqygpqyqsqyqgdv8eutaeecz7qknq3hrhwuhnmh73lskjz9v2ghy7rpmzutcucy57627 mk1pppf4dppgwfe0xylqnymu87dk285xpcr597g4eyzh29tyvrw9ejqgqhkrlw43s0dmzrjhavp078mwhgwft5s56ks9yxxaz0jljm740axm";
const LONG_1: &str = "mk1ppr2dfpqpcq42f5mz3wn3qmklcpue0vssqygrqyqsqygrqyqsqyqgdv8eucqhdw0x6u65620g08tmhcu86w4a6jz8xu7jeqvfch5jppuc9sa mk1ppr2dfpp9fq27ft6c2shapn4vlvfgzszmv90fvh5r8gzfckx099fg9pwrdc7szuznkqum7msg7m4pgqsmv334x5muqca7p029q7sl32fe";
const SHORT_0: &str = "mk1ppp87dpqpcq42f5mzjdx5fvqvqzrtp70zlwwwqhs95cydcamh9u7al50u95s3tzj9e858yuhnz0sfjd7rlxm9r6rqup6zgwqpwuqanj8gjsm mk1ppp87dpp0j9wfq4632erqm3wvszq9aslm4vvrmwcsu4ltqtl37m46rj2ayylehtag24r5f62y5u67";
const SHORT_1: &str = "mk1pp0ld9pqpcq42f5mz3wn3qmkvyzrtp70xq9mtnekhx4xjn6re67a78p7n40w5s3eh85j5s90y4av9gt7se6k0ky5pgpdkm7lzvzgp0gcuw7t mk1pp0ld9pppt6t9aqe6qjw93nef22pgtsmw85qhq5as8xlkuz8kag2qyxmydla5kc8j5qqel8l9hga8";

/// `mr create --scheme owner-heir` with its two keys as long plates, as
/// short plates and one of each: the same exit, stdout and stderr.
#[test]
fn mr_create_from_short_plates() {
    let run = |k0: &str, k1: &str| {
        let keys = [format!("@0={k0}"), format!("@1={k1}")];
        mr(&args(
            "create",
            &[],
            &[
                "--network",
                "signet",
                "--scheme",
                "owner-heir",
                "--preset",
                "none",
                "--height",
                "324700",
                "--time",
                "1790985704",
                "--keys",
                &keys[0],
                &keys[1],
                "--seat-map",
                "B,P",
                "--role",
                "owner=creator:B",
                "--role",
                "heir=heir:P",
                "--no-other-cards-on-these-paths",
            ],
        ))
    };
    let long = run(LONG_0, LONG_1);
    code(&long, 0);
    assert!(
        out(&long).contains("wallet tie: 55269b14"),
        "{}",
        out(&long)
    );
    for (name, o) in [
        ("short", run(SHORT_0, SHORT_1)),
        ("one of each", run(LONG_0, SHORT_1)),
    ] {
        code(&o, 0);
        assert_eq!(out(&o), out(&long), "{name}");
        assert_eq!(err(&o), err(&long), "{name}");
    }
}
