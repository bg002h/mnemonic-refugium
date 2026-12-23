//! mr-batch-2 item (10) (spec §7 `address` *Its words*, must-decide
//! B2-MD3): the words of one row-paths path, `handout::row_path_words`,
//! on hand-built counting trees (TRACE `p13s_row_path_words`).

use mr_codec::eval::Tip;
use mr_codec::handout::row_path_words;
use mr_codec::paths::Count;

#[test]
fn p13s_row_path_words() {
    // TRACE `p13s_row_path_words` (spec §7 `address` *Its words*, B2-MD3):
    // the words are those of the simplified path; a path that is one key
    // reads "<L> alone", one that needs nothing "anyone", a `0` "nobody".
    // Letters B and D (seats 0 and 1), the fj1 tip. The six expected
    // values are TRACE's, derived from the spec's rule, not measured.
    let tip = Tip {
        height: 1_000_000,
        time: 1_900_000_000,
    };
    let letters: &[u8] = &[1, 3];
    let cases: Vec<(Count, &str)> = vec![
        (
            Count::Thresh {
                k: 2,
                subs: vec![Count::Key(0), Count::Const(true)],
            },
            "B alone",
        ),
        (
            Count::And(vec![
                Count::Or(vec![Count::Const(true), Count::Key(1)]),
                Count::Key(0),
            ]),
            "B alone",
        ),
        (Count::Or(vec![Count::Const(true), Count::Key(0)]), "anyone"),
        (Count::Const(false), "nobody"),
        (Count::Key(1), "D alone"),
        (
            Count::Thresh {
                k: 2,
                subs: vec![
                    Count::Key(0),
                    Count::Key(1),
                    Count::Or(vec![Count::Const(false), Count::Const(true)]),
                ],
            },
            "1 of {B, D}",
        ),
    ];
    let got: Vec<(String, String)> = cases
        .into_iter()
        .map(|(c, want)| (row_path_words(c, letters, tip), want.to_owned()))
        .collect();
    let (left, right): (Vec<String>, Vec<String>) = got.into_iter().unzip();
    assert_eq!(left, right);
}
