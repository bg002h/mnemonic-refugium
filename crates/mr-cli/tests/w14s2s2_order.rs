//! W-14 stage 2 S2 CLI rows (spec section 16: unlock order and epoch rules;
//! plan `design/PLAN_w14s2_s2.md`). One test per row, named as the spec's
//! row (or the plan's), each running the row's command as the spec prints it
//! (`mr` followed by the `cmd:` words, every fixture name replaced by its
//! value) and asserting the row's checks: `has` is a whole line, `lacks-part`
//! is no line holding the text. The codec rows are in
//! `crates/mr-codec/tests/w14s2s2_boundary.rs`.

#![allow(dead_code)]

/// The section's fixtures, in the spec's order.
const FIXTURES: &[(&str, &str)] = &[
    (
        r##"TIP"##,
        r##"--network signet --height 323000 --time 1793000000"##,
    ),
    (
        r##"V"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),and_v(v:after(428120),older(65535)))))))"##,
    ),
    (
        r##"VL"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),after(428120))))))"##,
    ),
    (
        r##"VT"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),and_v(v:after(428120),older(56940)))))))"##,
    ),
    (
        r##"VA"##,
        r##"wsh(or_i(and_v(v:pkh(@0),older(13140)),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),and_v(v:after(428120),older(65535)))))))"##,
    ),
    (
        r##"VS9"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),after(373000))))))"##,
    ),
    (
        r##"VC60"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),and_v(v:after(375560),older(60000)))))))"##,
    ),
    (
        r##"VC65"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),and_v(v:after(375560),older(65535)))))))"##,
    ),
    (
        r##"VEB"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(56940)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),after(428120))))))"##,
    ),
    (
        r##"VLT"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(4224304)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),after(428120))))))"##,
    ),
    (
        r##"VNA"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(4224304)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),older(65535))))))"##,
    ),
    (
        r##"VTA"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),after(1823000000))))))"##,
    ),
    (
        r##"VTA65"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),and_v(v:after(1823000000),older(65535)))))))"##,
    ),
    (
        r##"VBC"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),and_v(v:pkh(@2),and_v(v:pk(@3),after(375560))))))"##,
    ),
    (
        r##"VCR"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(375560)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),and_v(v:after(428120),older(65535)))))))"##,
    ),
    (
        r##"VX"##,
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(65535)),and_v(v:pkh(@3),after(330000))))))"##,
    ),
    (
        r##"MS1_A"##,
        r##"ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqcwugpdxtfme2w"##,
    ),
    (
        r##"MS1_H"##,
        r##"ms10entrsqplh7lml0alh7lml0alh7lml0alh7lml0alh7lml0alh7lml0alh7hpjrnfr6ylru9"##,
    ),
    (
        r##"MS1_I"##,
        r##"ms10entrsqzqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgqtz9n7ngsgqzkj"##,
    ),
    (
        r##"MS1_P"##,
        r##"ms10entrsqrllllllllllllllllllllllllllllllllllllllllllllllllll7ydtcvhdp9ycqe"##,
    ),
    (
        r##"REC_A0"##,
        r##"[5436d724/270028'/1'/0']tpubDCceVE1iNcyoKMzs5m22RBL2t34t52kptjjqTCRWApJXF22Y5AoZTyFcbn3cbhWakvkyC5YaEvXgacoHxiPyYLdCUE35oqbqdTHEvEBxa5j"##,
    ),
    (
        r##"REC_H1"##,
        r##"[0d9250da/270028'/1'/1']tpubDCW9GUmZrLRzrai5rFfQA8CtcjTaNaGvqjnLCCKgnuNVYp9H2rcMG3C2RqVXHVYxe1veNzHUQRspe9JfEVGFPiyaSEh7v85vYaiQHLvP94N"##,
    ),
    (
        r##"REC_I2"##,
        r##"[61d264e9/270028'/1'/2']tpubDCW1vZctHSZ2AUFBGgmhTvomcsNUqfbr34gbaCAKsb9QbknVzmR8CdC4iK35aozu7CziMLK9gqKCT5rEdZesEnwzVj4fDALwkobsnbw3yio"##,
    ),
    (
        r##"REC_P3"##,
        r##"[244c267a/270028'/1'/3']tpubDDo2Qo3oiq4c9eVvjDb3TpByNEfjoiPF735sxaTqf4poNFwzQfvpzVindw7GCkydqy5MPYZcxDLwfMAYJphwjDqdL2qtL5xgVeG4eeahNBU"##,
    ),
    (
        r##"SEATS"##,
        r##"--seeds MS1_A MS1_H MS1_I MS1_P --keys @0=REC_A0 @1=REC_H1 @2=REC_I2 @3=REC_P3 --no-other-cards-on-these-paths --role alice=creator:A,H --role bob=heir:I --role carol=heir:P --heir-card bob=open --heir-card carol=open"##,
    ),
    (
        r##"INPUTS"##,
        r##"--preset none --delta-blocks 52560 SEATS"##,
    ),
    (
        r##"INPUTS_T"##,
        r##"--preset none --delta-seconds 31536000 SEATS"##,
    ),
    (r##"INPUTS_0"##, r##"--preset none SEATS"##),
    (
        r##"MD1_VL"##,
        r##"md1pnjm2sgq9r874anyywql6hkvs3cel40veprj3l40veprjuqqcyc9pjnxj6uqqqxd2qn8e8pcs6udy9d md1pnjm2sgyefnfwwqqqx7d3xd9akqqx3pvqc3q2smdwfzrvj2rdfsaye8feyfsn85qtlxgzpgemrvs6"##,
    ),
    (
        r##"ADDR_VL"##,
        r##"tb1qp35nyx4xcunysg08j87re5gs4mrjf7znt24ry2jwvduscfeu6q4s07f2h7"##,
    ),
    (
        r##"MD1_VC60"##,
        r##"md1pmxk2sgq9r874anyywql6hkvs3cel40veprj3l40veprjuqqcyc9pjnxj6uqqqxd2r9xd923pu4yn4dhvfs md1pmxk2sg88qqqr0xcnxj7nxkcqqkassuqqqw5cqvgs9gdkhy3pkf9pk5cwjvn5ujycfn6q2465f5lglslf7"##,
    ),
    (
        r##"ADDR_VC60"##,
        r##"tb1q4u26aqdynr4hjy5r68qec56v0pa3w8evewsmfj0lttj2xtqxf8ksejdu2j"##,
    ),
    (
        r##"CARD_V"##,
        r##"mr1p6lzvqgqy9qzz9u34gvsqrq78l27ejqyrpqqxpxpgv5e5khqqqpn2sefnfwwqqqythsq3nmqn77yp mr1p6lzvqgx7d3xd9axddsqp5gtpcqqqlllsc3q2smdwfzrvj2rdfsaye8feyfsn85ql4f9d678zhzev"##,
    ),
    (
        r##"CARD_VCR"##,
        r##"mr1pcmggqgqy9qzz9u34gvsqrq78l27ejqyrpqqxpxpgv5e5kkcqqkassefnfwwqqqycm6n2gtphmtyz mr1pcmggqgx7d3xd9axddsqp5gtpcqqqlllsc3q2smdwfzrvj2rdfsaye8feyfsn85qks3qes70sfywt"##,
    ),
    (
        r##"CARD_VX"##,
        r##"mr1peyncsgqy9qzz9u34gvsqrq78l27ejqyrpqqxpxpgv5e5khqqqpn2sefnfwjv050rveg8dn9 mr1peyncsgyuqqq0ll6v6tmvqq2zgsp3zq4pk6ujyxey5x6np6fjwnjgnpx0gq4msy8xrph3zg0"##,
    ),
    (
        r##"AT_B"##,
        r##"--network signet --height 371180 --time 1821908000"##,
    ),
    (
        r##"BEFORE_B"##,
        r##"--network signet --height 371179 --time 1821907400"##,
    ),
    (
        "VLS",
        r##"wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(4224304)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),after(373000))))))"##,
    ),
];

/// A command's words with every fixture name replaced by its value (a
/// fixture may name others; `@n=NAME` replaces the name after the `=`).
fn expand(words: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for w in words {
        let (pre, name) = match w.strip_prefix('@').and_then(|r| r.split_once('=')) {
            Some((n, v)) if n.chars().all(|c| c.is_ascii_digit()) => (format!("@{n}="), v),
            _ => (String::new(), *w),
        };
        match FIXTURES.iter().find(|(k, _)| *k == name) {
            Some((_, v)) => {
                let sub = expand(&v.split(' ').collect::<Vec<_>>());
                if pre.is_empty() {
                    out.extend(sub);
                } else {
                    assert_eq!(sub.len(), 1, "{w}");
                    out.push(format!("{pre}{}", sub[0]));
                }
            }
            None => out.push((*w).to_owned()),
        }
    }
    out
}

/// What one run printed.
struct Run {
    code: i32,
    stdout: Vec<String>,
    stderr: Vec<String>,
}

/// Runs `mr` with the row's command words (no stdin).
fn run(cmd: &str) -> Run {
    let words: Vec<&str> = cmd.split(' ').collect();
    let args = expand(&words);
    let o = crate::seeds_stdin::run(&args, "");
    let lines = |b: &[u8]| {
        String::from_utf8_lossy(b)
            .split('\n')
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    Run {
        code: o.status.code().unwrap_or(-1),
        stdout: lines(&o.stdout),
        stderr: lines(&o.stderr),
    }
}

impl Run {
    #[track_caller]
    fn exit(&self, want: i32) {
        assert_eq!(
            self.code,
            want,
            "stdout:\n{}\nstderr:\n{}",
            self.stdout.join("\n"),
            self.stderr.join("\n")
        );
    }
    #[track_caller]
    fn stdout_has(&self, line: &str) {
        assert!(
            self.stdout.iter().any(|l| l == line),
            "stdout lacks {line:?} in:\n{}",
            self.stdout.join("\n")
        );
    }
    #[track_caller]
    fn stderr_has(&self, line: &str) {
        assert!(
            self.stderr.iter().any(|l| l == line),
            "stderr lacks {line:?} in:\n{}",
            self.stderr.join("\n")
        );
    }
    #[track_caller]
    fn stdout_lacks_part(&self, text: &str) {
        assert!(
            !self.stdout.iter().any(|l| l.contains(text)),
            "stdout holds {text:?} in:\n{}",
            self.stdout.join("\n")
        );
    }
    #[track_caller]
    fn stderr_lacks_part(&self, text: &str) {
        assert!(
            !self.stderr.iter().any(|l| l.contains(text)),
            "stderr holds {text:?} in:\n{}",
            self.stderr.join("\n")
        );
    }
    /// The index of the first stderr line holding `text`.
    #[track_caller]
    fn stderr_at(&self, text: &str) -> usize {
        self.stderr
            .iter()
            .position(|l| l.contains(text))
            .unwrap_or_else(|| {
                panic!(
                    "stderr lacks a line holding {text:?} in:\n{}",
                    self.stderr.join("\n")
                )
            })
    }
}

#[test]
fn w14s2s2_order_late_deposit_warns() {
    let r = run(r##"create VL TIP INPUTS"##);
    r.exit(0);
    r.stderr_has(r##"warning: refuge 0: spending path 4 opens before spending path 3 for a coin deposited at height 371,181 or later: give path 4 an older() of at least 56,940 blocks to keep the order for every coin"##);
    r.stderr_lacks_part(r##"opens before spending path 2"##);
}

#[test]
fn w14s2s2_order_upgrade_warns() {
    let r = run(r##"upgrade MD1_VL TIP INPUTS --funded-address ADDR_VL --index 0"##);
    r.exit(0);
    r.stderr_has(r##"warning: refuge 0: spending path 4 opens before spending path 3 for a coin deposited at height 371,181 or later: give path 4 an older() of at least 56,940 blocks to keep the order for every coin"##);
}

#[test]
fn w14s2s2_order_inverted_at_tip_warns() {
    let r = run(r##"create VS9 TIP INPUTS"##);
    r.exit(0);
    r.stderr_has(r##"warning: refuge 0: spending path 4 opens before spending path 3 for a coin deposited at height 323,000 or later: give path 4 an older() of at least 56,940 blocks to keep the order for every coin"##);
    r.stderr_has(r##"warning: refuge 0, spending path 4: its after() opens 50,000 blocks after the tip, under 65,535, so it can open before an older() wait at mr's cap"##);
}

#[test]
fn w14s2s2_order_tie_names_smallest_i() {
    let r = run(r##"create VEB TIP INPUTS"##);
    r.exit(0);
    r.stderr_has(r##"warning: refuge 0: spending path 4 opens before spending path 2 for a coin deposited at height 371,181 or later: give path 4 an older() of at least 56,940 blocks to keep the order for every coin"##);
    r.stderr_lacks_part(r##"opens before spending path 3"##);
}

#[test]
fn w14s2s2_order_time_lock_note() {
    let r = run(r##"create VLT TIP INPUTS"##);
    r.exit(0);
    r.stderr_has(r##"note: refuge 0: a spending path has a time lock, so mr checks the unlock order for every coin only between height after() and block older() locks"##);
    r.stderr_has(r##"warning: refuge 0: spending path 4 opens before spending path 3 for a coin deposited at height 371,181 or later: give path 4 an older() of at least 56,940 blocks to keep the order for every coin"##);
}

#[test]
fn w14s2s2_heir_after_short_warns() {
    let r = run(r##"create VC60 TIP INPUTS"##);
    r.exit(0);
    r.stderr_has(r##"warning: refuge 0, spending path 4: its after() opens 52,560 blocks after the tip, under 65,535, so it can open before an older() wait at mr's cap"##);
    r.stderr_lacks_part(r##"opens before spending path"##);
}

#[test]
fn w14s2s2_heir_after_time_warns() {
    let r = run(r##"create VTA TIP INPUTS_T"##);
    r.exit(0);
    r.stderr_has(r##"warning: refuge 0, spending path 4: its after() opens 30,000,000 seconds after the tip, under 39,321,000, so it can open before an older() wait at mr's cap"##);
    r.stderr_has(r##"note: refuge 0: a spending path has a time lock, so mr checks the unlock order for every coin only between height after() and block older() locks"##);
}

#[test]
fn w14s2s2_boundary_create_line() {
    let r = run(r##"create V TIP INPUTS"##);
    r.exit(0);
    r.stdout_has(r##"      epoch move: from block 371,180 (estimated between 2027-09-09 and 2027-10-12), a coin deposited in epoch 0 opens spending path 3 no earlier than spending path 4's after() date, so for a coin deposited from then on pass `--epoch 1` to `mr address` before block 423,740, and from block 423,740 on follow `mr current`"##);
}

#[test]
fn w14s2s2_current_no_seats_warns() {
    let r = run(r##"current CARD_V AT_B --lead 30d"##);
    r.exit(0);
    r.stdout_has(r##"slot 0: epoch 0"##);
    r.stdout_lacks_part(r##"passed its boundary"##);
    r.stderr_has(r##"warning: if path @3 is an heir's: at slot 0, epoch 0 passed its boundary at block 371,180: a coin deposited now opens path @2 no earlier than path @3's after() date; to keep path @2 first, pass `--epoch 1` to `mr address`"##);
}

#[test]
fn w14s2s2_current_creator_after_no_seats_warns() {
    let r = run(r##"current CARD_VCR TIP --lead 30d"##);
    r.exit(0);
    r.stdout_has(r##"slot 0: epoch 0"##);
    r.stderr_has(r##"warning: if path @1 is an heir's: at slot 0, epoch 0 passed its boundary at block 318,620: a coin deposited now opens path @2 no earlier than path @1's after() date; to keep path @2 first, pass `--epoch 1` to `mr address`"##);
}

#[test]
fn w14s2s2_boundary_upgrade_line() {
    let r = run(r##"upgrade MD1_VL TIP INPUTS --funded-address ADDR_VL --index 0"##);
    r.exit(0);
    r.stdout_has(r##"      epoch move: from block 371,180 (estimated between 2027-09-09 and 2027-10-12), a coin deposited in epoch 0 opens spending path 3 no earlier than spending path 4's after() date, so for a coin deposited from then on pass `--epoch 1` to `mr address` before block 423,740, and from block 423,740 on follow `mr current`"##);
}

#[test]
fn w14s2s2_boundary_tie_smallest_i() {
    let r = run(r##"create VEB TIP INPUTS"##);
    r.exit(0);
    r.stdout_has(r##"      epoch move: from block 371,180 (estimated between 2027-09-09 and 2027-10-12), a coin deposited in epoch 0 opens spending path 2 no earlier than spending path 4's after() date, so for a coin deposited from then on pass `--epoch 1` to `mr address` before block 423,740, and from block 423,740 on follow `mr current`"##);
}

#[test]
fn w14s2s2_boundary_reached_inverted() {
    let r = run(r##"create VS9 TIP INPUTS"##);
    r.exit(0);
    r.stdout_has(r##"      epoch move: from block 316,060 (≈ 2026-09-12, reached by this run's tip), a coin deposited in epoch 0 opens spending path 3 no earlier than spending path 4's after() date, so for a coin deposited from then on pass `--epoch 1` to `mr address` before block 368,620, and from block 368,620 on follow `mr current`"##);
}

#[test]
fn w14s2s2_boundary_reached_short() {
    let r = run(r##"create VC60 TIP INPUTS"##);
    r.exit(0);
    r.stdout_has(r##"      epoch move: from block 318,620 (≈ 2026-09-28, reached by this run's tip), a coin deposited in epoch 0 opens spending path 3 no earlier than spending path 4's after() date, so for a coin deposited from then on pass `--epoch 1` to `mr address` before block 371,180, and from block 371,180 on follow `mr current`"##);
}

#[test]
fn w14s2s2_boundary_reached_capped() {
    let r = run(r##"create VC65 TIP INPUTS"##);
    r.exit(0);
    r.stdout_has(r##"      epoch move: from block 318,620 (≈ 2026-09-28, reached by this run's tip), a coin deposited in epoch 0 opens spending path 3 no earlier than spending path 4's after() date, so for a coin deposited from then on pass `--epoch 1` to `mr address` before block 371,180, and from block 371,180 on follow `mr current`"##);
}

#[test]
fn w14s2s2_boundary_create_line_skips_passed_epochs() {
    let r = run(r##"create VX TIP INPUTS"##);
    r.exit(0);
    r.stdout_has(r##"      epoch move: from block 264,465 (≈ 2025-10-25, reached by this run's tip), a coin deposited in epoch 0 opens spending path 3 no earlier than spending path 4's after() date, so for a coin deposited from then on pass `--epoch 2` to `mr address` before block 369,585, and from block 369,585 on follow `mr current`"##);
}

#[test]
fn w14s2s2_current_skips_passed_epochs() {
    let r = run(r##"current CARD_VX TIP --lead 30d"##);
    r.exit(0);
    r.stdout_has(r##"slot 0: epoch 0"##);
    r.stderr_has(r##"warning: if path @3 is an heir's: at slot 0, epoch 0 passed its boundary at block 264,465: a coin deposited now opens path @2 no earlier than path @3's after() date; to keep path @2 first, pass `--epoch 2` to `mr address`"##);
}

#[test]
fn w14s2s2_order_vault_defaults_silent() {
    let r = run(r##"create V TIP INPUTS"##);
    r.exit(0);
    r.stderr_lacks_part(r##"opens before spending path"##);
    r.stderr_lacks_part(r##"note: refuge"##);
}

#[test]
fn w14s2s2_order_tie_not_before() {
    let r = run(r##"create VT TIP INPUTS"##);
    r.exit(0);
    r.stderr_lacks_part(r##"opens before spending path"##);
}

#[test]
fn w14s2s2_order_alice_delay_silent() {
    let r = run(r##"create VA TIP INPUTS"##);
    r.exit(0);
    r.stderr_lacks_part(r##"opens before spending path"##);
    r.stdout_has(r##"      spending path 1: @0 (alice) alone, 13,140 blocks (82 to 101 days) after each deposit"##);
}

#[test]
fn w14s2s2_older_cap_refused() {
    let r = run(
        r##"create wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),and_v(v:after(428120),older(65536))))))) TIP INPUTS"##,
    );
    r.exit(2);
    r.stderr_has(r##"mr: older(65536) sets bits outside the 16-bit value field and the type flag, or has a zero value"##);
}

#[test]
fn w14s2s2_order_no_after_no_note() {
    let r = run(r##"create VNA TIP INPUTS_0"##);
    r.exit(0);
    r.stderr_lacks_part(r##"note: refuge"##);
    r.stderr_lacks_part(r##"opens before spending path"##);
}

#[test]
fn w14s2s2_heir_after_vault_silent() {
    let r = run(r##"create V TIP INPUTS"##);
    r.exit(0);
    r.stderr_lacks_part(r##"after the tip, under"##);
}

#[test]
fn w14s2s2_heir_after_capped_silent() {
    let r = run(r##"create VC65 TIP INPUTS"##);
    r.exit(0);
    r.stderr_lacks_part(r##"after the tip, under"##);
}

#[test]
fn w14s2s2_heir_after_time_capped_silent() {
    let r = run(r##"create VTA65 TIP INPUTS_T"##);
    r.exit(0);
    r.stderr_lacks_part(r##"after the tip, under"##);
}

#[test]
fn w14s2s2_heir_after_two_people_silent() {
    let r = run(r##"create VBC TIP INPUTS"##);
    r.exit(0);
    r.stderr_lacks_part(r##"after the tip, under"##);
    r.stdout_lacks_part(r##"epoch move:"##);
}

#[test]
fn w14s2s2_heir_after_creator_silent() {
    let r = run(r##"create VCR TIP INPUTS"##);
    r.exit(0);
    r.stderr_lacks_part(r##"after the tip, under"##);
}

#[test]
fn w14s2s2_heir_after_upgrade_silent() {
    let r = run(r##"upgrade MD1_VC60 TIP INPUTS --funded-address ADDR_VC60 --index 0"##);
    r.exit(0);
    r.stderr_lacks_part(r##"after the tip, under"##);
}

#[test]
fn w14s2s2_current_before_boundary_unchanged() {
    let r = run(r##"current CARD_V BEFORE_B --lead 30d"##);
    r.exit(0);
    r.stdout_has(r##"slot 0: epoch 0"##);
    r.stdout_lacks_part(r##"passed its boundary"##);
    r.stderr_lacks_part(r##"if path @"##);
}

#[test]
fn w14s2s2_current_no_seats_answer_unchanged() {
    let r = run(r##"current CARD_V AT_B --lead 30d"##);
    r.exit(0);
    r.stdout_has(r##"slot 0: epoch 0"##);
    r.stdout_lacks_part(r##"passed its boundary"##);
}

#[test]
fn w14s2s2_current_long_lead_no_seats_unchanged() {
    let r = run(r##"current CARD_V BEFORE_B --lead 2y"##);
    r.exit(0);
    r.stdout_has(r##"slot 0: epoch 2"##);
    r.stdout_lacks_part(r##"passed its boundary"##);
    r.stderr_lacks_part(r##"if path @"##);
}

#[test]
fn w14s2s2_current_creator_after_no_seats_unchanged() {
    let r = run(r##"current CARD_VCR TIP --lead 30d"##);
    r.exit(0);
    r.stdout_has(r##"slot 0: epoch 0"##);
    r.stdout_lacks_part(r##"passed its boundary"##);
}

#[test]
fn w14s2s2_address_epoch_override_silent() {
    let r = run(
        r##"address CARD_V AT_B --epoch 0 --slot 0 --index 0 --change --seeds MS1_A MS1_H MS1_I MS1_P"##,
    );
    r.exit(0);
    r.stdout_has(r##"address (change, index 0, shape 0 (id 89bd30d6)): tb1q6h3keqfjqt8dpfsjwexcmp3tcf9fxtqfpls88avpyfzrx96ennvqdftce2"##);
    r.stderr_lacks_part(r##"boundary"##);
}

#[test]
fn w14s2s2_boundary_advice_address_runs() {
    let r = run(
        r##"address CARD_V AT_B --epoch 1 --slot 0 --index 0 --seeds MS1_A MS1_H MS1_I MS1_P"##,
    );
    r.exit(0);
    r.stdout_has(r##"member (1, 0): chain 34, receive chain; shape 0 (id 89bd30d6)"##);
    r.stdout_has(r##"deadline: height 480,680 (estimated between 2029-09-17 and 2029-12-02)"##);
    r.stderr_lacks_part(r##"mr: "##);
    r.stderr_lacks_part(r##"boundary"##);
}

#[test]
fn w14s2s2_current_advice_address_runs() {
    let r = run(
        r##"address CARD_VCR TIP --epoch 1 --slot 0 --index 0 --seeds MS1_A MS1_H MS1_I MS1_P"##,
    );
    r.exit(0);
    r.stdout_has(r##"member (1, 0): chain 34, receive chain; shape 0 (id cb795fa6)"##);
    r.stderr_lacks_part(r##"mr: "##);
    r.stderr_lacks_part(r##"boundary"##);
}

#[test]
fn w14s2s2_boundary_skip_advice_address_runs() {
    let r = run(
        r##"address CARD_VX TIP --epoch 2 --slot 0 --index 0 --seeds MS1_A MS1_H MS1_I MS1_P"##,
    );
    r.exit(0);
    r.stdout_has(r##"member (2, 0): chain 68, receive chain; shape 0 (id 5b886903)"##);
    r.stderr_lacks_part(r##"mr: "##);
}

/// Plan row: item 2's warning, then the time-lock note, then item 3's
/// warning, in one refuge (VS9 with the emergency key's time `older()` of
/// VLT, written out in full).
#[test]
fn w14s2s2_plan_order_within_refuge() {
    let r = run(
        r##"create wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(4224304)),or_i(and_v(v:pkh(@2),older(56940)),and_v(v:pkh(@3),after(373000)))))) TIP INPUTS"##,
    );
    r.exit(0);
    let order = r##"warning: refuge 0: spending path 4 opens before spending path 3 for a coin deposited at height 323,000 or later: give path 4 an older() of at least 56,940 blocks to keep the order for every coin"##;
    let note = r##"note: refuge 0: a spending path has a time lock, so mr checks the unlock order for every coin only between height after() and block older() locks"##;
    let heir = r##"warning: refuge 0, spending path 4: its after() opens 50,000 blocks after the tip, under 65,535, so it can open before an older() wait at mr's cap"##;
    r.stderr_has(order);
    r.stderr_has(note);
    r.stderr_has(heir);
    let at = |t: &str| r.stderr.iter().position(|l| l == t).unwrap();
    assert!(at(order) < at(note), "item 2's warning before the note");
    assert!(at(note) < at(heir), "the note before item 3's warning");
}

/// Plan row: in `current`, the card-level lines come first, then the
/// boundary warning, then the `older()` "if this is an heir's path" warnings.
#[test]
fn w14s2s2_plan_current_warning_place() {
    let r = run(r##"current CARD_V AT_B --lead 200d"##);
    r.exit(0);
    let card = r.stderr_at(r##"this set may have addenda"##);
    let boundary = r.stderr_at(r##"passed its boundary"##);
    let older = r.stderr_at(
        r##"if this is an heir's path: at slot 0, path @1 opens 26,280 blocks (164 to 201 days"##,
    );
    assert!(
        card < boundary,
        "the card-level lines before the boundary warning"
    );
    assert!(
        boundary < older,
        "the boundary warning before the older() warnings"
    );
}

#[test]
fn w14s2s2_current_later_epoch_boundary() {
    // `current` answers epoch 1 here: item 5's warning is the answered
    // member's (epoch 1, B = 317,025), not epoch 0's (B = 264,465).
    let r =
        run(r##"current CARD_VX --network signet --height 369584 --time 1821908000 --lead 30d"##);
    r.exit(0);
    r.stdout_has(r##"slot 0: epoch 1"##);
    r.stderr_has(r##"warning: if path @3 is an heir's: at slot 0, epoch 1 passed its boundary at block 317,025: a coin deposited now opens path @2 no earlier than path @3's after() date; to keep path @2 first, pass `--epoch 2` to `mr address`"##);
}

#[test]
fn w14s2s2_current_tip_at_later_boundary() {
    // The tip is exactly epoch 2's boundary B(2) = 369,585: "tip < B(e')"
    // fails, so e' = 2 is skipped and the line names epoch 3.
    let r =
        run(r##"current CARD_VX --network signet --height 369585 --time 1821908000 --lead 30d"##);
    r.exit(0);
    r.stdout_has(r##"slot 0: epoch 1"##);
    r.stderr_has(r##"warning: if path @3 is an heir's: at slot 0, epoch 1 passed its boundary at block 317,025: a coin deposited now opens path @2 no earlier than path @3's after() date; to keep path @2 first, pass `--epoch 3` to `mr address`"##);
}

#[test]
fn w14s2s2_boundary_create_line_tip_at_later_boundary() {
    // The tip is exactly epoch 1's boundary B(1) = 317,025: item 4's e' must
    // have a boundary above the tip, so e' = 2.
    let r = run(r##"create VX --network signet --height 317025 --time 1793000000 INPUTS"##);
    r.exit(0);
    r.stdout_has(r##"      epoch move: from block 264,465 (≈ 2025-12-01, reached by this run's tip), a coin deposited in epoch 0 opens spending path 3 no earlier than spending path 4's after() date, so for a coin deposited from then on pass `--epoch 2` to `mr address` before block 369,585, and from block 369,585 on follow `mr current`"##);
}

#[test]
fn w14s2s2_boundary_create_line_ending_c_at_e_hi() {
    // after(3000000) is far past tip + horizon: e_hi = 0, so no epoch above
    // E = 0 is offered (`address` refuses an epoch past e_hi): form (c).
    let r = run(
        r##"create wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(26280)),or_i(and_v(v:pkh(@2),older(65535)),and_v(v:pkh(@3),after(3000000)))))) TIP INPUTS --accept-anchor --accept-late-unlock"##,
    );
    r.exit(0);
    r.stdout_has(r##"      epoch move: from block 2,934,465 (estimated between 2073-12-26 and 2078-12-14), a coin deposited in epoch 0 opens spending path 3 no earlier than spending path 4's after() date"##);
}
