//! `create`'s refusal of keys that are not at their seats' paths, where
//! every such key is at the path of its typed number on a template typed out
//! of order: said once the seeds are read, so that each line can name the
//! given seed that derives its key (spec §4; errata E58 Part A: R8-1).
//!
//! Spec fold "Seat advice simplified" (ruled, owner, 2026-10-07 01:37 UTC,
//! decision card "Simplify first"): `mr` cannot tell which seat a holder
//! belongs at, so each line names the key and the two paths, a seed that
//! derives the key adds "(seed n's key, letter L)", and the refusal names no
//! rebind, re-mint, export or reading: it ends, once, with [`tail`], the
//! seat-key pointer (the procedure decides by each holder's own export and
//! the creator's own plan). The texts are here and in [`tail`], which the
//! refusal that is not deferred ends with too.

use mr_codec::Network;
use mr_codec::header::letter_char;
use mr_codec::plates::KeyInput;
use mr_codec::seeds::SeedSet;

use crate::app::common::Failure;

/// One key not at its seat's path.
#[derive(Debug, Clone)]
pub(super) struct PlateOff {
    /// "typed @j (stored @i): plate k is at P, not at this seat's path W".
    pub head: String,
    /// What follows the seed's name, if any (a hint the line keeps).
    pub hint: String,
    /// The key.
    pub key: KeyInput,
}

/// The deferred refusal: built by `seat_keys`, said once the seeds are read.
#[derive(Debug, Clone)]
pub(super) struct PlateLead {
    /// The keys, in stored order.
    pub plates: Vec<PlateOff>,
    /// Whether the template is typed out of order.
    pub out_of_order: bool,
    /// The run's network.
    pub network: Network,
}

/// The end of every `create` refusal of keys not at their seats' paths
/// (spec §4): on a template typed out of order, "; the template is typed out
/// of order, so typed and stored numbers differ (`mr units` prints both);
/// \<the seat-key pointer\>", else "; \<the seat-key pointer\>".
pub(super) fn tail(out_of_order: bool) -> String {
    let order = if out_of_order {
        "the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); "
    } else {
        ""
    };
    format!("; {order}{}", mr_codec::error::SEAT_KEY_POINTER)
}

/// The given seed that derives `k` at its path: " (seed n's key, letter L)".
fn seed_key(set: Option<&SeedSet>, k: &KeyInput, network: Network) -> String {
    set.and_then(|set| {
        set.seeds.iter().find_map(|s| {
            s.xpub_at(&k.path, network)
                .ok()
                .filter(|x| x.public_key == k.xpub.public_key && x.chain_code == k.xpub.chain_code)
                .map(|_| {
                    format!(
                        " (seed {}'s key, letter {})",
                        s.position(),
                        letter_char(s.letter())
                    )
                })
        })
    })
    .unwrap_or_default()
}

impl PlateLead {
    /// The refusal, with the run's seeds.
    pub(super) fn refusal(&self, seeds: Option<&SeedSet>) -> Failure {
        let lines: Vec<String> = self
            .plates
            .iter()
            .map(|p| {
                format!(
                    "{}{}{}",
                    p.head,
                    seed_key(seeds, &p.key, self.network),
                    p.hint
                )
            })
            .collect();
        Failure::invalid(format!("{}{}", lines.join("; "), tail(self.out_of_order)))
    }
}
