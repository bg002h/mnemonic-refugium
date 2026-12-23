//! architect D1b (scratch): `api::record_plates`, the mk1 plate `mk encode` mints for each
//! record of a minted card's keys. Card and records: mr-gui's owner-heir preset Mint
//! (rw tests REC0/REC1); the plate strings are mk 0.16.0's `mk encode` output for the
//! commands `export`'s refusal prints (stub 0aeaa2ea).

use mr_codec::api::{self, ExportRequest, KeyRequest, Network, ScriptedIo, SeatCheckRequest};
use mr_codec::seatcheck;

const CARD: &str = "mr1ppgqs30yd2rzqqgl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkjra00f9wjrukv";
const REC0: &str = "@0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ";
const REC1: &str = "@1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn";
const PLATE0: &str = "@0=mk1qpe88wpqqsqs464za2dx5fvqlcpue0vssqygrqyqsqygpqyqsqyqgdv8eutaeecz7qknq3hrhwuhnmh73lskjz9v2ghy7gyfjmqank3knfxx mk1qpe88wppgwfe0xylqnymu87dk285xpcr597g4eyzh29tyvrw9ejqgqhkrlw43s0dmzrjhavp078mwhgwft5unnhzkumsmzh2ys08lyfdq";
const PLATE1: &str = "@1=mk1qplq0wpqqsqs464zafwn3qmklcpue0vssqygrqyqsqygrqyqsqyqgdv8eucqhdw0x6u65620g08tmhcu86w4a6jz8xu7jw49rgyrxvqy6c75 mk1qplq0wpp9fq27ft6c2shapn4vlvfgzszmv90fvh5r8gzfckx099fg9pwrdc7szuznkqum7msg7m4pgqsmv3ls8h9u5futln6j2m7t8pfq";
const SC: &[&str] = &[
    "d4b55973d663a7a1:@0=sc:8c9f-1fd4-c9cf-b12d-3f25-c97f-8c2e-fde1",
    "d4b55973d663a7a1:@1=sc:a63b-8905-6a60-0b1a-aad8-f6b0-3712-bd7f",
];

fn on_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// Each record's plate is `mk encode`'s for the command the refusal prints, `@i=` kept.
#[test]
fn api_record_plates_match_mk_encode() {
    let got = on_stack(|| api::record_plates(s(&[CARD]), s(&[REC0, REC1]), Network::Signet));
    assert_eq!(got.unwrap(), s(&[PLATE0, PLATE1]));
}

/// A plate given passes unchanged.
#[test]
fn api_record_plates_keep_plates() {
    let got = on_stack(|| api::record_plates(s(&[CARD]), s(&[PLATE0, REC1]), Network::Signet));
    assert_eq!(got.unwrap(), s(&[PLATE0, PLATE1]));
}

/// A record at no seat path of the card is refused (no plate is minted for it). The xpub is
/// seat 0's key re-labelled child 5', so the key reader takes it and the off-seat rule refuses it.
#[test]
fn api_record_plates_refuse_off_seat_record() {
    let off = "[9a6a2580/270028h/1h/5h]tpubDCCa6we38HRko1f1CgqWB3Y7JnfRE37PHnPd9mJxHo9agXc6DQXuVRcJCE8WRGVAx4NP8k1yHo6k9QBFxSWTUpjB35q14fKg9yhRbDTtSst";
    let got = on_stack(move || api::record_plates(s(&[CARD]), s(&[off]), Network::Signet));
    assert_eq!(
        got.map_err(|f| f.message),
        Err("record 1: it is at no seat path of this card".to_owned())
    );
}

/// A record whose fingerprint the card does not declare for its seat is refused, never minted.
#[test]
fn api_record_plates_refuse_foreign_fingerprint_record() {
    let rec = REC0.replacen("9a6a2580", "deadbeef", 1);
    let got = on_stack(move || api::record_plates(s(&[CARD]), vec![rec], Network::Signet));
    assert_eq!(
        got.map_err(|f| (f.code, f.message)),
        Err((1, "record 1: at seat @0's path m/270028'/1'/0' it carries fingerprint deadbeef, but the card declares 9a6a2580 for seat @0: most likely another wallet's record, or the seat's seed exported without its passphrase".to_owned()))
    );
}

/// A record bound to a seat it does not satisfy is refused.
#[test]
fn api_record_plates_refuse_misbound_record() {
    let rec = REC0.replacen("@0=", "@1=", 1);
    let got = on_stack(move || api::record_plates(s(&[CARD]), vec![rec], Network::Signet));
    assert_eq!(
        got.map_err(|f| (f.code, f.message)),
        Err((1, "record 1: it is bound to seat @1, but it does not satisfy seat @1 (its path is m/270028'/1'/0', the seat's m/270028'/1'/1')".to_owned()))
    );
}

/// A record bound to a seat the card does not have is refused.
#[test]
fn api_record_plates_refuse_binding_to_no_seat() {
    let rec = REC0.replacen("@0=", "@7=", 1);
    let got = on_stack(move || api::record_plates(s(&[CARD]), vec![rec], Network::Signet));
    assert_eq!(
        got.map_err(|f| (f.code, f.message)),
        Err((
            2,
            "record 1: it is bound to seat @7, but this card has no seat @7".to_owned()
        ))
    );
}

/// The plates `export` with the Mint's printed seat checks: the watch descriptors.
#[test]
fn api_record_plates_export_with_seat_checks() {
    let n = on_stack(|| {
        let plates = api::record_plates(s(&[CARD]), s(&[REC0, REC1]), Network::Signet).unwrap();
        let req = ExportRequest {
            card: s(&[CARD]),
            keys: KeyRequest {
                keys: plates,
                ..Default::default()
            },
            seat_checks: SeatCheckRequest {
                seat_check: SC.iter().map(|c| seatcheck::parse(c).unwrap()).collect(),
            },
            height: Some(324_700),
            time: Some(1_790_985_704),
            ..Default::default()
        };
        let o = api::export(req, Network::Signet, &mut ScriptedIo::new(""));
        let unchecked = o
            .report
            .printed()
            .iter()
            .filter(|p| p.text.contains("nothing on this card ties this key"))
            .count();
        assert_eq!(
            unchecked,
            0,
            "a seat is still unchecked: {:?}",
            o.report.printed()
        );
        o.result.unwrap().1.len()
    });
    assert_eq!(n, 2);
}
