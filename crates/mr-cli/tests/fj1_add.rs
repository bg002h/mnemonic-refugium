//! Fold J slice J1's rows: `create --addendum-to`. One `#[test]` per TRACE row of
//! section "Fold J, slice J1" that the plan `design/PLAN_build_fold-j1.md`
//! §4.3 puts in this file, named as the row, written as its §4.1 says.

use crate::fj1_common::*;
use mr_codec::chain_text::{
    ChainFlag, addenda_answer_needed, at6_create_addendum, at15_seat,
    no_other_addenda_with_addendum,
};
use mr_codec::header::{CardLink, letter_char};

/// A's command with `extra` appended, run as `create` (exit unchecked).
fn a_out(n: &Made, extra: &[&str]) -> std::process::Output {
    create_output(&a_args(n, extra))
}

#[test]
fn fj1_add_member_chain_formula() {
    let n = n();
    let a = a(&n);
    // A's shape 0: (S_total, σ) = (18, 2), member (0, 0) at chain 4, (1, 0)
    // at 40 by the formula 2·(S_total·e + σ); N's shape 1: (18, 1), chain 2
    // and 38. A and N have no epoch axis, so epoch 1 is not a member: the
    // (1, 0) values are checked on `chain_layout` (J1 plan Q10 = A).
    let formula = |layout: (u16, u16), e: u32| 2 * (u32::from(layout.0) * e + u32::from(layout.1));
    let ca = a.card();
    let ea = ca.shape(0).expect("shape 0").evaluator().clone();
    assert_eq!(ea.chain_layout(), (18, 2));
    assert_eq!(ea.member(0, 0).expect("member").chain, 4);
    assert_eq!(formula(ea.chain_layout(), 1), 40);
    let cn = n.card();
    let en = cn.shape(1).expect("shape 1").evaluator().clone();
    assert_eq!(en.chain_layout(), (18, 1));
    assert_eq!(en.member(0, 0).expect("member").chain, 2);
    assert_eq!(formula(en.chain_layout(), 1), 38);
    // The receive address 0 of member (0, 0) of each equals `mr address`'s.
    let o = Cmd::new("address")
        .card(&a)
        .net()
        .flag_card(&n)
        .with(&[
            "--kits-updated",
            &a.digest,
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
        ])
        .seeds(&[words('B', 0), words('G', 3)])
        .tip()
        .go();
    exit(&o, 0);
    assert_eq!(
        address_of(&o),
        derive_receive0(
            "wsh(multi(2,@0,@3))",
            &[(0, rec('B', 0, 0)), (3, rec('G', 3, 0))],
            4
        )
    );
    let o = Cmd::new("address")
        .card(&n)
        .net()
        .with(&[
            "--shape", "1", "--epoch", "0", "--slot", "0", "--index", "0",
        ])
        .seeds(&[words('B', 0), words('C', 1), words('F', 2)])
        .tip()
        .go();
    exit(&o, 0);
    assert_eq!(
        address_of(&o),
        derive_receive0(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))",
            &[(0, rec('B', 0, 0)), (1, rec('C', 1, 0))],
            2
        )
    );
}

#[test]
fn fj1_add_makes_addendum() {
    let n = n();
    let a = a(&n);
    let ca = a.card();
    assert_eq!(
        ca.header.link,
        Some(CardLink::Addendum {
            parent_set_id: *n.card().set_id().as_bytes(),
            sigma_base: 2,
            n_new: 1
        })
    );
    assert_eq!(ca.header.s_total(), 18);
    assert_eq!(ca.seat_letters, vec![1, 2, 5, 6], "seat map B, C, F, G");
    assert!(
        ca.header.rounds.as_ref().is_none_or(Vec::is_empty),
        "no rounds"
    );
    assert_eq!(ca.header.horizon, n.card().header.horizon);
    // A2 (given `--card A`): σ_base 3, n_new 0.
    let a2 = a2(&n, &a);
    assert_eq!(
        a2.card().header.link,
        Some(CardLink::Addendum {
            parent_set_id: *n.card().set_id().as_bytes(),
            sigma_base: 3,
            n_new: 0
        })
    );
}

#[test]
fn fj1_add_conflicts_usage() {
    let n = n();
    let create_a = |extra: &[&str]| create_output(&a_args(&n, extra));
    for extra in [
        &["--round", "1"][..],
        &["wsh(multi(2,@0,@3))"],
        &["--scheme", "owner-heir"],
        &["--supersedes", &n.value()],
    ] {
        clap_conflict(&create_a(extra));
    }
    // No `--shapes`: clap's missing-argument text.
    let o = create_output(&drop_flag(a_args(&n, &[]), "--shapes", 1));
    exit(&o, 64);
    holds(
        &err(&o),
        "the following required arguments were not provided",
    );
    // `--replace` without `--supersedes`: clap's text (`--replace` needs
    // `--supersedes` and cannot be used with `--addendum-to`).
    clap_conflict(&create_a(&["--replace", "@0"]));
    // `--card N` and `--no-other-addenda` on a first card's `create`.
    for extra in [&["--card", &n.value()][..], &["--no-other-addenda"]] {
        let o = create_output(&n_args(extra));
        exit(&o, 64);
        holds(
            &err(&o),
            "the following required arguments were not provided",
        );
    }
}

#[test]
fn fj1_add_hot_and_bundle_flags_usage() {
    let n = n();
    let x = x();
    let id = n.set_id.clone();
    for extra in [
        &["--hot-child", "B:24"][..],
        &["--hot", "@3"],
        &["--hot-on", &id],
        &["--retire-child", "B/24/0"],
        &["--first-hot-child", "B"],
        &["--compromised", &id],
        &["--bundle-card", &x.value()],
        &["--bundle-account", "B:84:0"],
    ] {
        clap_conflict(&a_out(&n, extra));
    }
    // J1 build addendum U7: an addendum cannot change the hot seat.
    let hn = hn();
    let ah0 = ah(&hn);
    let (x0, _, _) = hot_children();
    let j = letter_char(x0.letter());
    let role_run = |role: &str| create_output(&ah_args(&hn, &["--role", role]));
    let line = format!(
        "mr: role eve lists letter {j}, the hot child's own: an addendum cannot change the hot seat (child 24/0 of seed B), so leave {j} out of this role, or the role out when {j} is all it lists"
    );
    let o = role_run(&format!("eve=cosigner:G,{j}"));
    exit(&o, 2);
    has_line(&err(&o), &line);
    // Run as printed, with `--role eve=cosigner:G` in its place.
    let o = role_run("eve=cosigner:G");
    exit(&o, 0);
    assert_eq!(card_strings_of(&o), ah0.strings, "AH's strings");
    // J1 build addendum STOP 2, review r1 I-1, I-2: `hot` names no hot child.
    let hot_line = "mr: `--role`: `eve`: `hot` names no hot child on an addendum, which cannot change the hot seat: leave `hot` out of this role, or the role out when `hot` is all it lists; write `--role NAME=ROLE[:LETTERS]`";
    let o = role_run("eve=cosigner:G,hot");
    exit(&o, 2);
    has_line(&err(&o), hot_line);
    let o = role_run("eve=cosigner:G");
    exit(&o, 0);
    let o = role_run("eve=cosigner:hot");
    exit(&o, 2);
    has_line(&err(&o), hot_line);
    let o = create_output(&ah_args(&hn, &[]));
    exit(&o, 0);
    assert_eq!(card_strings_of(&o), ah0.strings, "AH's strings");
    // J1 build addendum review r2 I-1 (FOLLOWUPS
    // `mr-fold-j1-addendum-r2-creator-hot-only`, decided): a creator's role
    // that lists only `hot` has its own tail. AH's command with `alice=creator:hot`
    // in place of `alice=creator:B,D` and `carol=creator:B,D` added.
    let with_roles = |rs: &[&str]| {
        let mut v = ah_args(&hn, &[]);
        for role in ["alice=creator:B,D", "bob=heir:D", "dan=cosigner:G"] {
            let at = v.iter().position(|x| x == role).expect("a role");
            v.drain(at - 1..=at);
        }
        v.extend(roles(rs));
        v
    };
    let creator_line = "mr: `--role`: `alice`: `hot` names no hot child on an addendum, which cannot change the hot seat: leave `hot` out of this role; when `hot` is all the creator lists, make creator a participant who holds a seed of this card (that participant's one `--role`) and leave `alice` out; write `--role NAME=ROLE[:LETTERS]`";
    let o = create_output(&with_roles(&[
        "alice=creator:hot",
        "bob=heir:D",
        "dan=cosigner:G",
        "carol=creator:B,D",
    ]));
    exit(&o, 2);
    has_line(&err(&o), creator_line);
    // Dropping alice: exit 0.
    exit(
        &create_output(&with_roles(&[
            "bob=heir:D",
            "dan=cosigner:G",
            "carol=creator:B,D",
        ])),
        0,
    );
}

#[test]
fn fj1_add_horizon_and_s_total() {
    let n = n();
    let a = a(&n);
    assert_eq!(a.card().header.horizon, n.card().header.horizon);
    assert_eq!(a.card().header.s_total(), 18);
    // NT, then A's command on it (A's block unchanged: no epoch axis; an
    // addendum's horizon is its set's, J1 plan Q3).
    let nt = nt();
    let a_nt = create(&a_args(&nt, &[]));
    assert_eq!(a_nt.card().header.horizon, Some(20));
    let o = Cmd::new("decode").card(&a_nt).net().go();
    exit(&o, 0);
    holds(&out(&o), "horizon: 20 years");
    clap_conflict(&a_out(&n, &["--horizon", "20"]));
    clap_conflict(&a_out(&n, &["--room", "4"]));
}

#[test]
fn fj1_add_addenda_answer_then_runs() {
    let n = n();
    let o = create_output(&drop_flag(a_args(&n, &[]), "--no-other-addenda", 0));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            addenda_answer_needed(ChainFlag::AddendumTo, &n.digest)
        ),
    );
    // Run as it says (with `--no-other-addenda`): A's command.
    exit(&a_out(&n, &[]), 0);
}

#[test]
fn fj1_add_no_other_addenda_with_addendum_refused() {
    let n = n();
    let a = a(&n);
    let o = create_output(&a2_args(&n, &a, &["--no-other-addenda"]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            no_other_addenda_with_addendum(&a.digest, &n.digest)
        ),
    );
}

#[test]
fn fj1_add_parent_retired_then_runs() {
    let n = n();
    let s = s_(&n);
    let o = a_out(&n, &["--card", &s.value()]);
    exit(&o, 2);
    // The spec's text as a literal (§5d, whole-diff r1 d I-4: mutant M17):
    // <d> = N (retired), <d'> = S (the live card).
    has_line(
        &err(&o),
        &format!(
            "mr: card {} is retired: successor {} replaces it; give `--addendum-to` the live card {}, and {} with `--card`, then `--no-other-retired-cards` once every retired card of its chain is given with `--card`",
            n.digest, s.digest, s.digest, n.digest
        ),
    );
    // Run as it says: `--addendum-to S --card N`, A's other flags with
    // `--role carol=cosigner:H` (F is on no seat of an addendum of S).
    let args = swap(
        a_args(&s, &["--card", &n.value(), "--no-other-retired-cards"]),
        "carol=cosigner:F",
        "carol=cosigner:H",
    );
    exit(&create_output(&args), 0);
}

#[test]
fn fj1_add_parent_is_addendum_then_runs() {
    let n = n();
    let a = a(&n);
    // A2's flags (the only run whose shape and seats an addendum of N given
    // A can take): `--addendum-to A --card N`.
    let o = create_output(&a2_args(&a, &n, &[]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at6_create_addendum(ChainFlag::AddendumTo, &a.digest, &n.set_id)
        ),
    );
    // Run as it says: `--addendum-to N --card A`.
    exit(&create_output(&a2_args(&n, &a, &[])), 0);
}

#[test]
fn fj1_add_no_room_refused() {
    let n1 = create(&n_args(&["--room", "1"]));
    let two_blocks = with_shapes(
        a_args(&n1, &[]),
        &[
            "wsh(multi(2,@0,@3))",
            "wsh(or_d(pk(@0),and_v(v:pk(@3),older(52560))))",
        ],
    );
    let o = create_output(&two_blocks);
    exit(&o, 2);
    // J2 (TRACE *Rows J2 changes*; spec §5e *No room*): AT18 whole, its
    // lines 1 to 5 as `fj2_at18_slots_text`'s, for N1 and two slots.
    use crate::fj2_common::{
        AT18_FILE_SLOTS_LIT, AT18_LINE5_LIT, AT18_ROOM_LIT, CONSENT_LIT, printed_value,
    };
    let v = printed_value(&n1);
    stderr_is(
        &o,
        &[
            format!(
                "mr: no room for this addendum: its shapes need 2 slots and this set has 1 left.{AT18_ROOM_LIT}"
            ),
            "seat @0 (letter B): export its key at m/270028'/1'/32'".to_owned(),
            "seat @1 (letter C): export its key at m/270028'/1'/33'".to_owned(),
            "seat @2 (letter F): export its key at m/270028'/1'/34'".to_owned(),
            "seat @3 (letter G): export its key at m/270028'/1'/3'".to_owned(),
            format!(
                "Then run `mr create --supersedes {v} --no-other-addenda --network testnet --room 16 --keys @3=KEY --word1 @3=WORD1 --shapes <file> …`{AT18_FILE_SLOTS_LIT}{CONSENT_LIT}."
            ),
            AT18_LINE5_LIT.to_owned(),
        ],
    );
}

/// Six one-shape addenda of N whose shapes are pairwise different and none
/// N's (`fj1_add_eight_shapes_refused`).
const SIX: [&str; 6] = [
    "wsh(multi(2,@0,@1))",
    "wsh(multi(2,@0,@2))",
    "wsh(multi(2,@1,@2))",
    "wsh(multi(3,@0,@1,@2))",
    "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),older(52560))))",
    "wsh(or_d(multi(2,@0,@2),and_v(v:pk(@1),older(52560))))",
];

/// An addendum of `n` over the one block `block`, given `cards` with `--card`.
fn extra_addendum_args(n: &Made, cards: &[&Made], block: &str) -> Vec<String> {
    let mut v = s(&["--addendum-to", &n.value()]);
    if cards.is_empty() {
        v.push("--no-other-addenda".to_owned());
    }
    for c in cards {
        v.extend(s(&["--card", &c.value()]));
    }
    v.extend(s(&["--shapes", &shapes(&[block]), "--keys"]));
    // A key for each seat the block uses, and for no other (an unused parent
    // seat takes none); the addendum's card seats are 0 … its highest seat,
    // so a role lists only the letters of those.
    let highest = [(0u8, 'B'), (1, 'C'), (2, 'F')]
        .iter()
        .filter(|(seat, _)| block.contains(&format!("@{seat}")))
        .map(|(seat, _)| *seat)
        .max()
        .expect("a seat");
    for (seat, letter) in [(0u8, 'B'), (1, 'C'), (2, 'F')] {
        if block.contains(&format!("@{seat}")) {
            v.push(key(letter, seat, 0));
        }
    }
    let held: String = [(0u8, 'B'), (1, 'C'), (2, 'F')]
        .iter()
        .filter(|(seat, _)| *seat == 0 || block.contains(&format!("@{seat}")))
        .map(|(_, l)| l.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let alice = format!("alice=creator:{held}");
    let mut rs: Vec<&str> = N_ROLES
        .iter()
        .copied()
        .take(usize::from(highest) + 1)
        .collect();
    rs[0] = &alice;
    v.extend(roles(&rs));
    v
}

#[test]
fn fj1_add_eight_shapes_refused() {
    let n = n();
    let mut made: Vec<Made> = Vec::new();
    for block in SIX {
        let given: Vec<&Made> = made.iter().collect();
        let m = create(&extra_addendum_args(&n, &given, block));
        made.push(m);
    }
    let given: Vec<&Made> = made.iter().collect();
    let o = create_output(&extra_addendum_args(&n, &given, "wsh(multi(2,@2,@0,@1))"));
    exit(&o, 2);
    // J2 (TRACE *Rows J2 changes*; spec §5e *No room*): AT18 whole, its
    // 8-shapes form as `fj2_at18_eight_shapes`'s; <chain flags> are the six
    // addenda as `--card`, in run order (no `--no-other-addenda`).
    use crate::fj2_common::{
        AT18_FILE_EIGHT_LIT, AT18_LINE5_LIT, AT18_ROOM_LIT, CONSENT_LIT, printed_value,
    };
    let v = printed_value(&n);
    let cards: String = made
        .iter()
        .map(|m| [" --card ".to_owned(), printed_value(m)].concat())
        .collect();
    stderr_is(
        &o,
        &[
            format!(
                "mr: no room for this addendum: this set's chain has 8 shapes, the most one chain holds.{AT18_ROOM_LIT}"
            ),
            "seat @0 (letter B): export its key at m/270028'/1'/32'".to_owned(),
            "seat @1 (letter C): export its key at m/270028'/1'/33'".to_owned(),
            "seat @2 (letter F): export its key at m/270028'/1'/34'".to_owned(),
            format!(
                "Then run `mr create --supersedes {v}{cards} --network testnet --room 16 --shapes <file> …`{AT18_FILE_EIGHT_LIT}{CONSENT_LIT}."
            ),
            AT18_LINE5_LIT.to_owned(),
        ],
    );
}

/// The letters a fresh list holds when `used` are taken and `given` are
/// given by the run: A … P without them, ascending.
fn fresh(used: &[u8], given: &[u8]) -> Vec<u8> {
    (0..16)
        .filter(|l| !used.contains(l) && !given.contains(l))
        .collect()
}

/// A's command with seed C at seat @3 in G's place (letter C is N's).
fn a_with_c_at_3(n: &Made) -> Vec<String> {
    let a = swap(
        a_args(n, &[]),
        &format!("@3={}", word1('G', 3)),
        &format!("@3={}", word1('C', 3)),
    );
    swap(a, &key('G', 3, 0), &key('C', 3, 0))
}

#[test]
fn fj1_add_letter_used_refused() {
    let n = n();
    let o = create_output(&a_with_c_at_3(&n));
    exit(&o, 2);
    let want = format!(
        "mr: {}",
        at15_seat(2, 3, &n.digest, &fresh(&[1, 2, 5], &[]))
    );
    stderr_is(&o, &[want]);
}

#[test]
fn fj1_add_letter_free_then_runs() {
    let n = n();
    // The seed G made with word 1 from the printed G range ("words 768 …
    // 895": `own_seed('G', 3, "")` qualifies).
    assert_eq!(seed('G', 3).letter(), 6);
    let (first, last) = mr_codec::seeds::block_bounds(6);
    let w1 = word1('G', 3);
    assert!(
        first <= w1.as_str() && w1.as_str() <= last,
        "{w1} in {first} … {last}"
    );
    exit(&a_out(&n, &[]), 0);
}

#[test]
fn fj1_add_free_list_leaves_out_run_letters() {
    let n = n();
    let mut args = a_with_c_at_3(&n);
    args.extend(s(&["--seeds", &words('G', 3)]));
    let o = create_output(&args);
    exit(&o, 2);
    let want = format!(
        "mr: {}",
        at15_seat(2, 3, &n.digest, &fresh(&[1, 2, 5], &[6]))
    );
    holds(&err(&o), &want);
    lacks(&err(&o), "G = words");
}

#[test]
fn fj1_add_no_free_letter_refused() {
    let (x, a1, a2, a3) = full_chain();
    let o = create_output(&add_seats_args(
        &x,
        &[&a1, &a2, &a3],
        ('K', 0),
        &[('A', 16)],
        &["alice=creator:K,A", "bob=heir:L", "carol=cosigner:M"],
    ));
    exit(&o, 2);
    // AT17 with its J2 way out (spec §5e *Letters run out*; TRACE "Rows
    // J2 changes"), a literal.
    stderr_is(
        &o,
        &["mr: no letter is free for seat @16: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N, O and P, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned()],
    );
}

use mr_codec::chain_text::{
    ChainKeyName, KeySource, at4, at5, chain_key_copy_or_mint, chain_key_copy_or_run,
    new_kit_copies, new_kit_mk1, new_kit_ms1, order_of_an_addition, pubkeys_mismatch,
};

fn pubkey_of(v: &[(u8, md_codec::AccountKey)], j: u8) -> md_codec::AccountKey {
    v.iter().find(|(i, _)| *i == j).expect("an entry").1
}

#[test]
fn fj1_later_card_pubkeys() {
    let uk = uk();
    let ukp = uk
        .card()
        .descriptor()
        .tlv
        .pubkeys
        .clone()
        .expect("UK's Pubkeys TLV");
    // AK: A's command with `--addendum-to UK`.
    let ak = create(&a_args(&uk, &[]));
    let akp = ak
        .card()
        .descriptor()
        .tlv
        .pubkeys
        .clone()
        .expect("AK's Pubkeys TLV");
    assert_eq!(pubkey_of(&akp, 0), pubkey_of(&ukp, 0), "@0's entry is UK's");
    assert_eq!(
        pubkey_of(&akp, 1),
        account_key(&rec('G', 3, 0)),
        "@3's is G3r0's"
    );
    let o = Cmd::new("verify").card(&ak).net().flag_card(&uk).go();
    exit(&o, 0);
    lacks(&all(&o), "Pubkeys entry");
    // SK: S's command with `--supersedes UK`.
    let sk = create(&s_args(&uk, &s(&["--no-other-addenda"]), "bob=heir:C", &[]));
    let skp = sk
        .card()
        .descriptor()
        .tlv
        .pubkeys
        .clone()
        .expect("SK's Pubkeys TLV");
    assert_eq!(pubkey_of(&skp, 0), pubkey_of(&ukp, 0));
    assert_eq!(pubkey_of(&skp, 1), pubkey_of(&ukp, 1));
    assert_eq!(
        pubkey_of(&skp, 2),
        account_key(&rec('H', 2, 1)),
        "H2r1's, never F2r0's"
    );
    assert_ne!(pubkey_of(&skp, 2), account_key(&rec('F', 2, 0)));
    exit(&Cmd::new("verify").card(&sk).net().flag_card(&uk).go(), 0);
    // A and S on N (no Pubkeys TLV): none.
    let n = n();
    assert!(a(&n).card().descriptor().tlv.pubkeys.is_none());
    assert!(s_(&n).card().descriptor().tlv.pubkeys.is_none());
    // AK's command with `--keys @3=G3r0` alone: AK's strings.
    let args: Vec<String> = a_args(&uk, &[])
        .into_iter()
        .filter(|x| *x != key('B', 0, 0))
        .collect();
    assert_eq!(create(&args).strings, ak.strings);
    // `@0=` another seed's xpub under B's fingerprint: refused.
    let bad = format!(
        "@0=[{}/270028'/1'/0']{}",
        fp(&seed('B', 0)),
        xpub_of(&rec('K', 0, 0))
    );
    let want = format!(
        "mr: {}",
        pubkeys_mismatch(0, &uk.digest, 1, "m/270028'/1'/0'")
    );
    let o = create_output(&swap(a_args(&uk, &[]), &key('B', 0, 0), &bad));
    exit(&o, 1);
    stderr_is(&o, &[want.clone()]);
    let o = create_output(&swap(
        s_args(&uk, &s(&["--no-other-addenda"]), "bob=heir:C", &[]),
        &key('B', 0, 0),
        &bad,
    ));
    exit(&o, 1);
    has_line(&err(&o), &want);
}

#[test]
fn fj1_add_at4_text() {
    let n = n();
    let a = a(&n);
    assert!(!a.stdout.lines().any(|l| l.starts_with("address (")));
    let want = at4(
        &a.strings,
        "testnet",
        None,
        &a.digest,
        None,
        &[n.strings.clone()],
        true,
    );
    let got = lines_with(&a, "no address is printed for this card yet");
    assert_eq!(got, vec![want], "AT4 once, K = 1: no --shape");
    // SA: AT4 three times, `--shape 0`, `--shape 1`, `--shape 2`.
    let sa = sa(&n, &a);
    let want: Vec<String> = (0..3)
        .map(|k| {
            at4(
                &sa.strings,
                "testnet",
                Some(k),
                &sa.digest,
                None,
                &[n.strings.clone(), a.strings.clone()],
                true,
            )
        })
        .collect();
    assert_eq!(
        lines_with(&sa, "no address is printed for this card yet"),
        want
    );
}

/// Alice's seat-check values at card `m` (every value her kit notes give
/// for `m`'s set).
fn values_of(m: &Made, kit: &str) -> Vec<String> {
    m.seat_checks(kit)
}

#[test]
fn fj1_add_at4_runs() {
    let n = n();
    let a = a(&n);
    // A's AT4 as Alice's kit fills it (role creator:B).
    let words_ = span_args(&at4_line(&a, None), "mr address ");
    let alice = [values_of(&a, "alice"), values_of(&n, "alice")].concat();
    let fills = kit_fills(
        &[words('B', 0)],
        &[n.plate(1), n.plate(2), a.plate(3)],
        &alice,
    );
    let o = run(&fill(&words_, &fills));
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1);
    assert_eq!(
        address_of(&o),
        derive_receive0(
            "wsh(multi(2,@0,@3))",
            &[(0, rec('B', 0, 0)), (3, rec('G', 3, 0))],
            4
        ),
        "the address of fj1_add_member_chain_formula"
    );
    // (Below: the plate HN1's sheet prints for its hot seat names HN1's
    // wallets; the plates kept from HN name HN's alone.)
    // HN1, HN's successor of `fj1_hot_at80_flags_run` (its `--seeds` run).
    let hn = hn();
    let hn1 = hn1(&hn);
    let (_, x1, _) = hot_children();
    let x1rec = record_of(&x1, "m/270028'/1'/34'", NET);
    let l1 = at4_line(&hn1, Some(1));
    let l0 = at4_line(&hn1, Some(0));
    holds(&l1, "\"HOT_RECORD\" ");
    holds(
        &l1,
        "HOT_RECORD the `[fingerprint/path]xpub` record the hot device exports at m/270028'/1'/34', ",
    );
    lacks(&l0, "\"HOT_RECORD\" ");
    lacks(&l0, "HOT_RECORD the ");
    // Alice's kit (creator:B,D, no mk1 plate) fills shape 1 with the record
    // and shape 0 with no `--keys`.
    let alice1 = values_of(&hn1, "alice");
    let mut f1 = kit_fills(&[words('B', 0), words('D', 1)], &[x1rec.clone()], &alice1);
    f1.push(("HOT_RECORD", vec![]));
    let o = run(&fill(&span_args(&l1, "mr address "), &f1));
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1);
    let f0 = kit_fills(&[words('B', 0), words('D', 1)], &[], &alice1);
    let o = run(&fill(&span_args(&l0, "mr address "), &f0));
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1);
    // (review r2 M-5) at HN1E: Erin's and Eve's kits fill the shape-1 AT4.
    let hn1e = hn1e(&hn, &hn1);
    let (x0, _, _) = hot_children();
    let _ = x0;
    let l1e = at4_line(&hn1e, Some(1));
    holds(
        &l1e,
        ", the hot child's own ms1 plate among them where this kit holds it",
    );
    lacks(
        &at4_line(&hn1e, Some(0)),
        ", the hot child's own ms1 plate among them",
    );
    let erin_checks = values_of(&hn1e, "erin");
    let mut fe = kit_fills(
        &[words('D', 1), ms1(&x1)],
        &[hn.plate(0), hn.plate(2), hn1.plate(2)],
        &erin_checks,
    );
    fe.push(("HOT_RECORD", vec![]));
    let o_erin = run(&fill(&span_args(&l1e, "mr address "), &fe));
    exit(&o_erin, 0);
    let o_alice = run(&fill(&span_args(&l1, "mr address "), &f1));
    exit(&o_alice, 0);
    assert_eq!(
        address_of(&o_erin),
        address_of(&o_alice),
        "Erin's address is Alice's"
    );
    let hne = hne(&hn);
    let eve_checks = values_of(&hn1e, "eve");
    let mut fv = kit_fills(
        &[ms1(&x1)],
        &[hn.plate(0), hne.plate(1), hn.plate(2), hn1.plate(2)],
        &eve_checks,
    );
    fv.push(("HOT_RECORD", vec![]));
    let o_eve = run(&fill(&span_args(&l1e, "mr address "), &fv));
    exit(&o_eve, 0);
    assert_eq!(
        address_of(&o_eve),
        address_of(&o_alice),
        "Eve's address is Alice's"
    );
    // One-card guard: at HNE, shape 1.
    let x0rec = record_of(&x0, "m/270028'/1'/2'", NET);
    let erin0 = hne.seat_checks("erin");
    let run1 = |seeds: Vec<String>, keys: Vec<String>, checks: &[String]| {
        Cmd::new("address")
            .card(&hne)
            .net()
            .with(&[
                "--shape", "1", "--epoch", "0", "--slot", "0", "--index", "0",
            ])
            .seeds(&seeds)
            .keys(&keys)
            .checks(checks)
            .tip()
            .go()
    };
    let o = run1(
        vec![words('D', 1), ms1(&x0)],
        vec![hne.plate(0), x0rec.clone()],
        &erin0,
    );
    exit(&o, 0);
    let by_seeds = Cmd::new("address")
        .card(&hne)
        .net()
        .with(&[
            "--shape", "1", "--epoch", "0", "--slot", "0", "--index", "0",
        ])
        .seeds(&[words('B', 0), words('D', 1)])
        .tip()
        .go();
    exit(&by_seeds, 0);
    assert_eq!(address_of(&o), address_of(&by_seeds));
    let o = run1(
        vec![words('D', 1)],
        vec![hne.plate(0), x0rec.clone()],
        &erin0,
    );
    exit(&o, 2);
    holds(
        &err(&o),
        &format!(
            "seat @2, letter {}: no seed and no plate given",
            letter_char(x0.letter())
        ),
    );
    let o = run1(
        vec![ms1(&x0)],
        vec![hne.plate(0), hne.plate(1), x0rec],
        &hne.seat_checks("eve"),
    );
    exit(&o, 0);
    assert_eq!(address_of(&o), address_of(&by_seeds));
}

#[test]
fn fj1_add_at4_chunked_card_runs() {
    let hn = hn();
    let ah = ah(&hn);
    let l = at4_line(&ah, None);
    holds(&l, &format!("--card \"{}\"", hn.strings.join(" ")));
    holds(
        &l,
        &format!("`mr address {} --network testnet ", ah.strings.join(" ")),
    );
    // Alice's kit fills it, split by POSIX shell quoting.
    let alice = values_of(&ah, "alice");
    let fills = kit_fills(&[words('B', 0), words('D', 1)], &[ah.plate(3)], &alice);
    let o = run(&fill(&span_args(&l, "mr address "), &fills));
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1);
}

#[test]
fn fj1_add_hot_parent_seat_unused() {
    let hn = hn();
    let ah = ah(&hn);
    let (x0, _, _) = hot_children();
    let x0l = letter_char(x0.letter());
    let alice = values_of(&ah, "alice");
    let verify = |seeds: Vec<String>| {
        Cmd::new("verify")
            .card(&ah)
            .with(&["--card", &hn.value()])
            .net()
            .seeds(&seeds)
            .keys(&[ah.plate(3)])
            .checks(&alice)
            .go()
    };
    let o = verify(vec![words('B', 0), words('D', 1)]);
    exit(&o, 0);
    let t = out(&o);
    holds(&t, "seat @1 (letter D): sits in no shape of this card");
    holds(
        &t,
        "seat @2: in no shape of this card, which needs no key there; check this seat's seed or plate with a card that uses it",
    );
    assert!(!t.lines().any(|l| l.starts_with("seat @2 (letter")), "{t}");
    let o = verify(vec![words('B', 0), words('D', 1), ms1(&x0)]);
    exit(&o, 0);
    let t = out(&o);
    holds(
        &t,
        &format!("seat @2 (letter {x0l}): sits in no shape of this card"),
    );
    holds(&t, "seat @2: confirmed by the Fingerprints TLV");
    lacks(&at4_line(&ah, None), "\"HOT_RECORD\" ");
    lacks(&at4_line(&ah, None), "HOT_RECORD the ");
}

#[test]
fn fj1_add_at5_text() {
    let n = n();
    let a = a(&n);
    let want: Vec<String> = [(0u8, 1u8), (3, 6)]
        .iter()
        .map(|&(seat, letter)| {
            at5(
                0,
                seat,
                letter,
                &a.strings,
                "testnet",
                None,
                false,
                &[n.strings.clone()],
                true,
            )
        })
        .collect();
    assert_eq!(
        lines_starting(&a, "to sign for shape"),
        want,
        "A's two AT5 lines"
    );
    for l in &want {
        holds(l, "--seeds - --keys KIT_PLATES KIT_SEAT_CHECKS");
        holds(
            l,
            "; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds",
        );
        for bad in [
            "RECORD",
            "hot child",
            "where that seed is the hot child's parent",
        ] {
            lacks(l, bad);
        }
    }
    // SA: one per seat each shape uses, the hot seat never.
    let sa = sa(&n, &a);
    let given = [n.strings.clone(), a.strings.clone()];
    let mut want = Vec::new();
    for (k, seats) in [
        (0usize, vec![(0u8, 1u8), (1, 2), (2, 7)]),
        (1, vec![(0, 1), (1, 2)]),
        (2, vec![(0, 1), (3, 6)]),
    ] {
        for (seat, letter) in seats {
            want.push(at5(
                k,
                seat,
                letter,
                &sa.strings,
                "testnet",
                Some(k),
                false,
                &given,
                true,
            ));
        }
    }
    assert_eq!(
        lines_starting(&sa, "to sign for shape"),
        want,
        "SA's AT5 lines"
    );
}

/// The `--keys` plates of N's three seats a kit new to A's set copies or
/// mints (A's "if new to this set" lines: the filled line for @0, the
/// copy-or-mint lines for @1 and @2 with C1r0's and F2r0's xpubs).
fn new_kit_plates(a: &Made) -> [String; 3] {
    let p0 = mk_plate(
        &mk_cmd_of(&line_with_prefix(
            a,
            "if new to this set, mk1 plate for seat @0 ",
        )),
        None,
    );
    let p1 = mk_plate(
        &mk_cmd_of(&line_with_prefix(
            a,
            "if new to this set, mk1 plate for seat @1 ",
        )),
        Some(&rec('C', 1, 0)),
    );
    let p2 = mk_plate(
        &mk_cmd_of(&line_with_prefix(
            a,
            "if new to this set, mk1 plate for seat @2 ",
        )),
        Some(&rec('F', 2, 0)),
    );
    [p0, p1, p2]
}

#[test]
fn fj1_add_at5_runs() {
    let n = n();
    let a = a(&n);
    let [p0, p1, p2] = new_kit_plates(&a);
    // Dan's line (seat @3, letter G) as his new kit fills it.
    let dan = values_of(&a, "dan");
    let l3 = at5_line(&a, 0, 3);
    let args = span_args(&l3, "mr member ");
    let fills = |seeds: Vec<String>, plates: Vec<String>, checks: &[String]| {
        vec![
            ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
            ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
            ("KIT_SEEDS", seeds),
            ("KIT_PLATES", plates),
            ("KIT_SEAT_CHECKS", check_args(checks)),
        ]
    };
    let three = vec![p0.clone(), p1.clone(), p2.clone()];
    let o = run(&fill(
        &args,
        &fills(vec![words('G', 3)], three.clone(), &dan),
    ));
    exit(&o, 0);
    assert_eq!(
        out(&o).lines().next(),
        Some("policy (for registration on a signer holding one of seats @0, @3; your seed: @3):")
    );
    // STOP 6 Q1 on an addendum (whole-diff r1 b1 I-3, d I-1; mutants F14,
    // F15): each seat's xpub text and seat check by card seat, and the policy
    // key map by card seat; all four lines are on stderr.
    let e = err(&o);
    let v = |seat: u8| {
        sheet_value(&a, seat)
            .split_once('=')
            .expect("a value")
            .1
            .to_owned()
    };
    has_line(
        &e,
        &format!(
            "seat @0: xpub text {}; seat check {}",
            xpub_of(&rec('B', 0, 0)),
            v(0)
        ),
    );
    has_line(
        &e,
        &format!(
            "seat @3: xpub text {}; seat check {}",
            xpub_of(&rec('G', 3, 0)),
            v(3)
        ),
    );
    has_line(&e, "policy key @0 = seat @0; a signer shows it as Key @0");
    has_line(
        &e,
        "policy key @1 = seat @3 (your seed); a signer shows it as Key @1",
    );
    // Run what the recipe prints (whole-diff r1 b1 I-1): both commands of
    // Dan's run carry the chain (`--card N`), so each exits 0 with the seed
    // his kit holds in the placeholder's place.
    let given = [("GIVEN_SEED_1", vec![words('G', 3)])];
    let save = e
        .lines()
        .find(|l| {
            l.contains("save the JSON (this run printed a policy: the JSON is the descriptor form's): `mr member ")
        })
        .expect("the save-the-JSON line")
        .to_owned();
    let mut w = span_args(&save, "mr member ");
    assert_eq!(w[w.len() - 2..], [">", "import.json"]);
    w.truncate(w.len() - 2);
    exit(&run(&fill(&w, &given)), 0);
    let four = e
        .lines()
        .find(|l| {
            l.starts_with(
                "(4) sign on the signers that registered the member's policy: run `mr member ",
            )
        })
        .expect("step (4)")
        .to_owned();
    exit(&run(&fill(&span_args(&four, "mr member "), &given)), 0);
    lacks(&l3, "--kits-updated ");
    // Alice's line (seat @0, letter B) at her kit.
    let alice = [values_of(&a, "alice"), values_of(&n, "alice")].concat();
    let l0 = at5_line(&a, 0, 0);
    let o = run(&fill(
        &span_args(&l0, "mr member "),
        &fills(
            vec![words('B', 0)],
            vec![n.plate(1), n.plate(2), a.plate(3)],
            &alice,
        ),
    ));
    exit(&o, 0);
    assert_eq!(
        out(&o).lines().next(),
        Some("policy (for registration on a signer holding one of seats @0, @3; your seed: @0):")
    );
    // Dan's run with a record "<G3r0>" in place of his seed and plate.
    let mut keys = vec![rec('G', 3, 0)];
    keys.extend(three);
    let o = run(&fill(&args, &fills(vec![], keys, &dan)));
    exit(&o, 2);
    assert_eq!(
        stderr_lines(&o).first().map(String::as_str),
        Some(mr_codec::chain_text::at2(15, &n.set_id).as_str()),
        "AT2 is stderr's first line"
    );
    holds(
        &err(&o),
        "mr: record 1: `member --for-spend` takes mk1 plates as keys",
    );
}

#[test]
fn fj1_add_at5_hot_shape_runs() {
    let hn = hn();
    let hn1 = hn1(&hn);
    let hn1e = hn1e(&hn, &hn1);
    let (_, x1, _) = hot_children();
    let hot_ms1 = ", the hot child's own ms1 plate among them where this kit holds it";
    let parent = "where that seed is the hot child's parent";
    // HN1E: shape 1 (J4_SHAPE_1: @0, @1, @2) has two AT5 lines, @0 and @1.
    let s1: Vec<String> = lines_starting(&hn1e, "to sign for shape 1 with");
    assert_eq!(s1.len(), 2, "{s1:?}");
    holds(&s1[0], "holding seat @0 (letter B)");
    holds(&s1[1], "holding seat @1 (letter D)");
    for l in &s1 {
        holds(l, hot_ms1);
        lacks(l, parent);
    }
    for l in lines_starting(&hn1e, "to sign for shape 0 with") {
        lacks(&l, hot_ms1);
        lacks(&l, parent);
    }
    for l in lines_starting(&hn1e, "to sign for shape") {
        lacks(&l, "RECORD");
    }
    let notes_lines = |kit: &str| -> Vec<String> {
        hn1e.notes(kit)
            .into_iter()
            .filter(|l| l.starts_with("to sign for shape"))
            .collect()
    };
    for l in notes_lines("erin") {
        holds(&l, "holding seat @1 ");
    }
    assert!(
        notes_lines("eve").is_empty(),
        "Eve's notes hold no AT5 line"
    );
    let go = |l: &str, seeds: Vec<String>, plates: Vec<String>, checks: &[String]| {
        let fills = vec![
            ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
            ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
            ("KIT_SEEDS", seeds),
            ("KIT_PLATES", plates),
            ("KIT_SEAT_CHECKS", check_args(checks)),
        ];
        run(&fill(&span_args(l, "mr member "), &fills))
    };
    let first = |o: &std::process::Output| out(o).lines().next().map(str::to_owned);
    // Alice (creator:B,D, no mk1 plate), seat @0's shape-1 line, no `--keys`.
    let alice = values_of(&hn1, "alice");
    let o = go(&s1[0], vec![words('B', 0), words('D', 1)], vec![], &alice);
    exit(&o, 0);
    assert_eq!(
        first(&o).as_deref(),
        Some("policy (for registration on a signer holding one of seats @0, @1, @2):")
    );
    let o = go(&s1[0], vec![words('D', 1)], vec![hn.plate(0)], &alice);
    exit(&o, 2);
    holds(
        &err(&o),
        &format!(
            "seat @2, letter {}: no seed and no plate given",
            letter_char(x1.letter())
        ),
    );
    // Bob's kit (heir:D): HN1's @2 plate, the @0 plate and HN's @2 plate.
    let bob = values_of(&hn1, "bob");
    let o = go(
        &s1[1],
        vec![words('D', 1)],
        vec![hn1.plate(2), hn.plate(0), hn.plate(2)],
        &bob,
    );
    exit(&o, 0);
    assert_eq!(
        first(&o).as_deref(),
        Some(
            "policy (for registration on a signer holding one of seats @0, @1, @2; your seed: @1):"
        )
    );
    // Erin's kit: D's words, X1's ms1 plate, the @0 plate and HN's @2 plate.
    let erin = values_of(&hn1e, "erin");
    let o = go(
        &s1[1],
        vec![words('D', 1), ms1(&x1)],
        vec![hn.plate(0), hn1.plate(2), hn.plate(2)],
        &erin,
    );
    exit(&o, 0);
    assert_eq!(
        first(&o).as_deref(),
        Some(
            "policy (for registration on a signer holding one of seats @0, @1, @2; your seeds: @1, @2):"
        )
    );
}

#[test]
fn fj1_add_at5_passphrase_route() {
    let n = n();
    let a = a(&n);
    let [p0, p1, p2] = new_kit_plates(&a);
    let dan = values_of(&a, "dan");
    let line = at5_line(&a, 0, 3);
    let args = span_args(&line, "mr member ");
    let fills = |plates: Vec<String>| {
        vec![
            ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
            ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
            ("KIT_SEEDS", vec![]),
            ("KIT_PLATES", plates),
            ("KIT_SEAT_CHECKS", check_args(&dan)),
        ]
    };
    let first = |o: &std::process::Output| out(o).lines().next().map(str::to_owned);
    let want_first = "policy (for registration on a signer holding one of seats @0, @3):";
    // Copy route: G's @3 plate from Alice's A kit and his three plates.
    let o = run(&fill(
        &args,
        &fills(vec![a.plate(3), p0.clone(), p1.clone(), p2.clone()]),
    ));
    exit(&o, 0);
    assert_eq!(first(&o).as_deref(), Some(want_first));
    // Record route: "<G3r0>" first among `--keys`.
    let o = run(&fill(
        &args,
        &fills(vec![rec('G', 3, 0), p0.clone(), p1.clone(), p2.clone()]),
    ));
    exit(&o, 2);
    assert_eq!(
        stderr_lines(&o).first().map(String::as_str),
        Some(mr_codec::chain_text::at2(15, &n.set_id).as_str())
    );
    holds(
        &err(&o),
        "mr: record 1: `member --for-spend` takes mk1 plates as keys",
    );
    assert_eq!(err(&o).matches("mk encode --xpub").count(), 1);
    let cmd_line = err(&o)
        .lines()
        .find(|l| l.contains("mk encode --xpub"))
        .expect("an mk encode line")
        .to_owned();
    let plate = mk_plate(&mk_cmd_of(&cmd_line), None);
    assert_eq!(plate, untied_of(&a.plate(3)), "seat @3's key, untied");
    let o = run(&fill(&args, &fills(vec![plate, p0, p1, p2])));
    exit(&o, 0);
    assert_eq!(first(&o).as_deref(), Some(want_first));
    // Hot parent, at HN1E, Alice's seat @0 shape-1 line with B left out.
    let hn = hn();
    let hn1 = hn1(&hn);
    let hn1e = hn1e(&hn, &hn1);
    let (_, x1, _) = hot_children();
    let l = at5_line(&hn1e, 1, 0);
    let args = span_args(&l, "mr member ");
    let alice = values_of(&hn1e, "alice");
    let x1rec = record_of(&x1, "m/270028'/1'/34'", NET);
    let f = |seeds: Vec<String>, plates: Vec<String>| {
        vec![
            ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
            ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
            ("KIT_SEEDS", seeds),
            ("KIT_PLATES", plates),
            ("KIT_SEAT_CHECKS", check_args(&alice)),
        ]
    };
    // HN's plate was cut before HN1 had its hot key: the wallet of both is
    // taken with the consent alone.
    let first_plate = |seeds: Vec<String>, plates: Vec<String>| {
        let mut a = fill(&args, &f(seeds, plates));
        exit(&run(&a), 1);
        a.push("--accept-tie-mismatch".to_owned());
        run(&a)
    };
    let o = first_plate(vec![words('D', 1), ms1(&x1)], vec![hn.plate(0)]);
    exit(&o, 0);
    let o = run(&fill(
        &args,
        &f(vec![words('D', 1)], vec![hn.plate(0), x1rec]),
    ));
    exit(&o, 2);
    holds(&err(&o), "mr: record 2:");
    assert_eq!(err(&o).matches("mk encode --xpub").count(), 1);
    let cmd_line = err(&o)
        .lines()
        .find(|l| l.contains("mk encode --xpub"))
        .expect("an mk encode line")
        .to_owned();
    let plate = mk_plate(&mk_cmd_of(&cmd_line), None);
    assert_eq!(plate, untied_of(&hn1.plate(2)), "seat @2's key, untied");
    let o = first_plate(vec![words('D', 1)], vec![hn.plate(0), plate]);
    exit(&o, 0);
    // Beside the plate that HN1's sheet prints, no consent is asked for.
    let o = run(&fill(
        &args,
        &f(vec![words('D', 1)], vec![hn.plate(0), hn1.plate(2)]),
    ));
    exit(&o, 0);
    // One-card guard, runnable today: at HNE.
    let hne = hne(&hn);
    let (x0, _, _) = hot_children();
    let x0rec = record_of(&x0, "m/270028'/1'/2'", NET);
    let member = |keys: Vec<String>| {
        Cmd::new("member")
            .card(&hne)
            .net()
            .with(&[
                "--shape",
                "1",
                "--epoch",
                "0",
                "--slot",
                "0",
                "--for-spend",
                "--as",
                "policy",
            ])
            .tip()
            .seeds(&[words('D', 1)])
            .keys(&keys)
            .go()
    };
    let o = member(vec![rec('B', 0, 0), x0rec.clone()]);
    exit(&o, 2);
    holds(&err(&o), "record 1");
    lacks(&err(&o), "record 2");
    assert_eq!(err(&o).matches("mk encode --xpub").count(), 1);
    let o = member(vec![hne.plate(0), x0rec.clone()]);
    exit(&o, 2);
    holds(&err(&o), "record 2");
    let cmd_line = err(&o)
        .lines()
        .find(|l| l.contains("mk encode --xpub"))
        .expect("an mk encode line")
        .to_owned();
    let plate = mk_plate(&mk_cmd_of(&cmd_line), None);
    assert_eq!(plate, untied_of(&hne.plate(2)), "seat @2's key, untied");
    let o = member(vec![hne.plate(0), plate]);
    exit(&o, 0);
    assert_eq!(
        out(&o).lines().next(),
        Some(
            "policy (for registration on a signer holding one of seats @0, @1, @2; your seed: @1):"
        )
    );
}

#[test]
fn fj1_add_at5_seat_checks_no_fingerprints() {
    let np = np();
    let ap = ap(&np);
    let b_prime = own_seed_b_prime();
    let l = at5_line(&ap, 0, 0);
    let args = span_args(&l, "mr member ");
    let alice = [values_of(&ap, "alice"), values_of(&np, "alice")].concat();
    let run_with = |seed_words: String| {
        let fills = vec![
            ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
            ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
            ("KIT_SEEDS", vec![seed_words]),
            ("KIT_PLATES", vec![np.plate(1), np.plate(2), ap.plate(3)]),
            ("KIT_SEAT_CHECKS", check_args(&alice)),
        ];
        run(&fill(&args, &fills))
    };
    let o = run_with(b_prime.words_text().to_string());
    exit(&o, 1);
    holds(&err(&o), "a wrong seed or passphrase there");
    exit(&run_with(words('B', 0)), 0);
    // One-card guard, runnable today, on NP.
    let guard = |seeds: String, checks: &[String]| {
        Cmd::new("member")
            .card(&np)
            .net()
            .with(&[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--for-spend",
                "--as",
                "policy",
            ])
            .tip()
            .seeds(&[seeds])
            .keys(&[np.plate(1), np.plate(2)])
            .checks(checks)
    };
    // Without a value the plates still name another wallet than this seed's.
    let o = guard(b_prime.words_text().to_string(), &[]).go();
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: key plates of another wallet may be among these: ",
    );
    let o = guard(b_prime.words_text().to_string(), &[])
        .with(&["--accept-tie-mismatch"])
        .go();
    exit(&o, 0);
    holds(&err(&o), "seat @0: unconfirmed");
    let nv = values_of(&np, "alice");
    let o = guard(b_prime.words_text().to_string(), &nv).go();
    exit(&o, 1);
    holds(
        &err(&o),
        "no value given here names seat @0 (seed 1): a wrong seed or passphrase there",
    );
    exit(&guard(words('B', 0), &nv).go(), 0);
}

/// B′: `own_seed('B', 5, "")`, a seed of letter B that is not B.
fn own_seed_b_prime() -> mr_codec::seeds::Seed {
    crate::root_fixtures::own_seed('B', 5, "")
}

#[test]
fn fj1_add_order_of_an_addition() {
    let n = n();
    let a = a(&n);
    let want = order_of_an_addition(&a.set_id, &a.digest, "testnet");
    let ls = a.lines();
    let at: Vec<usize> = want
        .iter()
        .map(|w| {
            ls.iter()
                .position(|l| l == w)
                .unwrap_or_else(|| panic!("no {w:?}"))
        })
        .collect();
    assert!(at[0] < at[1] && at[1] < at[2], "in order");
    let last_kit = ls
        .iter()
        .rposition(|l| l.starts_with("kit "))
        .expect("kit sheets");
    assert!(last_kit < at[0], "after the kit sheets");
    let at4 = ls
        .iter()
        .position(|l| l.starts_with("no address is printed for this card yet"))
        .expect("AT4");
    assert!(at[2] < at4, "before AT4");
}

#[test]
fn fj1_add_order_commands_run() {
    let n = n();
    let a = a(&n);
    // At Carol's kit: `mr verify A --digest <dA>` and the full `mr verify`.
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .with(&["--digest", &a.digest])
        .go();
    exit(&o, 0);
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&n)
        .seeds(&[words('F', 2)])
        .keys(&[n.plate(0), n.plate(1), a.plate(3)])
        .go();
    exit(&o, 0);
    let live: Vec<String> = out(&o)
        .lines()
        .filter(|l| l.contains("still live on card"))
        .map(str::to_owned)
        .collect();
    let (da, dn) = (&a.digest, &n.digest);
    assert_eq!(
        live,
        vec![
            format!("seat @0 (letter B): still live on card {da}, in shape 0"),
            format!("seat @0 (letter B): still live on card {dn}, in shapes 0 and 1"),
            format!("seat @1 (letter C): still live on card {dn}, in shapes 0 and 1"),
            format!("seat @2 (letter F): still live on card {dn}, in shape 0"),
            format!("seat @3 (letter G): still live on card {da}, in shape 0"),
        ]
    );
    lacks(&all(&o), "replaced on card");
}

/// The mk1-plates line of `kit` in `m`: its main list's.
fn mk1_line(m: &Made, kit: &str) -> Option<String> {
    m.kit(kit)
        .into_iter()
        .find(|l| l.starts_with("  mk1 plates:"))
}

#[test]
fn fj1_add_kit_sheets_new_seats_only() {
    let n = n();
    let a = a(&n);
    for kit in ["alice", "bob", "carol"] {
        let l = mk1_line(&a, kit).unwrap_or_else(|| panic!("kit {kit} has no mk1 plates line"));
        assert!(l.contains("@3"), "{l}");
        for old in ["@0", "@1", "@2"] {
            lacks(&l, old);
        }
    }
    assert!(
        a.kit("dan").iter().any(|l| l == "  ms1 plates: seed G"),
        "G's ms1 plate is in Dan's kit"
    );
    let id = &a.set_id;
    for kit in ["alice", "bob", "carol", "dan"] {
        let notes = a.notes(kit);
        assert!(notes.iter().any(|l| l == &format!("set id {id}")), "{kit}");
        assert!(
            notes
                .iter()
                .any(|l| l.starts_with(&format!("card digest {}", a.digest))),
            "{kit}"
        );
    }
    let values = sheet_values(&a.stdout);
    assert!(
        values.contains_key(&(a.set_id.clone(), 0)) || values.contains_key(&(a.set_id.clone(), 3))
    );
    for (_, i) in values.keys().filter(|(sid, _)| *sid == a.set_id) {
        assert!(*i == 0 || *i == 3, "A's values are for its used seats only");
    }
}

#[test]
#[allow(clippy::type_complexity)]
fn fj1_add_kit_sheet_new_kit_part() {
    let n = n();
    let a = a(&n);
    let copy = format!(
        "  {}",
        new_kit_copies(&[(n.digest.clone(), n.set_id.clone())])
    );
    let keyname = |seat: u8, letter: u8| ChainKeyName {
        seat,
        round: 0,
        letter,
    };
    let b = |seats: &[(u8, u8)]| {
        format!(
            "  {}",
            new_kit_mk1(
                &seats
                    .iter()
                    .map(|&(s, l)| keyname(s, l))
                    .collect::<Vec<_>>()
            )
        )
    };
    let ms = |seed: &str| format!("  {}", new_kit_ms1(&[format!("seed {seed}")]));
    // (kit, its mk1 seats (seat, letter), its ms1 line)
    let cases: [(&str, Vec<(u8, u8)>, Option<String>); 4] = [
        ("dan", vec![(0, 1), (1, 2), (2, 5)], None),
        ("alice", vec![(1, 2), (2, 5)], Some(ms("B"))),
        ("bob", vec![(0, 1), (2, 5)], Some(ms("C"))),
        ("carol", vec![(0, 1), (1, 2)], Some(ms("F"))),
    ];
    for (kit, seats, ms1_line) in cases {
        let k = a.kit(kit);
        let at = k
            .iter()
            .position(|l| *l == copy)
            .unwrap_or_else(|| panic!("kit {kit}: no copy line in {k:#?}"));
        assert!(
            at > 0 && k[at - 1].starts_with("  mk1 plates:"),
            "kit {kit}: right after mk1 plates"
        );
        assert_eq!(k[at + 1], b(&seats), "kit {kit}");
        match ms1_line {
            Some(l) => assert_eq!(k[at + 2], l, "kit {kit}"),
            None => assert!(
                !k.get(at + 2)
                    .is_some_and(|l| l.starts_with("  if this kit is new to this set")),
                "kit {kit}: no third line"
            ),
        }
    }
    // Right after A's "kit mk1 plate for seat @3" line, exactly three lines.
    let ls = a.lines();
    let at = ls
        .iter()
        .position(|l| l.starts_with("kit mk1 plate for seat @3:"))
        .expect("seat @3's plate line");
    // The run has no key of seats @1 and @2, so no tie of N is known.
    let cmd0 = format!(
        "`mk encode --xpub {} --origin-fingerprint {} --origin-path \"m/270028'/1'/0'\" {}`",
        xpub_of(&rec('B', 0, 0)),
        fp(&seed('B', 0)),
        tie_flags(&[])
    );
    let names = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    let want = [
        chain_key_copy_or_run(
            &keyname(0, 1),
            &n.digest,
            &cmd0,
            &names(&["bob", "carol", "dan"]),
        ),
        chain_key_copy_or_mint(
            &keyname(1, 2),
            &n.digest,
            &format!("--origin-fingerprint {}", fp(&seed('C', 1))),
            "m/270028'/1'/1'",
            "",
            KeySource::Seed(2),
            &names(&["alice", "carol", "dan"]),
        ),
        chain_key_copy_or_mint(
            &keyname(2, 5),
            &n.digest,
            &format!("--origin-fingerprint {}", fp(&seed('F', 2))),
            "m/270028'/1'/2'",
            "",
            KeySource::Seed(5),
            &names(&["alice", "bob", "dan"]),
        ),
    ];
    assert_eq!(&ls[at + 1..at + 4], &want[..]);
    assert_eq!(
        ls.iter()
            .filter(|l| l.starts_with("if new to this set, mk1 plate for"))
            .count(),
        3
    );
    assert!(
        ls.iter().any(|l| l == "4 kit mk1 plates + 0 extra plates"),
        "@3's plates only"
    );
    // Run what you print: seats @1 and @2 with C1r0's and F2r0's xpubs make N's plates
    // without their ties.
    let [p0, p1, p2] = new_kit_plates(&a);
    assert_eq!(p1, untied_of(&n.plate(1)));
    assert_eq!(p2, untied_of(&n.plate(2)));
    // Dan's kit so made: his AT5 line and `mr verify`, each exit 0.
    let dan = values_of(&a, "dan");
    let l = at5_line(&a, 0, 3);
    let fills = vec![
        ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
        ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
        ("KIT_SEEDS", vec![words('G', 3)]),
        ("KIT_PLATES", vec![p0.clone(), p1.clone(), p2.clone()]),
        ("KIT_SEAT_CHECKS", check_args(&dan)),
    ];
    exit(&run(&fill(&span_args(&l, "mr member "), &fills)), 0);
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&n)
        .seeds(&[words('G', 3)])
        .keys(&[p0, p1, p2])
        .go();
    exit(&o, 0);
}

#[test]
fn fj1_add_seat_check_wallet_half() {
    let n = n();
    let a = a(&n);
    let run_v = |keys: Vec<String>, checks: &[String]| {
        Cmd::new("verify")
            .card(&a)
            .net()
            .flag_card(&n)
            .keys(&keys)
            .checks(checks)
            .go()
    };
    let o = run_v(vec![n.plate(0), n.plate(1), n.plate(2), a.plate(3)], &[]);
    exit(&o, 0);
    lacks(&all(&o), "no seat check printed");
    let printed = |seat: u8| -> String {
        let p = format!("seat @{seat}: filled by plate");
        let l = out(&o)
            .lines()
            .find(|l| l.starts_with(&p))
            .unwrap_or_else(|| panic!("no seat @{seat} line in:\n{}", out(&o)))
            .to_owned();
        let at = l.find("sc:").expect("a seat check");
        l[at..at + 3 + 39].to_owned()
    };
    let values = [sheet_value(&a, 0), sheet_value(&a, 3)];
    for (seat, v) in [(0u8, &values[0]), (3, &values[1])] {
        assert!(v.ends_with(&printed(seat)), "{v} vs {}", printed(seat));
    }
    // The same run given those values; and `member --for-spend` with the
    // keys for the seats A's shapes use alone.
    exit(
        &run_v(
            vec![n.plate(0), n.plate(1), n.plate(2), a.plate(3)],
            &values,
        ),
        0,
    );
    let o = Cmd::new("member")
        .card(&a)
        .net()
        .flag_card(&n)
        .with(&["--epoch", "0", "--slot", "0", "--for-spend"])
        .keys(&[n.plate(0), a.plate(3)])
        .checks(&values)
        .tip()
        .go();
    exit(&o, 0);
}

#[test]
fn fj1_add_chain_checks_on_new_card() {
    let n = n();
    // `@0=B0r1` (round 1 where N has round 0): today's path refusal.
    let o = create_output(&swap(a_args(&n, &[]), &key('B', 0, 0), &key('B', 0, 1)));
    exit(&o, 2);
    holds(&err(&o), "m/270028'/1'/0'");
    // Codec half: `Chain::read` on a hand-built new card with N refuses each
    // of the chain checks 1 to 7 (`fj1_chain_wide_checks_texts`).
    // J1 plan Q5: a key at seat @1, in no shape of A: refused.
    let mut args = a_args(&n, &[]);
    let at = args
        .iter()
        .position(|x| *x == key('G', 3, 0))
        .expect("G's key");
    args.insert(at, key('C', 1, 0));
    let o = create_output(&args);
    exit(&o, 2);
    stderr_is(
        &o,
        &[format!(
            "mr: {}",
            mr_codec::chain_text::addendum_key_unused(1)
        )],
    );
    // Run as it says: A's command as written.
    exit(&a_out(&n, &[]), 0);
    // Step 10's chain-wide check over the chain with the new card in it
    // (whole-diff r1 c I-1): chain check 5, a shape the chain already holds
    // (the new card's digest is the second one named), and chain check 4,
    // the hot seat in a second shape.
    let line_of = |o: &std::process::Output, head: &str, tail: &str| -> String {
        stderr_lines(o)
            .into_iter()
            .find(|l| l.starts_with(head) && l.ends_with(tail))
            .unwrap_or_else(|| panic!("no line {head:?} .. {tail:?} in:\n{}", all(o)))
    };
    let mut same = s(&[
        "--addendum-to",
        &n.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1,@2))"]),
        "--keys",
    ]);
    same.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    same.extend(roles(&N_ROLES));
    let o = create_output(&same);
    exit(&o, 2);
    line_of(
        &o,
        &format!("mr: shape 0 of card {} and shape 0 of card ", n.digest),
        " are the same shape: a chain holds each shape once",
    );
    let hn = hn();
    let (x0, _, _) = hot_children();
    let mut hot = s(&[
        "--addendum-to",
        &hn.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),pk(@2)))"]),
        "--keys",
    ]);
    hot.extend([key('B', 0, 0), format!("@2={}", record_at(&x0, 2, 0))]);
    hot.extend(roles(&HN_ROLES));
    let o = create_output(&hot);
    exit(&o, 2);
    line_of(
        &o,
        &format!(
            "mr: seat @2, the hot seat, is in shape 1 of card {} and in shape 0 of card ",
            hn.digest
        ),
        ": the hot seat is in one shape of a chain",
    );
}

#[test]
fn fj1_create_checklist_verify_runs() {
    // Run what you print (whole-diff r1 O1): the closing checklist's
    // seat-check step on a chain run ends its `mr verify` command with
    // `<chain cards>`, so a parent seat's plate meets no AT10. The creator
    // fills it as the step says: a key for every seat.
    let n = n();
    let a = a(&n);
    let step = a
        .lines()
        .into_iter()
        .find(|l| l.contains("compare the seat check of every seat a plate fills"))
        .unwrap_or_else(|| panic!("no seat-check step in:\n{}", a.stdout));
    let w = span_args(&step, "mr verify ");
    let fills = vec![
        ("MR1_CARD", a.strings.clone()),
        ("SEEDS", vec![words('B', 0)]),
        ("KEY_1", vec![n.plate(1), n.plate(2)]),
        ("KEY_2", vec![a.plate(3)]),
    ];
    let cmd = fill(&w, &fills);
    assert_eq!(
        cmd[cmd.len() - 2..],
        ["--card".to_owned(), n.value()],
        "the step ends with the chain: `--card <N's strings>`"
    );
    exit(&run(&cmd), 0);
}

#[test]
fn fj1_add_sibling_exemption() {
    let n = n();
    let args = a_args(&n, &["--sibling", &n.value()]);
    let o = run_with_stdin_create(&args);
    exit(&o, 0);
    lacks(&all(&o), "collision");
    sibling_collision_remedy(&n);
}

/// Y, another set on seed B at seat @0's path (N's shapes, seat map B,L,M).
fn y_parent_seat() -> Made {
    let mut v = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "B,L,M",
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('L', 1, 0), key('M', 2, 0)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:L",
        "carol=cosigner:M",
    ]));
    v.push("--hot-cold-seed".to_owned());
    create(&v)
}

/// Y2, another set on seed G's key at seat @3's path, its letter typed H
/// (`--accept-typed-letter`), so that A's seat @3 letter G meets no AT15.
fn y_new_seat() -> Made {
    let mut v = s(&[
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1,@2,@3))"]),
        "--seat-map",
        "K,L,M,H",
        "--accept-typed-letter",
        "@3",
        "--keys",
    ]);
    v.extend([
        key('K', 0, 0),
        key('L', 1, 0),
        key('M', 2, 0),
        key('G', 3, 0),
    ]);
    v.extend(roles(&[
        "alice=creator:K",
        "bob=heir:L",
        "carol=cosigner:M",
        "dan=cosigner:H",
    ]));
    v.push("--hot-cold-seed".to_owned());
    create(&v)
}

/// The addendum run's sibling-collision refusal (whole-diff r2 I-1): the
/// card seat is printed, not the index among the used seats, and the remedy
/// is the one an addendum run can take, each run as printed.
fn sibling_collision_remedy(n: &Made) {
    let y = y_parent_seat();
    let y2 = y_new_seat();
    sibling_parent_seat_text(n, &y);
    sibling_parent_seat_remedy_runs(n, &y);
    sibling_new_seat_text(n, &y2);
    sibling_new_seat_remedy_runs(n, &y2);
    sibling_card_seat_printed(n, &y2);
    sibling_letter_reuse_card_seat(n);
}

/// (a) A parent card's seat: Y is a set on seed B at seat @0's path.
fn sibling_parent_seat_text(n: &Made, y: &Made) {
    let o = create_output(&a_args(n, &["--sibling", &y.value()]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: this card's seat @0 collides with set {}'s seat @0 (the same master fingerprint at the same origin path): one key on two cards; an addendum cannot change a seat's round: for a seat of the parent card, give it a new round on a successor of the live card (`mr create --supersedes <live card> --replace @0`, §5d), then make this addendum on that successor",
            y.set_id
        ),
    );
}

fn sibling_parent_seat_remedy_runs(n: &Made, y: &Made) {
    // The old remedies are usage errors on this run.
    clap_conflict(&create_output(&a_args(
        n,
        &["--sibling", &y.value(), "--round", "@0=1"],
    )));
    clap_conflict(&create_output(&a_args(
        n,
        &["--sibling", &y.value(), "--replace", "@0"],
    )));
    // Run as printed: the successor with `--replace @0` (seat @0's key at
    // round 1, seed B's own word 1), then the addendum on that successor.
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", word1('B', 0)),
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('C', 1, 0), key('F', 2, 0)]);
    v.extend(roles(&N_ROLES));
    v.push("--hot-cold-seed".to_owned());
    let succ = create(&v);
    let o = create_output(&swap(
        a_args(
            &succ,
            &[
                "--card",
                &n.value(),
                "--no-other-retired-cards",
                "--sibling",
                &y.value(),
            ],
        ),
        &key('B', 0, 0),
        &key('B', 0, 1),
    ));
    exit(&o, 0);
}

/// (b) A new seat: Y2 is a set on seed G at seat @3's path.
fn sibling_new_seat_text(n: &Made, y2: &Made) {
    let o = create_output(&a_args(n, &["--sibling", &y2.value()]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: this card's seat @3 collides with set {}'s seat @3 (the same master fingerprint at the same origin path): one key on two cards; an addendum cannot change a seat's round: for a new seat, give it another seed (`--word1 @3=WORD1`), or, for a move, every seat's (§4)",
            y2.set_id
        ),
    );
}

fn sibling_new_seat_remedy_runs(n: &Made, y2: &Made) {
    // Run as printed: `--word1 @3=WORD1` of another seed (I) for seat @3.
    let mut v = a_args(n, &["--sibling", &y2.value()]);
    for (from, to) in [
        (
            format!("@3={}", word1('G', 3)),
            format!("@3={}", word1('I', 3)),
        ),
        (key('G', 3, 0), key('I', 3, 0)),
        ("dan=cosigner:G".to_owned(), "dan=cosigner:I".to_owned()),
    ] {
        v = swap(v, &from, &to);
    }
    exit(&create_output(&v), 0);
}

/// (c) A's seats are @0 and @3, so A's second used seat is the card seat
/// @3, not the index @1 (whole-diff r2 I-1, the reviewer's Y2 case).
fn sibling_card_seat_printed(n: &Made, y2: &Made) {
    let o = create_output(&a_args(n, &["--sibling", &y2.value()]));
    exit(&o, 2);
    let head = format!(
        "mr: this card's seat @3 collides with set {}'s seat @3 (",
        y2.set_id
    );
    assert!(
        stderr_lines(&o).iter().any(|l| l.starts_with(&head)),
        "no line starting {head:?} in:\n{}",
        err(&o)
    );
    lacks(&err(&o), "seat @1");
}

/// Y4, another set whose seat @1 is letter C on another seed (`--seat-map
/// K,C,M`, seat @1's key from seed L, its letter typed).
fn y_letter_c() -> Made {
    let mut v = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "K,C,M",
        "--accept-typed-letter",
        "@1",
        "--keys",
    ]);
    v.extend([key('K', 0, 0), key('L', 1, 0), key('M', 2, 0)]);
    v.extend(roles(&[
        "alice=creator:K",
        "bob=heir:C",
        "carol=cosigner:M",
    ]));
    v.push("--hot-cold-seed".to_owned());
    create(&v)
}

/// (d) The letter-reuse warning names the card seat (whole-diff r3 I-1):
/// A2 uses seats @1 (Bob, letter C) and @3, so Y4's letter C is reused at
/// seat @1, not @0 (the index among the used seats is 0).
fn sibling_letter_reuse_card_seat(n: &Made) {
    let a = a(n);
    let y4 = y_letter_c();
    let o = create_output(&a2_args(n, &a, &["--sibling", &y4.value()]));
    exit(&o, 0);
    let line = format!(
        "warning: the seed of seat @1 has letter C, as set {}'s seat @1, which is another seed: while that set's plates stay in the kits (§4), an heir holds two seeds of letter C; choose another letter unless the old seed's plates are gone",
        y4.set_id
    );
    has_line(&err(&o), &line);
    // The kit sheet's sibling note is the same text without "warning: ".
    holds(
        &out(&o),
        line.strip_prefix("warning: ").expect("the warning prefix"),
    );
    lacks(&all(&o), "the seed of seat @0");
}

/// `create` with `args`, `--network testnet` and the tip, but no
/// `--no-other-cards-on-these-paths` (the run gives `--sibling`).
fn run_with_stdin_create(args: &[String]) -> std::process::Output {
    create_output(args)
}

#[test]
fn fj1_create_flag_addendum_to() {
    let n = n();
    exit(&a_out(&n, &[]), 0);
    let o = Cmd::new("create").with(&["--help"]).go();
    exit(&o, 0);
    for flag in [
        "--addendum-to",
        "--supersedes",
        "--replace",
        "--card",
        "--no-other-addenda",
    ] {
        holds(&out(&o), flag);
    }
}

#[test]
fn fj1_create_flag_no_other_addenda() {
    let n = n();
    exit(&a_out(&n, &[]), 0);
    holds(
        &out(&Cmd::new("create").with(&["--help"]).go()),
        "--no-other-addenda",
    );
}

// ---- P7 (spec section 18, item 10 (g) and (h)): a card without fingerprints ----

/// The passphrase of seed B in the P7 rows' cards.
const PP_B: &str = "x";

/// Seed B of seat @0 with passphrase [`PP_B`].
fn pp_b() -> mr_codec::seeds::Seed {
    crate::root_fixtures::own_seed('B', 0, PP_B)
}

/// Fixture NP with seat @0's key exported from seed B with its passphrase.
fn np_pass() -> Made {
    let mut a = n_args(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ]);
    a = swap(
        a,
        &key('B', 0, 0),
        &format!("@0={}", record_at(&pp_b(), 0, 0)),
    );
    create(&a)
}

/// Fixture AP on [`np_pass`], seat @0 as there.
fn ap_pass(np: &Made) -> Made {
    create(&swap(
        a_args(np, &[]),
        &key('B', 0, 0),
        &format!("@0={}", record_at(&pp_b(), 0, 0)),
    ))
}

/// The clause of spec section 18 item 10, as AT5 and AT14 print it.
const PP_CLAUSE: &str = "a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds";

/// Alice's seat-check values with seat @0's left out (a kit with no value
/// for the seat seed B fills).
fn alice_without_seat0(np: &Made, ap: &Made) -> Vec<String> {
    [values_of(ap, "alice"), values_of(np, "alice")]
        .concat()
        .into_iter()
        .filter(|v| !v.contains(":@0="))
        .collect()
}

#[test]
fn pp_rv_at5_nofp_value_checks_passphrase() {
    let np = np();
    let ap = ap(&np);
    let l = at5_line(&ap, 0, 0);
    holds(
        &l,
        &format!(
            "leaving `--seeds -` out when no seed is given and `--keys` out when no mk1 plate is given; {PP_CLAUSE}; this card carries no fingerprints, so only a `--seat-check` value checks that passphrase here"
        ),
    );
    lacks(&l, "takes no passphrase yet");
    let args = span_args(&l, "mr member ");
    let alice = [values_of(&ap, "alice"), values_of(&np, "alice")].concat();
    let fills = vec![
        ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
        ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
        ("KIT_SEEDS", vec![words('B', 0)]),
        ("KIT_PLATES", vec![np.plate(1), np.plate(2), ap.plate(3)]),
        ("KIT_SEAT_CHECKS", check_args(&alice)),
    ];
    let filled = fill(&args, &fills);
    // Seed B given a passphrase it does not have: the kit's value refuses it.
    let mut with_flag = filled.clone();
    with_flag.extend(s(&["--passphrase-stdin", "1"]));
    let o = crate::m13a_common::run_with_stdin(&with_flag, "x\n");
    exit(&o, 1);
    holds(&err(&o), "a wrong seed or passphrase there");
    // With no flag: the seed as the value was made from it.
    exit(&run(&filled), 0);
}

#[test]
fn pp_rv_at5_nofp_no_value_record_route() {
    let np = np_pass();
    let ap = ap_pass(&np);
    let l = at5_line(&ap, 0, 0);
    holds(
        &l,
        "this card carries no fingerprints, so only a `--seat-check` value checks that passphrase here (`mr member --for-spend` takes no record and refuses no unconfirmed seed): where this kit's notes give no `--seat-check` value, first run `mr verify",
    );
    holds(
        &l,
        "where this kit keeps no such record, register no policy here with that seed",
    );
    let record = format!("@0={}", record_at(&pp_b(), 0, 0));
    let plates = vec![np.plate(1), np.plate(2), ap.plate(3)];
    // The `verify` step: this command's seeds, passphrase flags and keys, and
    // the kept record; the chain cards are the printed command's.
    let vargs = |extra: &[&str]| {
        let mut v = vec![
            "verify".to_owned(),
            ap.value(),
            "--network".to_owned(),
            "testnet".to_owned(),
            "--card".to_owned(),
            np.value(),
            "--seeds".to_owned(),
            words('B', 0),
            "--keys".to_owned(),
        ];
        v.extend(plates.iter().cloned());
        v.push(record.clone());
        v.extend(s(extra));
        v
    };
    let o = crate::m13a_common::run_with_stdin(&vargs(&["--passphrase-stdin", "1"]), "y\n");
    exit(&o, 1);
    let o = crate::m13a_common::run_with_stdin(&vargs(&["--passphrase-stdin", "1"]), "x\n");
    exit(&o, 0);
    holds(&out(&o), "verify: passed");
    let sc = out(&o)
        .lines()
        .find(|l| l.starts_with("record ") && l.contains("→ seat @0, sc:"))
        .unwrap_or_else(|| panic!("no record line in:\n{}", out(&o)))
        .split("sc:")
        .nth(1)
        .expect("a value")
        .trim()
        .to_owned();
    // AT5 with that value and no other for seat @0.
    let args = span_args(&l, "mr member ");
    let mut checks = alice_without_seat0(&np, &ap);
    checks.push(format!("@0=sc:{sc}"));
    let fills = vec![
        ("H", s(&[&crate::m11_common::TIP.0.to_string()])),
        ("T", s(&[&crate::m11_common::TIP.1.to_string()])),
        ("KIT_SEEDS", vec![words('B', 0)]),
        ("KIT_PLATES", plates.clone()),
        ("KIT_SEAT_CHECKS", check_args(&checks)),
    ];
    let mut filled = fill(&args, &fills);
    filled.extend(s(&["--passphrase-stdin", "1"]));
    exit(&crate::m13a_common::run_with_stdin(&filled, "y\n"), 1);
    exit(&crate::m13a_common::run_with_stdin(&filled, "x\n"), 0);
}

/// One key is one key, whatever parent fingerprint the record of a kept seat
/// states: a later card takes it.
#[test]
fn later_card_takes_a_kept_key_of_another_parent() {
    let uk = uk();
    let kept = key('B', 0, 0);
    let text = xpub_of(&kept);
    for parent in [[0; 4], [0x0b, 0xad, 0xca, 0xfe]] {
        let mut x: bitcoin::bip32::Xpub = text.parse().expect("an xpub");
        assert_ne!(x.parent_fingerprint.to_bytes(), parent);
        x.parent_fingerprint = parent.into();
        let args: Vec<String> = a_args(&uk, &[])
            .into_iter()
            .map(|a| {
                if a == kept {
                    a.replace(&text, &x.to_string())
                } else {
                    a
                }
            })
            .collect();
        assert!(args.iter().any(|a| a.contains(&x.to_string())));
        create(&args);
    }
}

/// `member --as descriptor` names the card's seats, not the shape's, whose
/// printed xpub has parent fingerprint 0, and says nothing where all are
/// known.
#[test]
fn member_descriptor_names_the_seats_of_unknown_parent() {
    const NOTE: &str = "no parent fingerprint is known for ";
    let uk = uk();
    let new = key('G', 3, 0);
    let text = xpub_of(&new);
    let mut x: bitcoin::bip32::Xpub = text.parse().expect("an xpub");
    x.parent_fingerprint = Default::default();
    let plate = |xpub: &str, letter: char, seat: usize| {
        plate_of(&format!(
            "mk encode --xpub {xpub} --origin-fingerprint {} --origin-path \"m/270028'/1'/{seat}'\" --untied",
            fp(&seed(letter, seat))
        ))
    };
    for (given, noted) in [(text.clone(), false), (x.to_string(), true)] {
        let args: Vec<String> = a_args(&uk, &[])
            .into_iter()
            .map(|a| {
                if a == new {
                    a.replace(&text, &given)
                } else {
                    a
                }
            })
            .collect();
        // Shape 0 is `wsh(multi(2,@0,@3))`.
        let card = create(&args);
        let o = Cmd::new("member")
            .card(&card)
            .net()
            .tip()
            .flag_card(&uk)
            .with(&["--epoch", "0", "--slot", "0", "--as", "descriptor"])
            .with(&["--kits-updated", &card.digest])
            .keys(&[
                plate(&xpub_of(&rec('B', 0, 0)), 'B', 0),
                plate(&given, 'G', 3),
            ])
            .go();
        exit(&o, 0);
        holds(&out(&o), &given);
        if noted {
            holds(&all(&o), &format!("{NOTE}@3: "));
        } else {
            lacks(&all(&o), NOTE);
        }
    }
}

#[test]
fn pp_rv_at14_nofp_no_value_record() {
    let np = np_pass();
    let ap = ap_pass(&np);
    let l = at4_line(&ap, None);
    holds(
        &l,
        "this card carries no fingerprints, so only a `--seat-check` value or a device record checks that passphrase here",
    );
    holds(
        &l,
        "where this kit keeps no such record, take no address here with that seed",
    );
    let record = format!("@0={}", record_at(&pp_b(), 0, 0));
    let args = span_args(&l, "mr address ");
    let checks = alice_without_seat0(&np, &ap);
    let fills = kit_fills(
        &[words('B', 0)],
        &[np.plate(1), np.plate(2), ap.plate(3), record],
        &checks,
    );
    let mut filled = fill(&args, &fills);
    filled.extend(s(&["--passphrase-stdin", "1"]));
    let o = crate::m13a_common::run_with_stdin(&filled, "y\n");
    exit(&o, 1);
    let o = crate::m13a_common::run_with_stdin(&filled, "x\n");
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1, "{}", all(&o));
}

/// `record` with its xpub's parent fingerprint set to `parent`.
fn with_parent(record: &str, parent: [u8; 4]) -> String {
    let text = xpub_of(record);
    let mut x: bitcoin::bip32::Xpub = text.parse().expect("an xpub");
    x.parent_fingerprint = parent.into();
    record.replace(&text, &x.to_string())
}

/// Errata E157, *Two sources*: a known parent fingerprint goes before
/// `00000000`, whichever of the card and the given key states it; of two known
/// ones that differ the given key's is used, with a warning.
#[test]
fn known_parent_goes_before_an_unknown_one() {
    const NONE: [u8; 4] = [0; 4];
    const OTHER: [u8; 4] = [0x0b, 0xad, 0xca, 0xfe];
    const WARNS: &str = "states the parent fingerprint";
    let uk = uk();
    let own = account_key(&rec('B', 0, 0)).parent_fingerprint;
    // A later card whose kept key is given with `parent`.
    let later = |parent: [u8; 4]| {
        let args: Vec<String> = a_args(&uk, &[])
            .into_iter()
            .map(|x| {
                if x == key('B', 0, 0) {
                    with_parent(&x, parent)
                } else {
                    x
                }
            })
            .collect();
        create(&args)
    };
    let parent_of = |m: &Made| {
        let keys = m.card().descriptor().tlv.pubkeys.clone();
        pubkey_of(&keys.expect("a Pubkeys TLV"), 0).parent_fingerprint
    };
    let same = later(own);
    let none = later(NONE);
    assert_eq!(parent_of(&none), own, "the card's parent is kept");
    assert_eq!(none.strings, same.strings, "one card, whatever was given");
    assert_eq!(parent_of(&later(OTHER)), OTHER, "the given key's");

    // The printed xpub, from the card with a plate beside it.
    let plate = |parent: [u8; 4]| {
        plate_of(&format!(
            "mk encode --xpub {} --origin-fingerprint {} --origin-path \"m/270028'/1'/0'\" --untied",
            xpub_of(&with_parent(&rec('B', 0, 0), parent)),
            fp(&seed('B', 0))
        ))
    };
    let export = |parent: [u8; 4]| {
        let o = Cmd::new("export")
            .card(&uk)
            .net()
            .tip()
            .keys(&[plate(parent)])
            .go();
        exit(&o, 0);
        o
    };
    let printed = |o: &std::process::Output, parent: [u8; 4]| {
        holds(&out(o), &xpub_of(&with_parent(&rec('B', 0, 0), parent)));
    };
    let o = export(NONE);
    printed(&o, own);
    lacks(&err(&o), WARNS);
    let o = export(OTHER);
    printed(&o, OTHER);
    holds(&err(&o), WARNS);
    let o = export(own);
    printed(&o, own);
    lacks(&err(&o), WARNS);
}

/// Another parent fingerprint than any test key's.
const OTHER_PARENT: [u8; 4] = [0x0b, 0xad, 0xca, 0xfe];

/// The warning of errata E157, *Two sources*, for seat @0.
fn two_parents(from: &str, a: &str, rest: &str, b: &str) -> String {
    format!(
        "warning: seat @0: {from} states the parent fingerprint {a}, {rest} states {b}: the key and the addresses are the same, but only one of the two xpub texts is the signer's own: compare them with the signer; {from}'s is used"
    )
}

/// The parent fingerprint of B0r0's xpub, as the texts print it.
fn own_parent() -> String {
    let key = account_key(&rec('B', 0, 0));
    bitcoin::bip32::Fingerprint::from(key.parent_fingerprint).to_string()
}

/// `upgrade` of UK's md1 whose entry of seat @0 states `md1`, with B0r0's
/// record stating `given` when there is one.
fn uk_of(md1: [u8; 4], given: Option<[u8; 4]>) -> (std::process::Output, Made) {
    uk_declaring(&fp(&seed('B', 0)), md1, given)
}

/// [`uk_of`], its md1 declaring master fingerprint `declared` for seat @0.
fn uk_declaring(
    declared: &str,
    md1: [u8; 4],
    given: Option<[u8; 4]>,
) -> (std::process::Output, Made) {
    let strings = uk_md1();
    let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
    let mut d = md_codec::chunk::reassemble(&refs).expect("UK's md1");
    let keys = d.tlv.pubkeys.as_mut().expect("a Pubkeys TLV");
    keys[0].1.parent_fingerprint = md1;
    let declared: bitcoin::bip32::Fingerprint = declared.parse().expect("a fingerprint");
    d.tlv.fingerprints.as_mut().expect("a Fingerprints TLV")[0].1 = declared.to_bytes();
    let mut a = s(&["upgrade"]);
    a.extend(mr_codec::card::md1_card(&d).expect("md1 card").strings);
    a.extend(s(&[
        "--network",
        "testnet",
        "--room",
        "4",
        "--preset",
        "none",
    ]));
    a.extend(s(&[
        "--no-other-cards-on-these-paths",
        "--seat-map",
        "B,C,F",
    ]));
    for i in 0..3 {
        a.extend(s(&["--accept-typed-letter", &format!("@{i}")]));
    }
    if let Some(p) = given {
        a.extend(s(&["--keys", &with_parent(&key('B', 0, 0), p)]));
    }
    a.extend(roles(&N_ROLES));
    a.extend(tip());
    let o = crate::m13a_common::run_with_stdin(&a, DEVICE);
    let m = made_from(&a, &o);
    (o, m)
}

/// The parent fingerprint that `m`'s card states for seat @0.
fn parent_at_0(m: &Made) -> [u8; 4] {
    let keys = m.card().descriptor().tlv.pubkeys.clone();
    pubkey_of(&keys.expect("a Pubkeys TLV"), 0).parent_fingerprint
}

/// Errata E157, *Two sources*: two known parents that differ give one
/// warning, exit status unchanged, and none where a seed fills the seat.
#[test]
fn two_known_parents_of_one_key_are_named() {
    let uk = uk();
    let own = own_parent();
    let plate = plate_of(&format!(
        "mk encode --xpub {} --origin-fingerprint {} --origin-path \"m/270028'/1'/0'\" --untied",
        xpub_of(&with_parent(&rec('B', 0, 0), OTHER_PARENT)),
        fp(&seed('B', 0))
    ));
    let want = two_parents("plate 1", "0badcafe", "the card", &own);
    for verb in ["verify", "export", "member"] {
        let run = |seeds: &[String]| {
            let mut c = Cmd::new(verb).card(&uk).net().keys(&[plate.clone()]);
            if verb != "verify" {
                c = c.tip();
            }
            if verb == "member" {
                c = c.with(&["--epoch", "0", "--slot", "0", "--as", "descriptor"]);
            }
            if !seeds.is_empty() {
                c = c.seeds(seeds);
            }
            let o = c.go();
            exit(&o, 0);
            o
        };
        assert_eq!(count_line(&err(&run(&[])), &want), 1, "{verb}");
        let o = run(&[words('B', 0)]);
        lacks(&err(&o), "states the parent fingerprint");
        if verb != "verify" {
            holds(&out(&o), &xpub_of(&rec('B', 0, 0)));
        }
    }
    // A later card.
    let o = create_output(&swap(
        a_args(&uk, &[]),
        &key('B', 0, 0),
        &with_parent(&key('B', 0, 0), OTHER_PARENT),
    ));
    exit(&o, 0);
    let card = format!("card {}", uk.digest);
    let want = two_parents("record 1", "0badcafe", &card, &own);
    assert_eq!(count_line(&err(&o), &want), 1, "{}", err(&o));
}

/// Errata E157, *Two sources*: with the seat's seed given its own xpub is
/// printed, without a word, whatever a plate and the card state; also at a
/// seat whose card declares the master fingerprint `00000000`.
#[test]
fn a_seed_gives_the_signers_own_parent() {
    let own = account_key(&rec('B', 0, 0)).parent_fingerprint;
    let signers = xpub_of(&rec('B', 0, 0));
    let parents = [own, [0; 4], OTHER_PARENT];
    let known = fp(&seed('B', 0));
    for declared in [known.as_str(), "00000000"] {
        for card in parents {
            let (_, uk) = uk_declaring(declared, card, None);
            for given in parents {
                let plate = plate_of(&format!(
                    "mk encode --xpub {} --origin-fingerprint {declared} --origin-path \"m/270028'/1'/0'\" --untied",
                    xpub_of(&with_parent(&rec('B', 0, 0), given)),
                ));
                for verb in ["export", "member"] {
                    let mut c = Cmd::new(verb).card(&uk).net().tip();
                    if verb == "member" {
                        c = c.with(&["--epoch", "0", "--slot", "0", "--as", "descriptor"]);
                    }
                    let o = c.keys(&[plate.clone()]).seeds(&[words('B', 0)]).go();
                    exit(&o, 0);
                    holds(&out(&o), &signers);
                    lacks(&err(&o), "states the parent fingerprint");
                }
            }
        }
    }
}

/// Errata E157, *Two sources*: `upgrade` writes the md1's entries as they are,
/// and its `mk encode` line for the seat states the same parent, or the given
/// key's where the md1 states none.
#[test]
fn upgrade_prints_the_md1_cards_parent() {
    let own = account_key(&rec('B', 0, 0)).parent_fingerprint;
    let none = [0; 4];
    for (md1, given, printed, warns) in [
        (own, None, own, false),
        (own, Some(none), own, false),
        (own, Some(OTHER_PARENT), own, true),
        (none, None, none, false),
        (none, Some(own), own, false),
    ] {
        let (o, m) = uk_of(md1, given);
        exit(&o, 0);
        assert_eq!(parent_at_0(&m), md1, "the md1's entry");
        for p in [own, none, OTHER_PARENT] {
            let line = format!(
                "mk encode --xpub {}",
                xpub_of(&with_parent(&rec('B', 0, 0), p))
            );
            assert_eq!(out(&o).contains(&line), p == printed, "{md1:?} {given:?}");
        }
        let want = format!(
            "{}; if the signer shows the other one, make the md1 card again with the signer's own xpub before you engrave",
            two_parents("the md1 card", &own_parent(), "record 1", "0badcafe")
        );
        assert_eq!(
            count_line(&err(&o), &want),
            usize::from(warns),
            "{}",
            err(&o)
        );
        assert_eq!(err(&o).contains("states the parent fingerprint"), warns);
    }
}

/// Errata E157, *Two sources*: of a chain's cards the first that states a
/// kept key's parent gives it, and the warning names that card.
#[test]
fn a_later_card_takes_the_parent_from_the_card_that_states_it() {
    let own = account_key(&rec('B', 0, 0)).parent_fingerprint;
    let (_, uk) = uk_of([0; 4], None);
    let a = create(&a_args(&uk, &[]));
    assert_eq!((parent_at_0(&uk), parent_at_0(&a)), ([0; 4], own));
    let args = sa_args(&uk, &a, &[]);
    let kept: Vec<String> = args
        .iter()
        .filter(|x| **x != key('B', 0, 0))
        .cloned()
        .collect();
    assert_eq!(parent_at_0(&create(&kept)), own);
    let other = with_parent(&key('B', 0, 0), OTHER_PARENT);
    let o = create_output(&swap(args, &key('B', 0, 0), &other));
    exit(&o, 0);
    let card = format!("card {}", a.digest);
    let want = two_parents("record 1", "0badcafe", &card, &own_parent());
    assert_eq!(count_line(&err(&o), &want), 1, "{}", err(&o));
}

/// Errata E157, *Two sources* (d): where a chain's cards state two known
/// parents of one kept key and no key is given for its seat, the new card takes
/// the parent of the first card read (`--supersedes`, then `--card`). A first
/// card that states `00000000` leaves it to the later one.
#[test]
fn of_two_known_parents_the_first_cards_is_taken() {
    const NONE: [u8; 4] = [0; 4];
    let own = account_key(&rec('B', 0, 0)).parent_fingerprint;
    // (the first card's parent, the later card's, the new card's)
    for (first, later, taken) in [
        (own, OTHER_PARENT, own),
        (OTHER_PARENT, own, OTHER_PARENT),
        (NONE, OTHER_PARENT, OTHER_PARENT),
    ] {
        let (o, uk) = uk_of(first, None);
        exit(&o, 0);
        let given = with_parent(&key('B', 0, 0), later);
        let a = create(&swap(a_args(&uk, &[]), &key('B', 0, 0), &given));
        assert_eq!((parent_at_0(&uk), parent_at_0(&a)), (first, later));

        let args: Vec<String> = sa_args(&uk, &a, &[])
            .into_iter()
            .filter(|x| *x != key('B', 0, 0))
            .collect();
        let new = create(&args);
        lacks(&new.stderr, "states the parent fingerprint");

        // Judged by the text of the new card's md1.
        let o = Cmd::new("member")
            .card(&new)
            .net()
            .tip()
            .with(&["--epoch", "0", "--slot", "0", "--as", "md1"])
            .with(&["--kits-updated", &new.digest])
            .go();
        exit(&o, 0);
        let text = out(&o);
        let md1: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("md1") && !l.contains(' '))
            .collect();
        let keys = md_codec::chunk::reassemble(&md1)
            .expect("the member's md1")
            .tlv
            .pubkeys
            .expect("a Pubkeys TLV");
        let entry = pubkey_of(&keys, 0);
        let key_b = account_key(&rec('B', 0, 0));
        assert_eq!(entry.key, key_b.key, "seat @0 is B's key");
        assert_eq!(
            entry.parent_fingerprint, taken,
            "first {first:?}, later {later:?}"
        );
    }
}
