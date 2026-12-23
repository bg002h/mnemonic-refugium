//! `mr units <template|mr1|md1>` (spec §7 `units`, §5a; an md1 card per
//! errata E51 "fix-list Minors and Nits").

use mr_codec::Network;
use mr_codec::describe;
use mr_codec::template::{Keys, parse_template};
use mr_codec::walk::unit_walk;

use crate::common::{Failure, Report, read_card_any_network, template_failure};

/// Whether the arguments are a card (an `mr1` string or a chunk set) rather
/// than a template.
fn is_card(input: &[String]) -> bool {
    input.len() > 1
        || input[0]
            .get(..3)
            .is_some_and(|p| p.eq_ignore_ascii_case("mr1"))
}

/// Whether the arguments are an md1 card (errata E51 "fix-list Minors and
/// Nits", journey J5 F11): `units` lists its units in the order `upgrade
/// --slots` takes, the md1's stored numbering.
fn is_md1(input: &[String]) -> bool {
    input[0]
        .trim_start()
        .get(..3)
        .is_some_and(|p| p.eq_ignore_ascii_case("md1"))
}

/// Spec §3 *Shapes* (`units` takes `--shape k`): the flag picks a shape of
/// a card, so it is refused beside a template or an md1 card, which have
/// none (plain wording; the spec gives none).
fn no_shape_without_card(shape: Option<usize>) -> Result<(), Failure> {
    if shape.is_some() {
        return Err(Failure::invalid(
            "`--shape` picks a shape of an mr1 card: a template or an md1 card has no shapes, so give an mr1 card or leave `--shape` out",
        ));
    }
    Ok(())
}

/// Runs `units`.
pub fn run(
    input: &[String],
    preset: Option<&str>,
    shape: Option<usize>,
    network: Network,
    r: &mut Report,
) -> Result<u8, Failure> {
    // `--scheme <name>` stands for the preset's template (errata
    // E52 R2-29).
    if let Some(name) = preset {
        no_shape_without_card(shape)?;
        let (_, text) = crate::create::preset_named(name)?;
        return run(&[text.to_owned()], None, shape, network, r);
    }
    if is_md1(input) {
        no_shape_without_card(shape)?;
        let strings: Vec<&str> = input.iter().flat_map(|s| s.split_whitespace()).collect();
        // The md1 reader's refusal names `upgrade`, its first reader:
        // here it names `units` (review r1-N-4).
        let md1 = mr_codec::upgrade::read_md1(&strings).map_err(|e| {
            let f = Failure::from(e);
            Failure {
                message: f.message.replace("`upgrade` can read", "`units` can read"),
                ..f
            }
        })?;
        let walk = unit_walk(&md1.descriptor)?;
        r.lines(describe::unit_lines(&md1.descriptor, &walk));
        if describe::internal_key_spendable(&md1.descriptor) {
            r.line(describe::TR_KEY_PATH_NOTICE);
        }
    } else if is_card(input) {
        let card = read_card_any_network(input, network)?;
        // Spec §3 *Shapes*: `--shape k`, T14 past the last shape; plan D9
        // (c): the shape's heading first, (b) every other line named on a
        // card with two or more shapes; the units in card seats.
        let shape = crate::common::card_shape(&card, shape)?;
        let from = r.out.len();
        r.line(shape.label());
        let walk = shape.evaluator().walk();
        r.lines(
            describe::unit_lines(shape.descriptor(), walk)
                .into_iter()
                .map(|l| shape.in_card_seats(&l)),
        );
        if describe::internal_key_spendable(shape.descriptor()) {
            r.line(describe::TR_KEY_PATH_NOTICE);
        }
        if card.shape_count() > 1 {
            r.prefix_out_from(from, &shape.label(), &format!("shape {}: ", shape.index()));
        }
    } else {
        no_shape_without_card(shape)?;
        let t = parse_template(&input[0], Keys::Synthetic, network).map_err(template_failure(
            &input[0],
            "not a template or an mr1 string",
            "a template is a descriptor such as wsh(multi(2,@0/**,@1/**))",
        ))?;
        let walk = unit_walk(&t.descriptor)?;
        let moved: Vec<(u8, u32)> = t
            .typed_to_stored
            .iter()
            .filter(|(j, i)| u32::from(**i) != **j)
            .map(|(j, i)| (*i, *j))
            .collect();
        if !moved.is_empty() {
            let mut all: Vec<(u8, u32)> = t.typed_to_stored.iter().map(|(j, i)| (*i, *j)).collect();
            all.sort();
            let v: Vec<String> = all
                .iter()
                .map(|(i, j)| format!("typed @{j} = stored @{i}"))
                .collect();
            r.line(format!("stored numbering: {}", v.join(", ")));
        }
        // Each moved key in both numberings (journeys r7 R7-17).
        let stored_to_typed: std::collections::BTreeMap<u8, u32> =
            t.typed_to_stored.iter().map(|(j, i)| (*i, *j)).collect();
        r.lines(describe::unit_lines_numbered(
            &t.descriptor,
            &walk,
            (!moved.is_empty()).then_some(&stored_to_typed),
        ));
        if describe::internal_key_spendable(&t.descriptor) {
            r.line(describe::TR_KEY_PATH_NOTICE);
        }
    }
    Ok(crate::exit_codes::SUCCESS)
}
